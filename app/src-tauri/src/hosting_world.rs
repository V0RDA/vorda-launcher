//! «Сервер 24/7» → «Перенести мир с ПК»: мир из сборки упаковывается в .zip во временной папке, интерфейс
//! забирает его частями по 256 КБ (base64) и отправляет на сайт (`PUT hosting/servers/<id>/world/<upload>`,
//! site/lib/hosting/console.mjs). Интерфейс видит только номер упаковки, а не путь: прочитать им другой файл нельзя.
//! Ссылки и `session.lock` не упаковываются; упаковка больше 300 МБ — отказ (столько сайт не примет).
use crate::util::Res;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const CHUNK: u64 = 256 * 1024;
pub const MAX_BYTES: u64 = 300 * 1024 * 1024;

static PACKED: Mutex<Option<HashMap<String, PathBuf>>> = Mutex::new(None);

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Packed {
    pub token: String,
    pub name: String,
    pub size: u64,
    pub sha256: String,
    pub chunks: u64,
}

fn dir_for_temp() -> PathBuf {
    std::env::temp_dir().join("vorda-world-upload")
}

/// Упаковать папку мира `saves/<folder>` сборки. `name` — как назвать мир на сервере.
pub fn pack(instance: &Path, folder: &str, name: &str) -> Res<Packed> {
    if folder.is_empty() || folder.contains(['/', '\\']) || folder == "." || folder == ".." {
        return Err("Мир не найден.".into());
    }
    let world = instance.join("saves").join(folder);
    if !crate::util::real_dir(&world) || !world.join("level.dat").is_file() {
        return Err("Мир не найден — возможно, его удалили.".into());
    }
    let tmp = dir_for_temp();
    fs::create_dir_all(&tmp).map_err(|_| "Не удалось создать временную папку.")?;
    let token = format!("{:x}{:x}", crate::util::time_ms(), std::process::id() as u64 ^ rand_u64());
    let path = tmp.join(format!("{token}.zip"));
    let result = write_zip(&world, &path);
    if let Err(e) = result {
        let _ = fs::remove_file(&path);
        return Err(e);
    }
    let size = fs::metadata(&path).map_err(|_| "Архив мира не записался.")?.len();
    if size > MAX_BYTES {
        let _ = fs::remove_file(&path);
        return Err(format!("Мир весит больше {} МБ даже в архиве — так его пока не перенести.", MAX_BYTES / 1024 / 1024));
    }
    let sha256 = file_sha256(&path)?;
    PACKED.lock().map_err(|_| "Упаковка занята.")?.get_or_insert_with(HashMap::new).insert(token.clone(), path);
    Ok(Packed { token, name: name.chars().take(60).collect(), size, sha256, chunks: size.div_ceil(CHUNK).max(1) })
}

fn rand_u64() -> u64 {
    let mut h = Sha256::new();
    h.update(crate::util::time_ms().to_le_bytes());
    h.update(format!("{:?}", std::thread::current().id()));
    let d = h.finalize();
    u64::from_le_bytes(d[..8].try_into().unwrap_or([0; 8]))
}

fn write_zip(world: &Path, out: &Path) -> Res<()> {
    use zip::write::SimpleFileOptions;
    let file = fs::File::create(out).map_err(|_| "Не удалось создать архив мира.")?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(true);
    let mut total: u64 = 0;
    let mut stack = vec![world.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir).map_err(|_| "Не удалось прочитать папку мира.")?;
        for e in entries.filter_map(Result::ok) {
            let p = e.path();
            let Ok(meta) = fs::symlink_metadata(&p) else { continue };
            if meta.file_type().is_symlink() {
                continue;
            }
            let rel = p.strip_prefix(world).map_err(|_| "Странный путь в папке мира.")?.to_string_lossy().replace('\\', "/");
            if meta.is_dir() {
                stack.push(p);
                continue;
            }
            if rel == "session.lock" {
                continue;
            }
            total += meta.len();
            if total > MAX_BYTES * 4 {
                return Err("Мир слишком большой — так его пока не перенести.".into());
            }
            zip.start_file(rel, opts).map_err(|_| "Архив мира не записался.")?;
            let mut f = fs::File::open(&p).map_err(|_| "Файл мира занят — закрой игру и попробуй снова.")?;
            std::io::copy(&mut f, &mut zip).map_err(|_| "Архив мира не записался. Хватает ли места на диске?")?;
        }
    }
    zip.finish().map_err(|_| "Архив мира не записался.")?.flush().map_err(|_| "Архив мира не записался.")?;
    Ok(())
}

