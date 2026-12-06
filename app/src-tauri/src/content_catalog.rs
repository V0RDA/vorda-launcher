//! Каталог контента: один поиск по Modrinth и CurseForge (моды, сборки, ресурспаки, шейдеры, датапаки, плагины),
//! слияние дублей, фильтр совместимости с целью (MC + загрузчик + Connector), план сборщика своей сборки
//! (зависимости и конфликты по метаданным, без скачивания) и установка одной кнопкой.
//!
//! Логика и решения — `docs/CONTENT-CATALOG.md`. Проверка jar здесь не дублируется: моды ставит
//! `modinstall::install` (зависимости, чужой загрузчик, откат при fatal), итог — `library::verify_pack`.
//!
//! Правила API: свой User-Agent (`net::USER_AGENT`), Modrinth ≤ 240 запросов/мин и уважение `X-Ratelimit-*`,
//! не больше 4 запросов одновременно, кэш в памяти и на диске (офлайн — последняя выдача с `stale: true`).
//! Ключ CurseForge (только отладочная сборка): `VORDA_CF_KEY` или файл ключа в профиле → иначе прокси сайта (вход VORDA)
//! → выключен. Ключ не логируется и не попадает в ошибки.
use crate::account::Accounts;
use crate::content::{self, ContentKind};
use crate::modinstall;
use crate::net;
use crate::util::{self, Cancel, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const PAGE_SIZE: u32 = 20;
const MR_API: &str = "https://api.modrinth.com/v2";
const CF_API: &str = "https://api.curseforge.com";
const MR_PER_MINUTE: usize = 240;
const DISK_LIMIT: u64 = 64 * 1024 * 1024;
const PLAN_NODES: usize = 300;
/// Сколько версий проектов плана качать одной параллельной волной (одновременно — не больше gate()).
const PLAN_WAVE: usize = 48;

// ---------- Типы ----------

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Mod,
    Modpack,
    Resourcepack,
    Shader,
    Datapack,
    Plugin,
    /// Карта (мир): CurseForge «Worlds». У Modrinth такого типа нет (проверено 23.11.2026: `/v2/tag/project_type`).
    World,
}

impl Kind {
    /// `project_type` в фасетах Modrinth (plugin и datapack — виртуальные типы поверх `mod`).
    pub fn mr_type(self) -> &'static str {
        match self {
            Kind::Mod => "mod",
            Kind::Modpack => "modpack",
            Kind::Resourcepack => "resourcepack",
            Kind::Shader => "shader",
            Kind::Datapack => "datapack",
            Kind::Plugin => "plugin",
            Kind::World => "world",
        }
    }
    /// classId CurseForge.
    pub fn cf_class(self) -> u64 {
        match self {
            Kind::Mod => 6,
            Kind::Modpack => 4471,
            Kind::Resourcepack => 12,
            Kind::Shader => 6552,
            Kind::Datapack => 6945,
            Kind::Plugin => 5,
            Kind::World => 17,
        }
    }
    pub fn from_cf_class(class: u64) -> Option<Kind> {
        [Kind::Mod, Kind::Modpack, Kind::Resourcepack, Kind::Shader, Kind::Datapack, Kind::Plugin, Kind::World].into_iter().find(|k| k.cf_class() == class)
    }
    fn cf_section(self) -> &'static str {
        match self {
            Kind::Mod => "mc-mods",
            Kind::Modpack => "modpacks",
            Kind::Resourcepack => "texture-packs",
            Kind::Shader => "shaders",
            Kind::Datapack => "data-packs",
            Kind::Plugin => "bukkit-plugins",
            Kind::World => "worlds",
        }
    }
}

/// Цель: во что ставим (клиентская сборка или сервер).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Target {
    pub minecraft: String,
    /// fabric | forge | neoforge | quilt | vanilla | paper | purpur | folia | spigot | velocity | bungeecord | waterfall
    pub loader: String,
    pub loader_version: Option<String>,
    /// В сборке (или корзине) есть Sinytra Connector.
    pub connector: bool,
    /// В сборке включён OptiFine (optifine.rs): шейдеры работают через него.
    pub optifine: bool,
}

const SERVER_CORES: &[&str] = &["paper", "purpur", "folia", "spigot", "bukkit", "velocity", "bungeecord", "waterfall", "sponge"];
const MOD_LOADERS: &[&str] = &["fabric", "forge", "neoforge", "quilt", "liteloader", "modloader", "rift", "legacy-fabric", "babric", "ornithe", "nilloader", "java-agent", "bta-babric"];
const SHADER_LOADERS: &[&str] = &["iris", "optifine", "canvas", "vanilla"];
const OTHER_LOADERS: &[&str] = &["datapack", "minecraft", "geyser"];

impl Target {
    pub fn loader(&self) -> &str {
        self.loader.as_str()
    }
    pub fn is_server(&self) -> bool {
        SERVER_CORES.contains(&self.loader())
    }
    fn is_proxy(&self) -> bool {
        matches!(self.loader(), "velocity" | "bungeecord" | "waterfall")
    }
}

/// На каких платформах плагинов работает ядро сервера.
pub fn plugin_platforms(core: &str) -> &'static [&'static str] {
    match core {
        "paper" => &["paper", "spigot", "bukkit"],
        "purpur" => &["purpur", "paper", "spigot", "bukkit"],
        // Folia — многопоточное ядро: обычные плагины на нём не запускаются, только отмеченные «folia».
        "folia" => &["folia"],
        "spigot" | "bukkit" => &["spigot", "bukkit"],
        "velocity" => &["velocity"],
        "bungeecord" | "waterfall" => &["bungeecord", "waterfall"],
        "sponge" => &["sponge"],
        _ => &[],
    }
}

fn mc_tuple(v: &str) -> Option<(u32, u32, u32)> {
    crate::runtime::version::mc_tuple(v)
}

/// Sinytra Connector: Forge 1.20.1 (1.0.x) и NeoForge 1.21.1 (2.x).
pub fn bridge_possible(loader: &str, minecraft: &str) -> bool {
    matches!((loader, minecraft), ("forge", "1.20.1") | ("neoforge", "1.21.1"))
}

/// Какой мод нужен шейдерам на этой цели: Iris (Fabric/Quilt, NeoForge ≥ 1.21) или Oculus (Forge 1.16.5–1.20.1).
pub fn shader_mod(loader: &str, minecraft: &str) -> Option<&'static str> {
    let t = mc_tuple(minecraft)?;
    let modern = t.0 >= 26 || (t.0 == 1 && t.1 >= 21);
    match loader {
        "fabric" | "quilt" if t.0 >= 26 || (t.0 == 1 && t.1 >= 16) => Some("iris"),
        "neoforge" if modern => Some("iris"),
        "neoforge" if minecraft == "1.20.1" => Some("oculus"),
        "forge" if t.0 == 1 && (t.1, t.2) >= (16, 5) && (t.1, t.2) <= (20, 1) => Some("oculus"),
        _ => None,
    }
}

/// Чем на этой цели работают шейдеры: Iris/Oculus (мод с Modrinth), «optifine» (включён в сборке или его можно
/// включить: Forge и Minecraft без модов любой версии, Fabric 1.14–1.15 через OptiFabric) или ничем.
pub fn shader_support(target: &Target) -> Option<&'static str> {
    if target.optifine && matches!(target.loader(), "forge" | "vanilla" | "" | "fabric") {
        return Some("optifine");
    }
    shader_mod(target.loader(), &target.minecraft).or_else(|| crate::optifine::possible(target.loader(), &target.minecraft).then_some("optifine"))
}

/// Шейдерам нужно включить OptiFine (его нет в сборке, а Iris/Oculus здесь нет).
pub fn needs_optifine(target: &Target) -> bool {
    !target.optifine && shader_support(target) == Some("optifine")
}

fn loader_title(l: &str) -> String {
    match l {
        "neoforge" => "NeoForge".into(),
        "bungeecord" => "BungeeCord".into(),
        "optifine" => "OptiFine".into(),
        other => {
            let mut c = other.chars();
            c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SourceRef {
    pub source: String,
    pub id: String,
    pub slug: String,
    pub url: String,
    pub downloads: u64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Compat {
    /// ok | needs | bridge | warning | no
    pub status: String,
    pub reason: String,
    #[serde(default)]
    pub needs: Vec<String>,
}

fn compat_of(status: &str, reason: impl Into<String>) -> Compat {
    Compat { status: status.into(), reason: reason.into(), needs: Vec::new() }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    /// `mr:<id>` или `cf:<id>`; у слитой карточки — ключ Modrinth.
    pub key: String,
    pub kind: Kind,
    pub title: String,
    pub summary: String,
    /// Коротко по-русски от VORDA AI (сайт: `mod-notes`, перевод описания автора до 140 знаков).
    pub summary_ru: Option<String>,
    pub authors: Vec<String>,
    pub icon: Option<String>,
    pub downloads: u64,
    pub updated: Option<String>,
    pub categories: Vec<String>,
    pub loaders: Vec<String>,
    pub game_versions: Vec<String>,
    pub sources: Vec<SourceRef>,
    pub compat: Option<Compat>,
    pub client_side: Option<String>,
    pub server_side: Option<String>,
    pub source_url: Option<String>,
}

// ---------- Разбор ответов ----------

fn st(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or_default().to_string()
}
fn strs(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
}
fn num(v: &Value) -> u64 {
    v.as_u64().or_else(|| v.as_f64().map(|f| f.max(0.0) as u64)).unwrap_or(0)
}
fn https(v: Option<&str>) -> Option<String> {
    v.filter(|u| u.starts_with("https://") && u.len() < 600).map(str::to_string)
}
fn push_unique(list: &mut Vec<String>, item: String) {
    if !item.is_empty() && !list.contains(&item) {
        list.push(item);
    }
}
fn valid_mr_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

fn split_categories(all: &[String]) -> (Vec<String>, Vec<String>) {
    let mut cats = Vec::new();
    let mut loaders = Vec::new();
    for c in all {
        let known = MOD_LOADERS.contains(&c.as_str()) || SERVER_CORES.contains(&c.as_str()) || SHADER_LOADERS.contains(&c.as_str()) || OTHER_LOADERS.contains(&c.as_str());
        if known {
            push_unique(&mut loaders, c.clone());
        } else {
            push_unique(&mut cats, c.clone());
        }
    }
    (cats, loaders)
}

fn mr_kind(project_type: &str, asked: Kind) -> Kind {
    match project_type {
        "modpack" => Kind::Modpack,
        "resourcepack" => Kind::Resourcepack,
        "shader" => Kind::Shader,
        _ => asked,
    }
}

fn mr_url(kind: Kind, slug: &str) -> String {
    format!("https://modrinth.com/{}/{slug}", kind.mr_type())
}

/// Одна запись выдачи `GET /v2/search`.
pub fn parse_mr_hit(h: &Value, asked: Kind) -> Option<Hit> {
    let id = h["project_id"].as_str().filter(|i| valid_mr_id(i))?.to_string();
    let slug = st(h, "slug");
    let kind = mr_kind(h["project_type"].as_str().unwrap_or(""), asked);
    let mut all = strs(&h["categories"]);
    for c in strs(&h["display_categories"]) {
        push_unique(&mut all, c);
    }
    let (categories, loaders) = split_categories(&all);
    let downloads = num(&h["downloads"]);
    Some(Hit {
        key: format!("mr:{id}"),
        kind,
        title: util::clean_text(h["title"].as_str().unwrap_or(&slug), 80),
        summary: util::clean_text(h["description"].as_str().unwrap_or(""), 240),
        summary_ru: None,
        authors: h["author"].as_str().map(|a| vec![util::clean_text(a, 40)]).unwrap_or_default(),
        icon: https(h["icon_url"].as_str()),
        downloads,
        updated: h["date_modified"].as_str().map(str::to_string),
        categories,
        loaders,
        game_versions: strs(&h["versions"]),
        sources: vec![SourceRef { source: "modrinth".into(), id, url: mr_url(kind, &slug), slug, downloads }],
        compat: None,
        client_side: h["client_side"].as_str().map(str::to_string),
        server_side: h["server_side"].as_str().map(str::to_string),
        source_url: None,
    })
}

pub fn parse_mr_search(v: &Value, asked: Kind) -> (Vec<Hit>, u64) {
    let hits = v["hits"].as_array().into_iter().flatten().filter_map(|h| parse_mr_hit(h, asked)).collect();
    (hits, num(&v["total_hits"]))
}

/// Категории CurseForge → общие темы каталога.
fn cf_topic(name: &str) -> String {
    match name {
        "Performance" => "optimization",
        "Technology" => "technology",
        "Magic" => "magic",
        "Adventure and RPG" => "adventure",
        "World Gen" => "worldgen",
        "Utility & QoL" => "utility",
        "API and Library" => "library",
        "Storage" => "storage",
        "Mobs" => "mobs",
        "Armor, Tools, and Weapons" => "equipment",
        "Food" => "food",
        "Cosmetic" | "Decoration" => "decoration",
        // Ресурспаки, шейдеры и карты — к тем же словам, что у Modrinth и жанров каталога.
        "Photo Realistic" | "Realistic" => "realistic",
        "Traditional" | "Vanilla" => "vanilla-like",
        "Medieval" => "medieval",
        "Fantasy" => "fantasy",
        "Adventure" => "adventure",
        "Parkour" => "parkour",
        "Puzzle" => "puzzle",
        "Survival" => "survival",
        "Game Map" => "minigame",
        "Creation" => "build",
        "Modded World" => "modded-world",
        other => other,
    }
    .to_string()
}

fn cf_loader(code: u64) -> Option<&'static str> {
    match code {
        1 => Some("forge"),
        4 => Some("fabric"),
        5 => Some("quilt"),
        6 => Some("neoforge"),
        _ => None,
    }
}

/// Проект CurseForge: и «сырой» ответ API (`/v1/mods/search`, `/v1/mods/{id}`), и урезанный прокси сайта (`trimMod`).
pub fn parse_cf_mod(m: &Value, asked: Option<Kind>) -> Option<Hit> {
    let id = m["id"].as_u64()?;
    let slug = st(m, "slug");
    let kind = asked.or_else(|| m["classId"].as_u64().and_then(Kind::from_cf_class)).unwrap_or_default();
    let downloads = if m["downloadCount"].is_null() { num(&m["downloads"]) } else { num(&m["downloadCount"]) };
    let icon = https(m["logo"]["thumbnailUrl"].as_str().or(m["logo"]["url"].as_str()).or(m["logo"].as_str()));
    let name_of = |x: &Value| x["name"].as_str().or(x.as_str()).map(str::to_string);
    let authors = m["authors"].as_array().into_iter().flatten().filter_map(name_of).map(|a| util::clean_text(&a, 40)).take(6).collect();
    let mut categories = Vec::new();
    for c in m["categories"].as_array().into_iter().flatten().filter_map(name_of) {
        push_unique(&mut categories, cf_topic(&c));
    }
    let mut loaders = Vec::new();
    let mut game_versions = Vec::new();
    for f in m["latestFilesIndexes"].as_array().into_iter().flatten() {
        push_unique(&mut game_versions, st(f, "gameVersion"));
        if let Some(l) = f["modLoader"].as_u64().and_then(cf_loader) {
            push_unique(&mut loaders, l.to_string());
        }
    }
    for f in m["latest"].as_array().into_iter().flatten() {
        push_unique(&mut game_versions, st(f, "gameVersion"));
        if let Some(l) = f["loader"].as_str() {
            push_unique(&mut loaders, l.to_ascii_lowercase());
        }
    }
    game_versions.retain(|v| v.starts_with(|c: char| c.is_ascii_digit()));
    let url = https(m["links"]["websiteUrl"].as_str().or(m["website"].as_str()))
        .unwrap_or_else(|| format!("https://www.curseforge.com/minecraft/{}/{slug}", kind.cf_section()));
    Some(Hit {
        key: format!("cf:{id}"),
        kind,
        title: util::clean_text(m["name"].as_str().unwrap_or(&slug), 80),
        summary: util::clean_text(m["summary"].as_str().unwrap_or(""), 240),
        summary_ru: None,
        authors,
        icon,
        downloads,
        updated: m["dateModified"].as_str().or(m["updated"].as_str()).map(str::to_string),
        categories,
        loaders,
        game_versions,
        sources: vec![SourceRef { source: "curseforge".into(), id: id.to_string(), slug, url, downloads }],
        compat: None,
        client_side: None,
        server_side: None,
        source_url: https(m["links"]["sourceUrl"].as_str().or(m["sourceUrl"].as_str())),
    })
}

/// Выдача поиска CurseForge: `{data, pagination}` (API) или `{items, total}` (прокси).
pub fn parse_cf_search(v: &Value, asked: Kind) -> (Vec<Hit>, u64) {
    let list = v["data"].as_array().or(v["items"].as_array());
    let hits = list.into_iter().flatten().filter_map(|m| parse_cf_mod(m, Some(asked))).collect();
    let total = if v["pagination"].is_object() { num(&v["pagination"]["totalCount"]) } else { num(&v["total"]) };
    (hits, total.min(10_000))
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Dep {
    /// `mr:<проект>`, `mrv:<версия>` или `cf:<проект>`.
    pub key: String,
    /// required | optional | incompatible | embedded
    pub kind: String,
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub id: String,
    /// Ключ проекта, которому принадлежит версия.
    pub project: String,
    pub name: String,
    pub number: String,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    /// release | beta | alpha
    #[serde(rename = "type")]
    pub kind: String,
    pub published: Option<String>,
    pub downloads: u64,
    pub file_name: Option<String>,
    pub size: u64,
    pub dependencies: Vec<Dep>,
    #[serde(skip)]
    pub url: Option<String>,
    #[serde(skip)]
    pub sha1: Option<String>,
}

/// `GET /v2/project/{id}/version` или `/v2/version/{id}` (одиночный объект).
pub fn parse_mr_versions(v: &Value) -> Vec<Version> {
    let one = |x: &Value| -> Option<Version> {
        let id = x["id"].as_str().filter(|i| valid_mr_id(i))?.to_string();
        let file = x["files"].as_array().into_iter().flatten().find(|f| f["primary"] == true).or_else(|| x["files"].get(0));
        let dependencies = x["dependencies"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|d| {
                let key = match (d["project_id"].as_str(), d["version_id"].as_str()) {
                    (Some(p), _) if valid_mr_id(p) => format!("mr:{p}"),
                    (_, Some(v)) if valid_mr_id(v) => format!("mrv:{v}"),
                    _ => return None,
                };
                Some(Dep { key, kind: st(d, "dependency_type") })
            })
            .collect();
        Some(Version {
            project: format!("mr:{}", st(x, "project_id")),
            name: util::clean_text(x["name"].as_str().unwrap_or(""), 120),
            number: util::clean_text(x["version_number"].as_str().unwrap_or(""), 80),
            game_versions: strs(&x["game_versions"]),
            loaders: strs(&x["loaders"]),
            kind: x["version_type"].as_str().unwrap_or("release").to_string(),
            published: x["date_published"].as_str().map(str::to_string),
            downloads: num(&x["downloads"]),
            file_name: file.and_then(|f| f["filename"].as_str()).filter(|n| util::valid_file_name(n)).map(str::to_string),
            size: file.map(|f| num(&f["size"])).unwrap_or(0),
            url: file.and_then(|f| https(f["url"].as_str())),
            sha1: file.and_then(|f| f["hashes"]["sha1"].as_str()).filter(|h| util::is_hex(h, 40)).map(str::to_string),
            dependencies,
            id,
        })
    };
    match v {
        Value::Array(list) => list.iter().filter_map(one).collect(),
        Value::Object(_) => one(v).into_iter().collect(),
        _ => Vec::new(),
    }
}

/// Файлы CurseForge: `{data:[…]}` (API) или `{files:[…]}` (прокси `trimFile`).
pub fn parse_cf_files(v: &Value, project: u64) -> Vec<Version> {
    let list = v["data"].as_array().or(v["files"].as_array());
    let mut out: Vec<Version> = list
        .into_iter()
        .flatten()
        .filter(|f| f["isServerPack"] != true && f["serverPack"] != true)
        .filter_map(|f| {
            let id = f["id"].as_u64()?;
            let all = strs(&f["gameVersions"]);
            let mut loaders: Vec<String> = all.iter().filter(|g| matches!(g.to_ascii_lowercase().as_str(), "forge" | "fabric" | "quilt" | "neoforge")).map(|g| g.to_ascii_lowercase()).collect();
            for l in strs(&f["loaders"]) {
                push_unique(&mut loaders, l.to_ascii_lowercase());
            }
            let sha1 = f["hashes"].as_array().into_iter().flatten().find(|h| h["algo"] == 1).and_then(|h| h["value"].as_str()).or(f["sha1"].as_str());
            let mut dependencies: Vec<Dep> = f["dependencies"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|d| {
                    let kind = match d["relationType"].as_u64()? {
                        1 => "embedded",
                        2 => "optional",
                        3 => "required",
                        5 => "incompatible",
                        _ => return None,
                    };
                    Some(Dep { key: format!("cf:{}", d["modId"].as_u64()?), kind: kind.into() })
                })
                .collect();
            for r in f["required"].as_array().into_iter().flatten().filter_map(Value::as_u64) {
                dependencies.push(Dep { key: format!("cf:{r}"), kind: "required".into() });
            }
            Some(Version {
                id: id.to_string(),
                project: format!("cf:{}", f["modId"].as_u64().unwrap_or(project)),
                name: util::clean_text(f["displayName"].as_str().or(f["name"].as_str()).unwrap_or(""), 120),
                number: util::clean_text(f["fileName"].as_str().unwrap_or(""), 120),
                game_versions: all.into_iter().filter(|g| g.starts_with(|c: char| c.is_ascii_digit())).collect(),
                loaders,
                kind: match f["releaseType"].as_u64().unwrap_or(1) {
                    2 => "beta",
                    3 => "alpha",
                    _ => "release",
                }
                .into(),
                published: f["fileDate"].as_str().or(f["date"].as_str()).map(str::to_string),
                downloads: num(&f["downloadCount"]),
                file_name: f["fileName"].as_str().filter(|n| util::valid_file_name(n)).map(str::to_string),
                size: if f["fileLength"].is_null() { num(&f["size"]) } else { num(&f["fileLength"]) },
                url: https(f["downloadUrl"].as_str()),
                sha1: sha1.filter(|h| util::is_hex(h, 40)).map(str::to_string),
                dependencies,
            })
        })
        .collect();
    out.sort_by(|a, b| b.published.cmp(&a.published));
    out
}

// ---------- Слияние дублей ----------

/// «Sodium (Fabric)», «sodium-fabric», «Sodium» → «sodium».
pub fn norm_name(s: &str) -> String {
    let mut out: String = s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    for _ in 0..2 {
        for suffix in ["neoforge", "forge", "fabric", "quilt", "mod"] {
            if let Some(rest) = out.strip_suffix(suffix) {
                if rest.chars().count() >= 3 {
                    out = rest.to_string();
                }
            }
        }
    }
    out
}

fn norm_url(u: &str) -> String {
    u.trim().trim_end_matches('/').trim_end_matches(".git").to_ascii_lowercase().replace("http://", "https://").replace("://www.", "://")
}

/// Один ли это проект на двух площадках: совпал slug или название **и** автор или адрес исходников.
pub fn same_project(a: &Hit, b: &Hit) -> bool {
    let slug = |h: &Hit| h.sources.first().map(|s| norm_name(&s.slug)).unwrap_or_default();
    let name_match = (!slug(a).is_empty() && slug(a) == slug(b)) || (!a.title.is_empty() && norm_name(&a.title) == norm_name(&b.title));
    if !name_match {
        return false;
    }
    let author_match = a.authors.iter().any(|x| b.authors.iter().any(|y| x.eq_ignore_ascii_case(y)));
    let source_match = matches!((&a.source_url, &b.source_url), (Some(x), Some(y)) if norm_url(x) == norm_url(y));
    author_match || source_match
}

fn absorb(into: &mut Hit, other: Hit) {
    into.downloads += other.downloads;
    if other.updated > into.updated {
        into.updated = other.updated;
    }
    if into.icon.is_none() {
        into.icon = other.icon;
    }
    if into.summary.is_empty() {
        into.summary = other.summary;
    }
    if into.source_url.is_none() {
        into.source_url = other.source_url;
    }
    for a in other.authors {
        if !into.authors.iter().any(|x| x.eq_ignore_ascii_case(&a)) {
            into.authors.push(a);
        }
    }
    for (list, add) in [(&mut into.categories, other.categories), (&mut into.loaders, other.loaders), (&mut into.game_versions, other.game_versions)] {
        for x in add {
            push_unique(list, x);
        }
    }
    for s in other.sources {
        if !into.sources.iter().any(|x| x.source == s.source) {
            into.sources.push(s);
        }
    }
}

/// Чередует выдачи (1-й Modrinth, 1-й CurseForge, …) и сливает дубли в первую карточку; ключ — Modrinth, если он есть.
pub fn merge(mr: Vec<Hit>, cf: Vec<Hit>) -> Vec<Hit> {
    let mut order = Vec::with_capacity(mr.len() + cf.len());
    let (mut a, mut b) = (mr.into_iter(), cf.into_iter());
    loop {
        let (x, y) = (a.next(), b.next());
        if x.is_none() && y.is_none() {
            break;
        }
        order.extend(x);
        order.extend(y);
    }
    let mut out: Vec<Hit> = Vec::new();
    for hit in order {
        match out.iter_mut().find(|h| h.sources.iter().all(|s| !hit.sources.iter().any(|t| t.source == s.source)) && same_project(h, &hit)) {
            Some(existing) => {
                if hit.key.starts_with("mr:") && !existing.key.starts_with("mr:") {
                    // Карточка Modrinth главнее: открытое API, прямая загрузка, описание.
                    let previous = std::mem::replace(existing, hit);
                    absorb(existing, previous);
                } else {
                    absorb(existing, hit);
                }
            }
            None => out.push(hit),
        }
    }
    out
}

// ---------- Совместимость ----------

fn version_hint(versions: &[String], minecraft: &str) -> String {
    let mut releases: Vec<&String> = versions.iter().filter(|v| mc_tuple(v).is_some() && !v.contains(['-', 'w'])).collect();
    releases.sort_by_key(|v| mc_tuple(v));
    match (releases.first(), releases.last(), mc_tuple(minecraft)) {
        (Some(_), Some(last), Some(want)) if mc_tuple(last) < Some(want) => format!(" (есть до {last})"),
        (Some(first), _, Some(want)) if mc_tuple(first) > Some(want) => format!(" (есть с {first})"),
        (Some(_), Some(last), _) => format!(" (последняя — для {last})"),
        _ => String::new(),
    }
}

fn same_line(versions: &[String], minecraft: &str) -> bool {
    let Some((a, b, _)) = mc_tuple(minecraft) else { return false };
    versions.iter().any(|v| mc_tuple(v).is_some_and(|(x, y, _)| x == a && y == b))
}

/// Подходит ли проект цели — по метаданным площадки (версии MC и загрузчики). Окончательно решает `content_verify`.
pub fn compat(kind: Kind, loaders: &[String], versions: &[String], target: &Target) -> Option<Compat> {
    let mc = target.minecraft.as_str();
    let tl = target.loader();
    let has = |l: &str| loaders.iter().any(|x| x == l);
    let has_mc = versions.iter().any(|v| v == mc);
    let no_mc = || compat_of("no", format!("Нет версии для Minecraft {mc}{}", version_hint(versions, mc)));
    let titled = |ls: &[String]| ls.iter().filter(|l| *l != "minecraft").map(|l| loader_title(l)).collect::<Vec<_>>().join(", ");
    let server = target.is_server();
    Some(match kind {
        Kind::Modpack => return None,
        Kind::Plugin => {
            if !server {
                // Мир через VORDA Link крутит встроенный сервер игры — Bukkit-плагины он не загружает.
                // Но у многих плагинов есть версия-мод (LuckPerms, Chunky, WorldEdit, Simple Voice Chat): её и ставим.
                let fits = modinstall::compatible_loaders(tl, mc);
                if fits.iter().any(|l| has(l)) {
                    return Some(if has_mc { compat_of("ok", "Есть версия-мод — заработает в твоём мире и у друзей через VORDA Link") } else { no_mc() });
                }
                return Some(compat_of("no", "Только для сервера Paper: версии-мода под твою сборку нет — в обычном мире не запустится."));
            }
            let platforms = plugin_platforms(tl);
            if !platforms.iter().any(|p| has(p)) {
                let why = if tl == "folia" { "Folia запускает только плагины с отметкой Folia" } else { "Плагин не для этого ядра" };
                return Some(compat_of("no", format!("{why}: он для {}.", titled(loaders))));
            }
            if target.is_proxy() || has_mc {
                compat_of("ok", "Подходит")
            } else if same_line(versions, mc) {
                let (a, b, _) = mc_tuple(mc).unwrap_or_default();
                compat_of("warning", format!("Автор не отметил {mc} — обычно плагины работают на всей линии {a}.{b}.x"))
            } else {
                no_mc()
            }
        }
        Kind::Mod | Kind::Datapack => {
            if server {
                if kind == Kind::Datapack && has("datapack") {
                    return Some(if has_mc { compat_of("warning", "Датапак ставится в мир сервера") } else { no_mc() });
                }
                return Some(compat_of("no", format!("Моды не работают на сервере {} — для модов нужен сервер Fabric или Forge.", loader_title(tl))));
            }
            if tl == "vanilla" || tl.is_empty() {
                if has("datapack") {
                    return Some(if has_mc { compat_of("warning", "Датапак — ставится в мир, а не в сборку") } else { no_mc() });
                }
                return Some(compat_of("no", "В чистом Minecraft моды не работают — выбери загрузчик (Fabric, Forge, NeoForge или Quilt)."));
            }
            if !has_mc {
                return Some(no_mc());
            }
            let fits = modinstall::compatible_loaders(tl, mc);
            if fits.iter().any(|l| has(l)) {
                compat_of("ok", "Подходит")
            } else if matches!(tl, "forge" | "neoforge") && (has("fabric") || has("quilt")) && bridge_possible(tl, mc) {
                let mut c = compat_of("bridge", "Мод для Fabric — заработает только через Sinytra Connector, и не всегда.");
                if !target.connector {
                    c.needs = vec!["connector".into()];
                }
                c
            } else if has("datapack") {
                compat_of("warning", "Это датапак — ставится в мир, а не в сборку")
            } else if loaders.iter().all(|l| SERVER_CORES.contains(&l.as_str())) && !loaders.is_empty() {
                compat_of("no", "Это плагин для сервера — в клиентскую сборку не ставится.")
            } else if loaders.is_empty() {
                compat_of("warning", "Сайт не указал, для чего этот мод, — проверим после установки")
            } else {
                compat_of("no", format!("Только для {} — а сборка на {}", titled(loaders), loader_title(tl)))
            }
        }
        Kind::Shader => {
            if server {
                return Some(compat_of("no", "Шейдеры работают на клиенте, не на сервере."));
            }
            match shader_support(target) {
                Some("optifine") => {
                    if !loaders.is_empty() && !has("optifine") {
                        return Some(compat_of("no", format!("Шейдер только для {} — а здесь шейдеры работают через OptiFine", titled(loaders))));
                    }
                    if target.optifine {
                        return Some(compat_of("ok", "Подходит — работает через OptiFine"));
                    }
                    let mut c = compat_of("needs", "Нужен OptiFine — включим сами (скачается с optifine.net)");
                    c.needs = vec!["optifine".into()];
                    return Some(c);
                }
                None => {
                    return Some(compat_of("no", match crate::optifine::unsupported_reason(tl, mc) {
                        _ if tl == "vanilla" => "Шейдерам нужен Iris, Oculus или OptiFine — для этой версии их нет.".to_string(),
                        Some(why) if matches!(tl, "neoforge" | "quilt") => format!("Для {} {mc} нет мода шейдеров (Iris или Oculus). {why}", loader_title(tl)),
                        _ => format!("Для {} {mc} нет мода шейдеров (Iris, Oculus или OptiFine)", loader_title(tl)),
                    }));
                }
                Some(_) => {}
            }
            let Some(m) = shader_mod(tl, mc) else { return None };
            if !loaders.is_empty() && !has("iris") && has("optifine") {
                return Some(compat_of("warning", if tl == "forge" { "Шейдер сделан для OptiFine — с Oculus может работать не полностью (или включи OptiFine в настройках сборки)" } else { "Шейдер сделан для OptiFine — с Iris может работать не полностью" }));
            }
            let mut c = compat_of("needs", if m == "oculus" { "Нужен Oculus — добавим сами (или включи OptiFine в настройках сборки)".to_string() } else { format!("Нужен {} — добавим сами", loader_title(m)) });
            c.needs = vec![m.to_string()];
            c
        }
        Kind::World => world_compat(versions, mc, server),
        Kind::Resourcepack => {
            if server {
                compat_of("warning", "Ресурспак сервера раздаётся игрокам через server.properties")
            } else if has_mc || versions.is_empty() {
                compat_of("ok", "Подходит")
            } else {
                compat_of("warning", format!("Сделан для другой версии{} — может выглядеть иначе", version_hint(versions, mc)))
            }
        }
    })
}

/// Версия карты не новее игры: мир из новой версии старая игра не откроет, а старый — обновит сама.
fn not_newer(version: &str, mc: &str) -> bool {
    match (mc_tuple(version), mc_tuple(mc)) {
        (Some(a), Some(b)) => a <= b,
        _ => false,
    }
}

/// Самая новая из версий карты, которая не новее игры.
fn newest_fitting<'a>(versions: &'a [String], mc: &str) -> Option<&'a String> {
    versions.iter().filter(|v| not_newer(v, mc)).max_by_key(|v| mc_tuple(v))
}

/// Карта против сборки: та же версия или линия — подходит; старше — игра обновит мир (в сложных картах механизмы
/// могут сломаться); только новее — не откроется.
pub fn world_compat(versions: &[String], mc: &str, server: bool) -> Compat {
    if server {
        return compat_of("no", "Карты кладутся в сборку. На свой сервер — из панели сервера.");
    }
    let releases: Vec<String> = versions.iter().filter(|v| mc_tuple(v).is_some()).cloned().collect();
    if releases.is_empty() || mc_tuple(mc).is_none() {
        return compat_of("warning", "Автор не указал версию Minecraft — проверь мир после запуска");
    }
    if releases.iter().any(|v| v == mc) || same_line(&releases, mc) {
        return compat_of("ok", "Подходит");
    }
    match newest_fitting(&releases, mc) {
        Some(v) => compat_of("warning", format!("Карта для Minecraft {v}: игра обновит мир, но в сложных картах что-то может сломаться")),
        None => {
            let newest = releases.iter().max_by_key(|v| mc_tuple(v)).cloned().unwrap_or_default();
            compat_of("no", format!("Карта для Minecraft {newest} — в {mc} не откроется"))
        }
    }
}

// ---------- Жанры (ресурспаки, шейдеры, карты) ----------

/// Жанр выдачи: категории Modrinth («или»), слово для поиска на Modrinth, когда категории нет, и категория или
/// слово для поиска CurseForge. Без CurseForge-части жанр ищется только на Modrinth.
#[derive(Debug, PartialEq)]
pub struct Genre {
    pub kind: Kind,
    pub id: &'static str,
    pub mr: &'static [&'static str],
    pub mr_text: Option<&'static str>,
    pub cf: Option<u64>,
    pub cf_text: Option<&'static str>,
}

const fn genre(kind: Kind, id: &'static str, mr: &'static [&'static str], mr_text: Option<&'static str>, cf: Option<u64>, cf_text: Option<&'static str>) -> Genre {
    Genre { kind, id, mr, mr_text, cf, cf_text }
}

/// Категории Modrinth — `/v2/tag/category` (23.11.2026). CurseForge: ресурспаки (класс 12) 400 Photo Realistic,
/// 402 Medieval, 403 Traditional; шейдеры (6552) 6553 Realistic, 6554 Fantasy, 6555 Vanilla; карты (17) 248 Survival,
/// 249 Creation, 250 Game Map, 251 Parkour, 252 Puzzle, 253 Adventure.
pub const GENRES: &[Genre] = &[
    genre(Kind::Resourcepack, "vanilla-plus", &["vanilla-like", "tweaks"], None, Some(403), None),
    genre(Kind::Resourcepack, "realistic", &["realistic"], None, Some(400), None),
    genre(Kind::Resourcepack, "medieval", &["themed"], Some("medieval"), Some(402), None),
    genre(Kind::Resourcepack, "pvp", &["combat"], None, None, Some("pvp")),
    genre(Kind::Resourcepack, "cartoon", &[], Some("cartoon"), None, Some("cartoon")),
    genre(Kind::Resourcepack, "minimal", &["simplistic"], None, None, Some("simple")),
    genre(Kind::Shader, "realistic", &["realistic", "semi-realistic"], None, Some(6553), None),
    genre(Kind::Shader, "potato", &["potato", "low"], None, None, Some("lite")),
    genre(Kind::Shader, "vanilla-plus", &["vanilla-like"], None, Some(6555), None),
    genre(Kind::Shader, "fantasy", &["fantasy"], None, Some(6554), None),
    genre(Kind::Shader, "cinematic", &["screenshot", "path-tracing"], None, None, None),
    genre(Kind::Shader, "cartoon", &["cartoon"], None, None, Some("cartoon")),
    genre(Kind::World, "adventure", &[], None, Some(253), None),
    genre(Kind::World, "parkour", &[], None, Some(251), None),
    genre(Kind::World, "survival", &[], None, Some(248), None),
    genre(Kind::World, "horror", &[], None, None, Some("horror")),
    genre(Kind::World, "pvp", &[], None, None, Some("pvp")),
    genre(Kind::World, "puzzle", &[], None, Some(252), None),
    genre(Kind::World, "minigame", &[], None, Some(250), None),
    genre(Kind::World, "build", &[], None, Some(249), None),
];

pub fn genre_of(q: &Query) -> Option<&'static Genre> {
    let c = q.category.as_deref()?;
    GENRES.iter().find(|g| g.kind == q.kind && g.id == c)
}

// ---------- Запрос поиска ----------

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Query {
    pub kind: Kind,
    pub text: Option<String>,
    pub target: Option<Target>,
    pub category: Option<String>,
    /// relevance | downloads | updated | newest
    pub sort: Option<String>,
    pub page: u32,
    pub only_compatible: Option<bool>,
    pub show_bridge: bool,
}

impl Query {
    fn text(&self) -> String {
        self.text.as_deref().map(|t| util::clean_text(t, 80)).unwrap_or_default()
    }
    fn only(&self) -> bool {
        self.target.is_some() && self.only_compatible.unwrap_or(true)
    }
    fn sort(&self) -> &str {
        match self.sort.as_deref() {
            Some(s @ ("relevance" | "downloads" | "updated" | "newest")) => s,
            _ if !self.text().is_empty() => "relevance",
            _ => "downloads",
        }
    }
}

/// Темы каталога → категория Modrinth (они совпадают по имени) и categoryId CurseForge (класс модов).
const TOPICS: &[(&str, Option<u64>)] = &[
    ("optimization", Some(6814)),
    ("technology", Some(412)),
    ("magic", Some(419)),
    ("adventure", Some(422)),
    ("worldgen", Some(406)),
    ("decoration", Some(424)),
    ("storage", Some(420)),
    ("equipment", Some(434)),
    ("mobs", Some(411)),
    ("utility", Some(5191)),
    ("library", Some(421)),
    ("food", Some(436)),
    ("transportation", None),
    ("game-mechanics", None),
    ("management", None),
    ("economy", None),
    ("social", None),
    ("minigame", None),
];

fn topic(q: &Query) -> Option<&'static (&'static str, Option<u64>)> {
    q.category.as_deref().and_then(|c| TOPICS.iter().find(|(t, _)| *t == c))
}

