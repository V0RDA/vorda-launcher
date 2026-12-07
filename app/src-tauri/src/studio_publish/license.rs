//! Лицензия мода — из самого jar: `fabric.mod.json` (`license`), `quilt.mod.json` (`quilt_loader.metadata.license`),
//! `META-INF/mods.toml` / `META-INF/neoforge.mods.toml` (`license` в корне). Нужна, чтобы решить, можно ли положить
//! jar внутрь архива выпуска, когда его нет на площадке (Modrinth/CurseForge принимают чужие файлы только так).
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{Read, Seek};
use std::path::Path;

const META_LIMIT: u64 = 1024 * 1024;

/// open — раздавать можно (MIT, Apache, GPL, CC и т. п.); closed — «все права защищены» или прямой запрет;
/// unknown — не указана или своя формулировка: нужен ответ автора мода.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Class {
    Open,
    Closed,
    Unknown,
}

pub fn read(path: &Path) -> Option<String> {
    let file = std::fs::File::open(path).ok()?;
    let mut zip = zip::ZipArchive::new(file).ok()?;
    if let Some(v) = entry(&mut zip, "fabric.mod.json").and_then(|b| serde_json::from_slice::<Value>(crate::util::strip_bom(&b)).ok()) {
        if let Some(l) = json_license(&v["license"]) {
            return Some(l);
        }
    }
    if let Some(v) = entry(&mut zip, "quilt.mod.json").and_then(|b| serde_json::from_slice::<Value>(crate::util::strip_bom(&b)).ok()) {
        if let Some(l) = json_license(&v["quilt_loader"]["metadata"]["license"]) {
            return Some(l);
        }
    }
    for name in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        if let Some(text) = entry(&mut zip, name).and_then(|b| String::from_utf8(b).ok()) {
            if let Some(l) = toml_license(&text) {
                return Some(l);
            }
        }
    }
    None
}

fn entry<R: Read + Seek>(zip: &mut zip::ZipArchive<R>, name: &str) -> Option<Vec<u8>> {
    let file = zip.by_name(name).ok()?;
    if file.size() > META_LIMIT || file.is_dir() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(META_LIMIT).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// `"MIT"`, `["MIT", "Apache-2.0"]` или `{"id": "MIT"}` (Quilt).
fn json_license(v: &Value) -> Option<String> {
    let one = |x: &Value| x.as_str().map(str::to_string).or_else(|| x["id"].as_str().map(str::to_string)).or_else(|| x["name"].as_str().map(str::to_string));
    let text = match v {
        Value::Array(items) => items.iter().filter_map(one).collect::<Vec<_>>().join(" OR "),
        other => one(other).unwrap_or_default(),
    };
    clean(&text)
}

/// `license = "..."` из корня mods.toml (до первой секции `[[mods]]`, но многие пишут и ниже — берём первое).
pub fn toml_license(text: &str) -> Option<String> {
    let parsed: toml::Table = text.parse().ok()?;
    if let Some(l) = parsed.get("license").and_then(|v| v.as_str()) {
        return clean(l);
    }
    parsed.get("mods")?.as_array()?.iter().find_map(|m| m.get("license").and_then(|v| v.as_str())).and_then(clean)
}

fn clean(text: &str) -> Option<String> {
    let t = text.trim();
    (!t.is_empty() && !t.starts_with("${") && t.len() <= 200).then(|| t.chars().take(120).collect())
}

/// Разбор строки лицензии. Сначала запреты, потом известные открытые; всё прочее — «неизвестно».
pub fn classify(license: Option<&str>) -> Class {
    let Some(raw) = license else { return Class::Unknown };
    let l = raw.to_ascii_lowercase();
    let closed = ["all rights reserved", "all-rights-reserved", "arr", "proprietary", "no redistribution", "custom", "copyright"];
    if closed.iter().any(|c| l == *c || l.contains(c) && c.len() > 3) {
        return Class::Closed;
    }
    // SPDX и обычные написания. CC BY-ND — тоже можно раздавать без изменений (мы jar не меняем).
    let open = [
        "mit", "apache", "gpl", "lgpl", "agpl", "mpl", "bsd", "cc0", "cc-by", "cc by", "creative commons", "unlicense", "isc", "zlib", "wtfpl", "epl", "eupl", "osl",
        "public domain", "polyform-shield", "polyform shield", "polyform-noncommercial", "polyform noncommercial", "lgpl-3.0", "0bsd", "artistic", "boost", "ofl",
    ];
    if open.iter().any(|o| l.contains(o)) {
        Class::Open
    } else {
        Class::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_common_licenses() {
        assert_eq!(classify(Some("MIT")), Class::Open);
        assert_eq!(classify(Some("LGPL-3.0-only")), Class::Open);
        assert_eq!(classify(Some("CC BY-NC-SA 4.0")), Class::Open);
        assert_eq!(classify(Some("All Rights Reserved")), Class::Closed);
        assert_eq!(classify(Some("ARR")), Class::Closed);
        assert_eq!(classify(Some("Моя лицензия")), Class::Unknown);
        assert_eq!(classify(None), Class::Unknown);
    }

    #[test]
    fn reads_toml_and_json_shapes() {
        assert_eq!(toml_license("modLoader=\"javafml\"\nlicense=\"MIT\"\n[[mods]]\nmodId=\"x\"").as_deref(), Some("MIT"));
        assert_eq!(toml_license("[[mods]]\nmodId=\"x\"\nlicense=\"GPL-3.0\"").as_deref(), Some("GPL-3.0"));
        assert_eq!(toml_license("license=\"${file.jarVersion}\"").as_deref(), None);
        assert_eq!(json_license(&serde_json::json!(["MIT", "Apache-2.0"])).as_deref(), Some("MIT OR Apache-2.0"));
        assert_eq!(json_license(&serde_json::json!({"id": "MPL-2.0"})).as_deref(), Some("MPL-2.0"));
    }
}
