//! Студия сборки, модуль «Рецепты и баланс» (docs/handoff/studio-recipes.md).
//! Читает данные сборки (ваниль, JAR модов, глобальные датапаки, `kubejs/data`) — рецепты, теги, добычу, руды, спавн,
//! торговлю; ищет конфликты рецептов и одинаковые материалы; правки автора («черновик») пишет датапаком `vorda_studio`
//! в мирах или глобально, либо скриптом KubeJS. Перед записью — снимок «Машины времени» и точная копия всего, что
//! перезаписываем, — откат в один клик. Пишем только внутри папки сборки и только свои файлы (+ настройки Almost Unified).
mod analyze;
mod balance;
mod cfgfile;
mod data;
mod img;
mod jarcache;
mod names;
mod read;
mod scan;
pub mod search;
mod stats;
#[cfg(test)]
mod tests;
mod write;

use crate::runtime::Layout;
use crate::util::{self, Cancel, Res};
use crate::{content, library, packtools, Core};
use analyze::{Conflict, Material};
use data::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::State;
use write::{Ctx, Mode};

type CoreState<'a> = State<'a, Arc<Core>>;

/// Состояние модуля в сборке: применённые правки и файлы, которые написала Студия (видно в экспорте и снимках).
const LEDGER: &str = "config/vorda_studio_recipes.json";
const DRAFT: &str = ".vorda/studio-recipes-draft.json";
const UNDO_DIR: &str = ".vorda/studio-recipes-undo";
const SCRIPT: &str = "kubejs/server_scripts/vorda_studio_recipes.js";
const PACK_DIR: &str = "vorda_studio";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Ledger {
    schema: u32,
    spec: Spec,
    /// worlds | global | kubejs
    target: String,
    /// Пути от папки сборки
    files: Vec<String>,
    at: String,
}

// ---------------------------------------------------------------------------------------------
// Окружение сборки: версия, загрузчик, куда можно писать
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalLoader {
    pub name: String,
    /// Папка от корня сборки, куда кладётся датапак
    pub folder: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuInfo {
    pub file: String,
    pub mod_priorities: Vec<String>,
    pub priority_overrides: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Targets {
    pub worlds: Vec<String>,
    pub global: Option<GlobalLoader>,
    pub kubejs: Option<String>,
    /// Что выберет «авто»
    pub recommended: String,
}

#[derive(Clone)]
struct Env {
    minecraft: String,
    loader: String,
    mods: Vec<(String, String, PathBuf)>, // id, название, jar
    targets: Targets,
    au: Option<AuInfo>,
    create: bool,
    client_jar: Option<PathBuf>,
    /// Папка игры лаунчера (`versions`, `assets`) — русский язык ванили лежит в ассетах, а не в JAR
    game: PathBuf,
}

/// Окружение сборки в памяти. Список модов (`content-cache.json` с иконками модов — мегабайты JSON, а без него —
/// разбор каждого JAR) иначе разбирался на каждый опрос обзора, запрос вкладки и пачку иконок — по 3–6 раз
/// в секунду, пока сборка читается. Ключ — время изменения описания сборки и папок mods, saves, config.
fn envs() -> &'static Mutex<HashMap<PathBuf, (String, Instant, Env)>> {
    static E: OnceLock<Mutex<HashMap<PathBuf, (String, Instant, Env)>>> = OnceLock::new();
    E.get_or_init(|| Mutex::new(HashMap::new()))
}
/// Правку файла внутри config (настройки Almost Unified, загрузчика датапаков) и докачку клиента игры
/// время папки не ловит — окружение всё равно перечитывается не реже этого
const ENV_TTL: Duration = Duration::from_secs(10);

fn env_stamp(dir: &Path) -> String {
    let t = |p: PathBuf| fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{}|{}|{}|{}", t(dir.join(library::MANIFEST)), t(dir.join("mods")), t(dir.join("saves")), t(dir.join("config")))
}

fn env(layout: &Layout, dir: &Path) -> Res<Env> {
    let stamp = env_stamp(dir);
    if let Some((s, at, e)) = lock(envs()).get(dir) {
        if *s == stamp && at.elapsed() < ENV_TTL {
            return Ok(e.clone());
        }
    }
    let e = env_read(layout, dir)?;
    let mut m = lock(envs());
    m.retain(|_, v| v.1.elapsed() < ENV_TTL * 6);
    m.insert(dir.to_path_buf(), (stamp, Instant::now(), e.clone()));
    Ok(e)
}

/// Окружение для интерфейса, не задерживая его дольше `ENV_WAIT`. Список модов без `content-cache.json` (первое
/// открытие после установки сборки, новая версия кэша) — это разбор каждого JAR: 5,6 с на 300 модов по 99 МБ,
/// на Edenium — десятки секунд, и всё это время на экране был один спиннер. Теперь он строится в фоне,
/// обзор отвечает этапом «Список модов» (`None`), интерфейс спрашивает снова.
fn env_soon(layout: &Layout, dir: &Path) -> Res<Option<Env>> {
    let stamp = env_stamp(dir);
    if let Some((s, at, e)) = lock(envs()).get(dir) {
        if *s == stamp && at.elapsed() < ENV_TTL {
            return Ok(Some(e.clone()));
        }
    }
    if let Some(err) = lock(env_errors()).remove(dir) {
        return Err(err);
    }
    if lock(env_busy()).insert(dir.to_path_buf()) {
        let (l, d) = (layout.clone(), dir.to_path_buf());
        let spawned = std::thread::Builder::new().name("studio-recipes-env".into()).spawn(move || {
            if let Err(err) = env(&l, &d) {
                lock(env_errors()).insert(d.clone(), err);
            }
            lock(env_busy()).remove(&d);
        });
        if spawned.is_err() {
            lock(env_busy()).remove(dir);
            return env(layout, dir).map(Some);
        }
    }
    let t = Instant::now();
    while t.elapsed() < ENV_WAIT {
        std::thread::sleep(Duration::from_millis(15));
        if !lock(env_busy()).contains(dir) {
            if let Some(err) = lock(env_errors()).remove(dir) {
                return Err(err);
            }
            if let Some((_, _, e)) = lock(envs()).get(dir) {
                return Ok(Some(e.clone()));
            }
        }
    }
    Ok(None)
}
const ENV_WAIT: Duration = Duration::from_millis(400);
fn env_busy() -> &'static Mutex<HashSet<PathBuf>> {
    static B: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    B.get_or_init(|| Mutex::new(HashSet::new()))
}
fn env_errors() -> &'static Mutex<HashMap<PathBuf, String>> {
    static B: OnceLock<Mutex<HashMap<PathBuf, String>>> = OnceLock::new();
    B.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Пока строится список модов: версия игры и загрузчик из описания сборки, модов — сколько JAR в папке.
fn env_listing(layout: &Layout, dir: &Path) -> Res<(Env, usize)> {
    let manifest = library::read_manifest(dir)?;
    let minecraft = manifest.get("minecraft").and_then(Value::as_str).ok_or("В сборке не указана версия Minecraft.")?.to_string();
    let loader = crate::runtime::parse_loader_spec(manifest.get("loader").and_then(Value::as_str))?.map(|(k, _)| k.id().to_string()).unwrap_or_default();
    let jars = fs::read_dir(dir.join("mods")).map(|rd| rd.flatten().filter(|x| x.file_name().to_string_lossy().to_ascii_lowercase().ends_with(".jar")).count()).unwrap_or(0);
    let targets = Targets { worlds: Vec::new(), global: None, kubejs: None, recommended: "worlds".into() };
    Ok((Env { minecraft, loader, mods: Vec::new(), targets, au: None, create: false, client_jar: None, game: layout.minecraft.clone() }, jars))
}

fn env_read(layout: &Layout, dir: &Path) -> Res<Env> {
    let manifest = library::read_manifest(dir)?;
    let minecraft = manifest.get("minecraft").and_then(Value::as_str).ok_or("В сборке не указана версия Minecraft.")?.to_string();
    let loader = crate::runtime::parse_loader_spec(manifest.get("loader").and_then(Value::as_str))?.map(|(k, _)| k.id().to_string()).unwrap_or_default();
    let mut mods = Vec::new();
    for m in content::mods_index(dir).unwrap_or_default().into_iter().filter(|m| m.enabled) {
        let jar = dir.join("mods").join(&m.file);
        if util::real_file(&jar) {
            mods.push((m.mod_id.clone().unwrap_or_default(), m.name.clone(), jar));
        }
    }
    let has = |id: &str| mods.iter().any(|m| m.0 == id);
    let mut worlds: Vec<String> = fs::read_dir(dir.join("saves"))
        .map(|rd| rd.flatten().filter(|e| e.path().join("level.dat").is_file()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| util::valid_file_name(n)).collect())
        .unwrap_or_default();
    worlds.sort();
    let kubejs = mods.iter().find(|m| m.0 == "kubejs").map(|m| m.1.clone());
    let targets = Targets {
        recommended: if kubejs.is_some() {
            "kubejs".into()
        } else if global_loader(dir, &has).is_some() {
            "global".into()
        } else {
            "worlds".into()
        },
        global: global_loader(dir, &has),
        kubejs,
        worlds,
    };
    let client = layout.minecraft.join("versions").join(&minecraft).join(format!("{minecraft}.jar"));
    Ok(Env {
        au: if has("almostunified") { au_info(dir) } else { None },
        create: has("create"),
        client_jar: util::real_file(&client).then_some(client),
        game: layout.minecraft.clone(),
        minecraft,
        loader,
        mods,
        targets,
    })
}

/// Загрузчик глобальных датапаков и его папка (по настройкам мода, иначе по умолчанию).
fn global_loader(dir: &Path, has: &dyn Fn(&str) -> bool) -> Option<GlobalLoader> {
    let toml = dir.join("config/global_data_and_resourcepacks.toml");
    if toml.is_file() {
        let text = fs::read_to_string(&toml).unwrap_or_default();
        // [datapacks] required = [ "global_packs/required_data/" ]
        let section = text.split("[datapacks]").nth(1).unwrap_or("");
        let folder = section
            .split("required")
            .nth(1)
            .and_then(|s| s.split(']').next())
            .into_iter()
            .flat_map(|s| s.lines())
            .filter(|l| !l.trim_start().starts_with('#'))
            .filter_map(|l| l.split('"').nth(1))
            .find(|f| f.ends_with('/') && *f != "resourcepacks/" && util::safe_relative(f.trim_end_matches('/')).is_some())
            .unwrap_or("global_packs/required_data/");
        return Some(GlobalLoader { name: "Global Data & Resourcepacks".into(), folder: folder.trim_end_matches('/').into() });
    }
    if has("paxi") {
        return Some(GlobalLoader { name: "Paxi".into(), folder: "config/paxi/datapacks".into() });
    }
    if has("openloader") {
        let folder = ["config/openloader/data", "config/openloader/packs", "openloader/data"].into_iter().find(|f| dir.join(f).is_dir()).unwrap_or("config/openloader/data");
        return Some(GlobalLoader { name: "Open Loader".into(), folder: folder.into() });
    }
    None
}

fn au_file(dir: &Path) -> Option<PathBuf> {
    let base = dir.join("config/almostunified");
    let mut stack = vec![(base, 0)];
    while let Some((d, depth)) = stack.pop() {
        for e in fs::read_dir(&d).ok()?.flatten() {
            let p = e.path();
            if p.is_dir() && depth < 3 {
                stack.push((p, depth + 1));
            } else if p.extension().is_some_and(|x| x == "json") && fs::read_to_string(&p).is_ok_and(|t| t.contains("\"modPriorities\"")) {
                return Some(p);
            }
        }
    }
    None
}

fn au_info(dir: &Path) -> Option<AuInfo> {
    let p = au_file(dir)?;
    let v = parse_json(&fs::read_to_string(&p).ok()?)?;
    Some(AuInfo {
        file: p.strip_prefix(dir).ok()?.to_string_lossy().replace('\\', "/"),
        mod_priorities: strings(v.get("modPriorities").unwrap_or(&Value::Null)),
        priority_overrides: v.get("priorityOverrides").and_then(Value::as_object).map(|o| o.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default(),
    })
}

// ---------------------------------------------------------------------------------------------
// Чтение сборки: в фоне, параллельно, с кэшем разбора по модам на диске (`jarcache`), прогрессом и остановкой.
// В памяти — одна прочитанная сборка, пока не поменялись моды и датапаки.
// ---------------------------------------------------------------------------------------------

struct Loaded {
    key: String,
    pack: Arc<Pack>,
    info: ReadInfo,
    /// Конфликты и материалы для черновика (ключ — хэш черновика и приоритетов): опрос обзора не пересчитывает их
    analysis: Option<(u64, Arc<(Vec<Conflict>, Vec<Material>)>)>,
    /// Какой черновик (хэш) сейчас анализируется в фоне
    analyzing: Option<u64>,
}

/// Как прочиталась сборка — видно автору под заголовком и в отчётах о скорости.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadInfo {
    pub ms: u64,
    /// Корней всего (клиент игры, моды, датапаки, kubejs) и сколько взято из кэша на диске
    pub roots: usize,
    pub cached: usize,
    /// Разбор JAR (параллельно) и сборка данных (теги, рецепты, добыча, генерация мира)
    pub extract_ms: u64,
    pub build_ms: u64,
    pub threads: usize,
}

