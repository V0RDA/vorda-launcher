//! OptiFine (владелец 03.12: «добавить везде, для всех версий»). Три способа:
//! - **мод в Forge** — jar в `mods/` (OptiFine сам указывает минимальную версию Forge: «Forge 47.2.18» или «Forge #2847»,
//!   где #2847 — номер сборки, последняя часть `14.23.5.2847`);
//! - **Fabric через OptiFabric** (CurseForge 322385, Minecraft 1.14–1.20.4) — OptiFine и OptiFabric в `mods/`;
//! - **отдельно, «Minecraft + OptiFine»** (как у TLauncher/HMCL): ванильный jar + `optifine.Patcher` → библиотека
//!   `optifine:OptiFine:<mc>_<type>_<patch>`, launchwrapper (`launchwrapper-of` из самого OptiFine.jar, иначе
//!   `net.minecraft:launchwrapper:1.12`), профиль версии с `--tweakClass optifine.OptiFineTweaker`.
//!
//! NeoForge и Quilt OptiFine не поддерживает — объясняем и советуем Sodium/Embeddium + Iris/Oculus.
//!
//! Лицензия: OptiFine нельзя раздавать с чужих серверов. Мы его не перезаливаем: лаунчер игрока качает файл
//! с optifine.net (страница adloadx → прямая ссылка downloadx); если напрямую не идёт (Cloudflare режут в РФ) — те же
//! два адреса через зеркало VORDA (`net::MIRRORED`, сервер файл не хранит); зеркало BMCLAPI — последний запасной путь.
//! Хэшей у OptiFine нет, поэтому файл проверяется: ZIP, не меньше 512 КБ, внутри `optifine/OptiFineTweaker.class`.
//! Выбор игрока — в `.vorda/optifine.json` сборки (обновление сборки описание переписывает, этот файл — нет);
//! при каждом запуске jar возвращается в `mods/`, если его стёрли (но не если игрок выключил его сам).

