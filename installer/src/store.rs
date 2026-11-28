//! Файлы состояния: `game-storage.json` (передача выбранного диска ядру лаунчера) и `install.json`.

use crate::layout::{self, Env};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Формат, который ждёт хранилище ядра (предложение для docs/BRIDGE.md):
/// `%APPDATA%\ru.playvorda.launcher\game-storage.json`.
/// Имя и ключ `root` совпадают со старым Electron-лаунчером, поэтому старый код чтения тоже его поймёт.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GameStorage {
    pub schema: u32,
    /// Абсолютный путь к корню игровых данных.
    pub root: PathBuf,
    /// Кто записал: "installer" | "launcher".
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub created_at: u64,
}

pub fn read_storage(env: &Env) -> Option<GameStorage> {
    let raw = fs::read(env.storage_file()).ok()?;
    let value: serde_json::Value = serde_json::from_slice(&raw).ok()?;
    // Старый формат — просто {"root": "..."} без schema.
    let root = PathBuf::from(value.get("root")?.as_str()?);
    if !root.is_absolute() {
        return None;
    }
    Some(GameStorage {
        schema: value.get("schema").and_then(|v| v.as_u64()).unwrap_or(1) as u32,
        root,
        source: value.get("source").and_then(|v| v.as_str()).unwrap_or("").into(),
        created_at: value.get("createdAt").and_then(|v| v.as_u64()).unwrap_or(0),
    })
}

/// Атомарная запись: временный файл + переименование. Полузаписанный JSON ядро не увидит.
pub fn write_json(path: &Path, value: &impl Serialize) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension(format!("tmp-{}", std::process::id()));
    fs::write(&temp, serde_json::to_vec_pretty(value).map_err(std::io::Error::other)?)?;
    fs::rename(&temp, path).inspect_err(|_| {
        let _ = fs::remove_file(&temp);
    })
}

/// Маркер «эту папку данных создал VORDA» — без него полное удаление папку не тронет.
pub fn mark_storage(dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let marker = dir.join(layout::STORAGE_MARKER);
    if !marker.exists() {
        fs::write(&marker, br#"{"schema":1,"createdBy":"installer"}"#)?;
        hide(&marker);
    }
    Ok(())
}

pub fn is_marked_storage(dir: &Path) -> bool {
    dir.join(layout::STORAGE_MARKER).is_file()
}

#[cfg(windows)]
fn hide(path: &Path) {
    use windows_sys::Win32::Storage::FileSystem::{SetFileAttributesW, FILE_ATTRIBUTE_HIDDEN};
    unsafe { SetFileAttributesW(crate::win::wide(path).as_ptr(), FILE_ATTRIBUTE_HIDDEN) };
}
#[cfg(not(windows))]
fn hide(_: &Path) {}

/// Что делать с хранилищем при установке в `root`.
/// Уже выбранное пользователем хранилище не перезаписываем — даже если диск сейчас отключён
/// (подключит — данные найдутся). Новый файл пишем, только если его нет или он испорчен.
pub fn ensure_storage(env: &Env, root: &Path) -> std::io::Result<GameStorage> {
    if let Some(existing) = read_storage(env) {
        return Ok(existing);
    }
    let data = layout::data_dir(root);
    mark_storage(&data)?;
    let storage = GameStorage { schema: 1, root: data, source: "installer".into(), created_at: now_ms() };
    write_json(&env.storage_file(), &storage)?;
    Ok(storage)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub desktop: bool,
    pub start_menu: bool,
    pub autostart: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { desktop: true, start_menu: true, autostart: false }
    }
}

/// `<корень>\install.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub schema: u32,
    pub version: String,
    pub app_exe: String,
    pub options: Options,
    pub installed_at: u64,
}

pub fn read_record(root: &Path) -> Option<Record> {
    serde_json::from_slice(&fs::read(root.join(layout::RECORD)).ok()?).ok()
}

/// Уже установленная копия.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Existing {
    pub root: PathBuf,
    pub version: String,
    pub options: Options,
}

