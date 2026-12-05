//! «Играть со мной» (docs/handoff/play-link.md): ссылка-приглашение playvorda.ru/i/<код> передаёт сборку «как у друга».
//! Моды едут рецептом (`pack_invite_recipe`, точные jar по SHA-1). Здесь — то, что лежит поверх модов:
//!   * шейдеры и ресурспаки — только те, что нашлись на Modrinth по SHA-1 файла (проект + SHA-1: гость скачает ровно
//!     этот файл с Modrinth). Файлы с диска друга не передаются никогда — ни свои архивы, ни чужие моды;
//!   * выбранный шейдер (OptiFine — optionsshaders.txt, Iris/Oculus — config/*.properties) и порядок ресурспаков
//!     (options.txt `resourcePacks`). Графику (дальность, качество) не переносим: у друга может быть слабый ПК;
//!   * размер сборки — для «· N МБ» в приглашении.
//! У гостя `pack_extras_apply` лишь выбирает уже поставленные файлы: имя сверяется с папкой сборки, чужие пути не пройдут.
use crate::content::{self, ContentKind};
use crate::net;
use crate::util::{self, Res};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

type CoreState<'a> = tauri::State<'a, Arc<crate::Core>>;

/// Не больше стольких шейдеров и ресурспаков в приглашении (столько же принимает сайт, lib/invite-links.mjs).
pub const MAX_ITEMS: usize = 40;
/// Где игра хранит выбранный шейдер: OptiFine, Iris, Oculus.
const SHADER_FILES: [&str; 3] = ["optionsshaders.txt", "config/iris.properties", "config/oculus.properties"];
/// Встроенные ресурспаки игры и загрузчиков — их можно перечислять без файла.
const BUILTIN_PACKS: [&str; 6] = ["vanilla", "fabric", "mod_resources", "programmer_art", "high_contrast", "builtin/legacy"];

/// Имя файла шейдера или ресурспака: один уровень, без особых символов, не длиннее 120 знаков.
pub fn clean_name(name: &str) -> Option<&str> {
    let bad = |c: char| c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '[' | ']' | ',');
    (!name.trim().is_empty() && name.len() <= 120 && name != "." && name != ".." && !name.chars().any(bad)).then_some(name)
}

/// Значение `ключ=значение` из .properties / optionsshaders.txt (с разбором `\uXXXX` и `\x`).
fn prop(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let line = line.trim_start_matches('\u{feff}').trim_start();
        let rest = line.strip_prefix(key)?.trim_start();
        let value = rest.strip_prefix('=').or_else(|| rest.strip_prefix(':'))?;
        java_unescape(value.trim())
    })
}

fn java_unescape(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            'u' => {
                let hex: String = chars.by_ref().take(4).collect();
                let unit = u16::from_str_radix(&hex, 16).ok()?;
                out.push(char::from_u32(unit as u32)?);
            }
            other => out.push(other),
        }
    }
    Some(out)
}

/// Для .properties (Java читает их в ISO-8859-1): всё вне ASCII — `\uXXXX`.
fn java_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            let mut buf = [0u16; 2];
            for unit in c.encode_utf16(&mut buf) {
                out.push_str(&format!("\\u{unit:04X}"));
            }
        }
    }
    out
}

/// Выбранный в сборке шейдер (имя файла или папки в shaderpacks), если он включён.
pub fn selected_shader(dir: &Path) -> Option<String> {
    for rel in SHADER_FILES {
        let Ok(text) = std::fs::read_to_string(dir.join(rel)) else { continue };
        if rel != SHADER_FILES[0] && prop(&text, "enableShaders").is_some_and(|v| v.eq_ignore_ascii_case("false")) {
            continue;
        }
        let Some(name) = prop(&text, "shaderPack") else { continue };
        if name.is_empty() || name.eq_ignore_ascii_case("OFF") || name.eq_ignore_ascii_case("(internal)") {
            continue;
        }
        if clean_name(&name).is_some() && dir.join("shaderpacks").join(&name).exists() {
            return Some(name);
        }
    }
    None
}