fn file_sha256(path: &Path) -> Res<String> {
    let mut f = fs::File::open(path).map_err(|_| "Архив мира не читается.")?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf).map_err(|_| "Архив мира не читается.")?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn path_of(token: &str) -> Res<PathBuf> {
    PACKED.lock().map_err(|_| "Упаковка занята.")?.as_ref().and_then(|m| m.get(token).cloned()).ok_or_else(|| "Упаковка мира устарела — начни перенос заново.".to_string())
}

/// Часть `n` архива (256 КБ, последняя — остаток) в base64.
pub fn chunk(token: &str, n: u64) -> Res<String> {
    let path = path_of(token)?;
    let mut f = fs::File::open(&path).map_err(|_| "Упаковка мира устарела — начни перенос заново.")?;
    let size = f.metadata().map(|m| m.len()).unwrap_or(0);
    if n * CHUNK >= size {
        return Err("Неверный номер части.".into());
    }
    f.seek(SeekFrom::Start(n * CHUNK)).map_err(|_| "Архив мира не читается.")?;
    let mut buf = vec![0u8; CHUNK.min(size - n * CHUNK) as usize];
    f.read_exact(&mut buf).map_err(|_| "Архив мира не читается.")?;
    Ok(crate::library::base64(&buf))
}

/// Перенос закончен или отменён: архив удаляется.
pub fn drop_packed(token: &str) {
    if let Ok(mut m) = PACKED.lock() {
        if let Some(p) = m.as_mut().and_then(|m| m.remove(token)) {
            let _ = fs::remove_file(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_a_world_and_reads_it_back_in_chunks() {
        let root = std::env::temp_dir().join(format!("vorda-world-test-{}", crate::util::time_ms()));
        let world = root.join("saves").join("Остров");
        fs::create_dir_all(world.join("region")).unwrap();
        fs::write(world.join("level.dat"), b"level").unwrap();
        fs::write(world.join("session.lock"), b"lock").unwrap();
        fs::write(world.join("region").join("r.0.0.mca"), vec![7u8; 300 * 1024]).unwrap();
        let p = pack(&root, "Остров", "Остров").unwrap();
        assert!(p.size > 0 && p.chunks >= 1);
        let mut all = Vec::new();
        for n in 0..p.chunks {
            let b = chunk(&p.token, n).unwrap();
            all.extend(decode(&b));
        }
        assert_eq!(all.len() as u64, p.size);
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(all)).unwrap();
        let names: Vec<String> = (0..zip.len()).map(|i| zip.by_index(i).unwrap().name().to_string()).collect();
        assert!(names.contains(&"level.dat".to_string()));
        assert!(names.contains(&"region/r.0.0.mca".to_string()));
        assert!(!names.iter().any(|n| n == "session.lock"));
        assert!(pack(&root, "..", "x").is_err());
        drop_packed(&p.token);
        assert!(chunk(&p.token, 0).is_err());
        let _ = fs::remove_dir_all(root);
    }

    fn decode(s: &str) -> Vec<u8> {
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let v = |c: u8| A.iter().position(|&x| x == c).unwrap() as u32;
        let b = s.as_bytes();
        let mut out = Vec::new();
        for q in b.chunks(4) {
            let n = q.iter().filter(|&&c| c != b'=').count();
            let mut x = 0u32;
            for (i, &c) in q.iter().enumerate() {
                x |= if c == b'=' { 0 } else { v(c) } << (18 - 6 * i);
            }
            let bytes = [(x >> 16) as u8, (x >> 8) as u8, x as u8];
            out.extend_from_slice(&bytes[..n - 1]);
        }
        out
    }
}
