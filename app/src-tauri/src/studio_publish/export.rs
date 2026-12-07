//! Экспорт сборки: `.mrpack` (Modrinth) и `.zip` (CurseForge) по их форматам.
//!
//! Правила площадок (проверено по документации 12.2026):
//!   - Modrinth (`modrinth.index.json`, formatVersion 1): у файла `downloads` — только `cdn.modrinth.com`,
//!     `github.com`, `raw.githubusercontent.com`, `gitlab.com`; обязательны `sha1`, `sha512`, `fileSize`.
//!     Всё прочее — в `overrides/`, и только если лицензия позволяет раздавать.
//!   - CurseForge (`manifest.json`, manifestVersion 1): файлы — `{projectID, fileID, required}` только проектов
//!     CurseForge; моды не с CurseForge — в `overrides/`, тоже только с разрешающей лицензией.
//!   - OptiFine раздавать нельзя нигде. Служебные jar VORDA (Nexus, Link, бустер) в выпуск не идут.
//!
//! Чужие jar внутрь архива по умолчанию НЕ кладём. «Личная копия» (`personal`) кладёт всё — только для себя, с
//! пометкой в имени файла и без права выкладывать.
use super::inventory::{Inventory, ModEntry};
use super::license::{self, Class};
use crate::util::{self, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;

const MR_API: &str = "https://api.modrinth.com/v2";
const SITE_API: &str = "https://playvorda.ru/api";

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    Modrinth,
    Curseforge,
}