/// Порядок ресурспаков из options.txt: встроенные — как есть, `file/<имя>` — только с файлом в resourcepacks.
pub fn resource_packs(dir: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(dir.join("options.txt")) else { return Vec::new() };
    let Some(raw) = text.lines().find_map(|l| l.strip_prefix("resourcePacks:")) else { return Vec::new() };
    let list: Vec<String> = serde_json::from_str(raw.trim()).unwrap_or_default();
    filter_packs(dir, &list)
}

fn filter_packs(dir: &Path, list: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for entry in list.iter().take(MAX_ITEMS) {
        let keep = match entry.strip_prefix("file/") {
            Some(name) => clean_name(name).is_some() && dir.join("resourcepacks").join(name).exists(),
            None => BUILTIN_PACKS.contains(&entry.as_str()),
        };
        if keep && !out.contains(entry) {
            out.push(entry.clone());
        }
    }
    out
}

/// Что лежит в папке (для приглашения): включённые шейдеры и ресурспаки (вид, имя, файл, SHA-1) и размер всей сборки.
fn local_extras(dir: &Path) -> (Vec<(&'static str, String, String, String)>, u64) {
    let mut files = Vec::new();
    let mut bytes = 0u64;
    for kind in [ContentKind::Mods, ContentKind::Shaderpacks, ContentKind::Resourcepacks] {
        for item in content::list(dir, kind).unwrap_or_default().into_iter().filter(|i| i.enabled) {
            bytes = bytes.saturating_add(item.size_bytes);
            if kind == ContentKind::Mods || files.len() >= MAX_ITEMS || clean_name(&item.file).is_none() {
                continue;
            }
            let path = dir.join(kind.folder()).join(&item.file);
            // папка-шейдер (не архив) на Modrinth не найдётся — её друг поставит сам
            if !path.is_file() {
                continue;
            }
            if let Some(sha1) = util::sha1_file(&path) {
                let label = if kind == ContentKind::Shaderpacks { "shader" } else { "resourcepack" };
                files.push((label, item.name, item.file, sha1));
            }
        }
    }
    (files, bytes)
}

/// Проекты Modrinth по SHA-1 файлов (тот же запрос, что у «Поделиться сборкой»).
async fn modrinth_projects(hashes: &[String]) -> HashMap<String, String> {
    let mut found = HashMap::new();
    for chunk in hashes.chunks(100) {
        let request = net::client().post("https://api.modrinth.com/v2/version_files").json(&json!({"hashes": chunk, "algorithm": "sha1"})).timeout(std::time::Duration::from_secs(40));
        let Ok(response) = request.send().await else { break };
        if !response.status().is_success() {
            continue;
        }
        let data: Value = response.json().await.unwrap_or_default();
        for (hash, version) in data.as_object().into_iter().flatten() {
            if let Some(project) = version["project_id"].as_str().filter(|p| (6..=12).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric())) {
                found.insert(hash.clone(), project.to_string());
            }
        }
    }
    found
}

/// Шейдеры, ресурспаки, выбор шейдера и порядок ресурспаков сборки — для `POST invite-links` (поле `extras`).
/// `manual` — файлы, которых нет на Modrinth: друг их не получит (показываем зовущему честно).
pub async fn extras(dir: std::path::PathBuf) -> Res<Value> {
    let d = dir.clone();
    let (files, bytes, shader, packs) = tauri::async_runtime::spawn_blocking(move || {
        let (files, bytes) = local_extras(&d);
        (files, bytes, selected_shader(&d), resource_packs(&d))
    })
    .await
    .map_err(|_| "Операция прервалась.".to_string())?;
    let hashes: Vec<String> = files.iter().map(|f| f.3.clone()).collect();
    let found = if hashes.is_empty() { HashMap::new() } else { modrinth_projects(&hashes).await };
    let mut items = Vec::new();
    let mut manual = Vec::new();
    for (kind, name, file, sha1) in &files {
        match found.get(sha1) {
            Some(project) => items.push(json!({"kind": kind, "projectId": project, "sha1": sha1, "name": name.chars().take(80).collect::<String>(), "file": file})),
            None => manual.push(file.clone()),
        }
    }
    Ok(json!({"items": items, "manual": manual, "shader": shader, "resourcePacks": packs, "sizeMb": bytes.div_ceil(1024 * 1024)}))
}

