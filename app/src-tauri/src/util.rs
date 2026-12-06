//! Общие помощники: время, безопасные имена, атомарная запись, ограниченное чтение, отмена.
use serde::de::DeserializeOwned;
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

pub type Res<T> = Result<T, String>;

pub fn time_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

/// RFC 3339 в UTC с миллисекундами, без зависимостей: «2026-11-18T12:00:00.000Z».
pub fn iso_from_ms(ms: u64) -> String {
    let secs = (ms / 1000) as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Алгоритм Говарда Хиннанта (civil_from_days).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60,
        ms % 1000
    )
}

pub fn iso_now() -> String {
    iso_from_ms(time_ms())
}

/// Обратное преобразование для дат, которые пишем сами (и для типичных ISO-дат сайта).
pub fn ms_from_iso(text: &str) -> Option<u64> {
    let b = text.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' {
        return None;
    }
    let num = |r: std::ops::Range<usize>| text.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (hh, mm, ss) = (num(11..13)?, num(14..16)?, num(17..19)?);
    let millis = if b.get(19) == Some(&b'.') {
        let digits: String = text[20..].chars().take_while(|c| c.is_ascii_digit()).take(3).collect();
        format!("{digits:0<3}").parse::<i64>().ok()?
    } else {
        0
    };
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let total = days * 86_400 + hh * 3600 + mm * 60 + ss;
    (total >= 0).then(|| total as u64 * 1000 + millis as u64)
}

/// Имя папки сборки: латиница, цифры, `._-`, не начинается с точки, не зарезервировано Windows.
pub fn valid_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 80
        && !slug.starts_with('.')
        && !slug.ends_with('.')
        && slug.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        && !reserved_name(slug)
}

pub fn reserved_name(name: &str) -> bool {
    // Windows trims trailing spaces of the base («nul .jar» is the NUL device) and also reserves COM¹–³/LPT¹–³
    // (security audit 19.11).
    let base = name.split('.').next().unwrap_or_default().trim_end_matches([' ', '.']).to_ascii_uppercase();
    matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || ["COM", "LPT"].iter().any(|p| {
            base.strip_prefix(p).is_some_and(|s| matches!(s, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"))
        })
}

/// A path on a local disk: not a network share (`\\host\share`, `//host/share`, `\\?\UNC\…`) and not a device
/// (`\\.\…`). A Java path or an imported file on a share would run or read code from another computer.
pub fn local_disk_path(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    let text = path.to_string_lossy();
    if text.starts_with("\\\\") || text.starts_with("//") {
        return matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::VerbatimDisk(_)));
    }
    // Linux: NFS/SMB/sshfs, смонтированные в обычную папку (`/mnt/nas`) — тоже чужой компьютер (аудит R2-12).
    #[cfg(target_os = "linux")]
    if crate::platform::mounts::network_path(path) {
        return false;
    }
    !matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::UNC(..) | Prefix::VerbatimUNC(..) | Prefix::DeviceNS(_)))
}

/// Безопасное имя одного файла (без каталогов), например мода в `mods`.
pub fn valid_file_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && name != "."
        && name != ".."
        && !name.ends_with(['.', ' '])
        && !name.chars().any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
        && !reserved_name(name)
}

