//! Студия → «Характеристики»: агент VORDA Balance (`mod/balance`).
//!
//! * **Снимок** — настоящие числа из живой игры. Сборка поднимается выделенным сервером во временной папке лаунчера:
//!   - игра — клиентский JAR сборки (в нём есть весь сервер), без скачиваний;
//!   - моды — жёсткие ссылки без клиентских, `config` и скрипты KubeJS — копии.
//!
//!   Агент на старте сервера, до создания мира, пишет JSON и останавливает процесс. Мельница: ≈16 с.
//! * **Патч** — `config/vorda/patches/studio.json` из черновика (`Spec::stats`). Агент ставит его событиями загрузчика.
//!   Запись идёт через общее «Применить» Студии: снимок «Машины времени», копии файлов, откат побайтно.
//! * **Проверка** — повторный снимок: у каждой строки патча состояние из игры (`applied`, `stale`, …) и новые числа.
use super::data::StatEdit;
use crate::runtime::{java, launch, version, Layout};
use crate::util::{self, Res};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, UNIX_EPOCH};

/// Патч Студии внутри сборки.
pub const PATCH_FILE: &str = "config/vorda/patches/studio.json";
/// Снимок и его метка — в служебной папке сборки (в экспорт не идут).
const SNAP_DIR: &str = ".vorda/studio-stats";
const TIMEOUT: Duration = Duration::from_secs(300);
/// Схема снимка, которую понимает этот код.
const SCHEMA: u64 = 1;

pub struct Agent {
    pub file: &'static str,
    pub bytes: &'static [u8],
    /// Главный класс выделенного сервера загрузчика.
    main: &'static str,
}

static FABRIC_1_20_1: &[u8] = include_bytes!("../../../../mod/balance/dist/vorda-balance-1.20.1-fabric.jar");

/// Агент под версию и загрузчик сборки; `None` — цели пока нет (только конфиги).
pub fn agent_for(minecraft: &str, loader: &str) -> Option<Agent> {
    match (minecraft, loader) {
        ("1.20.1", "fabric" | "quilt") => Some(Agent { file: "vorda-balance-1.20.1-fabric.jar", bytes: FABRIC_1_20_1, main: "net.fabricmc.loader.impl.launch.knot.KnotServer" }),
        _ => None,
    }
}

pub fn unsupported(minecraft: &str, loader: &str) -> String {
    format!("Для {minecraft} {loader} снимка и правки чисел пока нет — работают только настройки из конфигов. Сейчас: 1.20.1 Fabric.")
}

/// Агент уже лежит в `mods` (любой версии).
pub fn agent_in(dir: &Path) -> Option<String> {
    fs::read_dir(dir.join("mods")).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).find(|n| n.starts_with("vorda-balance-") && n.ends_with(".jar"))
}

/// Файл патча из черновика (порядок строк — как в черновике).
pub fn patch_bytes(minecraft: &str, loader: &str, edits: &[StatEdit]) -> Vec<u8> {
    let entries: Vec<Value> = edits.iter().map(|e| json!({ "kind": e.kind, "id": e.id, "param": e.param, "from": e.from, "to": e.to })).collect();
    let v = json!({ "schema": 1, "source": "VORDA Studio", "minecraft": minecraft, "loader": loader, "entries": entries });
    let mut out = serde_json::to_vec_pretty(&v).unwrap_or_default();
    out.push(b'\n');
    out
}

// ── снимок: запуск ────────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Default)]
struct Job {
    running: bool,
    started: Option<Instant>,
    error: Option<String>,
}

fn jobs() -> &'static Mutex<HashMap<PathBuf, Job>> {
    static J: OnceLock<Mutex<HashMap<PathBuf, Job>>> = OnceLock::new();
    J.get_or_init(|| Mutex::new(HashMap::new()))
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Meta {
    key: String,
    at: String,
    ms: u64,
    items: u64,
    minecraft: String,
    loader: String,
}

