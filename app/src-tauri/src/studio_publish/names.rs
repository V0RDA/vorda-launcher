//! Русские названия настроек и клавиш — как в меню игры. Строки `key.*`, `options.*`, `soundCategory.*`:
//! ru_ru ванили (ассеты версии: `assets/indexes/<id>.json` → объект `minecraft/lang/ru_ru.json`) и модов сборки
//! (`assets/<ns>/lang/ru_ru.json` в jar); если русской строки нет — английская (en_us клиента и модов).
//! Кэш — `.vorda/studio/publish/names.json` по версии игры и составу модов: второе открытие мгновенное.
use super::inventory::Inventory;
use crate::util;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::Path;

const PREFIXES: &[&str] = &["key.", "options.", "soundCategory."];
const LANG_LIMIT: u64 = 8 * 1024 * 1024;
const INDEX_LIMIT: u64 = 32 * 1024 * 1024;
/// Версия формата кэша: меняется — кэш пересчитывается.
const CACHE_VERSION: u32 = 1;

#[derive(Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Names {
    pub stamp: String,
    /// lang-ключ → название (русское, иначе английское).
    pub names: BTreeMap<String, String>,
    /// `key.<мод>.<действие>` → название мода, из jar которого пришла строка.
    pub key_mods: BTreeMap<String, String>,
}

fn wanted(key: &str) -> bool {
    PREFIXES.iter().any(|p| key.starts_with(p))
}

/// Разбор lang-файла: JSON (1.13+) или `ключ=значение` (до 1.13). Берём только нужные префиксы.
pub fn parse_lang(bytes: &[u8], legacy: bool) -> BTreeMap<String, String> {
    let bytes = util::strip_bom(bytes);
    let mut out = BTreeMap::new();
    if legacy {
        for line in String::from_utf8_lossy(bytes).lines() {
            let line = line.trim_end_matches('\r');
            if line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                if wanted(k) && !v.trim().is_empty() {
                    out.insert(k.to_string(), v.to_string());
                }
            }
        }
        return out;
    }
    if let Ok(Value::Object(map)) = serde_json::from_slice::<Value>(bytes) {
        for (k, v) in map {
            if let (true, Some(v)) = (wanted(&k), v.as_str()) {
                if !v.trim().is_empty() {
                    out.insert(k, v.to_string());
                }
            }
        }
    }
    out
}

fn legacy(minecraft: &str) -> bool {
    let mut p = minecraft.split('.').map(|x| x.parse::<u32>().unwrap_or(0));
    let (major, minor) = (p.next().unwrap_or(0), p.next().unwrap_or(0));
    major == 1 && minor < 13
}

fn read_entry(zip: &mut zip::ZipArchive<fs::File>, name: &str) -> Option<Vec<u8>> {
    let entry = zip.by_name(name).ok()?;
    if entry.size() > LANG_LIMIT {
        return None;
    }
    let mut buf = Vec::new();
    entry.take(LANG_LIMIT).read_to_end(&mut buf).ok()?;
    Some(buf)
}

/// ru_ru ванили из ассетов версии.
fn vanilla_ru(root: &Path, minecraft: &str, legacy: bool) -> BTreeMap<String, String> {
    let profile: Option<Value> = util::read_json(&root.join("versions").join(minecraft).join(format!("{minecraft}.json")), 4 * 1024 * 1024).ok().flatten();
    let Some(index_id) = profile.as_ref().and_then(|p| p.get("assetIndex")).and_then(|a| a.get("id")).and_then(Value::as_str) else { return BTreeMap::new() };
    if !util::valid_file_name(index_id) {
        return BTreeMap::new();
    }
    let index: Option<Value> = util::read_json(&root.join("assets").join("indexes").join(format!("{index_id}.json")), INDEX_LIMIT).ok().flatten();
    let Some(objects) = index.as_ref().and_then(|i| i.get("objects")).and_then(Value::as_object) else { return BTreeMap::new() };
    let names: &[&str] = if legacy { &["minecraft/lang/ru_ru.lang", "minecraft/lang/ru_RU.lang"] } else { &["minecraft/lang/ru_ru.json"] };
    let hash = names.iter().find_map(|n| objects.get(*n)).and_then(|o: &Value| o.get("hash")).and_then(Value::as_str).filter(|h| util::is_hex(h, 40));
    let Some(hash) = hash else { return BTreeMap::new() };
    match util::read_limited(&root.join("assets").join("objects").join(&hash[..2]).join(hash), LANG_LIMIT) {
        Ok(Some(bytes)) => parse_lang(&bytes, legacy),
        _ => BTreeMap::new(),
    }
}

