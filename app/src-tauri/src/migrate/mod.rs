//! «Переезд»: сборки из других лаунчеров → Библиотека VORDA (журнал: docs/handoff/migrate.md).
//!
//! Prism Launcher, ElyPrism, MultiMC, PolyMC, Fjord, PollyMC, ATLauncher, GDLauncher (старый и Carbon),
//! Modrinth App (SQLite `app.db` и старые `profile.json`), CurseForge App, официальный лаунчер, TLauncher,
//! Legacy Launcher, SKLauncher, а также любая папка вручную (формат определяется сам, иначе версия и загрузчик —
//! по модам). Сборки старого VORDA (Electron) уже в Библиотеке: оба лаунчера читают одну папку `instances`.
//!
//! Правила: чужая папка только читается — ничего не меняется и не удаляется. Учётные данные других лаунчеров
//! (`launcher_accounts*.json`, `TlauncherProfiles.json`, `.sl_password`…) не копируются. Сборка появляется
//! в Библиотеке только после того, как все файлы скопированы и проверены (описание пишется последним); до того
//! она «незаконченная» — перенос продолжается с места обрыва или удаляется целиком (только копия VORDA).
mod copy;
mod formats;
mod places;
mod sqlite;
#[cfg(test)]
mod tests;

pub use formats::detect_folder;

use crate::library::{self, MANIFEST};
use crate::runtime::{self, Layout, LoaderKind};
use crate::util::{self, Cancel, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha1::{Digest, Sha1};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime};

const JOURNAL: &str = "migrate.json";
/// Запас свободного места сверх переносимого.
const RESERVE: u64 = 512 * 1024 * 1024;
const MAX_FILES: usize = 1_000_000;
const ICON_LIMIT: u64 = 256 * 1024;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum Brand {
    Prism,
    ElyPrism,
    MultiMc,
    PolyMc,
    Fjord,
    PollyMc,
    AtLauncher,
    GdLauncher,
    Modrinth,
    CurseForge,
    Official,
    TLauncher,
    Legacy,
    SkLauncher,
    Folder,
}

impl Brand {
    pub fn title(self) -> &'static str {
        match self {
            Brand::Prism => "Prism Launcher",
            Brand::ElyPrism => "ElyPrism",
            Brand::MultiMc => "MultiMC",
            Brand::PolyMc => "PolyMC",
            Brand::Fjord => "Fjord Launcher",
            Brand::PollyMc => "PollyMC",
            Brand::AtLauncher => "ATLauncher",
            Brand::GdLauncher => "GDLauncher",
            Brand::Modrinth => "Modrinth App",
            Brand::CurseForge => "CurseForge",
            Brand::Official => "Minecraft Launcher",
            Brand::TLauncher => "TLauncher",
            Brand::Legacy => "Legacy Launcher",
            Brand::SkLauncher => "SKLauncher",
            Brand::Folder => "Папка",
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    /// "curseforge" | "modrinth"
    pub platform: String,
    pub project_id: String,
    pub file_id: Option<String>,
}

/// Что известно о сборке из файлов её лаунчера.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Meta {
    pub name: String,
    pub minecraft: Option<String>,
    pub loader: Option<LoaderKind>,
    pub loader_version: Option<String>,
    pub memory_mb: Option<u32>,
    pub jvm_args: Option<String>,
    pub icon: Option<PathBuf>,
    pub icon_url: Option<String>,
    pub icon_data: Option<String>,
    pub project: Option<Project>,
    pub notes: Vec<String>,
    /// Версию и/или загрузчик угадали по модам.
    pub guessed: bool,
}

/// Найденная сборка: чей лаунчер, его корень, папка игры (где mods/saves), разобранное описание.
#[derive(Clone, Debug)]
pub struct Found {
    pub brand: Brand,
    pub root: PathBuf,
    pub game_dir: PathBuf,
    pub meta: Meta,
    /// Служебные файлы лаунчера в корне папки игры (не переносятся).
    pub skip: Vec<String>,
}

impl Found {
    pub fn new(brand: Brand, root: &Path, game_dir: &Path, mut meta: Meta) -> Self {
        meta.name = util::clean_text(&meta.name, 60);
        if meta.name.is_empty() {
            meta.name = game_dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Сборка".into());
        }
        if meta.minecraft.is_none() || meta.loader.is_none() && game_dir.join("mods").is_dir() {
            let (loader, minecraft) = formats::infer_from_mods(game_dir);
            if meta.minecraft.is_none() && minecraft.is_some() {
                meta.minecraft = minecraft;
                meta.guessed = true;
            }
            if meta.loader.is_none() && loader.is_some() {
                meta.loader = loader;
                meta.loader_version = None;
                meta.guessed = true;
            }
        }
        if meta.jvm_args.as_deref().is_some_and(|a| a.trim().is_empty()) {
            meta.jvm_args = None;
        }
        Self { brand, root: root.to_path_buf(), game_dir: game_dir.to_path_buf(), meta, skip: Vec::new() }
    }

    pub fn skipping(mut self, names: &[&str]) -> Self {
        self.skip.extend(names.iter().map(|n| n.to_ascii_lowercase()));
        self
    }

    fn id(&self) -> String {
        let mut d = Sha1::new();
        d.update(path_key(&self.game_dir).as_bytes());
        d.finalize().iter().take(8).map(|b| format!("{b:02x}")).collect()
    }
}

/// Нормализованный путь для сравнения (Windows — без учёта регистра).
fn path_key(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let s = s.trim_end_matches('/').to_string();
    if cfg!(windows) { s.to_lowercase() } else { s }
}

