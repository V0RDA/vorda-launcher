//! Разбор сборок каждого лаунчера: версия Minecraft, загрузчик и его версия, память и аргументы Java,
//! название и иконка, ссылка на проект CurseForge/Modrinth. Только чтение; любой сбой разбора — сборка
//! без метаданных (версию и загрузчик тогда угадываем по модам), а не ошибка всего поиска.
use super::sqlite::Db;
use super::{Brand, Found, Meta, Project};
use crate::runtime::{version::valid_version_id, LoaderKind};
use crate::util;
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

const JSON_LIMIT: u64 = 8 * 1024 * 1024;
const MAX_INSTANCES: usize = 400;

pub fn json(path: &Path) -> Option<Value> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > JSON_LIMIT {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

fn text(path: &Path) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > JSON_LIMIT {
        return None;
    }
    Some(String::from_utf8_lossy(&fs::read(path).ok()?).into_owned())
}

fn subdirs(path: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = fs::read_dir(path)
        .map(|it| it.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.is_dir()).take(MAX_INSTANCES).collect())
        .unwrap_or_default();
    out.sort();
    out
}

fn dir_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn str_of<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}

fn id_of(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Имя загрузчика в любом написании лаунчеров → вид.
pub fn loader_kind(name: &str) -> Option<LoaderKind> {
    let n = name.trim().to_ascii_lowercase().replace(['_', ' '], "-");
    match n.as_str() {
        "fabric" | "fabric-loader" | "net.fabricmc.fabric-loader" => Some(LoaderKind::Fabric),
        "forge" | "minecraftforge" | "net.minecraftforge" => Some(LoaderKind::Forge),
        "neoforge" | "neo-forge" | "neoforged" | "net.neoforged" => Some(LoaderKind::NeoForge),
        "quilt" | "quilt-loader" | "org.quiltmc.quilt-loader" => Some(LoaderKind::Quilt),
        _ => None,
    }
}

/// Версия загрузчика без приставки версии Minecraft: `1.20.1-47.2.0` → `47.2.0`, `forge-47.2.0` → `47.2.0`,
/// `0.15.7-1.20.1` (CurseForge для Fabric) → `0.15.7`.
pub fn clean_loader_version(raw: &str, minecraft: Option<&str>) -> Option<String> {
    let mut v = raw.trim().to_string();
    for prefix in ["neoforge-", "forge-", "fabric-loader-", "fabric-", "quilt-loader-", "quilt-"] {
        if v.to_ascii_lowercase().starts_with(prefix) {
            v = v[prefix.len()..].to_string();
        }
    }
    if let Some(mc) = minecraft {
        if let Some(rest) = v.strip_prefix(&format!("{mc}-")) {
            v = rest.to_string();
        }
        if let Some(rest) = v.strip_suffix(&format!("-{mc}")) {
            v = rest.to_string();
        }
    }
    let v = v.trim().to_string();
    (!v.is_empty() && valid_version_id(&v) && !v.eq_ignore_ascii_case("latest") && !v.eq_ignore_ascii_case("stable")).then_some(v)
}

fn mc(v: Option<&str>) -> Option<String> {
    v.map(str::trim).filter(|s| !s.is_empty() && valid_version_id(s)).map(str::to_owned)
}

fn set_loader(meta: &mut Meta, kind_name: &str, version: Option<&str>) {
    match loader_kind(kind_name) {
        Some(kind) => {
            meta.loader = Some(kind);
            meta.loader_version = version.and_then(|v| clean_loader_version(v, meta.minecraft.as_deref()));
        }
        None if matches!(kind_name.trim().to_ascii_lowercase().as_str(), "" | "vanilla" | "none" | "minecraft") => {}
        None => meta.notes.push(format!("Загрузчик «{}» VORDA не ставит — сборка перенесётся как есть, запуск может не получиться.", util::clean_text(kind_name, 40))),
    }
}

fn memory(v: Option<i64>) -> Option<u32> {
    v.filter(|m| (512..=65536).contains(m)).map(|m| m as u32)
}

// ---------- Prism Launcher, ElyPrism, MultiMC, PolyMC, Fjord, PollyMC ----------

/// INI в духе Qt: `[General]`, `key=value`, значения могут быть в кавычках с экранированием.
pub fn ini(text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for line in text.lines() {
        let line = line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with(['#', ';', '[']) {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let v = v.trim();
        let v = if v.len() >= 2 && v.starts_with('"') && v.ends_with('"') {
            let inner = &v[1..v.len() - 1];
            let mut s = String::new();
            let mut chars = inner.chars();
            while let Some(c) = chars.next() {
                if c == '\\' {
                    match chars.next() {
                        Some('n') => s.push('\n'),
                        Some('t') => s.push('\t'),
                        Some(o) => s.push(o),
                        None => {}
                    }
                } else {
                    s.push(c);
                }
            }
            s
        } else {
            v.to_string()
        };
        out.insert(k.trim().to_string(), v);
    }
    out
}

const MMC_CONFIGS: &[(&str, Brand)] = &[
    ("prismlauncher.cfg", Brand::Prism),
    ("elyprismlauncher.cfg", Brand::ElyPrism),
    ("fjordlauncher.cfg", Brand::Fjord),
    ("pollymc.cfg", Brand::PollyMc),
    ("polymc.cfg", Brand::PolyMc),
    ("multimc.cfg", Brand::MultiMc),
    ("ultimmc.cfg", Brand::MultiMc),
];

/// Корень Prism-подобного лаунчера (есть его .cfg или папка instances с instance.cfg внутри).
pub fn mmc_brand(root: &Path) -> Option<Brand> {
    MMC_CONFIGS.iter().find(|(f, _)| root.join(f).is_file()).map(|(_, b)| *b).or_else(|| {
        subdirs(&root.join("instances")).iter().any(|d| d.join("instance.cfg").is_file()).then_some(Brand::MultiMc)
    })
}

pub fn mmc_root(brand: Brand, root: &Path) -> Vec<Found> {
    let cfg = MMC_CONFIGS.iter().find_map(|(f, _)| text(&root.join(f))).map(|t| ini(&t)).unwrap_or_default();
    let resolve = |key: &str, default: &str| {
        let v = cfg.get(key).map(String::as_str).filter(|s| !s.is_empty()).unwrap_or(default);
        let p = PathBuf::from(v);
        if p.is_absolute() { p } else { root.join(p) }
    };
    let instances = resolve("InstanceDir", "instances");
    let icons = resolve("IconsDir", "icons");
    subdirs(&instances).iter().filter_map(|dir| mmc_instance(brand, root, dir, &icons)).collect()
}

pub fn mmc_instance(brand: Brand, root: &Path, dir: &Path, icons: &Path) -> Option<Found> {
    let cfg = ini(&text(&dir.join("instance.cfg"))?);
    let game_dir = [".minecraft", "minecraft"].iter().map(|n| dir.join(n)).find(|p| p.is_dir())?;
    let mut meta = Meta { name: cfg.get("name").cloned().unwrap_or_else(|| dir_name(dir)), ..Default::default() };
    if let Some(pack) = json(&dir.join("mmc-pack.json")) {
        let comps = pack["components"].as_array().cloned().unwrap_or_default();
        let ver = |c: &Value| str_of(c, "version").or_else(|| str_of(c, "cachedVersion")).map(str::to_owned);
        for c in &comps {
            if str_of(c, "uid") == Some("net.minecraft") {
                meta.minecraft = mc(ver(c).as_deref());
            }
        }
        for c in &comps {
            let uid = str_of(c, "uid").unwrap_or_default();
            match uid {
                "net.fabricmc.fabric-loader" | "net.minecraftforge" | "net.neoforged" | "org.quiltmc.quilt-loader" => set_loader(&mut meta, uid, ver(c).as_deref()),
                "com.mumfrey.liteloader" => meta.notes.push("LiteLoader VORDA не ставит — моды LiteLoader не заработают.".into()),
                _ => {}
            }
        }
    } else if let Some(v) = cfg.get("IntendedVersion") {
        meta.minecraft = mc(Some(v));
    }
    if cfg.get("OverrideMemory").is_some_and(|v| v == "true") {
        meta.memory_mb = memory(cfg.get("MaxMemAlloc").and_then(|v| v.parse().ok()));
    }
    if cfg.get("OverrideJavaArgs").is_some_and(|v| v == "true") {
        meta.jvm_args = cfg.get("JvmArgs").cloned().filter(|s| !s.trim().is_empty());
    }
    if cfg.get("ManagedPack").is_some_and(|v| v == "true") {
        let platform = match cfg.get("ManagedPackType").map(String::as_str) {
            Some("modrinth") => Some("modrinth"),
            Some("flame") => Some("curseforge"),
            _ => None,
        };
        if let (Some(platform), Some(id)) = (platform, cfg.get("ManagedPackID").filter(|s| !s.is_empty())) {
            meta.project = Some(Project { platform: platform.into(), project_id: id.clone(), file_id: cfg.get("ManagedPackVersionID").cloned().filter(|s| !s.is_empty()) });
        }
    }
    if let Some(key) = cfg.get("iconKey").filter(|k| !k.is_empty() && util::valid_file_name(k)) {
        meta.icon = ["png", "jpg", "jpeg", "gif", "webp"].iter().map(|e| icons.join(format!("{key}.{e}"))).find(|p| p.is_file());
    }
    if dir.join("jarmods").is_dir() && fs::read_dir(dir.join("jarmods")).is_ok_and(|mut d| d.next().is_some()) {
        meta.notes.push("Jar-моды (jarmods) Prism переносятся только файлами — VORDA их не подключает.".into());
    }
    Some(Found::new(brand, root, &game_dir, meta))
}

// ---------- ATLauncher ----------

pub fn atl_root(root: &Path) -> Vec<Found> {
    subdirs(&root.join("instances")).iter().filter_map(|d| atl_instance(root, d)).collect()
}

pub fn atl_instance(root: &Path, dir: &Path) -> Option<Found> {
    let j = json(&dir.join("instance.json"))?;
    let l = j.get("launcher")?;
    let mut meta = Meta { name: str_of(l, "name").map(str::to_owned).unwrap_or_else(|| dir_name(dir)), ..Default::default() };
    meta.minecraft = mc(str_of(l, "minecraftVersion").or_else(|| str_of(&j, "minecraftVersion")).or_else(|| str_of(&j, "id")));
    if let Some(lv) = l.get("loaderVersion").filter(|v| v.is_object()) {
        let kind = str_of(lv, "type").unwrap_or_default();
        let version = str_of(lv, "version").or_else(|| str_of(lv, "rawVersion"));
        if kind.eq_ignore_ascii_case("LegacyFabric") {
            meta.notes.push("Legacy Fabric VORDA не ставит — сборка перенесётся как есть.".into());
        } else {
            set_loader(&mut meta, kind, version);
        }
    }
    meta.memory_mb = memory(l.get("maximumMemory").and_then(Value::as_i64));
    meta.jvm_args = str_of(l, "javaArguments").map(str::to_owned);
    if let Some(id) = l.get("curseForgeProject").and_then(|p| p.get("id")).and_then(id_of) {
        meta.project = Some(Project { platform: "curseforge".into(), project_id: id, file_id: l.get("curseForgeFile").and_then(|f| f.get("id")).and_then(id_of) });
    } else if let Some(id) = l.get("modrinthProject").and_then(|p| p.get("id")).and_then(id_of) {
        meta.project = Some(Project { platform: "modrinth".into(), project_id: id, file_id: l.get("modrinthVersion").and_then(|f| f.get("id")).and_then(id_of) });
    }
    meta.icon = ["instance.png", "icon.png"].iter().map(|n| dir.join(n)).find(|p| p.is_file());
    Some(Found::new(Brand::AtLauncher, root, dir, meta).skipping(&["instance.json", "instance.png", "disabledmods", "instance.json.bak"]))
}

// ---------- GDLauncher (старый gdlauncher_next и новый Carbon) ----------

pub fn gdl_root(root: &Path) -> Vec<Found> {
    subdirs(&root.join("instances"))
        .iter()
        .filter_map(|d| if d.join("config.json").is_file() { gdl_legacy(root, d) } else { gdl_carbon(root, d) })
        .collect()
}

pub fn gdl_legacy(root: &Path, dir: &Path) -> Option<Found> {
    let j = json(&dir.join("config.json"))?;
    let mut meta = Meta { name: str_of(&j, "name").map(str::to_owned).unwrap_or_else(|| dir_name(dir)), ..Default::default() };
    if let Some(l) = j.get("loader").filter(|l| l.is_object()) {
        meta.minecraft = mc(str_of(l, "mcVersion"));
        set_loader(&mut meta, str_of(l, "loaderType").unwrap_or_default(), str_of(l, "loaderVersion"));
        if let Some(id) = l.get("projectID").and_then(id_of) {
            let platform = if str_of(l, "source") == Some("modrinth") { "modrinth" } else { "curseforge" };
            meta.project = Some(Project { platform: platform.into(), project_id: id, file_id: l.get("fileID").and_then(id_of) });
        }
    } else if let Some(arr) = j.get("modloader").and_then(Value::as_array) {
        // самый старый формат: ["fabric", "1.16.5", "0.11.3"]
        meta.minecraft = mc(arr.get(1).and_then(Value::as_str));
        set_loader(&mut meta, arr.first().and_then(Value::as_str).unwrap_or_default(), arr.get(2).and_then(Value::as_str));
    }
    meta.memory_mb = memory(j.get("javaMemory").and_then(Value::as_i64));
    meta.jvm_args = str_of(&j, "javaArgs").map(str::to_owned);
    meta.icon = str_of(&j, "background").filter(|b| util::valid_file_name(b)).map(|b| dir.join(b)).filter(|p| p.is_file());
    Some(Found::new(Brand::GdLauncher, root, dir, meta).skipping(&["config.json", "manifest.json", "natives"]))
}

/// Первый объект по ключу в глубину (форматы Carbon меняются от версии к версии).
fn deep<'a>(v: &'a Value, key: &str, depth: u32) -> Option<&'a Value> {
    if depth > 8 {
        return None;
    }
    match v {
        Value::Object(map) => map.get(key).or_else(|| map.values().find_map(|x| deep(x, key, depth + 1))),
        Value::Array(items) => items.iter().find_map(|x| deep(x, key, depth + 1)),
        _ => None,
    }
}