/// Фасеты Modrinth: внутренний массив — «или», внешний — «и».
pub fn mr_facets(q: &Query) -> Value {
    let mut facets = vec![json!([format!("project_type:{}", q.kind.mr_type())])];
    if let Some(t) = &q.target {
        let mc = t.minecraft.as_str();
        let loaders: Vec<String> = match q.kind {
            Kind::Mod | Kind::Datapack if !t.is_server() && t.loader() != "vanilla" => {
                let mut l: Vec<String> = modinstall::compatible_loaders(t.loader(), mc).into_iter().map(String::from).collect();
                if q.show_bridge && bridge_possible(t.loader(), mc) {
                    push_unique(&mut l, "fabric".into());
                    push_unique(&mut l, "quilt".into());
                }
                if q.kind == Kind::Datapack {
                    push_unique(&mut l, "datapack".into());
                }
                l
            }
            Kind::Plugin if t.is_server() => plugin_platforms(t.loader()).iter().map(|s| s.to_string()).collect(),
            Kind::Plugin => Vec::new(),
            Kind::Shader if q.only() && shader_support(t) == Some("optifine") => vec!["optifine".into()],
            Kind::Shader if q.only() && shader_mod(t.loader(), mc).is_some() => vec!["iris".into()],
            Kind::Modpack if !t.is_server() && t.loader() != "vanilla" => vec![t.loader.clone()],
            _ => Vec::new(),
        };
        if !loaders.is_empty() {
            facets.push(Value::Array(loaders.iter().map(|l| json!(format!("categories:{l}"))).collect()));
        }
        let versioned = matches!(q.kind, Kind::Mod | Kind::Datapack | Kind::Modpack | Kind::Resourcepack) || (q.kind == Kind::Plugin && !t.is_proxy());
        if q.only() && versioned && !mc.is_empty() {
            facets.push(json!([format!("versions:{mc}")]));
        }
    }
    if let Some(g) = genre_of(q) {
        if !g.mr.is_empty() {
            facets.push(Value::Array(g.mr.iter().map(|c| json!(format!("categories:{c}"))).collect()));
        }
    } else if let Some((name, _)) = topic(q) {
        facets.push(json!([format!("categories:{name}")]));
    }
    Value::Array(facets)
}

fn enc(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

/// Плагин ищут для клиентской сборки (мир с друзьями через VORDA Link) — подходят только плагины с версией-модом.
pub fn plugin_as_mod(q: &Query) -> bool {
    q.kind == Kind::Plugin && q.target.as_ref().is_some_and(|t| !t.is_server())
}

/// Сколько брать с Modrinth за раз: плагинов с версией-модом среди всех ~половина, поэтому берём 100.
fn page_size(q: &Query) -> u32 {
    if plugin_as_mod(q) { 100 } else { PAGE_SIZE }
}

pub fn mr_search_url(q: &Query) -> String {
    let index = match q.sort() {
        "relevance" => "relevance",
        "updated" => "updated",
        "newest" => "newest",
        _ => "downloads",
    };
    let mut url = format!(
        "{MR_API}/search?facets={}&index={index}&offset={}&limit={}",
        enc(&mr_facets(q).to_string()),
        q.page.min(200) * page_size(q),
        page_size(q)
    );
    let mut text = q.text();
    if text.is_empty() {
        text = genre_of(q).and_then(|g| g.mr_text).unwrap_or_default().to_string();
    }
    if !text.is_empty() {
        url.push_str(&format!("&query={}", enc(&text)));
    }
    url
}

fn cf_loader_code(loader: &str) -> Option<u64> {
    match loader {
        "forge" => Some(1),
        "fabric" | "quilt" => Some(4),
        "neoforge" => Some(6),
        _ => None,
    }
}

/// Путь `/v1/mods/search?…` прямого API CurseForge. `None` — для этого запроса CurseForge не спрашиваем.
pub fn cf_search_path(q: &Query) -> Option<String> {
    if plugin_as_mod(q) {
        return None;
    }
    let mut p = format!("/v1/mods/search?gameId=432&classId={}&pageSize={PAGE_SIZE}&index={}&sortOrder=desc", q.kind.cf_class(), q.page.min(49) * PAGE_SIZE);
    let sort = match q.sort() {
        "updated" => 3,
        "newest" => 11,
        "downloads" => 6,
        _ => 2,
    };
    p.push_str(&format!("&sortField={sort}"));
    let text = q.text();
    if !text.is_empty() {
        p.push_str(&format!("&searchFilter={}", enc(&text)));
    }
    if let Some(g) = genre_of(q) {
        match (g.cf, g.cf_text) {
            (Some(id), _) if text.is_empty() => p.push_str(&format!("&categoryId={id}")),
            (Some(_), _) => {}
            (None, Some(word)) if text.is_empty() => p.push_str(&format!("&searchFilter={}", enc(word))),
            (None, Some(_)) => {}
            // У CurseForge нет такого жанра — показываем только Modrinth, а не всё подряд.
            (None, None) => return None,
        }
    } else if q.category.is_some() && text.is_empty() {
        match topic(q) {
            Some((_, Some(id))) if q.kind == Kind::Mod => p.push_str(&format!("&categoryId={id}")),
            // У CurseForge нет такой темы — показываем только Modrinth, а не всё подряд.
            _ => return None,
        }
    }
    // Карты: точная версия отрезала бы почти всё — старые миры игра обновляет сама. Новые отсеет `world_compat`.
    if let Some(t) = q.target.as_ref().filter(|_| q.only() && q.kind != Kind::World) {
        let loader_matters = matches!(q.kind, Kind::Mod | Kind::Modpack) && !t.is_server();
        if !t.minecraft.is_empty() && !(q.kind == Kind::Plugin && t.is_proxy()) {
            p.push_str(&format!("&gameVersion={}", enc(&t.minecraft)));
        }
        if loader_matters {
            p.push_str(&format!("&modLoaderType={}", cf_loader_code(t.loader())?));
        }
    }
    Some(p)
}

/// Маршрут прокси сайта (`/api/cf/search`) — без датапаков (класс 6945 сайт пока не знает).
pub fn cf_proxy_route(q: &Query) -> Option<String> {
    if plugin_as_mod(q) {
        return None;
    }
    let kind = match q.kind {
        Kind::Datapack => return None,
        k => k.mr_type(),
    };
    let sort = match q.sort() {
        "downloads" => "downloads",
        "updated" | "newest" => "updated",
        _ => "popular",
    };
    let mut r = format!("cf/search?kind={kind}&sort={sort}&page={}", q.page.min(49));
    let text = q.text();
    if !text.is_empty() {
        r.push_str(&format!("&q={}", enc(&text)));
    }
    if let Some(g) = genre_of(q) {
        match (g.cf, g.cf_text) {
            (Some(_), _) => r.push_str(&format!("&category={}", g.id)),
            (None, Some(word)) if text.is_empty() => r.push_str(&format!("&q={}", enc(word))),
            (None, Some(_)) => {}
            (None, None) => return None,
        }
    } else if let Some((name, _)) = topic(q) {
        r.push_str(&format!("&category={name}"));
    }
    if let Some(t) = q.target.as_ref().filter(|_| q.only() && q.kind != Kind::World) {
        if !t.minecraft.is_empty() {
            r.push_str(&format!("&version={}", enc(&t.minecraft)));
        }
        if matches!(q.kind, Kind::Mod | Kind::Modpack) && !t.is_server() {
            let l = if t.loader() == "quilt" { "fabric" } else { t.loader() };
            if cf_loader_code(l).is_some() {
                r.push_str(&format!("&loader={l}"));
            }
        }
    }
    Some(r)
}

// ---------- Сеть: лимиты, кэш, CurseForge ----------

/// Скользящее окно: сколько ждать, чтобы уложиться в `cap` запросов за 60 с (и записать запрос, если ждать не нужно).
pub fn window_wait(window: &mut VecDeque<Instant>, now: Instant, cap: usize) -> Option<Duration> {
    while window.front().is_some_and(|t| now.duration_since(*t) >= Duration::from_secs(60)) {
        window.pop_front();
    }
    if window.len() >= cap {
        return window.front().map(|t| Duration::from_secs(60).saturating_sub(now.duration_since(*t)) + Duration::from_millis(5));
    }
    window.push_back(now);
    None
}

struct Limiter {
    window: VecDeque<Instant>,
    pause_until: Option<Instant>,
}

static MR_LIMIT: Mutex<Limiter> = Mutex::new(Limiter { window: VecDeque::new(), pause_until: None });
static CF_LIMIT: Mutex<Limiter> = Mutex::new(Limiter { window: VecDeque::new(), pause_until: None });

async fn slot(limiter: &Mutex<Limiter>, cap: usize) {
    loop {
        let wait = {
            let mut l = limiter.lock().unwrap_or_else(|e| e.into_inner());
            let now = Instant::now();
            match l.pause_until.filter(|p| *p > now) {
                Some(p) => Some(p - now),
                None => window_wait(&mut l.window, now, cap),
            }
        };
        match wait {
            None => return,
            Some(d) => tokio::time::sleep(d.min(Duration::from_secs(30))).await,
        }
    }
}

fn gate() -> &'static tokio::sync::Semaphore {
    static GATE: OnceLock<tokio::sync::Semaphore> = OnceLock::new();
    GATE.get_or_init(|| tokio::sync::Semaphore::new(8))
}

#[derive(Debug)]
enum HttpErr {
    NotFound,
    Offline,
    Status(u16),
}

impl HttpErr {
    fn text(&self, who: &str) -> String {
        match self {
            HttpErr::NotFound => format!("{who}: не найдено."),
            HttpErr::Offline => format!("Нет связи с {who}."),
            HttpErr::Status(403) => format!("{who} отклонил ключ API."),
            HttpErr::Status(429) => format!("{who} просит подождать — повтори через минуту."),
            HttpErr::Status(s) => format!("{who} временно недоступен (HTTP {s})."),
        }
    }
}

fn host_allowed(url: &str) -> bool {
    url::Url::parse(url).ok().is_some_and(|u| {
        u.scheme() == "https"
            && matches!(u.host_str(), Some("api.modrinth.com" | "api.curseforge.com" | "fill.papermc.io" | "api.purpurmc.org" | "meta.fabricmc.net"))
    })
}

/// GET/POST → JSON. Только разрешённые API-хосты, ≤ 16 МБ, 429 — ждём `Retry-After` (до 2 повторов).
async fn http_json(url: &str, cf_key: Option<&str>, body: Option<&Value>) -> Result<Value, HttpErr> {
    if !host_allowed(url) {
        return Err(HttpErr::Status(400));
    }
    let modrinth = url.starts_with(MR_API);
    let _permit = gate().acquire().await.map_err(|_| HttpErr::Offline)?;
    for attempt in 0..3u64 {
        if modrinth {
            slot(&MR_LIMIT, MR_PER_MINUTE).await;
        } else if cf_key.is_some() {
            slot(&CF_LIMIT, 60).await;
        }
        let client = net::client();
        let mut request = match body {
            Some(b) => client.post(url).json(b),
            None => client.get(url),
        };
        request = request.header("Accept", "application/json").timeout(Duration::from_secs(20));
        if let Some(key) = cf_key {
            request = request.header("x-api-key", key);
        }
        let response = request.send().await.map_err(|_| HttpErr::Offline)?;
        let header = |name: &str| response.headers().get(name).and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<u64>().ok());
        if modrinth {
            if let (Some(remaining), Some(reset)) = (header("x-ratelimit-remaining"), header("x-ratelimit-reset")) {
                if remaining < 10 {
                    MR_LIMIT.lock().unwrap_or_else(|e| e.into_inner()).pause_until = Some(Instant::now() + Duration::from_secs(reset.min(60)));
                }
            }
        }
        match response.status().as_u16() {
            200 => {
                if response.content_length().is_some_and(|l| l > 16 * 1024 * 1024) {
                    return Err(HttpErr::Status(413));
                }
                let bytes = response.bytes().await.map_err(|_| HttpErr::Offline)?;
                return serde_json::from_slice(util::strip_bom(&bytes)).map_err(|_| HttpErr::Status(502));
            }
            404 => return Err(HttpErr::NotFound),
            429 if attempt < 2 => {
                let wait = header("retry-after").unwrap_or(3 * (attempt + 1)).min(20);
                tokio::time::sleep(Duration::from_secs(wait)).await;
            }
            s => return Err(HttpErr::Status(s)),
        }
    }
    Err(HttpErr::Status(429))
}

struct Store {
    mem: HashMap<String, (Instant, Value)>,
    dir: Option<PathBuf>,
    puts: u32,
}

fn store() -> &'static Mutex<Store> {
    static STORE: OnceLock<Mutex<Store>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(Store { mem: HashMap::new(), dir: None, puts: 0 }))
}

/// Папка дискового кэша (`<данные лаунчера>\content-cache`).
pub fn set_cache_dir(dir: PathBuf) {
    let mut s = store().lock().unwrap_or_else(|e| e.into_inner());
    if s.dir.is_none() {
        let _ = std::fs::create_dir_all(&dir);
        s.dir = Some(dir);
    }
}

fn disk_name(key: &str) -> String {
    use sha1::{Digest, Sha1};
    Sha1::digest(key.as_bytes()).iter().map(|b| format!("{b:02x}")).collect::<String>() + ".json"
}

fn mem_get(key: &str, ttl: Duration) -> Option<Value> {
    let s = store().lock().unwrap_or_else(|e| e.into_inner());
    s.mem.get(key).filter(|(at, _)| at.elapsed() < ttl).map(|(_, v)| v.clone())
}

fn put(key: &str, value: &Value, disk: bool) {
    let dir = {
        let mut s = store().lock().unwrap_or_else(|e| e.into_inner());
        if s.mem.len() > 600 {
            let mut ages: Vec<(Instant, String)> = s.mem.iter().map(|(k, (t, _))| (*t, k.clone())).collect();
            ages.sort();
            for (_, k) in ages.into_iter().take(300) {
                s.mem.remove(&k);
            }
        }
        s.mem.insert(key.to_string(), (Instant::now(), value.clone()));
        s.puts += 1;
        let prune = s.puts % 64 == 0;
        s.dir.clone().filter(|_| disk).map(|d| (d, prune))
    };
    if let Some((dir, prune)) = dir {
        let _ = util::write_json(&dir.join(disk_name(key)), &json!({"at": util::time_ms(), "value": value}));
        if prune {
            prune_dir(&dir, DISK_LIMIT);
        }
    }
}