// ---------- Что переносим ----------

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Parts {
    /// Миры (`saves`) и данные карт Xaero/JourneyMap/VoxelMap.
    pub worlds: bool,
    /// Ресурспаки и шейдеры.
    pub packs: bool,
    /// Скриншоты и записи ReplayMod.
    pub screenshots: bool,
}

impl Default for Parts {
    fn default() -> Self {
        Self { worlds: true, packs: true, screenshots: true }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Core,
    Worlds,
    Packs,
    Shots,
}

/// Служебное лаунчеров и кэши: не переносятся (VORDA скачает своё, а данные входа — чужие).
const SKIP_DIRS: &[&str] = &[
    "logs", "crash-reports", "versions", "libraries", "assets", "natives", "bin", "runtime", "webcache", "webcache2",
    ".fabric", ".quilt", ".mixin.out", ".vorda", "downloads", "debug", ".tlauncher", "tlauncher", "sklauncher",
    "cachedimages", "server-resource-packs", ".connector", "instances", "jarmods", "patches", ".cache", "crashes",
    "launcher", "temp", ".minecraft", "minecraft",
];
const SKIP_FILES: &[&str] = &[MANIFEST, "tlauncherprofiles.json", ".sl_password", "accounts.json", "treatment_tags.json", "session.lock"];
const SKIP_PREFIX: &[&str] = &["launcher_", "tlauncher", "hs_err_pid"];

fn part_of(top: &str) -> Part {
    match top {
        "saves" | "xaeroworldmap" | "xaerowaypoints" | "xaero" | "journeymap" | "voxelmap" | ".voxelmap" | "distant_horizons_server_data" => Part::Worlds,
        "resourcepacks" | "shaderpacks" | "texturepacks" => Part::Packs,
        "screenshots" | "replay_recordings" | "replay_videos" => Part::Shots,
        _ => Part::Core,
    }
}

fn wanted(part: Part, parts: Parts) -> bool {
    match part {
        Part::Core => true,
        Part::Worlds => parts.worlds,
        Part::Packs => parts.packs,
        Part::Shots => parts.screenshots,
    }
}

#[derive(Clone, Debug)]
struct Entry {
    rel: PathBuf,
    src: PathBuf,
    size: u64,
    mtime: Option<SystemTime>,
    part: Part,
}

/// Все файлы папки игры, кроме служебных. По ссылкам и junction переходим (кто-то держит миры на другом
/// диске), но каждую настоящую папку обходим один раз — петли не страшны. `exclude` — папка VORDA.
fn walk(found: &Found, exclude: &[PathBuf]) -> (Vec<Entry>, bool) {
    let mut out = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let excluded: Vec<PathBuf> = exclude.iter().filter_map(|p| fs::canonicalize(p).ok()).collect();
    let mut stack: Vec<(PathBuf, PathBuf, u32)> = vec![(found.game_dir.clone(), PathBuf::new(), 0)];
    let mut truncated = false;
    while let Some((dir, rel, depth)) = stack.pop() {
        let Ok(canon) = fs::canonicalize(&dir) else { continue };
        if !seen.insert(canon.clone()) || excluded.iter().any(|x| canon.starts_with(x)) || depth > 64 {
            continue;
        }
        let Ok(it) = fs::read_dir(&dir) else { continue };
        for e in it.filter_map(Result::ok) {
            let name = e.file_name();
            let lower = name.to_string_lossy().to_lowercase();
            if lower.ends_with(copy::PART) || lower == "session.lock" {
                continue;
            }
            if depth == 0 {
                let skipped = SKIP_FILES.contains(&lower.as_str())
                    || SKIP_PREFIX.iter().any(|p| lower.starts_with(p))
                    || found.skip.contains(&lower)
                    || lower.ends_with(".log");
                if skipped {
                    continue;
                }
            }
            let path = e.path();
            let Ok(meta) = fs::metadata(&path) else { continue };
            let rel = rel.join(&name);
            if meta.is_dir() {
                if depth == 0 && SKIP_DIRS.contains(&lower.as_str()) {
                    continue;
                }
                stack.push((path, rel, depth + 1));
            } else if meta.is_file() {
                if out.len() >= MAX_FILES {
                    truncated = true;
                    break;
                }
                let top = rel.components().next().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).unwrap_or_default();
                let part = if rel.components().count() == 1 { Part::Core } else { part_of(&top) };
                out.push(Entry { rel, src: path, size: meta.len(), mtime: meta.modified().ok(), part });
            }
        }
    }
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    (out, truncated)
}

// ---------- Что показать игроку ----------