use crate::account::Accounts;
use crate::content::{self, ContentKind};
use crate::net::{self, Expect};
use crate::runtime::{self, java, version, Layout, LoaderKind, Prepared};
use crate::util::{self, Cancel, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const LIST_URL: &str = "https://bmclapi2.bangbang93.com/optifine/versionList";
const BMCL: &str = "https://bmclapi2.bangbang93.com";
const OFFICIAL: &str = "https://optifine.net";
const LIST_TTL_MS: u64 = 6 * 3600 * 1000;
const MIN_JAR: u64 = 512 * 1024;
const MAX_JAR: u64 = 64 * 1024 * 1024;
const STATE: &str = "optifine.json";
/// OptiFabric (modmuss50) на CurseForge: файлы для Minecraft 1.14–1.20.4 (сверено 03.12).
pub const OPTIFABRIC_CF: u64 = 322385;
const TWEAKER: &str = "optifine.OptiFineTweaker";
const LAUNCH: &str = "net.minecraft.launchwrapper.Launch";
/// net.minecraft:launchwrapper:1.12 (libraries.minecraft.net, сверено 03.12).
const LW_SHA1: &str = "111e7bea9c968cdb3d06ef4632bf7ff0824d0f36";
const LW_SIZE: u64 = 32999;

// ---------- Список версий ----------

/// Строка списка BMCLAPI: `{mcversion, type: "HD_U" | "HD_U_I5", patch: "I6" | "pre4", filename, forge}`.
/// Стабильные: type «HD_U», patch — редакция (I6). Предварительные: type «HD_U_<редакция>», patch «preN», файл `preview_…`.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct OfVersion {
    pub mcversion: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub patch: String,
    pub filename: String,
    pub forge: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ForgeReq {
    /// «Forge 47.2.18» — не ниже этой версии.
    Min(Vec<u32>),
    /// «Forge #2847» — номер сборки не ниже (последняя часть 14.23.5.2847).
    Build(u32),
    /// «Forge N/A» или пусто — с Forge не работает (или не проверен автором).
    None,
}

impl OfVersion {
    /// Версия Minecraft как у Mojang: в списке встречаются «1.8.0» и «1.9.0».
    pub fn minecraft(&self) -> String {
        normalize_mc(&self.mcversion)
    }
    pub fn preview(&self) -> bool {
        self.filename.starts_with("preview_") || self.patch.starts_with("pre")
    }
    /// Редакция: «I6».
    pub fn edition(&self) -> String {
        if self.kind == "HD_U" { self.patch.clone() } else { self.kind.strip_prefix("HD_U_").unwrap_or(&self.kind).to_string() }
    }
    /// `1.20.1_HD_U_I6` / `1.20.1_HD_U_I5_pre4` — версия библиотеки, имя файла в `mods/` и ключ выбора игрока.
    pub fn id(&self) -> String {
        self.filename.trim_start_matches("preview_").trim_start_matches("OptiFine_").trim_end_matches(".jar").to_string()
    }
    /// «HD U I6» / «HD U I5 pre4».
    pub fn title(&self) -> String {
        let rest = self.id();
        let rest = rest.strip_prefix(&format!("{}_", self.mcversion)).unwrap_or(&rest).to_string();
        rest.replace('_', " ")
    }
    pub fn file_name(&self) -> String {
        format!("OptiFine_{}.jar", self.id())
    }
    fn rank(&self) -> (u32, u32, bool, u32) {
        let ed = self.edition();
        let mut chars = ed.chars();
        let letter = chars.next().map(|c| c as u32).unwrap_or(0);
        let number = chars.as_str().parse().unwrap_or(0);
        let pre = self.patch.strip_prefix("pre").and_then(|n| n.parse().ok()).unwrap_or(0);
        (letter, number, !self.preview(), pre)
    }
    pub fn forge_req(&self) -> ForgeReq {
        let text = self.forge.as_deref().unwrap_or_default().trim();
        let text = text.strip_prefix("Forge").unwrap_or(text).trim();
        if let Some(build) = text.strip_prefix('#') {
            return build.trim().parse().map(ForgeReq::Build).unwrap_or(ForgeReq::None);
        }
        match numbers(text) {
            Some(v) if !v.is_empty() => ForgeReq::Min(v),
            _ => ForgeReq::None,
        }
    }
    fn valid(&self) -> bool {
        let id = self.id();
        self.filename.ends_with(".jar")
            && !id.is_empty()
            && id.len() <= 80
            && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            && self.kind.starts_with("HD_U")
            && version::mc_tuple(&self.mcversion).is_some()
            && self.mcversion.bytes().all(|b| b.is_ascii_digit() || b == b'.')
    }
}

fn numbers(text: &str) -> Option<Vec<u32>> {
    text.split('.').map(|p| p.trim().parse::<u32>().ok()).collect()
}

pub fn normalize_mc(mc: &str) -> String {
    match mc.strip_suffix(".0") {
        Some(short) if short.matches('.').count() == 1 => short.to_string(),
        _ => mc.to_string(),
    }
}

pub fn parse_list(bytes: &[u8]) -> Vec<OfVersion> {
    serde_json::from_slice::<Vec<OfVersion>>(util::strip_bom(bytes)).unwrap_or_default().into_iter().filter(OfVersion::valid).collect()
}

/// Версии OptiFine для Minecraft `mc`: новые первыми, стабильная выше предварительных той же редакции.
pub fn versions_for(list: &[OfVersion], mc: &str) -> Vec<OfVersion> {
    let mut out: Vec<OfVersion> = list.iter().filter(|v| v.minecraft() == mc).cloned().collect();
    out.sort_by_key(|v| std::cmp::Reverse(v.rank()));
    out.dedup_by(|a, b| a.id() == b.id());
    out
}

/// Версия Forge сборки (`47.2.0`, `14.23.5.2860`, `1.12.2-14.23.5.2860`) подходит под требование OptiFine.
pub fn forge_fits(req: &ForgeReq, minecraft: &str, forge: &str) -> bool {
    let short = forge.strip_prefix(&format!("{minecraft}-")).unwrap_or(forge);
    let short = short.split('-').next().unwrap_or(short);
    let Some(have) = numbers(short) else { return false };
    match req {
        ForgeReq::None => false,
        ForgeReq::Build(n) => have.last().is_some_and(|b| b >= n),
        ForgeReq::Min(min) => {
            let len = have.len().max(min.len());
            let pad = |v: &[u32]| (0..len).map(|i| v.get(i).copied().unwrap_or(0)).collect::<Vec<_>>();
            pad(&have) >= pad(min)
        }
    }
}

/// Куда ставим OptiFine.
#[derive(Clone, Debug, PartialEq)]
pub enum Host {
    Standalone,
    /// Forge и его версия (если известна).
    Forge(Option<String>),
    OptiFabric,
}

/// Лучшая версия: новейшая стабильная, предварительная — только если стабильной нет. Для Forge — только те, где автор
/// указал версию Forge и она не выше версии сборки.
pub fn pick(list: &[OfVersion], mc: &str, host: &Host) -> Option<OfVersion> {
    let all = versions_for(list, mc);
    let fits: Vec<OfVersion> = match host {
        Host::Forge(forge) => all
            .into_iter()
            .filter(|v| {
                let req = v.forge_req();
                req != ForgeReq::None && forge.as_deref().is_none_or(|f| forge_fits(&req, mc, f))
            })
            .collect(),
        _ => all,
    };
    fits.iter().find(|v| !v.preview()).or_else(|| fits.first()).cloned()
}

/// Самая низкая версия Forge, с которой есть хоть один OptiFine для `mc` (для объяснения «обнови Forge»).
fn forge_needed(list: &[OfVersion], mc: &str) -> Option<String> {
    versions_for(list, mc).into_iter().filter(|v| v.forge_req() != ForgeReq::None).filter_map(|v| v.forge).last()
}

/// Без сети: может ли OptiFine в принципе встать в такую цель (точная версия — из списка, `info`).
pub fn possible(loader: &str, mc: &str) -> bool {
    let Some(t) = version::mc_tuple(mc) else { return false };
    let known = t >= (1, 7, 2);
    match loader {
        "vanilla" | "" | "forge" => known,
        "fabric" => optifabric_range(mc),
        _ => false,
    }
}

/// OptiFabric выходил для Minecraft 1.14–1.20.4.
pub fn optifabric_range(mc: &str) -> bool {
    version::mc_tuple(mc).is_some_and(|t| t >= (1, 14, 0) && t <= (1, 20, 4))
}

/// Почему OptiFine не встанет на этот загрузчик (пусто — встанет).
pub fn unsupported_reason(loader: &str, mc: &str) -> Option<String> {
    match loader {
        "neoforge" => Some("OptiFine не работает на NeoForge. Для FPS поставь Sodium или Embeddium, для шейдеров — Iris (или Oculus на 1.20.1): их добавит каталог «Шейдеры».".into()),
        "quilt" => Some("OptiFine не работает на Quilt. Для FPS и шейдеров поставь Sodium и Iris.".into()),
        "fabric" if !optifabric_range(mc) => Some(format!(
            "На Fabric OptiFine запускается только через OptiFabric, а он выходил для Minecraft 1.14–1.20.4, не для {mc}. Для FPS и шейдеров поставь Sodium и Iris — они лучше и быстрее."
        )),
        l if !matches!(l, "vanilla" | "" | "forge" | "fabric") => Some("OptiFine ставится только в Minecraft без модов, в Forge или в Fabric (через OptiFabric).".into()),
        _ => None,
    }
}

fn cache_dir(root: &Path) -> PathBuf {
    root.join("cache").join("optifine")
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedList {
    fetched_ms: u64,
    items: Vec<OfVersion>,
}

/// Список версий (BMCLAPI) с кэшем на 6 часов; без сети — кэш любой давности.
pub async fn version_list(root: &Path, cancel: Option<&Cancel>) -> Res<Vec<OfVersion>> {
    let file = cache_dir(root).join("versions.json");
    let saved: Option<SavedList> = util::read_json(&file, 8 * 1024 * 1024).ok().flatten();
    if let Some(s) = &saved {
        if util::time_ms().saturating_sub(s.fetched_ms) < LIST_TTL_MS && !s.items.is_empty() {
            return Ok(s.items.clone());
        }
    }
    match net::get_bytes(LIST_URL, 4 * 1024 * 1024, cancel).await {
        Ok(bytes) => {
            let items = parse_list(&bytes);
            if items.is_empty() {
                return saved.map(|s| s.items).ok_or_else(|| "Список версий OptiFine пришёл пустым.".to_string());
            }
            let _ = util::write_json(&file, &SavedList { fetched_ms: util::time_ms(), items: items.clone() });
            Ok(items)
        }
        Err(e) => saved.map(|s| s.items).filter(|i| !i.is_empty()).ok_or(e),
    }
}

// ---------- Скачивание ----------

/// Прямая ссылка со страницы optifine.net/adloadx: `downloadx?f=<файл>&x=<токен>`.
pub fn parse_download_link(html: &str, filename: &str) -> Option<String> {
    let start = html.find("downloadx?f=")?;
    let rest = &html[start..];
    let end = rest.find(['"', '\'', ' ', '>', '<']).unwrap_or(rest.len());
    let link = rest[..end].replace("&amp;", "&");
    let ok = link.starts_with(&format!("downloadx?f={filename}&x="))
        && link.len() <= 300
        && link.bytes().all(|b| b.is_ascii_alphanumeric() || b"?=&._-".contains(&b));
    ok.then(|| format!("{OFFICIAL}/{link}"))
}

/// Это настоящий OptiFine: ZIP, разумного размера, внутри `optifine/OptiFineTweaker.class`.
pub fn check_jar(path: &Path, min: u64) -> Res<()> {
    let len = std::fs::metadata(path).map(|m| m.len()).map_err(|_| "Файл OptiFine не найден.")?;
    if len < min || len > MAX_JAR {
        return Err("Файл OptiFine неполный или чужой (не тот размер).".into());
    }
    let file = std::fs::File::open(path).map_err(|_| "Не удалось открыть файл OptiFine.")?;
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(|_| "Файл OptiFine повреждён (это не архив).")?;
    if zip.by_name("optifine/OptiFineTweaker.class").is_err() {
        return Err("В скачанном файле нет OptiFine — похоже, сайт отдал страницу вместо файла.".into());
    }
    Ok(())
}

/// Скачивает OptiFine в кэш лаунчера: сначала с optifine.net, затем зеркало BMCLAPI. Уже скачанный — не качает.
pub async fn fetch_jar(root: &Path, v: &OfVersion, cancel: &Cancel) -> Res<PathBuf> {
    let dir = cache_dir(root);
    let dest = dir.join(v.file_name());
    if check_jar(&dest, MIN_JAR).is_ok() {
        return Ok(dest);
    }
    let tmp = dir.join(format!("{}.download", v.file_name()));
    let mut errors = Vec::new();
    let official = async {
        let page = net::get_bytes(&format!("{OFFICIAL}/adloadx?f={}", v.filename), 1024 * 1024, Some(cancel)).await?;
        parse_download_link(&String::from_utf8_lossy(&page), &v.filename).ok_or_else(|| "optifine.net не дал ссылку на файл".to_string())
    };
    let mirror = format!("{BMCL}/optifine/{}/{}/{}", v.mcversion, v.kind, v.patch);
    let first = official.await;
    for url in [first.map_err(|e| errors.push(e)).ok(), Some(mirror)].into_iter().flatten() {
        cancel.check()?;
        let _ = std::fs::remove_file(&tmp);
        match net::download(&url, &tmp, &Expect::default(), cancel, &|_: i64| {}).await {
            Ok(_) => match check_jar(&tmp, MIN_JAR) {
                Ok(()) => {
                    std::fs::rename(&tmp, &dest).map_err(|e| format!("Не удалось сохранить OptiFine ({e})."))?;
                    return Ok(dest);
                }
                Err(e) => errors.push(e),
            },
            Err(e) => errors.push(e),
        }
    }
    let _ = std::fs::remove_file(&tmp);
    cancel.check()?;
    // Все причины по порядку (optifine.net и зеркало VORDA, затем BMCLAPI): раньше в отчёт попадала только последняя.
    errors.dedup();
    Err(format!("Не удалось скачать OptiFine {} ни с optifine.net, ни через зеркала. {}", v.title(), errors.join(" · ")))
}

// ---------- Выбор игрока в сборке ----------

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Choice {
    /// mod | optifabric | standalone
    pub mode: String,
    /// `1.20.1_HD_U_I6`
    pub version: String,
    /// Файл в `mods/` (для mod/optifabric).
    pub file: String,
    /// Что поставили вместе с ним (OptiFabric и его зависимости) — уберём при выключении.
    pub extra: Vec<String>,
    /// Моды, которые выключили ради OptiFine (Embeddium, Oculus…) — включим обратно при выключении.
    pub disabled: Vec<String>,
    pub at: String,
    /// Для отдельной установки: строка из списка (нужна, чтобы собрать версию без сети).
    pub entry: Option<OfVersion>,
}

fn choice_path(dir: &Path) -> PathBuf {
    dir.join(".vorda").join(STATE)
}

pub fn choice(dir: &Path) -> Option<Choice> {
    util::read_json::<Choice>(&choice_path(dir), 64 * 1024).ok().flatten().filter(|c| !c.version.is_empty())
}

/// OptiFine включён в сборке (для подбора шейдеров).
pub fn enabled(dir: &Path) -> bool {
    choice(dir).is_some()
}

fn loader_of(dir: &Path) -> Res<(String, Option<(LoaderKind, Option<String>)>)> {
    let manifest = crate::library::read_manifest(dir)?;
    let mc = manifest.get("minecraft").and_then(Value::as_str).unwrap_or_default().to_string();
    let loader = runtime::parse_loader_spec(manifest.get("loader").and_then(Value::as_str))?;
    Ok((mc, loader))
}

fn host_of(loader: &Option<(LoaderKind, Option<String>)>, mc: &str) -> Result<Host, String> {
    match loader {
        None => Ok(Host::Standalone),
        Some((LoaderKind::Forge, v)) => Ok(Host::Forge(v.clone())),
        Some((LoaderKind::Fabric, _)) if optifabric_range(mc) => Ok(Host::OptiFabric),
        Some((k, _)) => Err(unsupported_reason(k.id(), mc).unwrap_or_default()),
    }
}

fn mode_id(host: &Result<Host, String>) -> &'static str {
    match host {
        Ok(Host::Standalone) => "standalone",
        Ok(Host::Forge(_)) => "mod",
        Ok(Host::OptiFabric) => "optifabric",
        Err(_) => "unsupported",
    }
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConflictMod {
    pub file: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VersionView {
    pub id: String,
    pub title: String,
    pub preview: bool,
    pub forge: Option<String>,
}

fn view(v: &OfVersion) -> VersionView {
    VersionView { id: v.id(), title: v.title(), preview: v.preview(), forge: v.forge.clone().filter(|_| v.forge_req() != ForgeReq::None) }
}

/// Состояние OptiFine в сборке для экрана настроек.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    /// mod | optifabric | standalone | unsupported
    pub mode: String,
    pub enabled: bool,
    /// Включён, но jar выключен игроком во вкладке «Содержимое».
    pub off_in_content: bool,
    pub installed: Option<VersionView>,
    /// Лучшая версия для этой сборки (None — нет или нет связи).
    pub available: Option<VersionView>,
    /// Почему нельзя (пусто — можно).
    pub reason: String,
    /// Что важно знать (OptiFabric против Sodium/Iris, шейдеры и т. п.).
    pub note: String,
    /// Включённые моды, которые с OptiFine не уживаются.
    pub conflicts: Vec<ConflictMod>,
    /// Ради OptiFine выключены (вернутся при выключении).
    pub disabled: Vec<String>,
}

/// Включённые моды, которые конфликтуют с OptiFine (Sodium, Embeddium, Rubidium, Iris, Oculus и движки отрисовки).
pub fn conflicts(dir: &Path, skip: &[String]) -> Vec<ConflictMod> {
    content::list(dir, ContentKind::Mods)
        .unwrap_or_default()
        .into_iter()
        .filter(|m| m.enabled && !skip.iter().any(|s| s.eq_ignore_ascii_case(&m.file)))
        .filter(|m| !m.file.to_ascii_lowercase().contains("optifine") && !m.file.to_ascii_lowercase().contains("optifabric"))
        .filter(|m| {
            let id = m.mod_id.clone().unwrap_or_default();
            [id.as_str(), m.name.as_str()].iter().any(|n| !n.is_empty() && crate::content_catalog::known_conflict(n, "optifine"))
        })
        .map(|m| ConflictMod { file: m.file, name: m.name })
        .collect()
}

fn mode_note(mode: &str) -> String {
    match mode {
        "mod" => "OptiFine — мод для Forge: графика, зум, шейдеры. Не уживается с Embeddium, Rubidium и Oculus. Скачивается с optifine.net.".into(),
        "optifabric" => "На Fabric OptiFine работает через OptiFabric: может ломать другие моды и несовместим с Sodium и Iris (они быстрее). Скачивается с optifine.net.".into(),
        "standalone" => "Minecraft + OptiFine без модов: шейдеры, зум, тонкая настройка графики. Скачивается с optifine.net и собирается при запуске.".into(),
        _ => String::new(),
    }
}

/// Сводка для сборки. Список версий — из кэша/сети; без связи `available` пуст, остальное есть.
pub async fn info(root: &Path, dir: &Path) -> Res<Info> {
    let (mc, loader) = loader_of(dir)?;
    let host = host_of(&loader, &mc);
    let mut out = Info { mode: mode_id(&host).into(), note: mode_note(mode_id(&host)), ..Info::default() };
    if let Err(reason) = &host {
        out.reason = reason.clone();
        return Ok(out);
    }
    let host = host.unwrap_or(Host::Standalone);
    let saved = choice(dir);
    if let Some(c) = &saved {
        out.enabled = true;
        out.disabled = c.disabled.clone();
        out.installed = Some(VersionView { id: c.version.clone(), title: c.entry.as_ref().map(OfVersion::title).unwrap_or_else(|| c.version.replace('_', " ")), preview: c.version.contains("_pre"), forge: None });
        if !c.file.is_empty() {
            let mods = dir.join("mods");
            out.off_in_content = !mods.join(&c.file).is_file() && mods.join(format!("{}.disabled", c.file)).is_file();
        }
    }
    out.conflicts = conflicts(dir, &[]);
    match version_list(root, None).await {
        Ok(list) => {
            out.available = pick(&list, &mc, &host).map(|v| view(&v));
            if out.available.is_none() && saved.is_none() {
                out.reason = no_version_reason(&list, &mc, &host);
            }
        }
        Err(e) => {
            if saved.is_none() {
                out.reason = format!("Не получили список версий OptiFine: {e}");
            }
        }
    }
    Ok(out)
}

fn no_version_reason(list: &[OfVersion], mc: &str, host: &Host) -> String {
    if versions_for(list, mc).is_empty() {
        return format!("Для Minecraft {mc} OptiFine пока не вышел.");
    }
    match host {
        Host::Forge(Some(f)) => match forge_needed(list, mc) {
            Some(need) => format!("OptiFine для {mc} требует {need} или новее, а в сборке Forge {f}. Обнови Forge в «Версии загрузчика»."),
            None => format!("OptiFine для {mc} пока не поддерживает Forge — только Minecraft без модов."),
        },
        Host::Forge(None) => format!("OptiFine для {mc} пока не поддерживает Forge — только Minecraft без модов."),
        _ => format!("Для Minecraft {mc} OptiFine пока не вышел."),
    }
}

fn mods_jar_name(v: &OfVersion) -> String {
    v.file_name()
}

fn remove_mod_file(dir: &Path, file: &str) {
    if file.is_empty() || !util::valid_file_name(file) {
        return;
    }
    let mods = dir.join("mods");
    let _ = std::fs::remove_file(mods.join(file));
    let _ = std::fs::remove_file(mods.join(format!("{file}.disabled")));
}

fn fatal_count(dir: &Path, mc: &str) -> usize {
    crate::library::verify_pack(dir, crate::compat::java_for(mc))
        .ok()
        .map(|v| v["issues"].as_array().map(|a| a.iter().filter(|i| i["severity"] == "fatal").count()).unwrap_or(0))
        .unwrap_or(0)
}

fn first_fatal(dir: &Path, mc: &str) -> String {
    crate::library::verify_pack(dir, crate::compat::java_for(mc))
        .ok()
        .and_then(|v| v["issues"].as_array().and_then(|a| a.iter().find(|i| i["severity"] == "fatal").and_then(|i| i["detail"].as_str().map(str::to_owned))))
        .unwrap_or_default()
}

/// Включить OptiFine в сборке. Конфликтующие моды без `disable_conflicts` — не трогаем, возвращаем их в `conflicts`
/// (`enabled: false`): игрок сам решает. `accounts` нужен только для OptiFabric (CurseForge).
pub async fn enable(root: &Path, dir: &Path, accounts: Option<&Accounts>, disable_conflicts: bool, cancel: &Cancel) -> Res<Info> {
    let (mc, loader) = loader_of(dir)?;
    let host = host_of(&loader, &mc)?;
    let list = version_list(root, Some(cancel)).await?;
    let Some(v) = pick(&list, &mc, &host) else {
        return Err(no_version_reason(&list, &mc, &host));
    };
    let old = choice(dir);
    let found = if host == Host::Standalone { Vec::new() } else { conflicts(dir, &[]) };
    if !found.is_empty() && !disable_conflicts {
        let mut out = info(root, dir).await?;
        out.reason = format!(
            "С OptiFine не уживаются: {}. Выключим их и включим OptiFine — или оставь как есть.",
            found.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", ")
        );
        return Ok(out);
    }
    let jar = fetch_jar(root, &v, cancel).await?;
    let mut new = Choice { mode: mode_id(&Ok(host.clone())).into(), version: v.id(), at: util::iso_now(), entry: Some(v.clone()), ..Choice::default() };
    if let Some(o) = &old {
        new.disabled = o.disabled.clone();
        new.extra = o.extra.clone();
    }
    if host != Host::Standalone {
        let before = fatal_count(dir, &mc);
        // Прошлая версия OptiFine — прочь (обновление или повторное включение).
        if let Some(o) = &old {
            if o.file != mods_jar_name(&v) {
                remove_mod_file(dir, &o.file);
            }
        }
        let mods = dir.join("mods");
        std::fs::create_dir_all(&mods).map_err(|e| format!("Нет доступа к папке mods ({e})."))?;
        let name = mods_jar_name(&v);
        std::fs::copy(&jar, mods.join(&name)).map_err(|e| format!("Не удалось положить OptiFine в mods ({e})."))?;
        let _ = std::fs::remove_file(mods.join(format!("{name}.disabled")));
        new.file = name.clone();
        let mut turned_off = Vec::new();
        for c in &found {
            if content::toggle(dir, ContentKind::Mods, &c.file, false, true).is_ok() {
                turned_off.push(c.file.clone());
            }
        }
        if host == Host::OptiFabric {
            let accounts = accounts.ok_or("Для OptiFabric нужен вход в аккаунт VORDA.")?;
            let has = content::list(dir, ContentKind::Mods).unwrap_or_default().iter().any(|m| m.enabled && m.mod_id.as_deref() == Some("optifabric"));
            if !has {
                match crate::modinstall::install(dir, crate::modinstall::ModSource::Curseforge { project_id: OPTIFABRIC_CF }, accounts, cancel).await {
                    Ok(r) if r.ok || (r.added.is_empty() && r.missing.is_empty() && r.issues.is_empty()) => new.extra.extend(r.added),
                    Ok(r) => {
                        rollback(dir, &name, &turned_off);
                        return Err(format!("OptiFabric для Minecraft {mc} не встал: {} Для FPS и шейдеров на Fabric лучше Sodium и Iris.", r.message));
                    }
                    Err(e) => {
                        rollback(dir, &name, &turned_off);
                        return Err(format!("OptiFabric не скачался: {e} Для FPS и шейдеров на Fabric лучше Sodium и Iris."));
                    }
                }
            }
        }
        // Мод сборки объявил OptiFine несовместимым (Create и др.) — не ломаем сборку молча.
        if fatal_count(dir, &mc) > before {
            let why = first_fatal(dir, &mc);
            rollback(dir, &name, &turned_off);
            for f in &new.extra {
                remove_mod_file(dir, f);
            }
            return Err(format!("С OptiFine сборка не запустится: {why} OptiFine не включён, сборка как была."));
        }
        new.disabled.extend(turned_off);
        new.disabled.sort();
        new.disabled.dedup();
    }
    util::write_json(&choice_path(dir), &new)?;
    info(root, dir).await
}

fn rollback(dir: &Path, name: &str, turned_off: &[String]) {
    remove_mod_file(dir, name);
    for f in turned_off {
        let _ = content::toggle(dir, ContentKind::Mods, f, true, true);
    }
}

/// Выключить: убрать jar (и поставленный с ним OptiFabric), вернуть выключенные ради него моды.
pub async fn disable(root: &Path, dir: &Path) -> Res<Info> {
    if let Some(c) = choice(dir) {
        remove_mod_file(dir, &c.file);
        for f in &c.extra {
            remove_mod_file(dir, f);
        }
        for f in &c.disabled {
            let _ = content::toggle(dir, ContentKind::Mods, f, true, true);
        }
        std::fs::remove_file(choice_path(dir)).map_err(|e| format!("Не удалось сохранить выбор ({e})."))?;
    }
    info(root, dir).await
}

// ---------- Запуск ----------

/// Перед запуском: мод — вернуть jar в `mods/`, если его стёрло обновление; отдельная установка — собрать версию
/// «Minecraft + OptiFine» и подменить ею подготовленную ваниль. Вторая часть ответа — строка для журнала запуска.
pub async fn for_launch(layout: &Layout, dir: &Path, prepared: Prepared, cancel: &Cancel) -> Res<(Prepared, Option<String>)> {
    let Some(c) = choice(dir) else { return Ok((prepared, None)) };
    if c.mode == "standalone" {
        if prepared.loader.is_some() {
            return Ok((prepared, Some("[VORDA] OptiFine: сборка уже не без модов — отдельный OptiFine пропущен (включи его заново в настройках)".into())));
        }
        let entry = match c.entry.clone() {
            Some(e) => e,
            None => {
                let list = version_list(&layout.root, Some(cancel)).await?;
                list.into_iter().find(|v| v.id() == c.version).ok_or("Версия OptiFine из настроек сборки пропала из списка. Выключи и включи OptiFine заново.")?
            }
        };
        let id = install_standalone(layout, &prepared, &entry, cancel).await.map_err(|e| format!("OptiFine: {e}"))?;
        let resolved = version::resolve(&layout.minecraft, &id)?;
        let note = format!("[VORDA] OptiFine {}: отдельная установка ({id})", entry.title());
        return Ok((Prepared { version_id: id, resolved, ..prepared }, Some(note)));
    }
    let mods = dir.join("mods");
    if c.file.is_empty() || mods.join(&c.file).is_file() || mods.join(format!("{}.disabled", c.file)).is_file() {
        return Ok((prepared, None));
    }
    // jar пропал (обновление сборки, ручная чистка) — вернуть из кэша или скачать заново.
    let restored = async {
        let entry = match c.entry.clone() {
            Some(e) => e,
            None => version_list(&layout.root, Some(cancel)).await?.into_iter().find(|v| v.id() == c.version).ok_or("версия пропала из списка")?,
        };
        let jar = fetch_jar(&layout.root, &entry, cancel).await?;
        std::fs::create_dir_all(&mods).map_err(|e| e.to_string())?;
        std::fs::copy(&jar, mods.join(&c.file)).map_err(|e| e.to_string())?;
        Ok::<_, String>(())
    }
    .await;
    let note = match restored {
        Ok(()) => format!("[VORDA] OptiFine: {} возвращён в mods (его не было)", c.file),
        Err(e) => format!("[VORDA] OptiFine: не удалось вернуть {} — {e}; игра запустится без него", c.file),
    };
    Ok((prepared, Some(note)))
}

/// id профиля: `1.20.1-OptiFine-HD-U-I6` (в id версий лаунчер не допускает «_»).
pub fn version_id(v: &OfVersion) -> String {
    let rest = v.id();
    let rest = rest.strip_prefix(&format!("{}_", v.mcversion)).unwrap_or(&rest).replace('_', "-");
    format!("{}-OptiFine-{rest}", v.minecraft())
}

fn local_library(name: &str, path: &Path, libraries: &Path) -> Value {
    let rel = path.strip_prefix(libraries).unwrap_or(path).to_string_lossy().replace('\\', "/");
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    json!({"name": name, "downloads": {"artifact": {"path": rel, "url": "", "sha1": util::sha1_file(path), "size": size}}})
}

/// Профиль «Minecraft + OptiFine»: наследует ваниль, главный класс launchwrapper, твикер OptiFine.
/// `legacy` — `minecraftArguments` ванили (до 1.13); у новых версий аргумент добавляется в `arguments.game`.
pub fn profile_json(id: &str, minecraft: &str, libraries: Vec<Value>, legacy: Option<&str>) -> Value {
    let mut profile = json!({
        "id": id,
        "inheritsFrom": minecraft,
        "type": "release",
        "mainClass": LAUNCH,
        "libraries": libraries,
    });
    match legacy {
        Some(args) => profile["minecraftArguments"] = json!(format!("{args} --tweakClass {TWEAKER}")),
        None => profile["arguments"] = json!({"game": ["--tweakClass", TWEAKER]}),
    }
    profile
}

/// Собирает отдельную установку (идемпотентно): библиотека OptiFine (через `optifine.Patcher`), launchwrapper, профиль.
pub async fn install_standalone(layout: &Layout, vanilla: &Prepared, v: &OfVersion, cancel: &Cancel) -> Res<String> {
    let id = version_id(v);
    if !version::valid_version_id(&id) {
        return Err("Недопустимая версия OptiFine.".into());
    }
    let libraries = layout.minecraft.join("libraries");
    let profile_path = version::version_path(&layout.minecraft, &id);
    if let Ok(resolved) = version::resolve(&layout.minecraft, &id) {
        let ready = resolved.libraries.iter().filter_map(|l| l.artifact()).all(|f| libraries.join(&f.path).is_file()) && resolved.main_class == LAUNCH;
        if ready {
            return Ok(id);
        }
    }
    let jar = fetch_jar(&layout.root, v, cancel).await?;
    let lib_version = v.id();
    let of_lib = libraries.join("optifine").join("OptiFine").join(&lib_version).join(format!("OptiFine-{lib_version}.jar"));
    std::fs::create_dir_all(of_lib.parent().unwrap_or(&libraries)).map_err(|e| format!("Нет доступа к папке библиотек ({e})."))?;
    let (has_patcher, wrapper) = inspect(&jar)?;
    let vanilla_jar = layout.minecraft.join("versions").join(&vanilla.resolved.jar_id).join(format!("{}.jar", vanilla.resolved.jar_id));
    if !vanilla_jar.is_file() {
        return Err("Не найден jar Minecraft — нажми «Починить».".into());
    }
    if check_jar(&of_lib, 64 * 1024).is_err() {
        let tmp = of_lib.with_extension("jar.tmp");
        let _ = std::fs::remove_file(&tmp);
        if has_patcher {
            let console = java::java_console(&layout.root, &vanilla.java_component);
            patch(&console, &vanilla_jar, &jar, &tmp, &layout.root, cancel).await?;
            check_jar(&tmp, 64 * 1024).map_err(|_| "Сборка OptiFine не удалась: Patcher выдал неполный файл.".to_string())?;
        } else {
            std::fs::copy(&jar, &tmp).map_err(|e| format!("Не удалось скопировать OptiFine ({e})."))?;
        }
        std::fs::rename(&tmp, &of_lib).map_err(|e| format!("Не удалось сохранить OptiFine ({e})."))?;
    }
    let mut libs = vec![local_library(&format!("optifine:OptiFine:{lib_version}"), &of_lib, &libraries)];
    match wrapper {
        Some((entry, group_artifact, ver)) => {
            let dest = libraries.join("optifine").join(group_artifact).join(&ver).join(format!("{group_artifact}-{ver}.jar"));
            if !dest.is_file() {
                extract(&jar, &entry, &dest)?;
            }
            libs.push(local_library(&format!("optifine:{group_artifact}:{ver}"), &dest, &libraries));
        }
        None => {
            let rel = "net/minecraft/launchwrapper/1.12/launchwrapper-1.12.jar";
            let url = format!("https://libraries.minecraft.net/{rel}");
            net::download(&url, &libraries.join(rel), &Expect { sha1: Some(LW_SHA1.into()), size: Some(LW_SIZE), sha256: None }, cancel, &|_: i64| {}).await?;
            libs.push(json!({"name": "net.minecraft:launchwrapper:1.12", "downloads": {"artifact": {"path": rel, "url": url, "sha1": LW_SHA1, "size": LW_SIZE}}}));
        }
    }
    let profile = profile_json(&id, &vanilla.version_id, libs, vanilla.resolved.legacy_args.as_deref());
    util::write_json(&profile_path, &profile)?;
    Ok(id)
}

/// Что внутри OptiFine.jar: есть ли Patcher и какой launchwrapper (запись в архиве, артефакт, версия).
fn inspect(jar: &Path) -> Res<(bool, Option<(String, &'static str, String)>)> {
    let file = std::fs::File::open(jar).map_err(|_| "Не удалось открыть OptiFine.")?;
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(|_| "Файл OptiFine повреждён.")?;
    let patcher = zip.by_name("optifine/Patcher.class").is_ok();
    let mut text = String::new();
    let of = zip.by_name("launchwrapper-of.txt").ok().map(|e| e.take(64).read_to_string(&mut text)).is_some();
    let ver = text.trim().to_string();
    if of && !ver.is_empty() && ver.len() <= 16 && ver.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.') {
        let entry = format!("launchwrapper-of-{ver}.jar");
        if zip.by_name(&entry).is_ok() {
            return Ok((patcher, Some((entry, "launchwrapper-of", ver))));
        }
    }
    if zip.by_name("launchwrapper-2.0.jar").is_ok() {
        return Ok((patcher, Some(("launchwrapper-2.0.jar".into(), "launchwrapper", "2.0".into()))));
    }
    Ok((patcher, None))
}

fn extract(jar: &Path, entry: &str, dest: &Path) -> Res<()> {
    let file = std::fs::File::open(jar).map_err(|_| "Не удалось открыть OptiFine.")?;
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(|_| "Файл OptiFine повреждён.")?;
    let mut e = zip.by_name(entry).map_err(|_| "В OptiFine нет launchwrapper.")?;
    let mut bytes = Vec::new();
    (&mut e).take(8 * 1024 * 1024).read_to_end(&mut bytes).map_err(|_| "Не удалось распаковать launchwrapper.")?;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    util::atomic_write(dest, &bytes)
}

/// `java -cp OptiFine.jar optifine.Patcher <vanilla.jar> <OptiFine.jar> <out.jar>` — как установщик OptiFine и HMCL.
async fn patch(java: &Path, vanilla: &Path, optifine: &Path, out: &Path, root: &Path, cancel: &Cancel) -> Res<()> {
    if !java.is_file() {
        return Err("Java для сборки OptiFine не найдена — нажми «Починить».".into());
    }
    let log_path = root.join("logs").join("optifine-patcher.log");
    let _ = std::fs::create_dir_all(log_path.parent().unwrap_or(root));
    let log = std::fs::File::create(&log_path).map_err(|e| e.to_string())?;
    let mut command = tokio::process::Command::new(java);
    command
        .arg("-cp")
        .arg(optifine)
        .arg("optifine.Patcher")
        .arg(vanilla)
        .arg(optifine)
        .arg(out)
        .current_dir(out.parent().unwrap_or(root))
        .stdin(std::process::Stdio::null())
        .stdout(log.try_clone().map_err(|e| e.to_string())?)
        .stderr(log)
        .kill_on_drop(true);
    for key in ["JAVA_TOOL_OPTIONS", "_JAVA_OPTIONS", "JDK_JAVA_OPTIONS", "CLASSPATH"].iter().chain(crate::platform::process::foreign_env()) {
        command.env_remove(key);
    }
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut child = command.spawn().map_err(|_| "Не удалось запустить Java для сборки OptiFine.")?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(300);
    let status = loop {
        if cancel.is_canceled() {
            let _ = child.kill().await;
            return Err(util::CANCELED.into());
        }
        if std::time::Instant::now() > deadline {
            let _ = child.kill().await;
            return Err("Сборка OptiFine зависла и остановлена.".into());
        }
        match tokio::time::timeout(std::time::Duration::from_millis(500), child.wait()).await {
            Ok(status) => break status.map_err(|_| "Сборка OptiFine прервалась.")?,
            Err(_) => continue,
        }
    };
    if !status.success() {
        let tail = util::read_tail(&log_path, 1500).unwrap_or_default();
        return Err(format!("Patcher OptiFine завершился с ошибкой.\n{}", tail.lines().rev().take(3).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n")));
    }
    Ok(())
}

// ---------- Команды ----------

type CoreState<'a> = tauri::State<'a, Arc<crate::Core>>;

/// Версии OptiFine для Minecraft (экран «Создать»: карточка «Minecraft + OptiFine»).
#[tauri::command]
pub async fn optifine_versions(core: CoreState<'_>, minecraft: String) -> Res<Vec<VersionView>> {
    if !version::valid_version_id(&minecraft) {
        return Err("Недопустимая версия Minecraft.".into());
    }
    let root = core.layout()?.root;
    Ok(versions_for(&version_list(&root, None).await?, &minecraft).iter().map(view).collect())
}

#[tauri::command]
pub async fn optifine_info(core: CoreState<'_>, slug: String) -> Res<Info> {
    let layout = core.layout()?;
    let dir = crate::library::instance_dir(&layout, &slug)?;
    info(&layout.root, &dir).await
}

/// Включить/выключить OptiFine в сборке. `disableConflicts` — выключить мешающие моды (иначе вернутся в `conflicts`).
#[tauri::command]
pub async fn optifine_set(core: CoreState<'_>, slug: String, on: bool, disable_conflicts: Option<bool>) -> Res<Info> {
    let core = core.inner().clone();
    if core.game.running_slug().as_deref() == Some(slug.as_str()) {
        return Err("Сначала закрой игру с этой сборкой.".into());
    }
    let layout = core.layout()?;
    let dir = crate::library::instance_dir(&layout, &slug)?;
    let out = if on { enable(&layout.root, &dir, Some(&core.accounts), disable_conflicts.unwrap_or(false), &Cancel::new()).await? } else { disable(&layout.root, &dir).await? };
    core.emit("vorda:library-changed", json!({"slug": slug}));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn of(mc: &str, kind: &str, patch: &str, file: &str, forge: Option<&str>) -> OfVersion {
        OfVersion { mcversion: mc.into(), kind: kind.into(), patch: patch.into(), filename: file.into(), forge: forge.map(str::to_owned) }
    }

    fn sample() -> Vec<OfVersion> {
        let raw = br#"[
          {"_id":"a","mcversion":"1.20.1","type":"HD_U_I5","patch":"pre4","filename":"preview_OptiFine_1.20.1_HD_U_I5_pre4.jar","forge":"Forge 47.0.3"},
          {"mcversion":"1.20.1","type":"HD_U","patch":"I5","filename":"OptiFine_1.20.1_HD_U_I5.jar","forge":"Forge 47.0.35"},
          {"mcversion":"1.20.1","type":"HD_U","patch":"I6","filename":"OptiFine_1.20.1_HD_U_I6.jar","forge":"Forge 47.2.18"},
          {"mcversion":"1.12.2","type":"HD_U","patch":"E3","filename":"OptiFine_1.12.2_HD_U_E3.jar","forge":"Forge #2795"},
          {"mcversion":"1.12.2","type":"HD_U","patch":"G5","filename":"OptiFine_1.12.2_HD_U_G5.jar","forge":"Forge #2847"},
          {"mcversion":"1.12.2","type":"HD_U","patch":"C5","filename":"OptiFine_1.12.2_HD_U_C5.jar","forge":"Forge N/A"},
          {"mcversion":"1.21.10","type":"HD_U_J7","patch":"pre5","filename":"preview_OptiFine_1.21.10_HD_U_J7_pre5.jar","forge":"Forge N/A"},
          {"mcversion":"1.21.10","type":"HD_U_J7","patch":"pre2","filename":"preview_OptiFine_1.21.10_HD_U_J7_pre2.jar","forge":"Forge N/A"},
          {"mcversion":"1.8.0","type":"HD_U","patch":"I7","filename":"OptiFine_1.8.0_HD_U_I7.jar","forge":null},
          {"mcversion":"21w08b","type":"HD_U_G8","patch":"pre1","filename":"preview_OptiFine_21w08b_HD_U_G8_pre1.jar","forge":null},
          {"mcversion":"1.16.5","type":"HD_U","patch":"G8","filename":"../evil.jar","forge":"Forge 36.1.0"}
        ]"#;
        parse_list(raw)
    }

    #[test]
    fn parses_and_names() {
        let list = sample();
        assert_eq!(list.len(), 9, "снимки и чужие имена файлов отброшены");
        let i6 = list.iter().find(|v| v.patch == "I6").unwrap();
        assert_eq!(i6.id(), "1.20.1_HD_U_I6");
        assert_eq!(i6.title(), "HD U I6");
        assert_eq!(i6.edition(), "I6");
        assert_eq!(i6.file_name(), "OptiFine_1.20.1_HD_U_I6.jar");
        assert_eq!(version_id(i6), "1.20.1-OptiFine-HD-U-I6");
        let pre = list.iter().find(|v| v.patch == "pre4").unwrap();
        assert!(pre.preview());
        assert_eq!(pre.edition(), "I5");
        assert_eq!(pre.id(), "1.20.1_HD_U_I5_pre4");
        assert_eq!(pre.title(), "HD U I5 pre4");
        let old = list.iter().find(|v| v.mcversion == "1.8.0").unwrap();
        assert_eq!(old.minecraft(), "1.8");
        assert_eq!(version_id(old), "1.8-OptiFine-HD-U-I7");
        assert!(version::valid_version_id(&version_id(old)));
        assert_eq!(normalize_mc("1.20"), "1.20");
        assert_eq!(normalize_mc("1.9.0"), "1.9");
    }

    #[test]
    fn picks_newest_stable_then_preview() {
        let list = sample();
        assert_eq!(pick(&list, "1.20.1", &Host::Standalone).unwrap().id(), "1.20.1_HD_U_I6");
        assert_eq!(pick(&list, "1.12.2", &Host::Standalone).unwrap().id(), "1.12.2_HD_U_G5", "порядок списка не важен");
        assert_eq!(pick(&list, "1.21.10", &Host::Standalone).unwrap().id(), "1.21.10_HD_U_J7_pre5", "только предварительные — новейшая");
        assert_eq!(pick(&list, "1.8", &Host::Standalone).unwrap().id(), "1.8.0_HD_U_I7");
        assert!(pick(&list, "1.19.2", &Host::Standalone).is_none());
    }

    #[test]
    fn forge_requirements() {
        assert_eq!(of("1.12.2", "HD_U", "G5", "x.jar", Some("Forge #2847")).forge_req(), ForgeReq::Build(2847));
        assert_eq!(of("1.20.1", "HD_U", "I6", "x.jar", Some("Forge 47.2.18")).forge_req(), ForgeReq::Min(vec![47, 2, 18]));
        assert_eq!(of("1.21.10", "HD_U_J7", "pre5", "x.jar", Some("Forge N/A")).forge_req(), ForgeReq::None);
        assert_eq!(of("1.8", "HD_U", "I7", "x.jar", None).forge_req(), ForgeReq::None);
        assert!(forge_fits(&ForgeReq::Build(2847), "1.12.2", "14.23.5.2860"));
        assert!(forge_fits(&ForgeReq::Build(2847), "1.12.2", "1.12.2-14.23.5.2847"));
        assert!(!forge_fits(&ForgeReq::Build(2847), "1.12.2", "14.23.5.2768"));
        assert!(forge_fits(&ForgeReq::Min(vec![47, 2, 18]), "1.20.1", "47.3.0"));
        assert!(forge_fits(&ForgeReq::Min(vec![47, 2, 18]), "1.20.1", "47.2.18"));
        assert!(!forge_fits(&ForgeReq::Min(vec![47, 2, 18]), "1.20.1", "47.1.3"));
        assert!(!forge_fits(&ForgeReq::None, "1.20.1", "47.3.0"));

        let list = sample();
        assert_eq!(pick(&list, "1.20.1", &Host::Forge(Some("47.3.0".into()))).unwrap().id(), "1.20.1_HD_U_I6");
        assert_eq!(pick(&list, "1.20.1", &Host::Forge(Some("47.1.0".into()))).unwrap().id(), "1.20.1_HD_U_I5", "старый Forge — старый OptiFine");
        assert_eq!(pick(&list, "1.20.1", &Host::Forge(Some("47.0.10".into()))).unwrap().id(), "1.20.1_HD_U_I5_pre4", "стабильные требуют новее — предварительная");
        assert!(pick(&list, "1.21.10", &Host::Forge(Some("60.0.1".into()))).is_none(), "Forge N/A — не для Forge");
        assert_eq!(pick(&list, "1.12.2", &Host::Forge(Some("14.23.5.2800".into()))).unwrap().id(), "1.12.2_HD_U_E3");
        assert!(no_version_reason(&list, "1.20.1", &Host::Forge(Some("46.0.1".into()))).contains("Forge 47.0.3"));
        assert!(no_version_reason(&list, "1.21.10", &Host::Forge(Some("60.0.1".into()))).contains("не поддерживает Forge"));
    }

    #[test]
    fn loaders_and_reasons() {
        assert!(possible("forge", "1.7.10") && possible("vanilla", "1.21.4") && possible("forge", "1.12.2"));
        assert!(possible("fabric", "1.16.5") && !possible("fabric", "1.21.1"));
        assert!(!possible("neoforge", "1.21.1") && !possible("quilt", "1.20.1") && !possible("paper", "1.20.1"));
        assert!(unsupported_reason("neoforge", "1.21.1").unwrap().contains("NeoForge"));
        assert!(unsupported_reason("fabric", "1.21.1").unwrap().contains("OptiFabric"));
        assert!(unsupported_reason("fabric", "1.18.2").is_none());
        assert!(unsupported_reason("forge", "1.20.1").is_none());
        assert_eq!(host_of(&None, "1.20.1"), Ok(Host::Standalone));
        assert_eq!(host_of(&Some((LoaderKind::Forge, Some("47.2.0".into()))), "1.20.1"), Ok(Host::Forge(Some("47.2.0".into()))));
        assert_eq!(host_of(&Some((LoaderKind::Fabric, None)), "1.18.2"), Ok(Host::OptiFabric));
        assert!(host_of(&Some((LoaderKind::NeoForge, None)), "1.21.1").is_err());
    }

    #[test]
    fn download_link_from_page() {
        let html = r#"<a href='downloadx?f=OptiFine_1.12.2_HD_U_G5.jar&x=b11898e63c041e07a016d3eb930ac323' onclick='onDownload()'>OptiFine_1.12.2_HD_U_G5.jar</a>"#;
        assert_eq!(parse_download_link(html, "OptiFine_1.12.2_HD_U_G5.jar").as_deref(), Some("https://optifine.net/downloadx?f=OptiFine_1.12.2_HD_U_G5.jar&x=b11898e63c041e07a016d3eb930ac323"));
        assert!(parse_download_link(html, "OptiFine_1.20.1_HD_U_I6.jar").is_none(), "чужой файл");
        assert!(parse_download_link("<html>нет ссылки</html>", "a.jar").is_none());
        assert!(parse_download_link(r#"href="downloadx?f=a.jar&x=1/../../x""#, "a.jar").is_none());
    }

    fn zip_with(path: &Path, entries: &[(&str, &[u8])]) {
        let file = std::fs::File::create(path).unwrap();
        let mut w = zip::ZipWriter::new(file);
        for (name, data) in entries {
            w.start_file(*name, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap();
    }

    #[test]
    fn jar_validation_and_inspection() {
        let dir = tempfile::tempdir().unwrap();
        let good = dir.path().join("of.jar");
        let pad = vec![7u8; 600 * 1024];
        zip_with(&good, &[("optifine/OptiFineTweaker.class", b"cafe"), ("optifine/Patcher.class", b"x"), ("launchwrapper-of.txt", b"2.3\n"), ("launchwrapper-of-2.3.jar", b"lw"), ("pad.bin", &pad)]);
        assert!(check_jar(&good, MIN_JAR).is_ok());
        let (patcher, wrapper) = inspect(&good).unwrap();
        assert!(patcher);
        assert_eq!(wrapper, Some(("launchwrapper-of-2.3.jar".into(), "launchwrapper-of", "2.3".into())));
        let lw = dir.path().join("lw").join("launchwrapper-of-2.3.jar");
        extract(&good, "launchwrapper-of-2.3.jar", &lw).unwrap();
        assert_eq!(std::fs::read(&lw).unwrap(), b"lw");

        let old = dir.path().join("old.jar");
        zip_with(&old, &[("optifine/OptiFineTweaker.class", b"cafe"), ("Config.class", b"x"), ("pad.bin", &pad)]);
        assert_eq!(inspect(&old).unwrap(), (false, None), "старый OptiFine — launchwrapper 1.12");

        let small = dir.path().join("small.jar");
        zip_with(&small, &[("optifine/OptiFineTweaker.class", b"cafe")]);
        assert!(check_jar(&small, MIN_JAR).is_err());
        let html = dir.path().join("page.jar");
        std::fs::write(&html, vec![b'<'; 700 * 1024]).unwrap();
        assert!(check_jar(&html, MIN_JAR).is_err());
        let other = dir.path().join("other.jar");
        zip_with(&other, &[("net/x.class", b"x"), ("pad.bin", &pad)]);
        assert!(check_jar(&other, MIN_JAR).unwrap_err().contains("нет OptiFine"));
    }

    /// Профиль наследует ваниль: главный класс launchwrapper, библиотеки OptiFine первыми, jar — ванильный,
    /// твикер в старых (`minecraftArguments`) и новых (`arguments.game`) версиях.
    #[test]
    fn profile_resolves_over_vanilla() {
        let dir = tempfile::tempdir().unwrap();
        let mc = dir.path();
        let write = |id: &str, v: Value| {
            let p = version::version_path(mc, id);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, serde_json::to_vec(&v).unwrap()).unwrap();
        };
        write("1.12.2", json!({"id": "1.12.2", "mainClass": "net.minecraft.client.main.Main", "minecraftArguments": "--username ${auth_player_name} --version ${version_name}",
            "downloads": {"client": {"url": "https://piston-data.mojang.com/c.jar", "sha1": "a", "size": 1}}, "javaVersion": {"component": "jre-legacy", "majorVersion": 8},
            "libraries": [{"name": "net.sf.jopt-simple:jopt-simple:5.0.3"}]}));
        let lib = json!({"name": "optifine:OptiFine:1.12.2_HD_U_G5", "downloads": {"artifact": {"path": "optifine/OptiFine/1.12.2_HD_U_G5/OptiFine-1.12.2_HD_U_G5.jar", "url": "", "size": 5}}});
        let lw = json!({"name": "net.minecraft:launchwrapper:1.12", "downloads": {"artifact": {"path": "net/minecraft/launchwrapper/1.12/launchwrapper-1.12.jar", "url": "https://libraries.minecraft.net/net/minecraft/launchwrapper/1.12/launchwrapper-1.12.jar", "sha1": LW_SHA1, "size": LW_SIZE}}});
        write("1.12.2-OptiFine-HD-U-G5", profile_json("1.12.2-OptiFine-HD-U-G5", "1.12.2", vec![lib.clone(), lw], Some("--username ${auth_player_name} --version ${version_name}")));
        let r = version::resolve(mc, "1.12.2-OptiFine-HD-U-G5").unwrap();
        assert_eq!(r.main_class, LAUNCH);
        assert_eq!(r.jar_id, "1.12.2");
        assert_eq!(r.java.component.as_deref(), Some("jre-legacy"));
        assert!(r.legacy_args.as_deref().unwrap().ends_with("--tweakClass optifine.OptiFineTweaker"));
        assert_eq!(r.libraries[0].name, "optifine:OptiFine:1.12.2_HD_U_G5");
        assert!(r.libraries[0].artifact().unwrap().url.is_none(), "свой файл — не качается");
        assert_eq!(r.libraries.len(), 3);
        let items = runtime::mojang::file_items(mc, &r).unwrap();
        assert!(items.iter().any(|i| i.label == "launchwrapper-1.12.jar"));
        assert!(!items.iter().any(|i| i.label.starts_with("OptiFine")));

        write("1.20.1", json!({"id": "1.20.1", "mainClass": "net.minecraft.client.main.Main",
            "arguments": {"game": ["--username", "${auth_player_name}"], "jvm": ["-cp", "${classpath}"]},
            "downloads": {"client": {"url": "https://piston-data.mojang.com/c.jar", "sha1": "a", "size": 1}}, "javaVersion": {"component": "java-runtime-gamma", "majorVersion": 17}}));
        write("1.20.1-OptiFine-HD-U-I6", profile_json("1.20.1-OptiFine-HD-U-I6", "1.20.1", vec![lib], None));
        let r = version::resolve(mc, "1.20.1-OptiFine-HD-U-I6").unwrap();
        assert!(r.legacy_args.is_none());
        let game: Vec<String> = r.game_args.iter().flat_map(|a| a.values(Default::default()).into_iter().map(str::to_owned).collect::<Vec<_>>()).collect();
        assert_eq!(game, vec!["--username", "${auth_player_name}", "--tweakClass", "optifine.OptiFineTweaker"]);
        assert_eq!(r.java.major_version, Some(17));
    }

    #[test]
    fn choice_round_trip_and_conflicts() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!enabled(dir.path()));
        let c = Choice { mode: "mod".into(), version: "1.20.1_HD_U_I6".into(), file: "OptiFine_1.20.1_HD_U_I6.jar".into(), ..Choice::default() };
        util::write_json(&choice_path(dir.path()), &c).unwrap();
        assert_eq!(choice(dir.path()), Some(c));
        assert!(enabled(dir.path()));
        // Embeddium по имени файла без описания мода тоже ловится через название.
        let mods = dir.path().join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        zip_with(&mods.join("embeddium-0.3.jar"), &[("META-INF/mods.toml", b"modLoader=\"javafml\"\nloaderVersion=\"[47,)\"\n[[mods]]\nmodId=\"embeddium\"\nversion=\"0.3\"\ndisplayName=\"Embeddium\"\n")]);
        zip_with(&mods.join("jei.jar"), &[("META-INF/mods.toml", b"modLoader=\"javafml\"\nloaderVersion=\"[47,)\"\n[[mods]]\nmodId=\"jei\"\nversion=\"1\"\n")]);
        let found = conflicts(dir.path(), &[]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].file, "embeddium-0.3.jar");
    }

    /// Живая проверка скачивания (сеть, ~3 МБ, ничего не запускается):
    /// `VORDA_TEST_ROOT=папка cargo test --lib live_optifine_download -- --ignored --nocapture`.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn live_optifine_download() {
        let root = PathBuf::from(std::env::var("VORDA_TEST_ROOT").expect("VORDA_TEST_ROOT"));
        let list = version_list(&root, None).await.unwrap();
        println!("версий: {}", list.len());
        let v = pick(&list, "1.12.2", &Host::Forge(Some("14.23.5.2860".into()))).unwrap();
        let jar = fetch_jar(&root, &v, &Cancel::new()).await.unwrap();
        println!("{} → {} ({} байт)", v.id(), jar.display(), std::fs::metadata(&jar).unwrap().len());
        println!("{:?}", inspect(&jar).unwrap());
    }

    /// Живая проверка пути «только через зеркало VORDA» — как у игрока, у которого optifine.net режет провайдер
    /// (обращения тестеров 04.12): страница ссылки и файл берутся с `playvorda.ru/mirror/optifine.net/…` тем же
    /// клиентом ядра (белый список, подпись зеркала). `cargo test --lib live_optifine_via_mirror -- --ignored --nocapture`.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn live_optifine_via_mirror() {
        let name = "OptiFine_1.20.1_HD_U_I6.jar";
        let page_url = net::mirror_url(&reqwest::Url::parse(&format!("{OFFICIAL}/adloadx?f={name}")).unwrap()).unwrap();
        let page = net::get_bytes(&page_url, 1024 * 1024, None).await.unwrap();
        let link = parse_download_link(&String::from_utf8_lossy(&page), name).expect("ссылка на файл со страницы зеркала");
        let file_url = net::mirror_url(&reqwest::Url::parse(&link).unwrap()).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join(name);
        net::download(&file_url, &dest, &Expect::default(), &Cancel::new(), &|_: i64| {}).await.unwrap();
        check_jar(&dest, MIN_JAR).unwrap();
        println!("через зеркало: {} байт", std::fs::metadata(&dest).unwrap().len());
    }
}