/// link — ссылкой на площадку; embed — внутрь архива; blocked — нельзя (убрать, заменить, спросить автора);
/// skip — не часть выпуска (служебное VORDA).
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Decision {
    Link,
    Embed,
    Blocked,
    Skip,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Located {
    pub sha512: String,
    /// Адрес на CDN Modrinth.
    pub modrinth_url: Option<String>,
    /// CurseForge: (projectID, fileID).
    pub cf_project: Option<u64>,
    pub cf_file: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlanFile {
    pub file: String,
    pub name: String,
    pub version: Option<String>,
    pub size: u64,
    pub license: Option<String>,
    pub license_class: Class,
    /// modrinth | curseforge | both | none
    pub found_on: String,
    pub decision: Decision,
    pub reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub target: Target,
    pub files: Vec<PlanFile>,
    pub links: usize,
    pub embedded: usize,
    pub blocked: usize,
    /// Удалось ли спросить площадки (нет сети — всё «не найдено», это не вина автора).
    pub online: bool,
}

/// OptiFine: раздавать запрещено автором (optifine.net).
pub fn is_optifine(file: &str) -> bool {
    let l = file.to_ascii_lowercase();
    l.starts_with("optifine") || l.contains("optifine_1.")
}

pub fn modrinth_url_ok(url: &str) -> bool {
    let Ok(u) = url::Url::parse(url) else { return false };
    u.scheme() == "https" && matches!(u.host_str(), Some("cdn.modrinth.com" | "github.com" | "raw.githubusercontent.com" | "gitlab.com"))
}

/// Решение по одному файлу (чистая функция — её и тестируем).
pub fn decide(target: Target, m: &ModEntry, loc: Option<&Located>, lic: Class, own: bool) -> (Decision, String) {
    if super::inventory::ours(&m.file) {
        return (Decision::Skip, "Служебный файл VORDA — лаунчер ставит его сам.".into());
    }
    if is_optifine(&m.file) {
        return (Decision::Blocked, "OptiFine запрещено раздавать. Замени на Sodium/Embeddium + Iris/Oculus.".into());
    }
    match target {
        Target::Modrinth => {
            if loc.and_then(|l| l.modrinth_url.as_deref()).is_some_and(modrinth_url_ok) {
                return (Decision::Link, "Ссылка на Modrinth — тот же файл, байт в байт.".into());
            }
        }
        Target::Curseforge => {
            if loc.is_some_and(|l| l.cf_project.is_some() && l.cf_file.is_some()) {
                return (Decision::Link, "Ссылка на CurseForge — тот же файл.".into());
            }
        }
    }
    let place = if target == Target::Modrinth { "на Modrinth" } else { "на CurseForge" };
    if own {
        return (Decision::Embed, format!("Твой мод: файла нет {place}, кладём внутрь архива."));
    }
    match lic {
        Class::Open => (Decision::Embed, format!("Файла нет {place}, но лицензия разрешает раздавать — кладём внутрь архива.")),
        Class::Closed => (Decision::Blocked, format!("Файла нет {place}, а лицензия запрещает раздавать. Нужно письменное разрешение автора мода или замена.")),
        Class::Unknown => (Decision::Blocked, format!("Файла нет {place}, и лицензия не указана. Спроси разрешение у автора мода или найди мод на площадке.")),
    }
}

// ---------------------------------------------------------------------------------------------
// Поиск файлов на площадках
// ---------------------------------------------------------------------------------------------

pub fn sha512_file(path: &Path) -> Option<String> {
    use sha2::{Digest, Sha512};
    let mut file = fs::File::open(path).ok()?;
    let mut h = Sha512::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(format!("{:x}", h.finalize()))
}

/// Адреса из `modrinth.index.json`, сохранённого при установке сборки (`.vorda/modrinth.index.json`): по ним
/// не нужно ходить в сеть. Ключ — sha1.
pub fn installed_index(dir: &Path) -> HashMap<String, String> {
    let index: Value = util::read_json(&dir.join(".vorda").join("modrinth.index.json"), 16 * 1024 * 1024).ok().flatten().unwrap_or_default();
    let mut out = HashMap::new();
    for f in index["files"].as_array().into_iter().flatten() {
        let (Some(sha1), Some(url)) = (f["hashes"]["sha1"].as_str(), f["downloads"].as_array().and_then(|d| d.iter().filter_map(Value::as_str).find(|u| modrinth_url_ok(u)))) else { continue };
        out.insert(sha1.to_ascii_lowercase(), url.to_string());
    }
    out
}

/// Ищет каждый мод: Modrinth по sha1 (`POST /version_files`), CurseForge по отпечатку через сайт VORDA
/// (`/api/cf/fingerprints`, тот же путь, что у «сборки друга» в replicate.rs). Возвращает (sha1 → найденное, были ли ответы).
pub async fn locate(dir: &Path, mods: &[ModEntry], target: Target) -> (HashMap<String, Located>, bool) {
    let mut out: HashMap<String, Located> = HashMap::new();
    let mut online = false;
    for m in mods {
        let path = dir.join("mods").join(&m.file);
        let p = path.clone();
        let sha512 = tokio::task::spawn_blocking(move || sha512_file(&p)).await.ok().flatten().unwrap_or_default();
        out.insert(m.sha1.clone(), Located { sha512, ..Default::default() });
    }
    for (sha1, url) in installed_index(dir) {
        if let Some(l) = out.get_mut(&sha1) {
            l.modrinth_url = Some(url);
        }
    }
    let need: Vec<String> = out.iter().filter(|(_, l)| l.modrinth_url.is_none()).map(|(k, _)| k.clone()).collect();
    for chunk in need.chunks(100) {
        let req = crate::net::client().post(format!("{MR_API}/version_files")).json(&json!({"hashes": chunk, "algorithm": "sha1"})).timeout(std::time::Duration::from_secs(40));
        let Ok(resp) = req.send().await else { continue };
        if !resp.status().is_success() {
            continue;
        }
        online = true;
        let data: Value = resp.json().await.unwrap_or_default();
        for (hash, version) in data.as_object().into_iter().flatten() {
            let hit = version["files"].as_array().into_iter().flatten().find(|f| f["hashes"]["sha1"].as_str().is_some_and(|h| h.eq_ignore_ascii_case(hash)));
            if let (Some(url), Some(l)) = (hit.and_then(|f| f["url"].as_str()).filter(|u| modrinth_url_ok(u)), out.get_mut(&hash.to_ascii_lowercase())) {
                l.modrinth_url = Some(url.to_string());
            }
        }
    }
    if need.is_empty() {
        online = true;
    }
    if target == Target::Curseforge {
        // Отпечаток CurseForge: MurmurHash2 без пробельных байт (replicate::cf_fingerprint).
        let mut prints: Vec<(u32, String)> = Vec::new();
        for m in mods {
            let p = dir.join("mods").join(&m.file);
            let fp = tokio::task::spawn_blocking(move || fs::read(&p).ok().map(|b| crate::replicate::cf_fingerprint(&b))).await.ok().flatten();
            if let Some(fp) = fp {
                prints.push((fp, m.sha1.clone()));
            }
        }
        for part in prints.chunks(200) {
            let fps = part.iter().map(|(f, _)| f.to_string()).collect::<Vec<_>>().join(",");
            let Ok(resp) = crate::net::client().get(format!("{SITE_API}/cf/fingerprints?fp={fps}")).timeout(std::time::Duration::from_secs(40)).send().await else { continue };
            if !resp.status().is_success() {
                continue;
            }
            online = true;
            let r: Value = resp.json().await.unwrap_or_default();
            for (_, sha1) in part {
                // Тот же файл: совпадает sha1 (как в replicate.rs). Форма ответа — файл CurseForge (id, modId, sha1).
                let hit = r["files"].as_array().into_iter().flatten().find(|x| x["sha1"].as_str().is_some_and(|h| h.eq_ignore_ascii_case(sha1)));
                if let (Some(x), Some(l)) = (hit, out.get_mut(sha1)) {
                    l.cf_file = x["id"].as_u64();
                    l.cf_project = x["modId"].as_u64().or_else(|| x["projectId"].as_u64());
                }
            }
        }
    }
    (out, online)
}

pub fn plan(dir: &Path, inv: &Inventory, located: &HashMap<String, Located>, target: Target, own: &[String], online: bool) -> Plan {
    let mut files = Vec::new();
    for m in &inv.mods {
        let lic_text = license::read(&dir.join("mods").join(&m.file));
        let class = license::classify(lic_text.as_deref());
        let loc = located.get(&m.sha1);
        let found_on = match (loc.and_then(|l| l.modrinth_url.as_ref()).is_some(), loc.is_some_and(|l| l.cf_file.is_some())) {
            (true, true) => "both",
            (true, false) => "modrinth",
            (false, true) => "curseforge",
            _ => "none",
        };
        let (decision, reason) = decide(target, m, loc, class, own.contains(&m.file));
        files.push(PlanFile { file: m.file.clone(), name: m.name.clone(), version: m.version.clone(), size: m.size, license: lic_text, license_class: class, found_on: found_on.into(), decision, reason });
    }
    let count = |d: Decision| files.iter().filter(|f| f.decision == d).count();
    Plan { target, links: count(Decision::Link), embedded: count(Decision::Embed), blocked: count(Decision::Blocked), files, online }
}

// ---------------------------------------------------------------------------------------------
// Запись архивов
// ---------------------------------------------------------------------------------------------

pub struct Meta<'a> {
    pub name: &'a str,
    pub version: &'a str,
    pub summary: &'a str,
    pub author: &'a str,
    pub minecraft: &'a str,
    /// forge | neoforge | fabric | quilt | ""
    pub loader: &'a str,
    pub loader_version: &'a str,
}

/// Ключ загрузчика в `dependencies` modrinth.index.json.
pub fn mr_loader_key(loader: &str) -> Option<&'static str> {
    match loader {
        "forge" => Some("forge"),
        "neoforge" => Some("neoforge"),
        "fabric" => Some("fabric-loader"),
        "quilt" => Some("quilt-loader"),
        _ => None,
    }
}