#[derive(Clone, Copy, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sizes {
    pub core: u64,
    pub worlds: u64,
    pub packs: u64,
    pub screenshots: u64,
    pub files: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pack {
    pub id: String,
    pub name: String,
    pub game_dir: String,
    pub minecraft: Option<String>,
    /// "vanilla" | "fabric" | "forge" | "neoforge" | "quilt"
    pub loader: String,
    pub loader_version: Option<String>,
    pub memory_mb: Option<u32>,
    pub icon: Option<String>,
    pub project: Option<Project>,
    pub mods: u32,
    pub worlds: u32,
    pub sizes: Sizes,
    pub notes: Vec<String>,
    pub guessed: bool,
    /// Уже перенесена отсюда: slug сборки VORDA.
    pub migrated: Option<String>,
    /// В Библиотеке уже есть сборка с таким названием.
    pub name_taken: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Launcher {
    pub id: String,
    pub brand: Brand,
    pub title: String,
    pub root: String,
    pub packs: Vec<Pack>,
}

/// Незаконченный перенос (обрыв, отмена, занятые файлы): можно продолжить или удалить копию.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pending {
    pub slug: String,
    pub name: String,
    pub launcher: String,
    pub source: String,
    pub source_exists: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Scan {
    pub launchers: Vec<Launcher>,
    pub pending: Vec<Pending>,
    pub elapsed_ms: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Journal {
    state: String,
    brand: Brand,
    root: PathBuf,
    game_dir: PathBuf,
    meta: Meta,
    parts: Parts,
    name: String,
    started_at: String,
    #[serde(default)]
    skip: Vec<String>,
}

fn journal_path(dir: &Path) -> PathBuf {
    dir.join(".vorda").join(JOURNAL)
}

fn read_journal(dir: &Path) -> Option<Journal> {
    util::read_json::<Journal>(&journal_path(dir), 1024 * 1024).ok().flatten()
}

/// Что уже есть в Библиотеке: имена, откуда переносили, незаконченные переносы.
struct Library {
    names: HashSet<String>,
    migrated: HashMap<String, String>,
    pending: Vec<Pending>,
}

fn library_state(layout: &Layout) -> Library {
    let mut lib = Library { names: HashSet::new(), migrated: HashMap::new(), pending: Vec::new() };
    let Ok(it) = fs::read_dir(layout.instances()) else { return lib };
    for e in it.filter_map(Result::ok).take(4096) {
        let slug = e.file_name().to_string_lossy().into_owned();
        let dir = e.path();
        if !util::valid_slug(&slug) || !util::real_dir(&dir) {
            continue;
        }
        if let Ok(m) = library::read_manifest(&dir) {
            if let Some(n) = m.get("name").and_then(Value::as_str) {
                lib.names.insert(n.trim().to_lowercase());
            }
            if let Some(p) = m.get("migratedFrom").and_then(|f| f.get("path")).and_then(Value::as_str) {
                lib.migrated.insert(path_key(Path::new(p)), slug.clone());
            }
        } else if !dir.join(MANIFEST).exists() {
            if let Some(j) = read_journal(&dir).filter(|j| j.state == "copying") {
                lib.pending.push(Pending { slug, name: j.name.clone(), launcher: j.brand.title().into(), source: j.game_dir.display().to_string(), source_exists: j.game_dir.is_dir() });
            }
        }
    }
    lib
}

fn icon_data(meta: &Meta) -> Option<String> {
    if let Some(d) = meta.icon_data.as_ref().filter(|d| d.len() as u64 <= ICON_LIMIT * 4 / 3) {
        return Some(d.clone());
    }
    let path = meta.icon.as_ref()?;
    let len = fs::metadata(path).ok()?.len();
    if len == 0 || len > ICON_LIMIT {
        return None;
    }
    let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => return None,
    };
    Some(format!("data:{mime};base64,{}", library::base64(&fs::read(path).ok()?)))
}

fn describe(found: &Found, entries: &[Entry], lib: &Library) -> Pack {
    let mut sizes = Sizes { files: entries.len() as u64, ..Default::default() };
    let mut worlds = HashSet::new();
    let mut mods = 0;
    for e in entries {
        match e.part {
            Part::Core => sizes.core += e.size,
            Part::Worlds => sizes.worlds += e.size,
            Part::Packs => sizes.packs += e.size,
            Part::Shots => sizes.screenshots += e.size,
        }
        let mut comps = e.rel.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase());
        match (comps.next().as_deref(), comps.next(), comps.next()) {
            (Some("saves"), Some(world), Some(_)) => {
                worlds.insert(world);
            }
            (Some("mods"), Some(file), None) if file.ends_with(".jar") => mods += 1,
            _ => {}
        }
    }
    let m = &found.meta;
    let mut notes = m.notes.clone();
    if m.guessed {
        notes.push("Версию и загрузчик определили по модам — проверь перед переносом.".into());
    }
    Pack {
        id: found.id(),
        name: m.name.clone(),
        game_dir: found.game_dir.display().to_string(),
        minecraft: m.minecraft.clone(),
        loader: m.loader.map(|l| l.id().to_string()).unwrap_or_else(|| "vanilla".into()),
        loader_version: m.loader_version.clone(),
        memory_mb: m.memory_mb,
        icon: icon_data(m).or_else(|| m.icon_url.clone()),
        project: m.project.clone(),
        mods,
        worlds: worlds.len() as u32,
        sizes,
        notes,
        guessed: m.guessed,
        migrated: lib.migrated.get(&path_key(&found.game_dir)).cloned(),
        name_taken: lib.names.contains(&m.name.trim().to_lowercase()),
    }
}

/// Последние найденные сборки (id → находка): «Перенести» принимает только их, пути из интерфейса не доверяем.
static FOUND: Mutex<Vec<(String, Found)>> = Mutex::new(Vec::new());

fn remember(found: &[Found]) {
    let mut cache = FOUND.lock().unwrap();
    for f in found {
        let id = f.id();
        cache.retain(|(k, _)| *k != id);
        cache.push((id, f.clone()));
    }
    let len = cache.len();
    if len > 2000 {
        cache.drain(..len - 2000);
    }
}

fn recall(id: &str) -> Option<Found> {
    FOUND.lock().unwrap().iter().find(|(k, _)| k == id).map(|(_, f)| f.clone())
}