/// Ход чтения для интерфейса: «прочитано 34 из 120 модов · BetterEnd».
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub done: usize,
    pub total: usize,
    /// Что читается сейчас
    pub current: String,
    pub cached: usize,
    pub ms: u64,
    /// Есть частичный список (по уже прочитанным модам)
    pub partial: bool,
    /// Этап: `list` — список модов (total — JAR в папке), `mods` — разбор модов (done из total), `build` — сборка
    /// тегов, рецептов, добычи, генерации мира
    pub stage: &'static str,
}

fn cache() -> &'static Mutex<HashMap<PathBuf, Loaded>> {
    static C: OnceLock<Mutex<HashMap<PathBuf, Loaded>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

const STOPPED: &str = "Чтение сборки остановлено.";
/// Никто не спрашивал о чтении дольше этого (панель закрыта) — остановить; прочитанное уже лежит в кэше на диске.
const STALE: Duration = Duration::from_secs(8);
/// Как часто (мс) во время долгого чтения обновлять частичный список (тесты ставят 0)
static SNAPSHOT_MS: AtomicU64 = AtomicU64::new(1500);

struct Job {
    key: String,
    stop: AtomicBool,
    seen: Mutex<Instant>,
    /// Кто ждёт результат (иконки, квесты, запись) — такое чтение не останавливаем
    waiters: AtomicUsize,
    st: Mutex<JobState>,
    cv: Condvar,
}

#[derive(Default)]
struct JobState {
    progress: Progress,
    partial: Option<Arc<Pack>>,
    result: Option<Res<(Arc<Pack>, ReadInfo)>>,
}

impl Job {
    fn stale(&self) -> bool {
        self.stop.load(Ordering::Relaxed) || self.waiters.load(Ordering::SeqCst) == 0 && lock(&self.seen).elapsed() > STALE
    }
}

fn jobs() -> &'static Mutex<HashMap<PathBuf, Arc<Job>>> {
    static J: OnceLock<Mutex<HashMap<PathBuf, Arc<Job>>>> = OnceLock::new();
    J.get_or_init(|| Mutex::new(HashMap::new()))
}

enum Got {
    Ready(Arc<Pack>, ReadInfo),
    /// Ещё читается: ход и частичный список, если уже есть
    Loading(Progress, Option<Arc<Pack>>),
}

fn cached_pack(dir: &Path, key: &str) -> Option<(Arc<Pack>, ReadInfo)> {
    lock(cache()).get(dir).filter(|l| l.key == key).map(|l| (l.pack.clone(), l.info.clone()))
}

/// Чтение этой сборки: уже идущее (те же моды) или новое в фоне.
fn job_for(dir: &Path, e: &Env, key: &str) -> Arc<Job> {
    let mut map = lock(jobs());
    if let Some(j) = map.get(dir) {
        let failed = lock(&j.st).result.as_ref().is_some_and(|r| r.is_err());
        if j.key == key && !failed && !j.stop.load(Ordering::Relaxed) {
            return j.clone();
        }
        j.stop.store(true, Ordering::Relaxed); // моды поменялись — старое чтение бросить
    }
    let job = Arc::new(Job { key: key.to_string(), stop: AtomicBool::new(false), seen: Mutex::new(Instant::now()), waiters: AtomicUsize::new(0), st: Mutex::default(), cv: Condvar::new() });
    map.insert(dir.to_path_buf(), job.clone());
    drop(map);
    let (d, env, j) = (dir.to_path_buf(), e.clone(), job.clone());
    let spawned = std::thread::Builder::new().name("studio-recipes-read".into()).spawn(move || {
        let r = read_pack(&d, &env, &j);
        if let Ok((pack, info)) = &r {
            let mut c = lock(cache());
            c.retain(|k, _| k == &d); // одна сборка в памяти
            c.insert(d.clone(), Loaded { key: j.key.clone(), pack: pack.clone(), info: info.clone(), analysis: None, analyzing: None });
        }
        {
            let mut st = lock(&j.st);
            st.result = Some(r);
            st.partial = None;
        }
        j.cv.notify_all();
        let mut map = lock(jobs());
        if map.get(&d).is_some_and(|x| Arc::ptr_eq(x, &j)) {
            map.remove(&d);
        }
    });
    if spawned.is_err() {
        lock(&job.st).result = Some(Err("Не получилось начать чтение сборки.".into()));
        lock(jobs()).remove(dir);
    }
    job
}

/// Для интерфейса: прочитанная сборка или ход чтения (не ждёт). Каждый вызов — «панель ещё открыта».
fn peek(dir: &Path, e: &Env) -> Res<Got> {
    let key = fingerprint(dir, e);
    if let Some((p, info)) = cached_pack(dir, &key) {
        return Ok(Got::Ready(p, info));
    }
    let job = job_for(dir, e, &key);
    *lock(&job.seen) = Instant::now();
    let st = lock(&job.st);
    match &st.result {
        Some(Ok((p, info))) => Ok(Got::Ready(p.clone(), info.clone())),
        Some(Err(m)) if m != STOPPED => Err(m.clone()),
        _ => Ok(Got::Loading(st.progress.clone(), st.partial.clone())),
    }
}

/// Прочитанная сборка целиком (ждёт чтение): иконки, названия для квестов, черновик, запись.
fn load(dir: &Path, e: &Env) -> Res<(Arc<Pack>, u64)> {
    let key = fingerprint(dir, e);
    for _ in 0..3 {
        if let Some((p, info)) = cached_pack(dir, &key) {
            return Ok((p, info.ms));
        }
        let job = job_for(dir, e, &key);
        job.waiters.fetch_add(1, Ordering::SeqCst);
        let r = {
            let mut st = lock(&job.st);
            while st.result.is_none() {
                st = job.cv.wait(st).unwrap_or_else(|p| p.into_inner());
            }
            st.result.clone().unwrap_or_else(|| Err(STOPPED.into()))
        };
        job.waiters.fetch_sub(1, Ordering::SeqCst);
        match r {
            Err(m) if m == STOPPED => continue, // остановили, пока ждали (поменялись моды) — читаем заново
            r => return r.map(|(p, info)| (p, info.ms)),
        }
    }
    Err(STOPPED.into())
}

/// Остановить чтение сборки (автор ушёл из «Рецептов»). Если результат кто-то ждёт — не трогаем.
fn stop(dir: &Path) {
    if let Some(j) = lock(jobs()).get(dir) {
        if j.waiters.load(Ordering::SeqCst) == 0 {
            j.stop.store(true, Ordering::Relaxed);
        }
    }
}

/// Корень сборки в порядке чтения (позже — главнее): клиент игры, моды, глобальные датапаки, kubejs/data.
struct Part {
    label: String,
    kind: &'static str,
    path: PathBuf,
    jar: bool,
    /// JAR (клиент, моды): разбор кэшируется на диске
    cached: bool,
}

fn parts(dir: &Path, e: &Env) -> Vec<Part> {
    let mut out = Vec::new();
    if let Some(jar) = &e.client_jar {
        out.push(Part { label: "Minecraft".into(), kind: "vanilla", path: jar.clone(), jar: true, cached: true });
    }
    let mut jars = e.mods.clone();
    jars.sort_by(|a, b| a.2.cmp(&b.2));
    for (id, name, jar) in jars {
        out.push(Part { label: if name.is_empty() { id } else { name }, kind: "mod", path: jar, jar: true, cached: true });
    }
    // глобальные датапаки (кроме своего)
    if let Some(g) = &e.targets.global {
        if let Ok(rd) = fs::read_dir(dir.join(&g.folder)) {
            let mut list: Vec<PathBuf> = rd.flatten().map(|x| x.path()).filter(|p| p.file_name().is_some_and(|n| n != PACK_DIR)).collect();
            list.sort();
            for p in list {
                let zip = p.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip"));
                if !zip && !p.join("data").is_dir() {
                    continue;
                }
                let label = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                out.push(Part { label, kind: "datapack", path: p, jar: zip, cached: false });
            }
        }
    }
    let kj = dir.join("kubejs");
    if kj.join("data").is_dir() {
        out.push(Part { label: "KubeJS".into(), kind: "kubejs", path: kj, jar: false, cached: false });
    }
    out
}

/// Сборка данных из разобранных корней (`None` — ещё не прочитан: частичный список).
fn build(e: &Env, ru: Option<&str>, parts: &[Part], got: &[Option<scan::Extract>]) -> Pack {
    let ids: HashSet<String> = e.mods.iter().map(|m| m.0.clone()).chain(["minecraft".to_string(), "forge".into(), "neoforge".into(), "fabric".into(), "c".into()]).collect();
    let mut r = read::Reader::new(&e.minecraft, Some(ids));
    if let Some(text) = ru {
        r.lang(text, true);
    }
    for (p, x) in parts.iter().zip(got) {
        let root = r.add_root(&p.label, p.kind, p.path.clone(), p.jar);
        if let Some(x) = x {
            if x.failed && p.kind == "mod" {
                r.pack.skipped += 1;
            }
            scan::replay(&mut r, root, x);
        }
    }
    r.finish()
}

fn read_pack(dir: &Path, e: &Env, job: &Job) -> Res<(Arc<Pack>, ReadInfo)> {
    let started = Instant::now();
    let legacy = Fmt::of(&e.minecraft).legacy();
    let written: HashSet<String> = ledger(dir).files.into_iter().collect();
    let parts = parts(dir, e);
    let total = parts.len();
    let ru = vanilla_russian(e);
    lock(&job.st).progress = Progress { total, stage: "mods", ..Progress::default() };
    // 4 ядра — 3 потока разбора: интерфейс и игра не замирают; память — по одному JAR на поток
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).saturating_sub(1).clamp(1, 3).min(total.max(1));
    let next = AtomicUsize::new(0);
    let mut got: Vec<Option<scan::Extract>> = (0..total).map(|_| None).collect();
    let mut cached = 0;
    std::thread::scope(|s| {
        let (tx, rx) = mpsc::channel::<(usize, scan::Extract, bool)>();
        for _ in 0..threads {
            let (tx, parts, next, written) = (tx.clone(), &parts, &next, &written);
            s.spawn(move || loop {
                if job.stop.load(Ordering::Relaxed) {
                    break;
                }
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(p) = parts.get(i) else { break };
                lock(&job.st).progress.current = p.label.clone();
                let (x, hit) = if p.cached {
                    jarcache::load(dir, &p.path, legacy)
                } else if p.kind == "kubejs" {
                    (scan::extract(&p.path, false, legacy, &|q| written.contains(&format!("kubejs/{q}"))), false)
                } else {
                    (scan::extract(&p.path, p.jar, legacy, &|_| false), false)
                };
                if tx.send((i, x, hit)).is_err() {
                    break;
                }
            });
        }
        drop(tx);
        let mut done = 0;
        // первый частичный список — почти сразу (по нескольким модам он строится за доли секунды), дальше —
        // не чаще, чем вдвое дольше последней сборки: на сборке в 300 модов она сама занимает секунды
        let mut snap = Instant::now();
        let mut every = Duration::from_millis(SNAPSHOT_MS.load(Ordering::Relaxed) / 2);
        for (i, x, hit) in rx {
            got[i] = Some(x);
            done += 1;
            cached += hit as usize;
            {
                let mut st = lock(&job.st);
                st.progress.done = done;
                st.progress.cached = cached;
                st.progress.ms = started.elapsed().as_millis() as u64;
            }
            if job.stale() {
                job.stop.store(true, Ordering::Relaxed);
                break;
            }
            // долгое чтение — список и поиск по уже прочитанному
            if done < total && snap.elapsed() >= every {
                let t = Instant::now();
                let partial = Arc::new(build(e, ru.as_deref(), &parts, &got));
                let base = SNAPSHOT_MS.load(Ordering::Relaxed);
                every = if base == 0 { Duration::ZERO } else { Duration::from_millis(base).max(t.elapsed() * 2) };
                let mut st = lock(&job.st);
                st.partial = Some(partial);
                st.progress.partial = true;
                snap = Instant::now();
            }
        }
    });
    if job.stop.load(Ordering::Relaxed) {
        return Err(STOPPED.into());
    }
    let extract_ms = started.elapsed().as_millis() as u64;
    {
        let mut st = lock(&job.st);
        st.progress.current = "теги, рецепты, добыча, генерация мира".into();
        st.progress.stage = "build";
    }
    let t = Instant::now();
    let pack = Arc::new(build(e, ru.as_deref(), &parts, &got));
    let build_ms = t.elapsed().as_millis() as u64;
    drop(got);
    jarcache::prune(dir, &parts.iter().filter(|p| p.cached).map(|p| jarcache::file_of(dir, &p.path)).collect());
    Ok((pack, ReadInfo { ms: started.elapsed().as_millis() as u64, roots: total, cached, extract_ms, build_ms, threads }))
}

fn ledger(dir: &Path) -> Ledger {
    util::read_json::<Ledger>(&dir.join(LEDGER), 4 << 20).ok().flatten().unwrap_or_default()
}

/// Ключ кэша: файлы модов, глобальные датапаки, kubejs/data и записанное Студией.
fn fingerprint(dir: &Path, e: &Env) -> String {
    let mut parts: Vec<String> = e.mods.iter().map(|m| format!("{}:{}", m.2.display(), fs::metadata(&m.2).map(|x| x.len()).unwrap_or(0))).collect();
    for extra in [e.targets.global.as_ref().map(|g| g.folder.clone()), Some("kubejs/data".into()), Some(LEDGER.into())].into_iter().flatten() {
        let p = dir.join(&extra);
        let stamp = fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
        parts.push(format!("{extra}:{stamp}"));
    }
    parts.push(e.minecraft.clone());
    // клиент мог скачаться после первого открытия (до первого запуска его нет) — тогда читаем заново
    parts.push(format!("client:{}", e.client_jar.as_ref().and_then(|j| fs::metadata(j).ok()).map(|m| m.len()).unwrap_or(0)));
    parts.join("|")
}