pub fn gdl_carbon(root: &Path, dir: &Path) -> Option<Found> {
    let j = json(&dir.join("instance.json"))?;
    let game_dir = dir.join("instance");
    if !game_dir.is_dir() {
        return None;
    }
    let mut meta = Meta { name: str_of(&j, "name").map(str::to_owned).unwrap_or_else(|| dir_name(dir)), ..Default::default() };
    meta.minecraft = mc(deep(&j, "release", 0).and_then(Value::as_str));
    if let Some(first) = deep(&j, "modloaders", 0).and_then(Value::as_array).and_then(|a| a.first()) {
        set_loader(&mut meta, str_of(first, "type_").or_else(|| str_of(first, "type")).unwrap_or_default(), str_of(first, "version"));
    }
    if let Some(mp) = deep(&j, "modpack", 0) {
        let (platform, inner) = if let Some(cf) = deep(mp, "Curseforge", 0) { ("curseforge", cf) } else if let Some(m) = deep(mp, "Modrinth", 0) { ("modrinth", m) } else { ("", mp) };
        if let Some(id) = inner.get("project_id").and_then(id_of).filter(|_| !platform.is_empty()) {
            meta.project = Some(Project { platform: platform.into(), project_id: id, file_id: inner.get("file_id").or_else(|| inner.get("version_id")).and_then(id_of) });
        }
    }
    meta.jvm_args = deep(&j, "extra_java_args", 0).and_then(Value::as_str).map(str::to_owned).filter(|s| !s.trim().is_empty());
    meta.icon = str_of(&j, "icon").filter(|b| util::valid_file_name(b)).map(|b| dir.join(b)).filter(|p| p.is_file());
    Some(Found::new(Brand::GdLauncher, root, &game_dir, meta))
}

