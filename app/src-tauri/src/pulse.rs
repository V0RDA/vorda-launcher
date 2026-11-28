//! Пульс сборки (docs/features/pulse.md): VORDA Nexus во время лагов снимает стеки и пишет `.vorda/pulse.json`
//! (доли модов во времени кадра и тика, тип нагрузки, просадки). Ядро после игры кладёт сессию в историю и
//! советует, что делать, — только существующими механизмами:
//! - выключить мод — шаг `toggle_mod` исполнителя планов `packtools` (снимок → шаг → проверка сборки);
//! - заменить на аналог из `packs/optimization-recipes.json` — шаг `replace_mod_version` с пином рецепта (modinstall);
//! - FPS-бустер — настройка сборки `boost: on`, как `boost_set`;
//! - память — ручная память сборки в пределах `memory_plan` (никогда больше «RAM − 2 ГБ»).
//!
//! Любое применение — со снимком и откатом `packtools::undo(dir, "pulse")`. Мод, от которого зависят другие,
//! выключить не предлагаем — только объясняем. Ничего не применяется само.
use crate::account::Accounts;
use crate::content::{self, ContentItem};
use crate::game::MemoryPlan;
use crate::packtools::{self, Plan, Recipe, Step};
use crate::runtime::Layout;
use crate::util::{self, Cancel, Res};
use crate::{boost, library, maintenance, runtime};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------------------------
// Внутренний флаг: Пульс — сюрприз к обновлению 01.12, в публичных сборках его не видно
// ---------------------------------------------------------------------------------------------

/// Первый замок — флаг **сборки**, как у Киноленты и Музея: Пульс есть только в сборке ядра с переменной окружения
/// `VORDA_PULSE=1` при компиляции (вместе с `VITE_VORDA_PULSE=1` для интерфейса). В публичной сборке он выключен
/// навсегда: `labs.json` и переменная при запуске ничего не меняют (аудит R2-2).
pub const BUILD: bool = match option_env!("VORDA_PULSE") {
    Some(v) => v.len() == 1 && v.as_bytes()[0] == b'1',
    None => false,
};

static ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Второй замок — во внутренней сборке Пульс всё равно выключен, пока его не включит тестер: файл
/// `<данные лаунчера>/labs.json` с `{"pulse": true}` (`%APPDATA%/ru.playvorda.launcher/labs.json`) или переменная
/// окружения `VORDA_PULSE=1` при запуске. Читается при старте ядра.
pub fn init(data: &Path) {
    ENABLED.store(flag(data, std::env::var("VORDA_PULSE").ok().as_deref()), std::sync::atomic::Ordering::Relaxed);
}

fn flag(data: &Path, env: Option<&str>) -> bool {
    BUILD && runtime_flag(data, env)
}

fn runtime_flag(data: &Path, env: Option<&str>) -> bool {
    let from_file = util::read_json::<Value>(&data.join("labs.json"), 16 * 1024).ok().flatten().and_then(|v| v["pulse"].as_bool()).unwrap_or(false);
    from_file || env.is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
}