/// Русский язык ванили: `versions/<v>/<v>.json` → индекс ассетов → `minecraft/lang/ru_ru.json` в `assets/objects`.
fn vanilla_russian(e: &Env) -> Option<String> {
    let version: Value = util::read_json(&e.game.join("versions").join(&e.minecraft).join(format!("{}.json", e.minecraft)), 8 << 20).ok().flatten()?;
    let index_id = version.get("assetIndex")?.get("id")?.as_str()?;
    if !util::valid_file_name(index_id) {
        return None;
    }
    let index: Value = util::read_json(&e.game.join("assets").join("indexes").join(format!("{index_id}.json")), 16 << 20).ok().flatten()?;
    let hash = index.get("objects")?.get("minecraft/lang/ru_ru.json")?.get("hash")?.as_str()?;
    if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let file = e.game.join("assets").join("objects").join(&hash[..2]).join(hash);
    if !util::real_file(&file) || fs::metadata(&file).map(|m| m.len()).unwrap_or(0) > 8 << 20 {
        return None;
    }
    fs::read_to_string(file).ok()
}

// ---------------------------------------------------------------------------------------------
// Обзор и запросы
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub minecraft: String,
    pub loader: String,
    pub fmt: Fmt,
    pub counts: BTreeMap<String, usize>,
    pub read_ms: u64,
    pub read: ReadInfo,
    /// Сборка ещё читается: ход чтения; данные выше — по уже прочитанным модам (или пустые)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loading: Option<Progress>,
    /// Конфликты и одинаковые материалы ещё считаются в фоне (списки пустые) — спросить обзор ещё раз
    pub analyzing: bool,
    pub skipped: usize,
    pub targets: Targets,
    pub au: Option<AuInfo>,
    pub create: bool,
    pub conflicts: Vec<Conflict>,
    pub materials: Vec<Material>,
    pub names: BTreeMap<String, String>,
    pub mods: Vec<(String, String)>,
    pub applied: Spec,
    pub applied_target: String,
    pub applied_at: String,
    pub draft: Spec,
    pub changes: Vec<write::Change>,
    pub can_undo: bool,
}

fn draft(dir: &Path) -> Spec {
    util::read_json::<Spec>(&dir.join(DRAFT), 4 << 20).ok().flatten().unwrap_or_else(|| ledger(dir).spec)
}

fn priority(e: &Env) -> Vec<String> {
    e.au.as_ref().map(|a| a.mod_priorities.clone()).filter(|p| !p.is_empty()).unwrap_or_else(|| analyze::DEFAULT_PRIORITY.iter().map(|s| s.to_string()).collect())
}

/// Конфликты и одинаковые материалы для черновика: считаются один раз на сборку и черновик (опрос обзора, черновик).
fn analysis_key(spec: &Spec, prio: &[String]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_string(spec).unwrap_or_default().hash(&mut h);
    prio.hash(&mut h);
    h.finish()
}

fn analysis(dir: &Path, pack: &Arc<Pack>, spec: &Spec, e: &Env) -> Arc<(Vec<Conflict>, Vec<Material>)> {
    let prio = priority(e);
    let h = analysis_key(spec, &prio);
    if let Some(a) = lock(cache()).get(dir).filter(|l| Arc::ptr_eq(&l.pack, pack)).and_then(|l| l.analysis.as_ref().filter(|a| a.0 == h).map(|a| a.1.clone())) {
        return a;
    }
    let extra: Vec<Recipe> = spec.recipes.iter().map(analyze::spec_recipe).collect();
    let removed: BTreeSet<String> = spec.removed.iter().cloned().chain(spec.recipes.iter().filter_map(|r| r.replaces.clone())).collect();
    let a = Arc::new((analyze::conflicts(pack, &extra, &removed), analyze::materials(pack, &prio)));
    if let Some(l) = lock(cache()).get_mut(dir).filter(|l| Arc::ptr_eq(&l.pack, pack)) {
        l.analysis = Some((h, a.clone()));
    }
    a
}

/// Конфликты и материалы для обзора, не задерживая его: посчитанные — сразу, иначе считаются в фоне (`None`,
/// обзор говорит `analyzing` и интерфейс спросит ещё). На сборке в 300 модов это секунды — раньше первый экран
/// после чтения ждал их целиком.
fn analysis_soon(dir: &Path, pack: &Arc<Pack>, spec: &Spec, e: &Env) -> Option<Arc<(Vec<Conflict>, Vec<Material>)>> {
    let h = analysis_key(spec, &priority(e));
    {
        let mut c = lock(cache());
        let Some(l) = c.get_mut(dir).filter(|l| Arc::ptr_eq(&l.pack, pack)) else {
            drop(c);
            return Some(analysis(dir, pack, spec, e)); // сборки нет в памяти (вытеснена другой) — по-старому
        };
        if let Some(a) = l.analysis.as_ref().filter(|a| a.0 == h) {
            return Some(a.1.clone());
        }
        if l.analyzing == Some(h) {
            return None;
        }
        l.analyzing = Some(h);
    }
    let (d, p, s, env) = (dir.to_path_buf(), pack.clone(), spec.clone(), e.clone());
    let spawned = std::thread::Builder::new().name("studio-recipes-analysis".into()).spawn(move || {
        analysis(&d, &p, &s, &env);
        if let Some(l) = lock(cache()).get_mut(&d).filter(|l| l.analyzing == Some(h)) {
            l.analyzing = None;
        }
    });
    if spawned.is_err() {
        if let Some(l) = lock(cache()).get_mut(dir) {
            l.analyzing = None;
        }
        return Some(analysis(dir, pack, spec, e));
    }
    None
}