/// Отпечаток всего, от чего зависят числа: агент, JAR модов, конфиги, скрипты KubeJS (имя, размер, время).
pub fn fingerprint(dir: &Path, agent: &Agent) -> String {
    let mut h = Sha256::new();
    h.update(agent.bytes);
    let stamp = |m: &fs::Metadata| m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
    let mut mods: Vec<(String, u64, u128)> = fs::read_dir(dir.join("mods"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            let m = e.metadata().ok()?;
            (n.ends_with(".jar") && m.is_file()).then(|| (n, m.len(), stamp(&m)))
        })
        .collect();
    mods.sort();
    for (n, l, t) in mods {
        h.update(format!("m|{n}|{l}|{t}\n"));
    }
    for root in ["config", "kubejs/startup_scripts", "kubejs/server_scripts"] {
        let mut files = Vec::new();
        walk(&dir.join(root), &dir.join(root), &mut files, 20_000);
        files.sort();
        for (rel, l, t) in files {
            h.update(format!("{root}|{rel}|{l}|{t}\n"));
        }
    }
    format!("{:x}", h.finalize())
}

fn walk(root: &Path, cur: &Path, out: &mut Vec<(String, u64, u128)>, limit: usize) {
    let Ok(rd) = fs::read_dir(cur) else { return };
    for e in rd.flatten() {
        if out.len() >= limit {
            return;
        }
        let Ok(m) = fs::symlink_metadata(e.path()) else { continue };
        if m.is_dir() {
            walk(root, &e.path(), out, limit);
        } else if m.is_file() {
            let rel = e.path().strip_prefix(root).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
            let t = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
            out.push((rel, m.len(), t));
        }
    }
}

/// Запустить снимок в фоне (если уже идёт — ничего).
pub fn start(layout: &Layout, dir: &Path, minecraft: &str, loader: &str) -> Res<()> {
    let agent = agent_for(minecraft, loader).ok_or_else(|| unsupported(minecraft, loader))?;
    {
        let mut j = jobs().lock().unwrap_or_else(|e| e.into_inner());
        let job = j.entry(dir.to_path_buf()).or_default();
        if job.running {
            return Ok(());
        }
        *job = Job { running: true, started: Some(Instant::now()), error: None };
    }
    let (lay, d, mc, ld) = (Layout::new(&layout.root), dir.to_path_buf(), minecraft.to_string(), loader.to_string());
    let spawned = std::thread::Builder::new().name("studio-stats-snapshot".into()).spawn(move || {
        let r = run(&lay, &d, &agent, &mc, &ld);
        let mut j = jobs().lock().unwrap_or_else(|e| e.into_inner());
        j.insert(d, Job { running: false, started: None, error: r.err() });
    });
    if let Err(e) = spawned {
        jobs().lock().unwrap_or_else(|e| e.into_inner()).remove(dir);
        return Err(format!("Не удалось запустить снимок ({e})."));
    }
    Ok(())
}

