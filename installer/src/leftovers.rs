//! Временные папки установщика, которые он не может удалить сам, пока работает (профиль WebView2, копия
//! деинсталлятора в %TEMP%).
//!
//! Раньше их удалял скрытый `cmd.exe` с `ping 127.0.0.1 -n 4 & rd /s /q …` уже после выхода. Это классический приём
//! самоудаления вредоносов, и Защитник Windows помечал установщик как `Behavior:Win32/DefenseEvasion.A!ml`
//! (27.11). Теперь скрытых команд нет:
//! - установщик дописывает пути в `%APPDATA%\ru.playvorda.launcher\cleanup.json`, лаунчер удаляет их при запуске
//!   (`app/src-tauri/src/leftovers.rs`, те же правила);
//! - каждый запуск установщика сам убирает старые `VORDA-Setup-WebView*` и `VORDA-Uninstall-*` в %TEMP%;
//! - после удаления VORDA копия деинсталлятора остаётся в %TEMP% до следующей установки или очистки диска Windows.
//!
//! Удаляется только то, что лежит прямо в %TEMP% и называется по нашим префиксам: файл можно подменить,
//! но через него не удалить чужую папку.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const FILE: &str = "cleanup.json";
pub const PREFIXES: &[&str] = &["VORDA-Setup-WebView", "VORDA-Uninstall-"];
const MAX_PATHS: usize = 32;

/// Наша временная папка: прямо в `temp`, имя с нашим префиксом, без `..`.
pub fn ours(path: &Path, temp: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    path.parent() == Some(temp) && PREFIXES.iter().any(|p| name.starts_with(p)) && !name.contains("..")
}

/// Дописать пути в список (только наши; повторы не пишутся; не больше 32).
pub fn remember(file: &Path, paths: &[PathBuf], temp: &Path) -> std::io::Result<()> {
    let mut list = read(file);
    for p in paths.iter().filter(|p| ours(p, temp)) {
        let s = p.to_string_lossy().into_owned();
        if !list.contains(&s) {
            list.push(s);
        }
    }
    if list.is_empty() {
        return Ok(());
    }
    let start = list.len().saturating_sub(MAX_PATHS);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(file, json!({"version": 1, "paths": &list[start..]}).to_string())
}

fn read(file: &Path) -> Vec<String> {
    std::fs::read(file)
        .ok()
        .filter(|b| b.len() <= 64 * 1024)
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .map(|v| v["paths"].as_array().into_iter().flatten().filter_map(|p| p.as_str().map(str::to_owned)).collect())
        .unwrap_or_default()
}

/// Убрать старые временные папки установщика в `temp`, кроме `keep` (свои живые). Занятые просто не удалятся.
pub fn sweep(temp: &Path, keep: &[PathBuf]) {
    let Ok(entries) = std::fs::read_dir(temp) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if ours(&path, temp) && !keep.iter().any(|k| k == &path) {
            let _ = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_temp_folders_go_to_the_list() {
        let temp = tempfile::tempdir().unwrap();
        let t = temp.path();
        let file = t.join("data").join(FILE);
        let web = t.join("VORDA-Setup-WebView-42");
        remember(&file, &[web.clone(), t.join("Documents"), PathBuf::from(r"C:\Windows"), t.join("x").join("VORDA-Uninstall-1")], t).unwrap();
        remember(&file, std::slice::from_ref(&web), t).unwrap();
        assert_eq!(read(&file), vec![web.to_string_lossy().into_owned()], "только своё из %TEMP%, без повторов");
        assert!(!ours(&t.join("VORDA-Uninstall-..x"), t));
    }

    #[test]
    fn sweep_keeps_the_live_folder_and_foreign_ones() {
        let temp = tempfile::tempdir().unwrap();
        let t = temp.path();
        for d in ["VORDA-Setup-WebView-1", "VORDA-Setup-WebView-2", "VORDA-Uninstall-5", "Other"] {
            std::fs::create_dir(t.join(d)).unwrap();
        }
        sweep(t, &[t.join("VORDA-Setup-WebView-2")]);
        assert!(!t.join("VORDA-Setup-WebView-1").exists() && !t.join("VORDA-Uninstall-5").exists());
        assert!(t.join("VORDA-Setup-WebView-2").exists() && t.join("Other").exists());
    }
}