/// Находки → карточки лаунчеров (размеры считаются параллельно).
fn group(founds: Vec<Found>, layout: &Layout) -> Vec<Launcher> {
    let lib = library_state(layout);
    let exclude = [layout.root.clone()];
    let mut seen = HashSet::new();
    let founds: Vec<Found> = founds
        .into_iter()
        .filter(|f| seen.insert(path_key(&f.game_dir)) && !path_key(&f.game_dir).starts_with(&path_key(&layout.root)))
        .collect();
    remember(&founds);
    let packs: Vec<Pack> = std::thread::scope(|s| {
        let chunk = founds.len().div_ceil(4).max(1);
        let handles: Vec<_> = founds.chunks(chunk).map(|part| s.spawn(|| part.iter().map(|f| describe(f, &walk(f, &exclude).0, &lib)).collect::<Vec<_>>())).collect();
        handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    let mut out: Vec<Launcher> = Vec::new();
    for (f, p) in founds.iter().zip(packs) {
        let key = format!("{:?}|{}", f.brand, path_key(&f.root));
        match out.iter_mut().find(|l| l.id == key) {
            Some(l) => l.packs.push(p),
            None => out.push(Launcher { id: key, brand: f.brand, title: f.brand.title().into(), root: f.root.display().to_string(), packs: vec![p] }),
        }
    }
    for l in &mut out {
        let mut d = Sha1::new();
        d.update(l.id.as_bytes());
        l.id = d.finalize().iter().take(6).map(|b| format!("{b:02x}")).collect();
        l.packs.sort_by_key(|p| p.name.to_lowercase());
    }
    out
}

/// Все лаунчеры по путям по умолчанию (`var` — переменные окружения, для тестов).
pub fn find_all(var: impl Fn(&str) -> Option<std::ffi::OsString> + Copy) -> Vec<Found> {
    let os = crate::platform::OS;
    let configs: Vec<PathBuf> = places::tlauncher_configs(os, var).into_iter().filter(|p| p.is_dir()).collect();
    let mut founds = Vec::new();
    let mut roots = HashSet::new();
    for (brand, root) in places::candidates(os, var) {
        if !root.is_dir() || !roots.insert(path_key(&root)) {
            continue;
        }
        let list = match brand {
            Brand::Prism | Brand::ElyPrism | Brand::MultiMc | Brand::PolyMc | Brand::Fjord | Brand::PollyMc => match formats::mmc_brand(&root) {
                Some(b) => formats::mmc_root(if b == Brand::MultiMc { brand } else { b }, &root),
                None => continue,
            },
            Brand::AtLauncher => formats::atl_root(&root),
            Brand::GdLauncher => formats::gdl_root(&root),
            Brand::Modrinth => formats::modrinth_root(&root),
            Brand::CurseForge => formats::cf_root(&root),
            Brand::Official | Brand::TLauncher | Brand::Legacy | Brand::SkLauncher => formats::dotminecraft(formats::dotminecraft_brand(&root, &configs), &root, &configs),
            Brand::Folder => Vec::new(),
        };
        founds.extend(list);
    }
    founds
}

pub fn scan(layout: &Layout) -> Scan {
    let started = Instant::now();
    let founds = find_all(|n| std::env::var_os(n));
    let launchers = group(founds, layout);
    Scan { launchers, pending: library_state(layout).pending, elapsed_ms: started.elapsed().as_millis() as u64 }
}

/// «Указать папку вручную».
pub fn inspect(layout: &Layout, path: &str) -> Res<Vec<Launcher>> {
    let path = PathBuf::from(path.trim().trim_matches('"'));
    if !path.is_absolute() || !path.is_dir() {
        return Err("Такой папки нет. Укажи папку лаунчера или сборки целиком.".into());
    }
    if !util::local_disk_path(&path) {
        return Err("Переносить можно только с дисков этого компьютера, не из сетевой папки.".into());
    }
    if path_key(&path).starts_with(&path_key(&layout.root)) {
        return Err("Это папка самого VORDA — её сборки уже в Библиотеке.".into());
    }
    let found = formats::detect_folder(&path);
    if found.is_empty() {
        return Err("В этой папке не нашли сборок Minecraft (нет mods, saves, config или файлов лаунчера).".into());
    }
    Ok(group(found, layout))
}

// ---------- Перенос ----------

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Conflict {
    /// Перенести под новым именем («Сборка (Prism Launcher)»).
    #[default]
    Rename,
    /// Не переносить, если такая уже есть.
    Skip,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    #[serde(default)]
    pub conflict: Conflict,
    /// Если версию не удалось определить — игрок выбрал сам.
    pub minecraft: Option<String>,
    /// "vanilla" | "fabric" | … — поправка игрока.
    pub loader: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub items: Vec<Item>,
    #[serde(default)]
    pub parts: Parts,
}

pub struct Plan {
    found: Found,
    parts: Parts,
    name: String,
    dir: PathBuf,
    resume: bool,
    tasks: Vec<copy::Task>,
    /// Байт, которые реально займут место (без жёстких ссылок и уже скопированного).
    need: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub id: String,
    pub name: String,
    pub slug: Option<String>,
    pub ok: bool,
    pub skipped: bool,
    /// Копия осталась незаконченной — можно «Продолжить».
    pub pending: bool,
    pub message: Option<String>,
    pub warnings: Vec<String>,
}

#[cfg(windows)]
fn volume(path: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetVolumePathNameW;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut buf = [0u16; 1024];
    // SAFETY: строка завершена нулём, буфер на 1024 символа.
    (unsafe { GetVolumePathNameW(wide.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) } != 0).then(|| {
        let len = buf.iter().position(|c| *c == 0).unwrap_or(0);
        String::from_utf16_lossy(&buf[..len]).to_lowercase()
    })
}

fn same_volume(a: &Path, b: &Path) -> bool {
    #[cfg(windows)]
    {
        volume(a).is_some_and(|x| Some(x) == volume(b))
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::MetadataExt;
        fs::metadata(a).ok().zip(fs::metadata(b).ok()).is_some_and(|(x, y)| x.dev() == y.dev())
    }
}

#[cfg(windows)]
pub fn free_space(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free = 0u64;
    // SAFETY: строка завершена нулём; остальные выходные параметры не нужны (null).
    (unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) } != 0).then_some(free)
}

#[cfg(not(windows))]
pub fn free_space(path: &Path) -> Option<u64> {
    crate::platform::disks::free_space(path)
}