/// Транслитерация и нормализация в slug: «Моя сборка 1.20» → «moya-sborka-1.20».
pub fn slugify(text: &str) -> String {
    const MAP: &[(char, &str)] = &[
        ('а', "a"), ('б', "b"), ('в', "v"), ('г', "g"), ('д', "d"), ('е', "e"), ('ё', "e"), ('ж', "zh"),
        ('з', "z"), ('и', "i"), ('й', "y"), ('к', "k"), ('л', "l"), ('м', "m"), ('н', "n"), ('о', "o"),
        ('п', "p"), ('р', "r"), ('с', "s"), ('т', "t"), ('у', "u"), ('ф', "f"), ('х', "h"), ('ц', "ts"),
        ('ч', "ch"), ('ш', "sh"), ('щ', "sch"), ('ъ', ""), ('ы', "y"), ('ь', ""), ('э', "e"), ('ю', "yu"),
        ('я', "ya"), ('і', "i"), ('ї', "yi"), ('є', "ye"), ('ґ', "g"),
    ];
    let mut out = String::new();
    for ch in text.to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() || ch == '.' {
            out.push(ch);
        } else if let Some((_, latin)) = MAP.iter().find(|(c, _)| *c == ch) {
            out.push_str(latin);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let trimmed: String = out.trim_matches(|c| c == '-' || c == '.').chars().take(60).collect();
    let trimmed = trimmed.trim_end_matches(['-', '.']).to_string();
    if trimmed.is_empty() || reserved_name(&trimmed) { "pack".into() } else { trimmed }
}

/// Свободное имя папки в `parent`: base, base-2, base-3…
pub fn free_slug(parent: &Path, base: &str) -> String {
    let base = if valid_slug(base) { base.to_string() } else { slugify(base) };
    if !parent.join(&base).exists() {
        return base;
    }
    (2..10_000)
        .map(|n| format!("{base}-{n}"))
        .find(|candidate| !parent.join(candidate).exists())
        .unwrap_or_else(|| format!("{base}-{}", time_ms()))
}

#[cfg(windows)]
pub fn is_link(metadata: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    metadata.file_attributes() & 0x400 != 0
}

#[cfg(not(windows))]
pub fn is_link(metadata: &Metadata) -> bool {
    metadata.file_type().is_symlink()
}

/// Обычная папка (не ссылка и не junction).
pub fn real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !is_link(&m))
}

/// Обычный файл (не ссылка).
pub fn real_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && !is_link(&m))
}

/// Читает файл не больше `limit` байт. `Ok(None)` — файла нет.
pub fn read_limited(path: &Path, limit: u64) -> Res<Option<Vec<u8>>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(format!("Не удалось открыть {}.", display_name(path))),
    };
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| format!("Не удалось прочитать {}.", display_name(path)))?;
    if bytes.len() as u64 > limit {
        return Err(format!("Файл {} слишком большой.", display_name(path)));
    }
    Ok(Some(bytes))
}

pub fn read_json<T: DeserializeOwned>(path: &Path, limit: u64) -> Res<Option<T>> {
    match read_limited(path, limit)? {
        None => Ok(None),
        Some(bytes) => serde_json::from_slice(strip_bom(&bytes))
            .map(Some)
            .map_err(|_| format!("Файл {} повреждён.", display_name(path))),
    }
}

pub fn strip_bom(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes)
}

fn display_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string())
}

/// Файл на миг занят чужим процессом: антивирус или индексатор Windows открывают только что созданный файл
/// (06.12: «Не удалось сохранить spawn.mcfunction … os error 32» трижды подряд при включённой защите Windows).
/// 32 — sharing violation, 33 — lock violation, 5 — access denied (так отвечает rename поверх открытого файла).
fn is_busy(e: &std::io::Error) -> bool {
    cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32 | 33))
}

/// Повторяет операцию, пока файл занят: 8 попыток, в сумме не дольше ~0,9 с. Другие ошибки возвращает сразу.
pub fn retry_busy<T>(mut op: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    const WAITS_MS: [u64; 7] = [15, 30, 60, 120, 200, 200, 250];
    let mut attempt = 0;
    loop {
        match op() {
            Err(e) if is_busy(&e) && attempt < WAITS_MS.len() => {
                std::thread::sleep(std::time::Duration::from_millis(WAITS_MS[attempt]));
                attempt += 1;
            }
            other => return other,
        }
    }
}

/// Удаление папки целиком, с повтором, если файл внутри на миг занят (см. `retry_busy`).
pub fn remove_dir_all_retry(path: &Path) -> std::io::Result<()> {
    retry_busy(|| match fs::remove_dir_all(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        other => other,
    })
}

