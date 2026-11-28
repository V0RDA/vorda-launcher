//! Скриншоты сборок (F2 в игре → `instances/<сборка>/screenshots/*.png`) для Музея (docs/features/museum.md §9).
//!
//! Ядро только находит и читает файлы: обрезка и пережатие в JPEG — в интерфейсе (canvas), загрузка — `vorda_api`
//! (`POST museum/media`, сайт пересобирает JPEG без метаданных). Читается только `*.png` из папки `screenshots`
//! известной сборки: без путей из интерфейса, ссылок и файлов больше 40 МБ.
use crate::{runtime::Layout, util, Core, Res};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;
use tauri::State;

const FOLDER: &str = "screenshots";
const MAX_BYTES: u64 = 40 * 1024 * 1024;
const MAX_LIST: usize = 400;

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Shot {
    /// `<сборка>/<файл>` — так же, как у снимков Музея.
    pub id: String,
    pub pack: String,
    pub pack_name: String,
    pub file: String,
    pub bytes: u64,
    pub width: u32,
    pub height: u32,
    pub taken_at: u64,
}

/// Имя файла скриншота: как пишет игра (`2026-11-27_18.45.02.png`, `…_2.png`) и разумные ручные имена.
pub fn valid_name(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".png") else { return false };
    (1..=120).contains(&stem.len())
        && !stem.starts_with('.')
        // Точка или пробел в конце имени Windows молча отбрасывает — такой файл указывал бы на другой.
        && !stem.ends_with(['.', ' '])
        && stem.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-. ()".contains(&b))
        && !stem.contains("..")
}

/// Ширина и высота из IHDR; `None` — не PNG.
pub fn png_size(head: &[u8]) -> Option<(u32, u32)> {
    if head.len() < 24 || &head[..8] != b"\x89PNG\r\n\x1a\n" || &head[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes([head[16], head[17], head[18], head[19]]);
    let h = u32::from_be_bytes([head[20], head[21], head[22], head[23]]);
    (w > 0 && h > 0 && w <= 16384 && h <= 16384).then_some((w, h))
}

fn head_of(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut b = vec![0u8; 24];
    fs::File::open(path).ok()?.read_exact(&mut b).ok()?;
    Some(b)
}

fn pack_name(dir: &Path, slug: &str) -> String {
    crate::library::read_manifest(dir)
        .ok()
        .and_then(|m| m.get("name").and_then(|n| n.as_str()).map(|n| util::clean_text(n, 80)))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| slug.to_string())
}

pub fn list(layout: &Layout) -> Vec<Shot> {
    let mut found: Vec<(u64, String, String, PathBuf, u64)> = Vec::new();
    let mut names = std::collections::HashMap::new();
    let Ok(packs) = fs::read_dir(layout.instances()) else { return Vec::new() };
    for pack in packs.flatten().take(1000) {
        let Some(slug) = pack.file_name().to_str().map(str::to_string) else { continue };
        let dir = pack.path().join(FOLDER);
        if !util::valid_slug(&slug) || !util::real_dir(&dir) {
            continue;
        }
        let Ok(files) = fs::read_dir(&dir) else { continue };
        for f in files.flatten().take(5000) {
            let Some(name) = f.file_name().to_str().map(str::to_string) else { continue };
            let Ok(meta) = fs::symlink_metadata(f.path()) else { continue };
            if !valid_name(&name) || !meta.is_file() || meta.len() > MAX_BYTES || meta.len() < 64 {
                continue;
            }
            let at = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
            names.entry(slug.clone()).or_insert_with(|| pack_name(&pack.path(), &slug));
            found.push((at, slug.clone(), name, f.path(), meta.len()));
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.2.cmp(&a.2)));
    found
        .into_iter()
        .take(MAX_LIST)
        .filter_map(|(at, slug, file, path, bytes)| {
            let (width, height) = png_size(&head_of(&path)?)?;
            Some(Shot { id: format!("{slug}/{file}"), pack_name: names.get(&slug).cloned().unwrap_or_default(), pack: slug, file, bytes, width, height, taken_at: at })
        })
        .collect()
}

fn path_of(layout: &Layout, id: &str) -> Res<PathBuf> {
    let (slug, file) = id.split_once('/').ok_or("Скриншот не найден.")?;
    if !util::valid_slug(slug) || !valid_name(file) {
        return Err("Скриншот не найден.".into());
    }
    let dir = layout.instances().join(slug).join(FOLDER);
    let path = dir.join(file);
    if !util::real_dir(&dir) || !util::real_file(&path) {
        return Err("Скриншот не найден.".into());
    }
    Ok(path)
}

pub fn read(layout: &Layout, id: &str) -> Res<Vec<u8>> {
    let bytes = util::read_limited(&path_of(layout, id)?, MAX_BYTES)?.ok_or("Скриншот не найден.")?;
    png_size(&bytes).ok_or("Это не скриншот игры (PNG).")?;
    Ok(bytes)
}

type CoreState<'a> = State<'a, Arc<Core>>;

/// Скриншоты всех сборок, новые сначала (до 400).
#[tauri::command]
pub async fn shots_list(core: CoreState<'_>) -> Res<Vec<Shot>> {
    if !crate::museum::ENABLED {
        return Err(crate::voice::OFF.into());
    }
    let core = core.inner().clone();
    crate::blocking(move || Ok(list(&core.layout()?))).await
}

/// Байты PNG — интерфейсу в `blob:` (CSP не меняется).
#[tauri::command]
pub async fn shots_read(core: CoreState<'_>, id: String) -> Res<tauri::ipc::Response> {
    if !crate::museum::ENABLED {
        return Err(crate::voice::OFF.into());
    }
    let core = core.inner().clone();
    crate::blocking(move || Ok(tauri::ipc::Response::new(read(&core.layout()?, &id)?))).await
}

/// «Показать в папке».
#[tauri::command]
pub async fn shots_reveal(core: CoreState<'_>, id: String) -> Res<()> {
    if !crate::museum::ENABLED {
        return Err(crate::voice::OFF.into());
    }
    let core = core.inner().clone();
    crate::blocking(move || reveal(&path_of(&core.layout()?, &id)?)).await
}

fn reveal(file: &Path) -> Res<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Путь — из папки сборки, проверенный path_of: кавычек в путях Windows не бывает.
        let arg = format!("/select,\"{}\"", file.display());
        return std::process::Command::new("explorer.exe").raw_arg(arg).spawn().map(|_| ()).map_err(|_| "Не удалось открыть Проводник.".into());
    }
    #[cfg(not(windows))]
    crate::system::open_folder(file.parent().ok_or("Скриншот не найден.")?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_from_the_game_pass_and_tricks_do_not() {
        for ok in ["2026-11-27_18.45.02.png", "2026-11-27_18.45.02_2.png", "my shot (1).png"] {
            assert!(valid_name(ok), "{ok}");
        }
        for bad in ["../x.png", "a/b.png", "a\\b.png", ".png", ".hidden.png", "x.png.exe", "x.jpg", "con..png"] {
            assert!(!valid_name(bad), "{bad}");
        }
    }

    #[test]
    fn png_header_gives_size() {
        let mut h = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        h.extend_from_slice(&1920u32.to_be_bytes());
        h.extend_from_slice(&1080u32.to_be_bytes());
        assert_eq!(png_size(&h), Some((1920, 1080)));
        assert_eq!(png_size(b"GIF89a................................"), None);
    }
}