/// У гостя после установки: выбрать шейдер друга и включить его ресурспаки — только то, что уже лежит в сборке.
pub fn apply(dir: &Path, shader: Option<&str>, packs: &[String]) -> Res<Value> {
    let mut shader_set = false;
    if let Some(name) = shader.and_then(clean_name).filter(|n| dir.join("shaderpacks").join(n).exists()) {
        for rel in SHADER_FILES {
            let path = dir.join(rel);
            // OptiFine — всегда (файл в корне сборки), Iris/Oculus — если их файл настроек уже есть или стоит сам мод
            let loader_file = rel != SHADER_FILES[0];
            if loader_file && !path.exists() && !has_mod(dir, if rel.contains("iris") { "iris" } else { "oculus" }) {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            let mut next = with_prop(&text, "shaderPack", &java_escape(name));
            if loader_file {
                next = with_prop(&next, "enableShaders", "true");
            }
            util::atomic_write(&path, next.as_bytes())?;
            shader_set = true;
        }
    }
    let packs = filter_packs(dir, packs);
    if packs.iter().any(|p| p.starts_with("file/")) {
        crate::game::set_option(dir, "resourcePacks", &serde_json::to_string(&packs).unwrap_or_else(|_| "[]".into()));
    }
    Ok(json!({"shader": shader_set, "resourcePacks": packs.len()}))
}

fn has_mod(dir: &Path, word: &str) -> bool {
    content::list(dir, ContentKind::Mods).unwrap_or_default().iter().any(|i| i.enabled && i.file.to_ascii_lowercase().contains(word))
}

/// `ключ=значение` в тексте .properties: заменить строку ключа или дописать в конец.
fn with_prop(text: &str, key: &str, value: &str) -> String {
    let mut found = false;
    let mut lines: Vec<String> = text
        .lines()
        .map(|line| {
            let bare = line.trim_start_matches('\u{feff}').trim_start();
            let is_key = bare.strip_prefix(key).is_some_and(|rest| rest.trim_start().starts_with('=') || rest.trim_start().starts_with(':'));
            if is_key && !found {
                found = true;
                format!("{key}={value}")
            } else {
                line.to_string()
            }
        })
        .collect();
    if !found {
        lines.push(format!("{key}={value}"));
    }
    lines.join("\n") + "\n"
}

#[tauri::command]
pub async fn pack_extras(core: CoreState<'_>, slug: String) -> Res<Value> {
    let dir = crate::library::instance_dir(&core.layout()?, &slug)?;
    extras(dir).await
}

#[tauri::command]
pub async fn pack_extras_apply(core: CoreState<'_>, slug: String, shader: Option<String>, resource_packs: Option<Vec<String>>) -> Res<Value> {
    let core = core.inner().clone();
    if core.game.running_slug().as_deref() == Some(slug.as_str()) {
        return Err("Сначала закрой игру с этой сборкой.".into());
    }
    let dir = crate::library::instance_dir(&core.layout()?, &slug)?;
    let packs = resource_packs.unwrap_or_default();
    tauri::async_runtime::spawn_blocking(move || apply(&dir, shader.as_deref(), &packs)).await.map_err(|_| "Операция прервалась.".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_one_level_and_plain() {
        assert_eq!(clean_name("Complementary_r5.2.zip"), Some("Complementary_r5.2.zip"));
        assert_eq!(clean_name("Шейдер мечты.zip"), Some("Шейдер мечты.zip"));
        for bad in ["", " ", "..", "../evil.zip", "a\\b.zip", "C:x.zip", "a\"b", "x,y.zip", "[x].zip", "a\nb"] {
            assert_eq!(clean_name(bad), None, "{bad:?}");
        }
        assert_eq!(clean_name(&"a".repeat(121)), None);
    }

    #[test]
    fn shader_choice_is_read_from_optifine_and_iris() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("shaderpacks")).unwrap();
        std::fs::create_dir_all(d.join("config")).unwrap();
        assert_eq!(selected_shader(d), None);
        std::fs::write(d.join("optionsshaders.txt"), "shaderPack=OFF\n").unwrap();
        assert_eq!(selected_shader(d), None, "OFF — без шейдера");
        // Iris выключен — его выбор не считается
        std::fs::write(d.join("shaderpacks").join("BSL v8.zip"), b"zip").unwrap();
        std::fs::write(d.join("config").join("iris.properties"), "#Iris\nenableShaders=false\nshaderPack=BSL v8.zip\n").unwrap();
        assert_eq!(selected_shader(d), None);
        std::fs::write(d.join("config").join("iris.properties"), "enableShaders=true\nshaderPack=BSL v8.zip\n").unwrap();
        assert_eq!(selected_shader(d).as_deref(), Some("BSL v8.zip"));
        // файла нет — не выбор (не тащим в приглашение то, чего нет)
        std::fs::write(d.join("config").join("iris.properties"), "shaderPack=Gone.zip\n").unwrap();
        assert_eq!(selected_shader(d), None);
        // \\u-экранирование Java
        std::fs::write(d.join("shaderpacks").join("Ш.zip"), b"zip").unwrap();
        std::fs::write(d.join("optionsshaders.txt"), "shaderPack=\\u0428.zip\n").unwrap();
        assert_eq!(selected_shader(d).as_deref(), Some("Ш.zip"));
    }

    #[test]
    fn resource_packs_keep_order_and_drop_strangers() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("resourcepacks")).unwrap();
        std::fs::write(d.join("resourcepacks").join("Faithful.zip"), b"zip").unwrap();
        std::fs::write(d.join("options.txt"), "version:3465\nresourcePacks:[\"vanilla\",\"file/Faithful.zip\",\"file/Missing.zip\",\"file/../x.zip\",\"weird:thing\"]\nlang:ru_ru\n").unwrap();
        assert_eq!(resource_packs(d), vec!["vanilla".to_string(), "file/Faithful.zip".to_string()]);
    }

    #[test]
    fn apply_sets_only_files_that_are_there() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("shaderpacks")).unwrap();
        std::fs::create_dir_all(d.join("resourcepacks")).unwrap();
        std::fs::write(d.join("shaderpacks").join("Ш.zip"), b"zip").unwrap();
        std::fs::write(d.join("resourcepacks").join("Faithful.zip"), b"zip").unwrap();
        std::fs::write(d.join("options.txt"), "version:3465\nlang:ru_ru\n").unwrap();
        // чужой путь и несуществующий файл — ничего не пишем
        let r = apply(d, Some("../../evil.zip"), &["file/Nope.zip".to_string()]).unwrap();
        assert_eq!(r["shader"], false);
        assert!(!d.join("optionsshaders.txt").exists());
        assert!(!std::fs::read_to_string(d.join("options.txt")).unwrap().contains("resourcePacks"));
        // свои файлы — выбираются; Iris без мода и без файла настроек не трогаем
        let r = apply(d, Some("Ш.zip"), &["vanilla".to_string(), "file/Faithful.zip".to_string()]).unwrap();
        assert_eq!(r["shader"], true);
        assert_eq!(std::fs::read_to_string(d.join("optionsshaders.txt")).unwrap(), "shaderPack=\\u0428.zip\n");
        assert!(!d.join("config").join("iris.properties").exists());
        let options = std::fs::read_to_string(d.join("options.txt")).unwrap();
        assert!(options.contains("resourcePacks:[\"vanilla\",\"file/Faithful.zip\"]") && options.contains("lang:ru_ru"));
        // файл Iris есть — ключ заменяется, остальные строки на месте
        std::fs::create_dir_all(d.join("config")).unwrap();
        std::fs::write(d.join("config").join("iris.properties"), "#Iris\nmaxShadowRenderDistance=32\nshaderPack=\nenableShaders=false\n").unwrap();
        apply(d, Some("Ш.zip"), &[]).unwrap();
        let iris = std::fs::read_to_string(d.join("config").join("iris.properties")).unwrap();
        assert_eq!(iris, "#Iris\nmaxShadowRenderDistance=32\nshaderPack=\\u0428.zip\nenableShaders=true\n");
        assert_eq!(selected_shader(d).as_deref(), Some("Ш.zip"));
    }
}
