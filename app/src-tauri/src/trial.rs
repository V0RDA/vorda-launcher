//! «Испытания» сезона (экран «Задания» 2.0, сессия quests-v2, 04.12; сайт — site/lib/trials.mjs). Одно испытание на
//! всех: один сид и одна сборка, каждый играет у себя. Здесь — часть лаунчера:
//!
//!   1. ключ попытки у сайта (POST trials/attempt) — только из ядра, интерфейс ключа не видит;
//!   2. сборка испытания (Fabric нужной версии + VORDA Nexus), ставится один раз;
//!   3. мир создаёт лаунчер: свой level.dat — сид испытания, «Выживание», читы выключены, сложность «Нормальная»;
//!   4. `vorda-trial.json` в папке сборки — мод (NexusTrial.java) по нему сверяет мир, пишет отрезки по достижениям
//!      игры и итог `vorda-trial-result.json`, подписанный ключом попытки;
//!   5. после выхода из игры ядро отправляет итог сайту (POST trials/finish) — проверяет и решает всё сайт.
use crate::library;
use crate::runtime::Layout;
use crate::util::{self, Res};
use flate2::write::GzEncoder;
use flate2::Compression;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Метка сборки испытаний в описании (Библиотека может её не показывать).
pub const SOURCE: &str = "vorda-trial";
pub const CONFIG: &str = "vorda-trial.json";
pub const RESULT: &str = "vorda-trial-result.json";
/// Версии, для которых лаунчер умеет создать мир: версия → DataVersion мира. Другие версии — только когда добавим
/// сюда (неверный DataVersion заставил бы игру «чинить» мир при входе).
const WORLDS: &[(&str, i32)] = &[("1.20.1", 3465)];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Segment {
    pub id: String,
    pub title: String,
    pub adv: String,
    pub need: bool,
}

/// Попытка, которую ведёт лаунчер (одна за раз). Ключ в `view` не попадает.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Attempt {
    pub trial_id: String,
    pub attempt_id: String,
    pub key: String,
    pub title: String,
    pub seed: i64,
    pub mc: String,
    pub pack: String,
    pub pack_name: String,
    pub goal: String,
    pub limit_ms: u64,
    pub segments: Vec<Segment>,
    pub world: String,
    /// preparing | playing | checking | finished | failed
    pub phase: String,
    pub result: Option<Value>,
    pub error: Option<String>,
}

static CURRENT: Mutex<Option<Attempt>> = Mutex::new(None);
fn slot() -> std::sync::MutexGuard<'static, Option<Attempt>> {
    CURRENT.lock().unwrap_or_else(|e| e.into_inner())
}
pub fn current() -> Option<Attempt> {
    slot().clone()
}
pub fn busy() -> bool {
    current().is_some_and(|a| matches!(a.phase.as_str(), "preparing" | "playing" | "checking"))
}
pub fn set(a: Attempt) -> Attempt {
    *slot() = Some(a.clone());
    a
}
pub fn update(change: impl FnOnce(&mut Attempt)) -> Option<Attempt> {
    let mut s = slot();
    let a = s.as_mut()?;
    change(a);
    Some(a.clone())
}
pub fn fail(error: &str) -> Option<Attempt> {
    update(|a| {
        if a.phase != "finished" {
            a.phase = "failed".into();
            a.error = Some(error.into());
        }
    })
}
/// Для интерфейса (событие `vorda:trial`): без ключа попытки.
pub fn view(a: &Attempt) -> Value {
    json!({"trialId": a.trial_id, "attemptId": a.attempt_id, "title": a.title, "phase": a.phase, "result": a.result, "error": a.error, "packName": a.pack_name})
}

fn ok_id(s: &str, prefix: &str, len: usize) -> bool {
    s.strip_prefix(prefix).is_some_and(|t| t.len() == len && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
}
fn ok_word(s: &str, min: usize, max: usize, extra: &[u8]) -> bool {
    (min..=max).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || extra.contains(&b))
}
pub fn world_version(mc: &str) -> Option<i32> {
    WORLDS.iter().find(|(v, _)| *v == mc).map(|(_, d)| *d)
}