/// Обзор сборки. Пока сборка читается — сразу ответ с ходом чтения (и данными по уже прочитанным модам):
/// интерфейс спрашивает снова, пока `loading` не пропадёт.
pub fn overview(layout: &Layout, slug: &str) -> Res<Overview> {
    let dir = library::instance_dir(layout, slug)?;
    let (e, listing) = match env_soon(layout, &dir)? {
        Some(e) => (e, None),
        None => {
            let (e, jars) = env_listing(layout, &dir)?;
            (e, Some(jars))
        }
    };
    let got = match listing {
        Some(jars) => Got::Loading(Progress { total: jars, stage: "list", current: "список модов".into(), ..Progress::default() }, None),
        None => peek(&dir, &e)?,
    };
    let (pack, info, loading) = match got {
        Got::Ready(p, info) => (p, info, None),
        Got::Loading(prog, partial) => (partial.unwrap_or_else(|| Arc::new(Pack { fmt: Some(Fmt::of(&e.minecraft)), ..Pack::default() })), ReadInfo::default(), Some(prog)),
    };
    if loading.is_none() {
        warm_icons(dir.clone(), e.clone(), pack.clone());
    }
    let spec = draft(&dir);
    // конфликты и материалы — только по всей сборке (по части модов они врут)
    let a = if loading.is_none() { analysis_soon(&dir, &pack, &spec, &e) } else { Some(Arc::new((Vec::new(), Vec::new()))) };
    let analyzing = a.is_none();
    let (conflicts, materials) = a.map(|a| (a.0.clone(), a.1.clone())).unwrap_or_default();
    let mut names = BTreeMap::new();
    for id in conflicts.iter().flat_map(|c| &c.outputs).chain(materials.iter().flat_map(|m| m.forms.iter().flat_map(|f| &f.items))) {
        names.insert(id.clone(), pack.name(id));
    }
    let led = ledger(&dir);
    let counts = BTreeMap::from([
        ("recipes".to_string(), pack.recipes.len()),
        ("loot".into(), pack.loot.len()),
        ("tags".into(), pack.tags.len()),
        ("ores".into(), pack.ores.len()),
        ("spawns".into(), pack.spawns.len()),
        ("trades".into(), pack.trades.len()),
        ("items".into(), pack.items.len()),
        ("mods".into(), listing.unwrap_or(e.mods.len())),
    ]);
    Ok(Overview {
        fmt: pack.fmt.clone().unwrap_or_else(|| Fmt::of(&e.minecraft)),
        minecraft: e.minecraft.clone(),
        loader: e.loader.clone(),
        counts,
        read_ms: info.ms,
        read: info,
        skipped: pack.skipped,
        targets: e.targets.clone(),
        au: e.au.clone(),
        create: e.create,
        changes: if loading.is_none() { write::preview(&pack, &spec) } else { Vec::new() },
        loading,
        analyzing,
        conflicts,
        materials,
        names,
        mods: e.mods.iter().map(|m| (m.0.clone(), m.1.clone())).collect(),
        applied: led.spec,
        applied_target: led.target,
        applied_at: led.at,
        draft: spec,
        can_undo: dir.join(UNDO_DIR).join("undo.json").is_file(),
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Query {
    /// recipes | loot | ores | spawns | trades | items
    pub what: String,
    #[serde(default)]
    pub text: String,
    /// Мод (namespace) или группа рецептов / вид таблицы
    #[serde(default)]
    pub filter: String,
    #[serde(default)]
    pub offset: usize,
    #[serde(default)]
    pub limit: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub total: usize,
    pub rows: Vec<Value>,
    /// Русские названия предметов и `#тегов`
    pub names: BTreeMap<String, String>,
    /// Русские названия остального: ключ `вид:id` — `loot:…`, `entity:…`, `feature:…`, `profession:…`
    pub titles: BTreeMap<String, String>,
    /// Сборка ещё читается: строки — по уже прочитанным модам
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loading: Option<Progress>,
}

/// Мод по пространству имён: название из списка модов сборки.
fn mod_label(e: &Env, ns: &str) -> String {
    if ns == "minecraft" {
        return "Minecraft".into();
    }
    e.mods.iter().find(|m| m.0 == ns).map(|m| m.1.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| ns.to_string())
}

/// Отбор и сортировка по очкам поиска (пустой запрос — исходный порядок).
fn ranked<'a, T>(items: impl Iterator<Item = &'a T>, n: &Option<search::Needle>, fields: impl Fn(&T) -> Vec<String>) -> Vec<&'a T>
where
    T: 'a,
{
    let Some(n) = n else { return items.collect() };
    let mut hits: Vec<(u32, usize, &T)> = items
        .enumerate()
        .filter_map(|(i, x)| {
            let f = fields(x);
            search::score(n, &f.iter().map(String::as_str).collect::<Vec<_>>()).map(|s| (s, i, x))
        })
        .collect();
    hits.sort_by_key(|h| (h.0, h.1));
    hits.into_iter().map(|h| h.2).collect()
}

/// Строки по всей сборке (ждёт, пока сборка дочитается) — для других модулей Студии (квесты).
pub fn query(layout: &Layout, slug: &str, q: &Query) -> Res<Page> {
    query_with(layout, slug, q, false)
}

/// Строки. `live` (панель «Рецептов») — не ждать: пока сборка читается, строки по уже прочитанным модам и `loading`.
/// `what: "stop"` — автор ушёл из «Рецептов»: остановить чтение сборки (кэш на диске остаётся).
/// Правки характеристик в списке «было → стало» черновика: числа как в подсказке игры (с базой игрока).
fn stat_changes(dir: &Path, pack: &Pack, edits: &[StatEdit]) -> Vec<write::Change> {
    let snap = balance::load(dir);
    edits
        .iter()
        .map(|e| {
            let it = snap.as_ref().and_then(|s| s.items.get(&e.id));
            let hit = it.and_then(|i| i.edit.iter().find(|(_, v)| v["param"] == e.param.as_str()));
            let (key, base) = hit.map(|(k, v)| (k.as_str(), v["base"].as_f64().unwrap_or(0.0))).unwrap_or((e.param.as_str(), 0.0));
            let label = match key {
                "damage" => "урон",
                "speed" => "скорость атаки",
                "armor" => "защита",
                "toughness" => "твёрдость",
                "knockback" => "сопр. отбрасыванию",
                "durability" | "max_damage" => "прочность",
                "max_stack_size" => "стопка",
                k => k.rsplit([':', '.', '@']).next().unwrap_or(k),
            };
            let num = |x: f64| {
                let r = (x * 100.0).round() / 100.0;
                if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r}").replace('.', ",") }
            };
            let name = if e.kind == "entity" { names::entity(pack, &e.id) } else { pack.name(&e.id) };
            write::Change {
                area: "stat".into(),
                id: format!("{} {}", e.id, e.param),
                title: format!("{name}: {label}"),
                was: e.from.map(|f| num(f + base)).unwrap_or_else(|| "—".into()),
                now: num(e.to + base),
                works: "1.20.1 Fabric".into(),
                icon: (e.kind == "item").then(|| e.id.clone()),
            }
        })
        .collect()
}

/// Числа предмета: из снимка агента, иначе ванильная таблица.
fn stat_values(snap: Option<&balance::Snap>, id: &str) -> Vec<(String, f64, &'static str)> {
    match snap.and_then(|s| s.items.get(id)) {
        Some(s) => s.stats.iter().map(|(k, v)| (k.clone(), *v, "snapshot")).collect(),
        None => stats::vanilla(id).into_iter().map(|(k, v)| (k.to_string(), v, "vanilla")).collect(),
    }
}

fn query_with(layout: &Layout, slug: &str, q: &Query, live: bool) -> Res<Page> {
    let dir = library::instance_dir(layout, slug)?;
    let empty = |loading| Page { total: 0, rows: Vec::new(), names: BTreeMap::new(), titles: BTreeMap::new(), loading };
    if q.what == "stop" {
        stop(&dir);
        return Ok(empty(None));
    }
    let e = if live {
        match env_soon(layout, &dir)? {
            Some(e) => e,
            None => return Ok(empty(Some(Progress { stage: "list", ..Progress::default() }))),
        }
    } else {
        env(layout, &dir)?
    };
    // «Характеристики»: состояние снимка агента (и запуск по text = "run") — без чтения рецептов
    if q.what == "statsnap" {
        if q.text == "run" {
            balance::start(layout, &dir, &e.minecraft, &e.loader)?;
        }
        let draft: Spec = util::read_json(&dir.join(DRAFT), 4 << 20).ok().flatten().unwrap_or_default();
        let row = balance::status(&dir, &e.minecraft, &e.loader, &draft.stats);
        return Ok(Page { total: 1, rows: vec![row], names: BTreeMap::new(), titles: BTreeMap::new(), loading: None });
    }
    let (pack, loading) = match if live { peek(&dir, &e)? } else { load(&dir, &e).map(|(p, _)| Got::Ready(p, ReadInfo::default()))? } {
        Got::Ready(p, _) => (p, None),
        Got::Loading(prog, Some(p)) => (p, Some(prog)),
        Got::Loading(prog, None) => return Ok(empty(Some(prog))),
    };
    let p = &*pack;
    let n = search::needle(&q.text);
    let limit = if q.limit == 0 { 60 } else { q.limit.min(300) };
    let en = |id: &str| p.english.get(id).cloned().unwrap_or_default();
    let mut ids: BTreeSet<String> = BTreeSet::new();
    let mut titles: BTreeMap<String, String> = BTreeMap::new();
    let (total, rows): (usize, Vec<Value>) = match q.what.as_str() {
        "recipes" => {
            let all = p.recipes.iter().filter(|r| q.filter.is_empty() || namespace(&r.id) == q.filter || r.group == q.filter);
            let hits = ranked(all, &n, |r| {
                let out = r.outputs.first().map(|o| o.item.as_str()).unwrap_or("");
                vec![p.name(out), en(out), r.id.clone(), r.source.clone()]
            });
            for r in hits.iter().skip(q.offset).take(limit) {
                ids.extend(r.outputs.iter().map(|o| o.item.clone()));
                ids.extend(r.inputs.iter().flat_map(|i| i.options.iter().take(4).cloned()));
                if let Some(s) = &r.station {
                    ids.insert(s.clone());
                }
            }
            (hits.len(), hits.iter().skip(q.offset).take(limit).map(|r| serde_json::to_value(r).unwrap_or_default()).collect())
        }
        "loot" => {
            let all = p.loot.iter().filter(|l| q.filter.is_empty() || l.kind == q.filter);
            let hits = ranked(all, &n, |l| {
                let mut f = vec![names::loot(p, &l.id, &l.source), l.id.clone(), l.source.clone()];
                f.extend(l.drops.iter().take(12).map(|d| p.name(&d.item)));
                f
            });
            for l in hits.iter().skip(q.offset).take(limit) {
                titles.insert(format!("loot:{}", l.id), names::loot(p, &l.id, &l.source));
                ids.extend(l.drops.iter().map(|d| d.item.clone()));
                for x in &l.entries {
                    match x.kind.as_str() {
                        "item" => {
                            ids.insert(x.name.clone());
                        }
                        "tag" => {
                            ids.insert(format!("#{}", x.name.trim_start_matches('#')));
                        }
                        "nested" if !x.name.is_empty() => {
                            titles.insert(format!("loot:{}", x.name), names::loot(p, &x.name, ""));
                        }
                        _ => {}
                    }
                }
            }
            (hits.len(), hits.iter().skip(q.offset).take(limit).map(|l| serde_json::to_value(l).unwrap_or_default()).collect())
        }
        "ores" => {
            let all = p.ores.iter().filter(|o| q.filter.is_empty() || o.dimension == q.filter);
            let hits = ranked(all, &n, |o| {
                let mut f = vec![names::feature(p, &o.id, &o.blocks)];
                f.extend(o.blocks.iter().map(|b| en(b)));
                f.push(o.id.clone());
                f.push(o.source.clone());
                f
            });
            for o in hits.iter().skip(q.offset).take(limit) {
                titles.insert(format!("feature:{}", o.id), names::feature(p, &o.id, &o.blocks));
                titles.insert(format!("dimension:{}", o.dimension), names::dimension(p, &o.dimension));
                ids.extend(o.blocks.iter().cloned());
            }
            (hits.len(), hits.iter().skip(q.offset).take(limit).map(|o| serde_json::to_value(o).unwrap_or_default()).collect())
        }
        "spawns" => {
            let all = p.spawns.iter().filter(|s| q.filter.is_empty() || s.category == q.filter);
            let hits = ranked(all, &n, |s| {
                vec![names::entity(p, &s.entity), p.lang_en.get(&format!("entity.{}.{}", namespace(&s.entity), path_of(&s.entity))).cloned().unwrap_or_default(), s.entity.clone(), mod_label(&e, namespace(&s.entity))]
            });
            for s in hits.iter().skip(q.offset).take(limit) {
                ids.insert(format!("{}_spawn_egg", s.entity));
                titles.insert(format!("entity:{}", s.entity), names::entity(p, &s.entity));
            }
            (hits.len(), hits.iter().skip(q.offset).take(limit).map(|s| serde_json::to_value(s).unwrap_or_default()).collect())
        }
        "trades" => {
            let all = p.trades.iter().filter(|t| q.filter.is_empty() || t.profession == q.filter);
            let hits = ranked(all, &n, |t| vec![p.name(&t.gives.0), en(&t.gives.0), names::profession(p, &t.profession), t.id.clone()]);
            for t in hits.iter().skip(q.offset).take(limit) {
                ids.insert(t.gives.0.clone());
                ids.extend(t.wants.iter().map(|w| w.0.clone()));
                titles.insert(format!("profession:{}", t.profession), names::profession(p, &t.profession));
            }
            (hits.len(), hits.iter().skip(q.offset).take(limit).map(|t| serde_json::to_value(t).unwrap_or_default()).collect())
        }
        "items" => {
            // предметы и теги для выбора: по очкам поиска (русское, английское, id, мод), теги — после предметов
            let items = p.items.iter().filter(|id| q.filter.is_empty() || namespace(id) == q.filter);
            let mut hits: Vec<String> = ranked(items, &n, |id| vec![p.name(id), en(id), id.clone(), mod_label(&e, namespace(id))]).into_iter().cloned().collect();
            if n.is_some() {
                let tags: Vec<String> = p.tags.keys().map(|k| format!("#{k}")).collect();
                hits.extend(ranked(tags.iter(), &n, |t| vec![names::tag(p, t), t.clone()]).into_iter().cloned());
            }
            ids.extend(hits.iter().skip(q.offset).take(limit).cloned());
            (hits.len(), hits.into_iter().skip(q.offset).take(limit).map(|id| {
                let tagged = id.starts_with('#');
                let size = if tagged { p.tag(&id).len() } else { 0 };
                json!({ "id": id, "tagSize": size, "items": if tagged { p.tag(&id).into_iter().take(6).collect::<Vec<_>>() } else { Vec::new() } })
            }).collect())
        }
        // «Характеристики»: моды, у которых есть что показать (оружие, броня, инструменты, магия, настройки)
        "statmods" => {
            let mods: Vec<(String, String)> = e.mods.iter().map(|m| (m.0.clone(), m.1.clone())).collect();
            let files = stats::configs(&dir);
            let cfg = stats::config_rows(&files, &mods, "");
            let tagged = stats::tag_groups(p);
            let snap = balance::load(&dir);
            let hint = |id: &str| snap.as_ref().and_then(|s| s.items.get(id)).map_or("", balance::group_of);
            let mut per: BTreeMap<String, (BTreeMap<&str, usize>, usize, usize)> = BTreeMap::new();
            for id in &p.items {
                let g = stats::group_with(p, id, &tagged, &hint);
                if !g.is_empty() {
                    *per.entry(namespace(id).to_string()).or_default().0.entry(g).or_default() += 1;
                }
            }
            for r in &cfg {
                let x = per.entry(r["mod"].as_str().unwrap_or("-").to_string()).or_default();
                x.2 += 1;
                if r["stat"].as_str().is_some_and(|s| !s.is_empty()) {
                    x.1 += 1;
                }
            }
            let mut rows: Vec<Value> = per
                .into_iter()
                .filter(|(ns, _)| n.as_ref().is_none_or(|_| ranked([ns.clone()].iter(), &n, |x| vec![mod_label(&e, x), x.clone()]).len() == 1))
                .map(|(ns, (groups, stat, all))| json!({ "id": ns, "name": if ns == "-" { "Без мода".to_string() } else { mod_label(&e, &ns) }, "groups": groups, "statSettings": stat, "settings": all }))
                .collect();
            rows.sort_by_key(|r| (r["id"] == "minecraft", std::cmp::Reverse(r["statSettings"].as_u64().unwrap_or(0) * 10 + r["groups"].as_object().map_or(0, |g| g.values().filter_map(Value::as_u64).sum::<u64>())), r["name"].as_str().unwrap_or("").to_lowercase()));
            (rows.len(), rows)
        }
        // «Характеристики»: все значения по группе и параметру во всей сборке — для «места в сборке» до и после правки
        "statpool" => {
            let snap = balance::load(&dir);
            let tagged = stats::tag_groups(p);
            let hint = |id: &str| snap.as_ref().and_then(|s| s.items.get(id)).map_or("", balance::group_of);
            let mut pool: BTreeMap<(&str, String), Vec<f64>> = BTreeMap::new();
            for id in &p.items {
                let g = stats::group_with(p, id, &tagged, &hint);
                if g.is_empty() {
                    continue;
                }
                for (k, v, _) in stat_values(snap.as_deref(), id) {
                    pool.entry((g, k)).or_default().push(v);
                }
            }
            let rows: Vec<Value> = pool
                .into_iter()
                .map(|((g, k), mut v)| {
                    v.sort_by(|a, b| b.total_cmp(a));
                    json!({ "group": g, "stat": k, "values": v })
                })
                .collect();
            (rows.len(), rows)
        }
        // предметы мода по группам (что известно о числах) и его настройки баланса из конфигов
        "stats" => {
            let mods: Vec<(String, String)> = e.mods.iter().map(|m| (m.0.clone(), m.1.clone())).collect();
            let ns = q.filter.as_str();
            let snap = balance::load(&dir);
            let known = |id: &str| stat_values(snap.as_deref(), id);
            let hint = |id: &str| snap.as_ref().and_then(|s| s.items.get(id)).map_or("", balance::group_of);
            let mut rows: Vec<Value> = if ns == "-" { Vec::new() } else { stats::items(p, ns, &known, &hint) };
            for r in &mut rows {
                r["kind"] = json!("item");
                if let Some(id) = r["id"].as_str() {
                    ids.insert(id.to_string());
                    if let Some(s) = snap.as_ref().and_then(|s| s.items.get(id)) {
                        r["edit"] = json!(s.edit);
                        r["was"] = json!(s.was);
                    }
                }
            }
            if !ns.is_empty() {
                rows.extend(stats::config_rows(&stats::configs(&dir), &mods, ns).into_iter().map(|mut r| {
                    r["kind"] = json!("config");
                    r
                }));
            }
            if n.is_some() {
                let names: Vec<String> = rows.iter().map(|r| r["id"].as_str().map(|i| format!("{} {i}", p.name(i))).unwrap_or_else(|| format!("{} {}", r["key"].as_str().unwrap_or(""), r["file"].as_str().unwrap_or("")))).collect();
                let keep: HashSet<&String> = ranked(names.iter(), &n, |s| vec![s.clone()]).into_iter().collect();
                let mut i = 0;
                rows.retain(|_| {
                    let k = keep.contains(&names[i]);
                    i += 1;
                    k
                });
            }
            (rows.len(), rows.into_iter().take(3000).collect())
        }
        _ => return Err("Неизвестный раздел.".into()),
    };
    let names = ids.into_iter().map(|i| {
        let n = if i.starts_with('#') { names::tag(p, &i) } else { p.name(&i) };
        (i, n)
    }).collect();
    Ok(Page { total, rows, names, titles, loading })
}

// ---------------------------------------------------------------------------------------------
// Иконки: кэш в памяти и на диске сборки (`.vorda/studio-icons.json`), пачками, прогрев в фоне
// ---------------------------------------------------------------------------------------------

const ICONS: &str = ".vorda/studio-icons.json";
/// Версия способа рисовать иконки: меняется — кэш (и «иконки нет») пересчитывается. Квесты добавляют её к своему кэшу.
pub const ICONS_SCHEMA: u32 = 3;
/// Сколько иконок за один вызов (интерфейс шлёт видимые первыми).
const ICONS_PER_CALL: usize = 400;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct IconFile {
    schema: u32,
    key: String,
    /// id → `data:image/png;base64,…`; пустая строка — иконки правда нет (покажем букву)
    icons: BTreeMap<String, String>,
}

struct IconMem {
    key: String,
    icons: HashMap<String, String>,
    /// Есть не записанное на диск; когда записывали (файл большой — пишем не после каждой пачки)
    dirty: bool,
    saved: Option<Instant>,
}

/// Чаще этого файл иконок не переписываем (на большой сборке он — десятки МБ)
const ICONS_SAVE_EVERY: Duration = Duration::from_secs(5);

fn icon_mem() -> &'static Mutex<HashMap<PathBuf, IconMem>> {
    static C: OnceLock<Mutex<HashMap<PathBuf, IconMem>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Иконки зависят только от модов, клиента игры и версии (не от правок Студии).
fn icon_key(e: &Env) -> String {
    let mut parts: Vec<String> = e.mods.iter().map(|m| format!("{}:{}", m.2.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), fs::metadata(&m.2).map(|x| x.len()).unwrap_or(0))).collect();
    parts.sort();
    parts.push(format!("{}|client:{}|v{ICONS_SCHEMA}", e.minecraft, e.client_jar.as_ref().and_then(|j| fs::metadata(j).ok()).map(|m| m.len()).unwrap_or(0)));
    parts.join("|")
}