/// Дисковый кэш не больше `limit`: старые файлы удаляются, пока не останется ¾.
fn prune_dir(dir: &Path, limit: u64) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> = read
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            m.is_file().then(|| (m.modified().unwrap_or(std::time::UNIX_EPOCH), m.len(), e.path()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    if total <= limit {
        return;
    }
    files.sort();
    for (_, len, path) in files {
        if total <= limit / 4 * 3 {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total -= len;
        }
    }
}

fn disk_get(key: &str, max_age: Duration) -> Option<Value> {
    let dir = store().lock().unwrap_or_else(|e| e.into_inner()).dir.clone()?;
    let v: Value = util::read_json(&dir.join(disk_name(key)), 32 * 1024 * 1024).ok()??;
    let at = v["at"].as_u64()?;
    (util::time_ms().saturating_sub(at) <= max_age.as_millis() as u64).then(|| v["value"].clone())
}

/// Ответ из кэша или сети; без сети — с диска (`stale = true`).
async fn cached(key: &str, ttl: Duration, disk: bool, fetch: impl std::future::Future<Output = Result<Value, HttpErr>>) -> Result<(Value, bool), HttpErr> {
    if let Some(v) = mem_get(key, ttl) {
        return Ok((v, false));
    }
    match fetch.await {
        Ok(v) => {
            put(key, &v, disk);
            Ok((v, false))
        }
        Err(e @ (HttpErr::Offline | HttpErr::Status(429 | 500..=599))) => disk_get(key, Duration::from_secs(7 * 24 * 3600)).map(|v| (v, true)).ok_or(e),
        Err(e) => Err(e),
    }
}

/// Как ходить в CurseForge.
#[derive(Clone, Debug, PartialEq)]
pub enum CfMode {
    Direct(String),
    Proxy,
    Off(String),
}

/// Ключ CurseForge разработчика — только в отладочной сборке. В release лаунчер у всех (и у владельца) ходит
/// в CurseForge одинаково — через прокси сайта, где ключ хранится на сервере.
fn dev_key() -> Option<String> {
    if !cfg!(debug_assertions) {
        return None;
    }
    static KEY: OnceLock<Option<String>> = OnceLock::new();
    KEY.get_or_init(|| {
        let from_env = std::env::var("VORDA_CF_KEY").ok();
        let from_file = || {
            let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
            // Блокнот сохраняет «vorda-cf-key.txt» (и может добавить BOM) — понимаем все варианты имени.
            [".vorda-cf-key", "vorda-cf-key.txt", ".vorda-cf-key.txt", "vorda-cf-key"].iter().find_map(|name| {
                let bytes = util::read_limited(&Path::new(&home).join(name), 1024).ok().flatten()?;
                String::from_utf8(util::strip_bom(&bytes).to_vec()).ok()
            })
        };
        from_env
            .or_else(from_file)
            .map(|k| k.trim().to_string())
            .filter(|k| (16..=128).contains(&k.len()) && k.bytes().all(|b| b.is_ascii_graphic()))
    })
    .clone()
}

pub fn cf_mode(accounts: &Accounts) -> CfMode {
    if let Some(k) = dev_key() {
        CfMode::Direct(k)
    } else if accounts.token().is_some() {
        CfMode::Proxy
    } else {
        CfMode::Off("CurseForge: войди в аккаунт VORDA — без входа ищем только на Modrinth.".into())
    }
}

async fn cf_get(mode: &CfMode, accounts: &Accounts, direct_path: &str, proxy_route: Option<&str>) -> Result<Value, String> {
    match mode {
        CfMode::Direct(key) => http_json(&format!("{CF_API}{direct_path}"), Some(key), None).await.map_err(|e| e.text("CurseForge")),
        CfMode::Proxy => match proxy_route {
            Some(r) => accounts.site_get(r).await,
            None => Err("CurseForge через сайт VORDA пока не отдаёт этот раздел.".into()),
        },
        CfMode::Off(why) => Err(why.clone()),
    }
}

// ---------- Поиск ----------

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SourceState {
    /// ok | off | error
    pub state: String,
    pub message: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Sources {
    pub modrinth: SourceState,
    pub curseforge: SourceState,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub items: Vec<Hit>,
    pub total: u64,
    pub page: u32,
    pub pages: u32,
    pub stale: bool,
    pub sources: Sources,
    /// Пояснение к пустой выдаче («плагины — только для сервера»).
    pub notice: Option<String>,
    pub took_ms: u64,
}

fn ok_state() -> SourceState {
    SourceState { state: "ok".into(), message: None }
}

/// Оценка совместимости и фильтр выдачи под цель.
pub fn apply_target(items: Vec<Hit>, q: &Query) -> Vec<Hit> {
    let Some(target) = &q.target else { return items };
    let mut out: Vec<Hit> = items
        .into_iter()
        .map(|mut h| {
            h.compat = compat(h.kind, &h.loaders, &h.game_versions, target);
            // Карта «Modded World» (CurseForge) играется только со своими модами.
            if h.kind == Kind::World && h.categories.iter().any(|c| c == "modded-world") && h.compat.as_ref().is_some_and(|c| c.status != "no") {
                h.compat = Some(compat_of("warning", "Карте нужны свои моды — список в описании автора"));
            }
            h
        })
        .filter(|h| match h.compat.as_ref().map(|c| c.status.as_str()) {
            Some("no") => !q.only(),
            Some("bridge") => q.show_bridge,
            _ => true,
        })
        .collect();
    // Карты под версию сборки — первыми (сортировка устойчивая: внутри — как у площадки).
    if q.kind == Kind::World {
        out.sort_by_key(|h| match h.compat.as_ref().map(|c| c.status.as_str()) {
            Some("ok") => 0,
            Some("warning") => 1,
            _ => 2,
        });
    }
    out
}

pub async fn search(q: &Query, accounts: &Accounts) -> Page {
    let started = Instant::now();
    let mut page = Page { page: q.page, ..Page::default() };
    if let Some(t) = &q.target {
        if q.kind == Kind::Plugin && !t.is_server() && t.loader() == "vanilla" {
            page.notice = Some("В чистом Minecraft плагины не работают. Выбери сборку с загрузчиком (покажем плагины с версией-модом) или сервер Paper.".into());
            page.sources = Sources { modrinth: ok_state(), curseforge: ok_state() };
            return page;
        }
        if t.loader() == "vanilla" && q.kind == Kind::Mod && q.only() {
            page.notice = Some("В чистом Minecraft моды не работают — выбери загрузчик (Fabric, Forge, NeoForge или Quilt).".into());
            page.sources = Sources { modrinth: ok_state(), curseforge: ok_state() };
            return page;
        }
    }
    let mode = cf_mode(accounts);
    let mr_url = mr_search_url(q);
    // Карт на Modrinth нет — не тратим запрос.
    let skip_mr = q.kind == Kind::World;
    let mr = async {
        if skip_mr {
            return None;
        }
        Some(cached(&mr_url, Duration::from_secs(600), true, http_json(&mr_url, None, None)).await)
    };
    let cf_path = cf_search_path(q);
    let cf_route = cf_proxy_route(q);
    let cf_key = format!("cf-search:{}|{}", cf_path.clone().unwrap_or_default(), cf_route.clone().unwrap_or_default());
    let cf = async {
        let Some(path) = cf_path.as_deref() else { return Err("—".to_string()) };
        if let Some(v) = mem_get(&cf_key, Duration::from_secs(600)) {
            return Ok((v, false));
        }
        match cf_get(&mode, accounts, path, cf_route.as_deref()).await {
            Ok(v) => {
                put(&cf_key, &v, true);
                Ok((v, false))
            }
            Err(e) => match disk_get(&cf_key, Duration::from_secs(7 * 24 * 3600)) {
                Some(v) if !matches!(mode, CfMode::Off(_)) => Ok((v, true)),
                _ => Err(e),
            },
        }
    };
    let (mr, cf) = tokio::join!(mr, cf);
    let (mut mr_hits, mut cf_hits, mut total) = (Vec::new(), Vec::new(), 0u64);
    page.sources.modrinth = match mr {
        Some(Ok((v, stale))) => {
            let (h, t) = parse_mr_search(&v, q.kind);
            mr_hits = h;
            total += t;
            page.stale |= stale;
            ok_state()
        }
        Some(Err(e)) => SourceState { state: "error".into(), message: Some(e.text("Modrinth")) },
        None => SourceState { state: "off".into(), message: Some("На Modrinth карт нет — карты берём с CurseForge.".into()) },
    };
    page.sources.curseforge = match cf {
        Ok((v, stale)) => {
            let (h, t) = parse_cf_search(&v, q.kind);
            cf_hits = h;
            total += t;
            page.stale |= stale;
            ok_state()
        }
        Err(e) if e == "—" => SourceState {
            state: "off".into(),
            message: Some(if plugin_as_mod(q) { "На CurseForge плагины только серверные — версии-моды ищем на Modrinth." } else { "В CurseForge нет такой темы — показываем Modrinth." }.into()),
        },
        Err(e) => SourceState { state: if matches!(mode, CfMode::Off(_)) { "off" } else { "error" }.into(), message: Some(e) },
    };
    page.items = apply_target(merge(mr_hits, cf_hits), q);
    page.total = total;
    let per_page = if skip_mr { PAGE_SIZE as u64 } else { PAGE_SIZE as u64 * 2 };
    page.pages = (total.div_ceil(per_page)).min(200) as u32;
    let answered = if skip_mr { page.sources.curseforge.state == "ok" } else { page.sources.modrinth.state == "ok" };
    if skip_mr && page.items.is_empty() && matches!(mode, CfMode::Off(_)) {
        page.notice = Some("Карты есть только на CurseForge — войди в аккаунт VORDA, и они появятся здесь.".into());
    }
    if page.items.is_empty() && page.notice.is_none() && answered {
        page.notice = Some(if q.target.is_some() && q.only() { "Под эту версию и загрузчик ничего не нашлось." } else { "Ничего не нашлось." }.into());
    }
    page.took_ms = started.elapsed().as_millis() as u64;
    page
}

// ---------- Страница проекта ----------

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gallery {
    pub url: String,
    pub title: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub label: String,
    pub url: String,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DepInfo {
    pub key: String,
    pub title: String,
    pub kind: String,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    #[serde(flatten)]
    pub hit: Hit,
    /// Описание простым текстом (Markdown/HTML площадки без разметки).
    pub body: String,
    pub gallery: Vec<Gallery>,
    pub license: Option<String>,
    pub links: Vec<Link>,
    pub versions: Vec<Version>,
    /// Версия, которую поставим под цель (`None` — подходящей нет).
    pub best: Option<String>,
    pub dependencies: Vec<DepInfo>,
}

/// Убирает все вхождения «открыто…закрыто» (картинки Markdown `![..](..)`), начиная с `open`.
fn strip_spans(text: &str, open: &str, mid: &str, close: char) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(open) {
        let after = &rest[start..];
        let Some(m) = after.find(mid) else { break };
        let Some(end) = after[m..].find(close) else { break };
        out.push_str(&rest[..start]);
        rest = &after[m + end + close.len_utf8()..];
    }
    out.push_str(rest);
    out
}

/// «[текст](адрес)» → «текст»; пустые ссылки («[](адрес)» — бывшие картинки-ссылки) исчезают.
fn unlink(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('[') {
        let after = &rest[start..];
        match (after.find("]("), after.find('\n')) {
            (Some(m), nl) if nl.is_none_or(|n| n > m) => match after[m..].find(')') {
                Some(end) => {
                    out.push_str(&rest[..start]);
                    out.push_str(&after[1..m]);
                    rest = &after[m + end + 1..];
                }
                None => break,
            },
            _ => {
                out.push_str(&rest[..start + 1]);
                rest = &rest[start + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// HTML-сущности (`&nbsp;`, `&#183;`, `&#x2022;`, `&mdash;`) → символы; неизвестные остаются как есть.
fn decode_entities(text: &str) -> String {
    const NAMED: [(&str, &str); 16] = [
        ("nbsp", " "), ("amp", "&"), ("lt", "<"), ("gt", ">"), ("quot", "\""), ("apos", "'"), ("middot", "·"), ("mdash", "—"),
        ("ndash", "–"), ("hellip", "…"), ("laquo", "«"), ("raquo", "»"), ("copy", "©"), ("reg", "®"), ("trade", "™"), ("bull", "•"),
    ];
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let end = after.find(';').filter(|&e| (2..=9).contains(&e));
        let ch = end.and_then(|e| {
            let name = &after[..e];
            if let Some(num) = name.strip_prefix('#') {
                let n = match num.strip_prefix(['x', 'X']) {
                    Some(hex) => u32::from_str_radix(hex, 16).ok(),
                    None => num.parse::<u32>().ok(),
                };
                n.filter(|&n| n > 0).and_then(char::from_u32).map(String::from)
            } else {
                NAMED.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| (*v).to_string())
            }
        });
        match (ch, end) {
            (Some(c), Some(e)) => {
                out.push_str(&c);
                rest = &after[e + 1..];
            }
            _ => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Markdown или HTML описания → простой текст: без тегов, картинок и разметки ссылок.
pub fn plain_text(src: &str, max: usize) -> String {
    // Теги: переносы для блочных, остальное — прочь.
    let mut no_tags = String::with_capacity(src.len());
    let mut chars = src.char_indices();
    while let Some((i, c)) = chars.next() {
        if c != '<' {
            no_tags.push(c);
            continue;
        }
        let head = src[i..].chars().take(4).collect::<String>().to_ascii_lowercase();
        if ["<br", "<p", "</p", "<li", "<h", "</h", "<div", "</di"].iter().any(|t| head.starts_with(t)) {
            no_tags.push('\n');
        }
        for (_, x) in chars.by_ref() {
            if x == '>' {
                break;
            }
        }
    }
    let text = unlink(&strip_spans(&no_tags, "![", "](", ')'));
    let text: String = text.replace("**", "").replace("__", "").replace('`', "");
    let decoded = decode_entities(&text);
    let mut lines: Vec<String> = Vec::new();
    let mut blank = 0;
    for line in decoded.lines() {
        let t = line.trim().trim_start_matches('#').trim();
        if t.is_empty() || t.chars().all(|c| matches!(c, '-' | '=' | '|' | ':' | '*')) {
            blank += 1;
            if blank == 1 && !lines.is_empty() {
                lines.push(String::new());
            }
            continue;
        }
        blank = 0;
        lines.push(t.trim_start_matches(['>', '-', '+', '*']).trim().to_string());
    }
    let text = lines.join("\n");
    let text = text.trim();
    if text.chars().count() > max {
        text.chars().take(max).collect::<String>() + "…"
    } else {
        text.to_string()
    }
}

/// Лицензия для человека: «LicenseRef-All-Rights-Reserved» → «Все права у автора».
pub fn license_name(id: Option<&str>, name: Option<&str>) -> Option<String> {
    match (id, name.filter(|n| !n.is_empty())) {
        (Some("LicenseRef-All-Rights-Reserved"), _) => Some("Все права у автора".into()),
        (Some(id), _) if id.starts_with("LicenseRef-") => Some(id.trim_start_matches("LicenseRef-").replace('-', " ")),
        (_, Some(n)) => Some(util::clean_text(n, 60)),
        (Some(id), None) => Some(util::clean_text(id, 60)),
        _ => None,
    }
}

/// Какие загрузчики (платформы) годятся версии под цель, по порядку предпочтения. Пусто — любые.
pub fn wanted_loaders(kind: Kind, target: &Target) -> Vec<String> {
    let mc = target.minecraft.as_str();
    match kind {
        Kind::Mod => modinstall::compatible_loaders(target.loader(), mc).into_iter().map(String::from).collect(),
        Kind::Datapack => {
            let mut l: Vec<String> = modinstall::compatible_loaders(target.loader(), mc).into_iter().map(String::from).collect();
            l.push("datapack".into());
            l
        }
        Kind::Shader => vec!["iris".into(), "optifine".into()],
        Kind::Plugin => plugin_platforms(target.loader()).iter().map(|s| s.to_string()).collect(),
        Kind::Modpack => vec![target.loader.clone()],
        Kind::Resourcepack | Kind::World => Vec::new(),
    }
}

/// Лучшая версия под цель: нужный MC (у ресурспаков и шейдеров — желательно), нужный загрузчик, релиз важнее беты,
/// новее важнее старее; у датапаков мод-версия важнее zip.
pub fn best_version<'a>(versions: &'a [Version], kind: Kind, target: &Target) -> Option<&'a Version> {
    let wanted = wanted_loaders(kind, target);
    let mc = target.minecraft.as_str();
    let strict_mc = !matches!(kind, Kind::Resourcepack | Kind::Shader | Kind::World) && !(kind == Kind::Plugin && target.is_proxy());
    let loader_rank = |v: &Version| -> Option<usize> {
        if wanted.is_empty() {
            return Some(0);
        }
        wanted.iter().position(|w| v.loaders.iter().any(|l| l == w))
    };
    let mut fits: Vec<(&Version, (usize, bool, usize))> = versions
        .iter()
        .filter(|v| v.url.is_some() || v.sha1.is_some() || v.project.starts_with("cf:"))
        .filter_map(|v| {
            let has_mc = v.game_versions.iter().any(|g| g == mc);
            if strict_mc && !has_mc && !(kind == Kind::Plugin && same_line(&v.game_versions, mc)) {
                return None;
            }
            // Мир из версии новее игры не откроется; старый игра обновит сама.
            if kind == Kind::World && !v.game_versions.is_empty() && !v.game_versions.iter().any(|g| not_newer(g, mc)) {
                return None;
            }
            let rank = loader_rank(v)?;
            let type_rank = match v.kind.as_str() {
                "release" => 0,
                "beta" => 1,
                _ => 2,
            };
            Some((v, (rank, !has_mc, type_rank)))
        })
        .collect();
    // Стабильная сортировка: при равных рангах сохраняется порядок «новые первыми».
    fits.sort_by_key(|(_, r)| *r);
    fits.first().map(|(v, _)| *v)
}

// ---------- Метаданные для плана (подменяются в тестах) ----------

trait Meta {
    /// Версии проекта, подходящие цели по площадке (уже отфильтрованные запросом, где это возможно).
    async fn versions(&self, key: &str, kind: Kind, target: &Target) -> Result<Vec<Version>, String>;
    /// Проект закреплённой версии (`mrv:<id>` → `mr:<проект>`).
    async fn version_project(&self, version_id: &str) -> Option<String>;
    /// Названия и slug проектов по ключам.
    async fn names(&self, keys: &[String]) -> HashMap<String, (String, String)>;
    /// 28.11: иконки проектов Modrinth по ключам (тот же пакетный запрос, что у names — из кэша, без лишней сети).
    async fn icons(&self, _keys: &[String]) -> HashMap<String, String> {
        HashMap::new()
    }
}

struct Live<'a> {
    accounts: &'a Accounts,
    mode: CfMode,
}

fn loaders_param(list: &[String]) -> String {
    enc(&Value::Array(list.iter().map(|l| json!(l)).collect()).to_string())
}

impl Meta for Live<'_> {
    async fn versions(&self, key: &str, kind: Kind, target: &Target) -> Result<Vec<Version>, String> {
        let wanted = wanted_loaders(kind, target);
        if let Some(id) = key.strip_prefix("mr:").filter(|i| valid_mr_id(i)) {
            let mut url = format!("{MR_API}/project/{id}/version");
            let mut params = Vec::new();
            if !wanted.is_empty() {
                params.push(format!("loaders={}", loaders_param(&wanted)));
            }
            if !matches!(kind, Kind::Resourcepack | Kind::Shader | Kind::Plugin | Kind::World) && !target.minecraft.is_empty() {
                params.push(format!("game_versions={}", loaders_param(std::slice::from_ref(&target.minecraft))));
            }
            if !params.is_empty() {
                url = format!("{url}?{}", params.join("&"));
            }
            return match cached(&url, Duration::from_secs(1800), true, http_json(&url, None, None)).await {
                Ok((v, _)) => Ok(parse_mr_versions(&v)),
                Err(HttpErr::NotFound) => Ok(Vec::new()),
                Err(e) => Err(e.text("Modrinth")),
            };
        }
        if let Some(id) = key.strip_prefix("cf:").and_then(|i| i.parse::<u64>().ok()).filter(|i| *i > 0) {
            let mc = enc(&target.minecraft);
            let loader = if target.loader() == "quilt" { "fabric" } else { target.loader() };
            let code = cf_loader_code(loader).filter(|_| matches!(kind, Kind::Mod | Kind::Modpack));
            let mut path = format!("/v1/mods/{id}/files?pageSize=50");
            // Карты: версия не фильтруется — старые миры игра обновит сама (новее отсеет best_version).
            let mut route = if kind == Kind::World { format!("cf/modfiles/{id}?") } else { format!("cf/modfiles/{id}?version={mc}") };
            if !matches!(kind, Kind::Resourcepack | Kind::Shader | Kind::Plugin | Kind::World) {
                path.push_str(&format!("&gameVersion={mc}"));
            }
            if let Some(c) = code {
                path.push_str(&format!("&modLoaderType={c}"));
                route.push_str(&format!("&loader={loader}"));
            }
            let cache_key = format!("cf-files:{path}|{route}");
            if let Some(v) = mem_get(&cache_key, Duration::from_secs(1800)) {
                return Ok(parse_cf_files(&v, id));
            }
            let v = cf_get(&self.mode, self.accounts, &path, Some(&route)).await?;
            put(&cache_key, &v, true);
            let mut list = parse_cf_files(&v, id);
            // CurseForge помечает загрузчик в gameVersions; без отметки (ресурспаки, плагины) — любые.
            if code.is_none() {
                for v in &mut list {
                    if v.loaders.is_empty() {
                        v.loaders = wanted.first().cloned().into_iter().collect();
                    }
                }
            }
            return Ok(list);
        }
        Err("Неизвестный проект.".into())
    }

    async fn version_project(&self, version_id: &str) -> Option<String> {
        if !valid_mr_id(version_id) {
            return None;
        }
        let url = format!("{MR_API}/version/{version_id}");
        let (v, _) = cached(&url, Duration::from_secs(3600), true, http_json(&url, None, None)).await.ok()?;
        v["project_id"].as_str().filter(|p| valid_mr_id(p)).map(|p| format!("mr:{p}"))
    }

    async fn names(&self, keys: &[String]) -> HashMap<String, (String, String)> {
        let mut out = HashMap::new();
        let mr: Vec<&str> = keys.iter().filter_map(|k| k.strip_prefix("mr:")).filter(|i| valid_mr_id(i)).collect();
        for chunk in mr.chunks(100) {
            let ids = Value::Array(chunk.iter().map(|i| json!(i)).collect()).to_string();
            let url = format!("{MR_API}/projects?ids={}", enc(&ids));
            if let Ok((v, _)) = cached(&url, Duration::from_secs(3600), true, http_json(&url, None, None)).await {
                for p in v.as_array().into_iter().flatten() {
                    let (id, slug, title) = (st(p, "id"), st(p, "slug"), util::clean_text(p["title"].as_str().unwrap_or(""), 80));
                    out.insert(format!("mr:{id}"), (title.clone(), slug.clone()));
                    out.insert(format!("mr:{slug}"), (title, slug));
                }
            }
        }
        let cf: Vec<u64> = keys.iter().filter_map(|k| k.strip_prefix("cf:")?.parse().ok()).collect();
        if !cf.is_empty() {
            let ids = cf.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
            let reply = match &self.mode {
                CfMode::Direct(key) => http_json(&format!("{CF_API}/v1/mods"), Some(key), Some(&json!({"modIds": cf}))).await.ok(),
                CfMode::Proxy => self.accounts.site_get(&format!("cf/mods?ids={ids}")).await.ok(),
                CfMode::Off(_) => None,
            };
            for m in reply.iter().flat_map(|r| r["data"].as_array().or(r["mods"].as_array())).flatten() {
                if let Some(h) = parse_cf_mod(m, None) {
                    let slug = h.sources.first().map(|s| s.slug.clone()).unwrap_or_default();
                    out.insert(h.key.clone(), (h.title, slug));
                }
            }
        }
        out
    }

    async fn icons(&self, keys: &[String]) -> HashMap<String, String> {
        let mut out = HashMap::new();
        let mr: Vec<&str> = keys.iter().filter_map(|k| k.strip_prefix("mr:")).filter(|i| valid_mr_id(i)).collect();
        for chunk in mr.chunks(100) {
            // тот же адрес, что в names(): ответ уже в кэше памяти
            let ids = Value::Array(chunk.iter().map(|i| json!(i)).collect()).to_string();
            let url = format!("{MR_API}/projects?ids={}", enc(&ids));
            if let Ok((v, _)) = cached(&url, Duration::from_secs(3600), true, http_json(&url, None, None)).await {
                for p in v.as_array().into_iter().flatten() {
                    if let Some(icon) = https(p["icon_url"].as_str()) {
                        out.insert(format!("mr:{}", st(p, "id")), icon.clone());
                        out.insert(format!("mr:{}", st(p, "slug")), icon);
                    }
                }
            }
        }
        out
    }
}

// ---------- План сборщика ----------

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ItemRef {
    pub key: String,
    pub kind: Kind,
    #[serde(default)]
    pub title: Option<String>,
    /// 30.11 (вход к другу): SHA-1 файла, который стоит у хозяина, — берём ровно эту версию, а не самую новую
    /// (иначе у гостя другие версии модов, и Forge не пускает в мир: «mod mismatch»). Нет такой — как обычно.
    #[serde(default)]
    pub sha1: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanItem {
    pub key: String,
    pub title: String,
    pub kind: Kind,
    /// ok | dependency | bridge | warning | present | no
    pub status: String,
    pub reason: String,
    pub required_by: Vec<String>,
    pub version: Option<String>,
    pub file_name: Option<String>,
    pub size: u64,
    pub source: Option<String>,
    /// 28.11: иконка проекта (https, Modrinth) — у модов из списка VORDA AI её не было, в окне подбора стоял пазл.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Пойдёт ли в установку.
    pub install: bool,
    #[serde(skip)]
    pub slug: String,
    #[serde(skip)]
    user: bool,
    /// Кому нужна зависимость (индексы; `usize::MAX` — шейдерам).
    #[serde(skip)]
    parents: Vec<usize>,
    #[serde(skip)]
    deps: Vec<String>,
    #[serde(skip)]
    incompatible: Vec<String>,
    /// 27.11: мод не подходит, но есть равноценный аналог с версией под цель — «Заменить» одной кнопкой.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alternative: Option<Alternative>,
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Alternative {
    pub key: String,
    pub title: String,
    pub version: Option<String>,
}

/// Аналоги по назначению (slug Modrinth, название): если мод не встаёт на версию/загрузчик, подставляем соседа по
/// строке, у которого версия есть. Только моды, делающие то же самое (владелец 27.11: «такую же, которая будет работать»).
pub const ALTERNATIVES: &[&[(&str, &str)]] = &[
    &[("jei", "Just Enough Items"), ("emi", "EMI"), ("rei", "Roughly Enough Items")],
    &[("xaeros-minimap", "Xaero's Minimap"), ("journeymap", "JourneyMap")],
    &[("xaeros-world-map", "Xaero's World Map"), ("journeymap", "JourneyMap")],
    &[("jade", "Jade"), ("wthit", "WTHIT")],
    &[("sodium", "Sodium"), ("embeddium", "Embeddium")],
    &[("lithium", "Lithium"), ("canary", "Canary")],
    &[("iris", "Iris Shaders"), ("oculus", "Oculus")],
    &[("dynamic-fps", "Dynamic FPS"), ("fps-reducer", "FPS Reducer")],
    &[("immediatelyfast", "ImmediatelyFast"), ("exordium", "Exordium")],
    &[("mouse-tweaks", "Mouse Tweaks"), ("inventory-profiles-next", "Inventory Profiles Next")],
    &[("sophisticated-backpacks", "Sophisticated Backpacks"), ("travelersbackpack", "Traveler's Backpack")],
    &[("gravestone-mod", "GraveStone Mod"), ("corpse", "Corpse"), ("universal-graves", "Universal Graves")],
    &[("waystones", "Waystones"), ("fwaystones", "Fabric Waystones")],
    &[("create", "Create"), ("create-fabric", "Create Fabric")],
    &[("farmers-delight", "Farmer's Delight"), ("farmers-delight-refabricated", "Farmer's Delight Refabricated")],
    &[("appleskin", "AppleSkin"), ("overflowing-bars", "Overflowing Bars")],
];

/// Неизменяемые id проектов Modrinth для аналогов (сверено с api.modrinth.com 28.11). Ставим и ищем версии только по id:
/// слаг может занять или перехватить кто угодно — у «fpsreducer» владельца не было вовсе, и его jar встал бы сам у всех,
/// кому не подошёл Dynamic FPS (аудит 28.11, G28-3). Нет id — аналог не ставится.
pub const ALTERNATIVE_IDS: &[(&str, &str)] = &[
    ("jei", "u6dRKJwZ"), ("emi", "fRiHVvU7"), ("rei", "nfn13YXA"), ("xaeros-minimap", "1bokaNcj"), ("journeymap", "lfHFW1mp"),
    ("xaeros-world-map", "NcUtCpym"), ("jade", "nvQzSEkH"), ("wthit", "6AQIaxuO"), ("sodium", "AANobbMI"), ("embeddium", "sk9rgfiA"),
    ("lithium", "gvQqBUqZ"), ("canary", "qa2H4BS9"), ("iris", "YL57xq9U"), ("oculus", "GchcoXML"), ("dynamic-fps", "LQ3K71Q1"),
    ("fps-reducer", "iZ10HXDj"), ("immediatelyfast", "5ZwdcRci"), ("exordium", "DynYZEae"), ("mouse-tweaks", "aC3cM3Vq"),
    ("inventory-profiles-next", "O7RBXm3n"), ("sophisticated-backpacks", "TyCTlI4b"), ("travelersbackpack", "rlloIFEV"),
    ("gravestone-mod", "RYtXKJPr"), ("corpse", "WrpuIfhw"), ("universal-graves", "yn9u3ypm"), ("waystones", "LOpKHB2A"),
    ("fwaystones", "sTZr7NVo"), ("create", "LNytGWDc"), ("create-fabric", "Xbc0uyRg"), ("farmers-delight", "R2OftAxM"),
    ("farmers-delight-refabricated", "7vxePowz"), ("appleskin", "EsAfCjCV"), ("overflowing-bars", "XD7XOrAF"),
];

/// Закреплённый id проекта аналога по его слагу из таблицы.
pub fn alternative_id(slug: &str) -> Option<&'static str> {
    ALTERNATIVE_IDS.iter().find(|(s, _)| *s == slug).map(|(_, id)| *id)
}

/// Аналоги мода по его slug (сам мод — не в списке), в порядке строки таблицы.
pub fn alternatives_of(slug: &str) -> Vec<(&'static str, &'static str)> {
    let me = norm_name(slug);
    ALTERNATIVES
        .iter()
        .filter(|row| row.iter().any(|(s, _)| norm_name(s) == me))
        .flat_map(|row| row.iter().copied().filter(|(s, _)| norm_name(s) != me))
        .fold(Vec::new(), |mut out, x| {
            if !out.contains(&x) {
                out.push(x);
            }
            out
        })
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    /// Позиции корзины в её порядке.
    pub items: Vec<PlanItem>,
    /// Зависимости, которые добавим сами.
    pub added: Vec<PlanItem>,
    pub size_bytes: u64,
    /// Нет ни одного «не подходит».
    pub ok: bool,
    pub message: String,
    /// Что передать в `catalog_build`: подходящие позиции и зависимости, по порядку.
    pub install: Vec<ItemRef>,
}

/// Жёсткие несовместимости, которые площадки часто не отмечают (по slug Modrinth, нормализованным).
const CONFLICTS: &[(&str, &str)] = &[
    ("optifine", "sodium"),
    ("optifine", "embeddium"),
    ("optifine", "rubidium"),
    ("optifine", "iris"),
    ("optifine", "oculus"),
    ("sodium", "embeddium"),
    ("sodium", "rubidium"),
    ("embeddium", "rubidium"),
    ("iris", "oculus"),
    ("lithium", "canary"),
    ("lithium", "radium"),
    ("phosphor", "starlight"),
];

/// Пара не уживается: из таблицы выше или из одного «только один» семейства FPS-бустера (`boost::FAMILIES`: движки
/// рендера Magnesium/Xenon/Celeritas/VulkanMod, Lithium и аналоги, ImmediatelyFast/Exordium…) — одно правило для
/// конструктора, «Собрать целиком» и бустера (24.11).
pub fn known_conflict(a: &str, b: &str) -> bool {
    let (a, b) = (norm_name(a), norm_name(b));
    if a == b {
        return false;
    }
    CONFLICTS.iter().any(|(x, y)| (norm_name(x) == a && norm_name(y) == b) || (norm_name(x) == b && norm_name(y) == a))
        || crate::boost::FAMILIES.iter().any(|f| f.iter().any(|x| norm_name(x) == a) && f.iter().any(|x| norm_name(x) == b))
}

fn mod_kind(kind: Kind) -> bool {
    matches!(kind, Kind::Mod | Kind::Datapack)
}

async fn plan_with<M: Meta>(meta: &M, target: &Target, items: &[ItemRef], present: &HashSet<String>) -> Plan {
    let mut nodes: Vec<PlanItem> = Vec::new();
    let mut alias: HashMap<String, usize> = HashMap::new();
    let mut queue: VecDeque<(String, Kind, Option<String>, Option<usize>)> = items.iter().map(|i| (i.key.clone(), i.kind, i.title.clone(), None)).collect();
    // Шейдерам нужен Iris/Oculus: если его нет ни в сборке, ни в корзине — добавляем как зависимость.
    if items.iter().any(|i| i.kind == Kind::Shader) {
        if let Some(m) = shader_support(target).filter(|m| *m != "optifine") {
            let listed = items.iter().any(|i| norm_name(i.key.trim_start_matches("mr:")) == m);
            if !present.contains(m) && !listed {
                queue.push_back((format!("mr:{m}"), Kind::Mod, Some(loader_title(m)), Some(usize::MAX)));
            }
        }
    }
    let user_count = items.len();
    let pins: HashMap<String, String> = items.iter().filter_map(|i| i.sha1.as_ref().filter(|h| h.len() == 40 && h.bytes().all(|b| b.is_ascii_hexdigit())).map(|h| (i.key.clone(), h.to_ascii_lowercase()))).collect();
    let mut processed = 0usize;
    // 28.11 «подбор слишком долгий»: раньше версии каждого мода спрашивались строго по очереди — на сборку из 100 модов
    // это 100+ последовательных запросов к Modrinth. Теперь — волнами: всё, что сейчас стоит в очереди, качается
    // параллельно (сколько разрешит gate() и лимит Modrinth), а дальше очередь разбирается как раньше, по готовым ответам.
    let mut fetched: HashMap<(String, Kind), Result<Vec<Version>, String>> = HashMap::new();
    let wants_versions = |kind: Kind| {
        let kind = if kind == Kind::Plugin && !target.is_server() { Kind::Mod } else { kind };
        let wrong = match (kind, target.is_server()) {
            (Kind::Mod | Kind::Shader | Kind::Resourcepack, true) | (Kind::World, true) | (Kind::Modpack, _) => true,
            (Kind::Shader, false) => shader_support(target).is_none(),
            _ => false,
        };
        (!wrong && !(target.loader() == "vanilla" && kind == Kind::Mod)).then_some(kind)
    };
    while let Some((raw_key, kind, title, parent)) = queue.pop_front() {
        if let Some(k) = wants_versions(kind).filter(|k| !raw_key.starts_with("mrv:") && !alias.contains_key(&raw_key) && !fetched.contains_key(&(raw_key.clone(), *k))) {
            let mut wave: Vec<(String, Kind)> = vec![(raw_key.clone(), k)];
            for (qk, qkind, _, _) in queue.iter() {
                if wave.len() >= PLAN_WAVE {
                    break;
                }
                if let Some(qk2) = wants_versions(*qkind).filter(|_| !qk.starts_with("mrv:") && !alias.contains_key(qk)) {
                    let pair = (qk.clone(), qk2);
                    if !fetched.contains_key(&pair) && !wave.contains(&pair) {
                        wave.push(pair);
                    }
                }
            }
            let got = futures_util::future::join_all(wave.iter().map(|(key, kind)| meta.versions(key, *kind, target))).await;
            fetched.extend(wave.into_iter().zip(got));
        }
        processed += 1;
        if nodes.len() >= PLAN_NODES {
            break;
        }
        let mut key = raw_key.clone();
        if let Some(v) = raw_key.strip_prefix("mrv:") {
            match meta.version_project(v).await {
                Some(p) => key = p,
                None => continue,
            }
        }
        if let Some(&i) = alias.get(&key) {
            nodes[i].parents.extend(parent);
            if processed <= user_count {
                nodes[i].user = true;
            }
            continue;
        }
        // Плагин в клиентскую сборку — это его версия-мод (если есть): ставим как мод.
        let as_plugin = kind == Kind::Plugin && !target.is_server();
        let kind = if as_plugin { Kind::Mod } else { kind };
        let mut node = PlanItem {
            key: key.clone(),
            title: title.clone().unwrap_or_default(),
            kind,
            status: "ok".into(),
            user: processed <= user_count,
            source: Some(if key.starts_with("cf:") { "curseforge" } else { "modrinth" }.into()),
            ..PlanItem::default()
        };
        node.parents.extend(parent);
        // Тип против цели: плагины — только на сервер, моды/шейдеры/ресурспаки — только в клиентскую сборку.
        let wrong_place = match (kind, target.is_server()) {
            (Kind::Mod | Kind::Shader | Kind::Resourcepack, true) => Some("На сервер Paper/Purpur ставятся плагины, а не моды."),
            (Kind::World, true) => Some("Карты кладутся в сборку. На свой сервер — из панели сервера."),
            (Kind::Modpack, _) => Some("Сборка ставится отдельно, а не внутрь другой сборки."),
            (Kind::Shader, false) if shader_support(target).is_none() => Some("Для этой версии и загрузчика нет мода шейдеров (Iris, Oculus или OptiFine)."),
            _ => None,
        };
        if let Some(why) = wrong_place {
            node.status = "no".into();
            node.reason = why.into();
        } else if target.loader() == "vanilla" && kind == Kind::Mod {
            node.status = "no".into();
            node.reason = "В чистом Minecraft моды не работают.".into();
        } else {
            let list = match fetched.remove(&(key.clone(), kind)) {
                Some(r) => r,
                None => meta.versions(&key, kind, target).await,
            };
            match list {
                Err(e) => {
                    node.status = "no".into();
                    node.reason = e;
                }
                Ok(list) => match pins.get(&key).and_then(|h| list.iter().find(|v| v.sha1.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(h)))).or_else(|| best_version(&list, kind, target)) {
                    None => {
                        node.status = "no".into();
                        let all_mc: Vec<String> = list.iter().flat_map(|v| v.game_versions.clone()).collect();
                        node.reason = if as_plugin {
                            format!("Это плагин только для сервера: версии-мода под {} {} нет", loader_title(target.loader()), target.minecraft)
                        } else if kind == Kind::World {
                            format!("Карта сделана для более новой версии — в Minecraft {} не откроется{}", target.minecraft, version_hint(&all_mc, &target.minecraft))
                        } else if kind == Kind::Shader && shader_support(target).is_none() {
                            format!("Для {} {} нет мода шейдеров", loader_title(target.loader()), target.minecraft)
                        } else {
                            format!("Нет версии для Minecraft {} · {}{}", target.minecraft, loader_title(target.loader()), version_hint(&all_mc, &target.minecraft))
                        };
                    }
                    Some(v) => {
                        let canonical = if v.project.len() > 3 { v.project.clone() } else { key.clone() };
                        if let Some(&i) = alias.get(&canonical) {
                            alias.insert(key.clone(), i);
                            nodes[i].parents.extend(parent);
                            continue;
                        }
                        node.key = canonical.clone();
                        node.version = Some(v.number.clone()).filter(|n| !n.is_empty()).or_else(|| Some(v.name.clone()));
                        node.file_name = v.file_name.clone();
                        node.size = v.size;
                        if kind == Kind::Datapack && !v.loaders.iter().any(|l| l != "datapack") {
                            node.status = "warning".into();
                            node.reason = "Датапак без мод-версии — ставится в мир, добавишь его после первого запуска".into();
                        } else if kind == Kind::Resourcepack && !v.game_versions.iter().any(|g| g == &target.minecraft) && !v.game_versions.is_empty() {
                            node.status = "warning".into();
                            node.reason = format!("Сделан для {} — может выглядеть иначе", v.game_versions.last().cloned().unwrap_or_default());
                        } else if kind == Kind::Plugin && !v.game_versions.iter().any(|g| g == &target.minecraft) && !target.is_proxy() {
                            node.status = "warning".into();
                            node.reason = format!("Автор не отметил {} — обычно работает", target.minecraft);
                        }
                        for d in &v.dependencies {
                            match d.kind.as_str() {
                                "required" if mod_kind(kind) || kind == Kind::Plugin => {
                                    node.deps.push(d.key.clone());
                                    queue.push_back((d.key.clone(), if kind == Kind::Plugin { Kind::Plugin } else { Kind::Mod }, None, Some(nodes.len())));
                                }
                                "incompatible" => node.incompatible.push(d.key.clone()),
                                _ => {}
                            }
                        }
                        alias.insert(canonical, nodes.len());
                    }
                },
            }
        }
        alias.insert(key, nodes.len());
        alias.insert(raw_key, nodes.len());
        nodes.push(node);
    }

    // Названия и slug — одним запросом.
    let keys: Vec<String> = nodes.iter().map(|n| n.key.clone()).chain(nodes.iter().flat_map(|n| n.incompatible.clone())).collect();
    let names = meta.names(&keys).await;
    let icons = meta.icons(&keys).await;
    for n in &mut nodes {
        if n.icon.is_none() {
            n.icon = icons.get(&n.key).cloned();
        }
        if let Some((title, slug)) = names.get(&n.key) {
            if n.title.is_empty() {
                n.title = title.clone();
            }
            n.slug = slug.clone();
        }
        if n.slug.is_empty() {
            n.slug = n.key.split(':').nth(1).unwrap_or_default().to_string();
        }
        if n.title.is_empty() {
            n.title = n.slug.clone();
        }
    }
    // Не подходит — равноценная замена (владелец 27.11): аналог по назначению с версией под цель. Если аналог уже
    // в сборке или в корзине — замена не нужна, так и говорим.
    let taken: HashSet<String> = nodes.iter().filter(|n| n.status != "no").map(|n| norm_name(&n.slug)).chain(present.iter().map(|p| norm_name(p))).collect();
    for node in nodes.iter_mut() {
        if node.status != "no" || !node.user || node.kind != Kind::Mod {
            continue;
        }
        let alts = alternatives_of(&node.slug);
        if let Some((_, title)) = alts.iter().find(|(s, _)| taken.contains(&norm_name(s))) {
            node.reason = format!("{} · то же делает {title} — он уже в сборке", node.reason);
            continue;
        }
        for (slug, title) in alts {
            let Some(id) = alternative_id(slug) else { continue };
            let key = format!("mr:{id}");
            let Ok(list) = meta.versions(&key, Kind::Mod, target).await else { continue };
            if let Some(v) = best_version(&list, Kind::Mod, target) {
                let version = Some(v.number.clone()).filter(|n| !n.is_empty()).or_else(|| Some(v.name.clone()));
                node.alternative = Some(Alternative { key: if v.project.len() > 3 { v.project.clone() } else { key }, title: title.into(), version });
                break;
            }
        }
    }
    let shader_title = items.iter().zip(&nodes).find(|(i, _)| i.kind == Kind::Shader).map(|(_, n)| n.title.clone()).unwrap_or_else(|| "шейдеров".into());
    for i in 0..nodes.len() {
        let by: Vec<String> = nodes[i].parents.iter().map(|&p| if p == usize::MAX { shader_title.clone() } else { nodes.get(p).map(|n| n.title.clone()).unwrap_or_default() }).collect();
        for b in by {
            push_unique(&mut nodes[i].required_by, b);
        }
    }

    // Уже в сборке; дубли одного проекта с двух площадок.
    for i in 0..nodes.len() {
        if nodes[i].status == "no" {
            continue;
        }
        let slug = norm_name(&nodes[i].slug);
        if mod_kind(nodes[i].kind) && present.contains(&slug) {
            nodes[i].status = "present".into();
            nodes[i].reason = "Уже есть в сборке — пропустим".into();
        } else if let Some(j) = (0..i).find(|&j| nodes[j].status != "no" && nodes[j].kind == nodes[i].kind && norm_name(&nodes[j].slug) == slug && !slug.is_empty()) {
            nodes[i].status = "present".into();
            nodes[i].reason = format!("Уже в списке: {}", nodes[j].title);
        }
    }

    // Конфликты: по метаданным (incompatible) и по таблице; страдает позиция, добавленная позже.
    for i in 0..nodes.len() {
        if !matches!(nodes[i].status.as_str(), "ok" | "warning" | "bridge") {
            continue;
        }
        let mine = norm_name(&nodes[i].slug);
        if let Some(p) = present.iter().find(|p| known_conflict(p, &mine)) {
            nodes[i].status = "no".into();
            nodes[i].reason = format!("Конфликтует с {p} — он уже в сборке");
            continue;
        }
        for j in 0..i {
            if !matches!(nodes[j].status.as_str(), "ok" | "warning" | "bridge") {
                continue;
            }
            let by_meta = nodes[j].incompatible.iter().any(|k| alias.get(k) == Some(&i)) || nodes[i].incompatible.iter().any(|k| alias.get(k) == Some(&j));
            if by_meta || known_conflict(&nodes[j].slug, &mine) {
                nodes[i].status = "no".into();
                nodes[i].reason = format!("Несовместим с {}{}", nodes[j].title, if by_meta { " (так указал автор)" } else { "" });
                break;
            }
        }
    }

    // Нет обязательной зависимости — не ставим и того, кому она нужна; зависимость, нужная только «не подходящим», не ставим.
    loop {
        let mut changed = false;
        for i in 0..nodes.len() {
            if nodes[i].status == "no" {
                continue;
            }
            let broken = nodes[i].deps.iter().filter_map(|k| alias.get(k)).find(|&&d| nodes[d].status == "no").copied();
            if let Some(d) = broken {
                let (title, reason) = (nodes[d].title.clone(), nodes[d].reason.clone());
                nodes[i].status = "no".into();
                nodes[i].reason = format!("Нужен {title}, но он не подходит: {reason}");
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let needed: HashSet<usize> = {
        let mut keep: HashSet<usize> = (0..nodes.len()).filter(|&i| nodes[i].user && nodes[i].status != "no").collect();
        // Шейдерный мод нужен, если остался хоть один шейдер.
        let shaders_left = nodes.iter().any(|n| n.kind == Kind::Shader && n.status != "no");
        let mut stack: Vec<usize> = keep.iter().copied().collect();
        if shaders_left {
            if let Some(m) = shader_support(target).filter(|m| *m != "optifine") {
                if let Some(&i) = alias.get(&format!("mr:{m}")) {
                    if keep.insert(i) {
                        stack.push(i);
                    }
                }
            }
        }
        while let Some(i) = stack.pop() {
            for k in nodes[i].deps.clone() {
                if let Some(&d) = alias.get(&k) {
                    if keep.insert(d) {
                        stack.push(d);
                    }
                }
            }
        }
        keep
    };
    for (i, n) in nodes.iter_mut().enumerate() {
        if !n.user && n.status == "ok" {
            n.status = "dependency".into();
            if n.reason.is_empty() {
                n.reason = if n.required_by.is_empty() { "Нужен для работы — добавим сами".into() } else { format!("Нужен для {} — добавим сами", n.required_by.join(", ")) };
            }
        }
        if n.status == "ok" && n.reason.is_empty() {
            n.reason = "Подходит".into();
        }
        let world_only = n.kind == Kind::Datapack && n.status == "warning";
        n.install = needed.contains(&i) && matches!(n.status.as_str(), "ok" | "dependency" | "warning") && !world_only;
    }

    let mut plan = Plan::default();
    for n in nodes {
        if n.install {
            plan.size_bytes += n.size;
            plan.install.push(ItemRef { key: n.key.clone(), kind: n.kind, title: Some(n.title.clone()), sha1: pins.get(&n.key).cloned() });
        }
        if n.user {
            plan.items.push(n);
        } else if n.install {
            plan.added.push(n);
        }
    }
    // Шейдеры через OptiFine (Forge без Oculus, Minecraft без модов): его нет на Modrinth — build() включит его сам
    // после шейдеров (optifine.rs, скачивание с optifine.net). В плане — строкой «добавим сами».
    if needs_optifine(target) && plan.items.iter().any(|i| i.kind == Kind::Shader && i.install) {
        plan.added.push(PlanItem {
            key: "optifine".into(),
            title: "OptiFine".into(),
            kind: Kind::Mod,
            status: "dependency".into(),
            reason: "Нужен для шейдеров — включим сами (скачается с optifine.net)".into(),
            install: true,
            ..PlanItem::default()
        });
    }
    // Зависимости ставим раньше тех, кому они нужны (шейдерный мод — раньше шейдеров).
    plan.install.sort_by_key(|i| match i.kind {
        Kind::Mod | Kind::Datapack | Kind::Plugin => 0,
        _ => 1,
    });
    let bad = plan.items.iter().filter(|i| i.status == "no").count();
    plan.ok = bad == 0;
    let mods = plan.items.iter().filter(|i| i.install).count();
    plan.message = if bad > 0 {
        format!("Не подходит: {bad}. Убери или замени — остальное соберётся.")
    } else if plan.added.is_empty() {
        format!("Всё подходит: {mods}.")
    } else {
        format!("Всё подходит: {mods} + {} добавим сами.", plural(plan.added.len(), "нужный мод", "нужных мода", "нужных модов"))
    };
    plan
}

/// «1 зависимость», «3 зависимости», «10 зависимостей».
pub fn plural(n: usize, one: &str, few: &str, many: &str) -> String {
    let word = match (n % 10, n % 100) {
        (1, x) if x != 11 => one,
        (2..=4, x) if !(12..=14).contains(&x) => few,
        _ => many,
    };
    format!("{n} {word}")
}

/// Что уже стоит в сборке (modId и slug, нормализованные) — чтобы не ставить второй раз.
pub fn present_in(dir: &Path) -> HashSet<String> {
    content::mods_index(dir).unwrap_or_default().into_iter().filter(|i| i.enabled).filter_map(|i| i.mod_id).map(|m| norm_name(&m)).collect()
}

pub async fn plan(accounts: &Accounts, target: &Target, items: &[ItemRef], present: &HashSet<String>) -> Plan {
    let live = Live { accounts, mode: cf_mode(accounts) };
    plan_with(&live, target, items, present).await
}

// ---------- Готовые наборы ----------

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentSet {
    pub id: String,
    pub title: String,
    pub text: String,
    pub icon: String,
    pub items: Vec<ItemRef>,
    /// Сколько позиций набора подходит цели (по плану: версия под MC и загрузчик, зависимости, конфликты).
    pub fits: usize,
    /// Сколько зависимостей добавится.
    pub deps: usize,
    pub size_bytes: u64,
    /// Почему часть набора не подходит (или весь набор).
    pub note: Option<String>,
}

fn mr_items(slugs: &[&str], kind: Kind) -> Vec<ItemRef> {
    slugs.iter().map(|s| ItemRef { key: format!("mr:{s}"), kind, title: None, sha1: None }).collect()
}

/// Наборы под цель. «Оптимизация» — рецепт `balanced` сессии «Сборки» (проверен по jar), остальные — популярные
/// связки, которые план проверяет под конкретные MC и загрузчик.
pub fn sets_for(target: &Target) -> Vec<ContentSet> {
    let loader = target.loader();
    let mc = target.minecraft.as_str();
    if target.is_server() || loader == "vanilla" {
        return Vec::new();
    }
    let fabricish = matches!(loader, "fabric" | "quilt");
    let optimization: Vec<String> = crate::packtools::pick_recipe(&crate::packtools::recipes(), "balanced", mc, loader)
        .map(|r| r.add.into_iter().map(|a| a.modrinth).filter(|s| !s.is_empty()).collect())
        .unwrap_or_default();
    let optimization: Vec<&str> = optimization.iter().map(String::as_str).collect();
    let create: &[&str] = if fabricish {
        &["create-fabric", "createaddition", "create-steam-n-rails", "create-big-cannons"]
    } else {
        &["create", "createaddition", "create-steam-n-rails", "create-enchantment-industry", "create-big-cannons"]
    };
    // Магия у Fabric и Forge почти не пересекается: у каждого свой набор (проверено по Modrinth, 1.20.1 и 1.21.1).
    let magic: &[&str] = if fabricish {
        &["wizards", "spectrum", "enchancement", "botania"]
    } else {
        &["ars-nouveau", "irons-spells-n-spellbooks", "occultism", "forbidden-arcanus", "botania"]
    };
    let shader_dep = shader_mod(loader, mc);
    let mut sets = vec![
        ("optimization", "Оптимизация", "Больше FPS и меньше памяти — проверенный рецепт VORDA", "bolt", mr_items(&optimization, Kind::Mod)),
        ("create", "Create и аддоны", "Строишь механизмы, заводы и поезда", "wrench", mr_items(create, Kind::Mod)),
        ("magic", "Магия", "Изучаешь заклинания, ритуалы и магические машины", "sparkles", mr_items(magic, Kind::Mod)),
        (
            "adventure",
            "Приключения",
            "Исследуешь новые биомы, данжи и крепости",
            "globe",
            mr_items(&["terralith", "when-dungeons-arise", "yungs-better-dungeons", "yungs-better-strongholds", "dungeons-and-taverns", "waystones"], Kind::Mod),
        ),
        ("qol", "Удобства", "Рецепты, подсказки, миникарта и удобный инвентарь", "star", mr_items(&["jei", "jade", "appleskin", "mouse-tweaks", "controlling", "xaeros-minimap"], Kind::Mod)),
    ];
    let via_optifine = shader_dep.is_none() && crate::optifine::possible(loader, mc);
    if via_optifine {
        sets.push(("shaders", "Шейдеры", "Красивый свет, тени и вода — Complementary через OptiFine (скачается с optifine.net)", "sun", mr_items(&["complementary-reimagined"], Kind::Shader)));
    }
    if shader_dep.is_some() {
        let mut items = mr_items(&["complementary-reimagined"], Kind::Shader);
        if fabricish || loader == "neoforge" {
            items.splice(0..0, mr_items(&["sodium"], Kind::Mod));
        }
        sets.push(("shaders", "Шейдеры", "Красивый свет, тени и вода — Complementary + Iris/Oculus", "sun", items));
    }
    sets.into_iter()
        .filter(|s| !s.4.is_empty())
        .map(|(id, title, text, icon, items)| ContentSet { id: id.into(), title: title.into(), text: text.into(), icon: icon.into(), items, ..ContentSet::default() })
        .collect()
}

/// Наборы с точной проверкой под цель: по каждому — план (версии, зависимости, конфликты), параллельно.
pub async fn sets(target: &Target, accounts: &Accounts) -> Vec<ContentSet> {
    let mut sets = sets_for(target);
    let live = Live { accounts, mode: cf_mode(accounts) };
    let none = HashSet::new();
    let plans = futures_util::future::join_all(sets.iter().map(|s| plan_with(&live, target, &s.items, &none))).await;
    for (set, plan) in sets.iter_mut().zip(plans) {
        set.fits = plan.items.iter().filter(|i| i.install).count();
        set.deps = plan.added.len();
        set.size_bytes = plan.size_bytes;
        for (item, p) in set.items.iter_mut().zip(&plan.items) {
            item.title = Some(p.title.clone());
        }
        let bad: Vec<String> = plan.items.iter().filter(|i| i.status == "no").map(|i| i.title.clone()).collect();
        set.note = match (set.fits, bad.len()) {
            (0, _) => Some(format!("Под Minecraft {} · {} этого набора пока нет", target.minecraft, loader_title(target.loader()))),
            (_, 0) => None,
            _ => Some(format!("Не выйдет для этой версии: {}", bad.join(", "))),
        };
        // В наборе остаются только подходящие позиции — корзина получит рабочий список.
        let keep: HashSet<String> = plan.items.iter().filter(|i| i.install).map(|i| i.key.clone()).collect();
        let fitting: Vec<ItemRef> = set.items.iter().zip(&plan.items).filter(|(_, p)| keep.contains(&p.key)).map(|(i, _)| i.clone()).collect();
        if !fitting.is_empty() {
            set.items = fitting;
        }
    }
    sets
}

// ---------- Страница проекта (сеть) ----------

pub async fn project(key: &str, target: Option<&Target>, accounts: &Accounts) -> Res<Project> {
    let live = Live { accounts, mode: cf_mode(accounts) };
    if let Some(id) = key.strip_prefix("mr:").filter(|i| valid_mr_id(i)) {
        let url = format!("{MR_API}/project/{id}");
        let (p, _) = cached(&url, Duration::from_secs(1800), true, http_json(&url, None, None)).await.map_err(|e| e.text("Modrinth"))?;
        let members_url = format!("{MR_API}/project/{id}/members");
        let members = cached(&members_url, Duration::from_secs(3600), true, http_json(&members_url, None, None)).await.map(|(v, _)| v).unwrap_or_default();
        let versions_url = format!("{MR_API}/project/{id}/version");
        let (vs, _) = cached(&versions_url, Duration::from_secs(1800), true, http_json(&versions_url, None, None)).await.map_err(|e| e.text("Modrinth"))?;
        let kind = mr_kind(p["project_type"].as_str().unwrap_or(""), if strs(&p["loaders"]).iter().all(|l| SERVER_CORES.contains(&l.as_str())) { Kind::Plugin } else { Kind::Mod });
        let mut hit = parse_mr_hit(
            &json!({
                "project_id": p["id"], "slug": p["slug"], "title": p["title"], "description": p["description"], "project_type": p["project_type"],
                "icon_url": p["icon_url"], "downloads": p["downloads"], "date_modified": p["updated"],
                "categories": p["categories"], "display_categories": p["loaders"], "versions": p["game_versions"],
                "client_side": p["client_side"], "server_side": p["server_side"],
            }),
            kind,
        )
        .ok_or("Modrinth прислал неверные данные.")?;
        for c in strs(&p["additional_categories"]) {
            push_unique(&mut hit.categories, c);
        }
        hit.authors = members.as_array().into_iter().flatten().filter_map(|m| m["user"]["username"].as_str()).map(|u| util::clean_text(u, 40)).take(6).collect();
        hit.source_url = https(p["source_url"].as_str());
        let mut links = vec![Link { label: "Страница на Modrinth".into(), url: hit.sources[0].url.clone() }];
        for (label, field) in [("Исходный код", "source_url"), ("Сообщить об ошибке", "issues_url"), ("Вики", "wiki_url"), ("Discord", "discord_url")] {
            if let Some(u) = https(p[field].as_str()) {
                links.push(Link { label: label.into(), url: u });
            }
        }
        let gallery = p["gallery"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|g| Some(Gallery { url: https(g["url"].as_str())?, title: g["title"].as_str().map(|t| util::clean_text(t, 80)) }))
            .take(12)
            .collect();
        let versions = parse_mr_versions(&vs);
        return Ok(finish_project(hit, plain_text(p["body"].as_str().unwrap_or(""), 8000), gallery, license_name(p["license"]["id"].as_str(), p["license"]["name"].as_str()), links, versions, target, &live).await);
    }
    if let Some(id) = key.strip_prefix("cf:").and_then(|i| i.parse::<u64>().ok()) {
        let mode = &live.mode;
        let (m, desc, files) = match mode {
            CfMode::Direct(k) => {
                let m = http_json(&format!("{CF_API}/v1/mods/{id}"), Some(k), None).await.map_err(|e| e.text("CurseForge"))?;
                let d = http_json(&format!("{CF_API}/v1/mods/{id}/description"), Some(k), None).await.ok();
                let f = http_json(&format!("{CF_API}/v1/mods/{id}/files?pageSize=50"), Some(k), None).await.unwrap_or_default();
                (m["data"].clone(), d.and_then(|d| d["data"].as_str().map(str::to_string)), f)
            }
            CfMode::Proxy => {
                let r = accounts.site_get(&format!("cf/mod/{id}")).await?;
                (r["mod"].clone(), r["description"].as_str().map(str::to_string), json!({"files": r["files"]}))
            }
            CfMode::Off(why) => return Err(why.clone()),
        };
        let hit = parse_cf_mod(&m, None).ok_or("CurseForge прислал неверные данные.")?;
        let mut links = vec![Link { label: "Страница на CurseForge".into(), url: hit.sources[0].url.clone() }];
        if let Some(u) = https(m["links"]["sourceUrl"].as_str()) {
            links.push(Link { label: "Исходный код".into(), url: u });
        }
        if let Some(u) = https(m["links"]["issuesUrl"].as_str()) {
            links.push(Link { label: "Сообщить об ошибке".into(), url: u });
        }
        let gallery = m["screenshots"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|g| Some(Gallery { url: https(g["url"].as_str())?, title: g["title"].as_str().map(|t| util::clean_text(t, 80)) }))
            .take(12)
            .collect();
        let body = plain_text(desc.as_deref().unwrap_or(&hit.summary), 8000);
        let versions = parse_cf_files(&files, id);
        return Ok(finish_project(hit, body, gallery, None, links, versions, target, &live).await);
    }
    Err("Неизвестный проект.".into())
}

/// Оставляет первое вхождение каждого ключа, порядок сохраняется.
/// Modrinth нередко даёт один адрес и в source_url, и в wiki_url — интерфейс ключует списки по ним.
fn unique_by<T, K: Eq + std::hash::Hash>(items: &mut Vec<T>, key: impl Fn(&T) -> K) {
    let mut seen = std::collections::HashSet::new();
    items.retain(|x| seen.insert(key(x)));
}

#[allow(clippy::too_many_arguments)]
async fn finish_project(mut hit: Hit, body: String, mut gallery: Vec<Gallery>, license: Option<String>, mut links: Vec<Link>, mut versions: Vec<Version>, target: Option<&Target>, live: &Live<'_>) -> Project {
    unique_by(&mut links, |l| l.url.clone());
    unique_by(&mut gallery, |g| g.url.clone());
    let mut best = None;
    let mut dependencies = Vec::new();
    if let Some(t) = target {
        hit.compat = compat(hit.kind, &hit.loaders, &hit.game_versions, t);
        if let Some(v) = best_version(&versions, hit.kind, t) {
            best = Some(v.id.clone());
            let keys: Vec<String> = v.dependencies.iter().filter(|d| d.kind == "required" || d.kind == "incompatible").map(|d| d.key.clone()).collect();
            let names = live.names(&keys).await;
            dependencies = v
                .dependencies
                .iter()
                .filter(|d| d.kind != "embedded")
                .map(|d| DepInfo { key: d.key.clone(), title: names.get(&d.key).map(|n| n.0.clone()).unwrap_or_else(|| d.key.split(':').nth(1).unwrap_or_default().to_string()), kind: d.kind.clone() })
                .collect();
            unique_by(&mut dependencies, |d: &DepInfo| d.key.clone());
        }
        // Подходящие цели версии — первыми.
        let mc = t.minecraft.clone();
        versions.sort_by_key(|v| !v.game_versions.contains(&mc));
    }
    versions.truncate(60);
    Project { hit, body, gallery, license, links, versions, best, dependencies }
}

// ---------- Установка ----------

/// Мод ровно той версии, что у друга: файл Modrinth по SHA-1 → загрузка с проверкой SHA-1 → `mods/` (30.11, вход к другу:
/// иначе у гостя новее версии модов, и Forge/NeoForge не пускает в мир).
async fn install_pinned_mod(dir: &Path, sha1: &str, cancel: &Cancel) -> Res<String> {
    let sha1 = sha1.to_ascii_lowercase();
    if sha1.len() != 40 || !sha1.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Неверная контрольная сумма.".into());
    }
    let u = format!("{MR_API}/version_file/{sha1}?algorithm=sha1");
    let v = http_json(&u, None, None).await.map_err(|e| e.text("Modrinth"))?;
    let file = v["files"].as_array().and_then(|f| f.iter().find(|x| x["hashes"]["sha1"].as_str() == Some(sha1.as_str()))).ok_or("На Modrinth нет этого файла.")?;
    let name = file["filename"].as_str().filter(|n| n.to_ascii_lowercase().ends_with(".jar") && util::valid_file_name(n)).ok_or("Это не мод .jar.")?.to_string();
    let url = file["url"].as_str().filter(|u| u.starts_with("https://cdn.modrinth.com/")).ok_or("Неизвестный адрес файла.")?.to_string();
    let size = file["size"].as_u64().filter(|s| *s > 0);
    let staging = dir.join(".vorda").join(format!("staging-pin-{}", util::time_ms()));
    let dest = staging.join(&name);
    let dl = net::Item { urls: vec![url], dest: dest.clone(), expect: net::Expect { sha1: Some(sha1), size, sha256: None }, label: name.clone() };
    let result = net::download_all(vec![dl], 2, cancel, Arc::new(|_, _, _, _| {})).await;
    let placed = match result {
        Ok(_) => {
            let (d, p) = (dir.to_path_buf(), dest.clone());
            tokio::task::spawn_blocking(move || content::add_files(&d, ContentKind::Mods, &[p])).await.map_err(|_| "Установка прервалась.".to_string()).and_then(|r| r)
        }
        Err(e) => Err(e),
    };
    let _ = std::fs::remove_dir_all(&staging);
    placed.map(|_| name)
}

/// Ресурспак или шейдер: версия под цель → загрузка с проверкой SHA-1 → `content::add_files`.
async fn install_asset(dir: &Path, item: &ItemRef, target: &Target, live: &Live<'_>, cancel: &Cancel) -> Res<String> {
    let folder = match item.kind {
        Kind::Shader => ContentKind::Shaderpacks,
        Kind::Resourcepack => ContentKind::Resourcepacks,
        _ => return Err("Этот тип так не ставится.".into()),
    };
    let versions = live.versions(&item.key, item.kind, target).await?;
    let v = best_version(&versions, item.kind, target).ok_or_else(|| format!("Нет версии для Minecraft {}.", target.minecraft))?;
    let name = v.file_name.clone().filter(|n| n.to_ascii_lowercase().ends_with(".zip")).ok_or("Это не архив .zip — такой пак не поставить.")?;
    let sha1 = v.sha1.clone().ok_or("У файла нет контрольной суммы — не ставим.")?;
    let url = match &v.url {
        Some(u) => u.clone(),
        // Автор на CurseForge запретил раздачу — ищем тот же файл на Modrinth.
        None => {
            let u = format!("{MR_API}/version_file/{sha1}?algorithm=sha1");
            let found = http_json(&u, None, None).await.ok().and_then(|f| f["files"].as_array()?.iter().find(|x| x["hashes"]["sha1"] == sha1.as_str())?["url"].as_str().map(str::to_string));
            found.ok_or("Автор запретил скачивание с CurseForge в лаунчерах — скачай пак на сайте проекта.")?
        }
    };
    let staging = dir.join(".vorda").join(format!("staging-catalog-{}", util::time_ms()));
    let dest = staging.join(&name);
    let item_dl = net::Item { urls: vec![url], dest: dest.clone(), expect: net::Expect { sha1: Some(sha1), size: Some(v.size).filter(|s| *s > 0), sha256: None }, label: name.clone() };
    let result = net::download_all(vec![item_dl], 2, cancel, Arc::new(|_, _, _, _| {})).await;
    let placed = match result {
        Ok(_) => {
            let d = dir.to_path_buf();
            let p = dest.clone();
            tokio::task::spawn_blocking(move || content::add_files(&d, folder, &[p])).await.map_err(|_| "Установка прервалась.".to_string()).and_then(|r| r)
        }
        Err(e) => Err(e),
    };
    let _ = std::fs::remove_dir_all(&staging);
    placed.map(|_| name)
}

/// Карта: файл под версию сборки → загрузка с проверкой SHA-1 → распаковка мира в `saves/`.
async fn install_world(dir: &Path, item: &ItemRef, target: &Target, live: &Live<'_>, cancel: &Cancel) -> Res<String> {
    let versions = live.versions(&item.key, Kind::World, target).await?;
    let v = best_version(&versions, Kind::World, target).ok_or_else(|| format!("Карта сделана для более новой версии — в Minecraft {} не откроется.", target.minecraft))?;
    let name = v.file_name.clone().filter(|n| n.to_ascii_lowercase().ends_with(".zip")).ok_or("Карта не в архиве .zip — её ставят вручную по инструкции автора.")?;
    let sha1 = v.sha1.clone().ok_or("У файла нет контрольной суммы — не ставим.")?;
    let url = v.url.clone().ok_or("Автор запретил скачивание с CurseForge в лаунчерах — скачай карту на странице проекта.")?;
    let staging = dir.join(".vorda").join(format!("staging-world-{}", util::time_ms()));
    let archive = staging.join(&name);
    let dl = net::Item { urls: vec![url], dest: archive.clone(), expect: net::Expect { sha1: Some(sha1), size: Some(v.size).filter(|s| *s > 0), sha256: None }, label: name.clone() };
    let result = net::download_all(vec![dl], 2, cancel, Arc::new(|_, _, _, _| {})).await;
    let placed = match result {
        Ok(_) => {
            let (d, a, s, c) = (dir.to_path_buf(), archive.clone(), staging.join("world"), cancel.clone());
            let title = item.title.clone().unwrap_or_default();
            tokio::task::spawn_blocking(move || unpack_world(&a, &s, &d.join("saves"), &title, &c)).await.map_err(|_| "Установка прервалась.".to_string()).and_then(|r| r)
        }
        Err(e) => Err(e),
    };
    let _ = std::fs::remove_dir_all(&staging);
    placed
}

/// Сколько можно распаковать из архива карты: 4 ГБ и 200 тысяч файлов (большие карты весят до 1–2 ГБ).
const WORLD_MAX_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const WORLD_MAX_FILES: usize = 200_000;

/// Корень мира в архиве — папка самого неглубокого `level.dat` («» — мир лежит прямо в корне архива).
pub fn world_root<'a>(names: impl Iterator<Item = &'a str>) -> Option<String> {
    names
        .map(|n| n.replace('\\', "/"))
        .filter(|n| !n.starts_with("__MACOSX/") && (n == "level.dat" || n.ends_with("/level.dat")))
        .min_by_key(|n| (n.matches('/').count(), n.len()))
        .map(|n| n.trim_end_matches("level.dat").to_string())
}

/// Имя папки мира: из архива или по названию карты, без запрещённых в Windows знаков; занятое — «Имя (2)».
pub fn world_folder_name(saves: &Path, from_archive: &str, title: &str) -> String {
    let clean = |s: &str| -> String {
        let t: String = s.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).collect();
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        t.trim_end_matches(['.', ' ']).chars().take(60).collect::<String>().trim().to_string()
    };
    let mut base = clean(from_archive);
    if base.is_empty() || !util::valid_file_name(&base) {
        base = clean(title);
    }
    if base.is_empty() || !util::valid_file_name(&base) {
        base = "Карта".into();
    }
    if !saves.join(&base).exists() {
        return base;
    }
    (2..1000).map(|i| format!("{base} ({i})")).find(|n| !saves.join(n).exists()).unwrap_or_else(|| format!("{base} {}", util::time_ms()))
}

/// Распаковка мира: только файлы под корнем мира, пути — через `safe_relative` (без `..`, абсолютных и потоков NTFS),
/// ссылки пропускаются, общий объём и число файлов ограничены. Готовая папка переносится в `saves/` целиком —
/// игра не увидит половину мира. Возвращает имя папки.
pub fn unpack_world(archive: &Path, staging: &Path, saves: &Path, title: &str, cancel: &Cancel) -> Res<String> {
    use std::io::Read;
    let file = std::fs::File::open(archive).map_err(|_| "Не удалось открыть архив карты.")?;
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(|_| "Архив карты повреждён.")?;
    if zip.len() > WORLD_MAX_FILES {
        return Err("В архиве карты слишком много файлов.".into());
    }
    let names: Vec<String> = zip.file_names().map(str::to_string).collect();
    let root = world_root(names.iter().map(String::as_str)).ok_or("В архиве нет мира (level.dat) — такую карту ставят вручную по инструкции автора.")?;
    let _ = std::fs::remove_dir_all(staging);
    std::fs::create_dir_all(staging).map_err(|_| "Не удалось подготовить папку для карты.")?;
    let mut budget = WORLD_MAX_BYTES;
    for i in 0..zip.len() {
        cancel.check()?;
        let mut entry = zip.by_index(i).map_err(|_| "Архив карты повреждён.")?;
        let name = entry.name().replace('\\', "/");
        let Some(rest) = name.strip_prefix(root.as_str()) else { continue };
        if entry.is_dir() || rest.is_empty() {
            continue;
        }
        // Символьная ссылка в zip (unix-режим 0o120000) могла бы увести запись за пределы мира.
        if entry.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000) {
            continue;
        }
        let relative = util::safe_relative(rest).ok_or_else(|| format!("В архиве карты недопустимый путь: {}", util::clean_text(&name, 120)))?;
        let dest = staging.join(&relative);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|_| "Не удалось распаковать карту.")?;
        }
        let mut out = std::fs::File::create(&dest).map_err(|_| "Не удалось распаковать карту.")?;
        let written = std::io::copy(&mut (&mut entry).take(budget + 1), &mut out).map_err(|_| "Архив карты повреждён.")?;
        if written > budget {
            return Err("Карта больше 4 ГБ — такую не ставим автоматически.".into());
        }
        budget -= written;
    }
    if !staging.join("level.dat").is_file() {
        return Err("В архиве нет мира (level.dat).".into());
    }
    std::fs::create_dir_all(saves).map_err(|_| "Не удалось создать папку saves.")?;
    let from_archive = root.trim_end_matches('/').rsplit('/').next().unwrap_or_default().to_string();
    let folder = world_folder_name(saves, &from_archive, title);
    std::fs::rename(staging, saves.join(&folder)).or_else(|_| util::copy_tree(staging, &saves.join(&folder), &[], cancel).map(|_| ())).map_err(|_| "Не удалось положить мир в папку saves.")?;
    Ok(folder)
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildResult {
    pub key: String,
    pub title: String,
    pub ok: bool,
    pub message: String,
    /// 27.11: мод не встал, вместо него поставлен аналог (название аналога)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildProgress {
    pub job_id: String,
    pub slug: String,
    pub done: usize,
    pub total: usize,
    pub current: Option<String>,
    pub finished: bool,
    pub results: Vec<BuildResult>,
    pub verify: Option<Value>,
    pub error: Option<String>,
}

fn jobs() -> &'static Mutex<HashMap<String, Cancel>> {
    static JOBS: OnceLock<Mutex<HashMap<String, Cancel>>> = OnceLock::new();
    JOBS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Первая фраза причины отказа (без «Сборка не изменена:»), не длиннее 140 знаков — для «Заменён на X: …».
pub fn short_reason(message: &str) -> String {
    let m = message.trim_start_matches("Сборка не изменена:").trim();
    let first = m.split_inclusive(". ").next().unwrap_or(m).trim().trim_end_matches('.');
    if first.chars().count() > 140 { first.chars().take(139).collect::<String>() + "…" } else { first.to_string() }
}

/// Мод не встал только потому, что его зависимости ещё нет в сборке (все fatal — «не хватает мода»): её может
/// дать позиция ниже по корзине, такой мод повторяем после остальных (владелец 06.12, «M2»: EBTE раньше Emotecraft).
pub fn waits_for_dependency(r: &modinstall::ModInstallResult) -> bool {
    let mut fatal = r.issues.iter().filter(|i| i.severity == "fatal").peekable();
    !r.ok && fatal.peek().is_some() && fatal.all(|i| i.kind == "missing-dependency")
}

/// Мод из корзины: `Ok(сообщение)` или `Err((причина, стоит ли повторить после остальных позиций))`.
async fn install_cart_mod(dir: &Path, item: &ItemRef, accounts: &Accounts, cancel: &Cancel) -> Result<String, (String, bool)> {
    let source = if let Some(id) = item.key.strip_prefix("cf:").and_then(|i| i.parse::<u64>().ok()) {
        Some(modinstall::ModSource::Curseforge { project_id: id })
    } else {
        item.key.strip_prefix("mr:").filter(|i| valid_mr_id(i)).map(|id| modinstall::ModSource::Modrinth { project_id: id.to_string() })
    };
    // 30.11: мод из рецепта друга — сначала ровно его файл (SHA-1), иначе как обычно (самая подходящая версия)
    let pinned = match (&item.sha1, item.key.starts_with("mr:")) {
        (Some(h), true) => install_pinned_mod(dir, h, cancel).await.ok(),
        _ => None,
    };
    match source {
        _ if pinned.is_some() => Ok("Добавлен (как у друга)".into()),
        None => Err(("Неизвестный проект.".into(), false)),
        Some(s) => match modinstall::install(dir, s, accounts, cancel).await {
            Ok(r) if r.ok => Ok(if r.added.len() > 1 { format!("Добавлено файлов: {}", r.added.len()) } else { "Добавлен".into() }),
            Ok(r) if r.added.is_empty() && r.missing.is_empty() && r.issues.is_empty() && r.wrong_loader.is_empty() => Ok("Уже был в сборке".into()),
            Ok(r) => {
                let again = waits_for_dependency(&r);
                Err((r.message, again))
            }
            Err(e) => Err((e, false)),
        },
    }
}

/// Равноценный аналог не вставшего мода: `(название аналога, «Заменён на X: причина»)`.
async fn cart_alternative(live: &Live<'_>, dir: &Path, item: &ItemRef, why: &str, accounts: &Accounts, cancel: &Cancel, trying: &mut impl FnMut(&str)) -> Option<(String, String)> {
    let slug = live.names(std::slice::from_ref(&item.key)).await.get(&item.key).map(|(_, s)| s.clone()).unwrap_or_default();
    for (alt, alt_title) in alternatives_of(&slug) {
        let Some(alt) = alternative_id(alt) else { continue };
        if cancel.check().is_err() {
            break;
        }
        trying(alt_title);
        if let Ok(r) = modinstall::install(dir, modinstall::ModSource::Modrinth { project_id: alt.into() }, accounts, cancel).await {
            if r.ok {
                return Some((alt_title.to_string(), format!("Заменён на {alt_title}: {why}")));
            }
        }
    }
    None
}

/// Ставит позиции по очереди: моды — `modinstall::install` (свои зависимости, проверка, откат при fatal),
/// ресурспаки и шейдеры — `install_asset`. Один неудачный мод не отменяет остальные. Порядок корзины не важен:
/// мод, которому не хватило зависимости из той же корзины, повторяется, пока что-то встаёт (06.12, «M2»).
pub async fn build(dir: &Path, items: &[ItemRef], target: &Target, accounts: &Accounts, cancel: &Cancel, mut progress: impl FnMut(&BuildProgress)) -> BuildProgress {
    let live = Live { accounts, mode: cf_mode(accounts) };
    let mut state = BuildProgress { total: items.len(), ..BuildProgress::default() };
    let title_of = |item: &ItemRef| item.title.clone().unwrap_or_else(|| item.key.split(':').nth(1).unwrap_or_default().to_string());
    // Индексы модов, которые ждут зависимость из корзины (результат на их месте в `results` обновим).
    let mut waiting: Vec<usize> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        if cancel.check().is_err() {
            state.error = Some("Установка отменена.".into());
            break;
        }
        let title = title_of(item);
        state.current = Some(title.clone());
        progress(&state);
        let mut outcome: Result<String, String> = match item.kind {
            Kind::Plugin if target.is_server() => Err("Свой сервер появится в следующей версии — сейчас плагины ставятся только в сборку, если у них есть версия-мод.".into()),
            Kind::Mod | Kind::Datapack | Kind::Plugin => match install_cart_mod(dir, item, accounts, cancel).await {
                Ok(m) => Ok(m),
                Err((m, again)) => {
                    if again && item.kind == Kind::Mod {
                        waiting.push(index);
                    }
                    Err(m)
                }
            },
            Kind::Shader | Kind::Resourcepack => install_asset(dir, item, target, &live, cancel).await.map(|_| "Добавлен".into()),
            Kind::World => install_world(dir, item, target, &live, cancel).await.map(|name| format!("Мир «{name}» — в одиночной игре")),
            Kind::Modpack => Err("Сборка ставится отдельно.".into()),
        };
        // Мод не встал — равноценный аналог (владелец 27.11: «предложить замену, такую же, которая будет работать»).
        // Ждущему зависимость из корзины аналог ищем только после повторов.
        let mut replaced_by = None;
        if outcome.is_err() && item.kind == Kind::Mod && !waiting.contains(&index) && cancel.check().is_ok() {
            let why = outcome.as_ref().err().map(|e| short_reason(e)).unwrap_or_default();
            let alt = cart_alternative(&live, dir, item, &why, accounts, cancel, &mut |label: &str| {
                state.current = Some(format!("{title} → {label}"));
                progress(&state);
            })
            .await;
            if let Some((alt_title, message)) = alt {
                replaced_by = Some(alt_title);
                outcome = Ok(message);
            }
        }
        state.done += 1;
        state.results.push(match outcome {
            Ok(message) => BuildResult { key: item.key.clone(), title, ok: true, message, replaced_by },
            Err(message) => BuildResult { key: item.key.clone(), title, ok: false, message, replaced_by: None },
        });
        progress(&state);
    }
    // Повторы: пока за проход встаёт хоть один мод, пробуем остальные ждущие ещё раз.
    while !waiting.is_empty() && cancel.check().is_ok() {
        let mut still = Vec::new();
        let mut moved = false;
        for index in std::mem::take(&mut waiting) {
            if cancel.check().is_err() {
                still.push(index);
                continue;
            }
            let item = &items[index];
            state.current = Some(title_of(item));
            progress(&state);
            match install_cart_mod(dir, item, accounts, cancel).await {
                Ok(message) => {
                    moved = true;
                    state.results[index].ok = true;
                    state.results[index].message = message;
                }
                Err((message, again)) => {
                    state.results[index].message = message;
                    if again {
                        still.push(index);
                    }
                }
            }
            progress(&state);
        }
        if !moved {
            // Больше ничего не встаёт — оставшимся ищем аналог, как обычно.
            for index in still {
                if cancel.check().is_err() || state.results[index].ok {
                    continue;
                }
                let item = &items[index];
                let title = state.results[index].title.clone();
                let why = short_reason(&state.results[index].message);
                let alt = cart_alternative(&live, dir, item, &why, accounts, cancel, &mut |label: &str| {
                    state.current = Some(format!("{title} → {label}"));
                    progress(&state);
                })
                .await;
                if let Some((alt_title, message)) = alt {
                    state.results[index].ok = true;
                    state.results[index].message = message;
                    state.results[index].replaced_by = Some(alt_title);
                    progress(&state);
                }
            }
            break;
        }
        waiting = still;
    }
    // Шейдеры встали, а работать им не на чем, кроме OptiFine, — включаем его (optifine.rs). Конфликтующие моды
    // не выключаем молча: тогда в итоге строка с причиной, а переключатель — в настройках сборки.
    if cancel.check().is_ok() && needs_optifine(target) && state.results.iter().zip(items).any(|(r, i)| r.ok && i.kind == Kind::Shader) {
        state.total += 1;
        state.current = Some("OptiFine".into());
        progress(&state);
        let outcome = match dir.parent().and_then(Path::parent) {
            Some(root) => crate::optifine::enable(root, dir, Some(accounts), false, cancel).await,
            None => Err("Папка сборки не на месте.".into()),
        };
        let (ok, message) = match outcome {
            Ok(i) if i.enabled => (true, format!("Включён {} — для шейдеров (скачан с optifine.net)", i.installed.map(|v| v.title).unwrap_or_default())),
            Ok(i) => (false, i.reason),
            Err(e) => (false, e),
        };
        state.done += 1;
        state.results.push(BuildResult { key: "optifine".into(), title: "OptiFine".into(), ok, message, replaced_by: None });
        progress(&state);
    }
    state.current = None;
    state
}

// ---------- Ядра серверов ----------

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerCore {
    pub id: String,
    pub title: String,
    pub text: String,
    pub versions: Vec<String>,
    pub plugins: bool,
    pub mods: bool,
    pub recommended: bool,
}

/// Fill v3 (`/v3/projects/<ядро>`): `{versions: {"1.21": ["1.21.11", "1.21.11-rc3", …]}}` → только релизы, новые первыми.
pub fn parse_fill_versions(v: &Value) -> Vec<String> {
    let mut out: Vec<String> = v["versions"].as_object().into_iter().flatten().flat_map(|(_, list)| strs(list)).filter(|x| !x.contains('-')).collect();
    out.sort_by(|a, b| mc_tuple(b).cmp(&mc_tuple(a)).then(b.cmp(a)));
    out.dedup();
    out
}

/// Purpur v2: `{versions: ["1.14.1", …]}` по возрастанию → новые первыми.
pub fn parse_purpur_versions(v: &Value) -> Vec<String> {
    let mut out = strs(&v["versions"]);
    out.sort_by_key(|v| std::cmp::Reverse(mc_tuple(v)));
    out
}

pub async fn server_cores(minecraft: Option<&str>) -> Vec<ServerCore> {
    let get = |url: String| async move { cached(&url, Duration::from_secs(6 * 3600), true, http_json(&url, None, None)).await.map(|(v, _)| v).unwrap_or_default() };
    let (paper, folia, purpur, velocity, fabric) = tokio::join!(
        get("https://fill.papermc.io/v3/projects/paper".into()),
        get("https://fill.papermc.io/v3/projects/folia".into()),
        get("https://api.purpurmc.org/v2/purpur".into()),
        get("https://fill.papermc.io/v3/projects/velocity".into()),
        get("https://meta.fabricmc.net/v2/versions/game".into()),
    );
    let fabric_versions: Vec<String> = fabric.as_array().into_iter().flatten().filter(|g| g["stable"] == true).filter_map(|g| g["version"].as_str().map(str::to_string)).collect();
    let velocity_versions: Vec<String> = parse_fill_versions(&json!({"versions": velocity["versions"]})).into_iter().filter(|v| !v.contains("SNAPSHOT")).collect();
    let mut cores = vec![
        ServerCore { id: "paper".into(), title: "Paper".into(), text: "Плагины, быстрый и стабильный — выбор по умолчанию".into(), versions: parse_fill_versions(&paper), plugins: true, mods: false, recommended: true },
        ServerCore { id: "purpur".into(), title: "Purpur".into(), text: "Paper с дополнительными настройками геймплея".into(), versions: parse_purpur_versions(&purpur), plugins: true, mods: false, recommended: false },
        ServerCore { id: "folia".into(), title: "Folia".into(), text: "Многопоточный, для большого онлайна; только плагины с отметкой Folia".into(), versions: parse_fill_versions(&folia), plugins: true, mods: false, recommended: false },
        ServerCore { id: "velocity".into(), title: "Velocity".into(), text: "Прокси: объединяет несколько серверов в сеть".into(), versions: velocity_versions, plugins: true, mods: false, recommended: false },
        ServerCore { id: "fabric".into(), title: "Fabric-сервер".into(), text: "Моды вместо плагинов — серверная часть сборки Fabric".into(), versions: fabric_versions, plugins: false, mods: true, recommended: false },
    ];
    if let Some(mc) = minecraft.filter(|m| !m.is_empty()) {
        for c in &mut cores {
            if c.id != "velocity" {
                c.versions.retain(|v| v == mc);
            }
        }
    }
    cores
}

// ---------- Русские описания (сайт: mod-notes) ----------

/// Ключ заметки сайта для карточки: `modrinth:<id>`, иначе `curseforge:<id>` (как `NOTE_KEY` на сайте).
pub fn note_key(hit: &Hit) -> Option<String> {
    let src = hit.sources.iter().find(|s| s.source == "modrinth").or_else(|| hit.sources.first())?;
    let ok = (1..=12).contains(&src.id.len()) && src.id.bytes().all(|b| b.is_ascii_alphanumeric());
    ok.then(|| format!("{}:{}", src.source, src.id))
}

/// `{items:[{key, ru, kind, parent}]}` → ключ → русская строка (чистая, ≤ 160 знаков).
pub fn parse_notes(v: &Value) -> HashMap<String, String> {
    v["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| {
            let key = n["key"].as_str()?;
            // Одна строка для карточки: переносы и лишние пробелы схлопываем.
            let ru = util::clean_text(&n["ru"].as_str()?.split_whitespace().collect::<Vec<_>>().join(" "), 160);
            (!ru.is_empty() && key.len() <= 40).then(|| (key.to_string(), ru))
        })
        .collect()
}