// ---------- Modrinth App ----------

pub fn modrinth_root(root: &Path) -> Vec<Found> {
    let mut out = Vec::new();
    let mut base = root.join("profiles");
    if let Some(db) = Db::open(&root.join("app.db")) {
        if let Some(custom) = db
            .table("settings")
            .and_then(|rows| rows.into_iter().find_map(|r| r.get("custom_dir").and_then(|c| c.text().map(str::to_owned))))
            .map(PathBuf::from)
            .filter(|p| p.is_absolute() && p.join("profiles").is_dir())
        {
            base = custom.join("profiles");
        }
        for row in db.table("profiles").unwrap_or_default().into_iter().take(MAX_INSTANCES) {
            let get = |k: &str| row.get(k).and_then(|c| c.text()).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
            let Some(folder) = get("path").filter(|p| util::valid_file_name(p)) else { continue };
            let dir = base.join(&folder);
            if !dir.is_dir() {
                continue;
            }
            let mut meta = Meta { name: get("name").unwrap_or_else(|| folder.clone()), ..Default::default() };
            meta.minecraft = mc(get("game_version").as_deref());
            set_loader(&mut meta, &get("mod_loader").unwrap_or_default(), get("mod_loader_version").as_deref());
            meta.memory_mb = memory(row.get("override_mc_memory_max").and_then(|c| c.int()));
            meta.jvm_args = get("override_extra_launch_args")
                .and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
                .map(|a| a.join(" "))
                .filter(|s| !s.trim().is_empty());
            if let Some(id) = get("linked_project_id") {
                meta.project = Some(Project { platform: "modrinth".into(), project_id: id, file_id: get("linked_version_id") });
            }
            meta.icon = get("icon_path").map(PathBuf::from).filter(|p| p.is_absolute() && p.is_file());
            out.push(Found::new(Brand::Modrinth, root, &dir, meta).skipping(&["profile.json"]));
        }
        if !out.is_empty() {
            return out;
        }
    }
    for dir in subdirs(&base) {
        let mut meta = Meta { name: dir_name(&dir), ..Default::default() };
        if let Some(p) = json(&dir.join("profile.json")) {
            let m = p.get("metadata").cloned().unwrap_or(Value::Null);
            if let Some(n) = str_of(&m, "name") {
                meta.name = n.to_owned();
            }
            meta.minecraft = mc(str_of(&m, "game_version"));
            let lv = m.get("loader_version").and_then(|v| str_of(v, "id").map(str::to_owned).or_else(|| v.as_str().map(str::to_owned)));
            set_loader(&mut meta, str_of(&m, "loader").unwrap_or_default(), lv.as_deref());
            if let Some(id) = m.get("linked_data").and_then(|l| str_of(l, "project_id")) {
                meta.project = Some(Project { platform: "modrinth".into(), project_id: id.into(), file_id: m["linked_data"].get("version_id").and_then(id_of) });
            }
            meta.memory_mb = memory(p.get("memory").and_then(|v| v.get("maximum")).and_then(Value::as_i64));
            meta.jvm_args = p.get("java").and_then(|j| j.get("extra_arguments")).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" ")).filter(|s| !s.trim().is_empty());
            meta.icon = str_of(&m, "icon").map(PathBuf::from).filter(|p| p.is_absolute() && p.is_file());
        } else if !looks_like_game_dir(&dir) {
            continue;
        }
        out.push(Found::new(Brand::Modrinth, root, &dir, meta).skipping(&["profile.json"]));
    }
    out
}

