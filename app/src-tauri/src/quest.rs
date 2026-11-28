//! «Задания недели» в своём мире (docs/QUESTS-PLAN.md). Лаунчер сам делает всё: берёт у сайта мир задания
//! (`POST quests/start`), ставит один раз сервер заданий — Paper 1.21.11, античит Grim и плагин «Испытания VORDA» в
//! режиме задания — и запускает его **только на 127.0.0.1** с белым списком из одного игрока. Игрок не оператор, команды
//! выключены плагином, режим игры заперт, Grim считает полёт/скорость/киллауру; анти-x-ray Paper прячет руду. Потом —
//! игра сразу на этот сервер, раз в 2 минуты отчёт мира сайту (`POST quests/progress`: числа из файлов **сервера**),
//! по выходу — последний отчёт и остановка сервера. Ворды за такие задания сайт ограничивает (15 в неделю): сервер всё же
//! на ПК игрока.
use crate::util::{self, Res};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Paper 1.21.11, сборка 132 (как на сервере испытаний, challenges/deploy/vorda-challenges.sh).
pub const PAPER_URL: &str = "https://fill-data.papermc.io/v1/objects/5ffef465eeeb5f2a3c23a24419d97c51afd7dbb4923ff42df9a3f58bba1ccfba/paper-1.21.11-132.jar";
pub const PAPER_SHA256: &str = "5ffef465eeeb5f2a3c23a24419d97c51afd7dbb4923ff42df9a3f58bba1ccfba";
/// Grim 2.3.75 с Modrinth (SHA-1 и размер — из API Modrinth; SHA-512 совпадает с сервером испытаний).
pub const GRIM_URL: &str = "https://cdn.modrinth.com/data/LJNGWSvH/versions/QNc4r5Qj/grimac-bukkit-2.3.75-1299a2a.jar";
pub const GRIM_SHA1: &str = "4dca6f6dc537c542b982435c55d4762f104e886b";
pub const GRIM_SIZE: u64 = 13_193_483;
/// Версия Minecraft сервера заданий = клиентской сборки (challenge::MINECRAFT).
pub const MINECRAFT: &str = crate::challenge::MINECRAFT;
/// Java для сервера — та же, что у игры 1.21.11.
pub const JAVA: &str = "java-runtime-delta";
/// Отчёт сайту — не чаще.
pub const REPORT_EVERY_S: u64 = 120;

/// Файл мира задания от сайта (site/lib/quests.mjs questFile) — только то, что лаунчер использует, проверенное.
#[derive(Clone, Debug, PartialEq)]
pub struct QuestFile {
    pub world_key: String,
    pub quest_id: String,
    pub week: String,
    pub slot: u32,
    pub title: String,
    pub goal: u64,
    pub seed: String,
    pub sig: String,
    pub mode: String,
    pub difficulty: String,
    pub hardcore: bool,
    pub generator: String,
    pub keep_inventory: bool,
    pub phantoms: bool,
    /// stat:<тип>:<ns>:<id> — какие числа stats.json нужны сайту
    pub track: Vec<String>,
    pub plugin_url: Option<String>,
    pub plugin_sha256: Option<String>,
    /// 26.11: закреплённая сборка задания (quest_pack.rs); нет — старый сайт, задание не запускается
    pub build: Option<crate::quest_pack::Build>,
    /// стартовый набор — выдаёт консоль сервера при первом входе в новый мир
    pub starter: Value,
}

fn word(v: &Value, max: usize, ok: impl Fn(u8) -> bool) -> Option<String> {
    let s = v.as_str()?;
    ((1..=max).contains(&s.len()) && s.bytes().all(ok)).then(|| s.to_string())
}