/// Атомарная запись: временный файл рядом → fsync → rename поверх (rename — с повтором, если файл занят).
pub fn atomic_write(path: &Path, data: &[u8]) -> Res<()> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let parent = path.parent().ok_or("Не удалось определить папку файла.")?;
    fs::create_dir_all(parent).map_err(|e| format!("Не удалось создать папку {} ({e}).", parent.display()))?;
    let temp = parent.join(format!(
        ".{}.{}-{}.tmp",
        display_name(path),
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let written = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .and_then(|mut file| {
            file.write_all(data)?;
            file.sync_all()
        });
    let result = written.and_then(|()| retry_busy(|| fs::rename(&temp, path)));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map_err(|e| format!("Не удалось сохранить {} ({e}).", display_name(path)))
}

pub fn write_json<T: serde::Serialize>(path: &Path, value: &T) -> Res<()> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|_| "Не удалось подготовить данные для записи.")?;
    atomic_write(path, &bytes)
}

/// Относительный путь из архива или индекса сборки → безопасный путь внутри папки.
/// Отказывает: абсолютным, `..`, пустым сегментам, зарезервированным именам и `:` (потоки NTFS).
pub fn safe_relative(relative: &str) -> Option<PathBuf> {
    let relative = relative.replace('\\', "/");
    if relative.is_empty() || relative.len() > 1024 || relative.starts_with('/') {
        return None;
    }
    let mut out = PathBuf::new();
    for part in relative.split('/') {
        if part.is_empty() || part == "." || part == ".." || !valid_file_name(part) {
            return None;
        }
        out.push(part);
    }
    Some(out)
}

/// Признак отмены, общий для задачи и её подзадач.
#[derive(Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    pub fn is_canceled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
    pub fn check(&self) -> Res<()> {
        if self.is_canceled() { Err(CANCELED.into()) } else { Ok(()) }
    }
}

pub const CANCELED: &str = "Отменено.";

/// Размер папки (без перехода по ссылкам), с ограничением глубины.
pub fn dir_size(path: &Path) -> u64 {
    fn walk(path: &Path, depth: usize) -> u64 {
        if depth > 32 {
            return 0;
        }
        let Ok(entries) = fs::read_dir(path) else { return 0 };
        entries
            .filter_map(Result::ok)
            .map(|entry| match fs::symlink_metadata(entry.path()) {
                Ok(m) if is_link(&m) => 0,
                Ok(m) if m.is_dir() => walk(&entry.path(), depth + 1),
                Ok(m) => m.len(),
                Err(_) => 0,
            })
            .sum()
    }
    walk(path, 0)
}

/// Копирует дерево папок (без ссылок). `skip` — относительные пути первого уровня, которые пропустить.
pub fn copy_tree(from: &Path, to: &Path, skip: &[&str], cancel: &Cancel) -> Res<u64> {
    fn walk(from: &Path, to: &Path, skip: &[&str], depth: usize, cancel: &Cancel, total: &mut u64) -> Res<()> {
        if depth > 48 {
            return Err("Слишком глубокая вложенность папок.".into());
        }
        fs::create_dir_all(to).map_err(|e| format!("Не удалось создать {} ({e}).", to.display()))?;
        for entry in fs::read_dir(from).map_err(|e| format!("Не удалось прочитать {} ({e}).", from.display()))? {
            cancel.check()?;
            let entry = entry.map_err(|e| e.to_string())?;
            let name = entry.file_name();
            if depth == 0 && skip.iter().any(|s| name.to_string_lossy().eq_ignore_ascii_case(s)) {
                continue;
            }
            let meta = fs::symlink_metadata(entry.path()).map_err(|e| e.to_string())?;
            if is_link(&meta) {
                continue;
            }
            let target = to.join(&name);
            if meta.is_dir() {
                walk(&entry.path(), &target, skip, depth + 1, cancel, total)?;
            } else if meta.is_file() {
                fs::copy(entry.path(), &target)
                    .map_err(|e| format!("Не удалось скопировать {} ({e}).", entry.path().display()))?;
                *total += meta.len();
            }
        }
        Ok(())
    }
    let mut total = 0;
    walk(from, to, skip, 0, cancel, &mut total)?;
    Ok(total)
}