// ---------- CurseForge App ----------

pub fn cf_root(root: &Path) -> Vec<Found> {
    subdirs(root).iter().filter_map(|d| cf_instance(root, d)).collect()
}

pub fn cf_instance(root: &Path, dir: &Path) -> Option<Found> {
    let j = json(&dir.join("minecraftinstance.json"))?;
    let mut meta = Meta { name: str_of(&j, "name").map(str::to_owned).unwrap_or_else(|| dir_name(dir)), ..Default::default() };
    let base = j.get("baseModLoader").filter(|b| b.is_object());
    meta.minecraft = mc(str_of(&j, "gameVersion").or_else(|| base.and_then(|b| str_of(b, "minecraftVersion"))));
    if let Some(b) = base {
        let name = str_of(b, "name").unwrap_or_default();
        let kind = match b.get("type").and_then(Value::as_i64) {
            Some(1) => "forge",
            Some(4) => "fabric",
            Some(5) => "quilt",
            Some(6) => "neoforge",
            _ => name.split('-').next().unwrap_or_default(),
        };
        let version = str_of(b, "forgeVersion").filter(|_| kind == "forge").map(str::to_owned).or_else(|| name.split_once('-').map(|(_, v)| v.to_string()));
        set_loader(&mut meta, kind, version.as_deref());
    }
    if j.get("isMemoryOverride").and_then(Value::as_bool) == Some(true) {
        meta.memory_mb = memory(j.get("allocatedMemory").and_then(Value::as_i64));
    }
    meta.jvm_args = str_of(&j, "javaArgsOverride").map(str::to_owned);
    let modpack = j.get("installedModpack").filter(|m| m.is_object());
    let project = j.get("projectID").and_then(id_of).filter(|p| p != "0").or_else(|| modpack.and_then(|m| m.get("addonID")).and_then(id_of));
    if let Some(id) = project {
        let file = j.get("fileID").and_then(id_of).filter(|f| f != "0").or_else(|| modpack.and_then(|m| m.get("installedFile")).and_then(|f| f.get("id")).and_then(id_of));
        meta.project = Some(Project { platform: "curseforge".into(), project_id: id, file_id: file });
    }
    meta.icon_url = modpack.and_then(|m| str_of(m, "thumbnailUrl")).filter(|u| u.starts_with("https://")).map(str::to_owned);
    Some(Found::new(Brand::CurseForge, root, dir, meta).skipping(&["minecraftinstance.json", "manifest.json", ".curseclient", "modlist.html", "profileImage"]))
}