pub fn valid_world_key(k: &str) -> bool {
    k.len() == 35 && k.starts_with("qw_") && k[3..].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Разбор `questFile` из ответа сайта. Всё, что попадёт в файлы сервера, — по белым спискам.
pub fn parse_file(v: &Value) -> Res<QuestFile> {
    let bad = || "Сайт прислал неверный мир задания. Обнови лаунчер или попробуй позже.".to_string();
    let world_key = v["worldKey"].as_str().filter(|k| valid_world_key(k)).ok_or_else(bad)?.to_string();
    let seed = word(&v["seed"], 21, |b| b.is_ascii_digit() || b == b'-').filter(|s| s.trim_start_matches('-').len() <= 20).ok_or_else(bad)?;
    let sig = word(&v["sig"], 64, |b| b.is_ascii_hexdigit()).filter(|s| s.len() == 64).ok_or_else(bad)?;
    let week = word(&v["week"], 10, |b| b.is_ascii_digit() || b == b'-').filter(|s| s.len() == 10).ok_or_else(bad)?;
    let quest_id = word(&v["questId"], 64, |b| b.is_ascii_alphanumeric() || b"_-.".contains(&b)).ok_or_else(bad)?;
    let s = &v["settings"];
    let difficulty = match s["difficulty"].as_str() {
        Some("hard") => "hard",
        Some("normal") | None => "normal",
        _ => return Err(bad()),
    };
    let generator = match s["generator"].as_str().unwrap_or("minecraft:normal") {
        g @ ("minecraft:normal" | "minecraft:flat" | "minecraft:amplified" | "minecraft:large_biomes") => g,
        _ => return Err(bad()),
    };
    if s["allowCommands"].as_bool() == Some(true) || s["gameMode"].as_str().is_some_and(|m| m != "survival") {
        return Err(bad());
    }
    let mode = match v["mode"].as_str() {
        Some(m @ ("light" | "vanilla" | "hardcore")) => m,
        None => "vanilla",
        _ => return Err(bad()),
    };
    let track = v["track"].as_array().map(|a| a.iter().filter_map(|t| t.as_str()).filter(|t| stat_key(t).is_some()).take(64).map(str::to_string).collect()).unwrap_or_default();
    let plugin = &v["server"]["plugin"];
    let plugin_url = plugin["url"].as_str().filter(|u| plugin_url_ok(u)).map(str::to_string);
    let plugin_sha256 = word(&plugin["sha256"], 64, |b| b.is_ascii_hexdigit()).filter(|s| s.len() == 64).map(|s| s.to_ascii_lowercase());
    Ok(QuestFile {
        world_key,
        quest_id,
        week,
        slot: v["slot"].as_u64().filter(|s| *s < 16).unwrap_or(0) as u32,
        title: util::clean_text(v["title"].as_str().unwrap_or("Задание недели"), 120),
        goal: v["goal"].as_u64().unwrap_or(1).max(1),
        seed,
        sig,
        mode: mode.into(),
        difficulty: difficulty.into(),
        hardcore: s["hardcore"].as_bool().unwrap_or(false) || mode == "hardcore",
        generator: generator.into(),
        keep_inventory: s["keepInventory"].as_bool().unwrap_or(false) && mode == "light",
        phantoms: s["insomnia"].as_bool().unwrap_or(true),
        track,
        plugin_url: plugin_url.filter(|_| plugin_sha256.is_some()),
        plugin_sha256,
        build: if v["pack"]["build"].is_object() { Some(crate::quest_pack::parse_build(&v["pack"]["build"])?) } else { None },
        starter: v["starter"].as_array().map(|a| Value::Array(a.iter().take(8).cloned().collect())).unwrap_or(Value::Null),
    })
}

/// Плагин — только с playvorda.ru по https.
pub fn plugin_url_ok(url: &str) -> bool {
    url.strip_prefix("https://playvorda.ru/").is_some_and(|rest| !rest.is_empty() && rest.len() < 200 && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b"/_-.".contains(&b)) && !rest.contains(".."))
}

/// `stat:<тип>:<ns>:<id>` → (`minecraft:<тип>`, `<ns>:<id>`).
pub fn stat_key(track: &str) -> Option<(String, String)> {
    let rest = track.strip_prefix("stat:")?;
    let (kind, id) = rest.split_once(':')?;
    let ok_kind = ["mined", "killed", "crafted", "used", "picked_up", "custom", "killed_by", "broken"].contains(&kind);
    let ok_id = id.contains(':') && id.len() <= 160 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_:./-".contains(&b));
    (ok_kind && ok_id).then(|| (format!("minecraft:{kind}"), id.to_string()))
}

