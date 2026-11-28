//! Формат полезной нагрузки установщика VORDA — `VPK1`.
//!
//! ```text
//! "VPK1" | u32 LE длина манифеста | манифест (JSON) | один кадр zstd
//! ```
//! Кадр zstd — это содержимое всех файлов подряд, в порядке манифеста.
//! Манифест хранит размеры файлов и SHA-256 всего распакованного потока:
//! повреждённый или подменённый установщик не оставит на диске «полуживой» лаунчер.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

pub const MAGIC: &[u8; 4] = b"VPK1";
pub const SCHEMA: u32 = 1;
/// Манифест больше 4 МБ — признак мусора, а не настоящего списка файлов.
const MAX_MANIFEST: usize = 4 << 20;
/// Защита от «zip-бомбы»: лаунчер с ресурсами не бывает больше 4 ГБ.
const MAX_TOTAL: u64 = 4 << 30;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// Относительный путь через `/`, например `resources/icon.png`.
    pub path: String,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub schema: u32,
    pub product: String,
    pub version: String,
    /// Главный exe внутри папки программы (его запускают ярлыки).
    pub app_exe: String,
    pub files: Vec<Entry>,
    pub total_size: u64,
    /// SHA-256 распакованного потока (все файлы подряд), hex.
    pub sha256: String,
}

#[derive(Debug)]
pub enum Error {
    Format(String),
    Io(io::Error),
    Cancelled,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Format(why) => write!(f, "Установщик повреждён ({why}). Скачайте его заново с playvorda.ru."),
            Error::Io(error) => write!(f, "{error}"),
            Error::Cancelled => f.write_str("Установка отменена."),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Error::Io(error)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

fn bad(why: impl Into<String>) -> Error {
    Error::Format(why.into())
}

/// Проверяет относительный путь из манифеста: никаких `..`, дисков, `:` и пустых частей.
pub fn safe_relative(path: &str) -> Result<PathBuf> {
    if path.is_empty() || path.len() > 400 || path.starts_with('/') || path.contains('\\') || path.contains(':') {
        return Err(bad(format!("недопустимый путь «{path}»")));
    }
    let mut out = PathBuf::new();
    for part in path.split('/') {
        let reserved = {
            let stem = part.split('.').next().unwrap_or("").to_ascii_uppercase();
            matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
                || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit())
        };
        if part.is_empty() || part == "." || part == ".." || part.ends_with(' ') || part.ends_with('.') || reserved
            || part.chars().any(|c| c.is_control() || "<>\"|?*".contains(c))
        {
            return Err(bad(format!("недопустимый путь «{path}»")));
        }
        out.push(part);
    }
    Ok(out)
}

impl Manifest {
    pub fn validate(&self) -> Result<()> {
        if self.schema != SCHEMA {
            return Err(bad(format!("неизвестная версия формата {}", self.schema)));
        }
        if self.files.is_empty() || self.sha256.len() != 64 || !self.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(bad("пустой или неполный манифест"));
        }
        let mut sum = 0u64;
        let mut seen = std::collections::HashSet::new();
        for file in &self.files {
            safe_relative(&file.path)?;
            if !seen.insert(file.path.to_ascii_lowercase()) {
                return Err(bad(format!("файл «{}» повторяется", file.path)));
            }
            sum = sum.checked_add(file.size).ok_or_else(|| bad("переполнение размера"))?;
        }
        if sum != self.total_size || sum > MAX_TOTAL {
            return Err(bad("размеры файлов не сходятся"));
        }
        if !self.files.iter().any(|f| f.path == self.app_exe) {
            return Err(bad("в наборе нет главного exe"));
        }
        Ok(())
    }
}

/// Прогресс распаковки: сколько байт записано, всего байт и текущий файл.
#[derive(Clone, Debug)]
pub struct Progress<'a> {
    pub done: u64,
    pub total: u64,
    pub file: &'a str,
}

pub struct Payload<'a> {
    pub manifest: Manifest,
    compressed: &'a [u8],
}