/// en_us ванили из клиентского jar версии.
fn vanilla_en(root: &Path, minecraft: &str, legacy: bool) -> BTreeMap<String, String> {
    let jar = root.join("versions").join(minecraft).join(format!("{minecraft}.jar"));
    let Some(mut zip) = fs::File::open(jar).ok().and_then(|f| zip::ZipArchive::new(f).ok()) else { return BTreeMap::new() };
    let name = if legacy { "assets/minecraft/lang/en_us.lang" } else { "assets/minecraft/lang/en_us.json" };
    read_entry(&mut zip, name).map(|b| parse_lang(&b, legacy)).unwrap_or_default()
}

/// Строки мода: (английские, русские). Имена lang-файлов в разных регистрах (ru_RU.lang у старых модов).
fn mod_lang(path: &Path, legacy: bool) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let (mut en, mut ru) = (BTreeMap::new(), BTreeMap::new());
    let Some(mut zip) = fs::File::open(path).ok().and_then(|f| zip::ZipArchive::new(f).ok()) else { return (en, ru) };
    let langs: Vec<(String, bool)> = (0..zip.len())
        .filter_map(|i| zip.name_for_index(i).map(str::to_string))
        .filter_map(|n| {
            let l = n.to_ascii_lowercase();
            let rest = l.strip_prefix("assets/")?;
            let (_, file) = rest.split_once("/lang/")?;
            match file {
                "ru_ru.json" | "ru_ru.lang" => Some((n, true)),
                "en_us.json" | "en_us.lang" => Some((n, false)),
                _ => None,
            }
        })
        .collect();
    for (name, is_ru) in langs {
        let old = legacy || name.to_ascii_lowercase().ends_with(".lang");
        if let Some(bytes) = read_entry(&mut zip, &name) {
            (if is_ru { &mut ru } else { &mut en }).extend(parse_lang(&bytes, old));
        }
    }
    (en, ru)
}

fn stamp(minecraft: &str, inv: &Inventory, root: Option<&Path>) -> String {
    let mut h = Sha256::new();
    h.update(format!("{CACHE_VERSION}|{minecraft}|{}", root.is_some()).as_bytes());
    let mut sums: Vec<&str> = inv.mods.iter().map(|m| m.sha1.as_str()).collect();
    sums.sort_unstable();
    for s in sums {
        h.update(s.as_bytes());
    }
    format!("{:x}", h.finalize())[..16].to_string()
}

/// Собирает словарь (или берёт из кэша). `root` — папка Minecraft лаунчера; без неё — только строки модов.
pub fn load(root: Option<&Path>, dir: &Path, minecraft: &str, inv: &Inventory) -> Names {
    let cache = dir.join(".vorda").join("studio").join("publish").join("names.json");
    load_cached(root, dir, minecraft, inv, Some(&cache))
}