// ---------- Официальный лаунчер, TLauncher, Legacy Launcher, SKLauncher (папка .minecraft) ----------

/// Свойства Java (`key=value`, экранирование `\:` `\\` `\uXXXX`).
pub fn properties(text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(['#', '!']) {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let mut s = String::new();
        let mut chars = v.trim().chars();
        while let Some(c) = chars.next() {
            if c != '\\' {
                s.push(c);
                continue;
            }
            match chars.next() {
                Some('u') => {
                    let hex: String = chars.by_ref().take(4).collect();
                    if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                        s.push(ch);
                    }
                }
                Some('n') => s.push('\n'),
                Some('t') => s.push('\t'),
                Some(o) => s.push(o),
                None => {}
            }
        }
        out.insert(k.trim().to_string(), s);
    }
    out
}

/// Что за версия `versions/<id>`: (Minecraft, загрузчик, версия загрузчика, OptiFine?).
pub fn version_info(versions: &Path, id: &str) -> (Option<String>, Option<LoaderKind>, Option<String>, bool) {
    let mut libs: Vec<String> = Vec::new();
    let mut args: Vec<String> = Vec::new();
    let mut current = id.to_string();
    let mut minecraft = None;
    for _ in 0..6 {
        if !util::valid_file_name(&current) {
            break;
        }
        let Some(j) = json(&versions.join(&current).join(format!("{current}.json"))) else {
            minecraft = Some(current.clone());
            break;
        };
        libs.extend(j["libraries"].as_array().into_iter().flatten().filter_map(|l| str_of(l, "name").map(str::to_owned)));
        args.extend(j["arguments"]["game"].as_array().into_iter().flatten().filter_map(|a| a.as_str().map(str::to_owned)));
        if let Some(legacy) = str_of(&j, "minecraftArguments") {
            args.extend(legacy.split_whitespace().map(str::to_owned));
        }
        match str_of(&j, "inheritsFrom") {
            Some(parent) => current = parent.to_string(),
            None => {
                minecraft = str_of(&j, "jar").map(str::to_owned).or_else(|| str_of(&j, "clientVersion").map(str::to_owned)).or(Some(current.clone()));
                break;
            }
        }
    }
    let arg = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    if let Some(v) = arg("--fml.mcVersion") {
        minecraft = Some(v);
    }
    let lib = |prefix: &str| libs.iter().find_map(|l| l.strip_prefix(prefix).map(|v| v.split(':').next().unwrap_or(v).to_string()));
    let optifine = libs.iter().any(|l| l.to_ascii_lowercase().starts_with("optifine:optifine:"));
    let mut loader = None;
    let mut version = None;
    if let Some(v) = lib("net.fabricmc:fabric-loader:") {
        (loader, version) = (Some(LoaderKind::Fabric), Some(v));
    } else if let Some(v) = lib("org.quiltmc:quilt-loader:") {
        (loader, version) = (Some(LoaderKind::Quilt), Some(v));
    } else if let Some(v) = arg("--fml.neoForgeVersion").or_else(|| lib("net.neoforged:neoforge:")).or_else(|| lib("net.neoforged:forge:")) {
        (loader, version) = (Some(LoaderKind::NeoForge), Some(v));
    } else if let Some(v) = arg("--fml.forgeVersion").or_else(|| lib("net.minecraftforge:forge:")).or_else(|| lib("net.minecraftforge:minecraftforge:")) {
        (loader, version) = (Some(LoaderKind::Forge), Some(v));
    }
    // id без json (TLauncher: «Fabric 1.20.1», «ForgeOptiFine 1.20.1»): Minecraft — из имени
    let id_lower = id.to_ascii_lowercase();
    if loader.is_none() {
        loader = if id_lower.contains("neoforge") {
            Some(LoaderKind::NeoForge)
        } else if id_lower.contains("forge") {
            Some(LoaderKind::Forge)
        } else if id_lower.contains("fabric") {
            Some(LoaderKind::Fabric)
        } else if id_lower.contains("quilt") {
            Some(LoaderKind::Quilt)
        } else {
            None
        };
    }
    let minecraft = minecraft.filter(|m| looks_like_release(m)).or_else(|| version_in(id)).filter(|m| valid_version_id(m));
    let version = version.and_then(|v| clean_loader_version(&v, minecraft.as_deref()));
    (minecraft, loader, version, optifine || id_lower.contains("optifine"))
}