/// Ищем установку: сначала запись в «Программах и компонентах», затем `install.json` в корне.
#[cfg(windows)]
pub fn find_existing(env: &Env) -> Option<Existing> {
    let root = PathBuf::from(crate::win::reg_get_str(&env.uninstall_key, "InstallLocation")?);
    existing_at(&root).or_else(|| {
        let version = crate::win::reg_get_str(&env.uninstall_key, "DisplayVersion").unwrap_or_default();
        layout::app_dir(&root).is_dir().then(|| Existing { root: root.clone(), version, options: Options::default() })
    })
}

pub fn existing_at(root: &Path) -> Option<Existing> {
    let record = read_record(root)?;
    layout::app_dir(root).join(&record.app_exe).is_file().then(|| Existing { root: root.to_path_buf(), version: record.version, options: record.options })
}

/// Сравнение версий вида 2.0.10 > 2.0.9; хвост `-beta` считается младше релиза.
pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let split = |v: &str| {
        let (core, pre) = v.split_once('-').map(|(c, p)| (c.to_string(), Some(p.to_string()))).unwrap_or((v.to_string(), None));
        let nums: Vec<u64> = core.split('.').map(|p| p.parse().unwrap_or(0)).collect();
        (nums, pre)
    };
    let (mut na, pa) = split(a);
    let (mut nb, pb) = split(b);
    let len = na.len().max(nb.len());
    na.resize(len, 0);
    nb.resize(len, 0);
    na.cmp(&nb).then_with(|| match (pa, pb) {
        (None, None) => std::cmp::Ordering::Equal,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (Some(_), None) => std::cmp::Ordering::Less,
        (Some(x), Some(y)) => x.cmp(&y),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering::*;

    #[test]
    fn storage_is_written_once_and_respected() {
        let tmp = tempfile::tempdir().unwrap();
        let env = layout::test_env(tmp.path());
        let root = tmp.path().join("D").join("VORDA");
        let first = ensure_storage(&env, &root).unwrap();
        assert_eq!(first.root, root.join("data"));
        assert!(is_marked_storage(&first.root));
        // Повторная установка в другую папку не перетирает выбор.
        let second = ensure_storage(&env, &tmp.path().join("E").join("VORDA")).unwrap();
        assert_eq!(second.root, first.root);
        let json: serde_json::Value = serde_json::from_slice(&fs::read(env.storage_file()).unwrap()).unwrap();
        assert_eq!(json["schema"], 1);
        assert_eq!(json["source"], "installer");
        assert!(json["root"].as_str().unwrap().ends_with("data"));
    }

    #[test]
    fn old_electron_format_is_understood() {
        let tmp = tempfile::tempdir().unwrap();
        let env = layout::test_env(tmp.path());
        let old = tmp.path().join("old-data");
        fs::create_dir_all(env.storage_file().parent().unwrap()).unwrap();
        fs::write(env.storage_file(), serde_json::json!({"root": old}).to_string()).unwrap();
        let read = read_storage(&env).unwrap();
        assert_eq!(read.root, old);
        assert_eq!(ensure_storage(&env, &tmp.path().join("X")).unwrap().root, old);
    }

    #[test]
    fn broken_storage_file_is_replaced() {
        let tmp = tempfile::tempdir().unwrap();
        let env = layout::test_env(tmp.path());
        fs::create_dir_all(env.storage_file().parent().unwrap()).unwrap();
        fs::write(env.storage_file(), b"{\"root\": \"relative\\\\x\"}").unwrap();
        let root = tmp.path().join("VORDA");
        assert_eq!(ensure_storage(&env, &root).unwrap().root, root.join("data"));
    }

    #[test]
    fn versions_compare_numerically() {
        assert_eq!(compare_versions("2.0.10", "2.0.9"), Greater);
        assert_eq!(compare_versions("2.0", "2.0.0"), Equal);
        assert_eq!(compare_versions("2.1.0-beta", "2.1.0"), Less);
        assert_eq!(compare_versions("1.9.9", "2.0.0"), Less);
    }
}