/// Жёсткая ссылка безопасна только для файлов, которые никто не меняет на месте: jar модов, zip паков,
/// картинки скриншотов. Миры и конфиги копируются по-настоящему — иначе игра в VORDA меняла бы их и в
/// старом лаунчере.
fn linkable(e: &Entry) -> bool {
    let ext = e.src.extension().map(|x| x.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let top = e.rel.components().next().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).unwrap_or_default();
    matches!((top.as_str(), ext.as_str()), ("mods", "jar") | ("resourcepacks" | "shaderpacks" | "texturepacks", "zip") | ("screenshots", "png" | "jpg"))
}

pub fn gb(bytes: u64) -> String {
    format!("{:.1} ГБ", bytes as f64 / 1024f64.powi(3)).replace('.', ",")
}

/// Название без повторов: «Сборка», занято → «Сборка (Prism Launcher)», → «Сборка (Prism Launcher) 2»…
fn free_name(base: &str, brand: Brand, taken: &HashSet<String>) -> String {
    if !taken.contains(&base.to_lowercase()) {
        return base.to_string();
    }
    let with = util::clean_text(&format!("{base} ({})", brand.title()), 60);
    if !taken.contains(&with.to_lowercase()) {
        return with;
    }
    (2..1000).map(|n| format!("{with} {n}")).find(|n| !taken.contains(&n.to_lowercase())).unwrap_or(with)
}

fn plan_one(layout: &Layout, found: Found, parts: Parts, name: String, dir: PathBuf, resume: bool) -> Plan {
    let instances = layout.instances();
    let link = same_volume(&found.game_dir, &instances);
    let (entries, _) = walk(&found, std::slice::from_ref(&layout.root));
    let mut need = 0;
    let tasks: Vec<copy::Task> = entries
        .into_iter()
        .filter(|e| wanted(e.part, parts))
        .map(|e| {
            let dst = dir.join(&e.rel);
            let can_link = link && linkable(&e);
            let done = resume && fs::metadata(&dst).is_ok_and(|m| m.len() == e.size);
            if !can_link && !done {
                need += e.size;
            }
            let hash = e.src.extension().is_some_and(|x| x.eq_ignore_ascii_case("jar"));
            copy::Task { rel: e.rel.to_string_lossy().replace('\\', "/"), src: e.src, dst, size: e.size, mtime: e.mtime, link: can_link, hash }
        })
        .collect();
    Plan { found, parts, name, dir, resume, tasks, need }
}

/// Проверка заявки, имена, места на диске. Ничего не пишет.
pub fn plan(layout: &Layout, req: &Request, free: Option<u64>) -> Res<(Vec<Plan>, Vec<Outcome>)> {
    if req.items.is_empty() {
        return Err("Выбери хотя бы одну сборку.".into());
    }
    if req.items.len() > 200 {
        return Err("За один раз можно перенести до 200 сборок.".into());
    }
    let instances = layout.instances();
    fs::create_dir_all(&instances).map_err(|_| "Не удалось создать папку сборок VORDA.")?;
    let lib = library_state(layout);
    let mut taken = lib.names.clone();
    let mut slugs_taken: HashSet<String> = HashSet::new();
    let mut plans = Vec::new();
    let mut skipped = Vec::new();
    for item in &req.items {
        // Продолжение незаконченного переноса: всё берём из журнала копии
        if let Some(slug) = item.id.strip_prefix("resume:") {
            let dir = instances.join(slug);
            let journal = util::valid_slug(slug).then(|| read_journal(&dir)).flatten().filter(|j| j.state == "copying" && !dir.join(MANIFEST).exists());
            let Some(j) = journal else { return Err("Незаконченный перенос не найден — обнови список.".into()) };
            if !j.game_dir.is_dir() {
                return Err(format!("Папки «{}» больше нет — продолжить перенос нельзя. Можно удалить незаконченную копию.", j.game_dir.display()));
            }
            let found = Found { brand: j.brand, root: j.root.clone(), game_dir: j.game_dir.clone(), meta: j.meta.clone(), skip: j.skip.clone() };
            plans.push(plan_one(layout, found, j.parts, j.name.clone(), dir, true));
            continue;
        }
        let mut found = recall(&item.id).ok_or("Список сборок устарел — нажми «Искать снова».")?;
        if !found.game_dir.is_dir() {
            return Err(format!("Папки сборки «{}» больше нет.", found.meta.name));
        }
        if let Some(v) = item.minecraft.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
            if !runtime::version::valid_version_id(v) {
                return Err("Недопустимая версия Minecraft.".into());
            }
            found.meta.minecraft = Some(v.to_string());
        }
        if let Some(l) = item.loader.as_deref() {
            let kind = if l == "vanilla" { None } else { Some(LoaderKind::parse(l).ok_or("Неизвестный загрузчик.")?) };
            if kind != found.meta.loader {
                found.meta.loader = kind;
                found.meta.loader_version = None;
            }
        }
        if found.meta.minecraft.is_none() {
            return Err(format!("У «{}» не определилась версия Minecraft — выбери её в карточке сборки.", found.meta.name));
        }
        let already = lib.migrated.contains_key(&path_key(&found.game_dir)) || taken.contains(&found.meta.name.to_lowercase());
        if already && item.conflict == Conflict::Skip {
            skipped.push(Outcome { id: item.id.clone(), name: found.meta.name.clone(), skipped: true, ok: true, message: Some("Пропущена: такая сборка уже есть.".into()), ..Default::default() });
            continue;
        }
        let name = free_name(&found.meta.name, found.brand, &taken);
        taken.insert(name.to_lowercase());
        let mut slug = util::free_slug(&instances, &util::slugify(&name));
        while !slugs_taken.insert(slug.clone()) {
            slug = util::free_slug(&instances, &format!("{slug}-m"));
        }
        let dir = instances.join(&slug);
        plans.push(plan_one(layout, found, req.parts, name, dir, false));
    }
    let need: u64 = plans.iter().map(|p| p.need).sum();
    if let Some(free) = free {
        if need.saturating_add(RESERVE) > free {
            return Err(format!(
                "Не хватает места: нужно {}, на диске VORDA свободно {}. Сними галочку с миров или скриншотов, перенеси меньше сборок или освободи место.",
                gb(need + RESERVE),
                gb(free)
            ));
        }
    }
    Ok((plans, skipped))
}