// ---------------------------------------------------------------------------------------------------------------
// Файлы сервера.

/// server.properties: только 127.0.0.1, офлайн-вход (сервер виден лишь этому ПК), белый список, без команд и RCON.
pub fn server_properties(q: &QuestFile, port: u16) -> String {
    let lines = [
        "# VORDA: сервер задания недели. Файл пишет лаунчер перед каждым запуском — правки не сохранятся.".to_string(),
        "server-ip=127.0.0.1".into(),
        format!("server-port={port}"),
        "online-mode=false".into(),
        "white-list=true".into(),
        "enforce-whitelist=true".into(),
        "max-players=1".into(),
        format!("level-name={}", q.world_key),
        format!("level-seed={}", q.seed),
        format!("level-type={}", q.generator),
        "generate-structures=true".into(),
        "gamemode=survival".into(),
        "force-gamemode=true".into(),
        format!("difficulty={}", q.difficulty),
        format!("hardcore={}", q.hardcore),
        "allow-flight=false".into(),
        "enable-command-block=false".into(),
        "op-permission-level=0".into(),
        "function-permission-level=2".into(),
        "enable-rcon=false".into(),
        "enable-query=false".into(),
        "enable-status=true".into(),
        "spawn-protection=0".into(),
        "pvp=true".into(),
        "view-distance=10".into(),
        "simulation-distance=8".into(),
        "motd=VORDA · задание недели".into(),
        "enforce-secure-profile=false".into(),
        "prevent-proxy-connections=false".into(),
        "sync-chunk-writes=false".into(),
    ];
    lines.join("\n") + "\n"
}

/// quest.json для плагина (QuestMode.java).
pub fn plugin_config(q: &QuestFile, player: &str) -> Value {
    json!({"worldKey": q.world_key, "player": player, "mode": q.mode, "keepInventory": q.keep_inventory, "phantoms": q.phantoms, "hardcore": q.hardcore})
}

/// whitelist.json: один игрок (офлайн-UUID, как его видит сервер).
pub fn whitelist(player: &str) -> Value {
    json!([{"uuid": crate::game_accounts::offline_uuid(player), "name": player}])
}

/// Наказания Grim: никого не выкидывать, а сообщать плагину (`vordaflag`), который считает срабатывания.
pub const GRIM_PUNISHMENTS: &str = r#"# VORDA: Grim сообщает о срабатываниях плагину заданий (он считает их для сайта). Файл пишет лаунчер.
Punishments:
  Simulation:
    remove-violations-after: 300
    checks:
      - "Simulation"
      - "GroundSpoof"
      - "Timer"
      - "TimerLimit"
      - "NoFall"
      - "Phase"
    commands:
      - "5:5 vordaflag %player% %check_name%"
  Knockback:
    remove-violations-after: 300
    checks:
      - "Velocity"
    commands:
      - "5:5 vordaflag %player% %check_name%"
  Combat:
    remove-violations-after: 300
    checks:
      - "Reach"
      - "Hitbox"
      - "Killaura"
      - "Aim"
    commands:
      - "3:3 vordaflag %player% %check_name%"
  Movement:
    remove-violations-after: 300
    checks:
      - "Fly"
      - "Speed"
      - "NoSlow"
      - "Elytra"
    commands:
      - "5:5 vordaflag %player% %check_name%"
  Building:
    remove-violations-after: 300
    checks:
      - "FastBreak"
      - "Scaffold"
      - "MultiInteract"
    commands:
      - "5:5 vordaflag %player% %check_name%"
"#;

/// Анти-x-ray Paper: руду, которую игрок не может видеть, сервер подменяет — x-ray показывает мусор.
pub const PAPER_WORLD_DEFAULTS: &str = "# VORDA: анти-x-ray для миров заданий (файл пишет лаунчер, если его нет).\nanticheat:\n  anti-xray:\n    enabled: true\n    engine-mode: 2\n";