const NOTE_TTL: Duration = Duration::from_secs(7 * 24 * 3600);
const NOTE_MISS_TTL: Duration = Duration::from_secs(600);

/// Готовые русские описания: кэш (найденные — 7 дней, «нет» — 10 мин), остальное — GET без входа (по 40).
/// Возвращает ключи, которых сайт пока не знает.
pub async fn attach_notes(items: &mut [Hit], accounts: &Accounts) -> Vec<String> {
    let keys: Vec<String> = items.iter().filter_map(note_key).collect::<HashSet<_>>().into_iter().collect();
    let mut known: HashMap<String, String> = HashMap::new();
    let mut ask = Vec::new();
    for k in &keys {
        match mem_get(&format!("note:{k}"), NOTE_TTL).or_else(|| disk_get(&format!("note:{k}"), NOTE_TTL)) {
            Some(Value::String(ru)) => {
                known.insert(k.clone(), ru);
            }
            _ if mem_get(&format!("note-miss:{k}"), NOTE_MISS_TTL).is_some() => {}
            _ => ask.push(k.clone()),
        }
    }
    for chunk in ask.chunks(40) {
        let route = format!("mod-notes?keys={}", chunk.join(","));
        let Ok((reply, _)) = accounts.request("GET", &route, None, None).await else { break };
        if reply.status != 200 {
            break;
        }
        let got = parse_notes(&reply.data);
        for k in chunk {
            match got.get(k) {
                Some(ru) => {
                    put(&format!("note:{k}"), &json!(ru), true);
                    known.insert(k.clone(), ru.clone());
                }
                None => put(&format!("note-miss:{k}"), &json!(true), false),
            }
        }
    }
    for h in items.iter_mut() {
        if let Some(ru) = note_key(h).and_then(|k| known.get(&k)) {
            h.summary_ru = Some(ru.clone());
        }
    }
    keys.into_iter().filter(|k| !known.contains_key(k)).collect()
}