impl Plan {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn files(&self) -> u64 {
        self.tasks.len() as u64
    }
    pub fn bytes(&self) -> u64 {
        self.tasks.iter().map(|t| t.size).sum()
    }
}

/// Записать сборку в Библиотеку: настройки, иконка, описание (последним), журнал «готово».
fn finish(plan: &Plan) -> Res<String> {
    let dir = &plan.dir;
    let m = &plan.found.meta;
    let slug = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    for folder in ["mods", "resourcepacks", "shaderpacks", "saves", ".vorda"] {
        let _ = fs::create_dir_all(dir.join(folder));
    }
    if let Some(mb) = m.memory_mb {
        let _ = library::save_settings(dir, &json!({"memoryMode": "manual", "memoryMb": mb}));
    }
    if let Some(args) = &m.jvm_args {
        // Только разрешённые аргументы (-Xmx/-Xms задаёт ползунок памяти; пути и агенты — нельзя)
        let safe: Vec<String> = runtime::safe_jvm_args(args).into_iter().filter(|a| !a.starts_with("-Xmx") && !a.starts_with("-Xms")).collect();
        if !safe.is_empty() {
            let _ = library::save_settings(dir, &json!({"jvmArgs": safe.join(" ")}));
        }
    }
    if let Some(icon) = m.icon.as_ref().filter(|p| fs::metadata(p).is_ok_and(|x| x.len() <= ICON_LIMIT * 4)) {
        let ext = icon.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_else(|| "png".into());
        if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp") {
            let _ = fs::copy(icon, dir.join(".vorda").join(format!("icon.{ext}")));
        }
    }
    let loader = m.loader.map(|k| match &m.loader_version {
        Some(v) => format!("{}-{v}", k.id()),
        None => k.id().to_string(),
    });
    let minecraft = m.minecraft.clone().ok_or("Не указана версия Minecraft.")?;
    let mut manifest = Map::new();
    manifest.insert("name".into(), json!(plan.name));
    manifest.insert("slug".into(), json!(slug));
    let source = m.project.as_ref().map(|p| p.platform.as_str()).filter(|p| matches!(*p, "curseforge" | "modrinth")).unwrap_or("migrate");
    manifest.insert("source".into(), json!(source));
    if let Some(p) = &m.project {
        // CurseForge — числа, Modrinth — строки (как пишет установщик), чтобы обновление сборки нашло проект
        let id = |s: &str| s.parse::<u64>().map(Value::from).unwrap_or_else(|_| json!(s));
        manifest.insert("projectId".into(), id(&p.project_id));
        manifest.insert("fileId".into(), p.file_id.as_deref().map(id).unwrap_or(Value::Null));
    } else {
        manifest.insert("projectId".into(), Value::Null);
        manifest.insert("fileId".into(), Value::Null);
    }
    manifest.insert("version".into(), json!(format!("Minecraft {minecraft}")));
    manifest.insert("logo".into(), m.icon_url.as_ref().filter(|u| u.starts_with("https://") && u.len() <= 400).map(|u| json!(u)).unwrap_or(Value::Null));
    manifest.insert("minecraft".into(), json!(minecraft));
    manifest.insert("loader".into(), loader.map(Value::from).unwrap_or(Value::Null));
    manifest.insert("installedAt".into(), json!(util::iso_now()));
    manifest.insert("files".into(), json!(plan.tasks.len()));
    manifest.insert("blocked".into(), json!([]));
    manifest.insert(
        "migratedFrom".into(),
        json!({"launcher": plan.found.brand.title(), "brand": plan.found.brand, "path": plan.found.game_dir.display().to_string(), "at": util::iso_now(), "guessed": m.guessed}),
    );
    library::write_manifest(dir, &manifest)?;
    if let Some(mut j) = read_journal(dir) {
        j.state = "done".into();
        let _ = util::write_json(&journal_path(dir), &j);
    }
    Ok(slug)
}

fn start_target(plan: &Plan) -> Res<()> {
    fs::create_dir_all(plan.dir.join(".vorda")).map_err(|_| "Не удалось создать папку сборки в VORDA.")?;
    if !plan.resume {
        let j = Journal {
            state: "copying".into(),
            brand: plan.found.brand,
            root: plan.found.root.clone(),
            game_dir: plan.found.game_dir.clone(),
            meta: plan.found.meta.clone(),
            parts: plan.parts,
            name: plan.name.clone(),
            started_at: util::iso_now(),
            skip: plan.found.skip.clone(),
        };
        util::write_json(&journal_path(&plan.dir), &j)?;
    }
    // Папки — заранее и по порядку, чтобы потоки копирования не создавали их наперегонки
    let dirs: HashSet<&Path> = plan.tasks.iter().filter_map(|t| t.dst.parent()).collect();
    let mut dirs: Vec<&Path> = dirs.into_iter().collect();
    dirs.sort();
    for d in dirs {
        fs::create_dir_all(d).map_err(|e| format!("Не удалось создать папку в VORDA: {e}"))?;
    }
    Ok(())
}