/// Снимок синхронно (фоновый поток и тесты).
pub fn run(layout: &Layout, dir: &Path, agent: &Agent, minecraft: &str, loader: &str) -> Res<()> {
    let t0 = Instant::now();
    let key = fingerprint(dir, agent);
    // та же подготовленная игра, что для запуска сборки: версия загрузчика, библиотеки, Java
    let marker: Value = util::read_json(&dir.join(".vorda").join("runtime.json"), 16 * 1024)?.ok_or("Сначала запусти сборку один раз: лаунчер подготовит файлы игры, снимку нужны они же.")?;
    let ver = marker.get("version").and_then(Value::as_str).ok_or("Сначала запусти сборку один раз: лаунчер подготовит файлы игры.")?;
    let resolved = version::resolve(&layout.minecraft, ver)?;
    let game_jar = layout.minecraft.join("versions").join(&resolved.jar_id).join(format!("{}.jar", resolved.jar_id));
    if !game_jar.is_file() {
        return Err("Нет файла игры — нажми «Починить» у сборки.".into());
    }
    let (component, _) = java::component_for(&resolved);
    let java = java::java_console(&layout.root, &component);
    if !java.is_file() {
        return Err("Нет Java для этой версии — запусти сборку один раз или нажми «Починить».".into());
    }
    let cp: Vec<PathBuf> = launch::classpath(layout, &resolved).into_iter().filter(|p| *p != game_jar).collect();
    if let Some(m) = cp.iter().find(|p| !p.is_file()) {
        return Err(format!("Не хватает библиотеки {} — нажми «Починить» у сборки.", m.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
    }

    let work = work_dir(layout, dir);
    prepare(dir, &work, agent)?;
    let out = work.join("snapshot.json");
    let _ = fs::remove_file(&out);
    let log = fs::File::create(work.join("run.log")).map_err(|e| format!("Не удалось начать журнал снимка ({e})."))?;
    let sep = if cfg!(windows) { ";" } else { ":" };
    let mut cmd = std::process::Command::new(&java);
    cmd.current_dir(&work)
        .arg("-Xmx2G")
        .arg(format!("-Dvorda.balance.snapshot={}", out.display()))
        .arg("-Dstdout.encoding=UTF-8")
        .arg("-Dfile.encoding=UTF-8")
        .arg(format!("-Dfabric.gameJarPath={}", game_jar.display()))
        .arg("-cp")
        .arg(cp.iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join(sep))
        .arg(agent.main)
        .arg("nogui")
        .stdin(std::process::Stdio::null())
        .stdout(log.try_clone().map_err(|e| e.to_string())?)
        .stderr(log);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000 | 0x0000_4000); // CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS
    }
    let mut child = cmd.spawn().map_err(|e| format!("Не удалось запустить Java ({e})."))?;
    let code = loop {
        if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
            break st.code();
        }
        if t0.elapsed() > TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("Снимок не уложился в {} мин — сборка запускается слишком долго или зависла. Журнал: {}", TIMEOUT.as_secs() / 60, work.join("run.log").display()));
        }
        std::thread::sleep(Duration::from_millis(150));
    };
    if code != Some(0) || !out.is_file() {
        return Err(explain(&work.join("run.log"), code));
    }
    let snap: Value = util::read_json(&out, 256 << 20)?.ok_or("Снимок пуст.")?;
    if snap.get("schema").and_then(Value::as_u64) != Some(SCHEMA) {
        return Err("Агент вернул снимок другой схемы — обнови лаунчер.".into());
    }
    let sd = dir.join(SNAP_DIR);
    fs::create_dir_all(&sd).map_err(|e| e.to_string())?;
    util::atomic_write(&sd.join("snapshot.json"), &fs::read(&out).map_err(|e| e.to_string())?)?;
    let meta = Meta {
        key,
        at: util::iso_now(),
        ms: t0.elapsed().as_millis() as u64,
        items: snap.get("items").and_then(Value::as_array).map_or(0, |a| a.len() as u64),
        minecraft: minecraft.into(),
        loader: loader.into(),
    };
    util::write_json(&sd.join("meta.json"), &meta)?;
    Ok(())
}

/// Временная папка сервера — своя на каждую сборку и постоянная: кэш перевода имён игры (`.fabric`) переживает запуски.
fn work_dir(layout: &Layout, dir: &Path) -> PathBuf {
    let h = format!("{:x}", Sha256::digest(dir.to_string_lossy().as_bytes()));
    layout.root.join("cache").join("studio-stats").join(&h[..16])
}