fn looks_like_release(v: &str) -> bool {
    let mut parts = v.split('.');
    parts.next().is_some_and(|p| p.parse::<u32>().is_ok()) && parts.next().is_some_and(|p| p.parse::<u32>().is_ok()) || v.contains('w') && v.len() <= 8
}

/// Первая версия Minecraft вида 1.20.1 / 1.21 / 26.1 в строке.
pub fn version_in(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric() && bytes[i - 1] != b'.') {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            let cand = text[start..i].trim_end_matches('.');
            let dots = cand.matches('.').count();
            let major: u32 = cand.split('.').next().and_then(|m| m.parse().ok()).unwrap_or(0);
            if (1..=2).contains(&dots) && (major == 1 || (20..=99).contains(&major)) {
                return Some(cand.to_string());
            }
        } else {
            i += 1;
        }
    }
    None
}

#[derive(Default)]
struct Profile {
    name: String,
    version: String,
    game_dir: Option<PathBuf>,
    java_args: Option<String>,
    last_used: String,
    icon: Option<String>,
    memory: Option<i64>,
}

fn profiles(root: &Path) -> Vec<Profile> {
    let mut files: Vec<PathBuf> = Vec::new();
    for dir in [root.to_path_buf(), root.join("sklauncher")] {
        if let Ok(it) = fs::read_dir(&dir) {
            for e in it.filter_map(Result::ok).take(200) {
                let n = e.file_name().to_string_lossy().to_ascii_lowercase();
                if n.ends_with(".json") && n.contains("profiles") {
                    files.push(e.path());
                }
            }
        }
    }
    files.sort();
    let mut out = Vec::new();
    for f in files {
        let Some(j) = json(&f) else { continue };
        let Some(map) = j.get("profiles").and_then(Value::as_object) else { continue };
        for p in map.values().take(200) {
            let kind = str_of(p, "type").unwrap_or("custom");
            let version = str_of(p, "lastVersionId").map(str::to_owned).unwrap_or_else(|| kind.to_string());
            out.push(Profile {
                name: str_of(p, "name").map(str::to_owned).unwrap_or_default(),
                version,
                game_dir: str_of(p, "gameDir").map(PathBuf::from).filter(|d| d.is_absolute()),
                java_args: str_of(p, "javaArgs").map(str::to_owned),
                last_used: str_of(p, "lastUsed").unwrap_or_default().to_string(),
                icon: str_of(p, "icon").filter(|i| i.starts_with("data:image/")).map(str::to_owned),
                memory: None,
            });
        }
    }
    out
}

/// Самая новая установленная ванильная версия (для профилей «последний релиз»).
fn newest_release(versions: &Path) -> Option<String> {
    let mut best: Option<(String, String)> = None;
    for d in subdirs(versions) {
        let id = dir_name(&d);
        let Some(j) = json(&d.join(format!("{id}.json"))) else { continue };
        if str_of(&j, "type") != Some("release") || j.get("inheritsFrom").is_some() {
            continue;
        }
        let time = str_of(&j, "releaseTime").unwrap_or_default().to_string();
        if best.as_ref().is_none_or(|(t, _)| time > *t) {
            best = Some((time, id));
        }
    }
    best.map(|(_, id)| id)
}

pub fn dotminecraft_brand(root: &Path, configs: &[PathBuf]) -> Brand {
    if root.join("sklauncher").is_dir() {
        Brand::SkLauncher
    } else if configs.iter().any(|c| c.to_string_lossy().to_ascii_lowercase().contains("legacy") && c.is_dir()) {
        Brand::Legacy
    } else if root.join("TlauncherProfiles.json").is_file() || configs.iter().any(|c| c.join("tlauncher-2.0.properties").is_file()) {
        Brand::TLauncher
    } else {
        Brand::Official
    }
}