pub fn mrpack_index(meta: &Meta, inv: &Inventory, located: &HashMap<String, Located>, plan: &Plan) -> Value {
    let mut deps = serde_json::Map::new();
    deps.insert("minecraft".into(), json!(meta.minecraft));
    if let Some(key) = mr_loader_key(meta.loader) {
        deps.insert(key.into(), json!(meta.loader_version));
    }
    let links: Vec<Value> = inv
        .mods
        .iter()
        .filter(|m| plan.files.iter().any(|f| f.file == m.file && f.decision == Decision::Link))
        .filter_map(|m| {
            let l = located.get(&m.sha1)?;
            Some(json!({
                "path": format!("mods/{}", m.file),
                "hashes": {"sha1": m.sha1, "sha512": l.sha512},
                "downloads": [l.modrinth_url.clone()?],
                "fileSize": m.size,
            }))
        })
        .collect();
    json!({
        "formatVersion": 1,
        "game": "minecraft",
        "versionId": meta.version,
        "name": meta.name,
        "summary": meta.summary,
        "files": links,
        "dependencies": deps,
    })
}

pub fn cf_manifest(meta: &Meta, inv: &Inventory, located: &HashMap<String, Located>, plan: &Plan) -> Value {
    let files: Vec<Value> = inv
        .mods
        .iter()
        .filter(|m| plan.files.iter().any(|f| f.file == m.file && f.decision == Decision::Link))
        .filter_map(|m| {
            let l = located.get(&m.sha1)?;
            Some(json!({"projectID": l.cf_project?, "fileID": l.cf_file?, "required": true}))
        })
        .collect();
    let loaders = if meta.loader.is_empty() { json!([]) } else { json!([{"id": format!("{}-{}", meta.loader, meta.loader_version), "primary": true}]) };
    json!({
        "minecraft": {"version": meta.minecraft, "modLoaders": loaders},
        "manifestType": "minecraftModpack",
        "manifestVersion": 1,
        "name": meta.name,
        "version": meta.version,
        "author": meta.author,
        "files": files,
        "overrides": "overrides",
    })
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Дополнительные файлы выпуска (оверрайды, которые сделала Студия): путь в сборке → байты.
pub type Extra = Vec<(String, Vec<u8>)>;

/// Пишет архив. `personal` — «личная копия»: всё, что заблокировано, тоже кладётся внутрь (выкладывать нельзя).
pub fn write_archive(out: &Path, dir: &Path, target: Target, meta: &Meta, inv: &Inventory, located: &HashMap<String, Located>, plan: &Plan, extra: &Extra, personal: bool) -> Res<u64> {
    use zip::write::SimpleFileOptions;
    if plan.blocked > 0 && !personal {
        return Err(format!("{} мод(ов) нельзя раздавать — убери их, замени или сохрани «личную копию».", plan.blocked));
    }
    let tmp = out.with_extension("part");
    let file = fs::File::create(&tmp).map_err(|e| format!("Не удалось создать файл выпуска ({e})."))?;
    let mut zip = zip::ZipWriter::new(file);
    let opt = || SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let stored = || SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let err = |e: &dyn std::fmt::Display| format!("Не удалось записать архив выпуска ({e}).");
    let (index_name, index) = match target {
        Target::Modrinth => ("modrinth.index.json", mrpack_index(meta, inv, located, plan)),
        Target::Curseforge => ("manifest.json", cf_manifest(meta, inv, located, plan)),
    };
    zip.start_file(index_name, opt()).map_err(|e| err(&e))?;
    zip.write_all(serde_json::to_string_pretty(&index).unwrap_or_default().as_bytes()).map_err(|e| err(&e))?;
    if target == Target::Curseforge {
        let list: String = plan.files.iter().filter(|f| f.decision != Decision::Skip).map(|f| format!("<li>{}{}</li>\n", html_escape(&f.name), f.version.as_deref().map(|v| format!(" ({})", html_escape(v))).unwrap_or_default())).collect();
        zip.start_file("modlist.html", opt()).map_err(|e| err(&e))?;
        zip.write_all(format!("<ul>\n{list}</ul>\n").as_bytes()).map_err(|e| err(&e))?;
    }
    // Моды внутрь архива: свои/открытые, а в личной копии — и заблокированные.
    for f in &plan.files {
        let inside = f.decision == Decision::Embed || personal && f.decision == Decision::Blocked;
        if !inside {
            continue;
        }
        let bytes = fs::read(dir.join("mods").join(&f.file)).map_err(|e| format!("Не удалось прочитать {} ({e}).", f.file))?;
        zip.start_file(format!("overrides/mods/{}", f.file), stored()).map_err(|e| err(&e))?;
        zip.write_all(&bytes).map_err(|e| err(&e))?;
    }
    // Файлы автора (конфиги, скрипты, ресурспаки) — то, что попало в опись. Файлы Студии перекрывают одноимённые.
    let replaced: Vec<&str> = extra.iter().map(|(p, _)| p.as_str()).collect();
    for f in &inv.files {
        if replaced.contains(&f.path.as_str()) || util::safe_relative(&f.path).is_none() {
            continue;
        }
        let bytes = fs::read(dir.join(&f.path)).map_err(|e| format!("Не удалось прочитать {} ({e}).", f.path))?;
        zip.start_file(format!("overrides/{}", f.path), opt()).map_err(|e| err(&e))?;
        zip.write_all(&bytes).map_err(|e| err(&e))?;
    }
    for (path, bytes) in extra {
        if util::safe_relative(path).is_none() {
            continue;
        }
        zip.start_file(format!("overrides/{path}"), opt()).map_err(|e| err(&e))?;
        zip.write_all(bytes).map_err(|e| err(&e))?;
    }
    zip.finish().map_err(|e| err(&e))?;
    let _ = fs::remove_file(out);
    fs::rename(&tmp, out).map_err(|e| format!("Не удалось сохранить файл выпуска ({e})."))?;
    Ok(fs::metadata(out).map(|m| m.len()).unwrap_or(0))
}

/// Имя файла выпуска: «Заря пустошей 1.3.0.mrpack», личная копия — «… (личная копия).mrpack».
pub fn file_name(name: &str, version: &str, target: Target, personal: bool) -> String {
    let base: String = format!("{name} {version}").chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '.' | '-' | '_' | '(' | ')') { c } else { '_' }).collect::<String>().trim().chars().take(80).collect();
    let tail = if personal { " (личная копия)" } else { "" };
    let ext = match target {
        Target::Modrinth => "mrpack",
        Target::Curseforge => "zip",
    };
    let suffix = if target == Target::Curseforge { " (CurseForge)" } else { "" };
    format!("{base}{suffix}{tail}.{ext}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(file: &str) -> ModEntry {
        ModEntry { file: file.into(), name: file.into(), sha1: format!("{:0>40}", file.len()), size: 3, ..Default::default() }
    }

    #[test]
    fn decisions_follow_platform_rules() {
        let on_mr = Located { modrinth_url: Some("https://cdn.modrinth.com/data/x/versions/y/a.jar".into()), ..Default::default() };
        let on_cf = Located { cf_project: Some(1), cf_file: Some(2), ..Default::default() };
        assert_eq!(decide(Target::Modrinth, &m("a.jar"), Some(&on_mr), Class::Closed, false).0, Decision::Link);
        assert_eq!(decide(Target::Modrinth, &m("a.jar"), Some(&on_cf), Class::Closed, false).0, Decision::Blocked, "ссылка на CurseForge не годится для Modrinth");
        assert_eq!(decide(Target::Curseforge, &m("a.jar"), Some(&on_cf), Class::Unknown, false).0, Decision::Link);
        assert_eq!(decide(Target::Curseforge, &m("a.jar"), Some(&on_mr), Class::Open, false).0, Decision::Embed);
        assert_eq!(decide(Target::Modrinth, &m("mine.jar"), None, Class::Unknown, true).0, Decision::Embed);
        assert_eq!(decide(Target::Modrinth, &m("OptiFine_1.20.1_HD_U_I6.jar"), Some(&on_mr), Class::Open, false).0, Decision::Blocked);
        assert_eq!(decide(Target::Modrinth, &m("vorda-nexus.jar"), None, Class::Unknown, false).0, Decision::Skip);
        let fake = Located { modrinth_url: Some("https://evil.example/a.jar".into()), ..Default::default() };
        assert_eq!(decide(Target::Modrinth, &m("a.jar"), Some(&fake), Class::Unknown, false).0, Decision::Blocked);
    }

    #[test]
    fn indexes_have_required_fields() {
        let a = m("a.jar");
        let inv = Inventory { minecraft: "1.20.1".into(), loader: "forge".into(), mods: vec![a.clone()], files: vec![], skipped: vec![] };
        let loc: HashMap<String, Located> = [(a.sha1.clone(), Located { sha512: "f".repeat(128), modrinth_url: Some("https://cdn.modrinth.com/a.jar".into()), cf_project: Some(10), cf_file: Some(20) })].into();
        let meta = Meta { name: "Заря", version: "1.3.0", summary: "s", author: "я", minecraft: "1.20.1", loader: "forge", loader_version: "47.2.0" };
        let p = plan(Path::new("."), &inv, &loc, Target::Modrinth, &[], true);
        let idx = mrpack_index(&meta, &inv, &loc, &p);
        assert_eq!(idx["formatVersion"], 1);
        assert_eq!(idx["dependencies"]["forge"], "47.2.0");
        assert_eq!(idx["files"][0]["path"], "mods/a.jar");
        assert_eq!(idx["files"][0]["hashes"]["sha512"].as_str().unwrap().len(), 128);
        let p = plan(Path::new("."), &inv, &loc, Target::Curseforge, &[], true);
        let man = cf_manifest(&meta, &inv, &loc, &p);
        assert_eq!(man["minecraft"]["modLoaders"][0]["id"], "forge-47.2.0");
        assert_eq!(man["files"][0]["fileID"], 20);
        assert_eq!(man["overrides"], "overrides");
    }

    #[test]
    fn archive_refuses_blocked_and_writes_overrides() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("mods")).unwrap();
        fs::create_dir_all(dir.path().join("config")).unwrap();
        fs::write(dir.path().join("mods/mine.jar"), b"jar").unwrap();
        fs::write(dir.path().join("mods/closed.jar"), b"jar").unwrap();
        fs::write(dir.path().join("config/a.toml"), b"x=1").unwrap();
        let inv = Inventory {
            minecraft: "1.20.1".into(),
            loader: "fabric".into(),
            mods: vec![m("mine.jar"), m("closed.jar")],
            files: vec![super::super::inventory::FileEntry { path: "config/a.toml".into(), sha1: "1".into(), size: 3 }],
            skipped: vec![],
        };
        let loc = HashMap::new();
        let meta = Meta { name: "Заря", version: "1.0.0", summary: "", author: "", minecraft: "1.20.1", loader: "fabric", loader_version: "0.16.9" };
        let p = plan(dir.path(), &inv, &loc, Target::Modrinth, &["mine.jar".to_string()], false);
        assert_eq!((p.embedded, p.blocked), (1, 1));
        let out = dir.path().join("x.mrpack");
        assert!(write_archive(&out, dir.path(), Target::Modrinth, &meta, &inv, &loc, &p, &vec![], false).is_err());
        let extra: Extra = vec![("options.txt".into(), b"lang:ru_ru\n".to_vec())];
        write_archive(&out, dir.path(), Target::Modrinth, &meta, &inv, &loc, &p, &extra, true).unwrap();
        let mut z = zip::ZipArchive::new(fs::File::open(&out).unwrap()).unwrap();
        for name in ["modrinth.index.json", "overrides/mods/mine.jar", "overrides/mods/closed.jar", "overrides/config/a.toml", "overrides/options.txt"] {
            assert!(z.by_name(name).is_ok(), "нет {name}");
        }
        assert_eq!(file_name("Заря: пустошей", "1.0.0", Target::Curseforge, true), "Заря_ пустошей 1.0.0 (CurseForge) (личная копия).zip");
    }
}