pub fn enabled() -> bool {
    ENABLED.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn ensure_enabled() -> Res<()> {
    if enabled() { Ok(()) } else { Err("Эта функция пока недоступна в этой версии лаунчера.".into()) }
}

const HISTORY_KEPT: usize = 20;
/// Виновник — мод с долей времени кадра или тика не меньше 15 %.
pub const CULPRIT_MIN: f64 = 0.15;
/// Меньше выборок — данных мало, виновника не называем.
pub const MIN_SAMPLES: u64 = 30;
/// Заметные лаги: 10 с просадок или 5 % сессии.
const LAG_SECONDS: f64 = 10.0;
const LAG_PART: f64 = 0.05;
const GC_HIGH: f64 = 0.10;

// ---------------------------------------------------------------------------------------------
// Отчёт Nexus
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Report {
    pub version: u32,
    pub mod_version: String,
    pub minecraft: String,
    pub loader: String,
    pub started_at: String,
    pub updated_at: String,
    pub session_seconds: f64,
    pub fps: Fps,
    pub tps: Tps,
    pub samples: Samples,
    pub overhead_pct: f64,
    pub gc_seconds: f64,
    pub heap: Heap,
    pub kinds: BTreeMap<String, f64>,
    pub mods: Vec<ModShare>,
    pub episodes: Vec<Episode>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Fps {
    pub avg: f64,
    pub normal: f64,
    pub lag_seconds: f64,
    pub min: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Tps {
    pub avg_mspt: f64,
    pub lag_seconds: f64,
    pub worst_mspt: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Samples {
    pub render: u64,
    pub server: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Heap {
    pub max_mb: u64,
    pub peak_mb: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ModShare {
    pub id: String,
    pub jar: String,
    /// Доля времени кадра (выборки потока рендера во время просадок), 0…1.
    pub frame: f64,
    /// Доля времени тика сервера, 0…1.
    pub tick: f64,
    pub kind: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Episode {
    pub at: String,
    pub seconds: f64,
    pub kind: String,
    pub min_fps: f64,
    pub max_mspt: f64,
}

fn report_path(dir: &Path) -> PathBuf {
    dir.join(".vorda").join("pulse.json")
}

fn clamp01(v: f64) -> f64 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}

fn finite(v: f64) -> f64 {
    if v.is_finite() && v >= 0.0 { v.min(1e7) } else { 0.0 }
}

/// Разбор отчёта Nexus с проверкой: чужой формат — `None`, числа зажаты, списки обрезаны.
pub fn parse_report(v: Value) -> Option<Report> {
    let mut r: Report = serde_json::from_value(v).ok()?;
    if r.version != 1 {
        return None;
    }
    let id_ok = |s: &str| !s.is_empty() && s.len() <= 96 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.:+ ".contains(&b));
    r.mods.retain(|m| id_ok(&m.id));
    r.mods.truncate(12);
    for m in &mut r.mods {
        m.frame = clamp01(m.frame);
        m.tick = clamp01(m.tick);
        if !util::valid_file_name(&m.jar) {
            m.jar.clear();
        }
    }
    r.episodes.truncate(40);
    for k in r.kinds.values_mut() {
        *k = clamp01(*k);
    }
    r.kinds.retain(|k, _| matches!(k.as_str(), "render" | "gpu" | "ticks" | "world" | "entities" | "gc"));
    r.session_seconds = finite(r.session_seconds);
    r.fps.avg = finite(r.fps.avg);
    r.fps.normal = finite(r.fps.normal);
    r.fps.min = finite(r.fps.min);
    r.fps.lag_seconds = finite(r.fps.lag_seconds);
    r.tps.lag_seconds = finite(r.tps.lag_seconds);
    r.tps.avg_mspt = finite(r.tps.avg_mspt);
    r.tps.worst_mspt = finite(r.tps.worst_mspt);
    r.gc_seconds = finite(r.gc_seconds);
    r.overhead_pct = finite(r.overhead_pct);
    Some(r)
}

pub fn read_report(dir: &Path) -> Option<Report> {
    util::read_json::<Value>(&report_path(dir), 256 * 1024).ok().flatten().and_then(parse_report)
}

impl Report {
    pub fn lag_seconds(&self) -> f64 {
        self.fps.lag_seconds + self.tps.lag_seconds
    }
    /// Были ли заметные лаги (иначе карточку после игры не показываем).
    pub fn laggy(&self) -> bool {
        let lag = self.lag_seconds();
        lag >= LAG_SECONDS || self.session_seconds > 60.0 && lag / self.session_seconds >= LAG_PART
    }
    fn total_samples(&self) -> u64 {
        self.samples.render + self.samples.server
    }
    fn gc_share(&self) -> f64 {
        self.kinds.get("gc").copied().unwrap_or(0.0)
    }
}

// ---------------------------------------------------------------------------------------------
// История сессий
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Session {
    pub at: String,
    pub minutes: f64,
    pub avg_fps: f64,
    pub normal_fps: f64,
    pub min_fps: f64,
    pub avg_mspt: f64,
    pub fps_lag_seconds: f64,
    pub tps_lag_seconds: f64,
    pub laggy: bool,
    pub top: Option<ModShare>,
    pub kinds: BTreeMap<String, f64>,
    /// Что игрок применил после этой сессии: "disable" | "replace" | "boost" | "memory".
    pub applied: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct History {
    sessions: Vec<Session>,
    /// Карточка после игры ждёт игрока (сбрасывается «Скрыть» или применением).
    card: bool,
}

fn history_path(dir: &Path) -> PathBuf {
    dir.join(".vorda").join("pulse").join("history.json")
}

fn load(dir: &Path) -> History {
    util::read_json(&history_path(dir), 512 * 1024).ok().flatten().unwrap_or_default()
}

fn save(dir: &Path, h: &History) {
    if std::fs::create_dir_all(dir.join(".vorda").join("pulse")).is_ok() {
        let _ = util::write_json(&history_path(dir), h);
    }
}

/// Главный мод сессии (не сама игра).
fn top_mod(r: &Report) -> Option<ModShare> {
    if r.total_samples() < MIN_SAMPLES {
        return None;
    }
    r.mods.iter().filter(|m| m.id != "minecraft").max_by(|a, b| a.frame.max(a.tick).total_cmp(&b.frame.max(b.tick))).cloned()
}

fn session_of(r: &Report) -> Session {
    Session {
        at: if r.updated_at.is_empty() { util::iso_now() } else { r.updated_at.clone() },
        minutes: (r.session_seconds / 60.0 * 10.0).round() / 10.0,
        avg_fps: r.fps.avg.round(),
        normal_fps: r.fps.normal.round(),
        min_fps: r.fps.min.round(),
        avg_mspt: (r.tps.avg_mspt * 10.0).round() / 10.0,
        fps_lag_seconds: r.fps.lag_seconds,
        tps_lag_seconds: r.tps.lag_seconds,
        laggy: r.laggy(),
        top: top_mod(r),
        kinds: r.kinds.clone(),
        applied: None,
    }
}

/// После выхода из игры: свежий отчёт Nexus → строка истории. Если были заметные лаги — сводка для карточки.
pub fn after_exit(dir: &Path, since_ms: u64) -> Option<Value> {
    if !enabled() {
        return None;
    }
    let path = report_path(dir);
    let fresh = std::fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).is_some_and(|d| d.as_millis() as u64 + 2000 >= since_ms);
    if !fresh {
        return None;
    }
    let report = read_report(dir)?;
    let mut h = load(dir);
    let session = session_of(&report);
    let laggy = session.laggy;
    let top = session.top.clone();
    h.sessions.push(session);
    let extra = h.sessions.len().saturating_sub(HISTORY_KEPT);
    h.sessions.drain(..extra);
    h.card = laggy;
    save(dir, &h);
    laggy.then(|| json!({"lagSeconds": report.lag_seconds().round(), "top": top}))
}

pub fn dismiss(dir: &Path) {
    let mut h = load(dir);
    if h.card {
        h.card = false;
        save(dir, &h);
    }
}

// ---------------------------------------------------------------------------------------------
// Совет
// ---------------------------------------------------------------------------------------------

/// Что лаунчер знает о моде сборки.
#[derive(Clone, Debug, Default)]
pub struct ModFacts {
    pub file: String,
    pub name: String,
    /// Все modId jar, включая provides и вложенные (нормализованные: lower, «-» → «_»).
    pub ids: Vec<String>,
    pub enabled: bool,
    pub depends: Vec<String>,
}

impl ModFacts {
    pub fn from_item(i: &ContentItem) -> Self {
        Self { file: i.file.clone(), name: i.name.clone(), ids: i.mod_id.iter().map(|m| norm(m)).collect(), enabled: i.enabled, depends: i.depends.iter().map(|d| norm(d)).collect() }
    }
}

pub struct Facts<'a> {
    pub report: &'a Report,
    pub mods: &'a [ModFacts],
    pub recipes: &'a [Recipe],
    pub minecraft: &'a str,
    pub loader: &'a str,
    /// Бустер включён для сборки (или в общих настройках).
    pub boost_on: bool,
    /// Бустер сам выключился из-за краша с ним — не предлагаем.
    pub boost_crashed: bool,
    pub heap_mb: u32,
    pub max_heap_mb: u32,
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Culprit {
    pub id: String,
    pub name: String,
    pub file: Option<String>,
    /// Доля 0…1 и где: "frame" — время кадра, "tick" — время тика сервера.
    pub share: f64,
    pub percent: u32,
    #[serde(rename = "where")]
    pub where_: String,
    pub kind: String,
    pub kind_label: String,
    /// "mod" — обычный мод; "engine" — рендер-движок или оптимизация; "library" — библиотека; "vorda" — VORDA Nexus.
    pub role: String,
    /// Включённые моды, которым он нужен: выключать нельзя.
    pub required_by: Vec<String>,
    pub client_only: bool,
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Replacement {
    pub modrinth: String,
    pub name: String,
    pub mod_id: String,
    pub version_id: String,
    pub version: String,
    pub why: String,
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Action {
    /// "disable" | "replace" | "boost" | "memory".
    pub id: String,
    pub title: String,
    pub detail: String,
    pub primary: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<Replacement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_mb: Option<u32>,
    /// Выключение мода, который может добавлять блоки и предметы в миры.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub world_risk: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Advice {
    pub laggy: bool,
    pub enough_data: bool,
    pub lag_seconds: f64,
    pub fps_lag_seconds: f64,
    pub tps_lag_seconds: f64,
    pub avg_fps: f64,
    pub normal_fps: f64,
    pub min_fps: f64,
    pub worst_mspt: f64,
    pub gc_share: f64,
    pub gpu_share: f64,
    pub culprit: Option<Culprit>,
    pub actions: Vec<Action>,
    /// Объяснение простыми словами (показывается без VORDA AI).
    pub explain: String,
    /// Вопрос для VORDA AI по кнопке «Объяснить».
    pub ai_prompt: String,
}

pub fn norm(id: &str) -> String {
    id.trim().to_ascii_lowercase().replace('-', "_")
}

fn kind_label(kind: &str) -> &'static str {
    match kind {
        "render" => "рендер",
        "gpu" => "видеокарта",
        "ticks" => "тики",
        "world" => "мир и чанки",
        "entities" => "сущности и механизмы",
        "gc" => "сборка мусора",
        _ => "игра",
    }
}

/// Рендер-движки и оптимизации из рецептов: они делают работу самой игры — их не выключаем.
fn engines(recipes: &[Recipe]) -> BTreeSet<String> {
    let mut set: BTreeSet<String> = ["optifine", "iris", "oculus", "canvas", "nvidium", "distanthorizons", "c2me", "sodium", "embeddium", "rubidium", "lithium"].iter().map(|s| norm(s)).collect();
    for r in recipes {
        for a in &r.add {
            set.insert(norm(&a.modrinth));
            set.extend(a.skip_if_present.iter().map(|s| norm(s)));
        }
    }
    set
}

const LIBRARIES: &[&str] = &["fabric_api", "fabric", "fabricloader", "quilted_fabric_api", "architectury", "cloth_config", "geckolib", "kotlinforforge", "fabric_language_kotlin", "forge", "neoforge", "minecraft", "connectormod", "connector"];

fn client_only_ids(recipes: &[Recipe]) -> BTreeSet<String> {
    recipes.iter().flat_map(|r| &r.disable).filter(|d| d.client_only).map(|d| norm(&d.mod_id)).collect()
}

fn pretty(slug: &str) -> String {
    let mut out = String::new();
    for (i, w) in slug.split(['-', '_']).filter(|w| !w.is_empty()).enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let mut c = w.chars();
        if let Some(f) = c.next() {
            out.extend(f.to_uppercase());
            out.push_str(c.as_str());
        }
    }
    out
}

/// Аналог из рецептов: мод рецепта, у которого виновник в `skipIfPresent` (Rubidium → Embeddium, OptiFine → Sodium),
/// с проверенным пином, если в сборке ещё нет ни одного его аналога и правило конфликтов рецепта его не запрещает.
pub fn replacement(culprit: &str, mods: &[ModFacts], recipes: &[Recipe], minecraft: &str, loader: &str) -> Option<Replacement> {
    // ferrite-core (slug) и ferritecore (modId) — один мод: сравниваем без «_».
    let same = |a: &str, b: &str| a.replace('_', "") == b.replace('_', "");
    let culprit = norm(culprit);
    let present: BTreeSet<String> = mods.iter().filter(|m| m.enabled).flat_map(|m| m.ids.iter().cloned()).collect();
    let has = |id: &str| present.iter().any(|p| same(p, id));
    for level in ["balanced", "max", "light"] {
        let Some(r) = packtools::pick_recipe(recipes, level, minecraft, loader) else { continue };
        for a in &r.add {
            let own = norm(&a.modrinth);
            let analogs: Vec<String> = a.skip_if_present.iter().map(|s| norm(s)).collect();
            if same(&own, &culprit) || !analogs.contains(&culprit) || analogs.iter().any(|x| !same(x, &culprit) && has(x)) || has(&own) {
                continue;
            }
            let Some(pin) = a.pin.as_ref().filter(|p| !p.version_id.is_empty()) else { continue };
            let blocked = r.conflicts.iter().any(|c| present.contains(&norm(&c.if_present)) && c.skip.iter().any(|s| norm(s) == own));
            if blocked {
                continue;
            }
            let mod_id = analogs.iter().find(|x| same(x, &own)).cloned().unwrap_or_else(|| own.clone());
            return Some(Replacement { modrinth: a.modrinth.clone(), name: pretty(&a.modrinth), mod_id, version_id: pin.version_id.clone(), version: pin.version.clone(), why: a.why.clone() });
        }
    }
    None
}

/// Кому нужен мод: включённые моды, которым нужен любой из его id (свои, provides, вложенные).
/// Строже `content::toggle`: даже если id есть ещё у кого-то, там он бывает вложенной старой версией
/// (TerraBlender внутри Gardens of the Dead — корпус packs/corpus), и без мода сборка не запустится.
pub fn required_by(target: &ModFacts, mods: &[ModFacts]) -> Vec<String> {
    let gone: BTreeSet<&String> = target.ids.iter().collect();
    let mut out: Vec<String> = mods.iter().filter(|m| m.enabled && m.file != target.file && m.depends.iter().any(|d| gone.contains(d))).map(|m| m.name.clone()).collect();
    out.sort();
    out.dedup();
    out
}

pub fn advise(f: &Facts) -> Advice {
    let r = f.report;
    let mut a = Advice {
        laggy: r.laggy(),
        enough_data: r.total_samples() >= MIN_SAMPLES,
        lag_seconds: r.lag_seconds().round(),
        fps_lag_seconds: r.fps.lag_seconds,
        tps_lag_seconds: r.tps.lag_seconds,
        avg_fps: r.fps.avg.round(),
        normal_fps: r.fps.normal.round(),
        min_fps: r.fps.min.round(),
        worst_mspt: r.tps.worst_mspt.round(),
        gc_share: r.gc_share(),
        gpu_share: r.kinds.get("gpu").copied().unwrap_or(0.0),
        ..Advice::default()
    };
    let engines = engines(f.recipes);
    let client_only = client_only_ids(f.recipes);

    // Виновник
    if let Some(top) = top_mod(r).filter(|m| m.frame.max(m.tick) >= CULPRIT_MIN) {
        let (share, where_) = if top.frame >= top.tick { (top.frame, "frame") } else { (top.tick, "tick") };
        let id = norm(&top.id);
        let facts = mods_for(&top, f.mods);
        let role = if id == "vorda_nexus" {
            "vorda"
        } else if engines.contains(&id) {
            "engine"
        } else if LIBRARIES.contains(&id.as_str()) || top.id.starts_with("jar:") || facts.is_none() {
            "library"
        } else {
            "mod"
        };
        a.culprit = Some(Culprit {
            name: facts.map(|m| m.name.clone()).unwrap_or_else(|| pretty(top.id.trim_start_matches("jar:").trim_end_matches(".jar"))),
            file: facts.map(|m| m.file.clone()),
            id: top.id.clone(),
            share,
            percent: (share * 100.0).round() as u32,
            where_: where_.into(),
            kind: top.kind.clone(),
            kind_label: kind_label(&top.kind).into(),
            role: role.into(),
            required_by: facts.map(|m| required_by(m, f.mods)).unwrap_or_default(),
            client_only: client_only.contains(&id),
        });
    }

    // Действия
    let fps_lag = r.fps.lag_seconds > 0.0;
    if let Some(c) = &a.culprit {
        if matches!(c.role.as_str(), "mod" | "engine") {
            if let Some(to) = replacement(&c.id, f.mods, f.recipes, f.minecraft, f.loader) {
                a.actions.push(Action {
                    id: "replace".into(),
                    title: format!("Заменить на {}", to.name),
                    detail: format!("{} делает то же, но легче{}. Старый файл уберём, новый проверим на совместимость.", to.name, if to.why.is_empty() { String::new() } else { format!(" ({})", to.why) }),
                    file: c.file.clone(),
                    to: Some(to),
                    ..Action::default()
                });
            }
        }
        if c.role == "mod" && c.required_by.is_empty() {
            if let Some(file) = &c.file {
                let world_risk = !c.client_only;
                let detail = if c.client_only {
                    "Мод только для картинки и звука: миры и предметы не пострадают.".to_string()
                } else if c.where_ == "tick" {
                    "Мод работает и в мире: если он добавляет блоки или предметы, без него они пропадут из миров. Перед выключением лаунчер сохранит снимок сборки и последнего мира. В LAN и на сервере набор модов должен совпадать у всех.".to_string()
                } else {
                    "Если мод добавляет блоки или предметы, без него они пропадут из миров. Перед выключением лаунчер сохранит снимок сборки и последнего мира.".to_string()
                };
                a.actions.push(Action { id: "disable".into(), title: format!("Выключить {}", c.name), detail, file: Some(file.clone()), world_risk, ..Action::default() });
            }
        }
    }
    if fps_lag && !f.boost_on && !f.boost_crashed {
        a.actions.push(Action {
            id: "boost".into(),
            title: "Включить FPS-бустер".into(),
            detail: "Моды производительности отдельным слоем: файлы сборки не меняются. Если станет хуже — бустер выключится сам.".into(),
            ..Action::default()
        });
    }
    let heap_full = r.heap.max_mb > 0 && r.heap.peak_mb as f64 >= r.heap.max_mb as f64 * 0.9;
    if (a.gc_share >= GC_HIGH || heap_full) && f.heap_mb > 0 && f.heap_mb + 512 <= f.max_heap_mb {
        let want = (f.heap_mb + 1024).max(f.heap_mb * 3 / 2).min(f.max_heap_mb) / 512 * 512;
        if want > f.heap_mb {
            a.actions.push(Action {
                id: "memory".into(),
                title: format!("Дать игре {} ГБ памяти", fmt_gb(want)),
                detail: format!("Сейчас {} ГБ, и игра часто останавливалась на уборку памяти. На этом ПК можно дать до {} ГБ.", fmt_gb(f.heap_mb), fmt_gb(f.max_heap_mb)),
                memory_mb: Some(want),
                ..Action::default()
            });
        }
    }
    // Главная кнопка: замена (мод остаётся, только легче) → безопасное выключение → память при частой уборке →
    // бустер → рискованное выключение.
    let gc = a.gc_share;
    let rank = |x: &Action| match x.id.as_str() {
        "replace" => 0,
        "disable" if !x.world_risk => 1,
        "memory" if gc >= 0.15 => 1,
        "boost" => 2,
        "memory" => 3,
        _ => 4,
    };
    a.actions.sort_by_key(rank);
    if let Some(first) = a.actions.first_mut() {
        first.primary = true;
    }
    a.explain = explain(&a);
    a.ai_prompt = ai_prompt(&a, f);
    a
}

fn mods_for<'m>(top: &ModShare, mods: &'m [ModFacts]) -> Option<&'m ModFacts> {
    let id = norm(top.id.trim_start_matches("jar:"));
    let jar = if top.id.starts_with("jar:") { top.id.trim_start_matches("jar:") } else { top.jar.as_str() };
    mods.iter().find(|m| !jar.is_empty() && m.file.eq_ignore_ascii_case(jar)).or_else(|| mods.iter().find(|m| m.ids.contains(&id)))
}

fn fmt_gb(mb: u32) -> String {
    let gb = mb as f64 / 1024.0;
    if (gb - gb.round()).abs() < 0.05 { format!("{}", gb.round()) } else { format!("{gb:.1}").replace('.', ",") }
}

fn explain(a: &Advice) -> String {
    if !a.laggy {
        return "Игра шла ровно — лагов не было.".into();
    }
    let mut out = String::new();
    if a.fps_lag_seconds > 0.0 {
        out += &format!("FPS проседал примерно {} с (до {}, обычно около {}). ", a.fps_lag_seconds.round(), a.min_fps, a.normal_fps);
    }
    if a.tps_lag_seconds > 0.0 {
        out += &format!("Мир не успевал обновляться {} с (тик до {} мс при норме 50). ", a.tps_lag_seconds.round(), a.worst_mspt);
    }
    match &a.culprit {
        Some(c) => {
            let place = if c.where_ == "frame" { "времени кадра" } else { "времени тика" };
            out += &format!("Больше всего времени забирал {} — {} % {} ({}). ", c.name, c.percent, place, c.kind_label);
            match c.role.as_str() {
                "engine" => out += "Это рендер-движок или оптимизация: он делает работу самой игры, выключать его не стоит. ",
                "library" => out += "Это библиотека, на которой держатся другие моды. ",
                "vorda" => out += "Это VORDA Nexus — напиши нам, мы починим. Его можно выключить в настройках сборки. ",
                _ if !c.required_by.is_empty() => out += &format!("Выключить его нельзя: от него зависят {}. ", c.required_by.join(", ")),
                _ => {}
            }
        }
        None if !a.enough_data => out += "Данных мало, чтобы назвать виновника: поиграй ещё, Пульс досмотрит. ",
        None => out += "Один мод не выделяется — нагрузка общая. ",
    }
    if a.gc_share >= GC_HIGH {
        out += &format!("{} % времени лагов игра убирала память. ", (a.gc_share * 100.0).round());
    }
    if a.gpu_share >= 0.4 {
        out += "Часть кадра игра ждала видеокарту — помогут шейдеры полегче или меньшая дальность. ";
    }
    out.trim_end().to_string()
}

fn ai_prompt(a: &Advice, f: &Facts) -> String {
    let mut s = format!(
        "Объясни простыми словами, почему тормозила моя сборка Minecraft {} ({}), и что лучше сделать. Данные Пульса: {}",
        f.minecraft,
        f.loader,
        explain(a)
    );
    if !a.actions.is_empty() {
        s += &format!(" Лаунчер предлагает: {}.", a.actions.iter().map(|x| x.title.as_str()).collect::<Vec<_>>().join("; "));
    }
    s
}

// ---------------------------------------------------------------------------------------------
// Ядро: статус и применение
// ---------------------------------------------------------------------------------------------

fn pack_ids(dir: &Path) -> (String, String) {
    let manifest = library::read_manifest(dir).unwrap_or_default();
    let mc = manifest.get("minecraft").and_then(Value::as_str).unwrap_or_default().to_string();
    let loader = runtime::parse_loader_spec(manifest.get("loader").and_then(Value::as_str)).ok().flatten().map(|(k, _)| k.id().to_string()).unwrap_or_default();
    (mc, loader)
}

fn advice_for(dir: &Path, report: &Report, boost_global: bool, plan: &MemoryPlan) -> Advice {
    let provided = content::provided_by_file(dir);
    let mods: Vec<ModFacts> = content::mods_index(dir)
        .unwrap_or_default()
        .iter()
        .map(|i| {
            let mut m = ModFacts::from_item(i);
            if let Some(ids) = provided.get(&i.file) {
                m.ids.extend(ids.iter().map(|x| norm(x)));
                m.ids.sort();
                m.ids.dedup();
            }
            m
        })
        .collect();
    let recipes = packtools::recipes();
    let (mc, loader) = pack_ids(dir);
    let boost = boost::status(dir, boost_global, &library::read_settings(dir).boost);
    advise(&Facts {
        report,
        mods: &mods,
        recipes: &recipes,
        minecraft: &mc,
        loader: &loader,
        boost_on: boost["enabled"].as_bool().unwrap_or(false) && boost["state"] != "disabled",
        boost_crashed: boost["reason"] == "crash",
        heap_mb: plan.heap_mb,
        max_heap_mb: plan.max_heap_mb,
    })
}

/// Для интерфейса: совет по последнему отчёту, история сессий, ждёт ли карточка, есть ли что откатить.
pub fn status(dir: &Path, boost_global: bool, plan: &MemoryPlan) -> Value {
    let h = load(dir);
    let report = read_report(dir);
    let advice = report.as_ref().map(|r| advice_for(dir, r, boost_global, plan));
    json!({
        "report": report.as_ref().map(|r| json!({"updatedAt": r.updated_at, "sessionSeconds": r.session_seconds, "overheadPct": r.overhead_pct, "samples": r.samples, "modVersion": r.mod_version})),
        "advice": advice,
        "history": h.sessions,
        "card": h.card && advice.as_ref().is_some_and(|a| a.laggy),
        "canUndo": dir.join(".vorda").join("pulse-undo.json").is_file(),
    })
}

/// Последний мир (по level.dat) — его снимок перед выключением мода, который может добавлять блоки.
fn last_world(dir: &Path) -> Option<String> {
    let rd = std::fs::read_dir(dir.join("saves")).ok()?;
    rd.filter_map(Result::ok)
        .filter_map(|e| Some((e.path().join("level.dat").metadata().ok()?.modified().ok()?, e.file_name().to_string_lossy().to_string())))
        .max()
        .map(|(_, name)| name)
}

fn verdict_now(dir: &Path) -> String {
    let (mc, _) = pack_ids(dir);
    library::verify_pack(dir, crate::compat::java_for(&mc)).ok().and_then(|v| v["verdict"].as_str().map(str::to_owned)).unwrap_or_else(|| "ok".into())
}

/// Применить совет. `action` — только id из текущего совета: что именно менять, решает ядро, а не интерфейс.
pub async fn apply(layout: &Layout, slug: &str, action: &str, boost_global: bool, plan: &MemoryPlan, accounts: &Accounts, progress: packtools::Progress) -> Res<Value> {
    let dir = library::instance_dir(layout, slug)?;
    let report = read_report(&dir).ok_or("Пульс ещё не записал отчёт для этой сборки.")?;
    let advice = {
        let (d, p) = (dir.clone(), plan.clone());
        tokio::task::spawn_blocking(move || advice_for(&d, &report, boost_global, &p)).await.map_err(|_| "Проверка прервалась.")?
    };
    let chosen = advice.actions.iter().find(|a| a.id == action).cloned().ok_or("Этот совет уже неактуален — открой Пульс заново.")?;
    let label = "Перед Пульсом сборки";
    let result = match chosen.id.as_str() {
        "disable" | "replace" => {
            let file = chosen.file.clone().ok_or("Не нашёл файл мода.")?;
            let before = {
                let d = dir.clone();
                tokio::task::spawn_blocking(move || verdict_now(&d)).await.map_err(|_| "Проверка прервалась.")?
            };
            let mut world_note = String::new();
            if chosen.world_risk {
                if let Some(w) = last_world(&dir) {
                    let d = dir.clone();
                    let world = w.clone();
                    let made = tokio::task::spawn_blocking(move || maintenance::create(&d, "world", Some(&world), Some("Перед Пульсом сборки"), true, &Cancel::new())).await.map_err(|_| "Снимок мира прервался.")?;
                    if made.is_ok() {
                        world_note = format!(" Снимок мира «{w}» — в Машине времени.");
                    }
                }
            }
            let step = match (&chosen.id[..], &chosen.to) {
                ("replace", Some(to)) => Step::ReplaceModVersion { file, source: Some("modrinth".into()), project_id: Some(json!(to.modrinth)), mod_id: Some(to.mod_id.clone()), version_id: Some(to.version_id.clone()), file_id: None },
                _ => Step::ToggleMod { file, enabled: false },
            };
            let plan = Plan { schema_version: 1, summary: chosen.title.clone(), steps: vec![step] };
            let report = packtools::apply_plan_as(layout, slug, plan, accounts, progress, "pulse", label).await?;
            // Без поломок: если сборка стала «не запустится», а до этого запускалась, — сразу назад.
            if report.verdict == "fatal" && before != "fatal" {
                let d = dir.clone();
                let _ = tokio::task::spawn_blocking(move || packtools::undo(&d, "pulse", &Cancel::new())).await;
                return Err(format!("После «{}» сборка не запустилась бы — вернул всё как было.", chosen.title));
            }
            let message = if report.ok { format!("Готово — {}.{world_note}", chosen.title) } else { report.message.clone() };
            json!({"ok": report.ok, "message": message, "snapshotId": report.snapshot_id, "verdict": report.verdict, "steps": report.steps})
        }
        "boost" | "memory" => {
            let d = dir.clone();
            let c = chosen.clone();
            tokio::task::spawn_blocking(move || -> Res<Value> {
                let snapshot = packtools::begin(&d, "pulse", label, &Cancel::new())?;
                if c.id == "boost" {
                    library::save_settings(&d, &json!({"boost": "on"}))?;
                    boost::clear_disabled(&d);
                } else {
                    let mb = c.memory_mb.ok_or("Не указан объём памяти.")?;
                    library::save_settings(&d, &json!({"memoryMode": "manual", "memoryMb": mb}))?;
                }
                packtools::finish(&d, "pulse");
                Ok(json!({"ok": true, "message": format!("Готово — {}. Подействует со следующего запуска.", c.title), "snapshotId": snapshot}))
            })
            .await
            .map_err(|_| "Применение прервалось.")??
        }
        _ => return Err("Неизвестный совет.".into()),
    };
    let mut h = load(&dir);
    if let Some(last) = h.sessions.last_mut() {
        last.applied = Some(chosen.id.clone());
    }
    h.card = false;
    save(&dir, &h);
    Ok(result)
}

pub fn undo(dir: &Path) -> Res<String> {
    packtools::undo(dir, "pulse", &Cancel::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(mods: Value, extra: Value) -> Report {
        let mut v = json!({
            "version": 1, "minecraft": "1.20.1", "loader": "fabric", "sessionSeconds": 1200.0, "updatedAt": "2026-11-20T10:00:00Z",
            "fps": {"avg": 70.0, "normal": 110.0, "lagSeconds": 64.0, "min": 14.0},
            "tps": {"avgMspt": 20.0, "lagSeconds": 0.0, "worstMspt": 40.0},
            "samples": {"render": 3000, "server": 0},
            "heap": {"maxMb": 4096, "peakMb": 2000},
            "kinds": {"render": 0.8, "gpu": 0.1, "gc": 0.02},
            "mods": mods,
        });
        for (k, val) in extra.as_object().unwrap() {
            v[k] = val.clone();
        }
        parse_report(v).unwrap()
    }

    fn m(file: &str, id: &str, deps: &[&str]) -> ModFacts {
        ModFacts { file: file.into(), name: pretty(id), ids: vec![norm(id)], enabled: true, depends: deps.iter().map(|d| norm(d)).collect() }
    }

    fn facts<'a>(r: &'a Report, mods: &'a [ModFacts], recipes: &'a [Recipe]) -> Facts<'a> {
        Facts { report: r, mods, recipes, minecraft: "1.20.1", loader: "fabric", boost_on: false, boost_crashed: false, heap_mb: 4096, max_heap_mb: 12288 }
    }

    #[test]
    fn report_is_parsed_and_clamped() {
        let r = report(json!([{"id": "create", "jar": "create.jar", "frame": 7.0, "tick": -1, "kind": "render"}, {"id": "../evil", "jar": "x"}, {"id": "a", "jar": "..\\b.jar"}]), json!({"kinds": {"render": 2.0, "evil": 1.0}}));
        assert_eq!(r.mods.len(), 2);
        assert_eq!((r.mods[0].frame, r.mods[0].tick), (1.0, 0.0));
        assert!(r.mods[1].jar.is_empty(), "путь вместо имени файла отброшен");
        assert_eq!(r.kinds.keys().collect::<Vec<_>>(), vec!["render"]);
        assert!(parse_report(json!({"version": 2})).is_none());
        assert!(r.laggy());
        let calm = report(json!([]), json!({"fps": {"avg": 100.0, "lagSeconds": 3.0}}));
        assert!(!calm.laggy(), "3 с за 20 минут — не лаги");
    }

    #[test]
    fn heavy_mod_gets_disable_boost_and_explanation() {
        let r = report(json!([{"id": "minecraft", "jar": "", "frame": 0.5, "tick": 0.0, "kind": "render"}, {"id": "create", "jar": "create-0.5.1.jar", "frame": 0.38, "tick": 0.0, "kind": "render"}]), json!({}));
        let mods = [m("create-0.5.1.jar", "create", &["fabric_api"]), m("fabric-api.jar", "fabric_api", &[])];
        let a = advise(&facts(&r, &mods, &[]));
        let c = a.culprit.as_ref().unwrap();
        assert_eq!((c.id.as_str(), c.percent, c.where_.as_str(), c.role.as_str()), ("create", 38, "frame", "mod"));
        let ids: Vec<&str> = a.actions.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, vec!["boost", "disable"], "у мода с блоками безопасней сперва бустер");
        assert!(a.actions[0].primary && a.actions[1].world_risk);
        assert!(a.explain.contains("Create — 38 % времени кадра"), "{}", a.explain);
        assert!(a.ai_prompt.contains("Выключить Create"), "{}", a.ai_prompt);
    }

    #[test]
    fn required_mod_is_never_offered_to_disable() {
        let r = report(json!([{"id": "architectury", "jar": "arch.jar", "frame": 0.1, "tick": 0.0}, {"id": "geckolib", "jar": "geckolib.jar", "frame": 0.4, "tick": 0.0, "kind": "render"}]), json!({}));
        let mods = [m("geckolib.jar", "geckolib", &[]), m("mobs.jar", "alexsmobs", &["geckolib"]), m("arch.jar", "architectury", &[])];
        let a = advise(&facts(&r, &mods, &[]));
        let c = a.culprit.as_ref().unwrap();
        assert_eq!(c.required_by, vec!["Alexsmobs".to_string()]);
        assert!(a.actions.iter().all(|x| x.id != "disable"));
        // Не библиотека, но от него зависят — тоже только объяснение.
        let r = report(json!([{"id": "create", "jar": "create.jar", "frame": 0.4, "kind": "render"}]), json!({}));
        let mods = [m("create.jar", "create", &[]), m("addon.jar", "createaddition", &["create"])];
        let a = advise(&facts(&r, &mods, &[]));
        assert!(a.actions.iter().all(|x| x.id != "disable"));
        assert!(a.explain.contains("от него зависят Createaddition"), "{}", a.explain);
    }

    #[test]
    fn engines_and_small_shares_are_not_blamed_for_disable() {
        let r = report(json!([{"id": "sodium", "jar": "sodium.jar", "frame": 0.6, "kind": "render"}]), json!({}));
        let mods = [m("sodium.jar", "sodium", &[])];
        let a = advise(&facts(&r, &mods, &[]));
        assert_eq!(a.culprit.as_ref().unwrap().role, "engine");
        assert!(a.actions.iter().all(|x| x.id != "disable"));
        let r = report(json!([{"id": "jei", "jar": "jei.jar", "frame": 0.08}]), json!({}));
        assert!(advise(&facts(&r, &[m("jei.jar", "jei", &[])], &[])).culprit.is_none(), "8 % — не виновник");
        let few = report(json!([{"id": "jei", "jar": "jei.jar", "frame": 0.9}]), json!({"samples": {"render": 10, "server": 0}}));
        let a = advise(&facts(&few, &[m("jei.jar", "jei", &[])], &[]));
        assert!(a.culprit.is_none() && !a.enough_data && a.explain.contains("Данных мало"));
    }

    #[test]
    fn gc_pressure_offers_memory_within_the_plan() {
        let r = report(json!([]), json!({"kinds": {"gc": 0.2, "render": 0.6}}));
        let a = advise(&facts(&r, &[], &[]));
        let mem = a.actions.iter().find(|x| x.id == "memory").unwrap();
        assert_eq!(mem.memory_mb, Some(6144));
        assert!(mem.primary, "частая уборка памяти — главное");
        let mut f = facts(&r, &[], &[]);
        f.heap_mb = 12288;
        assert!(advise(&f).actions.iter().all(|x| x.id != "memory"), "больше дать нельзя");
        f.boost_on = true;
        assert!(advise(&f).actions.is_empty());
    }

    #[test]
    fn replacement_comes_from_recipes() {
        let recipes = packtools::recipes();
        if recipes.iter().all(|r| r.add.iter().all(|a| a.pin.is_none())) {
            return; // нет файла рецептов «Сборок»
        }
        // Каждая пара «аналог → мод рецепта» из рецептов: найденная замена — другой мод с пином.
        let mut found = Vec::new();
        for r in &recipes {
            for a in r.add.iter().filter(|a| a.pin.is_some()) {
                for analog in &a.skip_if_present {
                    if let Some(to) = replacement(analog, &[m("old.jar", analog, &[])], &recipes, &r.minecraft, &r.loader) {
                        assert_ne!(norm(&to.modrinth).replace('_', ""), norm(analog).replace('_', ""), "{analog} не заменяется сам на себя");
                        assert!(!to.version_id.is_empty());
                        found.push(format!("{analog} → {} ({} {})", to.modrinth, r.minecraft, r.loader));
                    }
                }
            }
        }
        assert!(!found.is_empty());
        // Правило рецепта «старый Rubidium заменять вручную вместе с Oculus» соблюдается.
        let mods = [m("rubidium-0.6.jar", "rubidium", &[]), m("create.jar", "create", &[])];
        assert!(replacement("rubidium", &mods, &recipes, "1.20.1", "forge").is_none(), "{found:?}");
        assert!(replacement("create", &mods, &recipes, "1.20.1", "forge").is_none(), "у обычного мода аналога в рецептах нет");
        // Аналог уже в сборке — не предлагаем.
        let both = [m("fpsreducer.jar", "fpsreducer", &[]), m("dfps.jar", "dynamic_fps", &[])];
        assert!(replacement("fpsreducer", &both, &recipes, "1.20.1", "fabric").is_none());
        eprintln!("замены из рецептов: {}", found.len());
    }

    #[test]
    fn internal_flag_is_off_by_default() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        assert!(!runtime_flag(d, None), "без labs.json Пульс выключен");
        assert!(!runtime_flag(d, Some("0")));
        assert!(runtime_flag(d, Some("1")) && runtime_flag(d, Some("TRUE")));
        std::fs::write(d.join("labs.json"), r#"{"pulse": false}"#).unwrap();
        assert!(!runtime_flag(d, None));
        std::fs::write(d.join("labs.json"), "не json").unwrap();
        assert!(!runtime_flag(d, None), "битый файл — выключен");
        std::fs::write(d.join("labs.json"), r#"{"pulse": true}"#).unwrap();
        assert!(runtime_flag(d, None));
    }

    /// Аудит R2-2: в публичной сборке (без VORDA_PULSE при компиляции) ни файл, ни переменная не включают Пульс.
    #[test]
    fn public_build_ignores_labs_json_and_env() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("labs.json"), r#"{"pulse":true}"#).unwrap();
        assert_eq!(flag(d.path(), Some("1")), BUILD);
    }

    #[test]
    fn history_and_card_after_exit() {
        // Тесты, которые включают флаг, никогда его не выключают: глобальный флаг общий для параллельных тестов.
        ENABLED.store(true, std::sync::atomic::Ordering::Relaxed);
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join(".vorda")).unwrap();
        assert!(after_exit(d, 0).is_none(), "отчёта нет");
        let v = json!({"version": 1, "sessionSeconds": 600.0, "fps": {"avg": 40.0, "lagSeconds": 30.0, "min": 12.0}, "samples": {"render": 500, "server": 0}, "mods": [{"id": "create", "jar": "c.jar", "frame": 0.4, "kind": "render"}]});
        util::write_json(&report_path(d), &v).unwrap();
        let card = after_exit(d, 0).unwrap();
        assert_eq!(card["top"]["id"], "create");
        assert!(load(d).card);
        for _ in 0..25 {
            after_exit(d, 0);
        }
        assert_eq!(load(d).sessions.len(), HISTORY_KEPT);
        // Старый отчёт (до запуска) не считается новой сессией.
        assert!(after_exit(d, util::time_ms() + 60_000).is_none());
        dismiss(d);
        assert!(!load(d).card);
    }

    /// Корпус реальных сборок (packs/corpus): для каждого мода, будь он «виновником», совет не ломает сборку —
    /// «Выключить» только если никто от него не зависит, и без него проверка не находит новых fatal.
    #[test]
    fn corpus_advice_never_breaks_a_pack() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("packs").join("corpus");
        let Ok(files) = std::fs::read_dir(&dir) else { return };
        let recipes = packtools::recipes();
        let (mut checked, mut offered, mut refused) = (0, 0, 0);
        let mut broken = Vec::new();
        for file in files.filter_map(Result::ok).filter(|f| f.path().extension().is_some_and(|e| e == "json")) {
            let pack: Value = serde_json::from_slice(&std::fs::read(file.path()).unwrap()).unwrap();
            let Some(list) = pack["mods"].as_array() else { continue };
            let (mc, loader) = (pack["minecraft"].as_str().unwrap_or_default(), pack["loader"].as_str().unwrap_or_default());
            let info = content::PackInfo { minecraft: mc.into(), loader: loader.into(), loader_version: pack["loaderVersion"].as_str().unwrap_or_default().into(), java_major: pack["java"].as_u64().unwrap_or(17) as u32 };
            let base_fatal: BTreeSet<String> = content::verify_corpus(&pack, &info).unwrap().into_iter().filter(|i| i.severity == "fatal").map(|i| i.detail).collect();
            let mods: Vec<ModFacts> = list
                .iter()
                .filter(|x| x["enabled"].as_bool().unwrap_or(true))
                .map(|x| {
                    let meta = &x["meta"];
                    let ids: Vec<String> = ["ids", "provides"].iter().flat_map(|k| meta[*k].as_array().cloned().unwrap_or_default()).filter_map(|v| v.as_str().map(norm)).collect();
                    let deps: Vec<String> = meta["deps"].as_array().map(|d| d.iter().flat_map(|e| e["ids"].as_array().cloned().unwrap_or_default()).filter_map(|v| v.as_str().map(norm)).collect()).unwrap_or_default();
                    ModFacts { file: x["file"].as_str().unwrap_or_default().into(), name: meta["name"].as_str().unwrap_or_default().into(), ids, enabled: true, depends: deps }
                })
                .collect();
            for target in mods.iter().filter(|t| !t.ids.is_empty()) {
                let r = report(json!([{"id": target.ids[0], "jar": target.file, "frame": 0.4, "tick": 0.0, "kind": "render"}]), json!({}));
                let a = advise(&Facts { report: &r, mods: &mods, recipes: &recipes, minecraft: mc, loader, boost_on: true, boost_crashed: false, heap_mb: 4096, max_heap_mb: 4096 });
                checked += 1;
                let Some(disable) = a.actions.iter().find(|x| x.id == "disable") else {
                    refused += 1;
                    continue;
                };
                offered += 1;
                assert!(required_by(target, &mods).is_empty(), "{}: предложено выключить нужный мод {}", pack["pack"], target.file);
                let mut without = pack.clone();
                for x in without["mods"].as_array_mut().unwrap() {
                    if x["file"].as_str() == disable.file.as_deref() {
                        x["enabled"] = json!(false);
                    }
                }
                let fatal: Vec<String> = content::verify_corpus(&without, &info).unwrap().into_iter().filter(|i| i.severity == "fatal" && !base_fatal.contains(&i.detail)).map(|i| i.detail).collect();
                if !fatal.is_empty() {
                    broken.push(format!("{}: без {} — {:?}", pack["pack"], target.file, fatal));
                }
            }
        }
        eprintln!("корпус: проверено {checked}, «Выключить» предложено {offered}, только объяснение {refused}");
        assert!(checked > 1000, "корпус: проверено {checked}");
        assert!(offered > 100 && refused > 100, "предложено {offered}, отказано {refused}");
        assert!(broken.is_empty(), "{broken:#?}");
    }
}