/// Хвост текстового файла (до `max` байт), без разрыва UTF-8.
pub fn read_tail(path: &Path, max: u64) -> Option<String> {
    use std::io::{Seek, SeekFrom};
    let mut file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let start = len.saturating_sub(max);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::with_capacity((len - start) as usize);
    file.read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Some(if start > 0 {
        text.split_once('\n').map(|(_, rest)| rest.to_string()).unwrap_or(text)
    } else {
        text
    })
}

pub fn sha1_file(path: &Path) -> Option<String> {
    use sha1::{Digest, Sha1};
    let mut file = File::open(path).ok()?;
    let mut hasher = Sha1::new();
    let mut buffer = vec![0u8; 256 * 1024];
    loop {
        let n = file.read(&mut buffer).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Some(format!("{:x}", hasher.finalize()))
}

pub fn is_hex(value: &str, len: usize) -> bool {
    value.len() == len && value.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Короткий текст из чужих данных: без управляющих символов, обрезан по знакам.
pub fn clean_text(value: &str, max: usize) -> String {
    value.chars().filter(|c| !c.is_control() || *c == '\n').take(max).collect::<String>().trim().to_string()
}

/// Скрывает секреты (токены) в тексте логов.
pub fn redact(text: &str, secrets: &[&str]) -> String {
    let mut out = text.to_string();
    for secret in secrets.iter().filter(|s| s.len() >= 8) {
        out = out.replace(secret, "[скрыто]");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 06.12: антивирус на миг держит новый файл — запись повторяется, а не падает «файл занят другим процессом».
    #[test]
    fn retry_busy_waits_out_a_short_lock_and_passes_other_errors() {
        let mut calls = 0;
        let busy = || std::io::Error::from_raw_os_error(32);
        let r = retry_busy(|| {
            calls += 1;
            if calls < 3 { Err(busy()) } else { Ok(calls) }
        });
        if cfg!(windows) {
            assert_eq!(r.unwrap(), 3, "две занятости подряд пережидаются");
        } else {
            assert!(r.is_err() && calls == 1, "вне Windows код 32 — не «занят»");
        }
        // Настоящая ошибка (нет файла) — сразу, без повторов.
        let mut calls = 0;
        let r: std::io::Result<()> = retry_busy(|| {
            calls += 1;
            Err(std::io::Error::from(ErrorKind::NotFound))
        });
        assert!(r.is_err() && calls == 1);
        // Занят всегда — попытки кончаются, ошибка возвращается (8 вызовов).
        let mut calls = 0;
        let r: std::io::Result<()> = retry_busy(|| {
            calls += 1;
            Err(busy())
        });
        assert!(r.is_err());
        assert_eq!(calls, if cfg!(windows) { 8 } else { 1 });
    }

    #[cfg(windows)]
    #[test]
    fn atomic_write_survives_a_file_held_by_another_process() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("film.json");
        atomic_write(&path, b"old").unwrap();
        // Как антивирус: открыть без права на совместный доступ и отпустить через 150 мс.
        let held = OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
        let t = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(150));
            drop(held);
        });
        atomic_write(&path, b"new").unwrap();
        t.join().unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
        assert!(fs::read_dir(dir.path()).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().ends_with(".tmp")), "временный файл не остался");
        // И папка с занятым файлом удаляется после короткого ожидания.
        let sub = dir.path().join("pack");
        fs::create_dir_all(&sub).unwrap();
        fs::write(sub.join("a.txt"), b"x").unwrap();
        let held = OpenOptions::new().read(true).share_mode(0).open(sub.join("a.txt")).unwrap();
        let t = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(150));
            drop(held);
        });
        remove_dir_all_retry(&sub).unwrap();
        t.join().unwrap();
        assert!(!sub.exists());
        remove_dir_all_retry(&sub).unwrap(); // уже нет — не ошибка
    }

    #[test]
    fn iso_round_trip() {
        assert_eq!(iso_from_ms(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso_from_ms(1_795_000_000_123), "2026-11-18T11:06:40.123Z");
        for ms in [0u64, 951_782_400_000, 1_795_000_000_123, 4_102_444_800_999] {
            assert_eq!(ms_from_iso(&iso_from_ms(ms)), Some(ms));
        }
        assert_eq!(ms_from_iso("2026-11-15T10:00:00Z"), Some(1_794_736_800_000));
        assert_eq!(ms_from_iso("bad"), None);
    }

    #[test]
    fn slugs_and_names() {
        assert!(valid_slug("pack-1.20.1"));
        for bad in ["", ".", "..", ".hidden", "a.", "con", "COM1.txt", "a/b", "a b", &"x".repeat(81)] {
            assert!(!valid_slug(bad), "{bad}");
        }
        assert_eq!(slugify("Моя Сборка 1.20!"), "moya-sborka-1.20");
        assert_eq!(slugify("..."), "pack");
        assert_eq!(slugify("CON"), "pack");
        assert!(valid_file_name("mod-1.0.jar"));
        assert!(!valid_file_name("a:b.jar"));
        assert!(!valid_file_name("nul.jar"));
    }

    #[test]
    fn relative_paths_stay_inside() {
        assert_eq!(safe_relative("mods/a.jar"), Some(PathBuf::from("mods").join("a.jar")));
        assert_eq!(safe_relative("config\\x.toml"), Some(PathBuf::from("config").join("x.toml")));
        for bad in ["", "/etc", "../x", "a/../../x", "a//b", "C:/x", "a/con", "a/b:c"] {
            assert!(safe_relative(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn atomic_write_replaces() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x").join("a.json");
        atomic_write(&path, b"1").unwrap();
        atomic_write(&path, b"22").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"22");
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
        assert!(read_limited(&path, 1).is_err());
        assert_eq!(read_limited(&dir.path().join("none"), 10).unwrap(), None);
    }

    #[test]
    fn free_slug_skips_existing() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("pack")).unwrap();
        fs::create_dir(dir.path().join("pack-2")).unwrap();
        assert_eq!(free_slug(dir.path(), "pack"), "pack-3");
        assert_eq!(free_slug(dir.path(), "Новая"), "novaya");
    }

    #[test]
    fn tail_and_redact() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("log.txt");
        fs::write(&path, "first\nsecond\nthird token=abcdefgh123\n").unwrap();
        let tail = read_tail(&path, 30).unwrap();
        assert!(!tail.contains("first"));
        assert!(redact(&tail, &["abcdefgh123"]).contains("[скрыто]"));
    }

    /// Security audit 19.11: Windows device names with a trailing space or superscript digits, and network paths.
    #[test]
    fn reserved_names_and_network_paths() {
        for bad in ["nul .jar", "con .txt", "COM¹.jar", "lpt³", "aux. .x", "NUL"] {
            assert!(reserved_name(bad), "{bad}");
            assert!(!valid_file_name(bad), "{bad}");
        }
        for ok in ["console.jar", "com10.jar", "nullpointer.jar", "COM0.txt"] {
            assert!(!reserved_name(ok), "{ok}");
        }
        for share in [r"\\evil\share\javaw.exe", "//evil/share/javaw.exe", r"\\?\UNC\evil\share\javaw.exe", r"\\.\pipe\x"] {
            assert!(!local_disk_path(Path::new(share)), "{share}");
        }
        // `\\?\C:\…` — локальный диск только в Windows; на Linux строка с `\\` — не путь к диску.
        let locals: &[&str] = if cfg!(windows) {
            &[r"C:\Program Files\Java\bin\javaw.exe", r"\\?\C:\Java\bin\javaw.exe", r"D:\x.mrpack"]
        } else {
            &["/usr/lib/jvm/java-21/bin/java", "relative/x.mrpack"]
        };
        for local in locals {
            assert!(local_disk_path(Path::new(local)), "{local}");
        }
    }
}
