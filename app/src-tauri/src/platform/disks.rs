//! Места под игровые данные на macOS и Linux (на Windows — буквы дисков в storage.rs).
//! Домашняя папка и подключённые тома: `/Volumes/*` (macOS), `/media/$USER/*`, `/run/media/$USER/*`, `/mnt/*` (Linux).
use std::path::{Path, PathBuf};

/// Свободно байт на томе, где лежит `path`.
pub fn free_space(path: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c_path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: statvfs заполняет структуру по указателю; путь завершён нулём.
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) } != 0 {
        return None;
    }
    #[allow(clippy::unnecessary_cast)]
    Some(stat.f_bavail as u64 * stat.f_frsize as u64)
}

/// (корень, подпись, свободно байт).
pub fn places() -> Vec<(PathBuf, String, u64)> {
    let mut roots: Vec<(PathBuf, String)> = Vec::new();
    if let Some(home) = super::paths::home() {
        roots.push((home, "Домашняя папка".into()));
    }
    let user = std::env::var("USER").unwrap_or_default();
    let parents: Vec<PathBuf> = if cfg!(target_os = "macos") {
        vec![PathBuf::from("/Volumes")]
    } else {
        let mut list = vec![PathBuf::from("/mnt")];
        if !user.is_empty() && !user.contains('/') {
            list.insert(0, Path::new("/run/media").join(&user));
            list.insert(0, Path::new("/media").join(&user));
        }
        list
    };
    for parent in parents {
        let Ok(entries) = std::fs::read_dir(&parent) else { continue };
        let mut found: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            // Ссылки пропускаем: на macOS загрузочный том в /Volumes — ссылка на «/».
            .filter(|p| crate::util::real_dir(p))
            .filter(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')))
            .collect();
        found.sort();
        for path in found {
            let label = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            roots.push((path, label));
        }
    }
    roots
        .into_iter()
        .filter_map(|(root, label)| {
            let free = free_space(&root)?;
            Some((root, label, free))
        })
        .collect()
}