/// Ответ сайта на POST trials/attempt → попытка. Всё, что пойдёт в файлы и в мир, проверяется здесь.
pub fn parse_attempt(data: &Value) -> Res<Attempt> {
    let s = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let t = &data["trial"];
    let (attempt_id, key) = (s(&data["attemptId"]), s(&data["key"]));
    if !ok_id(&attempt_id, "ta_", 22) || !ok_id(&key, "vtk_", 43) {
        return Err("Сайт выдал непонятный ключ попытки.".into());
    }
    let seed: i64 = s(&t["seed"]).parse().map_err(|_| "У испытания непонятный сид.")?;
    let (mc, loader, pack, goal) = (s(&t["mc"]), s(&t["loader"]), s(&t["pack"]), s(&t["goal"]));
    if world_version(&mc).is_none() || loader != "fabric" {
        return Err(format!("Испытания на {mc} ({loader}) этот лаунчер пока не запускает — обнови лаунчер."));
    }
    if !ok_word(&pack, 2, 40, b"-") || !ok_word(&goal, 2, 20, b"") {
        return Err("Сайт выдал непонятную сборку испытания.".into());
    }
    let segments: Vec<Segment> = t["segments"].as_array().map(|a| a.as_slice()).unwrap_or_default().iter().take(12)
        .map(|g| Segment { id: s(&g["id"]), title: util::clean_text(&s(&g["title"]), 40), adv: s(&g["adv"]), need: g["need"].as_bool().unwrap_or(false) })
        .collect();
    let adv_ok = |a: &str| a.strip_prefix("minecraft:").is_some_and(|r| ok_word(r, 3, 60, b"_/"));
    if segments.is_empty() || segments.iter().any(|g| !ok_word(&g.id, 2, 20, b"") || !adv_ok(&g.adv)) || !segments.iter().any(|g| g.id == goal) {
        return Err("Сайт выдал непонятные отрезки испытания.".into());
    }
    Ok(Attempt {
        trial_id: s(&t["id"]),
        attempt_id,
        key,
        title: util::clean_text(&s(&t["title"]), 80),
        seed,
        mc,
        pack_name: util::clean_text(&s(&t["packName"]), 60),
        pack,
        goal,
        limit_ms: t["limitMs"].as_u64().unwrap_or(0).min(6 * 3_600_000),
        segments,
        world: String::new(),
        phase: "preparing".into(),
        result: None,
        error: None,
    })
}

pub fn slug(a: &Attempt) -> String {
    format!("vorda-trial-{}", a.pack)
}

/// Сборка испытания: создаётся один раз; версия и Fabric закреплены, VORDA Nexus включён (он пишет отрезки).
pub fn ensure_pack(layout: &Layout, a: &Attempt) -> Res<PathBuf> {
    let instances = layout.instances();
    if !util::real_dir(&instances) {
        return Err("Папка сборок VORDA недоступна.".into());
    }
    let dir = instances.join(slug(a));
    if std::fs::symlink_metadata(&dir).is_ok_and(|m| !m.is_dir()) {
        return Err("Папка сборки испытания занята файлом.".into());
    }
    std::fs::create_dir_all(dir.join(".vorda")).map_err(|_| "Не удалось создать сборку испытания.")?;
    let mut manifest = library::read_manifest(&dir).unwrap_or_default();
    manifest.insert("name".into(), json!(if a.pack_name.is_empty() { "VORDA Испытание".to_owned() } else { a.pack_name.clone() }));
    manifest.insert("source".into(), json!(SOURCE));
    if manifest.get("minecraft").and_then(Value::as_str) != Some(a.mc.as_str()) || !manifest.get("loader").and_then(Value::as_str).is_some_and(|l| l.starts_with("fabric")) {
        manifest.insert("minecraft".into(), json!(a.mc));
        manifest.insert("loader".into(), json!("fabric"));
    }
    manifest.entry("createdAt").or_insert_with(|| json!(util::iso_now()));
    library::write_manifest(&dir, &manifest)?;
    crate::link::nexus::want_for_pack(&dir)?;
    Ok(dir)
}