// ---------------------------------------------------------------------------------------------------------------
// Отчёт мира: числа из файлов сервера (world/stats, world/advancements) + флаги плагина.

const KM_KEYS: &[&str] = &[
    "minecraft:walk_one_cm", "minecraft:sprint_one_cm", "minecraft:swim_one_cm", "minecraft:boat_one_cm", "minecraft:horse_one_cm",
    "minecraft:aviate_one_cm", "minecraft:minecart_one_cm", "minecraft:strider_one_cm", "minecraft:climb_one_cm", "minecraft:walk_under_water_one_cm",
    "minecraft:crouch_one_cm", "minecraft:walk_on_water_one_cm", "minecraft:pig_one_cm", "minecraft:fly_one_cm", "minecraft:happy_ghast_one_cm",
];

fn num(v: &Value) -> u64 {
    v.as_u64().or_else(|| v.as_f64().filter(|f| *f >= 0.0).map(|f| f as u64)).unwrap_or(0).min(2_000_000_000)
}

/// stats/<uuid>.json + advancements/<uuid>.json → `stats` отчёта (форма site/lib/quests-v2.mjs cleanStats).
pub fn stats_of(stats: &Value, advancements: &Value, track: &[String]) -> Value {
    let s = &stats["stats"];
    let custom = &s["minecraft:custom"];
    let sum = |group: &str| s[group].as_object().map(|m| m.values().map(num).sum::<u64>()).unwrap_or(0);
    let cm: u64 = KM_KEYS.iter().map(|k| num(&custom[*k])).sum();
    let killed = &s["minecraft:killed"];
    let mut raw: Map<String, Value> = Map::new();
    for t in track {
        if let Some((group, id)) = stat_key(t) {
            let entry = raw.entry(group.clone()).or_insert_with(|| json!({}));
            entry[id.as_str()] = json!(num(&s[group.as_str()][id.as_str()]));
        }
    }
    let ids: BTreeSet<String> = advancements
        .as_object()
        .map(|m| {
            m.iter()
                .filter(|(k, v)| k.contains(':') && !k.contains(":recipes/") && v["done"].as_bool() == Some(true) && k.len() <= 190)
                .map(|(k, _)| k.clone())
                .take(2000)
                .collect()
        })
        .unwrap_or_default();
    json!({
        "playTicks": num(&custom["minecraft:play_time"]),
        "mined": sum("minecraft:mined"),
        "mobKills": num(&custom["minecraft:mob_kills"]),
        "km": (cm as f64 / 100_000.0 * 1000.0).round() / 1000.0,
        "deaths": num(&custom["minecraft:deaths"]),
        "bosses": {
            "dragon": num(&killed["minecraft:ender_dragon"]),
            "wither": num(&killed["minecraft:wither"]),
            "warden": num(&killed["minecraft:warden"]),
            "elderGuardian": num(&killed["minecraft:elder_guardian"]),
        },
        "advancementIds": ids,
        "raw": raw,
    })
}

/// Флаги плагина (flags-<ключ>.json) → блок `mod` отчёта: только известные поля.
pub fn mod_flags(flags: &Value) -> Value {
    json!({
        "cheats": false,
        "lanCheats": false,
        "commands": false,
        "gameModeChanged": flags["gameModeChanged"].as_bool().unwrap_or(false),
        "armorWorn": flags["armorWorn"].as_bool().unwrap_or(false),
        "anticheat": num(&flags["anticheat"]).min(1_000_000),
    })
}