fn prepare(dir: &Path, work: &Path, agent: &Agent) -> Res<()> {
    for d in ["mods", "config", "kubejs", "world", "logs", "crash-reports"] {
        let _ = util::remove_dir_all_retry(&work.join(d));
    }
    fs::create_dir_all(work.join("mods")).map_err(|e| format!("Не удалось подготовить папку снимка ({e})."))?;
    for e in fs::read_dir(dir.join("mods")).map_err(|e| format!("Папка mods не читается ({e})."))?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let p = e.path();
        if !name.ends_with(".jar") || name.starts_with("vorda-balance-") || !util::real_file(&p) || client_only(&p) {
            continue;
        }
        let to = work.join("mods").join(&name);
        if fs::hard_link(&p, &to).is_err() {
            fs::copy(&p, &to).map_err(|e| format!("Не удалось взять мод {name} ({e})."))?;
        }
    }
    fs::write(work.join("mods").join(agent.file), agent.bytes).map_err(|e| e.to_string())?;
    for d in ["config", "kubejs/startup_scripts", "kubejs/server_scripts", "kubejs/config", "kubejs/data"] {
        copy_tree(&dir.join(d), &work.join(d))?;
    }
    fs::write(work.join("eula.txt"), "eula=true\n").map_err(|e| e.to_string())?;
    fs::write(
        work.join("server.properties"),
        "online-mode=false\nserver-port=25599\nlevel-type=flat\nview-distance=2\nsimulation-distance=2\ngenerate-structures=false\nmax-players=1\nenable-query=false\nenable-rcon=false\n",
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
pub fn copy_tree_pub(from: &Path, to: &Path) -> Res<()> {
    copy_tree(from, to)
}

fn copy_tree(from: &Path, to: &Path) -> Res<()> {
    let Ok(rd) = fs::read_dir(from) else { return Ok(()) };
    fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for e in rd.flatten() {
        let Ok(m) = fs::symlink_metadata(e.path()) else { continue };
        let t = to.join(e.file_name());
        if m.is_dir() {
            copy_tree(&e.path(), &t)?;
        } else if m.is_file() && m.len() <= 32 << 20 {
            fs::copy(e.path(), &t).map_err(|x| format!("Не удалось скопировать {} ({x}).", e.path().display()))?;
        }
    }
    Ok(())
}

/// Клиентский мод Fabric/Quilt (`environment: client`) — на сервер не берём.
fn client_only(jar: &Path) -> bool {
    let Ok(f) = fs::File::open(jar) else { return false };
    let Ok(mut z) = zip::ZipArchive::new(std::io::BufReader::new(f)) else { return false };
    for name in ["fabric.mod.json", "quilt.mod.json"] {
        let Ok(mut e) = z.by_name(name) else { continue };
        let mut s = String::new();
        if e.size() > 1 << 20 || e.read_to_string(&mut s).is_err() {
            return false;
        }
        let v: Value = serde_json::from_str(&s).unwrap_or(Value::Null);
        let env = v.get("environment").or_else(|| v.pointer("/minecraft/environment")).and_then(Value::as_str).unwrap_or("*");
        return env == "client";
    }
    false
}

/// Почему снимок не получился — по журналу сервера, коротко.
fn explain(log: &Path, code: Option<i32>) -> String {
    let text = fs::read(log).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    let hit = lines.iter().rev().find(|l| l.contains("Mod resolution failed") || l.contains("Incompatible mods") || l.contains("requires"));
    let err = lines.iter().filter(|l| l.contains("/ERROR]") || l.contains("Exception") || l.contains("Caused by")).last();
    let why = hit.or(err).map(|l| l.trim().chars().take(300).collect::<String>()).unwrap_or_else(|| "журнал без ошибки".into());
    format!("Снимок не получился (код {}): {why}. Журнал: {}", code.map_or("—".into(), |c| c.to_string()), log.display())
}

// ── статус ────────────────────────────────────────────────────────────────────────────────────────────────

/// Состояние снимка для вкладки: можно ли, идёт ли, свежий ли, итог патча.
pub fn status(dir: &Path, minecraft: &str, loader: &str, draft: &[StatEdit]) -> Value {
    let Some(agent) = agent_for(minecraft, loader) else {
        return json!({ "state": "unsupported", "reason": unsupported(minecraft, loader) });
    };
    let job = jobs().lock().unwrap_or_else(|e| e.into_inner()).get(dir).cloned().unwrap_or_default();
    let meta: Option<Meta> = util::read_json(&dir.join(SNAP_DIR).join("meta.json"), 64 * 1024).ok().flatten();
    let snap = load(dir);
    let fresh = meta.as_ref().is_some_and(|m| m.key == fingerprint(dir, &agent));
    let state = if job.running {
        "running"
    } else if snap.is_none() {
        if job.error.is_some() { "error" } else { "none" }
    } else if fresh {
        "ready"
    } else {
        "stale"
    };
    let applied: Vec<Value> = fs::read(dir.join(PATCH_FILE)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v.get("entries").cloned()).and_then(|v| v.as_array().cloned()).unwrap_or_default();
    json!({
        "state": state,
        "elapsedMs": job.started.map(|s| s.elapsed().as_millis() as u64),
        "error": job.error,
        "at": meta.as_ref().map(|m| m.at.clone()),
        "ms": meta.as_ref().map(|m| m.ms),
        "items": meta.as_ref().map(|m| m.items),
        "lastMs": meta.as_ref().map(|m| m.ms),
        "agentInPack": agent_in(dir),
        "patches": snap.as_ref().map(|s| s.patches.clone()).unwrap_or_default(),
        "applied": applied.len(),
        "draft": draft.len(),
    })
}

// ── снимок: чтение ────────────────────────────────────────────────────────────────────────────────────────

/// Числа предмета из снимка: значения для показа и как их править.
#[derive(Clone, Debug, Default)]
pub struct SItem {
    pub kind: Option<String>,
    /// параметр → значение для показа (урон с базой игрока, как в подсказке)
    pub stats: Vec<(String, f64)>,
    /// параметр → {param, from (сырое значение без патча), base (что прибавить для показа)}
    pub edit: BTreeMap<String, Value>,
    /// исходные значения для показа, если предмет уже под патчем
    pub was: BTreeMap<String, f64>,
}

#[derive(Debug, Default)]
pub struct Snap {
    pub items: HashMap<String, SItem>,
    pub patches: Vec<Value>,
    pub mods: usize,
}

fn cache() -> &'static Mutex<HashMap<PathBuf, (u128, Arc<Snap>)>> {
    static C: OnceLock<Mutex<HashMap<PathBuf, (u128, Arc<Snap>)>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Последний снимок сборки (в памяти до изменения файла).
pub fn load(dir: &Path) -> Option<Arc<Snap>> {
    let path = dir.join(SNAP_DIR).join("snapshot.json");
    let t = fs::metadata(&path).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos();
    if let Some((at, s)) = cache().lock().unwrap_or_else(|e| e.into_inner()).get(dir) {
        if *at == t {
            return Some(s.clone());
        }
    }
    let v: Value = util::read_json(&path, 256 << 20).ok()??;
    let s = Arc::new(parse(&v));
    cache().lock().unwrap_or_else(|e| e.into_inner()).insert(dir.to_path_buf(), (t, s.clone()));
    Some(s)
}

const DMG: &str = "minecraft:generic.attack_damage";
const SPD: &str = "minecraft:generic.attack_speed";
const ARMOR: &str = "minecraft:generic.armor";
const TOUGH: &str = "minecraft:generic.armor_toughness";
const KB: &str = "minecraft:generic.knockback_resistance";
const ARMOR_SLOTS: [&str; 4] = ["head", "chest", "legs", "feet"];

pub fn parse(v: &Value) -> Snap {
    let player = v.get("entities").and_then(Value::as_array).and_then(|a| a.iter().find(|e| e["id"] == "minecraft:player")).map(|e| e["attrs"].clone()).unwrap_or(Value::Null);
    let base = |a: &str, d: f64| player.get(a).and_then(Value::as_f64).unwrap_or(d);
    let (pd, ps) = (base(DMG, 1.0), base(SPD, 4.0));
    let mut items = HashMap::new();
    for it in v.get("items").and_then(Value::as_array).into_iter().flatten() {
        let Some(id) = it["id"].as_str() else { continue };
        items.insert(id.to_string(), item(it, pd, ps));
    }
    Snap { items, patches: v.get("patches").and_then(Value::as_array).cloned().unwrap_or_default(), mods: v.get("mods").and_then(Value::as_array).map_or(0, Vec::len) }
}

/// Сумма модификаторов «прибавить» атрибута в слоте; None — модификатора нет вовсе.
fn sum(attrs: &Value, slot: &str, attr: &str) -> Option<f64> {
    let list = attrs.get(slot)?.as_array()?;
    let mut hit = false;
    let mut s = 0.0;
    for m in list.iter().filter(|m| m["attr"] == attr) {
        hit = true;
        if m["op"] == "add" {
            s += m["amount"].as_f64().unwrap_or(0.0);
        }
    }
    hit.then_some(s)
}

fn round(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

fn item(it: &Value, pd: f64, ps: f64) -> SItem {
    let now = &it["attrs"];
    let orig = if it.get("origAttrs").is_some() { &it["origAttrs"] } else { now };
    let mut out = SItem { kind: it["kind"].as_str().map(str::to_string), ..SItem::default() };
    fn put(out: &mut SItem, now: &Value, orig: &Value, key: &str, slot: &str, attr: &str, base: f64) {
        let (Some(n), o) = (sum(now, slot, attr), sum(orig, slot, attr)) else { return };
        let o = o.unwrap_or(0.0);
        out.stats.push((key.to_string(), round(n + base)));
        if (o - n).abs() > 1e-9 {
            out.was.insert(key.to_string(), round(o + base));
        }
        out.edit.insert(key.to_string(), json!({ "param": format!("attr:{attr}@{slot}"), "from": round(o), "base": base }));
    }
    put(&mut out, now, orig, "damage", "mainhand", DMG, pd);
    put(&mut out, now, orig, "speed", "mainhand", SPD, ps);
    if let Some(slot) = ARMOR_SLOTS.iter().find(|s| [ARMOR, TOUGH, KB].iter().any(|a| sum(now, s, a).is_some())) {
        put(&mut out, now, orig, "armor", slot, ARMOR, 0.0);
        put(&mut out, now, orig, "toughness", slot, TOUGH, 0.0);
        put(&mut out, now, orig, "knockback", slot, KB, 0.0);
    }
    // прочие атрибуты (модовые: мана, сила заклинаний…) — ключ = id атрибута, первый слот, где он есть
    let mut extra: Vec<(String, String)> = Vec::new();
    for (slot, list) in now.as_object().into_iter().flatten() {
        for a in list.as_array().into_iter().flatten().filter_map(|m| m["attr"].as_str()) {
            if ![DMG, SPD, ARMOR, TOUGH, KB].contains(&a) && !extra.iter().any(|(x, _)| x == a) {
                extra.push((a.to_string(), slot.clone()));
            }
        }
    }
    for (a, slot) in extra {
        put(&mut out, now, orig, &a, &slot, &a, 0.0);
    }
    let dmg = it["maxDamage"].as_i64().unwrap_or(0);
    if dmg > 0 {
        let o = it["origMaxDamage"].as_i64().unwrap_or(dmg);
        out.stats.push(("durability".into(), dmg as f64));
        if o != dmg {
            out.was.insert("durability".into(), o as f64);
        }
        out.edit.insert("durability".into(), json!({ "param": "max_damage", "from": o, "base": 0 }));
    }
    if matches!(out.kind.as_deref(), Some("pickaxe" | "axe" | "shovel" | "hoe" | "tool")) {
        if let Some(sp) = it.pointer("/tier/speed").and_then(Value::as_f64) {
            out.stats.push(("mining".into(), round(sp)));
        }
    }
    out
}

/// Группа предмета по виду из снимка (когда ни теги, ни имя не подсказали).
pub fn group_of(s: &SItem) -> &'static str {
    match s.kind.as_deref() {
        Some("sword" | "bow" | "crossbow" | "trident") => "weapon",
        Some("axe" | "pickaxe" | "shovel" | "hoe" | "tool") => "tool",
        Some("armor" | "shield") => "armor",
        _ if s.stats.iter().any(|(k, _)| k == "damage") => "weapon",
        _ if s.stats.iter().any(|(k, _)| k == "armor") => "armor",
        _ if s.stats.iter().any(|(k, _)| k.contains(':')) => "magic",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        json!({
            "schema": 1,
            "entities": [{ "id": "minecraft:player", "attrs": { "minecraft:generic.attack_damage": 1.0, "minecraft:generic.attack_speed": 4.0 } }],
            "items": [
                { "id": "minecraft:diamond_sword", "kind": "sword", "maxDamage": 2000, "origMaxDamage": 1561,
                  "attrs": { "mainhand": [
                      { "attr": "minecraft:generic.attack_damage", "amount": 8.0, "op": "add", "base": true },
                      { "attr": "minecraft:generic.attack_speed", "amount": -2.4, "op": "add", "base": true } ] },
                  "origAttrs": { "mainhand": [
                      { "attr": "minecraft:generic.attack_damage", "amount": 6.0, "op": "add", "base": true },
                      { "attr": "minecraft:generic.attack_speed", "amount": -2.4, "op": "add", "base": true } ] } },
                { "id": "minecraft:diamond_chestplate", "kind": "armor", "maxDamage": 528,
                  "attrs": { "chest": [
                      { "attr": "minecraft:generic.armor", "amount": 8.0, "op": "add", "base": true },
                      { "attr": "minecraft:generic.armor_toughness", "amount": 2.0, "op": "add", "base": true } ] } },
                { "id": "magic:ring", "attrs": { "offhand": [ { "attr": "magic:max_mana", "amount": 50.0, "op": "add" } ] } },
                { "id": "minecraft:diamond_pickaxe", "kind": "pickaxe", "maxDamage": 1561, "tier": { "speed": 8.0 },
                  "attrs": { "mainhand": [ { "attr": "minecraft:generic.attack_damage", "amount": 4.0, "op": "add", "base": true } ] } },
                { "id": "minecraft:stone", "maxDamage": 0 }
            ],
            "patches": [{ "id": "minecraft:diamond_sword", "state": "applied" }]
        })
    }

    #[test]
    fn numbers_from_snapshot() {
        let s = parse(&sample());
        let sw = &s.items["minecraft:diamond_sword"];
        let v = |it: &SItem, k: &str| it.stats.iter().find(|(x, _)| x == k).map(|x| x.1);
        assert_eq!(v(sw, "damage"), Some(9.0), "8 + 1 у игрока — как в подсказке");
        assert_eq!(v(sw, "speed"), Some(1.6));
        assert_eq!(v(sw, "durability"), Some(2000.0));
        assert_eq!(sw.was.get("damage"), Some(&7.0), "до патча");
        assert_eq!(sw.was.get("durability"), Some(&1561.0));
        assert!(!sw.was.contains_key("speed"));
        assert_eq!(sw.edit["damage"], json!({ "param": "attr:minecraft:generic.attack_damage@mainhand", "from": 6.0, "base": 1.0 }), "from — без патча");
        assert_eq!(sw.edit["durability"]["from"], 1561);
        assert_eq!(group_of(sw), "weapon");
        let ch = &s.items["minecraft:diamond_chestplate"];
        assert_eq!(v(ch, "armor"), Some(8.0));
        assert_eq!(v(ch, "toughness"), Some(2.0));
        assert_eq!(ch.edit["armor"]["param"], "attr:minecraft:generic.armor@chest");
        assert!(v(ch, "knockback").is_none(), "нет модификатора — нет и числа");
        let ring = &s.items["magic:ring"];
        assert_eq!(v(ring, "magic:max_mana"), Some(50.0));
        assert_eq!(group_of(ring), "magic");
        let pk = &s.items["minecraft:diamond_pickaxe"];
        assert_eq!(v(pk, "mining"), Some(8.0));
        assert!(!pk.edit.contains_key("mining"), "скорость копания — tier, патчем не правится");
        assert_eq!(group_of(pk), "tool");
        assert!(s.items["minecraft:stone"].stats.is_empty());
        assert_eq!(group_of(&s.items["minecraft:stone"]), "");
        assert_eq!(s.patches.len(), 1);
    }

    #[test]
    fn patch_file_and_agent_table() {
        let e = StatEdit { kind: "item".into(), id: "minecraft:diamond_sword".into(), param: "max_damage".into(), from: Some(1561.0), to: 2000.0 };
        let v: Value = serde_json::from_slice(&patch_bytes("1.20.1", "fabric", &[e])).unwrap();
        assert_eq!(v["schema"], 1);
        assert_eq!(v["entries"][0], json!({ "kind": "item", "id": "minecraft:diamond_sword", "param": "max_damage", "from": 1561.0, "to": 2000.0 }));
        let a = agent_for("1.20.1", "fabric").unwrap();
        assert!(a.bytes.starts_with(b"PK"), "агент — JAR");
        assert!(agent_for("1.20.1", "forge").is_none());
        assert!(unsupported("1.19.2", "fabric").contains("1.19.2"));
    }

    #[test]
    fn client_mods_stay_off_the_server() {
        let t = tempfile::tempdir().unwrap();
        let jar = |name: &str, json: &str| {
            let p = t.path().join(name);
            let mut z = zip::ZipWriter::new(fs::File::create(&p).unwrap());
            z.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut z, json.as_bytes()).unwrap();
            z.finish().unwrap();
            p
        };
        assert!(client_only(&jar("c.jar", r#"{"id":"c","environment":"client"}"#)));
        assert!(!client_only(&jar("s.jar", r#"{"id":"s","environment":"*"}"#)));
        assert!(!client_only(&jar("n.jar", r#"{"id":"n"}"#)));
    }
}