/// Уже известные иконки (из памяти или с диска) и список тех, что надо посчитать.
fn icons_known(dir: &Path, key: &str, ids: &[String]) -> (BTreeMap<String, String>, Vec<String>) {
    let mut mem = icon_mem().lock().unwrap_or_else(|p| p.into_inner());
    if mem.get(dir).map(|m| m.key != key).unwrap_or(true) {
        let disk = util::read_json::<IconFile>(&dir.join(ICONS), 64 << 20).ok().flatten().filter(|f| f.schema == ICONS_SCHEMA && f.key == key);
        mem.retain(|k, _| k == dir); // одна сборка в памяти
        mem.insert(dir.to_path_buf(), IconMem { key: key.to_string(), icons: disk.map(|f| f.icons.into_iter().collect()).unwrap_or_default(), dirty: false, saved: None });
    }
    let m = &mem[dir];
    let mut known = BTreeMap::new();
    let mut todo = Vec::new();
    for id in ids {
        match m.icons.get(id) {
            Some(v) => {
                known.insert(id.clone(), v.clone());
            }
            None => todo.push(id.clone()),
        }
    }
    (known, todo)
}

/// Посчитать иконки (JAR открываются один раз на пачку) и положить в кэш; на диск — `icons_save`.
fn icons_compute(dir: &Path, key: &str, pack: &Pack, ids: &[String]) -> BTreeMap<String, String> {
    let zips = scan::Zips::default();
    let mut out = BTreeMap::new();
    for id in ids {
        let png = match id.strip_prefix('#') {
            // тег — иконка его предмета (ванильный, если есть)
            Some(t) => {
                let items = pack.tag(t);
                let first = items.iter().find(|i| namespace(i) == "minecraft").or_else(|| items.iter().next()).cloned();
                // пустой или неизвестный тег (`c:crops/wheat` без файла тега) — предмет по последнему слову
                let last = path_of(t).rsplit('/').next().unwrap_or("");
                let guess = [format!("minecraft:{last}"), format!("minecraft:{}", last.trim_end_matches('s'))].into_iter().find(|i| pack.items.contains(i));
                first.or(guess).and_then(|i| scan::icon_with(pack, &zips, &i))
            }
            None => scan::icon_with(pack, &zips, id),
        };
        out.insert(id.clone(), png.map(|p| format!("data:image/png;base64,{}", crate::museum::base64(&p))).unwrap_or_default());
    }
    drop(zips);
    if let Some(m) = lock(icon_mem()).get_mut(dir).filter(|m| m.key == key) {
        m.icons.extend(out.iter().map(|(k, v)| (k.clone(), v.clone())));
        m.dirty = true;
    }
    out
}

/// Записать кэш иконок на диск: `force` — сейчас (конец прогрева), иначе не чаще `ICONS_SAVE_EVERY`.
fn icons_save(dir: &Path, key: &str, force: bool) {
    let snapshot = {
        let mut mem = lock(icon_mem());
        match mem.get_mut(dir).filter(|m| m.key == key && m.dirty && (force || m.saved.is_none_or(|t| t.elapsed() >= ICONS_SAVE_EVERY))) {
            Some(m) => {
                m.dirty = false;
                m.saved = Some(Instant::now());
                Some(IconFile { schema: ICONS_SCHEMA, key: key.to_string(), icons: m.icons.iter().map(|(k, v)| (k.clone(), v.clone())).collect() })
            }
            None => None,
        }
    };
    if let Some(f) = snapshot {
        if let Ok(bytes) = serde_json::to_vec(&f) {
            let _ = util::atomic_write(&dir.join(ICONS), &bytes);
        }
    }
}

fn warming() -> &'static Mutex<HashSet<PathBuf>> {
    static W: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    W.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Иконки `data:image/png;base64,…` для предметов и `#тегов` (нет иконки — нет ключа). До 400 за раз.
pub fn icons(layout: &Layout, slug: &str, ids: &[String]) -> Res<BTreeMap<String, String>> {
    let dir = library::instance_dir(layout, slug)?;
    let e = env(layout, &dir)?;
    let ids: Vec<String> = ids.iter().filter(|i| valid_ingredient(i)).take(ICONS_PER_CALL).cloned().collect();
    let key = icon_key(&e);
    let (mut known, todo) = icons_known(&dir, &key, &ids);
    if !todo.is_empty() {
        let (pack, _) = load(&dir, &e)?;
        known.extend(icons_compute(&dir, &key, &pack, &todo));
        // идёт прогрев — запишет в конце; нет — сейчас
        let warm = lock(warming()).contains(&dir);
        icons_save(&dir, &key, !warm);
    }
    known.retain(|_, v| !v.is_empty());
    Ok(known)
}

/// После первого чтения сборки — посчитать иконки всех предметов в фоне, чтобы список и выбор предмета открывались
/// сразу. Один прогрев на сборку за раз; уже посчитанное не трогаем.
fn warm_icons(dir: PathBuf, e: Env, pack: Arc<Pack>) {
    if !lock(warming()).insert(dir.clone()) {
        return;
    }
    std::thread::spawn(move || {
        let key = icon_key(&e);
        let all: Vec<String> = pack.items.iter().take(20_000).cloned().collect();
        let (_, todo) = icons_known(&dir, &key, &all);
        for chunk in todo.chunks(300) {
            icons_compute(&dir, &key, &pack, chunk);
            icons_save(&dir, &key, false);
        }
        icons_save(&dir, &key, true);
        lock(warming()).remove(&dir);
    });
}

/// Русские названия для других модулей Студии (квесты: мобы, таблицы добычи, достижения, предметы, теги).
/// `kind`: item | entity | biome | dimension | loot | feature | tag | profession | structure | advancement.
pub fn names_for(layout: &Layout, slug: &str, kind: &str, ids: &[String]) -> Res<BTreeMap<String, String>> {
    let dir = library::instance_dir(layout, slug)?;
    let e = env(layout, &dir)?;
    let (pack, _) = load(&dir, &e)?;
    Ok(ids.iter().take(2000).map(|id| (id.clone(), names::display(&pack, kind, id))).collect())
}

/// Описание достижения (для квестов): (название, описание) из языка сборки.
pub fn advancement_text(layout: &Layout, slug: &str, id: &str) -> Res<(String, String)> {
    let dir = library::instance_dir(layout, slug)?;
    let e = env(layout, &dir)?;
    let (pack, _) = load(&dir, &e)?;
    Ok(names::advancement(&pack, id))
}

// ---------------------------------------------------------------------------------------------
// Черновик, план записи, применение и откат
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftReport {
    pub changes: Vec<write::Change>,
    pub conflicts: Vec<Conflict>,
    pub warnings: Vec<String>,
    /// Ошибка, из-за которой применить нельзя (понятным текстом)
    pub error: Option<String>,
    /// Ошибка про «куда записать» (нет миров, нет KubeJS или глобального загрузчика) — решает хозяин; гостю «Студии
    /// вдвоём» её не показываем
    pub error_where: bool,
    pub target: String,
    pub files: Vec<PlannedFile>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedFile {
    pub path: String,
    /// new | changed | removed
    pub status: String,
    pub bytes: usize,
    /// Начало текста — для предпросмотра
    pub preview: String,
}

struct Plan {
    target: String,
    files: BTreeMap<String, Vec<u8>>,
    remove: Vec<String>,
    warnings: Vec<String>,
}

fn resolve_target(spec: &Spec, e: &Env) -> Res<String> {
    let t = if spec.target.is_empty() || spec.target == "auto" { e.targets.recommended.clone() } else { spec.target.clone() };
    match t.as_str() {
        "kubejs" if e.targets.kubejs.is_none() => Err("KubeJS в сборке нет — выбери датапак.".into()),
        "global" if e.targets.global.is_none() => Err("Загрузчика глобальных датапаков в сборке нет — выбери «в мирах» или поставь Global Packs / Paxi / Open Loader.".into()),
        "worlds" | "global" | "kubejs" => Ok(t),
        _ => Err("Непонятно, куда записать.".into()),
    }
}

fn plan(dir: &Path, e: &Env, pack: &Pack, spec: &Spec) -> Res<Plan> {
    let target = resolve_target(spec, e)?;
    let fmt = pack.fmt.clone().unwrap_or_else(|| Fmt::of(&e.minecraft));
    let ctx = Ctx {
        pack,
        fmt: &fmt,
        loader: &e.loader,
        mode: if target == "kubejs" { Mode::Kubejs } else { Mode::Datapack },
        data_format: e.client_jar.as_deref().and_then(scan::client_data_format),
        kubejs_legacy: data::parse_ver(&e.minecraft) < (1, 19, 2),
        almost_unified: e.au.is_some(),
        has_create: e.create,
    };
    let out = write::build(spec, &ctx)?;
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let put_pack = |base: &str, files: &mut BTreeMap<String, Vec<u8>>| {
        for (p, b) in &out.datapack {
            files.insert(format!("{base}/{p}"), b.clone());
        }
    };
    // только характеристики (или пустой черновик) — ни датапака, ни скрипта: прежние уберёт журнал Студии
    let recipes = !spec.is_empty();
    match target.as_str() {
        _ if !recipes => {}
        "worlds" => {
            if e.targets.worlds.is_empty() && !spec.is_empty() {
                return Err("В сборке ещё нет миров. Создай мир (или выбери KubeJS / глобальный датапак) — датапак кладётся в папку мира.".into());
            }
            for w in &e.targets.worlds {
                put_pack(&format!("saves/{w}/datapacks/{PACK_DIR}"), &mut files);
            }
        }
        "global" => put_pack(&format!("{}/{PACK_DIR}", e.targets.global.as_ref().map(|g| g.folder.clone()).unwrap_or_default()), &mut files),
        _ => {
            for (p, b) in &out.datapack {
                if let Some(rest) = p.strip_prefix("data/") {
                    files.insert(format!("kubejs/data/{rest}"), b.clone());
                }
            }
            if let Some(s) = &out.script {
                files.insert(SCRIPT.into(), s.clone().into_bytes());
            }
        }
    }
    // Almost Unified: приоритеты модов и главные предметы
    if let (Some(au), true) = (&e.au, !out.au_overrides.is_empty() || !spec.au_priorities.is_empty()) {
        let path = dir.join(&au.file);
        let mut text = fs::read_to_string(&path).map_err(|e| format!("Не удалось прочитать настройки Almost Unified ({e})."))?;
        if !out.au_overrides.is_empty() {
            let mut merged: BTreeMap<String, String> = au.priority_overrides.clone();
            merged.extend(out.au_overrides.clone());
            text = write::set_top_key(&text, "priorityOverrides", &json!(merged)).ok_or("Настройки Almost Unified не читаются — правь их вручную.")?;
        }
        if !spec.au_priorities.is_empty() {
            if spec.au_priorities.iter().any(|m| !m.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')) {
                return Err("Непонятный id мода в порядке Almost Unified.".into());
            }
            text = write::set_top_key(&text, "modPriorities", &json!(spec.au_priorities)).ok_or("Настройки Almost Unified не читаются — правь их вручную.")?;
        }
        files.insert(au.file.clone(), text.into_bytes());
    }
    // «Характеристики»: патч агента VORDA Balance и сам агент (если его в mods нет или его поставила Студия)
    let old = ledger(dir);
    let mut warnings = out.warnings;
    if !spec.stats.is_empty() {
        let agent = balance::agent_for(&e.minecraft, &e.loader).ok_or_else(|| balance::unsupported(&e.minecraft, &e.loader))?;
        files.insert(balance::PATCH_FILE.into(), balance::patch_bytes(&e.minecraft, &e.loader, &spec.stats));
        let jar = format!("mods/{}", agent.file);
        if balance::agent_in(dir).is_none() || old.files.contains(&jar) {
            files.insert(jar, agent.bytes.to_vec());
            warnings.push(format!("В mods добавится служебный мод VORDA Balance ({} КБ): он ставит правки характеристик. Нужен и на сервере сборки — входит в экспорт.", agent.bytes.len() / 1024));
        }
    }
    let remove: Vec<String> = old.files.iter().filter(|f| !files.contains_key(*f) && Some(f.as_str()) != e.au.as_ref().map(|a| a.file.as_str())).cloned().collect();
    Ok(Plan { target, files, remove, warnings })
}

fn file_status(dir: &Path, p: &str, bytes: &[u8]) -> &'static str {
    match fs::read(dir.join(p)) {
        Ok(old) if old == bytes => "same",
        Ok(_) => "changed",
        Err(_) => "new",
    }
}