/// Весь отчёт `POST quests/progress`.
pub fn report(q: &QuestFile, player: &str, stats: Value, flags: Value, game_seconds: u64, fingerprint: Option<&str>) -> Value {
    let uuid = crate::game_accounts::offline_uuid(player).replace('-', "");
    let difficulty = if q.difficulty == "hard" { 3 } else { 2 };
    let preset = (q.generator != "minecraft:normal").then(|| q.generator.clone());
    json!({
        "worldKey": q.world_key,
        "marker": {"worldKey": q.world_key, "questId": q.quest_id, "week": q.week, "seed": q.seed, "sig": q.sig},
        "level": {"seed": q.seed, "gameType": 0, "difficulty": difficulty, "allowCommands": false, "hardcore": q.hardcore, "preset": preset, "keepInventory": q.keep_inventory},
        "mod": flags,
        "modsFingerprint": fingerprint,
        "mcUuid": uuid,
        "stats": stats,
        "gameSeconds": game_seconds.min(3600 * 24 * 8),
    })
}

/// Читает файлы мира на сервере и собирает отчёт.
pub fn read_report(server_dir: &Path, q: &QuestFile, player: &str, game_seconds: u64, fingerprint: Option<&str>) -> Res<Value> {
    let uuid = crate::game_accounts::offline_uuid(player);
    let world = server_dir.join("worlds").join(&q.world_key);
    let read = |p: PathBuf| util::read_json::<Value>(&p, 8 * 1024 * 1024).ok().flatten().unwrap_or(Value::Null);
    let stats = read(world.join("stats").join(format!("{uuid}.json")));
    let adv = read(world.join("advancements").join(format!("{uuid}.json")));
    let flags = read(server_dir.join("plugins").join("VordaChallenges").join(format!("flags-{}.json", q.world_key)));
    Ok(report(q, player, stats_of(&stats, &adv, &q.track), mod_flags(&flags), game_seconds, fingerprint))
}

/// Ответ сайта на отчёт → кратко для интерфейса.
pub fn progress_view(reply: &Value) -> Value {
    let mut v = json!({
        "progress": num(&reply["progress"]),
        "goal": num(&reply["goal"]).max(1),
        "done": reply["done"].as_bool().unwrap_or(false),
        "status": util::clean_text(reply["status"].as_str().unwrap_or(""), 20),
    });
    if let Some(r) = reply["pauseReason"].as_str() {
        v["pauseReason"] = json!(util::clean_text(r, 300));
        v["canRestart"] = json!(reply["canRestart"].as_bool().unwrap_or(false));
    }
    v
}

// ---------------------------------------------------------------------------------------------------------------
// Ход задания для интерфейса (событие `vorda:quest`).

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub slot: u32,
    pub title: String,
    pub mode: String,
    /// preparing | server | playing | finished | failed
    pub phase: String,
    /// что сейчас делаем: «Скачиваем сервер заданий…»
    pub step: String,
    pub progress: Option<Value>,
    pub error: Option<String>,
    /// нужно согласие с EULA Minecraft (сервер без него не запустится)
    pub need_eula: bool,
}

static CURRENT: Mutex<Option<Run>> = Mutex::new(None);

fn slot() -> std::sync::MutexGuard<'static, Option<Run>> {
    CURRENT.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn current() -> Option<Run> {
    slot().clone()
}

pub fn busy() -> bool {
    current().is_some_and(|r| r.phase != "finished" && r.phase != "failed")
}

pub fn view(r: &Run) -> Value {
    let mut v = json!({"slot": r.slot, "title": r.title, "mode": r.mode, "phase": r.phase, "step": r.step});
    if let Some(p) = &r.progress {
        v["progress"] = p.clone();
    }
    if let Some(e) = &r.error {
        v["error"] = json!(e);
    }
    if r.need_eula {
        v["needEula"] = json!(true);
    }
    v
}

pub fn begin(slot_no: u32) -> Run {
    let r = Run { slot: slot_no, phase: "preparing".into(), step: "Берём мир задания у VORDA…".into(), ..Run::default() };
    *slot() = Some(r.clone());
    r
}

pub fn update(change: impl FnOnce(&mut Run)) -> Option<Run> {
    let mut s = slot();
    let r = s.as_mut()?;
    change(r);
    Some(r.clone())
}

pub fn fail(error: &str) -> Option<Run> {
    update(|r| {
        r.phase = "failed".into();
        r.error = Some(util::clean_text(error, 400));
    })
}

// ---------------------------------------------------------------------------------------------------------------
// Установка и запуск сервера.

