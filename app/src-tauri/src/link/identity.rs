//! Отпечаток сборки для «Войти к другу»: какая это сборка (каталог, выпуск, версия, загрузчик)
//! и sha256 по модам и скриптам KubeJS — у гостя должна быть та же самая.

use crate::util::{self, Cancel, Res};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
};

const CHANGED: &str = "Файлы сборки изменились во время проверки. Запусти ещё раз.";
const MANIFEST_LIMIT: u64 = 256 * 1024;
const MAX_FILES: usize = 40_000;

fn release_token(value: &str) -> bool {
    (1..=64).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"_.+-".contains(&byte))
}

fn catalog_token(value: &str) -> bool {
    (2..=60).contains(&value.len())
        && value.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// Версия как в `cleanPackIdentity` сайта: `1.x(.y)` или `2x.x(.y)` (26.1, 26.2.1 …).
fn identity_version(minecraft: &str) -> bool {
    let parts = minecraft.split('.').collect::<Vec<_>>();
    (2..=3).contains(&parts.len())
        && (parts[0] == "1"
            || (parts[0].len() == 2 && parts[0].starts_with('2') && parts[0].bytes().all(|b| b.is_ascii_digit())))
        && parts[1..].iter().all(|part| (1..=2).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit()))
}

/// То же, что `packRef` + проверка `cleanPackIdentity` в public/shared/pack-identity.mjs.
fn ref_of(slug: &str, manifest: &Value) -> Option<Value> {
    let minecraft = manifest["minecraft"].as_str()?;
    if !identity_version(minecraft) {
        return None;
    }
    let kind = match manifest["source"].as_str() {
        Some("curseforge") => Some("cf"),
        Some("modrinth") => Some("mr"),
        _ => None,
    };
    let scalar = |value: &Value| value.as_str().map(str::to_owned).or_else(|| value.as_u64().map(|id| id.to_string()));
    let local_catalog: String =
        format!("local-{}", slug.to_ascii_lowercase().replace(|c: char| !c.is_ascii_alphanumeric() && c != '-', "-"))
            .chars()
            .take(60)
            .collect();
    let from_project = kind
        .zip(
            scalar(&manifest["projectId"])
                .filter(|id| (1..=20).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_alphanumeric())),
        )
        .map(|(kind, id)| format!("{kind}-{}", id.to_ascii_lowercase()));
    let catalog = manifest["catalogId"]
        .as_str()
        .filter(|id| !id.is_empty())
        .or(from_project.as_deref())
        .unwrap_or(&local_catalog);
    let from_file = kind
        .zip(
            scalar(&manifest["fileId"])
                .filter(|value| release_token(value) && value.len() <= 40 && !value.contains('+')),
        )
        .map(|(kind, id)| format!("{kind}-{id}"));
    let release = manifest["releaseId"]
        .as_str()
        .filter(|id| !id.is_empty())
        .or(from_file.as_deref())
        .or_else(|| manifest["version"].as_str().filter(|version| release_token(version)))
        .unwrap_or("local");
    let loader = manifest["loader"].as_str().filter(|loader| !loader.is_empty()).unwrap_or("vanilla");
    if !catalog_token(catalog)
        || !release_token(release)
        || (loader != "vanilla"
            && !loader.split_once('-').is_some_and(|(kind, version)| {
                matches!(kind, "forge" | "fabric" | "neoforge" | "quilt")
                    && version.len() <= 60
                    && release_token(version)
            }))
    {
        return None;
    }
    let name = manifest["name"]
        .as_str()
        .filter(|name| !name.is_empty())
        .unwrap_or(catalog)
        .chars()
        .take(80)
        .collect::<String>();
    if name.trim().is_empty() {
        return None;
    }
    Some(json!({"catalogId":catalog,"releaseId":release,"name":name.trim(),"minecraft":minecraft,"loader":loader}))
}

/// `root/instances/<slug>`: обычная папка (не ссылка) со своим `vorda-instance.json`.
fn instance_folder(root: &Path, slug: &str) -> Res<PathBuf> {
    if !util::valid_slug(slug) {
        return Err("Неверное имя сборки.".into());
    }
    let instances = root.join("instances");
    let folder = instances.join(slug);
    if !util::real_dir(root) || !util::real_dir(&instances) || !util::real_dir(&folder) {
        return Err("Сборка не найдена.".into());
    }
    Ok(folder)
}