/// Мир попытки в `saves/`: прежние миры испытаний (`trial-*`) удаляются — у каждой попытки свой свежий мир.
pub fn create_world(dir: &Path, a: &Attempt, now_ms: u64) -> Res<String> {
    let saves = dir.join("saves");
    std::fs::create_dir_all(&saves).map_err(|_| "Не удалось создать папку миров.")?;
    if let Ok(list) = std::fs::read_dir(&saves) {
        for e in list.flatten() {
            if e.file_name().to_string_lossy().starts_with("trial-") && e.file_type().is_ok_and(|t| t.is_dir()) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
    let name = format!("trial-{}", &a.attempt_id[3..11]).replace(|c: char| !c.is_ascii_alphanumeric() && c != '-', "x");
    let world = saves.join(&name);
    std::fs::create_dir_all(&world).map_err(|_| "Не удалось создать мир испытания.")?;
    let data_version = world_version(&a.mc).ok_or("Эту версию испытаний лаунчер не знает.")?;
    std::fs::write(world.join("level.dat"), level_dat(&format!("VORDA: {}", a.title), a.seed, &a.mc, data_version, now_ms)?).map_err(|_| "Не удалось записать мир испытания.")?;
    Ok(name)
}

/// Файл для мода. Ключ попытки нужен моду, чтобы подписать итог (сайт проверяет подпись и всё остальное сам).
pub fn write_config(dir: &Path, a: &Attempt) -> Res<()> {
    let _ = std::fs::remove_file(dir.join(RESULT));
    let body = json!({
        "v": 1, "attemptId": a.attempt_id, "key": a.key, "trialId": a.trial_id, "title": a.title, "seed": a.seed.to_string(), "goal": a.goal,
        "limitMs": a.limit_ms, "world": a.world,
        "segments": a.segments.iter().map(|g| json!({"id": g.id, "title": g.title, "adv": g.adv, "need": g.need})).collect::<Vec<_>>(),
    });
    std::fs::write(dir.join(CONFIG), serde_json::to_vec_pretty(&body).unwrap_or_default()).map_err(|_| "Не удалось записать файл попытки.".into())
}

/// Итог мода для сайта: только своей попытки; ключ — из памяти ядра, не из файла.
pub fn read_result(dir: &Path, a: &Attempt) -> Option<Value> {
    let text = std::fs::read_to_string(dir.join(RESULT)).ok()?;
    if text.len() > 120_000 {
        return None;
    }
    let r: Value = serde_json::from_str(&text).ok()?;
    if r["attemptId"].as_str() != Some(a.attempt_id.as_str()) || !r["completed"].is_boolean() {
        return None;
    }
    let mut out = json!({"attemptId": a.attempt_id, "key": a.key, "completed": r["completed"], "timeMs": r["timeMs"], "splits": r["splits"], "world": r["world"], "sig": r["sig"]});
    if let Some(log) = r["log"].as_str() {
        out["log"] = json!(log.chars().take(60_000).collect::<String>());
    }
    if let Some(m) = r["mod"].as_str() {
        out["mod"] = json!(util::clean_text(m, 40));
    }
    Some(out)
}
/// После отправки: файл попытки и итог больше не нужны (ключ одноразовый, но лишний раз не лежит на диске).
pub fn cleanup(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(CONFIG));
    let _ = std::fs::remove_file(dir.join(RESULT));
}
/// Ответ сайта на итог → результат для интерфейса.
pub fn result_view(status: u16, data: &Value) -> Result<Value, String> {
    if status == 200 {
        return Ok(json!({"completed": data["completed"], "timeMs": data["timeMs"], "place": data["place"], "best": data["best"], "status": data["status"]}));
    }
    Err(data["error"].as_str().map(|t| util::clean_text(t, 300)).filter(|t| !t.is_empty()).unwrap_or_else(|| format!("Сайт не принял итог (HTTP {status}).")))
}

// ---------- level.dat (NBT, gzip) ----------

enum Tag {
    Byte(i8),
    Int(i32),
    Long(i64),
    Str(String),
    List(Vec<String>),
    Compound(Vec<(String, Tag)>),
}
fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u16).to_be_bytes());
    out.extend_from_slice(s.as_bytes());
}
impl Tag {
    fn id(&self) -> u8 {
        match self {
            Tag::Byte(_) => 1,
            Tag::Int(_) => 3,
            Tag::Long(_) => 4,
            Tag::Str(_) => 8,
            Tag::List(_) => 9,
            Tag::Compound(_) => 10,
        }
    }
    fn payload(&self, out: &mut Vec<u8>) {
        match self {
            Tag::Byte(v) => out.push(*v as u8),
            Tag::Int(v) => out.extend_from_slice(&v.to_be_bytes()),
            Tag::Long(v) => out.extend_from_slice(&v.to_be_bytes()),
            Tag::Str(s) => put_str(out, s),
            Tag::List(items) => {
                out.push(if items.is_empty() { 0 } else { 8 });
                out.extend_from_slice(&(items.len() as i32).to_be_bytes());
                for s in items {
                    put_str(out, s);
                }
            }
            Tag::Compound(fields) => {
                for (name, tag) in fields {
                    out.push(tag.id());
                    put_str(out, name);
                    tag.payload(out);
                }
                out.push(0);
            }
        }
    }
}
fn c(fields: Vec<(&str, Tag)>) -> Tag {
    Tag::Compound(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}
fn s(v: &str) -> Tag {
    Tag::Str(v.to_owned())
}
fn dimension(kind: &str, settings: &str, biomes: Tag) -> Tag {
    c(vec![("type", s(kind)), ("generator", c(vec![("type", s("minecraft:noise")), ("settings", s(settings)), ("biome_source", biomes)]))])
}

/// Несжатое NBT level.dat: ванильный мир (обычный генератор трёх измерений), сид испытания, «Выживание», без читов,
/// `initialized = 0` — точку появления игра выберет сама при первом входе, как у мира из меню.
pub fn level_nbt(name: &str, seed: i64, mc: &str, data_version: i32, now_ms: u64) -> Vec<u8> {
    let multi = |preset: &str| c(vec![("type", s("minecraft:multi_noise")), ("preset", s(preset))]);
    let dims = c(vec![
        ("minecraft:overworld", dimension("minecraft:overworld", "minecraft:overworld", multi("minecraft:overworld"))),
        ("minecraft:the_nether", dimension("minecraft:the_nether", "minecraft:nether", multi("minecraft:nether"))),
        ("minecraft:the_end", dimension("minecraft:the_end", "minecraft:end", c(vec![("type", s("minecraft:the_end"))]))),
    ]);
    let data = c(vec![
        ("DataVersion", Tag::Int(data_version)),
        ("version", Tag::Int(19133)),
        ("Version", c(vec![("Id", Tag::Int(data_version)), ("Name", s(mc)), ("Series", s("main")), ("Snapshot", Tag::Byte(0))])),
        ("LevelName", s(name)),
        ("GameType", Tag::Int(0)),
        ("Difficulty", Tag::Byte(2)),
        ("DifficultyLocked", Tag::Byte(0)),
        ("hardcore", Tag::Byte(0)),
        ("allowCommands", Tag::Byte(0)),
        ("initialized", Tag::Byte(0)),
        ("WasModded", Tag::Byte(0)),
        ("LastPlayed", Tag::Long(now_ms as i64)),
        ("DataPacks", c(vec![("Enabled", Tag::List(vec!["vanilla".into()])), ("Disabled", Tag::List(vec![]))])),
        ("WorldGenSettings", c(vec![("seed", Tag::Long(seed)), ("generate_features", Tag::Byte(1)), ("bonus_chest", Tag::Byte(0)), ("dimensions", dims)])),
    ]);
    let mut out = vec![10];
    put_str(&mut out, "");
    c(vec![("Data", data)]).payload(&mut out);
    out
}
pub fn level_dat(name: &str, seed: i64, mc: &str, data_version: i32, now_ms: u64) -> Res<Vec<u8>> {
    let mut gz = GzEncoder::new(Vec::new(), Compression::default());
    gz.write_all(&level_nbt(name, seed, mc, data_version, now_ms)).map_err(|_| "Не удалось собрать мир испытания.")?;
    gz.finish().map_err(|_| "Не удалось собрать мир испытания.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn site() -> Value {
        json!({"attemptId": "ta_0123456789abcdefghij-_", "key": format!("vtk_{}", "a".repeat(43)), "trial": {
            "id": "dragon-dec", "title": "Эндер-дракон на время", "seed": "7351902418", "mc": "1.20.1", "loader": "fabric", "pack": "vorda-speedrun",
            "packName": "VORDA Speedrun 1.20.1", "goal": "dragon", "limitMs": 5_400_000,
            "segments": [{"id": "nether", "title": "Незер", "adv": "minecraft:story/enter_the_nether", "need": true}, {"id": "dragon", "title": "Дракон", "adv": "minecraft:end/kill_dragon", "need": true}]}})
    }

    #[test]
    fn site_reply_is_checked() {
        let a = parse_attempt(&site()).unwrap();
        assert_eq!((a.seed, a.mc.as_str(), a.goal.as_str(), a.segments.len()), (7_351_902_418, "1.20.1", "dragon", 2));
        assert!(!view(&a).to_string().contains("vtk_"), "ключ не уходит в интерфейс");
        for (path, bad) in [("/trial/mc", json!("1.21.11")), ("/trial/loader", json!("forge")), ("/trial/seed", json!("12a")), ("/trial/pack", json!("../x")),
            ("/key", json!("vtk_short")), ("/attemptId", json!("ta_../../../../../../..")), ("/trial/goal", json!("boss"))] {
            let mut d = site();
            *d.pointer_mut(path).unwrap() = bad;
            assert!(parse_attempt(&d).is_err(), "{path}");
        }
        let mut d = site();
        d["trial"]["segments"][1]["adv"] = json!("evil:../x");
        assert!(parse_attempt(&d).is_err());
    }

    /// Мини-читатель NBT для теста: имена полей верхнего уровня и значения нужных.
    fn read_tag(b: &[u8], i: &mut usize, id: u8, path: &str, out: &mut Vec<(String, String)>) {
        let u16_at = |i: &mut usize| { let v = u16::from_be_bytes([b[*i], b[*i + 1]]) as usize; *i += 2; v };
        match id {
            1 => { out.push((path.into(), (b[*i] as i8).to_string())); *i += 1; }
            3 => { out.push((path.into(), i32::from_be_bytes(b[*i..*i + 4].try_into().unwrap()).to_string())); *i += 4; }
            4 => { out.push((path.into(), i64::from_be_bytes(b[*i..*i + 8].try_into().unwrap()).to_string())); *i += 8; }
            8 => { let n = u16_at(i); out.push((path.into(), String::from_utf8(b[*i..*i + n].to_vec()).unwrap())); *i += n; }
            9 => { let inner = b[*i]; *i += 1; let n = i32::from_be_bytes(b[*i..*i + 4].try_into().unwrap()); *i += 4; for k in 0..n { read_tag(b, i, inner, &format!("{path}[{k}]"), out); } }
            10 => loop {
                let t = b[*i];
                *i += 1;
                if t == 0 { break; }
                let n = u16_at(i);
                let name = String::from_utf8(b[*i..*i + n].to_vec()).unwrap();
                *i += n;
                read_tag(b, i, t, &format!("{path}/{name}"), out);
            },
            _ => panic!("tag {id}"),
        }
    }

    #[test]
    fn level_dat_has_seed_survival_and_no_cheats() {
        let gz = level_dat("VORDA: тест", -42, "1.20.1", 3465, 1_000).unwrap();
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(gz.as_slice()).read_to_end(&mut raw).unwrap();
        assert_eq!(raw, level_nbt("VORDA: тест", -42, "1.20.1", 3465, 1_000));
        let (mut i, mut out) = (3usize, Vec::new());
        assert_eq!(raw[0], 10);
        read_tag(&raw, &mut i, 10, "", &mut out);
        assert_eq!(i, raw.len(), "весь файл прочитан");
        let get = |p: &str| out.iter().find(|(k, _)| k == p).map(|(_, v)| v.clone()).unwrap_or_default();
        assert_eq!(get("/Data/WorldGenSettings/seed"), "-42");
        assert_eq!(get("/Data/GameType"), "0");
        assert_eq!(get("/Data/allowCommands"), "0");
        assert_eq!(get("/Data/DataVersion"), "3465");
        assert_eq!(get("/Data/LevelName"), "VORDA: тест");
        assert_eq!(get("/Data/WorldGenSettings/dimensions/minecraft:the_nether/generator/settings"), "minecraft:nether");
        assert_eq!(get("/Data/DataPacks/Enabled[0]"), "vanilla");
    }

    #[test]
    fn world_config_and_result_files() {
        let root = std::env::temp_dir().join(format!("vorda-trial-{}", util::time_ms()));
        let layout = Layout::new(&root);
        std::fs::create_dir_all(layout.instances()).unwrap();
        let mut a = parse_attempt(&site()).unwrap();
        let dir = ensure_pack(&layout, &a).unwrap();
        assert_eq!(library::read_manifest(&dir).unwrap()["minecraft"], "1.20.1");
        std::fs::create_dir_all(dir.join("saves/trial-old")).unwrap();
        std::fs::create_dir_all(dir.join("saves/My world")).unwrap();
        a.world = create_world(&dir, &a, 5).unwrap();
        assert!(dir.join("saves").join(&a.world).join("level.dat").is_file());
        assert!(!dir.join("saves/trial-old").exists() && dir.join("saves/My world").exists(), "свои миры игрока не трогаем");
        write_config(&dir, &a).unwrap();
        let cfg: Value = serde_json::from_slice(&std::fs::read(dir.join(CONFIG)).unwrap()).unwrap();
        assert_eq!((cfg["seed"].as_str(), cfg["world"].as_str()), (Some("7351902418"), Some(a.world.as_str())));
        assert!(read_result(&dir, &a).is_none());
        std::fs::write(dir.join(RESULT), json!({"attemptId": "ta_other", "completed": true}).to_string()).unwrap();
        assert!(read_result(&dir, &a).is_none(), "чужая попытка");
        std::fs::write(dir.join(RESULT), json!({"attemptId": a.attempt_id, "completed": true, "timeMs": 800000, "splits": [], "world": {}, "sig": "ab", "key": "vtk_evil", "log": "x"}).to_string()).unwrap();
        let r = read_result(&dir, &a).unwrap();
        assert_eq!(r["key"].as_str(), Some(a.key.as_str()), "ключ — из памяти ядра");
        cleanup(&dir);
        assert!(!dir.join(CONFIG).exists() && !dir.join(RESULT).exists());
        assert_eq!(result_view(422, &json!({"error": "Сид мира не тот"})).unwrap_err(), "Сид мира не тот");
        let _ = std::fs::remove_dir_all(root);
    }
}