/// Папка `.minecraft` и игровые папки её профилей. `configs` — папки TLauncher/Legacy Launcher.
pub fn dotminecraft(brand: Brand, root: &Path, configs: &[PathBuf]) -> Vec<Found> {
    let versions = root.join("versions");
    let mut groups: Vec<(PathBuf, Profile)> = Vec::new();
    let mut add = |dir: PathBuf, p: Profile| match groups.iter_mut().find(|(d, _)| same(d, &dir)) {
        Some((_, best)) if p.last_used > best.last_used => *best = p,
        Some(_) => {}
        None => groups.push((dir, p)),
    };
    for p in profiles(root) {
        let dir = p.game_dir.clone().unwrap_or_else(|| root.to_path_buf());
        if dir.is_dir() {
            add(dir, p);
        }
    }
    // TLauncher / Legacy Launcher: выбранная версия и папка игры — в их .properties
    for cfg in configs {
        let Ok(it) = fs::read_dir(cfg) else { continue };
        for e in it.filter_map(Result::ok).take(100) {
            if !e.file_name().to_string_lossy().ends_with(".properties") {
                continue;
            }
            let Some(t) = text(&e.path()) else { continue };
            let props = properties(&t);
            let Some(version) = props.get("login.version.game").or_else(|| props.get("login.version")).cloned() else { continue };
            let dir = props.get("minecraft.gamedir").map(PathBuf::from).filter(|d| d.is_absolute() && d.is_dir()).unwrap_or_else(|| root.to_path_buf());
            let memory = props.get("minecraft.memory.ram2").or_else(|| props.get("minecraft.memory")).and_then(|m| m.trim().parse::<i64>().ok());
            let p = Profile { name: String::new(), version, game_dir: None, java_args: props.get("minecraft.javaargs").cloned().filter(|s| !s.trim().is_empty()), last_used: "~".into(), icon: None, memory };
            add(dir, p);
        }
    }
    if groups.is_empty() && looks_like_game_dir(root) {
        groups.push((root.to_path_buf(), Profile::default()));
    }
    let mut out = Vec::new();
    for (dir, p) in groups {
        // Профиль с отдельной папкой, но версии в общей .minecraft
        let mut id = p.version.clone();
        if matches!(id.as_str(), "latest-release" | "latest-snapshot" | "") {
            id = newest_release(&versions).unwrap_or_default();
        }
        let mut meta = Meta::default();
        if !id.is_empty() {
            let (minecraft, loader, version, optifine) = version_info(&versions, &id);
            meta.minecraft = minecraft;
            meta.loader = loader;
            meta.loader_version = version;
            if optifine {
                meta.notes.push("OptiFine не переносится как загрузчик: в VORDA вместо него — Sodium/Embeddium или FPS-бустер.".into());
            }
        }
        let shared = same(&dir, root);
        meta.name = if !p.name.trim().is_empty() {
            p.name.trim().to_string()
        } else if shared {
            match &meta.minecraft {
                Some(v) => format!("{} {v}", brand.title()),
                None => brand.title().to_string(),
            }
        } else {
            dir_name(&dir)
        };
        if shared && groups_len_hint(root) > 1 {
            meta.notes.push("В общей папке .minecraft стоят разные версии — берём ту, в которую играли последней. Моды и миры общие.".into());
        }
        meta.jvm_args = p.java_args.clone();
        meta.memory_mb = memory(p.memory);
        meta.icon_data = p.icon.clone();
        out.push(Found::new(brand, root, &dir, meta));
    }
    out
}

/// Сколько разных версий с загрузчиком/без стоит в versions (для подсказки про общую папку).
fn groups_len_hint(root: &Path) -> usize {
    subdirs(&root.join("versions")).len()
}

fn same(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        let s = p.to_string_lossy().replace('\\', "/");
        let s = s.trim_end_matches('/').to_string();
        if cfg!(windows) { s.to_lowercase() } else { s }
    };
    norm(a) == norm(b)
}

// ---------- Папка без описания: угадываем по модам ----------

pub fn looks_like_game_dir(dir: &Path) -> bool {
    ["mods", "saves", "config", "resourcepacks", "options.txt", "servers.dat"].iter().any(|n| dir.join(n).exists())
}

fn zip_text(archive: &mut zip::ZipArchive<fs::File>, name: &str) -> Option<String> {
    let file = archive.by_name(name).ok()?;
    if file.size() > 512 * 1024 {
        return None;
    }
    let mut s = String::new();
    file.take(512 * 1024).read_to_string(&mut s).ok()?;
    Some(s)
}