fn collect(root: &Path, relative: &str, depth: usize, files: &mut Vec<(String, PathBuf)>, cancel: &Cancel) -> Res<()> {
    let path = root.join(relative);
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound && depth == 0 => return Ok(()),
        Err(_) => return Err(CHANGED.into()),
    };
    if util::is_link(&metadata) || !metadata.is_dir() || depth > 16 {
        return Err("В папке модов или скриптов есть неподдерживаемый каталог.".into());
    }
    for entry in fs::read_dir(path).map_err(|_| CHANGED)? {
        if cancel.is_canceled() {
            return Err("Проверка сборки отменена.".into());
        }
        let entry = entry.map_err(|_| CHANGED)?;
        let meta = fs::symlink_metadata(entry.path()).map_err(|_| CHANGED)?;
        if util::is_link(&meta) {
            continue;
        }
        let name = entry.file_name().into_string().map_err(|_| "Имя файла сборки невозможно прочитать.")?;
        let key = format!("{relative}/{name}");
        if meta.is_dir() && relative.starts_with("kubejs") {
            collect(root, &key, depth + 1, files, cancel)?;
        } else if meta.is_file() {
            let lower = name.to_ascii_lowercase();
            let include = if relative == "mods" {
                lower.ends_with(".jar") && name != "vorda-nexus.jar"
            } else {
                [".js", ".json", ".json5"].iter().any(|suffix| lower.ends_with(suffix))
            };
            if include {
                if files.len() >= MAX_FILES {
                    return Err("Слишком много файлов для сверки сборки.".into());
                }
                files.push((key, entry.path()));
            }
        }
    }
    Ok(())
}

/// Отпечаток сборки `slug`: `Ok(None)` — сборку нельзя сверять (описание не подходит под формат сайта).
/// «Паспорт» без отпечатка файлов: каталог, релиз, версия и загрузчик — из описания сборки, без чтения модов.
/// Для окна «Новый сервер 24/7» (29.11: окно висело минутами, считая отпечатки всех сборок библиотеки).
pub fn reference(root: &Path, slug: &str) -> Res<Option<Value>> {
    let instance = instance_folder(root, slug)?;
    let manifest: Value = util::read_json(&instance.join("vorda-instance.json"), MANIFEST_LIMIT)
        .map_err(|_| "Повреждено описание сборки.")?
        .ok_or("Описание сборки не найдено.")?;
    Ok(ref_of(slug, &manifest))
}

/// Отпечатки по сборке: (сводка файлов «путь, размер, время», паспорт). Совпала сводка — файлы не менялись, и
/// паспорт берётся из памяти (29.11: раньше SHA-256 всех модов считался заново на каждый вызов — в том числе
/// при каждом сообщении «в игре» друзьям, то есть посреди игры).
static CACHE: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, (String, Value)>>> = std::sync::OnceLock::new();

pub fn read(root: &Path, slug: &str, cancel: &Cancel) -> Res<Option<Value>> {
    let instance = instance_folder(root, slug)?;
    let manifest_path = instance.join("vorda-instance.json");
    let metadata = fs::symlink_metadata(&manifest_path).map_err(|_| "Описание сборки не найдено.")?;
    if !metadata.is_file() || util::is_link(&metadata) || metadata.len() > MANIFEST_LIMIT {
        return Err("Повреждено описание сборки.".into());
    }
    let manifest: Value = util::read_json(&manifest_path, MANIFEST_LIMIT)
        .map_err(|_| "Повреждено описание сборки.")?
        .ok_or("Описание сборки не найдено.")?;
    let Some(mut identity) = ref_of(slug, &manifest) else { return Ok(None) };
    let mut files = Vec::new();
    collect(&instance, "mods", 0, &mut files, cancel)?;
    collect(&instance, "kubejs", 0, &mut files, cancel)?;
    // Как Array.prototype.sort в Electron: по кодовым единицам UTF-16.
    files.sort_by(|(left, _), (right, _)| left.encode_utf16().cmp(right.encode_utf16()));
    let mut summary = serde_json::to_string(&identity).unwrap_or_default();
    for (relative, path) in &files {
        let m = fs::symlink_metadata(path).ok();
        let at = m.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
        summary.push_str(&format!("{relative}\0{}\0{at}\n", m.map(|m| m.len()).unwrap_or(0)));
    }
    let key = instance.to_string_lossy().to_string();
    let cache = CACHE.get_or_init(Default::default);
    if let Some((sum, value)) = cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
        if sum == summary {
            return Ok(Some(value));
        }
    }
    let mut whole = Sha256::new();
    let mut buffer = vec![0; 128 * 1024];
    for (relative, path) in files {
        let before = fs::symlink_metadata(&path).map_err(|_| CHANGED)?;
        if util::is_link(&before) || !before.is_file() {
            return Err(CHANGED.into());
        }
        let mut file = File::open(&path).map_err(|_| CHANGED)?;
        let mut data = Sha256::new();
        loop {
            if cancel.is_canceled() {
                return Err("Проверка сборки отменена.".into());
            }
            let count = match file.read(&mut buffer) {
                Ok(count) => count,
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                Err(_) => return Err(CHANGED.into()),
            };
            if count == 0 {
                break;
            }
            data.update(&buffer[..count]);
        }
        let after = fs::symlink_metadata(&path).map_err(|_| CHANGED)?;
        if util::is_link(&after) || before.len() != after.len() || before.modified().ok() != after.modified().ok() {
            return Err(CHANGED.into());
        }
        whole.update(format!("{relative}\0{:x}\n", data.finalize()));
    }
    identity["fingerprint"] = format!("{:x}", whole.finalize()).into();
    if let Ok(mut c) = cache.lock() {
        if c.len() > 64 {
            c.clear();
        }
        c.insert(key, (summary, identity.clone()));
    }
    Ok(Some(identity))
}