/// Новые описания у VORDA AI (POST, нужен вход; ≤ 40 ключей, один раз на ключ за сессию). Ответ — ключ карточки → строка.
pub async fn notes_post(keys: &[String], accounts: &Accounts) -> HashMap<String, String> {
    static ASKED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let fresh: Vec<String> = {
        let mut asked = ASKED.get_or_init(|| Mutex::new(HashSet::new())).lock().unwrap_or_else(|e| e.into_inner());
        keys.iter().filter(|k| asked.insert((*k).clone())).take(40).cloned().collect()
    };
    let Some(token) = accounts.token() else { return HashMap::new() };
    if fresh.is_empty() {
        return HashMap::new();
    }
    let body = json!({ "items": fresh.iter().map(|k| json!({ "key": k })).collect::<Vec<_>>() });
    let Ok((reply, _)) = accounts.request("POST", "mod-notes", Some(&body), Some(&token)).await else { return HashMap::new() };
    if reply.status != 200 {
        return HashMap::new();
    }
    let got = parse_notes(&reply.data);
    let mut out = HashMap::new();
    for (k, ru) in got {
        if !fresh.contains(&k) {
            continue;
        }
        put(&format!("note:{k}"), &json!(ru), true);
        // Ключ карточки: modrinth:<id> → mr:<id>, curseforge:<id> → cf:<id>
        let card = k.replacen("modrinth:", "mr:", 1).replacen("curseforge:", "cf:", 1);
        out.insert(card, ru);
    }
    out
}

// ---------- Команды Tauri ----------

type CoreState<'a> = tauri::State<'a, Arc<crate::Core>>;

// ---------- Аддоны к моду (OWNER-22-11, L23) ----------
//
// «Аддоны · N» у мода в конструкторе: только то, что точно встанет в эту сборку — есть версия под MC и загрузчик,
// и в её зависимостях есть обязательная на базовый мод. Кандидаты — поиск Modrinth + CurseForge («<мод> addon» и
// «<мод>») и курируемый список `packs/addons.json` (там и старые версии CurseForge: Thaumcraft, IC2 на 1.7.10/1.12.2).
// Курируемым не нужна проверка зависимости (список проверен руками), но версия под цель — обязательна.