/// `cache: None` — без кэша (проверка на чужой сборке только чтением).
pub fn load_cached(root: Option<&Path>, dir: &Path, minecraft: &str, inv: &Inventory, cache: Option<&Path>) -> Names {
    let stamp = stamp(minecraft, inv, root);
    if let Some(Ok(Some(cached))) = cache.map(|c| util::read_json::<Names>(c, 16 * 1024 * 1024)) {
        if cached.stamp == stamp {
            return cached;
        }
    }
    let legacy = legacy(minecraft);
    let mut names = BTreeMap::new();
    let mut key_mods = BTreeMap::new();
    if let Some(root) = root {
        names.extend(vanilla_en(root, minecraft, legacy));
    }
    let mut mods_ru = BTreeMap::new();
    for m in &inv.mods {
        let (en, ru) = mod_lang(&dir.join("mods").join(&m.file), legacy);
        for k in en.keys().chain(ru.keys()) {
            // Только клавиши самого мода (не переопределения ванильных строк)
            if k.starts_with("key.") && !k.starts_with("key.keyboard.") && !k.starts_with("key.mouse.") && !names.contains_key(k) {
                key_mods.entry(k.clone()).or_insert_with(|| m.name.clone());
            }
        }
        for (k, v) in en {
            names.entry(k).or_insert(v);
        }
        mods_ru.extend(ru);
    }
    if let Some(root) = root {
        names.extend(vanilla_ru(root, minecraft, legacy));
    }
    names.extend(mods_ru);
    let out = Names { stamp, names, key_mods };
    if let Some(cache) = cache {
        let _ = util::write_json(cache, &out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::inventory::ModEntry;
    use std::io::Write;

    fn jar(path: &Path, files: &[(&str, &str)]) {
        let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
        for (n, body) in files {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }

    #[test]
    fn lang_formats_and_prefixes() {
        let j = parse_lang("\u{feff}{\"key.jump\":\"Прыжок\",\"item.minecraft.stone\":\"Камень\",\"options.fov\":\"Поле зрения\"}".as_bytes(), false);
        assert_eq!(j.len(), 2);
        assert_eq!(j["key.jump"], "Прыжок");
        let l = parse_lang(b"# comment\nkey.jump=Jump\r\ntile.stone.name=Stone\n", true);
        assert_eq!(l.len(), 1);
        assert_eq!(l["key.jump"], "Jump");
    }

    #[test]
    fn vanilla_and_mods_with_russian_first_and_cache() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("mc");
        let pack = t.path().join("pack");
        fs::create_dir_all(root.join("versions/1.20.1")).unwrap();
        fs::create_dir_all(root.join("assets/indexes")).unwrap();
        fs::create_dir_all(pack.join("mods")).unwrap();
        fs::write(root.join("versions/1.20.1/1.20.1.json"), r#"{"assetIndex":{"id":"5"}}"#).unwrap();
        jar(&root.join("versions/1.20.1/1.20.1.jar"), &[("assets/minecraft/lang/en_us.json", r#"{"key.jump":"Jump","options.autoJump":"Auto-Jump","key.keyboard.space":"Space"}"#)]);
        let ru = r#"{"key.jump":"Прыжок","key.keyboard.space":"Пробел"}"#;
        let hash = "0123456789abcdef0123456789abcdef01234567";
        fs::create_dir_all(root.join("assets/objects/01")).unwrap();
        fs::write(root.join("assets/objects/01").join(hash), ru).unwrap();
        fs::write(root.join("assets/indexes/5.json"), format!(r#"{{"objects":{{"minecraft/lang/ru_ru.json":{{"hash":"{hash}"}}}}}}"#)).unwrap();
        jar(
            &pack.join("mods/ftbquests.jar"),
            &[("assets/ftbquests/lang/en_us.json", r#"{"key.ftbquests.quests":"Quests","key.categories.ftbquests":"FTB Quests"}"#), ("assets/ftbquests/lang/ru_ru.json", r#"{"key.ftbquests.quests":"Квесты"}"#)],
        );
        jar(&pack.join("mods/emi.jar"), &[("assets/emi/lang/en_us.json", r#"{"key.emi.toggle_visibility":"Toggle Visibility"}"#)]);
        let inv = Inventory {
            mods: vec![
                ModEntry { file: "ftbquests.jar".into(), name: "FTB Quests".into(), sha1: "a".into(), ..Default::default() },
                ModEntry { file: "emi.jar".into(), name: "EMI".into(), sha1: "b".into(), ..Default::default() },
            ],
            ..Default::default()
        };
        let n = load(Some(&root), &pack, "1.20.1", &inv);
        assert_eq!(n.names["key.jump"], "Прыжок");
        assert_eq!(n.names["options.autoJump"], "Auto-Jump", "русской нет — английская");
        assert_eq!(n.names["key.ftbquests.quests"], "Квесты");
        assert_eq!(n.names["key.emi.toggle_visibility"], "Toggle Visibility");
        assert_eq!(n.key_mods["key.ftbquests.quests"], "FTB Quests");
        assert!(!n.key_mods.contains_key("key.jump"));
        // Кэш: второе открытие читает файл, а не jar
        assert!(pack.join(".vorda/studio/publish/names.json").is_file());
        fs::remove_file(pack.join("mods/emi.jar")).unwrap();
        assert_eq!(load(Some(&root), &pack, "1.20.1", &inv), n);
        // Без папки Minecraft — только строки модов
        let only = load(None, &pack, "1.20.1", &Inventory { mods: inv.mods[..1].to_vec(), ..Default::default() });
        assert_eq!(only.names["key.ftbquests.quests"], "Квесты");
        assert!(!only.names.contains_key("key.jump"));
    }

    /// Настоящая сборка (только чтение): `VORDA_PUBLISH_REAL=<папка данных лаунчера>` + `VORDA_PUBLISH_SLUG`.
    #[test]
    #[ignore]
    fn real_pack_names() {
        let Ok(data) = std::env::var("VORDA_PUBLISH_REAL") else { return };
        let slug = std::env::var("VORDA_PUBLISH_SLUG").unwrap_or_else(|_| "melnitsa".into());
        let root = Path::new(&data).join("minecraft");
        let dir = Path::new(&data).join("instances").join(slug);
        let inv = super::super::inventory::take(&dir, "1.20.1", "fabric").unwrap();
        let n = load_cached(Some(&root), &dir, "1.20.1", &inv, None);
        for k in ["key.jump", "key.keyboard.grave.accent", "options.renderDistance", "options.simulationDistance", "options.framerateLimit", "key.ftbquests.quests"] {
            println!("{k} = {:?} ({:?})", n.names.get(k), n.key_mods.get(k));
        }
        println!("всего строк: {}, клавиш модов: {}", n.names.len(), n.key_mods.len());
        assert_eq!(n.names.get("key.jump").map(String::as_str), Some("Прыжок"));
    }
}