/// Сборка гостя совпадает с ожидаемой сборкой хозяина.
pub fn matches(expected: &Value, actual: &Value) -> bool {
    ["catalogId", "releaseId", "minecraft", "loader", "fingerprint"]
        .iter()
        .all(|key| expected.get(key).and_then(Value::as_str).is_some() && expected[key] == actual[key])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(root: &Path, slug: &str, manifest: Value) -> PathBuf {
        let dir = root.join("instances").join(slug);
        fs::create_dir_all(dir.join("mods")).unwrap();
        fs::write(dir.join("vorda-instance.json"), serde_json::to_vec(&manifest).unwrap()).unwrap();
        dir
    }

    #[test]
    fn reference_matches_the_site_rules() {
        let curse = json!({"source":"curseforge","projectId":12345,"fileId":678,"name":" Pack ","minecraft":"1.20.1","loader":"forge-47.4.0"});
        assert_eq!(
            ref_of("p", &curse).unwrap(),
            json!({"catalogId":"cf-12345","releaseId":"cf-678","name":"Pack","minecraft":"1.20.1","loader":"forge-47.4.0"})
        );
        let local = json!({"minecraft":"26.1","loader":"fabric-0.18.1","version":"Minecraft 26.1"});
        assert_eq!(
            ref_of("My_Pack.2", &local).unwrap(),
            json!({"catalogId":"local-my-pack-2","releaseId":"local","name":"local-my-pack-2","minecraft":"26.1","loader":"fabric-0.18.1"})
        );
        assert!(ref_of("p", &json!({"minecraft":"26.2.1"})).is_some());
        for bad in ["1.20.1-pre1", "25w14a", "3.0", "126.1", "1.200", "1"] {
            assert!(ref_of("p", &json!({"minecraft": bad})).is_none(), "{bad}");
        }
        assert!(ref_of("p", &json!({"minecraft":"1.20.1","loader":"liteloader-1"})).is_none());
        assert!(ref_of("p", &json!({"minecraft":"1.20.1","catalogId":"Bad Id"})).is_none());
    }

    #[test]
    fn fingerprint_covers_mods_and_kubejs_but_not_nexus() {
        let root = tempfile::tempdir().unwrap();
        let dir = pack(root.path(), "pack", json!({"minecraft":"1.21.1","loader":"neoforge-21.1.77","name":"Pack"}));
        fs::write(dir.join("mods").join("a.jar"), b"a").unwrap();
        fs::create_dir_all(dir.join("kubejs").join("server_scripts")).unwrap();
        fs::write(dir.join("kubejs").join("server_scripts").join("x.js"), b"x").unwrap();
        fs::write(dir.join("kubejs").join("readme.txt"), b"ignored").unwrap();
        let first = read(root.path(), "pack", &Cancel::new()).unwrap().unwrap();
        assert!(util::is_hex(first["fingerprint"].as_str().unwrap(), 64));
        fs::write(dir.join("mods").join("vorda-nexus.jar"), b"ours").unwrap();
        fs::write(dir.join("kubejs").join("readme.txt"), b"changed").unwrap();
        let same = read(root.path(), "pack", &Cancel::new()).unwrap().unwrap();
        assert_eq!(first, same);
        assert!(matches(&first, &same));
        // другой размер: кэш отпечатка сверяет размер и время, а запись в ту же миллисекунду время не меняет
        fs::write(dir.join("kubejs").join("server_scripts").join("x.js"), b"yy").unwrap();
        let other = read(root.path(), "pack", &Cancel::new()).unwrap().unwrap();
        assert!(!matches(&first, &other));
        assert!(!matches(&json!({}), &json!({})));
        let cancel = Cancel::new();
        cancel.cancel();
        assert!(read(root.path(), "pack", &cancel).is_err());
    }

    #[test]
    fn only_a_real_instance_folder_with_its_manifest_is_read() {
        let root = tempfile::tempdir().unwrap();
        assert!(read(root.path(), "pack", &Cancel::new()).is_err());
        for bad in ["..", "../pack", "a/b", "con", ""] {
            assert!(read(root.path(), bad, &Cancel::new()).is_err(), "{bad}");
        }
        let dir = root.path().join("instances").join("pack");
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(read(root.path(), "pack", &Cancel::new()).unwrap_err(), "Описание сборки не найдено.");
        fs::write(dir.join("vorda-instance.json"), b"{broken").unwrap();
        assert!(read(root.path(), "pack", &Cancel::new()).is_err());
        fs::write(dir.join("vorda-instance.json"), b"\xEF\xBB\xBF{\"minecraft\":\"snapshot\"}").unwrap();
        assert_eq!(read(root.path(), "pack", &Cancel::new()).unwrap(), None);
    }
}