/// Загрузчик и версия Minecraft по модам в `mods/` (голоса по метаданным jar).
pub fn infer_from_mods(game_dir: &Path) -> (Option<LoaderKind>, Option<String>) {
    let mut votes: HashMap<&'static str, u32> = HashMap::new();
    let mut versions: HashMap<String, u32> = HashMap::new();
    let Ok(it) = fs::read_dir(game_dir.join("mods")) else { return (None, None) };
    let mut quilt_only = 0;
    for e in it.filter_map(Result::ok).take(300) {
        let p = e.path();
        if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("jar")) {
            continue;
        }
        let Ok(f) = fs::File::open(&p) else { continue };
        let Ok(mut z) = zip::ZipArchive::new(f) else { continue };
        let fabric = zip_text(&mut z, "fabric.mod.json");
        let quilt = zip_text(&mut z, "quilt.mod.json");
        let neo = zip_text(&mut z, "META-INF/neoforge.mods.toml");
        let forge = zip_text(&mut z, "META-INF/mods.toml");
        let mut mc_range = None;
        if let Some(t) = &fabric {
            *votes.entry("fabric").or_default() += 1;
            if let Ok(j) = serde_json::from_str::<Value>(t) {
                let dep = &j["depends"]["minecraft"];
                mc_range = dep.as_str().map(str::to_owned).or_else(|| dep.as_array().and_then(|a| a.first()).and_then(Value::as_str).map(str::to_owned));
            }
        } else if let Some(t) = &quilt {
            quilt_only += 1;
            *votes.entry("fabric").or_default() += 1;
            mc_range = version_in(t.split("\"minecraft\"").nth(1).unwrap_or_default());
        } else if let Some(t) = neo.as_ref().or(forge.as_ref()) {
            *votes.entry(if neo.is_some() { "neoforge" } else { "forge" }).or_default() += 1;
            if let Some(after) = t.split("modId=\"minecraft\"").nth(1).or_else(|| t.split("modId = \"minecraft\"").nth(1)) {
                mc_range = after.split("versionRange").nth(1).and_then(version_in);
            }
        } else if zip_text(&mut z, "mcmod.info").is_some() {
            *votes.entry("forge").or_default() += 1;
        }
        if let Some(v) = mc_range.as_deref().and_then(version_in) {
            *versions.entry(v).or_default() += 1;
        }
    }
    let loader = votes.into_iter().max_by_key(|(k, n)| (*n, *k == "fabric")).and_then(|(k, _)| loader_kind(k));
    let loader = if loader == Some(LoaderKind::Fabric) && quilt_only > 0 { Some(LoaderKind::Quilt) } else { loader };
    let minecraft = versions.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(a.0.matches('.').count().cmp(&b.0.matches('.').count()))).map(|(v, _)| v);
    (loader, minecraft)
}

/// «Указать папку вручную»: что это за папка — корень лаунчера, одна сборка или просто папка игры.
pub fn detect_folder(path: &Path) -> Vec<Found> {
    if let Some(brand) = mmc_brand(path) {
        return mmc_root(brand, path);
    }
    if path.join("instance.cfg").is_file() {
        let root = path.parent().and_then(Path::parent).unwrap_or(path);
        return mmc_instance(Brand::Prism, root, path, &root.join("icons")).into_iter().collect();
    }
    if path.join("minecraftinstance.json").is_file() {
        return cf_instance(path.parent().unwrap_or(path), path).into_iter().collect();
    }
    if subdirs(path).iter().any(|d| d.join("minecraftinstance.json").is_file()) {
        return cf_root(path);
    }
    if path.join("instance.json").is_file() && json(&path.join("instance.json")).is_some_and(|j| j.get("launcher").is_some()) {
        return atl_instance(path, path).into_iter().collect();
    }
    let inner = subdirs(&path.join("instances"));
    if inner.iter().any(|d| json(&d.join("instance.json")).is_some_and(|j| j.get("launcher").is_some())) {
        return atl_root(path);
    }
    if inner.iter().any(|d| d.join("config.json").is_file() || d.join("instance.json").is_file() && d.join("instance").is_dir()) {
        return gdl_root(path);
    }
    if path.join("config.json").is_file() && json(&path.join("config.json")).is_some_and(|j| j.get("loader").is_some() || j.get("modloader").is_some()) {
        return gdl_legacy(path, path).into_iter().collect();
    }
    if path.join("instance.json").is_file() && path.join("instance").is_dir() {
        return gdl_carbon(path, path).into_iter().collect();
    }
    if path.join("app.db").is_file() || path.join("profiles").is_dir() && !path.join("versions").is_dir() {
        return modrinth_root(path);
    }
    if path.join("profile.json").is_file() {
        return modrinth_root(path.parent().and_then(Path::parent).unwrap_or(path)).into_iter().filter(|f| same(&f.game_dir, path)).collect();
    }
    if path.join("versions").is_dir() || path.join("launcher_profiles.json").is_file() {
        let configs = vec![path.to_path_buf()];
        return dotminecraft(dotminecraft_brand(path, &configs), path, &configs);
    }
    if looks_like_game_dir(path) {
        let mut meta = Meta { name: dir_name(path), ..Default::default() };
        // Prism: пользователь указал саму .minecraft внутри сборки
        if let Some(inst) = path.parent().filter(|p| p.join("instance.cfg").is_file()) {
            let root = inst.parent().and_then(Path::parent).unwrap_or(inst);
            if let Some(f) = mmc_instance(Brand::Prism, root, inst, &root.join("icons")) {
                return vec![f];
            }
        }
        if matches!(meta.name.as_str(), ".minecraft" | "minecraft") {
            if let Some(parent) = path.parent() {
                meta.name = dir_name(parent);
            }
        }
        return vec![Found::new(Brand::Folder, path, path, meta)];
    }
    // папка со сборками внутри (по одной на подпапку)
    subdirs(path).iter().filter(|d| looks_like_game_dir(d)).map(|d| Found::new(Brand::Folder, path, d, Meta { name: dir_name(d), ..Default::default() })).collect()
}