pub fn server_dir(data_root: &Path) -> PathBuf {
    data_root.join("quest-server")
}

/// Согласие с EULA Minecraft уже есть (игрок нажал «Принимаю» в лаунчере)?
pub fn eula_accepted(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("eula.txt")).is_ok_and(|t| t.lines().any(|l| l.trim() == "eula=true"))
}

pub fn accept_eula(dir: &Path) -> Res<()> {
    std::fs::create_dir_all(dir).map_err(|_| "Не удалось создать папку сервера заданий.")?;
    let text = format!("# Игрок принял EULA Minecraft (https://aka.ms/MinecraftEULA) в лаунчере VORDA {}\neula=true\n", util::iso_now());
    std::fs::write(dir.join("eula.txt"), text).map_err(|_| "Не удалось сохранить согласие с EULA.".into())
}

/// Пишет файлы запуска: server.properties, белый список, пустые ops, quest.json плагина, конфиги Grim и Paper
/// (последние — только если их ещё нет: Grim и Paper дописывают свои ключи сами).
pub fn write_files(dir: &Path, q: &QuestFile, player: &str, port: u16) -> Res<()> {
    let err = |_| "Не удалось подготовить файлы сервера заданий.".to_string();
    for sub in ["plugins/VordaChallenges", "plugins/GrimAC", "config", "worlds"] {
        std::fs::create_dir_all(dir.join(sub)).map_err(err)?;
    }
    std::fs::write(dir.join("server.properties"), server_properties(q, port)).map_err(err)?;
    util::write_json(&dir.join("whitelist.json"), &whitelist(player))?;
    util::write_json(&dir.join("ops.json"), &json!([]))?;
    util::write_json(&dir.join("plugins/VordaChallenges/quest.json"), &plugin_config(q, player))?;
    let punish = dir.join("plugins/GrimAC/punishments.yml");
    std::fs::write(&punish, GRIM_PUNISHMENTS).map_err(err)?;
    let paper = dir.join("config/paper-world-defaults.yml");
    if !paper.exists() {
        std::fs::write(&paper, PAPER_WORLD_DEFAULTS).map_err(err)?;
    }
    Ok(())
}

/// Миры прошлых недель: старше 15 дней — удалить (кроме текущего).
pub fn prune_worlds(dir: &Path, keep: &str) {
    let Ok(list) = std::fs::read_dir(dir.join("worlds")) else { return };
    let limit = std::time::Duration::from_secs(15 * 86_400);
    for e in list.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name == keep || !valid_world_key(&name) {
            continue;
        }
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > limit);
        if old && std::fs::symlink_metadata(e.path()).is_ok_and(|m| m.is_dir()) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Свободный порт на 127.0.0.1.
pub fn free_port() -> Res<u16> {
    let l = std::net::TcpListener::bind(("127.0.0.1", 0)).map_err(|_| "Не удалось выбрать порт для сервера заданий.")?;
    Ok(l.local_addr().map_err(|_| "Не удалось выбрать порт для сервера заданий.")?.port())
}

/// Отпечаток папки `mods` клиентской сборки: имена jar по алфавиту (Nexus не в счёт — он обновляется сам).
/// Сайт закрепляет его при первом отчёте мира: подложить x-ray-мод посреди задания — пауза «набор модов отличается».
pub fn mods_fingerprint(game_dir: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    let mut names: Vec<String> = std::fs::read_dir(game_dir.join("mods"))
        .ok()?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_ascii_lowercase())
        .filter(|n| n.ends_with(".jar") && !n.contains("nexus"))
        .collect();
    names.sort();
    let mut h = Sha256::new();
    h.update(b"vorda-quest-mods/1\n");
    for n in &names {
        h.update(n.as_bytes());
        h.update(b"\n");
    }
    Some(format!("{:x}", h.finalize()))
}