// ---------- Задача переноса и её состояние для интерфейса ----------

#[derive(Default)]
pub struct Job {
    pub id: String,
    pub cancel: Cancel,
    stage: Mutex<String>,
    current: Mutex<String>,
    pub counters: copy::Counters,
    files_total: AtomicU64,
    bytes_total: AtomicU64,
    packs_done: AtomicU64,
    packs_total: AtomicU64,
    prepare: Mutex<Option<(u64, u64)>>,
    results: Mutex<Vec<Outcome>>,
    running: AtomicBool,
    error: Mutex<Option<String>>,
    samples: Mutex<VecDeque<(Instant, u64)>>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub job_id: String,
    pub running: bool,
    /// "copy" | "prepare" | "done"
    pub stage: String,
    pub current: String,
    pub packs_done: u64,
    pub packs_total: u64,
    pub files_done: u64,
    pub files_total: u64,
    pub bytes_done: u64,
    pub bytes_total: u64,
    /// Связано жёсткими ссылками (мгновенно, без места на диске).
    pub linked_bytes: u64,
    /// Байт в секунду за последние ~3 секунды.
    pub speed: u64,
    pub eta_sec: Option<u64>,
    pub prepare: Option<(u64, u64)>,
    pub results: Vec<Outcome>,
    pub error: Option<String>,
    pub canceled: bool,
}

static JOB: Mutex<Option<Arc<Job>>> = Mutex::new(None);

impl Job {
    pub fn set_stage(&self, stage: &str, current: &str) {
        *self.stage.lock().unwrap() = stage.into();
        *self.current.lock().unwrap() = current.into();
    }
    pub fn set_prepare(&self, p: Option<(u64, u64)>) {
        *self.prepare.lock().unwrap() = p;
    }
    pub fn results(&self) -> Vec<Outcome> {
        self.results.lock().unwrap().clone()
    }
    pub fn warn(&self, slug: &str, text: String) {
        if let Some(o) = self.results.lock().unwrap().iter_mut().find(|o| o.slug.as_deref() == Some(slug)) {
            o.warnings.push(text);
        }
    }
    pub fn finish(&self, error: Option<String>) {
        if error.is_some() {
            *self.error.lock().unwrap() = error;
        }
        self.set_stage("done", "");
        self.running.store(false, Ordering::Relaxed);
    }

    pub fn status(&self) -> Status {
        let bytes_done = self.counters.bytes.load(Ordering::Relaxed);
        let bytes_total = self.bytes_total.load(Ordering::Relaxed);
        let running = self.running.load(Ordering::Relaxed);
        let now = Instant::now();
        let speed = {
            let mut s = self.samples.lock().unwrap();
            s.push_back((now, bytes_done));
            while s.len() > 2 && s.front().is_some_and(|(t, _)| now.duration_since(*t).as_secs_f64() > 3.0) {
                s.pop_front();
            }
            match (s.front(), s.back()) {
                (Some((t0, b0)), Some((t1, b1))) if t1 > t0 => (b1.saturating_sub(*b0) as f64 / t1.duration_since(*t0).as_secs_f64()) as u64,
                _ => 0,
            }
        };
        let stage = self.stage.lock().unwrap().clone();
        Status {
            job_id: self.id.clone(),
            running,
            eta_sec: (running && stage == "copy" && speed > 0).then(|| bytes_total.saturating_sub(bytes_done) / speed),
            stage,
            current: self.current.lock().unwrap().clone(),
            packs_done: self.packs_done.load(Ordering::Relaxed),
            packs_total: self.packs_total.load(Ordering::Relaxed),
            files_done: self.counters.files.load(Ordering::Relaxed),
            files_total: self.files_total.load(Ordering::Relaxed),
            bytes_done,
            bytes_total,
            linked_bytes: self.counters.linked.load(Ordering::Relaxed),
            speed,
            prepare: *self.prepare.lock().unwrap(),
            results: self.results(),
            error: self.error.lock().unwrap().clone(),
            canceled: self.cancel.is_canceled(),
        }
    }
}

/// Новая задача (одна за раз). Завершённая предыдущая заменяется.
pub fn begin(plans: &[Plan], skipped: Vec<Outcome>) -> Res<Arc<Job>> {
    let mut slot = JOB.lock().unwrap();
    if slot.as_ref().is_some_and(|j| j.running.load(Ordering::Relaxed)) {
        return Err("Перенос уже идёт — дождись окончания или отмени его.".into());
    }
    let job = Arc::new(Job { id: format!("migrate-{}", util::time_ms()), ..Default::default() });
    job.files_total.store(plans.iter().map(Plan::files).sum(), Ordering::Relaxed);
    job.bytes_total.store(plans.iter().map(Plan::bytes).sum(), Ordering::Relaxed);
    job.packs_total.store(plans.len() as u64, Ordering::Relaxed);
    job.running.store(true, Ordering::Relaxed);
    job.set_stage("copy", plans.first().map(Plan::name).unwrap_or_default());
    *job.results.lock().unwrap() = skipped;
    *slot = Some(job.clone());
    Ok(job)
}

pub fn status() -> Option<Status> {
    JOB.lock().unwrap().as_ref().map(|j| j.status())
}

pub fn cancel() -> bool {
    match JOB.lock().unwrap().as_ref() {
        Some(j) if j.running.load(Ordering::Relaxed) => {
            j.cancel.cancel();
            true
        }
        _ => false,
    }
}