impl<'a> Payload<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self> {
        if bytes.len() < 8 || &bytes[..4] != MAGIC {
            return Err(bad("нет заголовка VPK1"));
        }
        let len = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        if len > MAX_MANIFEST || bytes.len() < 8 + len {
            return Err(bad("обрезанный манифест"));
        }
        let manifest: Manifest = serde_json::from_slice(&bytes[8..8 + len]).map_err(|e| bad(format!("манифест: {e}")))?;
        manifest.validate()?;
        Ok(Payload { manifest, compressed: &bytes[8 + len..] })
    }

    pub fn compressed_len(&self) -> usize {
        self.compressed.len()
    }

    /// Распаковывает все файлы в `dest` (папка должна существовать и быть пустой — это решает вызывающий).
    /// `progress` вызывается по ходу; вернул `false` — распаковка прерывается с [`Error::Cancelled`].
    /// SHA-256 проверяется в конце: при несовпадении возвращается ошибка, и вызывающий удаляет `dest`.
    pub fn extract(&self, dest: &Path, mut progress: impl FnMut(Progress<'_>) -> bool) -> Result<()> {
        let mut decoder = ruzstd::decoding::StreamingDecoder::new(self.compressed).map_err(|e| bad(format!("zstd: {e}")))?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0u8; 256 * 1024];
        let total = self.manifest.total_size;
        let mut done = 0u64;
        for entry in &self.manifest.files {
            if !progress(Progress { done, total, file: &entry.path }) {
                return Err(Error::Cancelled);
            }
            let target = dest.join(safe_relative(&entry.path)?);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut out = BufWriter::with_capacity(256 * 1024, File::create(&target)?);
            let mut left = entry.size;
            while left > 0 {
                let want = left.min(buffer.len() as u64) as usize;
                let read = decoder.read(&mut buffer[..want]).map_err(|e| bad(format!("zstd: {e}")))?;
                if read == 0 {
                    return Err(bad("данные закончились раньше времени"));
                }
                hasher.update(&buffer[..read]);
                out.write_all(&buffer[..read])?;
                left -= read as u64;
                done += read as u64;
                // Не дёргаем интерфейс на каждый блок: раз в ~4 МБ или в конце файла.
                if done % (4 << 20) < read as u64 && !progress(Progress { done, total, file: &entry.path }) {
                    return Err(Error::Cancelled);
                }
            }
            out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
        }
        let mut probe = [0u8; 1];
        if decoder.read(&mut probe).map_err(|e| bad(format!("zstd: {e}")))? != 0 {
            return Err(bad("лишние данные после файлов"));
        }
        let digest = format!("{:x}", hasher.finalize());
        if !digest.eq_ignore_ascii_case(&self.manifest.sha256) {
            return Err(bad("контрольная сумма не совпала"));
        }
        progress(Progress { done, total, file: "" });
        Ok(())
    }
}

/// Сборка полезной нагрузки (только для упаковщика).
#[cfg(feature = "write")]
pub mod write {
    use super::*;

    /// `files` — пары (относительный путь через `/`, файл на диске).
    pub fn build(files: &[(String, PathBuf)], product: &str, version: &str, app_exe: &str, level: i32) -> Result<Vec<u8>> {
        let mut entries = Vec::with_capacity(files.len());
        let mut hasher = Sha256::new();
        let mut stream = Vec::new();
        for (rel, source) in files {
            safe_relative(rel)?;
            let bytes = fs::read(source)?;
            hasher.update(&bytes);
            entries.push(Entry { path: rel.clone(), size: bytes.len() as u64 });
            stream.extend_from_slice(&bytes);
        }
        let manifest = Manifest {
            schema: SCHEMA,
            product: product.into(),
            version: version.into(),
            app_exe: app_exe.into(),
            total_size: stream.len() as u64,
            files: entries,
            sha256: format!("{:x}", hasher.finalize()),
        };
        manifest.validate()?;
        let mut encoder = zstd::stream::Encoder::new(Vec::new(), level)?;
        encoder.include_checksum(true)?;
        encoder.include_contentsize(true)?;
        encoder.set_pledged_src_size(Some(stream.len() as u64))?;
        // Окно 8 МБ: ruzstd читает его без лишней памяти, а сжатие почти не страдает.
        encoder.window_log(23)?;
        encoder.multithread(std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(1))?;
        encoder.write_all(&stream)?;
        let compressed = encoder.finish()?;
        let json = serde_json::to_vec(&manifest).map_err(|e| Error::Format(e.to_string()))?;
        let mut out = Vec::with_capacity(8 + json.len() + compressed.len());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&(json.len() as u32).to_le_bytes());
        out.extend_from_slice(&json);
        out.extend_from_slice(&compressed);
        Ok(out)
    }
}