/// Строка журнала Paper «Done (12.3s)! For help…» — сервер готов принимать игрока.
pub fn ready_line(line: &str) -> bool {
    line.contains("Done (") && line.contains(")!")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file() -> Value {
        json!({"worldKey": format!("qw_{}", "A".repeat(32)), "questId": "boss-ender_dragon-1", "week": "2026-11-23", "slot": 3, "title": "Победи Эндер-дракона",
            "goal": 1, "seed": "-123456789", "sig": "b".repeat(64), "mode": "light",
            "settings": {"gameMode": "survival", "difficulty": "normal", "allowCommands": false, "generator": "minecraft:normal", "hardcore": false, "keepInventory": true, "insomnia": false},
            "track": ["stat:killed:minecraft:ender_dragon", "stat:evil", "stat:custom:../x"],
            "server": {"kind": "local", "plugin": {"url": "https://playvorda.ru/dl/quest-server/vorda-challenges.jar", "sha256": "C".repeat(64)}}})
    }

    #[test]
    fn quest_file_carries_the_pinned_build() {
        // «VORDA Выживание» без модов: эталон — отпечаток пустого набора (та же формула, что у сайта)
        let empty = crate::quest_pack::fingerprint(&Default::default());
        let build = json!({"id": "vorda-survival", "version": "2026.11.26", "name": "VORDA Выживание", "minecraft": "1.21.11", "loader": "fabric",
            "loaderVersion": "0.20.1", "server": {"kind": "paper"}, "files": [], "fingerprint": empty});
        let mut v = file();
        assert!(parse_file(&v).unwrap().build.is_none(), "старый сайт без сборки — задание не запустится (ядро скажет «обнови»)");
        v["pack"] = json!({"id": "vorda-survival", "build": build});
        v["starter"] = json!([{"item": "minecraft:bread", "count": 4}]);
        let q = parse_file(&v).unwrap();
        assert_eq!(q.build.as_ref().unwrap().fingerprint, empty);
        assert_eq!(crate::quest_pack::starter_commands(&q.starter, "Steve_1"), vec!["give Steve_1 minecraft:bread 4"]);
        // подменённая сборка (чужой хост) — весь файл мира отвергается
        v["pack"]["build"]["files"] = json!([{"path": "mods/x.jar", "url": "https://evil.example/x.jar", "sha1": "a".repeat(40), "size": 1}]);
        assert!(parse_file(&v).is_err());
    }

    #[test]
    fn quest_file_is_checked() {
        let q = parse_file(&file()).unwrap();
        assert_eq!((q.mode.as_str(), q.keep_inventory, q.phantoms, q.hardcore), ("light", true, false, false));
        assert_eq!(q.track, vec!["stat:killed:minecraft:ender_dragon".to_string()]);
        assert_eq!(q.plugin_sha256.as_deref(), Some("c".repeat(64).as_str()));
        for (key, value) in [("worldKey", json!("../x")), ("seed", json!("1; rm")), ("mode", json!("creative"))] {
            let mut f = file();
            f[key] = value;
            assert!(parse_file(&f).is_err(), "{key}");
        }
        let mut cheats = file();
        cheats["settings"]["allowCommands"] = json!(true);
        assert!(parse_file(&cheats).is_err());
        let mut evil = file();
        evil["server"]["plugin"]["url"] = json!("https://evil.example/p.jar");
        assert_eq!(parse_file(&evil).unwrap().plugin_url, None);
        assert!(!plugin_url_ok("https://playvorda.ru.evil.com/x.jar"));
        assert!(!plugin_url_ok("https://playvorda.ru/../x.jar"));
        // keepInventory — только в лёгком мире
        let mut vanilla = file();
        vanilla["mode"] = json!("vanilla");
        assert!(!parse_file(&vanilla).unwrap().keep_inventory);
        let mut hc = file();
        hc["mode"] = json!("hardcore");
        assert!(parse_file(&hc).unwrap().hardcore);
    }

    #[test]
    fn server_is_local_and_without_commands() {
        let q = parse_file(&file()).unwrap();
        let p = server_properties(&q, 40123);
        for line in ["server-ip=127.0.0.1", "server-port=40123", "white-list=true", "enforce-whitelist=true", "enable-command-block=false", "enable-rcon=false", "force-gamemode=true", "allow-flight=false", "level-seed=-123456789"] {
            assert!(p.lines().any(|l| l == line), "{line}");
        }
        let cfg = plugin_config(&q, "Steve");
        assert_eq!(cfg["keepInventory"], true);
        assert_eq!(whitelist("Steve")[0]["uuid"], crate::game_accounts::offline_uuid("Steve"));
        assert!(GRIM_PUNISHMENTS.contains("vordaflag %player% %check_name%"));
        assert!(ready_line("[12:00:01 INFO]: Done (8.123s)! For help, type \"help\""));
        assert!(!ready_line("Preparing level"));
        assert!(free_port().unwrap() > 0);
    }

    #[test]
    fn report_is_built_from_server_files() {
        let q = parse_file(&file()).unwrap();
        let stats = json!({"stats": {
            "minecraft:custom": {"minecraft:play_time": 72000, "minecraft:mob_kills": 12, "minecraft:deaths": 1, "minecraft:walk_one_cm": 150000, "minecraft:sprint_one_cm": 50000},
            "minecraft:mined": {"minecraft:stone": 40, "minecraft:dirt": 2},
            "minecraft:killed": {"minecraft:ender_dragon": 1, "minecraft:zombie": 5}}});
        let adv = json!({"minecraft:story/root": {"done": true}, "minecraft:recipes/misc/x": {"done": true}, "minecraft:end/kill_dragon": {"done": true}, "minecraft:story/mine_diamond": {"done": false}, "DataVersion": 4000});
        let s = stats_of(&stats, &adv, &q.track);
        assert_eq!((s["playTicks"].as_u64(), s["mined"].as_u64(), s["mobKills"].as_u64(), s["deaths"].as_u64()), (Some(72000), Some(42), Some(12), Some(1)));
        assert_eq!(s["km"], 2.0);
        assert_eq!(s["bosses"]["dragon"], 1);
        assert_eq!(s["advancementIds"], json!(["minecraft:end/kill_dragon", "minecraft:story/root"]));
        assert_eq!(s["raw"], json!({"minecraft:killed": {"minecraft:ender_dragon": 1}}));
        let flags = mod_flags(&json!({"gameModeChanged": true, "anticheat": 3, "evil": 1}));
        assert_eq!(flags, json!({"cheats": false, "lanCheats": false, "commands": false, "gameModeChanged": true, "armorWorn": false, "anticheat": 3}));
        let r = report(&q, "Steve", s, flags, 3700, Some(&"f".repeat(64)));
        assert_eq!(r["marker"]["sig"], "b".repeat(64));
        assert_eq!(r["level"]["difficulty"], 2);
        assert_eq!(r["level"]["keepInventory"], true);
        assert_eq!(r["mcUuid"].as_str().unwrap().len(), 32);
        // пустые файлы (сервер ещё не сохранил) — нули, а не ошибка
        let empty = stats_of(&Value::Null, &Value::Null, &q.track);
        assert_eq!(empty["playTicks"], 0);
    }

    #[test]
    fn run_state_and_eula() {
        begin(2);
        assert!(busy());
        let r = fail("x").unwrap();
        assert_eq!(view(&r)["phase"], "failed");
        assert!(!busy());
        let dir = std::env::temp_dir().join(format!("vorda-quest-{}", util::time_ms()));
        assert!(!eula_accepted(&dir));
        accept_eula(&dir).unwrap();
        assert!(eula_accepted(&dir));
        let q = parse_file(&file()).unwrap();
        write_files(&dir, &q, "Steve", 40000).unwrap();
        assert!(dir.join("plugins/VordaChallenges/quest.json").is_file());
        assert_eq!(std::fs::read_to_string(dir.join("ops.json")).unwrap().trim(), "[]");
        let _ = std::fs::remove_dir_all(dir);
        assert_eq!(progress_view(&json!({"progress": 3, "goal": 10, "done": false, "status": "paused", "pauseReason": "Задание на паузе", "canRestart": true}))["canRestart"], true);
    }
}