/// Копирование всех сборок по очереди (внутри сборки — параллельно). Блокирующая.
pub fn execute(job: &Job, plans: Vec<Plan>, workers: usize) {
    for plan in plans {
        if job.cancel.is_canceled() {
            break;
        }
        job.set_stage("copy", &plan.name);
        let mut out = Outcome { id: plan.found.id(), name: plan.name.clone(), ..Default::default() };
        let slug = plan.dir.file_name().map(|n| n.to_string_lossy().into_owned());
        if let Err(e) = start_target(&plan) {
            out.message = Some(e.clone());
            job.results.lock().unwrap().push(out);
            *job.error.lock().unwrap() = Some(e);
            break;
        }
        let report = copy::run(&plan.tasks, workers, &job.cancel, &job.counters);
        job.packs_done.fetch_add(1, Ordering::Relaxed);
        if let Some(fatal) = report.fatal {
            out.pending = true;
            out.slug = slug;
            out.message = Some(fatal.clone());
            job.results.lock().unwrap().push(out);
            *job.error.lock().unwrap() = Some(fatal);
            break;
        }
        if report.canceled {
            out.pending = true;
            out.slug = slug;
            out.message = Some("Перенос остановлен. Скопированное сохранено — можно продолжить позже.".into());
            job.results.lock().unwrap().push(out);
            break;
        }
        if !report.failed.is_empty() {
            let list: Vec<String> = report.failed.iter().take(4).map(|(f, why)| format!("{f} — {why}")).collect();
            out.pending = true;
            out.slug = slug;
            out.message = Some(format!(
                "Не скопировались {} файл(ов): {}{}. Закрой игру и другой лаунчер и нажми «Продолжить» — уже скопированное повторно не копируется.",
                report.failed.len(),
                list.join("; "),
                if report.failed.len() > 4 { "…" } else { "" }
            ));
            job.results.lock().unwrap().push(out);
            continue;
        }
        match finish(&plan) {
            Ok(slug) => {
                out.ok = true;
                out.slug = Some(slug);
                out.warnings = plan.found.meta.notes.clone();
            }
            Err(e) => {
                out.pending = true;
                out.slug = slug;
                out.message = Some(e);
            }
        }
        job.results.lock().unwrap().push(out);
    }
}

/// Удалить незаконченную копию (только папку VORDA с журналом переноса и без описания сборки).
pub fn discard(layout: &Layout, slug: &str) -> Res<()> {
    if !util::valid_slug(slug) {
        return Err("Недопустимое имя папки.".into());
    }
    if JOB.lock().unwrap().as_ref().is_some_and(|j| j.running.load(Ordering::Relaxed)) {
        return Err("Сначала дождись окончания переноса или отмени его.".into());
    }
    let dir = layout.instances().join(slug);
    if !util::real_dir(&dir) || dir.join(MANIFEST).exists() || read_journal(&dir).is_none_or(|j| j.state != "copying") {
        return Err("Это не незаконченный перенос — удалять нечего.".into());
    }
    fs::remove_dir_all(&dir).map_err(|e| format!("Не удалось удалить копию ({e}). Закрой программы, которые держат её файлы."))
}

/// Выбор папки в системном окне (Windows — SHBrowseForFolder, Linux — zenity/kdialog).
#[cfg(windows)]
pub fn pick_folder(owner: isize) -> Option<String> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED};
    #[repr(C)]
    struct BrowseInfo {
        owner: isize,
        root: *const core::ffi::c_void,
        display: *mut u16,
        title: *const u16,
        flags: u32,
        callback: *const core::ffi::c_void,
        lparam: isize,
        image: i32,
    }
    #[link(name = "shell32")]
    extern "system" {
        fn SHBrowseForFolderW(info: *const BrowseInfo) -> *mut core::ffi::c_void;
        fn SHGetPathFromIDListW(pidl: *const core::ffi::c_void, path: *mut u16) -> i32;
    }
    let title: Vec<u16> = "Папка лаунчера или сборки".encode_utf16().chain(Some(0)).collect();
    let mut display = [0u16; 260];
    // BIF_RETURNONLYFSDIRS | BIF_EDITBOX | BIF_NEWDIALOGSTYLE | BIF_NONEWFOLDERBUTTON
    let info = BrowseInfo { owner, root: std::ptr::null(), display: display.as_mut_ptr(), title: title.as_ptr(), flags: 0x1 | 0x10 | 0x40 | 0x200, callback: std::ptr::null(), lparam: 0, image: 0 };
    // SAFETY: COM инициализируется в этом потоке и снимается после; структура и строки живы во время вызова;
    // PIDL освобождается CoTaskMemFree; буфер пути — 32 767 символов (длинные пути).
    unsafe {
        let hr = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let pidl = SHBrowseForFolderW(&info);
        let mut result = None;
        if !pidl.is_null() {
            let mut buf = vec![0u16; 32_767];
            if SHGetPathFromIDListW(pidl, buf.as_mut_ptr()) != 0 {
                let len = buf.iter().position(|c| *c == 0).unwrap_or(0);
                result = Some(std::ffi::OsString::from_wide(&buf[..len]).to_string_lossy().into_owned());
            }
            CoTaskMemFree(pidl as *const _);
        }
        if hr >= 0 {
            CoUninitialize();
        }
        result.filter(|p| !p.is_empty())
    }
}

#[cfg(not(windows))]
pub fn pick_folder(_owner: isize) -> Option<String> {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/".into());
    let tries: [(&str, Vec<&str>); 2] = [
        ("zenity", vec!["--file-selection", "--directory", "--title=Папка лаунчера или сборки"]),
        ("kdialog", vec!["--getexistingdirectory", home.as_str(), "--title", "Папка лаунчера или сборки"]),
    ];
    for (cmd, args) in tries {
        if let Ok(out) = std::process::Command::new(cmd).args(args).output() {
            let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if out.status.success() && !path.is_empty() {
                return Some(path);
            }
        }
    }
    None
}

/// Сколько потоков копирования.
pub fn workers() -> usize {
    copy::workers()
}