#[cfg(all(test, feature = "write"))]
mod tests {
    use super::*;

    fn sample(dir: &Path) -> Vec<(String, PathBuf)> {
        let exe = dir.join("app.exe");
        fs::write(&exe, b"MZ fake exe".repeat(5000)).unwrap();
        let res = dir.join("icon.bin");
        fs::write(&res, (0..200_000u32).map(|i| (i * 31 % 251) as u8).collect::<Vec<_>>()).unwrap();
        let empty = dir.join("empty.txt");
        fs::write(&empty, b"").unwrap();
        vec![
            ("vorda-launcher.exe".into(), exe),
            ("resources/icon.bin".into(), res),
            ("resources/empty.txt".into(), empty),
        ]
    }

    #[test]
    fn roundtrip() {
        let src = tempfile::tempdir().unwrap();
        let bytes = write::build(&sample(src.path()), "VORDA", "2.0.0", "vorda-launcher.exe", 3).unwrap();
        let payload = Payload::parse(&bytes).unwrap();
        assert_eq!(payload.manifest.files.len(), 3);
        let out = tempfile::tempdir().unwrap();
        let mut calls = 0;
        payload.extract(out.path(), |_| { calls += 1; true }).unwrap();
        assert!(calls >= 3);
        assert_eq!(fs::read(out.path().join("vorda-launcher.exe")).unwrap(), b"MZ fake exe".repeat(5000));
        assert_eq!(fs::read(out.path().join("resources/icon.bin")).unwrap().len(), 200_000);
        assert_eq!(fs::read(out.path().join("resources/empty.txt")).unwrap().len(), 0);
    }

    #[test]
    fn corrupted_data_is_rejected() {
        let src = tempfile::tempdir().unwrap();
        let mut bytes = write::build(&sample(src.path()), "VORDA", "2.0.0", "vorda-launcher.exe", 3).unwrap();
        let last = bytes.len() - 40;
        bytes[last] ^= 0x55;
        let payload = Payload::parse(&bytes).unwrap();
        let out = tempfile::tempdir().unwrap();
        assert!(payload.extract(out.path(), |_| true).is_err());
    }

    #[test]
    fn tampered_manifest_hash_is_rejected() {
        let src = tempfile::tempdir().unwrap();
        let bytes = write::build(&sample(src.path()), "VORDA", "2.0.0", "vorda-launcher.exe", 3).unwrap();
        let len = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        let mut manifest: Manifest = serde_json::from_slice(&bytes[8..8 + len]).unwrap();
        manifest.sha256 = "0".repeat(64);
        let json = serde_json::to_vec(&manifest).unwrap();
        let mut forged = Vec::new();
        forged.extend_from_slice(MAGIC);
        forged.extend_from_slice(&(json.len() as u32).to_le_bytes());
        forged.extend_from_slice(&json);
        forged.extend_from_slice(&bytes[8 + len..]);
        let out = tempfile::tempdir().unwrap();
        let err = Payload::parse(&forged).unwrap().extract(out.path(), |_| true).unwrap_err();
        assert!(err.to_string().contains("контрольная сумма"));
    }

    #[test]
    fn cancel_stops_extraction() {
        let src = tempfile::tempdir().unwrap();
        let bytes = write::build(&sample(src.path()), "VORDA", "2.0.0", "vorda-launcher.exe", 3).unwrap();
        let out = tempfile::tempdir().unwrap();
        let err = Payload::parse(&bytes).unwrap().extract(out.path(), |p| p.file != "resources/icon.bin").unwrap_err();
        assert!(matches!(err, Error::Cancelled));
    }

    #[test]
    fn unsafe_paths_are_rejected() {
        for path in ["../evil.exe", "a/../../b", "C:/Windows/x", "/abs", "a\\b", "a//b", "con.txt", "x/LPT1", "dot.", "q?", ""] {
            assert!(safe_relative(path).is_err(), "{path}");
        }
        assert!(safe_relative("resources/icons/32x32.png").is_ok());
        assert!(safe_relative("console.txt").is_ok());
    }

    #[test]
    fn garbage_is_rejected() {
        assert!(Payload::parse(b"").is_err());
        assert!(Payload::parse(b"VPK1\xff\xff\xff\x7f").is_err());
        assert!(Payload::parse(b"MZ\x90\x00 not a payload").is_err());
    }
}
