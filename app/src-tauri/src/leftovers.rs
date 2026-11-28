//! Временные папки установщика (`installer/src/leftovers.rs`): установщик не может удалить свой профиль WebView2,
//! пока работает, и больше не запускает для этого скрытый `cmd` с `ping + rd` (Защитник Windows видел в этом
//! самоудаление вредоноса, `Behavior:Win32/DefenseEvasion.A!ml`, 27.11). Он пишет пути в
//! `<папка данных>/cleanup.json`, лаунчер удаляет их при запуске.
//!
//! Файл может подменить любая программа пользователя, поэтому удаляется только папка прямо в %TEMP% с нашим
//! префиксом (`VORDA-Setup-WebView…`, `VORDA-Uninstall-…`), без `..` и без ссылок. Не удалилось (WebView2 ещё
//! держит) — путь остаётся до следующего запуска.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const FILE: &str = "cleanup.json";
const PREFIXES: &[&str] = &["VORDA-Setup-WebView", "VORDA-Uninstall-"];

/// Наша временная папка установщика: прямо в `temp`, имя с нашим префиксом.
pub fn ours(path: &Path, temp: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    path.is_absolute() && path.parent() == Some(temp) && PREFIXES.iter().any(|p| name.starts_with(p)) && !name.contains("..")
}

/// Удалить то, что оставил установщик. Возвращает, сколько путей удалено.
pub fn clean(file: &Path, temp: &Path) -> usize {
    let Some(bytes) = crate::util::read_limited(file, 64 * 1024).ok().flatten() else { return 0 };
    let paths: Vec<PathBuf> = serde_json::from_slice::<Value>(&bytes)
        .ok()
        .map(|v| v["paths"].as_array().into_iter().flatten().filter_map(Value::as_str).map(PathBuf::from).take(32).collect())
        .unwrap_or_default();
    let mut removed = 0;
    let mut left = Vec::new();
    for path in paths.into_iter().filter(|p| ours(p, temp)) {
        // Ссылку (junction) на чужую папку не идём удалять внутрь.
        let gone = match std::fs::symlink_metadata(&path) {
            Err(_) => true,
            // Сама ссылка удаляется, то, на что она ведёт, — нет.
            Ok(m) if crate::util::is_link(&m) => std::fs::remove_dir(&path).or_else(|_| std::fs::remove_file(&path)).is_ok(),
            Ok(m) if m.is_dir() => std::fs::remove_dir_all(&path).is_ok(),
            Ok(_) => std::fs::remove_file(&path).is_ok(),
        };
        if gone {
            removed += 1;
        } else {
            left.push(path.to_string_lossy().into_owned());
        }
    }
    if left.is_empty() {
        let _ = std::fs::remove_file(file);
    } else {
        let _ = crate::util::atomic_write(file, json!({"version": 1, "paths": left}).to_string().as_bytes());
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_only_installer_temp_folders() {
        let temp = tempfile::tempdir().unwrap();
        let t = temp.path();
        let data = tempfile::tempdir().unwrap();
        let file = data.path().join(FILE);
        let web = t.join("VORDA-Setup-WebView-7");
        std::fs::create_dir_all(web.join("EBWebView")).unwrap();
        let mine = t.join("Важное");
        std::fs::create_dir(&mine).unwrap();
        let outside = data.path().join("VORDA-Setup-WebView-9");
        std::fs::create_dir(&outside).unwrap();
        let list = json!({"paths": [web, mine, outside, "relative/VORDA-Uninstall-1", t.join("VORDA-Uninstall-..")]});
        std::fs::write(&file, list.to_string()).unwrap();
        assert_eq!(clean(&file, t), 1);
        assert!(!web.exists(), "профиль WebView установщика удалён");
        assert!(mine.exists() && outside.exists(), "чужое и не из %TEMP% — не трогаем");
        assert!(!file.exists(), "список выполнен — файла нет");
        assert_eq!(clean(&file, t), 0, "без файла ничего не делаем");
    }
}