const ADDONS_JSON: &str = include_str!("../../../packs/addons.json");
/// Сколько кандидатов из поиска проверять по зависимостям (каждый — запрос версий, кэш 30 мин).
const ADDON_CANDIDATES: usize = 36;
const ADDONS_TTL: Duration = Duration::from_secs(1800);

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct CuratedAddon {
    pub key: String,
    pub title: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CuratedMod {
    pub title: String,
    /// Ключи базового мода: id и slug Modrinth, id CurseForge.
    pub base: Vec<String>,
    pub addons: Vec<CuratedAddon>,
}

#[derive(Deserialize)]
struct CuratedFile {
    mods: Vec<CuratedMod>,
}

pub fn curated_addons() -> Vec<CuratedMod> {
    serde_json::from_str::<CuratedFile>(ADDONS_JSON).map(|f| f.mods).unwrap_or_default()
}

/// Курируемые записи базового мода (по ключу или названию): все его ключи и аддоны.
pub fn curated_for(list: &[CuratedMod], key: &str, title: &str) -> (Vec<String>, Vec<CuratedAddon>) {
    let t = norm_name(title);
    let mut keys = Vec::new();
    let mut addons: Vec<CuratedAddon> = Vec::new();
    for m in list.iter().filter(|m| m.base.iter().any(|b| b == key) || (!t.is_empty() && norm_name(&m.title) == t)) {
        for b in &m.base {
            push_unique(&mut keys, b.clone());
        }
        for a in &m.addons {
            if !addons.iter().any(|x| x.key == a.key) {
                addons.push(a.clone());
            }
        }
    }
    (keys, addons)
}

/// Аддон ли это: в зависимостях версии есть обязательная на базовый мод.
pub fn requires_base(v: &Version, base: &HashSet<String>) -> bool {
    v.dependencies.iter().any(|d| d.kind == "required" && base.contains(&d.key))
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Addon {
    /// Ключ проекта (`mr:<id>` / `cf:<id>`) — его кладут в корзину как обычный мод.
    pub key: String,
    pub title: String,
    pub summary: String,
    pub icon: Option<String>,
    pub authors: Vec<String>,
    pub downloads: u64,
    /// modrinth | curseforge
    pub source: String,
    pub url: Option<String>,
    /// Номер версии, которая встанет в эту сборку.
    pub version: Option<String>,
    /// Из списка VORDA (`packs/addons.json`).
    pub curated: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Addons {
    /// Ключ базового мода, как его прислал интерфейс.
    pub base: String,
    pub items: Vec<Addon>,
    /// Сколько кандидатов проверили.
    pub checked: usize,
    pub notice: Option<String>,
}

fn source_of(key: &str) -> String {
    if key.starts_with("cf:") { "curseforge" } else { "modrinth" }.into()
}

/// Проверка кандидатов на подставных или живых метаданных (тесты — `Fake`).
async fn addons_with<M: Meta>(meta: &M, base_key: &str, base_extra: &[String], target: &Target, candidates: Vec<Hit>, curated: Vec<CuratedAddon>) -> Addons {
    let mut base: HashSet<String> = base_extra.iter().cloned().collect();
    base.insert(base_key.to_string());
    // Зависимости ссылаются на id проекта, а в корзине бывает slug: берём канонический ключ из версий базового мода.
    if let Ok(list) = meta.versions(base_key, Kind::Mod, target).await {
        if let Some(v) = best_version(&list, Kind::Mod, target).or(list.first()) {
            if v.project.len() > 3 {
                base.insert(v.project.clone());
            }
        }
    }
    let is_base = |h: &Hit| base.contains(&h.key) || h.sources.iter().any(|s| base.contains(&format!("{}:{}", if s.source == "curseforge" { "cf" } else { "mr" }, s.id)));
    let cands: Vec<Hit> = candidates.into_iter().filter(|h| h.kind == Kind::Mod && !is_base(h)).take(ADDON_CANDIDATES).collect();
    let curated: Vec<CuratedAddon> = curated.into_iter().filter(|c| !base.contains(&c.key)).collect();
    let checked = cands.len() + curated.len();
    let base = &base;

    let found = futures_util::future::join_all(cands.iter().map(|h| async move {
        let list = meta.versions(&h.key, Kind::Mod, target).await.ok()?;
        let v = best_version(&list, Kind::Mod, target)?;
        let mut ok = requires_base(v, base);
        if !ok {
            for d in v.dependencies.iter().filter(|d| d.kind == "required" && d.key.starts_with("mrv:")) {
                if meta.version_project(&d.key[4..]).await.is_some_and(|p| base.contains(&p)) {
                    ok = true;
                    break;
                }
            }
        }
        ok.then(|| Addon {
            key: h.key.clone(),
            title: h.title.clone(),
            summary: h.summary_ru.clone().unwrap_or_else(|| h.summary.clone()),
            icon: h.icon.clone(),
            authors: h.authors.clone(),
            downloads: h.downloads,
            source: source_of(&h.key),
            url: h.sources.first().map(|s| s.url.clone()),
            version: Some(v.number.clone()).filter(|n| !n.is_empty()),
            curated: false,
        })
    }))
    .await;
    let picked = futures_util::future::join_all(curated.iter().map(|c| async move {
        let list = meta.versions(&c.key, Kind::Mod, target).await.ok()?;
        let v = best_version(&list, Kind::Mod, target)?;
        let key = if v.project.len() > 3 { v.project.clone() } else { c.key.clone() };
        Some(Addon { source: source_of(&key), key, title: c.title.clone(), version: Some(v.number.clone()).filter(|n| !n.is_empty()), curated: true, ..Addon::default() })
    }))
    .await;

    // Курируемые первыми; один проект — одна строка (по ключу и по названию). Данные из поиска богаче — подмешиваем.
    let mut items: Vec<Addon> = Vec::new();
    for a in picked.into_iter().flatten() {
        if !items.iter().any(|x| x.key == a.key || norm_name(&x.title) == norm_name(&a.title)) {
            items.push(a);
        }
    }
    let mut extra: Vec<Addon> = Vec::new();
    for a in found.into_iter().flatten() {
        if let Some(x) = items.iter_mut().find(|x| x.key == a.key || norm_name(&x.title) == norm_name(&a.title)) {
            x.summary = a.summary;
            x.icon = a.icon;
            x.authors = a.authors;
            x.downloads = a.downloads;
            x.url = a.url;
        } else if let Some(x) = extra.iter_mut().find(|x| x.key == a.key || norm_name(&x.title) == norm_name(&a.title)) {
            // Один проект на двух площадках: оставляем ту карточку, у которой больше загрузок
            if a.downloads > x.downloads {
                *x = a;
            }
        } else {
            extra.push(a);
        }
    }
    extra.sort_by_key(|a| std::cmp::Reverse(a.downloads));
    items.extend(extra);
    Addons { base: base_key.to_string(), items, checked, notice: None }
}

pub async fn addons(key: &str, title: &str, target: &Target, accounts: &Accounts) -> Addons {
    let cache_key = format!("addons:{key}|{}|{}|{}", target.minecraft, target.loader, target.loader_version.as_deref().unwrap_or(""));
    if let Some(a) = mem_get(&cache_key, ADDONS_TTL).and_then(|v| serde_json::from_value::<Addons>(v).ok()) {
        return a;
    }
    let live = Live { accounts, mode: cf_mode(accounts) };
    let mut title = title.to_string();
    if title.is_empty() {
        title = live.names(&[key.to_string()]).await.remove(key).map(|n| n.0).unwrap_or_default();
    }
    let (extra, curated) = curated_for(&curated_addons(), key, &title);
    let mut candidates: Vec<Hit> = Vec::new();
    if !title.is_empty() {
        let q = |text: String| Query { kind: Kind::Mod, text: Some(text), target: Some(target.clone()), only_compatible: Some(true), sort: Some("relevance".into()), ..Query::default() };
        let (qa, qb) = (q(format!("{title} addon")), q(title.clone()));
        let (a, b) = tokio::join!(search(&qa, accounts), search(&qb, accounts));
        for h in a.items.into_iter().chain(b.items) {
            if !candidates.iter().any(|c| c.key == h.key) {
                candidates.push(h);
            }
        }
    }
    let mut out = addons_with(&live, key, &extra, target, candidates, curated).await;
    if out.items.is_empty() {
        out.notice = Some(format!("Под Minecraft {} · {} аддонов к этому моду не нашли.", target.minecraft, loader_title(target.loader())));
    }
    if let Ok(v) = serde_json::to_value(&out) {
        put(&cache_key, &v, false);
    }
    out
}

// ---------- Основные моды и аддоны к модам сборки (вкладка «Моды», 23.11) ----------
//
// Сначала — большие «основные» моды, вокруг которых строят сборки; потом — аддоны к тем из них, что уже стоят в
// выбранной сборке. Список ручной: id Modrinth сверены через `/v2/projects` 23.11.2026, id CurseForge — через
// api.cfwidget.com. Описания написаны руками — что мод делает в игре, а не перевод рекламной строки автора.

#[derive(Clone, Debug, Deserialize)]
pub struct Major {
    #[serde(default)]
    pub mr: Option<String>,
    #[serde(default)]
    pub cf: Option<u64>,
    /// modid в jar (для поиска в сборке)
    pub ids: Vec<String>,
    pub ru: String,
}

#[derive(Deserialize)]
struct MajorFile {
    mods: Vec<Major>,
}

const MAJOR_JSON: &str = include_str!("../../src/lib/content/major-mods.json");

/// Список основных модов (общий с браузерным превью: `app/src/lib/content/major-mods.json`).
pub fn majors() -> &'static [Major] {
    static LIST: OnceLock<Vec<Major>> = OnceLock::new();
    LIST.get_or_init(|| serde_json::from_str::<MajorFile>(MAJOR_JSON).map(|f| f.mods).unwrap_or_default())
}

/// Ручное описание основного мода по ключу карточки или по id любой из её площадок.
pub fn major_ru(hit: &Hit) -> Option<&'static str> {
    majors()
        .iter()
        .find(|m| {
            hit.sources.iter().any(|s| match s.source.as_str() {
                "modrinth" => m.mr.as_deref() == Some(s.id.as_str()),
                "curseforge" => m.cf.is_some_and(|c| c.to_string() == s.id),
                _ => false,
            })
        })
        .map(|m| m.ru.as_str())
}

/// Ручные описания поверх заметок сайта: у основных модов они точнее.
pub fn attach_major_ru(items: &mut [Hit]) {
    for h in items.iter_mut() {
        if let Some(ru) = major_ru(h) {
            h.summary_ru = Some(ru.to_string());
        }
    }
}

/// Аддоны к одному базовому моду сборки.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AddonGroup {
    pub base: String,
    pub title: String,
    pub items: Vec<Addon>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Featured {
    pub major: Vec<Hit>,
    pub addons: Vec<AddonGroup>,
}

/// Поиск Modrinth по списку id одним запросом (фасет `project_id`).
fn mr_ids_url(ids: &[&str]) -> String {
    let facet = Value::Array(vec![Value::Array(ids.iter().map(|i| json!(format!("project_id:{i}"))).collect())]);
    format!("{MR_API}/search?facets={}&limit=100&index=downloads", enc(&facet.to_string()))
}

/// Основные моды, что встанут в цель (без цели — все), в порядке списка.
pub async fn major_mods(target: Option<&Target>, accounts: &Accounts) -> Vec<Hit> {
    let fabric_like = target.is_some_and(|t| matches!(t.loader(), "fabric" | "quilt"));
    let ids: Vec<&str> = majors().iter().filter_map(|m| m.mr.as_deref()).collect();
    let url = mr_ids_url(&ids);
    let mr: Vec<Hit> = cached(&url, Duration::from_secs(6 * 3600), true, http_json(&url, None, None)).await.map(|(v, _)| parse_mr_search(&v, Kind::Mod).0).unwrap_or_default();
    // Только с CurseForge (Thaumcraft, IC2, Сумеречный лес, Astral Sorcery): одним запросом, если CurseForge доступен.
    let cf_ids: Vec<u64> = majors().iter().filter(|m| m.mr.is_none()).filter_map(|m| m.cf).collect();
    let mode = cf_mode(accounts);
    let cf_key = format!("cf-major:{}", cf_ids.iter().map(u64::to_string).collect::<Vec<_>>().join(","));
    let cf_reply = match mem_get(&cf_key, Duration::from_secs(6 * 3600)).or_else(|| disk_get(&cf_key, Duration::from_secs(7 * 24 * 3600))) {
        Some(v) => Some(v),
        None => {
            let ids = cf_ids.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
            let got = match &mode {
                CfMode::Direct(key) => http_json(&format!("{CF_API}/v1/mods"), Some(key), Some(&json!({ "modIds": cf_ids }))).await.ok(),
                CfMode::Proxy => accounts.site_get(&format!("cf/mods?ids={ids}")).await.ok(),
                CfMode::Off(_) => None,
            };
            if let Some(v) = &got {
                put(&cf_key, v, true);
            }
            got
        }
    };
    let cf: Vec<Hit> = cf_reply.iter().flat_map(|r| r["data"].as_array().or(r["mods"].as_array())).flatten().filter_map(|m| parse_cf_mod(m, Some(Kind::Mod))).collect();
    let mut out = Vec::new();
    for m in majors() {
        // Create для Fabric — только в Fabric/Quilt-сборку; без цели и на Forge показываем обычный Create.
        if m.mr.as_deref() == Some("Xbc0uyRg") && !fabric_like {
            continue;
        }
        if m.mr.as_deref() == Some("LNytGWDc") && fabric_like {
            continue;
        }
        let found = match m.mr.as_deref() {
            Some(id) => mr.iter().find(|h| h.sources.iter().any(|s| s.id == id)),
            None => m.cf.and_then(|c| cf.iter().find(|h| h.key == format!("cf:{c}"))),
        };
        if let Some(h) = found {
            let mut h = h.clone();
            h.summary_ru = Some(m.ru.clone());
            out.push(h);
        }
    }
    match target {
        Some(t) => apply_target(out, &Query { kind: Kind::Mod, target: Some(t.clone()), only_compatible: Some(true), ..Query::default() }),
        None => out,
    }
}

/// Базовые моды сборки, к которым есть смысл искать аддоны: из курируемого списка аддонов и из основных модов.
pub fn addon_bases(present: &HashSet<String>) -> Vec<(String, String)> {
    let has = |id: &str| present.contains(&norm_name(id));
    let mut out: Vec<(String, String)> = Vec::new();
    for c in curated_addons() {
        let by_major = majors().iter().find(|m| m.mr.as_deref().is_some_and(|i| c.base.iter().any(|b| b == &format!("mr:{i}"))) || m.cf.is_some_and(|i| c.base.iter().any(|b| b == &format!("cf:{i}"))));
        let present_here = by_major.is_some_and(|m| m.ids.iter().any(|i| has(i))) || c.base.iter().any(|b| has(b.split(':').nth(1).unwrap_or_default())) || has(&c.title);
        if present_here {
            if let Some(key) = c.base.first() {
                if !out.iter().any(|(_, t)| t == &c.title) {
                    out.push((key.clone(), c.title.clone()));
                }
            }
        }
    }
    for m in majors() {
        if m.ids.iter().any(|i| has(i)) {
            let key = m.mr.as_deref().map(|i| format!("mr:{i}")).or_else(|| m.cf.map(|c| format!("cf:{c}"))).unwrap_or_default();
            let title = curated_addons().into_iter().find(|c| c.base.contains(&key)).map(|c| c.title).unwrap_or_default();
            if !key.is_empty() && !out.iter().any(|(k, t)| k == &key || (!title.is_empty() && t == &title)) {
                out.push((key, title));
            }
        }
    }
    out
}

/// Подборка для вкладки «Моды»: основные моды под цель и аддоны к модам, что уже стоят в сборке (не больше трёх).
pub async fn featured(target: Option<&Target>, present: &HashSet<String>, accounts: &Accounts) -> Featured {
    let major = major_mods(target, accounts).await;
    let mut addons_out = Vec::new();
    if let Some(t) = target.filter(|t| !t.is_server() && t.loader() != "vanilla" && !t.minecraft.is_empty()) {
        let bases: Vec<(String, String)> = addon_bases(present).into_iter().take(3).collect();
        let lists = futures_util::future::join_all(bases.iter().map(|(k, title)| addons(k, title, t, accounts))).await;
        let live = Live { accounts, mode: cf_mode(accounts) };
        for ((key, title), list) in bases.into_iter().zip(lists) {
            if list.items.is_empty() {
                continue;
            }
            let title = if title.is_empty() { live.names(std::slice::from_ref(&key)).await.remove(&key).map(|n| n.0).unwrap_or_default() } else { title };
            addons_out.push(AddonGroup { base: key, title, items: list.items.into_iter().take(12).collect() });
        }
    }
    Featured { major, addons: addons_out }
}

fn init(core: &crate::Core) {
    set_cache_dir(core.data.join("content-cache"));
}

fn valid_key(key: &str) -> bool {
    key.strip_prefix("mr:").is_some_and(valid_mr_id) || key.strip_prefix("cf:").is_some_and(|i| i.len() <= 12 && i.bytes().all(|b| b.is_ascii_digit()) && !i.is_empty())
}

fn check_target(t: &Target) -> Res<()> {
    let ok_mc = t.minecraft.is_empty() || (t.minecraft.len() <= 24 && t.minecraft.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)));
    let ok_loader = t.loader.is_empty() || MOD_LOADERS.contains(&t.loader.as_str()) || SERVER_CORES.contains(&t.loader.as_str()) || t.loader == "vanilla";
    if ok_mc && ok_loader {
        Ok(())
    } else {
        Err("Неверная цель: версия Minecraft или загрузчик.".into())
    }
}

#[tauri::command]
pub async fn catalog_search(core: CoreState<'_>, query: Query) -> Res<Page> {
    init(&core);
    if let Some(t) = &query.target {
        check_target(t)?;
    }
    let mut page = search(&query, &core.accounts).await;
    let mut missing = attach_notes(&mut page.items, &core.accounts).await;
    attach_major_ru(&mut page.items);
    missing.retain(|k| !page.items.iter().any(|h| note_key(h).as_deref() == Some(k.as_str()) && major_ru(h).is_some()));
    // Недостающих описаний сайт ещё не знает: один раз просим VORDA AI (только с входом) — в фоне, выдача не ждёт.
    if !missing.is_empty() && core.accounts.token().is_some() {
        let c = core.inner().clone();
        tauri::async_runtime::spawn(async move {
            let fresh = notes_post(&missing, &c.accounts).await;
            if !fresh.is_empty() {
                c.emit("vorda:catalog-notes", json!({ "items": fresh }));
            }
        });
    }
    Ok(page)
}

#[tauri::command]
pub async fn catalog_project(core: CoreState<'_>, key: String, target: Option<Target>) -> Res<Project> {
    init(&core);
    if !valid_key(&key) {
        return Err("Неизвестный проект.".into());
    }
    if let Some(t) = &target {
        check_target(t)?;
    }
    let mut p = project(&key, target.as_ref(), &core.accounts).await?;
    attach_notes(std::slice::from_mut(&mut p.hit), &core.accounts).await;
    attach_major_ru(std::slice::from_mut(&mut p.hit));
    Ok(p)
}

/// Вкладка «Моды» без поиска: основные моды под цель и аддоны к модам выбранной сборки.
#[tauri::command]
pub async fn catalog_featured(core: CoreState<'_>, target: Option<Target>, slug: Option<String>) -> Res<Featured> {
    init(&core);
    if let Some(t) = &target {
        check_target(t)?;
    }
    let present = match slug {
        Some(s) => {
            let c = core.inner().clone();
            crate::blocking(move || Ok(present_in(&crate::library::instance_dir(&c.layout()?, &s)?))).await?
        }
        None => HashSet::new(),
    };
    let mut f = featured(target.as_ref(), &present, &core.accounts).await;
    // Описания аддонов — русские заметки сайта, где они уже есть.
    let mut hits: Vec<Hit> = f
        .addons
        .iter()
        .flat_map(|g| g.items.iter())
        .map(|a| Hit { key: a.key.clone(), sources: vec![SourceRef { source: a.source.clone(), id: a.key.split(':').nth(1).unwrap_or_default().to_string(), ..SourceRef::default() }], ..Hit::default() })
        .collect();
    attach_notes(&mut hits, &core.accounts).await;
    for g in &mut f.addons {
        for a in &mut g.items {
            if let Some(ru) = hits.iter().find(|h| h.key == a.key).and_then(|h| h.summary_ru.clone()) {
                a.summary = ru;
            }
        }
    }
    Ok(f)
}

#[tauri::command]
pub async fn catalog_sets(core: CoreState<'_>, target: Target) -> Res<Vec<ContentSet>> {
    init(&core);
    check_target(&target)?;
    Ok(sets(&target, &core.accounts).await)
}

/// Цель сборки по её описанию (MC, загрузчик, версия загрузчика, есть ли Connector).
fn target_of(dir: &Path) -> Res<Target> {
    let manifest = crate::library::read_manifest(dir)?;
    let minecraft = manifest.get("minecraft").and_then(Value::as_str).unwrap_or_default().to_string();
    let parsed = crate::runtime::parse_loader_spec(manifest.get("loader").and_then(Value::as_str))?;
    let (loader, loader_version) = match parsed {
        Some((k, v)) => (k.id().to_string(), v),
        None => ("vanilla".to_string(), None),
    };
    let present = present_in(dir);
    Ok(Target { minecraft, loader, loader_version, connector: present.contains("connector") || present.contains("connectormod"), optifine: crate::optifine::enabled(dir) })
}

#[tauri::command]
pub async fn catalog_target(core: CoreState<'_>, slug: String) -> Res<Target> {
    let core = core.inner().clone();
    crate::blocking(move || target_of(&crate::library::instance_dir(&core.layout()?, &slug)?)).await
}

#[tauri::command]
pub async fn catalog_plan(core: CoreState<'_>, target: Option<Target>, items: Vec<ItemRef>, slug: Option<String>) -> Res<Plan> {
    init(&core);
    if items.len() > 150 || items.iter().any(|i| !valid_key(&i.key) && !i.key.starts_with("mrv:")) {
        return Err("Слишком много позиций или неизвестный проект.".into());
    }
    let (target, present) = match &slug {
        Some(s) => {
            let c = core.inner().clone();
            let s = s.clone();
            crate::blocking(move || {
                let dir = crate::library::instance_dir(&c.layout()?, &s)?;
                Ok((target_of(&dir)?, present_in(&dir)))
            })
            .await?
        }
        None => (target.ok_or("Не указана версия и загрузчик.")?, HashSet::new()),
    };
    check_target(&target)?;
    Ok(plan(&core.accounts, &target, &items, &present).await)
}

#[tauri::command]
pub async fn catalog_build(core: CoreState<'_>, slug: String, items: Vec<ItemRef>) -> Res<String> {
    init(&core);
    let core = core.inner().clone();
    if items.is_empty() || items.len() > 300 || items.iter().any(|i| !valid_key(&i.key)) {
        return Err("Нечего ставить или неизвестный проект.".into());
    }
    if core.game.running_slug().as_deref() == Some(slug.as_str()) {
        return Err("Сначала закрой игру с этой сборкой.".into());
    }
    let dir = crate::library::instance_dir(&core.layout()?, &slug)?;
    let target = {
        let d = dir.clone();
        crate::blocking(move || target_of(&d)).await?
    };
    let job_id = format!("build-{}", util::time_ms());
    let cancel = Cancel::new();
    jobs().lock().unwrap_or_else(|e| e.into_inner()).insert(job_id.clone(), cancel.clone());
    let id = job_id.clone();
    tauri::async_runtime::spawn(async move {
        let emit_core = core.clone();
        let (jid, s) = (id.clone(), slug.clone());
        let mut last = Instant::now() - Duration::from_secs(1);
        let mut state = build(&dir, &items, &target, &core.accounts, &cancel, |p| {
            // Не чаще 5 раз в секунду (BRIDGE): промежуточные события прореживаем.
            if last.elapsed() >= Duration::from_millis(200) || p.done == p.total {
                last = Instant::now();
                let mut p = p.clone();
                p.job_id = jid.clone();
                p.slug = s.clone();
                emit_core.emit("vorda:catalog-build", p);
            }
        })
        .await;
        state.job_id = id.clone();
        state.slug = slug.clone();
        state.finished = true;
        let c = core.clone();
        let d = dir.clone();
        state.verify = crate::blocking(move || {
            let mc = crate::library::read_manifest(&d)?.get("minecraft").and_then(Value::as_str).unwrap_or_default().to_string();
            let (java, _) = crate::library::effective_java(&d, &c.prefs.get(), &mc);
            crate::library::verify_pack(&d, java)
        })
        .await
        .ok();
        jobs().lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
        core.emit("vorda:catalog-build", state);
        core.emit("vorda:library-changed", json!({"slug": slug}));
    });
    Ok(job_id)
}

/// 30.11: сборка друга «один в один», как в 1.x (replicate.rs): ровно jar хозяина по SHA-1 (Modrinth) и по отпечатку
/// CurseForge (через сайт). Ход — тем же событием `vorda:catalog-build`: окно установки и вход к другу ждут его так же.
#[tauri::command]
pub async fn pack_replicate(core: CoreState<'_>, slug: String, recipe: Value, prune: Option<bool>) -> Res<String> {
    init(&core);
    let core = core.inner().clone();
    let files = crate::replicate::files_of(&recipe);
    if files.is_empty() {
        return Err("В составе сборки друга нет модов.".into());
    }
    if core.game.running_slug().as_deref() == Some(slug.as_str()) {
        return Err("Сначала закрой игру с этой сборкой.".into());
    }
    let dir = crate::library::instance_dir(&core.layout()?, &slug)?;
    let job_id = format!("replicate-{}", util::time_ms());
    let cancel = Cancel::new();
    jobs().lock().unwrap_or_else(|e| e.into_inner()).insert(job_id.clone(), cancel.clone());
    let id = job_id.clone();
    tauri::async_runtime::spawn(async move {
        let emit_core = core.clone();
        let (jid, s) = (id.clone(), slug.clone());
        let last = Mutex::new(Instant::now() - Duration::from_secs(1));
        let progress: crate::replicate::Progress = Arc::new(move |done, total, label| {
            let mut l = last.lock().unwrap_or_else(|e| e.into_inner());
            if l.elapsed() >= Duration::from_millis(200) || done == total {
                *l = Instant::now();
                emit_core.emit("vorda:catalog-build", BuildProgress { job_id: jid.clone(), slug: s.clone(), done, total, current: (!label.is_empty()).then(|| label.to_string()), ..Default::default() });
            }
        });
        let outcome = crate::replicate::replicate_with(&dir, &files, prune.unwrap_or(false), &cancel, progress).await;
        let mut state = BuildProgress { job_id: id.clone(), slug: slug.clone(), done: files.len(), total: files.len(), finished: true, ..Default::default() };
        match outcome {
            Ok((placed, missing)) => {
                state.results = placed.into_iter().map(|n| BuildResult { key: n.clone(), title: n, ok: true, message: String::new(), replaced_by: None }).collect();
                state.results.extend(missing.into_iter().map(|n| BuildResult { key: n.clone(), title: n, ok: false, message: "Нет ни на Modrinth, ни на CurseForge".into(), replaced_by: None }));
            }
            Err(e) => state.error = Some(e),
        }
        let c = core.clone();
        let d = dir.clone();
        state.verify = crate::blocking(move || {
            let mc = crate::library::read_manifest(&d)?.get("minecraft").and_then(Value::as_str).unwrap_or_default().to_string();
            let (java, _) = crate::library::effective_java(&d, &c.prefs.get(), &mc);
            crate::library::verify_pack(&d, java)
        })
        .await
        .ok();
        jobs().lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
        core.emit("vorda:catalog-build", state);
        core.emit("vorda:library-changed", json!({"slug": slug}));
    });
    Ok(job_id)
}

#[tauri::command]
pub fn catalog_build_cancel(job_id: String) -> bool {
    match jobs().lock().unwrap_or_else(|e| e.into_inner()).get(&job_id) {
        Some(c) => {
            c.cancel();
            true
        }
        None => false,
    }
}

#[tauri::command]
pub async fn server_cores_list(core: CoreState<'_>, minecraft: Option<String>) -> Res<Vec<ServerCore>> {
    init(&core);
    Ok(server_cores(minecraft.as_deref()).await)
}