/// Сохранить черновик и посчитать «было → стало», конфликты с ним и что запишется. На диск сборки не пишет (кроме черновика в .vorda).
pub fn save_draft(layout: &Layout, slug: &str, spec: Spec) -> Res<DraftReport> {
    let dir = library::instance_dir(layout, slug)?;
    let e = env(layout, &dir)?;
    spec.check()?;
    let (pack, _) = load(&dir, &e)?;
    util::write_json(&dir.join(DRAFT), &spec)?;
    // те же конфликты, что покажет обзор с этим черновиком (считаются один раз)
    let conflicts = analysis(&dir, &pack, &spec, &e).0.iter().filter(|c| c.recipes.iter().any(|r| r.starts_with("vorda_studio:"))).cloned().collect();
    let mut changes = write::preview(&pack, &spec);
    changes.extend(stat_changes(&dir, &pack, &spec.stats));
    let (error, warnings, files, target) = match plan(&dir, &e, &pack, &spec) {
        Ok(p) => {
            let mut files: Vec<PlannedFile> = p
                .files
                .iter()
                .map(|(path, b)| PlannedFile { path: path.clone(), status: file_status(&dir, path, b).into(), bytes: b.len(), preview: String::from_utf8_lossy(&b[..b.len().min(1200)]).into_owned() })
                .filter(|f| f.status != "same")
                .collect();
            files.extend(p.remove.iter().map(|path| PlannedFile { path: path.clone(), status: "removed".into(), bytes: 0, preview: String::new() }));
            (None, p.warnings, files, p.target)
        }
        Err(err) => (Some(err), Vec::new(), Vec::new(), resolve_target(&spec, &e).unwrap_or_default()),
    };
    let error_where = error.is_some() && resolve_target(&spec, &e).map_or(true, |t| t == "worlds" && e.targets.worlds.is_empty() && !spec.is_empty());
    Ok(DraftReport { changes, conflicts, warnings, error, error_where, target, files })
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct UndoEntry {
    path: String,
    existed: bool,
    /// Файл копии в папке отката
    copy: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct UndoState {
    at: String,
    snapshot_id: String,
    entries: Vec<UndoEntry>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyReport {
    pub target: String,
    pub written: Vec<String>,
    pub removed: Vec<String>,
    pub snapshot_id: String,
    pub warnings: Vec<String>,
}

fn safe_path(dir: &Path, rel: &str) -> Res<PathBuf> {
    let r = util::safe_relative(rel).ok_or_else(|| format!("Недопустимый путь: {rel}"))?;
    let p = dir.join(r);
    // ни одного звена-ссылки по дороге: пишем только внутри папки сборки
    let mut cur = dir.to_path_buf();
    for part in Path::new(rel).components() {
        cur.push(part);
        if let Ok(m) = fs::symlink_metadata(&cur) {
            if util::is_link(&m) {
                return Err(format!("{rel}: путь ведёт по ссылке — не трогаю."));
            }
        }
    }
    Ok(p)
}

/// Применить: снимок «Машины времени», копии перезаписываемого, запись файлов, журнал Студии.
pub fn apply(layout: &Layout, slug: &str, spec: Spec, cancel: &Cancel) -> Res<ApplyReport> {
    let dir = library::instance_dir(layout, slug)?;
    let e = env(layout, &dir)?;
    spec.check()?;
    let (pack, _) = load(&dir, &e)?;
    let p = plan(&dir, &e, &pack, &spec)?;
    let snapshot_id = packtools::begin(&dir, "studio-recipes", "Студия: рецепты и баланс — до изменений", cancel)?;
    // точная копия всего, что тронем (миры в снимок сборки не входят — их датапак сохраняем здесь)
    let undo_dir = dir.join(UNDO_DIR);
    let _ = util::remove_dir_all_retry(&undo_dir);
    fs::create_dir_all(undo_dir.join("files")).map_err(|e| format!("Не удалось подготовить откат ({e})."))?;
    let mut touched: Vec<String> = p.files.keys().cloned().chain(p.remove.iter().cloned()).collect();
    touched.push(LEDGER.into());
    touched.sort();
    touched.dedup();
    let mut state = UndoState { at: util::iso_now(), snapshot_id: snapshot_id.clone(), entries: Vec::new() };
    for (i, rel) in touched.iter().enumerate() {
        let path = safe_path(&dir, rel)?;
        let existed = util::real_file(&path);
        let copy = format!("{i}.bin");
        if existed {
            fs::copy(&path, undo_dir.join("files").join(&copy)).map_err(|e| format!("Не удалось сохранить копию {rel} ({e})."))?;
        }
        state.entries.push(UndoEntry { path: rel.clone(), existed, copy });
    }
    util::write_json(&undo_dir.join("undo.json"), &state)?;
    let mut written = Vec::new();
    for (rel, bytes) in &p.files {
        cancel.check()?;
        let path = safe_path(&dir, rel)?;
        if fs::read(&path).is_ok_and(|old| &old == bytes) {
            continue;
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Не удалось создать папку для {rel} ({e})."))?;
        }
        util::atomic_write(&path, bytes)?;
        written.push(rel.clone());
    }
    for rel in &p.remove {
        let path = safe_path(&dir, rel)?;
        if util::real_file(&path) {
            fs::remove_file(&path).map_err(|e| format!("Не удалось убрать {rel} ({e}). Закрой игру."))?;
        }
        prune_empty(&dir, &path);
    }
    let new_ledger = Ledger {
        schema: 1,
        spec: spec.clone(),
        target: p.target.clone(),
        files: p.files.keys().filter(|f| Some(f.as_str()) != e.au.as_ref().map(|a| a.file.as_str())).cloned().collect(),
        at: util::iso_now(),
    };
    util::write_json(&dir.join(LEDGER), &new_ledger)?;
    let _ = fs::remove_file(dir.join(DRAFT));
    packtools::finish(&dir, "studio-recipes");
    Ok(ApplyReport { target: p.target, written, removed: p.remove, snapshot_id, warnings: p.warnings })
}

/// Пустые папки своего датапака после удаления файлов — убрать (до папки сборки).
fn prune_empty(dir: &Path, file: &Path) {
    let mut cur = file.parent().map(Path::to_path_buf);
    while let Some(d) = cur {
        if d == dir || !d.starts_with(dir) || fs::remove_dir(&d).is_err() {
            break;
        }
        cur = d.parent().map(Path::to_path_buf);
    }
}

/// Откат последнего применения: каждый файл — как был (или удалить, если его не было).
pub fn undo(layout: &Layout, slug: &str) -> Res<Vec<String>> {
    let dir = library::instance_dir(layout, slug)?;
    let undo_dir = dir.join(UNDO_DIR);
    let state: UndoState = util::read_json(&undo_dir.join("undo.json"), 4 << 20)?.ok_or("Откатывать нечего: Студия ещё ничего не меняла.")?;
    let mut restored = Vec::new();
    for en in &state.entries {
        let path = safe_path(&dir, &en.path)?;
        if en.existed {
            let copy = undo_dir.join("files").join(&en.copy);
            let bytes = fs::read(&copy).map_err(|e| format!("Копия {} потерялась ({e}). Восстанови снимок «Машины времени».", en.path))?;
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            util::atomic_write(&path, &bytes)?;
        } else if util::real_file(&path) {
            fs::remove_file(&path).map_err(|e| format!("Не удалось убрать {} ({e}). Закрой игру.", en.path))?;
            prune_empty(&dir, &path);
        }
        restored.push(en.path.clone());
    }
    let _ = util::remove_dir_all_retry(&undo_dir);
    let _ = fs::remove_file(dir.join(DRAFT));
    Ok(restored)
}

// ---------------------------------------------------------------------------------------------
// Команды
// ---------------------------------------------------------------------------------------------

fn not_running(core: &Core, slug: &str) -> Res<()> {
    if core.game.running_slug().as_deref() == Some(slug) {
        return Err("Сначала закрой игру с этой сборкой.".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn studio_recipes_overview(core: CoreState<'_>, slug: String) -> Res<Overview> {
    let core = core.inner().clone();
    crate::blocking(move || overview(&core.layout()?, &slug)).await
}

#[tauri::command]
pub async fn studio_recipes_query(core: CoreState<'_>, slug: String, query: Query) -> Res<Page> {
    let core = core.inner().clone();
    crate::blocking(move || query_with(&core.layout()?, &slug, &query, true)).await
}

#[tauri::command]
pub async fn studio_recipes_icons(core: CoreState<'_>, slug: String, ids: Vec<String>) -> Res<BTreeMap<String, String>> {
    let core = core.inner().clone();
    crate::blocking(move || icons(&core.layout()?, &slug, &ids)).await
}

#[tauri::command]
pub async fn studio_recipes_draft(core: CoreState<'_>, slug: String, spec: Spec) -> Res<DraftReport> {
    let core = core.inner().clone();
    crate::blocking(move || save_draft(&core.layout()?, &slug, spec)).await
}

#[tauri::command]
pub async fn studio_recipes_apply(core: CoreState<'_>, slug: String, spec: Spec) -> Res<ApplyReport> {
    let core = core.inner().clone();
    not_running(&core, &slug)?;
    crate::blocking(move || apply(&core.layout()?, &slug, spec, &Cancel::new())).await
}

#[tauri::command]
pub async fn studio_recipes_undo(core: CoreState<'_>, slug: String) -> Res<Vec<String>> {
    let core = core.inner().clone();
    not_running(&core, &slug)?;
    crate::blocking(move || undo(&core.layout()?, &slug)).await
}

#[cfg(test)]
mod integration {
    //! Запись в настоящую папку сборки: план, применение, откат, пути только внутри сборки.
    use super::*;

    fn fake_pack(dir: &Path, with_kubejs: bool) -> Env {
        fs::create_dir_all(dir.join("saves/Мир 1")).unwrap();
        fs::write(dir.join("saves/Мир 1/level.dat"), b"x").unwrap();
        fs::create_dir_all(dir.join("config/almostunified")).unwrap();
        fs::write(dir.join("config/almostunified/unify.json"), "{\n  \"modPriorities\": [\"minecraft\", \"thermal\"],\n  \"priorityOverrides\": {}\n}\n").unwrap();
        Env {
            minecraft: "1.20.1".into(),
            loader: "forge".into(),
            mods: Vec::new(),
            targets: Targets {
                worlds: vec!["Мир 1".into()],
                global: None,
                kubejs: with_kubejs.then(|| "KubeJS".into()),
                recommended: if with_kubejs { "kubejs".into() } else { "worlds".into() },
            },
            au: None,
            create: false,
            client_jar: None,
            game: dir.join("game"),
        }
    }

    fn spec() -> Spec {
        Spec {
            recipes: vec![NewRecipe {
                name: "flesh".into(),
                kind: "smelting".into(),
                ingredients: vec!["minecraft:rotten_flesh".into()],
                result: "minecraft:leather".into(),
                count: 1,
                ..NewRecipe::default()
            }],
            removed: vec!["thermal:tools/copper_pickaxe".into()],
            ..Spec::default()
        }
    }

    #[test]
    fn plan_places_files_by_target() {
        let t = tempfile::tempdir().unwrap();
        let e = fake_pack(t.path(), false);
        let pack = Pack::default();
        let p = plan(t.path(), &e, &pack, &spec()).unwrap();
        assert_eq!(p.target, "worlds");
        assert!(p.files.contains_key("saves/Мир 1/datapacks/vorda_studio/data/vorda_studio/recipes/flesh.json"));
        assert!(p.files.contains_key("saves/Мир 1/datapacks/vorda_studio/pack.mcmeta"));
        let e2 = fake_pack(t.path(), true);
        let p2 = plan(t.path(), &e2, &pack, &spec()).unwrap();
        assert_eq!(p2.target, "kubejs");
        assert!(p2.files.contains_key(SCRIPT));
        assert!(p2.files.keys().all(|k| !k.starts_with("saves/")));
        // глобально без загрузчика — понятная ошибка
        assert!(plan(t.path(), &e, &pack, &Spec { target: "global".into(), ..spec() }).is_err());
        // Almost Unified: порядок модов меняется в его файле, остальное как было
        let mut e3 = fake_pack(t.path(), false);
        e3.au = au_info(t.path());
        assert_eq!(e3.au.as_ref().unwrap().file, "config/almostunified/unify.json");
        let p3 = plan(t.path(), &e3, &pack, &Spec { au_priorities: vec!["thermal".into(), "minecraft".into()], ..spec() }).unwrap();
        let au: Value = serde_json::from_slice(&p3.files["config/almostunified/unify.json"]).unwrap();
        assert_eq!(au["modPriorities"], json!(["thermal", "minecraft"]));
    }

    #[test]
    fn apply_then_undo_restores_every_file() {
        let t = tempfile::tempdir().unwrap();
        let layout = Layout::new(t.path());
        let dir = layout.instances().join("test-pack");
        fs::create_dir_all(dir.join("mods")).unwrap();
        fs::write(dir.join(library::MANIFEST), r#"{"name":"Тест","minecraft":"1.20.1","loader":"forge-47.3.0"}"#).unwrap();
        fake_pack(&dir, false);
        let report = apply(&layout, "test-pack", spec(), &Cancel::new()).unwrap();
        assert_eq!(report.target, "worlds");
        let recipe = dir.join("saves/Мир 1/datapacks/vorda_studio/data/vorda_studio/recipes/flesh.json");
        assert!(recipe.is_file());
        assert!(dir.join("saves/Мир 1/datapacks/vorda_studio/data/thermal/recipes/tools/copper_pickaxe.json").is_file());
        assert!(!report.snapshot_id.is_empty(), "снимок «Машины времени»");
        assert_eq!(ledger(&dir).files.len(), 3);
        // второе применение без удаления — файл удаления уходит
        let mut s2 = spec();
        s2.removed.clear();
        let r2 = apply(&layout, "test-pack", s2, &Cancel::new()).unwrap();
        assert_eq!(r2.removed, vec!["saves/Мир 1/datapacks/vorda_studio/data/thermal/recipes/tools/copper_pickaxe.json".to_string()]);
        assert!(!dir.join("saves/Мир 1/datapacks/vorda_studio/data/thermal").exists(), "пустые папки убраны");
        // откат последнего — файл удаления вернулся
        undo(&layout, "test-pack").unwrap();
        assert!(dir.join("saves/Мир 1/datapacks/vorda_studio/data/thermal/recipes/tools/copper_pickaxe.json").is_file());
        assert_eq!(ledger(&dir).spec.removed.len(), 1);
        assert!(undo(&layout, "test-pack").is_err(), "второй откат — нечего");
    }

    /// Все файлы сборки (кроме служебной .vorda) → содержимое: откат должен вернуть их побайтно.
    fn tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
        fn go(root: &Path, cur: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
            for e in fs::read_dir(cur).unwrap().flatten() {
                let p = e.path();
                let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                if rel == ".vorda" {
                    continue;
                }
                if p.is_dir() {
                    go(root, &p, out);
                } else {
                    out.insert(rel, fs::read(&p).unwrap());
                }
            }
        }
        let mut out = BTreeMap::new();
        go(dir, dir, &mut out);
        out
    }

    fn sword_edit(to: f64) -> StatEdit {
        StatEdit { kind: "item".into(), id: "minecraft:diamond_sword".into(), param: "attr:minecraft:generic.attack_damage@mainhand".into(), from: Some(6.0), to }
    }

    #[test]
    fn stats_apply_writes_patch_and_agent_and_undo_is_bytewise() {
        let t = tempfile::tempdir().unwrap();
        let layout = Layout::new(t.path());
        let dir = layout.instances().join("stat-pack");
        fs::create_dir_all(dir.join("mods")).unwrap();
        fs::write(dir.join("mods/other.jar"), b"PK-other").unwrap();
        fs::create_dir_all(dir.join("config")).unwrap();
        fs::write(dir.join("config/mod.toml"), "damage = 5\n").unwrap();
        fs::write(dir.join(library::MANIFEST), r#"{"name":"Тест","minecraft":"1.20.1","loader":"fabric-0.16.10"}"#).unwrap();
        fake_pack(&dir, false);
        let before = tree(&dir);
        let agent = balance::agent_for("1.20.1", "fabric").unwrap();
        let jar = format!("mods/{}", agent.file);

        let spec = Spec { stats: vec![sword_edit(8.0)], ..Spec::default() };
        let p = plan(&dir, &env(&layout, &dir).unwrap(), &Pack::default(), &spec).unwrap();
        assert!(p.warnings.iter().any(|w| w.contains("VORDA Balance")));
        let r = apply(&layout, "stat-pack", spec, &Cancel::new()).unwrap();
        assert!(r.written.contains(&balance::PATCH_FILE.to_string()) && r.written.contains(&jar), "{:?}", r.written);
        assert_eq!(fs::read(dir.join(&jar)).unwrap(), agent.bytes);
        let patch: Value = serde_json::from_slice(&fs::read(dir.join(balance::PATCH_FILE)).unwrap()).unwrap();
        assert_eq!(patch["entries"][0]["to"], 8.0);
        assert_eq!(patch["entries"][0]["from"], 6.0);

        // вторая правка того же предмета: агент остаётся (его ставила Студия), патч новый
        let r2 = apply(&layout, "stat-pack", Spec { stats: vec![sword_edit(10.0)], ..Spec::default() }, &Cancel::new()).unwrap();
        assert!(r2.removed.is_empty(), "{:?}", r2.removed);
        assert!(dir.join(&jar).is_file());
        // убрать все правки — уходят и патч, и агент
        let r3 = apply(&layout, "stat-pack", Spec::default(), &Cancel::new()).unwrap();
        assert!(r3.removed.contains(&jar) && r3.removed.contains(&balance::PATCH_FILE.to_string()), "{:?}", r3.removed);
        undo(&layout, "stat-pack").unwrap();
        assert!(dir.join(&jar).is_file(), "откат последнего: правка 10 снова на месте");

        // с чистого листа: применить и откатить — сборка побайтно как была
        let t2 = tempfile::tempdir().unwrap();
        let layout2 = Layout::new(t2.path());
        let d2 = layout2.instances().join("p");
        fs::create_dir_all(d2.join("mods")).unwrap();
        for (rel, b) in &before {
            let p = d2.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, b).unwrap();
        }
        apply(&layout2, "p", Spec { stats: vec![sword_edit(8.0)], ..Spec::default() }, &Cancel::new()).unwrap();
        assert_ne!(tree(&d2), before);
        undo(&layout2, "p").unwrap();
        assert_eq!(tree(&d2), before, "откат возвращает каждый файл побайтно, лишнего не остаётся");
    }

    #[test]
    fn stats_on_unsupported_version_say_so() {
        let t = tempfile::tempdir().unwrap();
        let layout = Layout::new(t.path());
        let dir = layout.instances().join("forge-pack");
        fs::create_dir_all(dir.join("mods")).unwrap();
        fs::write(dir.join(library::MANIFEST), r#"{"name":"Тест","minecraft":"1.19.2","loader":"forge-43.3.0"}"#).unwrap();
        fake_pack(&dir, false);
        let err = apply(&layout, "forge-pack", Spec { stats: vec![sword_edit(8.0)], ..Spec::default() }, &Cancel::new()).unwrap_err();
        assert!(err.contains("1.19.2"), "{err}");
        assert!(!dir.join(balance::PATCH_FILE).exists());
    }

    /// Сквозной прогон на настоящей сборке (вручную, ≈1–2 мин):
    /// `VORDA_STATS_E2E=C:/Users/Player/vorda-packtest/data VORDA_STATS_E2E_SLUG=melnitsa cargo test --lib real_snapshot -- --ignored --nocapture`.
    /// Папка профиля только читается: сборка копируется во временную (моды — жёсткие ссылки), игра и Java — через
    /// соединения каталогов.
    #[test]
    #[ignore]
    fn real_snapshot_patch_verify_undo() {
        let Ok(data) = std::env::var("VORDA_STATS_E2E") else { return };
        let slug = std::env::var("VORDA_STATS_E2E_SLUG").unwrap_or_else(|_| "melnitsa".into());
        let src = Path::new(&data).join("instances").join(&slug);
        let t = tempfile::tempdir().unwrap();
        let layout = Layout::new(t.path());
        for d in ["minecraft", "java"] {
            let ok = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(t.path().join(d).to_string_lossy().replace('/', "\\")).arg(Path::new(&data).join(d).to_string_lossy().replace('/', "\\")).output().unwrap().status.success();
            assert!(ok, "соединение {d}");
        }
        let dir = layout.instances().join(&slug);
        fs::create_dir_all(dir.join("mods")).unwrap();
        fs::create_dir_all(dir.join(".vorda")).unwrap();
        fs::copy(src.join(library::MANIFEST), dir.join(library::MANIFEST)).unwrap();
        fs::copy(src.join(".vorda/runtime.json"), dir.join(".vorda/runtime.json")).unwrap();
        for e in fs::read_dir(src.join("mods")).unwrap().flatten() {
            if e.path().is_file() {
                fs::hard_link(e.path(), dir.join("mods").join(e.file_name())).unwrap();
            }
        }
        balance::copy_tree_pub(&src.join("config"), &dir.join("config")).unwrap();
        let e = env(&layout, &dir).unwrap();
        let agent = balance::agent_for(&e.minecraft, &e.loader).unwrap();
        let before = tree(&dir);
        let v = |id: &str, k: &str| balance::load(&dir).unwrap().items[id].stats.iter().find(|(x, _)| x == k).map(|x| x.1);

        let t0 = Instant::now();
        balance::run(&layout, &dir, &agent, &e.minecraft, &e.loader).unwrap();
        println!("снимок 1: {} мс", t0.elapsed().as_millis());
        assert_eq!(v("minecraft:diamond_sword", "damage"), Some(7.0));
        assert_eq!(v("minecraft:diamond_sword", "durability"), Some(1561.0));
        let s1 = balance::load(&dir).unwrap();
        let ed = &s1.items["minecraft:diamond_sword"].edit;
        let from = ed["damage"]["from"].as_f64().unwrap();
        let base = ed["damage"]["base"].as_f64().unwrap();

        let spec = Spec {
            stats: vec![
                StatEdit { kind: "item".into(), id: "minecraft:diamond_sword".into(), param: ed["damage"]["param"].as_str().unwrap().into(), from: Some(from), to: 10.0 - base },
                StatEdit { kind: "item".into(), id: "minecraft:diamond_sword".into(), param: "max_damage".into(), from: Some(1561.0), to: 2000.0 },
            ],
            ..Spec::default()
        };
        let r = apply(&layout, &slug, spec, &Cancel::new()).unwrap();
        println!("применено: {:?}, снимок «Машины времени» {}", r.written, r.snapshot_id);
        let t1 = Instant::now();
        balance::run(&layout, &dir, &agent, &e.minecraft, &e.loader).unwrap();
        println!("снимок 2 (проверка): {} мс", t1.elapsed().as_millis());
        let s2 = balance::load(&dir).unwrap();
        assert!(s2.patches.iter().all(|p| p["state"] == "applied"), "{:?}", s2.patches);
        assert_eq!(v("minecraft:diamond_sword", "damage"), Some(10.0), "игра читает новый урон");
        assert_eq!(v("minecraft:diamond_sword", "durability"), Some(2000.0));
        assert_eq!(s2.items["minecraft:diamond_sword"].was.get("damage"), Some(&7.0));

        undo(&layout, &slug).unwrap();
        assert_eq!(tree(&dir), before, "откат — побайтно");
        balance::run(&layout, &dir, &agent, &e.minecraft, &e.loader).unwrap();
        assert_eq!(v("minecraft:diamond_sword", "damage"), Some(7.0), "после отката игра снова видит 7");
        println!("готово за {} с", t0.elapsed().as_secs());
    }

    /// Сборка с модами-JAR: в каждом рецепт и тег, у первого — перевод.
    fn pack_with_jars(n: usize) -> (tempfile::TempDir, PathBuf, Env) {
        use std::io::Write;
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("instances/p");
        fs::create_dir_all(dir.join("mods")).unwrap();
        let mut e = fake_pack(&dir, false);
        for i in 0..n {
            let jar = dir.join(format!("mods/m{i:02}.jar"));
            let mut z = zip::ZipWriter::new(fs::File::create(&jar).unwrap());
            let opt = zip::write::SimpleFileOptions::default();
            z.start_file(format!("data/m{i}/recipes/thing.json"), opt).unwrap();
            z.write_all(format!(r#"{{"type":"minecraft:crafting_shapeless","ingredients":[{{"item":"minecraft:stick"}}],"result":{{"item":"m{i}:thing"}}}}"#).as_bytes()).unwrap();
            z.start_file(format!("data/m{i}/tags/items/things.json"), opt).unwrap();
            z.write_all(format!(r#"{{"values":["m{i}:thing"]}}"#).as_bytes()).unwrap();
            z.start_file(format!("assets/m{i}/models/item/thing.json"), opt).unwrap();
            z.write_all(b"{}").unwrap();
            z.start_file(format!("assets/m{i}/lang/ru_ru.json"), opt).unwrap();
            z.write_all(format!(r#"{{"item.m{i}.thing":"Штука {i}"}}"#).as_bytes()).unwrap();
            z.finish().unwrap();
            e.mods.push((format!("m{i}"), format!("Мод {i}"), jar));
        }
        (t, dir, e)
    }

    fn job() -> Job {
        Job { key: "k".into(), stop: AtomicBool::new(false), seen: Mutex::new(Instant::now()), waiters: AtomicUsize::new(0), st: Mutex::default(), cv: Condvar::new() }
    }

    #[test]
    fn parallel_read_with_disk_cache_matches_and_shows_progress() {
        let (_t, dir, e) = pack_with_jars(12);
        SNAPSHOT_MS.store(0, Ordering::Relaxed);
        let j = job();
        let (p, info) = read_pack(&dir, &e, &j).unwrap();
        SNAPSHOT_MS.store(1500, Ordering::Relaxed);
        assert_eq!((info.roots, info.cached), (12, 0), "первое чтение — без кэша");
        assert_eq!(p.recipes.len(), 12);
        assert_eq!(p.name("m3:thing"), "Штука 3");
        assert!(p.items.contains("m11:thing"));
        let st = lock(&j.st);
        assert_eq!((st.progress.done, st.progress.total), (12, 12));
        assert!(st.progress.partial, "по ходу был частичный список");
        drop(st);
        // второе открытие — все JAR из кэша на диске, данные те же
        assert_eq!(fs::read_dir(dir.join(jarcache::DIR)).unwrap().count(), 12);
        let (p2, info2) = read_pack(&dir, &e, &job()).unwrap();
        assert_eq!(info2.cached, 12);
        assert_eq!(p2.recipes.iter().map(|r| &r.id).collect::<Vec<_>>(), p.recipes.iter().map(|r| &r.id).collect::<Vec<_>>());
        assert_eq!(p2.tags, p.tags);
        assert_eq!(p2.russian, p.russian);
        // поменялся один мод — перечитан только он; удалённый мод — файл кэша убран
        let mut e2 = e.clone();
        let gone = e2.mods.pop().unwrap();
        fs::remove_file(&gone.2).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        fs::write(&e2.mods[0].2, fs::read(&e2.mods[1].2).unwrap()).unwrap();
        let (_, info3) = read_pack(&dir, &e2, &job()).unwrap();
        assert_eq!((info3.roots, info3.cached), (11, 10));
        assert_eq!(fs::read_dir(dir.join(jarcache::DIR)).unwrap().count(), 11);
    }

    #[test]
    fn stopped_or_abandoned_read_ends() {
        let (_t, dir, e) = pack_with_jars(3);
        let j = job();
        j.stop.store(true, Ordering::Relaxed);
        assert_eq!(read_pack(&dir, &e, &j).err().as_deref(), Some(STOPPED));
        // панель давно не спрашивала и никто не ждёт — бросаем; ждут (иконки, квесты) — читаем дальше
        let j = job();
        *lock(&j.seen) = Instant::now() - STALE - Duration::from_secs(1);
        assert!(j.stale());
        j.waiters.store(1, Ordering::SeqCst);
        assert!(!j.stale());
    }

    #[test]
    fn overview_does_not_wait_and_load_does() {
        let (t, dir, _) = pack_with_jars(4);
        fs::write(dir.join(library::MANIFEST), r#"{"name":"Тест","minecraft":"1.20.1","loader":"forge-47.3.0"}"#).unwrap();
        let layout = Layout::new(t.path());
        // обзор отвечает сразу: либо уже готово, либо ход чтения; потом — готово
        let mut ready = false;
        for _ in 0..200 {
            let o = overview(&layout, "p").unwrap();
            if o.loading.is_none() {
                assert_eq!(o.read.roots, 4);
                ready = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(ready);
        let e = env(&layout, &dir).unwrap();
        assert_eq!(load(&dir, &e).unwrap().0.recipes.len(), 4);
        // остановка без чтения — ничего не ломает
        assert_eq!(query_with(&layout, "p", &serde_json::from_value(json!({"what": "stop"})).unwrap(), true).unwrap().total, 0);
        // для квестов запрос ждёт чтения и отдаёт всё
        assert_eq!(query(&layout, "p", &serde_json::from_value(json!({"what": "recipes"})).unwrap()).unwrap().total, 4);
    }

    /// Порог скорости: 120 модов по ~250 файлов данных; повторное открытие (кэш на диске) — меньше секунды.
    #[test]
    fn big_pack_reopens_under_a_second() {
        use std::io::Write;
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("instances/big");
        fs::create_dir_all(dir.join("mods")).unwrap();
        let mut e = fake_pack(&dir, false);
        for i in 0..120 {
            let jar = dir.join(format!("mods/mod{i:03}.jar"));
            let mut z = zip::ZipWriter::new(std::io::BufWriter::new(fs::File::create(&jar).unwrap()));
            let opt = zip::write::SimpleFileOptions::default();
            for k in 0..120 {
                z.start_file(format!("data/mod{i}/recipes/r{k}.json"), opt).unwrap();
                z.write_all(format!(r#"{{"type":"minecraft:crafting_shaped","pattern":["AA","B "],"key":{{"A":{{"item":"mod{i}:a{k}"}},"B":{{"tag":"c:rods"}}}},"result":{{"item":"mod{i}:item{k}","count":2}}}}"#).as_bytes()).unwrap();
                z.start_file(format!("data/mod{i}/loot_tables/blocks/b{k}.json"), opt).unwrap();
                z.write_all(format!(r#"{{"type":"minecraft:block","pools":[{{"rolls":1,"entries":[{{"type":"minecraft:item","name":"mod{i}:item{k}"}}]}}]}}"#).as_bytes()).unwrap();
                z.start_file(format!("assets/mod{i}/models/item/item{k}.json"), opt).unwrap();
                z.write_all(b"{}").unwrap();
                z.start_file(format!("assets/mod{i}/textures/item/item{k}.png"), opt).unwrap();
                z.write_all(&[0u8; 300]).unwrap();
            }
            for k in 0..10 {
                z.start_file(format!("data/c/tags/items/t{k}.json"), opt).unwrap();
                z.write_all(format!(r#"{{"values":["mod{i}:item{k}"]}}"#).as_bytes()).unwrap();
            }
            z.finish().unwrap();
            e.mods.push((format!("mod{i}"), format!("Мод {i}"), jar));
        }
        let started = Instant::now();
        let (p, cold) = read_pack(&dir, &e, &job()).unwrap();
        let cold_wall = started.elapsed();
        assert_eq!(p.recipes.len(), 120 * 120);
        let started = Instant::now();
        let (p2, warm) = read_pack(&dir, &e, &job()).unwrap();
        let warm_wall = started.elapsed();
        assert_eq!(p2.recipes.len(), p.recipes.len());
        assert_eq!(warm.cached, 120);
        eprintln!("СКОРОСТЬ: первое чтение {cold_wall:?} ({cold:?}), повторное {warm_wall:?} ({warm:?})");
        assert!(warm_wall < Duration::from_secs(1), "повторное открытие 120 модов: {warm_wall:?}");
    }

    /// Открытие «Рецептов», как его видит интерфейс: опрос обзора раз в 150 мс до конца чтения и анализа.
    /// Возвращает строку отчёта: первый ответ, первые данные (частичный список), сборка, готово, конфликты.
    fn open_like_ui(layout: &Layout, label: &str) -> (Overview, String) {
        let ms = |t: Instant| t.elapsed().as_millis();
        let t0 = Instant::now();
        let (mut first, mut partial, mut build, mut ready, mut slowest, mut polls) = (None, None, None, None, 0, 0);
        loop {
            let tp = Instant::now();
            let o = overview(layout, "p").unwrap();
            slowest = slowest.max(ms(tp));
            polls += 1;
            first.get_or_insert(ms(t0));
            match &o.loading {
                Some(p) => {
                    if p.partial && partial.is_none() {
                        let tq = Instant::now();
                        let page = query_with(layout, "p", &serde_json::from_value(json!({"what": "recipes", "limit": 60})).unwrap(), true).unwrap();
                        partial = Some(format!("{} мс ({} рецептов, вкладка {} мс)", ms(t0), page.total, ms(tq)));
                    }
                    if p.stage == "build" && build.is_none() {
                        build = Some(ms(t0));
                    }
                }
                None => {
                    ready.get_or_insert(ms(t0));
                    if !o.analyzing {
                        let line = format!(
                            "{label}: первый ответ {} мс · первые данные {} · сборка данных с {} мс · рецепты готовы {} мс · конфликты {} мс · самый долгий опрос {slowest} мс из {polls} · чтение {:?}",
                            first.unwrap_or(0),
                            partial.unwrap_or_else(|| "сразу полные".into()),
                            build.map_or("—".into(), |b| b.to_string()),
                            ready.unwrap_or(0),
                            ms(t0),
                            o.read
                        );
                        return (o, line);
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(150));
        }
    }

    /// Замер по этапам на настоящих модах (вручную, в общий прогон не входит):
    /// `VORDA_RECIPES_BENCH=<папка с JAR>;<ещё папка>`, `VORDA_RECIPES_BENCH_GAME=<папка minecraft лаунчера>` (клиент
    /// игры и русский язык), `VORDA_RECIPES_BENCH_N=300` (модов не хватает — повторяются под другими именами), затем
    /// `cargo test --lib studio_recipes::integration::bench_real_mods -- --ignored --nocapture`.
    /// JAR не копируются: жёсткие ссылки во временной папке (их только читают).
    #[test]
    #[ignore]
    fn bench_real_mods() {
        let ms = |t: Instant| t.elapsed().as_millis();
        let src = std::env::var("VORDA_RECIPES_BENCH").expect("VORDA_RECIPES_BENCH — папки с модами через ;");
        let n: usize = std::env::var("VORDA_RECIPES_BENCH_N").ok().and_then(|v| v.parse().ok()).unwrap_or(300);
        let mut jars: Vec<PathBuf> = src
            .split(';')
            .filter(|s| !s.is_empty())
            .flat_map(|d| fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "jar"))
            .collect();
        jars.sort();
        assert!(!jars.is_empty(), "в папках нет JAR");
        let t = tempfile::tempdir().unwrap();
        let mut layout = Layout::new(t.path());
        if let Ok(g) = std::env::var("VORDA_RECIPES_BENCH_GAME") {
            layout.minecraft = PathBuf::from(g);
        }
        let dir = t.path().join("instances/p");
        fs::create_dir_all(dir.join("mods")).unwrap();
        fs::write(dir.join(library::MANIFEST), r#"{"name":"Замер","minecraft":"1.20.1","loader":"forge-47.3.0"}"#).unwrap();
        let mut bytes = 0;
        for i in 0..n.max(1) {
            let j = &jars[i % jars.len()];
            let to = dir.join("mods").join(format!("{:02}-{}", i / jars.len(), j.file_name().unwrap().to_string_lossy()));
            if fs::hard_link(j, &to).is_err() {
                fs::copy(j, &to).unwrap();
            }
            bytes += fs::metadata(&to).map(|m| m.len()).unwrap_or(0);
        }
        let mut rep = vec![format!("сборка: {n} модов ({} разных JAR, {} МБ)", jars.len(), bytes >> 20)];

        let t0 = Instant::now();
        let e = env_read(&layout, &dir).unwrap();
        rep.push(format!("список модов впервые (без content-cache.json, разбор каждого JAR): {} мс, модов {}", ms(t0), e.mods.len()));
        let t0 = Instant::now();
        env_read(&layout, &dir).unwrap();
        rep.push(format!("список модов из content-cache.json — раньше так на КАЖДЫЙ опрос, вкладку и пачку иконок: {} мс", ms(t0)));
        let t0 = Instant::now();
        for _ in 0..100 {
            env(&layout, &dir).unwrap();
        }
        rep.push(format!("список модов из памяти (теперь): {} мкс на вызов", t0.elapsed().as_micros() / 100));
        let t0 = Instant::now();
        let ru = vanilla_russian(&e);
        rep.push(format!("русский язык ванили: {} мс ({})", ms(t0), if ru.is_some() { "есть" } else { "нет" }));

        let (o, line) = open_like_ui(&layout, "первое открытие (без кэша)");
        rep.push(line);
        rep.push(format!("данные: {:?}", o.counts));
        let (pack, _) = load(&dir, &e).unwrap();
        let t0 = Instant::now();
        let a = analysis(&dir, &pack, &Spec { removed: vec!["x:y".into()], ..Spec::default() }, &e);
        rep.push(format!("конфликты и материалы — раньше первый обзор после чтения ждал их: {} мс ({} конфликтов, {} материалов)", ms(t0), a.0.len(), a.1.len()));
        let t0 = Instant::now();
        let _ = write::preview(&pack, &Spec::default());
        rep.push(format!("предпросмотр изменений: {} мс", ms(t0)));
        let ids: Vec<String> = pack.items.iter().take(120).cloned().collect();
        let t0 = Instant::now();
        let got = icons(&layout, "p", &ids).unwrap();
        rep.push(format!("иконки, первый экран (120 предметов, параллельно с фоновым прогревом): {} мс, есть {}", ms(t0), got.len()));
        let t0 = Instant::now();
        icons(&layout, "p", &ids).unwrap();
        rep.push(format!("те же иконки ещё раз: {} мс", ms(t0)));

        let t0 = Instant::now();
        let o = overview(&layout, "p").unwrap();
        rep.push(format!("повторное открытие в том же запуске (сборка в памяти): {} мс, конфликты в фоне: {}", ms(t0), o.analyzing));
        drop(pack);

        // перезапуск лаунчера: память пуста, на диске — кэш разбора JAR и список модов
        while lock(warming()).contains(&dir) {
            std::thread::sleep(Duration::from_millis(50));
        }
        lock(cache()).clear();
        lock(envs()).clear();
        lock(icon_mem()).clear();
        let (_, line) = open_like_ui(&layout, "после перезапуска (кэш на диске)");
        rep.push(line);
        // первое открытие сборки, у которой ещё нет списка модов (`content-cache.json`) — раньше первый ответ ждал его
        while lock(warming()).contains(&dir) {
            std::thread::sleep(Duration::from_millis(50));
        }
        lock(cache()).clear();
        lock(envs()).clear();
        fs::remove_file(dir.join(".vorda/content-cache.json")).unwrap();
        let (o, line) = open_like_ui(&layout, "без списка модов (новая сборка)");
        rep.push(line);
        assert_eq!(o.counts["mods"], n);
        let cache_mb = fs::read_dir(dir.join(jarcache::DIR)).unwrap().flatten().map(|e| e.metadata().map(|m| m.len()).unwrap_or(0)).sum::<u64>() >> 20;
        rep.push(format!("кэш разбора на диске: {cache_mb} МБ"));
        eprintln!("\nЗАМЕР «Рецептов»\n{}\n", rep.join("\n"));
    }

    #[test]
    fn jar_cache_round_trip_and_wrong_key() {
        let x = scan::Extract { notes: vec!["assets/a/models/item/b.json".into()], files: vec![("data/a/recipes/b.json".into(), "{\"x\":\"ё\"}".into())], failed: false };
        let bytes = jarcache::encode("k1", &x);
        assert_eq!(jarcache::decode(&bytes, "k1"), Some(x));
        assert_eq!(jarcache::decode(&bytes, "k2"), None, "другой JAR — не наш кэш");
        assert_eq!(jarcache::decode(&bytes[..bytes.len() / 2], "k1"), None, "обрезанный файл");
    }

    #[test]
    fn safe_paths_only_inside_the_pack() {
        let t = tempfile::tempdir().unwrap();
        assert!(safe_path(t.path(), "../x").is_err());
        assert!(safe_path(t.path(), "a/../../x").is_err());
        assert!(safe_path(t.path(), "C:/Windows/x").is_err());
        assert!(safe_path(t.path(), "saves/Мир 1/datapacks/vorda_studio/pack.mcmeta").is_ok());
    }
}