#[tauri::command]
pub async fn catalog_addons(core: CoreState<'_>, key: String, title: Option<String>, target: Target) -> Res<Addons> {
    init(&core);
    if !valid_key(&key) {
        return Err("Неизвестный проект.".into());
    }
    check_target(&target)?;
    if target.is_server() || target.loader() == "vanilla" || target.minecraft.is_empty() {
        return Ok(Addons { base: key, notice: Some("Аддоны к модам — только для сборки с загрузчиком.".into()), ..Addons::default() });
    }
    let title = util::clean_text(title.as_deref().unwrap_or(""), 80);
    Ok(addons(&key, &title, &target, &core.accounts).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Value {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("catalog").join(name);
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    }

    fn target(mc: &str, loader: &str) -> Target {
        Target { minecraft: mc.into(), loader: loader.into(), ..Target::default() }
    }

    fn hit(key: &str, source: &str, slug: &str, title: &str, authors: &[&str]) -> Hit {
        Hit {
            key: key.into(),
            title: title.into(),
            authors: authors.iter().map(|a| a.to_string()).collect(),
            downloads: 10,
            sources: vec![SourceRef { source: source.into(), id: key[3..].into(), slug: slug.into(), url: String::new(), downloads: 10 }],
            ..Hit::default()
        }
    }

    #[test]
    fn modrinth_search_is_parsed_with_loaders_split_from_categories() {
        let (hits, total) = parse_mr_search(&fixture("mr-search-mods.json"), Kind::Mod);
        assert!(total >= 5 && hits.len() == 5);
        let sodium = &hits[0];
        assert_eq!(sodium.key, "mr:AANobbMI");
        assert_eq!(sodium.authors, vec!["jellysquid3".to_string()]);
        assert!(sodium.loaders.contains(&"fabric".into()) && sodium.loaders.contains(&"neoforge".into()));
        assert!(sodium.categories.contains(&"optimization".into()) && !sodium.categories.contains(&"fabric".into()));
        assert!(sodium.game_versions.contains(&"1.20.1".into()));
        assert_eq!(sodium.sources[0].url, "https://modrinth.com/mod/sodium");
        assert!(sodium.icon.as_deref().unwrap().starts_with("https://cdn.modrinth.com/"));
    }

    #[test]
    fn plugins_from_modrinth_keep_platforms_and_link_to_plugin_page() {
        let (hits, _) = parse_mr_search(&fixture("mr-search-plugins.json"), Kind::Plugin);
        assert!(!hits.is_empty());
        let voice = hits.iter().find(|h| h.sources[0].slug == "simple-voice-chat").unwrap();
        assert_eq!(voice.kind, Kind::Plugin);
        assert!(voice.loaders.contains(&"paper".into()) && voice.loaders.contains(&"velocity".into()));
        assert!(voice.sources[0].url.starts_with("https://modrinth.com/plugin/"));
        // Тот же проект — мод для клиента и плагин для сервера: решает цель.
        let paper = target("1.21.1", "paper");
        assert_eq!(compat(Kind::Plugin, &voice.loaders, &voice.game_versions, &paper).unwrap().status, "ok");
        assert_eq!(compat(Kind::Mod, &voice.loaders, &voice.game_versions, &target("1.21.1", "fabric")).unwrap().status, "ok");
        // В обычный мир (VORDA Link) — его версия-мод.
        let as_mod = compat(Kind::Plugin, &voice.loaders, &voice.game_versions, &target("1.21.1", "fabric")).unwrap();
        assert_eq!(as_mod.status, "ok", "{}", as_mod.reason);
        let paper_only = vec!["paper".to_string(), "spigot".to_string()];
        let no = compat(Kind::Plugin, &paper_only, &voice.game_versions, &target("1.21.1", "fabric")).unwrap();
        assert!(no.status == "no" && no.reason.contains("версии-мода"), "{}", no.reason);
    }

    #[test]
    fn curseforge_raw_and_proxy_shapes_parse_the_same() {
        let (raw, total) = parse_cf_search(&fixture("cf-search-mods.json"), Kind::Mod);
        assert_eq!(total, 3);
        let jei = &raw[0];
        assert_eq!(jei.key, "cf:238222");
        assert_eq!(jei.authors, vec!["mezz".to_string()]);
        assert!(jei.loaders.contains(&"forge".into()) && jei.loaders.contains(&"fabric".into()) && jei.loaders.contains(&"neoforge".into()));
        assert!(jei.categories.contains(&"library".into()) && jei.categories.contains(&"utility".into()));
        assert_eq!(jei.source_url.as_deref(), Some("https://github.com/mezz/JustEnoughItems"));
        assert_eq!(jei.downloads, 412_345_678);
        let (proxy, _) = parse_cf_search(&fixture("cf-proxy-search.json"), Kind::Mod);
        let p = &proxy[0];
        assert_eq!((p.key.as_str(), p.title.as_str(), p.downloads), ("cf:238222", jei.title.as_str(), jei.downloads));
        assert!(p.loaders.contains(&"forge".into()) && p.game_versions.contains(&"1.20.1".into()));
        assert!(p.icon.as_deref().unwrap().starts_with("https://media.forgecdn.net/"));
    }

    #[test]
    fn curseforge_real_answers_parse() {
        // Настоящие ответы CurseForge Core API (20.11.2026, ключ владельца).
        let (mods, total) = parse_cf_search(&fixture("cf-real-search-mods.json"), Kind::Mod);
        assert!(total >= 4 && mods.len() == 4);
        let jei = mods.iter().find(|h| h.key == "cf:238222").unwrap();
        assert_eq!(jei.authors, vec!["mezz".to_string()]);
        assert_eq!(jei.source_url.as_deref(), Some("https://github.com/mezz/JustEnoughItems"));
        assert!(jei.loaders.contains(&"forge".into()) && jei.downloads > 1_000_000);
        assert!(jei.sources[0].url.starts_with("https://www.curseforge.com/minecraft/mc-mods/"));
        // Один проект на двух сайтах — одна карточка (JEI на Modrinth — тот же автор).
        let mr = hit("mr:u6dRKJwZ", "modrinth", "jei", "Just Enough Items", &["mezz"]);
        let merged = merge(vec![mr], mods.clone());
        assert_eq!(merged.iter().filter(|h| h.sources.len() == 2).count(), 1);
        assert_eq!(merged.len(), mods.len());
        let files = parse_cf_files(&fixture("cf-real-files-jei.json"), 238222);
        assert_eq!(files.len(), 4);
        assert!(files.iter().all(|f| f.loaders == vec!["forge".to_string()] && f.game_versions == vec!["1.20.1".to_string()] && f.sha1.is_some() && f.url.is_some()));
        let best = best_version(&files, Kind::Mod, &target("1.20.1", "forge")).unwrap();
        assert_eq!(best.id, files[0].id, "новейший релиз");
        let (plugins, _) = parse_cf_search(&fixture("cf-real-search-plugins.json"), Kind::Plugin);
        assert!(plugins.iter().all(|p| p.kind == Kind::Plugin && p.sources[0].url.contains("/bukkit-plugins/")));
    }

    #[test]
    fn versions_parse_dependencies_hashes_and_order() {
        let vs = parse_mr_versions(&fixture("mr-versions-create-fabric.json"));
        assert_eq!(vs.len(), 4);
        assert!(vs[0].dependencies.iter().any(|d| d.key == "mr:P7dR8mSH" && d.kind == "required"));
        assert!(vs[0].sha1.is_some() && vs[0].url.as_deref().unwrap().starts_with("https://cdn.modrinth.com/"));
        let files = parse_cf_files(&fixture("cf-files-jei.json"), 238222);
        assert_eq!(files[0].id, "6614392");
        assert_eq!(files[0].loaders, vec!["forge".to_string()]);
        assert_eq!(files[0].game_versions, vec!["1.20.1".to_string()]);
        let beta = &files[1];
        assert_eq!(beta.kind, "beta");
        assert!(beta.url.is_none(), "раздача запрещена — адреса нет");
        assert_eq!(beta.dependencies.iter().map(|d| (d.key.as_str(), d.kind.as_str())).collect::<Vec<_>>(), vec![("cf:306612", "required"), ("cf:394468", "incompatible"), ("cf:1", "optional")]);
    }

    #[test]
    fn best_version_respects_loader_minecraft_and_release() {
        let all = parse_mr_versions(&fixture("mr-versions-create-all.json"));
        let v = best_version(&all, Kind::Mod, &target("1.20.1", "forge")).unwrap();
        assert_eq!(v.number, "mc1.20.1-6.0.8");
        let v = best_version(&all, Kind::Mod, &target("1.21.1", "neoforge")).unwrap();
        assert_eq!(v.number, "6.0.10+mc1.21.1");
        // NeoForge 1.20.1 принимает Forge-моды.
        assert!(best_version(&all, Kind::Mod, &target("1.20.1", "neoforge")).is_some());
        assert!(best_version(&all, Kind::Mod, &target("1.20.1", "fabric")).is_none());
        assert!(best_version(&all, Kind::Mod, &target("1.19.2", "forge")).is_none());
        let cf = parse_cf_files(&fixture("cf-files-jei.json"), 238222);
        assert_eq!(best_version(&cf, Kind::Mod, &target("1.20.1", "forge")).unwrap().id, "6614392");
    }

    #[test]
    fn duplicates_merge_only_with_same_author_or_source() {
        let mut mr_jei = hit("mr:u6dRKJwZ", "modrinth", "jei", "Just Enough Items", &["mezz"]);
        mr_jei.icon = Some("https://cdn.modrinth.com/x.png".into());
        let (cf, _) = parse_cf_search(&fixture("cf-search-mods.json"), Kind::Mod);
        let mr_create = hit("mr:LNytGWDc", "modrinth", "create", "Create", &["simibubi"]);
        let other = hit("mr:waystonesA", "modrinth", "locked-mod", "Locked Mod", &["different-author"]);
        let merged = merge(vec![mr_jei, mr_create, other], cf);
        assert_eq!(merged.len(), 4, "{:?}", merged.iter().map(|h| &h.key).collect::<Vec<_>>());
        let jei = merged.iter().find(|h| h.key == "mr:u6dRKJwZ").unwrap();
        assert_eq!(jei.sources.len(), 2);
        assert_eq!(jei.downloads, 10 + 412_345_678);
        assert_eq!(jei.icon.as_deref(), Some("https://cdn.modrinth.com/x.png"));
        assert!(jei.loaders.contains(&"forge".into()));
        assert!(merged.iter().any(|h| h.key == "mr:LNytGWDc" && h.sources.len() == 2));
        // То же название, другой автор и нет общих исходников — разные проекты.
        assert!(merged.iter().any(|h| h.key == "cf:999001"));
        assert!(merged.iter().any(|h| h.key == "mr:waystonesA" && h.sources.len() == 1));
    }

    #[test]
    fn merge_by_source_url_and_cf_first_becomes_modrinth_card() {
        let mut cf = hit("cf:1", "curseforge", "sodium-fabric", "Sodium (Fabric)", &["CaffeineMC"]);
        cf.source_url = Some("https://github.com/CaffeineMC/sodium.git".into());
        let mut mr = hit("mr:AANobbMI", "modrinth", "sodium", "Sodium", &["jellysquid3"]);
        mr.source_url = Some("https://www.github.com/caffeinemc/sodium/".into());
        let merged = merge(vec![], vec![cf, mr]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].key, "mr:AANobbMI");
        assert_eq!(merged[0].sources.len(), 2);
        assert_eq!(norm_name("Sodium (Fabric)"), "sodium");
        assert_eq!(norm_name("Create"), "create");
        assert_eq!(norm_name("Fabric API"), "fabricapi");
    }

    #[test]
    fn compat_filters_by_minecraft_loader_and_connector() {
        let l = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let forge = target("1.20.1", "forge");
        assert_eq!(compat(Kind::Mod, &l(&["forge"]), &l(&["1.20.1"]), &forge).unwrap().status, "ok");
        let no = compat(Kind::Mod, &l(&["forge"]), &l(&["1.19.2", "1.20.4"]), &target("1.21.1", "forge")).unwrap();
        assert_eq!(no.status, "no");
        assert!(no.reason.contains("есть до 1.20.4"), "{}", no.reason);
        let bridge = compat(Kind::Mod, &l(&["fabric"]), &l(&["1.20.1"]), &forge).unwrap();
        assert_eq!((bridge.status.as_str(), bridge.needs.clone()), ("bridge", vec!["connector".to_string()]));
        let with = Target { connector: true, ..forge.clone() };
        assert!(compat(Kind::Mod, &l(&["fabric"]), &l(&["1.20.1"]), &with).unwrap().needs.is_empty());
        // Connector нет для Forge 1.19.2 — мод Fabric просто не подходит.
        assert_eq!(compat(Kind::Mod, &l(&["fabric"]), &l(&["1.19.2"]), &target("1.19.2", "forge")).unwrap().status, "no");
        assert_eq!(compat(Kind::Mod, &l(&["fabric"]), &l(&["1.20.1"]), &target("1.20.1", "quilt")).unwrap().status, "ok");
        assert_eq!(compat(Kind::Mod, &l(&["forge"]), &l(&["1.20.1"]), &target("1.20.1", "neoforge")).unwrap().status, "ok");
        assert_eq!(compat(Kind::Mod, &l(&["fabric"]), &l(&["1.20.1"]), &target("1.20.1", "vanilla")).unwrap().status, "no");
        assert_eq!(compat(Kind::Mod, &l(&["paper", "spigot"]), &l(&["1.20.1"]), &target("1.20.1", "fabric")).unwrap().status, "no");
        // Датапак-мод (Terralith): в модовой сборке — мод, в ванили — в мир.
        let terralith = l(&["datapack", "fabric", "forge", "neoforge", "quilt"]);
        assert_eq!(compat(Kind::Datapack, &terralith, &l(&["1.20.1"]), &forge).unwrap().status, "ok");
        assert_eq!(compat(Kind::Datapack, &terralith, &l(&["1.20.1"]), &target("1.20.1", "vanilla")).unwrap().status, "warning");
    }

    #[test]
    fn compat_for_shaders_resourcepacks_and_plugins() {
        let l = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let c = compat(Kind::Shader, &l(&["iris", "optifine"]), &[], &target("1.20.1", "fabric")).unwrap();
        assert_eq!((c.status.as_str(), c.needs.clone()), ("needs", vec!["iris".to_string()]));
        assert_eq!(compat(Kind::Shader, &l(&["iris"]), &[], &target("1.20.1", "forge")).unwrap().needs, vec!["oculus".to_string()]);
        assert_eq!(compat(Kind::Shader, &l(&["iris"]), &[], &target("1.12.2", "forge")).unwrap().status, "no");
        // OptiFine (03.12): где нет Iris/Oculus — шейдеры через него; включён — подходит сразу; Oculus — с подсказкой.
        let c = compat(Kind::Shader, &l(&["iris", "optifine"]), &[], &target("1.12.2", "forge")).unwrap();
        assert_eq!((c.status.as_str(), c.needs.clone()), ("needs", vec!["optifine".to_string()]));
        assert_eq!(compat(Kind::Shader, &l(&["optifine"]), &[], &target("1.20.1", "vanilla")).unwrap().needs, vec!["optifine".to_string()]);
        assert_eq!(compat(Kind::Shader, &l(&["optifine"]), &[], &Target { optifine: true, ..target("1.20.1", "forge") }).unwrap().status, "ok");
        assert!(compat(Kind::Shader, &l(&["iris"]), &[], &target("1.20.1", "forge")).unwrap().reason.contains("OptiFine"));
        assert_eq!(compat(Kind::Shader, &l(&["iris", "optifine"]), &[], &target("1.20.4", "neoforge")).unwrap().status, "no");
        assert_eq!(compat(Kind::Shader, &l(&["iris", "optifine"]), &[], &target("1.16.5", "fabric")).unwrap().needs, vec!["iris".to_string()]);
        assert_eq!(compat(Kind::Shader, &l(&["optifine"]), &[], &target("1.21.1", "neoforge")).unwrap().status, "warning");
        assert_eq!(compat(Kind::Resourcepack, &l(&["minecraft"]), &l(&["1.20.4"]), &target("1.21.1", "fabric")).unwrap().status, "warning");
        assert_eq!(compat(Kind::Resourcepack, &l(&["minecraft"]), &l(&["1.21.1"]), &target("1.21.1", "fabric")).unwrap().status, "ok");
        let paper = target("1.21.4", "paper");
        assert_eq!(compat(Kind::Plugin, &l(&["spigot"]), &l(&["1.21.4"]), &paper).unwrap().status, "ok");
        assert_eq!(compat(Kind::Plugin, &l(&["paper"]), &l(&["1.21.1"]), &paper).unwrap().status, "warning");
        assert_eq!(compat(Kind::Plugin, &l(&["paper"]), &l(&["1.20.1"]), &paper).unwrap().status, "no");
        assert_eq!(compat(Kind::Plugin, &l(&["paper"]), &l(&["1.21.4"]), &target("1.21.4", "folia")).unwrap().status, "no");
        assert_eq!(compat(Kind::Plugin, &l(&["velocity"]), &l(&["1.8"]), &target("", "velocity")).unwrap().status, "ok");
        assert_eq!(compat(Kind::Mod, &l(&["fabric"]), &l(&["1.21.4"]), &paper).unwrap().status, "no");
        assert!(compat(Kind::Modpack, &l(&["fabric"]), &l(&["1.21.4"]), &paper).is_none());
    }

    #[test]
    fn search_requests_carry_target_filters() {
        let q = Query { kind: Kind::Mod, target: Some(target("1.20.1", "quilt")), text: Some("sodium".into()), ..Query::default() };
        let f = mr_facets(&q).to_string();
        assert_eq!(f, r#"[["project_type:mod"],["categories:quilt","categories:fabric"],["versions:1.20.1"]]"#);
        let url = mr_search_url(&q);
        assert!(url.contains("index=relevance") && url.contains("query=sodium") && url.contains("limit=20"));
        let q = Query { kind: Kind::Mod, target: Some(target("1.20.1", "forge")), show_bridge: true, category: Some("optimization".into()), ..Query::default() };
        assert_eq!(mr_facets(&q).to_string(), r#"[["project_type:mod"],["categories:forge","categories:fabric","categories:quilt"],["versions:1.20.1"],["categories:optimization"]]"#);
        let cf = cf_search_path(&q).unwrap();
        assert!(cf.contains("classId=6") && cf.contains("gameVersion=1.20.1") && cf.contains("modLoaderType=1") && cf.contains("categoryId=6814") && cf.contains("sortField=6"));
        let q = Query { kind: Kind::Plugin, target: Some(target("1.21.1", "purpur")), ..Query::default() };
        assert_eq!(mr_facets(&q).to_string(), r#"[["project_type:plugin"],["categories:purpur","categories:paper","categories:spigot","categories:bukkit"],["versions:1.21.1"]]"#);
        assert!(cf_proxy_route(&q).unwrap().starts_with("cf/search?kind=plugin&sort=downloads&page=0&version=1.21.1"));
        assert!(crate::account::route_allowed("GET", &cf_proxy_route(&q).unwrap()));
        // Плагины для мира с друзьями: 100 за раз, без фасета загрузчика, CurseForge не спрашиваем.
        let q = Query { kind: Kind::Plugin, target: Some(target("1.21.1", "fabric")), ..Query::default() };
        assert_eq!(mr_facets(&q).to_string(), r#"[["project_type:plugin"],["versions:1.21.1"]]"#);
        assert!(mr_search_url(&q).contains("limit=100") && cf_search_path(&q).is_none() && cf_proxy_route(&q).is_none());
        let dp = Query { kind: Kind::Datapack, ..Query::default() };
        assert!(cf_proxy_route(&dp).is_none() && cf_search_path(&dp).unwrap().contains("classId=6945"));
        // Тема, которой нет у CurseForge, — CurseForge не спрашиваем.
        let q = Query { kind: Kind::Mod, category: Some("transportation".into()), ..Query::default() };
        assert!(cf_search_path(&q).is_none());
        let q = Query { kind: Kind::Mod, text: Some("мод & <script>".into()), ..Query::default() };
        assert!(crate::account::route_allowed("GET", &cf_proxy_route(&q).unwrap()));
    }

    #[test]
    fn target_filter_hides_unfit_and_bridge_unless_asked() {
        let mut fab = hit("mr:a", "modrinth", "a", "A", &["x"]);
        fab.loaders = vec!["fabric".into()];
        fab.game_versions = vec!["1.20.1".into()];
        let mut frg = hit("mr:b", "modrinth", "b", "B", &["x"]);
        frg.loaders = vec!["forge".into()];
        frg.game_versions = vec!["1.20.1".into()];
        let mut old = frg.clone();
        old.key = "mr:c".into();
        old.game_versions = vec!["1.16.5".into()];
        let q = Query { target: Some(target("1.20.1", "forge")), ..Query::default() };
        let out = apply_target(vec![fab.clone(), frg.clone(), old.clone()], &q);
        assert_eq!(out.iter().map(|h| h.key.as_str()).collect::<Vec<_>>(), vec!["mr:b"]);
        let q = Query { target: Some(target("1.20.1", "forge")), show_bridge: true, only_compatible: Some(false), ..Query::default() };
        let out = apply_target(vec![fab, frg, old], &q);
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].compat.as_ref().unwrap().status, "bridge");
        assert_eq!(out[2].compat.as_ref().unwrap().status, "no");
    }

    #[test]
    fn unique_by_keeps_first_and_order() {
        let mut v = vec![("a", 1), ("b", 2), ("a", 3), ("c", 4), ("b", 5)];
        unique_by(&mut v, |x| x.0);
        assert_eq!(v, vec![("a", 1), ("b", 2), ("c", 4)]);
    }

    #[test]
    fn notes_keys_and_answer() {
        let mut h = hit("cf:238222", "curseforge", "jei", "JEI", &["mezz"]);
        assert_eq!(note_key(&h).as_deref(), Some("curseforge:238222"));
        h.sources.insert(0, SourceRef { source: "modrinth".into(), id: "u6dRKJwZ".into(), ..SourceRef::default() });
        assert_eq!(note_key(&h).as_deref(), Some("modrinth:u6dRKJwZ"), "Modrinth главнее");
        h.sources[0].id = "bad id!".into();
        assert!(note_key(&h).is_none());
        let v = json!({"items": [
            {"key": "modrinth:AANobbMI", "ru": "  Ускоряет\nрендер — больше FPS  ", "kind": "mod", "parent": ""},
            {"key": "curseforge:1", "ru": "", "kind": "mod"},
            {"key": "curseforge:2"}
        ]});
        let m = parse_notes(&v);
        assert_eq!(m.len(), 1);
        assert_eq!(m["modrinth:AANobbMI"], "Ускоряет рендер — больше FPS");
    }

    #[test]
    fn rate_window_waits_after_cap() {
        let mut w = VecDeque::new();
        let start = Instant::now();
        for _ in 0..3 {
            assert!(window_wait(&mut w, start, 3).is_none());
        }
        let wait = window_wait(&mut w, start + Duration::from_secs(10), 3).unwrap();
        assert!(wait > Duration::from_secs(49) && wait < Duration::from_secs(51));
        assert!(window_wait(&mut w, start + Duration::from_secs(61), 3).is_none());
    }

    #[test]
    fn plain_text_strips_markup() {
        let md = "# Sodium\n\n**Fast** rendering. ![logo](https://x/y.png)\n\nSee [the wiki](https://w) <b>now</b>&amp;more\n\n\n\n---\nEnd";
        assert_eq!(plain_text(md, 500), "Sodium\n\nFast rendering.\n\nSee the wiki now&more\n\nEnd");
        // Картинка-ссылка (значок Discord) и HTML-абзацы: без мусора «[](…)».
        let nested = "All copycats.\n\n[![discord](https://img/d.svg)](https://discord.gg/x)\n<p align=\"center\">Hi <img src=\"a.png\"> there</p>";
        assert_eq!(plain_text(nested, 500), "All copycats.\n\nHi  there");
        assert_eq!(license_name(Some("LicenseRef-All-Rights-Reserved"), Some("")), Some("Все права у автора".into()));
        assert_eq!(license_name(Some("MIT"), Some("MIT License")), Some("MIT License".into()));
        assert!(plain_text(&"a".repeat(50), 10).ends_with('…'));
    }

    #[test]
    fn conflicts_follow_boost_families() {
        // Таблица конструктора и семейства бустера — одно правило: второй движок рендера или дубль оптимизатора — конфликт
        for (a, b) in [("sodium", "embeddium"), ("Magnesium", "Embeddium"), ("celeritas", "sodium"), ("VulkanMod", "Sodium"), ("Canary", "Lithium"), ("ImmediatelyFast", "Exordium"), ("optifine", "iris")] {
            assert!(known_conflict(a, b), "{a} + {b}");
        }
        for (a, b) in [("sodium", "sodium"), ("ferrite-core", "ferritecore"), ("sodium", "lithium"), ("create", "jei"), ("dynamic-fps", "dynamic_fps")] {
            assert!(!known_conflict(a, b), "{a} + {b}");
        }
    }

    #[test]
    fn plain_text_decodes_numeric_entities() {
        // Create на Modrinth: «Our Patrons … &#183; …» и `&nbsp;` строками — в лаунчере были видны как есть.
        let md = "&nbsp;\n\nKyrinon &#183; niraami &#xB7; Pongo&mdash;ok\n\nfish &chips; &#0; & x;";
        assert_eq!(plain_text(md, 500), "Kyrinon · niraami · Pongo—ok\n\nfish &chips; &#0; & x;");
    }

    #[test]
    fn server_core_versions_from_real_answers() {
        let paper = parse_fill_versions(&fixture("paper-project.json"));
        assert_eq!(paper.first().map(String::as_str), Some("26.3"));
        assert!(paper.contains(&"1.21.1".into()) && paper.contains(&"1.20.1".into()));
        assert!(!paper.iter().any(|v| v.contains("rc") || v.contains("pre")));
        let purpur = parse_purpur_versions(&fixture("purpur.json"));
        assert_eq!(purpur.first().map(String::as_str), Some("26.3"));
        assert_eq!(purpur.last().map(String::as_str), Some("1.14.1"));
        assert_eq!(plugin_platforms("folia"), &["folia"]);
        assert_eq!(shader_mod("neoforge", "1.21.1"), Some("iris"));
        assert_eq!(shader_mod("forge", "1.20.1"), Some("oculus"));
        assert_eq!(shader_mod("forge", "1.12.2"), None);
        assert_eq!(shader_mod("fabric", "26.1.2"), Some("iris"));
    }

    #[test]
    fn sets_follow_the_loader_and_use_packs_recipe() {
        let fabric = sets_for(&target("1.20.1", "fabric"));
        let ids: Vec<&str> = fabric.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["optimization", "create", "magic", "adventure", "qol", "shaders"]);
        let opt = &fabric[0].items;
        assert!(opt.iter().any(|i| i.key == "mr:sodium") && !opt.iter().any(|i| i.key == "mr:embeddium"));
        assert!(fabric[1].items.iter().any(|i| i.key == "mr:create-fabric"));
        let forge = sets_for(&target("1.20.1", "forge"));
        assert!(forge[0].items.iter().any(|i| i.key == "mr:embeddium") && !forge[0].items.iter().any(|i| i.key == "mr:sodium"));
        assert!(forge[1].items.iter().any(|i| i.key == "mr:create"));
        assert!(!forge.iter().find(|s| s.id == "shaders").unwrap().items.iter().any(|i| i.key == "mr:sodium"));
        assert!(sets_for(&target("1.21.1", "paper")).is_empty());
        // Шейдеры на Forge 1.12.2 — через OptiFine (03.12); на NeoForge 1.20.4 их нет совсем.
        assert!(sets_for(&target("1.12.2", "forge")).iter().find(|s| s.id == "shaders").unwrap().text.contains("OptiFine"));
        assert!(sets_for(&target("1.20.4", "neoforge")).iter().all(|s| s.id != "shaders"));
    }

    // ---------- План на подставных метаданных ----------

    struct Fake {
        versions: HashMap<String, Vec<Version>>,
        names: HashMap<String, (String, String)>,
    }

    fn ver(project: &str, loaders: &[&str], mc: &[&str], deps: &[(&str, &str)]) -> Version {
        Version {
            id: format!("v-{project}"),
            project: project.into(),
            number: "1.0".into(),
            kind: "release".into(),
            loaders: loaders.iter().map(|s| s.to_string()).collect(),
            game_versions: mc.iter().map(|s| s.to_string()).collect(),
            file_name: Some(format!("{}.jar", &project[3..])),
            size: 1000,
            url: Some("https://cdn.modrinth.com/x".into()),
            sha1: Some("0".repeat(40)),
            dependencies: deps.iter().map(|(k, t)| Dep { key: k.to_string(), kind: t.to_string() }).collect(),
            ..Version::default()
        }
    }

    impl Meta for Fake {
        async fn versions(&self, key: &str, _kind: Kind, _target: &Target) -> Result<Vec<Version>, String> {
            Ok(self.versions.get(key).cloned().unwrap_or_default())
        }
        async fn version_project(&self, _v: &str) -> Option<String> {
            None
        }
        async fn names(&self, keys: &[String]) -> HashMap<String, (String, String)> {
            keys.iter().filter_map(|k| self.names.get(k).map(|n| (k.clone(), n.clone()))).collect()
        }
        async fn icons(&self, keys: &[String]) -> HashMap<String, String> {
            keys.iter().filter_map(|k| self.names.get(k).map(|n| (k.clone(), format!("https://cdn.modrinth.com/data/{}/icon.png", n.1)))).collect()
        }
    }

    fn fake() -> Fake {
        let mut versions = HashMap::new();
        let mut names = HashMap::new();
        let mut add = |key: &str, slug: &str, title: &str, v: Vec<Version>| {
            names.insert(key.to_string(), (title.to_string(), slug.to_string()));
            names.insert(format!("mr:{slug}"), (title.to_string(), slug.to_string()));
            versions.insert(key.to_string(), v.clone());
            versions.insert(format!("mr:{slug}"), v);
        };
        add("mr:CREATE", "create-fabric", "Create Fabric", vec![ver("mr:CREATE", &["fabric"], &["1.20.1"], &[("mr:FAPI", "required")])]);
        add("mr:FAPI", "fabric-api", "Fabric API", vec![ver("mr:FAPI", &["fabric"], &["1.20.1"], &[])]);
        add("mr:SODIUM", "sodium", "Sodium", vec![ver("mr:SODIUM", &["fabric"], &["1.20.1"], &[])]);
        add("mr:EMB", "embeddium", "Embeddium", vec![ver("mr:EMB", &["fabric", "forge"], &["1.20.1"], &[])]);
        add("mr:OLD", "oldmod", "Old Mod", vec![ver("mr:OLD", &["fabric"], &["1.16.5"], &[])]);
        add("mr:NEEDY", "needy", "Needy", vec![ver("mr:NEEDY", &["fabric"], &["1.20.1"], &[("mr:OLD", "required")])]);
        add("mr:HATER", "hater", "Hater", vec![ver("mr:HATER", &["fabric"], &["1.20.1"], &[("mr:FAPI", "incompatible")])]);
        add("mr:IRIS", "iris", "Iris", vec![ver("mr:IRIS", &["fabric"], &["1.20.1"], &[("mr:SODIUM", "required")])]);
        add("mr:COMP", "complementary-reimagined", "Complementary", vec![Version { file_name: Some("comp.zip".into()), ..ver("mr:COMP", &["iris", "optifine"], &["1.20.1"], &[]) }]);
        add("mr:RP", "faithful", "Faithful", vec![Version { file_name: Some("rp.zip".into()), ..ver("mr:RP", &["minecraft"], &["1.20.4"], &[]) }]);
        add("mr:TERRA", "terralith", "Terralith", vec![ver("mr:TERRA", &["datapack"], &["1.20.1"], &[])]);
        add("mr:LUCK", "luckperms", "LuckPerms", vec![ver("mr:LUCK", &["fabric"], &["1.20.1"], &[])]);
        Fake { versions, names }
    }

    fn items(list: &[(&str, Kind)]) -> Vec<ItemRef> {
        list.iter().map(|(k, kind)| ItemRef { key: k.to_string(), kind: *kind, title: None, sha1: None }).collect()
    }

    fn run<F: std::future::Future>(f: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(f)
    }

    #[test]
    fn plan_adds_dependencies_once_and_marks_unfit() {
        let fabric = target("1.20.1", "fabric");
        let p = run(plan_with(&fake(), &fabric, &items(&[("mr:create-fabric", Kind::Mod), ("mr:sodium", Kind::Mod), ("mr:oldmod", Kind::Mod), ("mr:fabric-api", Kind::Mod)]), &HashSet::new()));
        let status: Vec<(&str, &str)> = p.items.iter().map(|i| (i.title.as_str(), i.status.as_str())).collect();
        assert_eq!(status, vec![("Create Fabric", "ok"), ("Sodium", "ok"), ("Old Mod", "no"), ("Fabric API", "ok")]);
        // Fabric API — и в корзине, и зависимость Create: одна позиция, не «добавим сами».
        assert!(p.added.is_empty(), "{:?}", p.added);
        assert!(p.items[2].reason.contains("есть до 1.16.5"), "{}", p.items[2].reason);
        assert!(!p.ok);
        assert_eq!(p.install.iter().map(|i| i.key.as_str()).collect::<Vec<_>>(), vec!["mr:CREATE", "mr:SODIUM", "mr:FAPI"]);
        let p = run(plan_with(&fake(), &fabric, &items(&[("mr:create-fabric", Kind::Mod)]), &HashSet::new()));
        assert_eq!(p.added.len(), 1);
        assert_eq!(p.added[0].status, "dependency");
        assert_eq!(p.added[0].required_by, vec!["Create Fabric".to_string()]);
        assert!(p.ok && p.message.contains("1 нужный мод"), "{}", p.message);
        assert_eq!(plural(10, "зависимость", "зависимости", "зависимостей"), "10 зависимостей");
        assert_eq!(plural(22, "зависимость", "зависимости", "зависимостей"), "22 зависимости");
        assert_eq!(plural(11, "мод", "мода", "модов"), "11 модов");
    }

    #[test]
    fn plan_items_carry_icons_and_many_mods_are_planned_in_waves() {
        // 28.11: у модов из списка VORDA AI не было иконок; версии качаются волнами — результат тот же, что по одному
        let fabric = target("1.20.1", "fabric");
        let p = run(plan_with(&fake(), &fabric, &items(&[("mr:create-fabric", Kind::Mod), ("mr:sodium", Kind::Mod)]), &HashSet::new()));
        assert_eq!(p.items[0].icon.as_deref(), Some("https://cdn.modrinth.com/data/create-fabric/icon.png"));
        assert_eq!(p.added[0].icon.as_deref(), Some("https://cdn.modrinth.com/data/fabric-api/icon.png"));
        let all = [("mr:create-fabric", Kind::Mod), ("mr:sodium", Kind::Mod), ("mr:needy", Kind::Mod), ("mr:embeddium", Kind::Mod), ("mr:iris", Kind::Mod), ("mr:luckperms", Kind::Mod), ("mr:terralith", Kind::Datapack)];
        let unknown: Vec<String> = (0..113).map(|i| format!("mr:unknown{i}")).collect();
        let mut many: Vec<(&str, Kind)> = all.to_vec();
        many.extend(unknown.iter().map(|k| (k.as_str(), Kind::Mod)));
        let p = run(plan_with(&fake(), &fabric, &items(&many), &HashSet::new()));
        assert_eq!(p.items.len(), 120);
        let by = |slug: &str| p.items.iter().find(|i| i.slug == slug).map(|i| i.status.clone()).unwrap_or_default();
        assert_eq!((by("create-fabric"), by("sodium"), by("needy"), by("luckperms")), ("ok".into(), "ok".into(), "no".into(), "ok".into()));
        assert!(p.items.iter().filter(|i| i.key.starts_with("mr:unknown")).all(|i| i.status == "no"));
        assert_eq!(p.install.iter().filter(|i| i.key == "mr:FAPI").count(), 1, "зависимость — одна установка");
    }

    #[test]
    fn unfit_mod_gets_an_equal_replacement() {
        // JEI есть только под Forge, на Fabric 1.20.1 — нет; EMI делает то же и встаёт (владелец 27.11)
        let mut f = fake();
        let mut add = |key: &str, slug: &str, title: &str, v: Vec<Version>| {
            f.names.insert(key.to_string(), (title.to_string(), slug.to_string()));
            f.names.insert(format!("mr:{slug}"), (title.to_string(), slug.to_string()));
            f.versions.insert(key.to_string(), v.clone());
            f.versions.insert(format!("mr:{slug}"), v);
        };
        add("mr:JEI", "jei", "Just Enough Items", vec![ver("mr:JEI", &["forge"], &["1.20.1"], &[])]);
        add("mr:EMIX", "emi", "EMI", vec![ver("mr:EMIX", &["fabric"], &["1.20.1"], &[])]);
        // Аналог ищется по закреплённому id проекта (G28-3), а не по слагу.
        f.versions.insert("mr:fRiHVvU7".to_string(), vec![ver("mr:EMIX", &["fabric"], &["1.20.1"], &[])]);
        let fabric = target("1.20.1", "fabric");
        let p = run(plan_with(&f, &fabric, &items(&[("mr:jei", Kind::Mod)]), &HashSet::new()));
        assert_eq!(p.items[0].status, "no");
        assert_eq!(p.items[0].alternative, Some(Alternative { key: "mr:EMIX".into(), title: "EMI".into(), version: Some("1.0".into()) }));
        // аналог уже в корзине — замена не нужна, так и сказано
        let p = run(plan_with(&f, &fabric, &items(&[("mr:jei", Kind::Mod), ("mr:emi", Kind::Mod)]), &HashSet::new()));
        assert!(p.items[0].alternative.is_none());
        assert!(p.items[0].reason.contains("то же делает EMI"), "{}", p.items[0].reason);
        // у мода без аналога замены нет
        let p = run(plan_with(&f, &fabric, &items(&[("mr:oldmod", Kind::Mod)]), &HashSet::new()));
        assert!(p.items[0].alternative.is_none());
        assert_eq!(alternatives_of("jei"), vec![("emi", "EMI"), ("rei", "Roughly Enough Items")]);
        assert_eq!(alternatives_of("JourneyMap").len(), 2, "JourneyMap — аналог и мини-карты, и карты мира");
        assert!(alternatives_of("controlling").is_empty());
        // G28-3: у каждого аналога — закреплённый id Modrinth (8 знаков base62), ставим только по нему.
        for row in ALTERNATIVES {
            for (slug, _) in row.iter() {
                let id = alternative_id(slug).unwrap_or_else(|| panic!("нет id для {slug}"));
                assert!(id.len() == 8 && id.bytes().all(|b| b.is_ascii_alphanumeric()), "{slug}: {id}");
            }
        }
        assert_eq!(alternative_id("fps-reducer"), Some("iZ10HXDj"));
        assert_eq!(alternative_id("fpsreducer"), None, "свободный слаг не ставится");
        assert_eq!(short_reason("Сборка не изменена: Fabric API требует Java >=25, а в сборке 21. JEI требует …"), "Fabric API требует Java >=25, а в сборке 21");
    }

    #[test]
    fn plan_conflicts_missing_deps_and_present_mods() {
        let fabric = target("1.20.1", "fabric");
        let p = run(plan_with(&fake(), &fabric, &items(&[("mr:sodium", Kind::Mod), ("mr:embeddium", Kind::Mod), ("mr:needy", Kind::Mod), ("mr:hater", Kind::Mod), ("mr:create-fabric", Kind::Mod)]), &HashSet::new()));
        let by = |t: &str| p.items.iter().find(|i| i.title == t).unwrap();
        assert_eq!(by("Embeddium").status, "no");
        assert!(by("Embeddium").reason.contains("Sodium"));
        assert_eq!(by("Needy").status, "no");
        assert!(by("Needy").reason.contains("Old Mod"));
        // Hater несовместим с Fabric API (зависимость Create, добавлена позже) — по метаданным автора.
        let hater_or_api = by("Hater").status == "no" || p.added.iter().all(|a| a.title != "Fabric API");
        assert!(hater_or_api, "{p:?}");
        // Уже стоит в сборке — пропускаем, а не ставим второй раз.
        let present = HashSet::from(["sodium".to_string()]);
        let p = run(plan_with(&fake(), &fabric, &items(&[("mr:sodium", Kind::Mod)]), &present));
        assert_eq!(p.items[0].status, "present");
        assert!(p.install.is_empty() && p.ok);
        // OptiFine в сборке — Sodium в корзине конфликтует.
        let p = run(plan_with(&fake(), &fabric, &items(&[("mr:sodium", Kind::Mod)]), &HashSet::from(["optifine".to_string()])));
        assert_eq!(p.items[0].status, "no");
    }

    #[test]
    fn plan_shaders_get_iris_and_plugins_stay_out_of_client() {
        let fabric = target("1.20.1", "fabric");
        let p = run(plan_with(&fake(), &fabric, &items(&[("mr:complementary-reimagined", Kind::Shader), ("mr:faithful", Kind::Resourcepack), ("mr:terralith", Kind::Datapack), ("mr:anything", Kind::Plugin)]), &HashSet::new()));
        let added: Vec<&str> = p.added.iter().map(|a| a.title.as_str()).collect();
        assert_eq!(added, vec!["Iris", "Sodium"]);
        assert_eq!(p.items[0].status, "ok");
        assert_eq!(p.items[1].status, "warning");
        assert!(p.items[1].install);
        assert_eq!(p.items[2].status, "warning");
        assert!(!p.items[2].install, "датапак без мод-версии — в мир, не в сборку");
        assert_eq!(p.items[3].status, "no");
        assert!(p.items[3].reason.contains("версии-мода под Fabric 1.20.1 нет"), "{}", p.items[3].reason);
        // Плагин с версией-модом (LuckPerms) — ставится в сборку как мод.
        let lp = run(plan_with(&fake(), &fabric, &items(&[("mr:luckperms", Kind::Plugin)]), &HashSet::new()));
        assert_eq!((lp.items[0].status.as_str(), lp.items[0].kind), ("ok", Kind::Mod));
        assert_eq!(lp.install, vec![ItemRef { key: "mr:LUCK".into(), kind: Kind::Mod, title: Some("LuckPerms".into()), sha1: None }]);
        // Сначала моды (Iris, Sodium), потом шейдер и ресурспак.
        let order: Vec<&str> = p.install.iter().map(|i| i.key.as_str()).collect();
        assert_eq!(order, vec!["mr:IRIS", "mr:SODIUM", "mr:COMP", "mr:RP"]);
        // Шейдер убрали из корзины — Iris больше не нужен (его и не добавляем).
        // Forge 1.12.2: Oculus нет — шейдер через OptiFine (03.12): в плане строкой «добавим сами», в установке — только шейдер.
        let p = run(plan_with(&fake(), &target("1.12.2", "forge"), &items(&[("mr:complementary-reimagined", Kind::Shader)]), &HashSet::new()));
        assert_eq!(p.items[0].status, "ok");
        assert_eq!(p.added.iter().map(|a| a.title.as_str()).collect::<Vec<_>>(), vec!["OptiFine"]);
        assert_eq!(p.install.iter().map(|i| i.key.as_str()).collect::<Vec<_>>(), vec!["mr:COMP"]);
        // OptiFine уже включён в Forge 1.20.1 — Oculus не добавляем (они конфликтуют).
        let with_of = Target { optifine: true, ..target("1.20.1", "forge") };
        let p = run(plan_with(&fake(), &with_of, &items(&[("mr:complementary-reimagined", Kind::Shader)]), &HashSet::new()));
        assert!(p.added.is_empty() && p.items[0].status == "ok", "{:?}", p.added);
        // NeoForge 1.20.4: ни Iris, ни Oculus, ни OptiFine — шейдеры не встанут.
        let p = run(plan_with(&fake(), &target("1.20.4", "neoforge"), &items(&[("mr:complementary-reimagined", Kind::Shader)]), &HashSet::new()));
        assert_eq!(p.items[0].status, "no");
        assert!(p.added.is_empty());
    }

    /// Живой поиск по Modrinth + CurseForge с ключом владельца: `cargo test live_curseforge -- --ignored`.
    #[test]
    #[ignore]
    fn live_curseforge_search_merges_with_modrinth() {
        assert!(dev_key().is_some(), r"нет ключа CurseForge (%USERPROFILE%\vorda-cf-key.txt)");
        let accounts = Accounts::new(std::env::temp_dir().join("vorda-catalog-live"));
        assert!(matches!(cf_mode(&accounts), CfMode::Direct(_)));
        let q = Query { kind: Kind::Mod, text: Some("jei".into()), target: Some(target("1.20.1", "forge")), ..Query::default() };
        let page = run(search(&q, &accounts));
        println!("modrinth={:?} curseforge={:?} items={}", page.sources.modrinth, page.sources.curseforge, page.items.len());
        for h in page.items.iter().take(8) {
            println!("  {} [{}] {:?}", h.title, h.sources.iter().map(|s| s.source.as_str()).collect::<Vec<_>>().join("+"), h.compat.as_ref().map(|c| &c.status));
        }
        assert_eq!(page.sources.curseforge.state, "ok", "{:?}", page.sources.curseforge.message);
        assert!(page.items.iter().any(|h| h.sources.len() == 2), "JEI должен слиться в одну карточку");
        let plugins = run(search(&Query { kind: Kind::Plugin, target: Some(target("1.21.1", "paper")), ..Query::default() }, &accounts));
        assert_eq!(plugins.sources.curseforge.state, "ok");
        assert!(!plugins.items.is_empty());
        // Плагины в обычный мир (VORDA Link): только с версией-модом под сборку.
        let world = run(search(&Query { kind: Kind::Plugin, target: Some(target("1.21.1", "fabric")), ..Query::default() }, &accounts));
        println!("плагины с версией-модом для Fabric 1.21.1: {}", world.items.iter().take(12).map(|h| h.title.as_str()).collect::<Vec<_>>().join(", "));
        assert!(world.items.len() >= 10 && world.items.iter().all(|h| h.compat.as_ref().is_some_and(|c| c.status == "ok")));
        let lp = run(plan(&accounts, &target("1.21.1", "fabric"), &[ItemRef { key: "mr:luckperms".into(), kind: Kind::Plugin, title: None, sha1: None }], &HashSet::new()));
        println!("LuckPerms → {} / {}", lp.items[0].status, lp.message);
        assert!(lp.ok && lp.install.iter().all(|i| i.kind == Kind::Mod));
        let packs = run(search(&Query { kind: Kind::Datapack, ..Query::default() }, &accounts));
        assert_eq!(packs.sources.curseforge.state, "ok", "датапаки CurseForge (класс 6945) — напрямую");
    }

    /// Живая проверка наборов на Modrinth (сеть): `cargo test live_sets -- --ignored`.
    #[test]
    #[ignore]
    fn live_sets_fit_common_targets() {
        for (mc, loader) in [("1.20.1", "fabric"), ("1.20.1", "forge"), ("1.21.1", "neoforge"), ("1.21.1", "fabric")] {
            let t = target(mc, loader);
            let accounts = Accounts::new(std::env::temp_dir().join("vorda-catalog-live"));
            let sets = run(sets(&t, &accounts));
            for s in &sets {
                println!("{mc} {loader} {}: подходит {} (+{}), {}", s.id, s.fits, s.deps, s.note.clone().unwrap_or_default());
            }
            let live = Live { accounts: &accounts, mode: CfMode::Off(String::new()) };
            for s in &sets {
                let p = run(plan_with(&live, &t, &s.items, &HashSet::new()));
                println!("  {} → {} (+{} зависимостей)", s.id, p.message, p.added.len());
                for i in p.items.iter().filter(|i| i.status == "no") {
                    println!("    не подходит: {} — {}", i.title, i.reason);
                }
                // Оптимизация и удобства обязаны собираться целиком на основных целях.
                if s.id == "optimization" || s.id == "qol" {
                    assert!(p.ok, "{mc} {loader} {}: {}", s.id, p.message);
                }
            }
        }
    }

    // ---------- Аддоны к моду (L23) ----------

    fn addon_fake() -> Fake {
        let mut versions = HashMap::new();
        let mut put_v = |key: &str, v: Vec<Version>| {
            versions.insert(key.to_string(), v);
        };
        // Базовый мод в корзине лежит по slug, зависимости аддонов ссылаются на id
        put_v("mr:create-fabric", vec![ver("mr:CREATE", &["fabric"], &["1.20.1"], &[])]);
        put_v("mr:RAILS", vec![ver("mr:RAILS", &["fabric"], &["1.20.1"], &[("mr:CREATE", "required"), ("mr:FAPI", "required")])]);
        put_v("mr:JEI", vec![ver("mr:JEI", &["fabric"], &["1.20.1"], &[])]);
        put_v("mr:SOFT", vec![ver("mr:SOFT", &["fabric"], &["1.20.1"], &[("mr:CREATE", "optional")])]);
        put_v("mr:OLDADD", vec![ver("mr:OLDADD", &["fabric"], &["1.18.2"], &[("mr:CREATE", "required")])]);
        put_v("mr:FORGEADD", vec![ver("mr:FORGEADD", &["forge"], &["1.20.1"], &[("mr:CREATE", "required")])]);
        // Курируемые: CurseForge-аддон под 1.20.1 Fabric есть, второй — только 1.12.2
        put_v("cf:111", vec![ver("cf:111", &["fabric"], &["1.20.1"], &[])]);
        put_v("cf:222", vec![ver("cf:222", &["forge"], &["1.12.2"], &[])]);
        Fake { versions, names: HashMap::new() }
    }

    fn mod_hit(key: &str, title: &str, downloads: u64) -> Hit {
        Hit { kind: Kind::Mod, downloads, ..hit(key, "modrinth", &key[3..].to_lowercase(), title, &["a"]) }
    }

    #[test]
    fn addons_only_with_required_dependency_and_fitting_version() {
        let cands = vec![
            mod_hit("mr:CREATE", "Create Fabric", 999),
            mod_hit("mr:RAILS", "Steam 'n' Rails", 50),
            mod_hit("mr:JEI", "JEI", 900),
            mod_hit("mr:SOFT", "Soft Addon", 80),
            mod_hit("mr:OLDADD", "Old Addon", 70),
            mod_hit("mr:FORGEADD", "Forge Addon", 60),
        ];
        let a = run(addons_with(&addon_fake(), "mr:create-fabric", &[], &target("1.20.1", "fabric"), cands, Vec::new()));
        assert_eq!(a.items.iter().map(|x| x.key.as_str()).collect::<Vec<_>>(), vec!["mr:RAILS"], "сам мод, без зависимости, optional, чужая версия и чужой загрузчик — мимо");
        assert_eq!(a.items[0].version.as_deref(), Some("1.0"));
        assert_eq!(a.checked, 5);
    }

    #[test]
    fn curated_addons_first_and_only_with_version_for_target() {
        let curated = vec![CuratedAddon { key: "cf:111".into(), title: "Curated One".into() }, CuratedAddon { key: "cf:222".into(), title: "Old Curated".into() }];
        let cands = vec![mod_hit("mr:RAILS", "Steam 'n' Rails", 50)];
        let a = run(addons_with(&addon_fake(), "mr:create-fabric", &[], &target("1.20.1", "fabric"), cands, curated));
        assert_eq!(a.items.iter().map(|x| (x.key.as_str(), x.curated)).collect::<Vec<_>>(), vec![("cf:111", true), ("mr:RAILS", false)]);
        assert_eq!(a.items[0].source, "curseforge");
    }

    #[test]
    fn curated_list_is_valid_and_matches_by_key_or_title() {
        let list = curated_addons();
        assert!(list.len() >= 7, "Create, AE2, Mekanism, Botania, Tinkers, Thaumcraft, IC2");
        for m in &list {
            assert!(m.base.iter().all(|k| valid_key(k)), "{}: ключ базы", m.title);
            assert!(m.addons.iter().all(|a| valid_key(&a.key) && !a.title.is_empty()), "{}: ключ аддона", m.title);
        }
        let (keys, thaum) = curated_for(&list, "cf:223628", "");
        assert!(keys.contains(&"cf:223628".to_string()) && thaum.iter().any(|a| a.title == "Thaumic Tinkerer"));
        let (keys, create) = curated_for(&list, "mr:something-else", "Create");
        assert!(keys.contains(&"mr:LNytGWDc".to_string()) && keys.contains(&"cf:328085".to_string()));
        assert!(create.iter().any(|a| a.key == "mr:create-steam-n-rails"));
        assert!(curated_for(&list, "mr:sodium", "Sodium").1.is_empty());
    }

    #[test]
    #[ignore = "живой Modrinth: cargo test --lib live_addons -- --ignored --nocapture"]
    fn live_addons_create_forge_1_20_1() {
        let accounts = Accounts::new(std::env::temp_dir().join("vorda-catalog-live"));
        let t = target("1.20.1", "forge");
        let a = run(addons("mr:create", "Create", &t, &accounts));
        for i in &a.items {
            println!("{} {} {:?} curated={}", i.key, i.title, i.version, i.curated);
        }
        println!("проверено {}, подошло {}", a.checked, a.items.len());
        assert!(a.items.iter().any(|i| i.title.contains("Steam")), "Steam n Rails под Forge 1.20.1");
        assert!(a.items.iter().all(|i| !i.title.eq_ignore_ascii_case("create")));
    }

    // ---------- Жанры, карты, основные моды (23.11) ----------

    fn q_genre(kind: Kind, category: &str) -> Query {
        Query { kind, category: Some(category.into()), ..Query::default() }
    }

    #[test]
    fn genres_map_to_modrinth_and_curseforge() {
        // Ресурспаки «Средневековье»: категория themed + слово medieval на Modrinth, Medieval (402) на CurseForge.
        let q = q_genre(Kind::Resourcepack, "medieval");
        assert!(mr_facets(&q).to_string().contains("categories:themed"));
        assert!(mr_search_url(&q).contains("query=medieval"));
        assert!(cf_search_path(&q).unwrap().contains("categoryId=402"));
        assert!(cf_proxy_route(&q).unwrap().contains("category=medieval"));
        // PvP-ресурспаки: на CurseForge нет категории — ищем словом.
        let q = q_genre(Kind::Resourcepack, "pvp");
        assert!(cf_search_path(&q).unwrap().contains("searchFilter=pvp"));
        assert!(cf_proxy_route(&q).unwrap().contains("q=pvp"));
        // Шейдеры «Для слабых ПК»: potato или low (одним «или»).
        let q = q_genre(Kind::Shader, "potato");
        assert!(mr_facets(&q).to_string().contains(r#"["categories:potato","categories:low"]"#));
        // Кинематографичные — только Modrinth.
        assert!(cf_search_path(&q_genre(Kind::Shader, "cinematic")).is_none());
        assert!(cf_proxy_route(&q_genre(Kind::Shader, "cinematic")).is_none());
        // Жанр другого типа не путается с темой модов.
        assert!(genre_of(&q_genre(Kind::Mod, "medieval")).is_none());
        // Слово пользователя важнее слова жанра.
        let mut q = q_genre(Kind::Resourcepack, "pvp");
        q.text = Some("faithful".into());
        assert!(cf_search_path(&q).unwrap().contains("searchFilter=faithful") && !cf_search_path(&q).unwrap().contains("pvp"));
        // У каждого жанра есть хотя бы один источник, а id уникальны в своём типе.
        for g in GENRES {
            assert!(!g.mr.is_empty() || g.mr_text.is_some() || g.cf.is_some() || g.cf_text.is_some(), "{}", g.id);
            assert_eq!(GENRES.iter().filter(|x| x.kind == g.kind && x.id == g.id).count(), 1, "{}", g.id);
        }
    }

    #[test]
    fn worlds_search_curseforge_class_17_without_exact_version() {
        let mut q = q_genre(Kind::World, "parkour");
        q.target = Some(target("1.20.1", "fabric"));
        let path = cf_search_path(&q).unwrap();
        assert!(path.contains("classId=17") && path.contains("categoryId=251"), "{path}");
        assert!(!path.contains("gameVersion"), "старые карты игра обновит сама: {path}");
        let route = cf_proxy_route(&q).unwrap();
        assert!(route.starts_with("cf/search?kind=world") && route.contains("category=parkour") && !route.contains("version="), "{route}");
        assert!(cf_search_path(&q_genre(Kind::World, "horror")).unwrap().contains("searchFilter=horror"));
        assert_eq!(serde_json::to_value(Kind::World).unwrap(), json!("world"));
        assert_eq!(Kind::from_cf_class(17), Some(Kind::World));
    }

    #[test]
    fn world_compat_by_version() {
        let v = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(world_compat(&v(&["1.20.1"]), "1.20.1", false).status, "ok");
        assert_eq!(world_compat(&v(&["1.20.4"]), "1.20.1", false).status, "ok", "та же линия");
        let old = world_compat(&v(&["1.12.2"]), "1.20.1", false);
        assert_eq!(old.status, "warning");
        assert!(old.reason.contains("1.12.2"));
        let new = world_compat(&v(&["1.21.4"]), "1.20.1", false);
        assert_eq!(new.status, "no");
        assert!(new.reason.contains("1.21.4"));
        assert_eq!(world_compat(&v(&[]), "1.20.1", false).status, "warning");
        assert_eq!(world_compat(&v(&["1.20.1"]), "1.20.1", true).status, "no");
        assert_eq!(compat(Kind::World, &[], &v(&["1.16.5"]), &target("1.21.1", "vanilla")).unwrap().status, "warning");
    }

    #[test]
    fn world_best_version_skips_newer_files() {
        let ver = |id: &str, mc: &str| Version { id: id.into(), project: "cf:1".into(), game_versions: vec![mc.into()], kind: "release".into(), url: Some("https://edge.forgecdn.net/x.zip".into()), ..Version::default() };
        let list = vec![ver("new", "1.21.4"), ver("old", "1.19.2"), ver("older", "1.16.5")];
        let t = target("1.20.1", "fabric");
        assert_eq!(best_version(&list, Kind::World, &t).map(|v| v.id.as_str()), Some("old"));
        assert!(best_version(&[ver("new", "1.21.4")], Kind::World, &t).is_none());
    }

    #[test]
    fn world_root_and_folder_names() {
        assert_eq!(world_root(["Map/level.dat", "Map/region/r.0.0.mca", "Map/sub/level.dat"].into_iter()).as_deref(), Some("Map/"));
        assert_eq!(world_root(["level.dat", "region/r.0.0.mca"].into_iter()).as_deref(), Some(""));
        assert_eq!(world_root(["__MACOSX/Map/level.dat", "readme.txt"].into_iter()), None);
        let dir = std::env::temp_dir().join(format!("vorda-world-names-{}", util::time_ms()));
        std::fs::create_dir_all(dir.join("Skyblock")).unwrap();
        assert_eq!(world_folder_name(&dir, "Skyblock", "x"), "Skyblock (2)");
        assert_eq!(world_folder_name(&dir, "", "Остров: выживание?"), "Остров выживание");
        assert_eq!(world_folder_name(&dir, "CON", ""), "Карта");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, body) in entries {
            z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(body).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn unpack_world_puts_only_the_world_into_saves() {
        let dir = std::env::temp_dir().join(format!("vorda-world-unpack-{}", util::time_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let archive = dir.join("map.zip");
        std::fs::write(&archive, zip_of(&[("Parkour Spiral/level.dat", b"lvl"), ("Parkour Spiral/region/r.0.0.mca", b"r"), ("Resource Pack.zip", b"rp")])).unwrap();
        let saves = dir.join("saves");
        let name = unpack_world(&archive, &dir.join("stage"), &saves, "Parkour Spiral", &Cancel::new()).unwrap();
        assert_eq!(name, "Parkour Spiral");
        assert!(saves.join("Parkour Spiral").join("level.dat").is_file());
        assert!(saves.join("Parkour Spiral").join("region").join("r.0.0.mca").is_file());
        assert!(!saves.join("Resource Pack.zip").exists() && !saves.join("Parkour Spiral").join("Resource Pack.zip").exists());
        assert!(!dir.join("stage").exists(), "папка распаковки переехала целиком");
        // Тот же архив ещё раз — рядом, а не поверх.
        assert_eq!(unpack_world(&archive, &dir.join("stage"), &saves, "x", &Cancel::new()).unwrap(), "Parkour Spiral (2)");
        // Без level.dat — понятный отказ.
        std::fs::write(&archive, zip_of(&[("readme.txt", b"hi")])).unwrap();
        assert!(unpack_world(&archive, &dir.join("stage"), &saves, "x", &Cancel::new()).unwrap_err().contains("level.dat"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unpack_world_refuses_paths_outside_the_world() {
        let dir = std::env::temp_dir().join(format!("vorda-world-evil-{}", util::time_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let archive = dir.join("evil.zip");
        std::fs::write(&archive, zip_of(&[("level.dat", b"lvl"), ("../../evil.txt", b"x")])).unwrap();
        let err = unpack_world(&archive, &dir.join("stage"), &dir.join("saves"), "Evil", &Cancel::new()).unwrap_err();
        assert!(err.contains("недопустимый путь"), "{err}");
        assert!(!dir.join("evil.txt").exists() && !dir.parent().unwrap().join("evil.txt").exists());
        assert!(!dir.join("saves").join("Evil").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn major_mods_list_is_valid() {
        assert!(majors().len() >= 30, "файл major-mods.json разобран");
        for m in majors() {
            assert!(m.mr.is_some() || m.cf.is_some());
            assert!(m.mr.as_deref().is_none_or(valid_mr_id) && !m.ids.is_empty());
            assert!(m.ru.chars().count() <= 160 && m.ru.ends_with('.'), "{}", m.ru);
            assert!(!m.ru.to_lowercase().contains("популярн") && !m.ru.contains('!'), "без рекламы: {}", m.ru);
        }
        // Ручное описание находится по любой площадке карточки (слитой — тоже).
        let hit = Hit { sources: vec![SourceRef { source: "curseforge".into(), id: "223628".into(), ..SourceRef::default() }], ..Hit::default() };
        assert!(major_ru(&hit).unwrap().contains("аспекты"));
        let mut items = vec![Hit { sources: vec![SourceRef { source: "modrinth".into(), id: "LNytGWDc".into(), ..SourceRef::default() }], summary_ru: Some("Эстетичные технологии".into()), ..Hit::default() }];
        attach_major_ru(&mut items);
        assert!(items[0].summary_ru.as_deref().unwrap().starts_with("Механизмы"));
    }

    #[test]
    #[ignore = "живой Modrinth: cargo test --lib live_major -- --ignored --nocapture"]
    fn live_major_mods() {
        let accounts = Accounts::new(std::env::temp_dir().join("vorda-catalog-live"));
        let all = run(major_mods(None, &accounts));
        let forge = run(major_mods(Some(&target("1.20.1", "forge")), &accounts));
        let fabric = run(major_mods(Some(&target("1.20.1", "fabric")), &accounts));
        for h in &forge {
            println!("{} | {} | {:?}", h.title, h.summary_ru.as_deref().unwrap_or(""), h.compat.as_ref().map(|c| &c.status));
        }
        println!("без цели {}, Forge 1.20.1 {}, Fabric 1.20.1 {}", all.len(), forge.len(), fabric.len());
        assert!(all.len() >= 25, "все id Modrinth должны найтись");
        assert!(forge.iter().any(|h| h.title == "Create") && forge.iter().any(|h| h.title == "Mekanism"));
        assert!(fabric.iter().any(|h| h.title.contains("Create")) && fabric.iter().all(|h| h.title != "Mekanism"));
    }

    #[test]
    fn addon_bases_from_mods_in_the_pack() {
        let present: HashSet<String> = ["create", "ae2", "jei", "botania"].iter().map(|s| norm_name(s)).collect();
        let bases = addon_bases(&present);
        let titles: Vec<&str> = bases.iter().map(|(_, t)| t.as_str()).collect();
        assert!(titles.contains(&"Create") && titles.contains(&"Applied Energistics 2") && titles.contains(&"Botania"), "{bases:?}");
        assert!(bases.iter().all(|(k, _)| valid_key(k)));
        assert_eq!(bases.iter().filter(|(_, t)| t == "Create").count(), 1, "Create — один раз");
        assert!(addon_bases(&HashSet::new()).is_empty());
    }
}
