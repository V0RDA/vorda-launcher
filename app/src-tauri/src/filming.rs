//! «VORDA Съёмка» (04.12, владелец: «подготовь сборки, там строение и т. д.; я просто включу запись, а ты потом всё
//! обрежешь; дай мне cmd»). Ролик 7 «Когда нашёл нормальный лаунчер и зовёшь друга» — docs/video/SHOTLIST-7-drug.md,
//! памятка — docs/video/СЪЁМКА-ПАМЯТКА.md, журнал — docs/handoff/filming-kit.md.
//!
//! Файл `VORDA-Съёмка.cmd` открывает ссылку `vorda://filming` (второй ПК — `vorda://filming/friend`), лаунчер ставит
//! **обычную** сборку «VORDA Съёмка» в Библиотеку (не служебную: после игры не удаляется):
//!
//! 1. Fabric 1.21.1 + Fabric API, Sodium, Iris и Carpet (боты-актёры `/player` для дубля `vorda:take`) — `modinstall`
//!    с Modrinth (SHA-1 каждого файла сверяет загрузчик);
//! 2. шейдеры Complementary Reimagined и MakeUp Ultra Fast — с Modrinth, по SHA-1 из ответа Modrinth; включён
//!    Complementary (на втором ПК — лёгкий MakeUp), `config/iris.properties`;
//! 3. VORDA Nexus и Link — как во всех сборках (`link::nexus::want_for_pack`, Link ставит запуск);
//! 4. `options.txt` для съёмки — только если его ещё нет (свои настройки игрока не трогаем);
//! 5. мир-сцена `saves/VORDA-Semka`: свой `level.dat` 1.21.1 (суперплоский, равнины, без построек; приключение, мирно,
//!    читы, «золотой час», циклы дня и погоды выключены) и пакет данных `datapacks/vorda-scene` — его функции сами
//!    строят дом друга, поляну, деревья и метки при первом входе (`/function vorda:scene`, `vorda:reset`,
//!    `vorda:clear_hints`…). Мир создаётся один раз (дубли игрока не стираются), пакет данных обновляется всегда.
//!
//! 6. `vorda-filming.json` рядом с `level.dat`: образы ролей, танцы и камера для VORDA Nexus (режим съёмки — только в
//!    этом мире и только на ПК хозяина). `/function vorda:take` играет весь ролик ботами-актёрами по шот-листу.
//!
//! «Нарядить»: `filming_dress` надевает на свой аккаунт образ героя ролика тем же путём, что «Надеть» в Мастерской
//! (`wardrobe_sync`: сверка прав, всё не купленное отбрасывается); прежний образ запоминается и возвращается.
//!
//! Повторный запуск ссылки только доставляет недостающее. Состояние — опросом `filming_status`.
use crate::library;
use crate::net::{self, Expect, Item};
use crate::util::{self, Cancel, Res};
use flate2::write::GzEncoder;
use flate2::Compression;
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

pub const SLUG: &str = "vorda-filming";
pub const SOURCE: &str = "vorda-filming";
pub const NAME: &str = "VORDA Съёмка";
pub const MINECRAFT: &str = "1.21.1";
/// DataVersion 1.21.1 — мир создаётся сразу в формате игры, без обновления при входе.
pub const DATA_VERSION: i32 = 3955;
/// Папка мира (ASCII: имя идёт в аргумент быстрого входа `--quickPlaySingleplayer`).
pub const WORLD: &str = "VORDA-Semka";
pub const WORLD_TITLE: &str = "VORDA Съёмка";
const SEED: i64 = 20_261_204;
/// «Золотой час»: солнце низко на западе (закат — 12000).
pub const GOLDEN_HOUR: i64 = 11_700;
/// Папка пакета данных в `datapacks/` мира; в списке пакетов мира — `file/vorda-scene`.
pub const DATAPACK: &str = "vorda-scene";

/// Моды с Modrinth: id проекта и имя для экрана.
pub const MODS: &[(&str, &str)] = &[("P7dR8mSH", "Fabric API"), ("AANobbMI", "Sodium"), ("YL57xq9U", "Iris"), ("TQTTVgYE", "Carpet — боты-актёры")];
/// Образы ролей, танцы и камера дубля `vorda:take` — для VORDA Nexus, рядом с `level.dat` мира-сцены. Файл — ещё и
/// флаг: без него мод в этом мире ничего не меняет (Nexus: NexusFilming, только мир `VORDA-Semka` на ПК хозяина).
pub const FILM: &str = include_str!("filming/film.json");
pub const FILM_FILE: &str = "vorda-filming.json";
/// Шейдеры с Modrinth: id проекта и имя. Первый — для съёмки (RTX 4060 тянет), второй — лёгкий, для второго ПК.
pub const SHADERS: &[(&str, &str)] = &[("HVnmMxH1", "Complementary Reimagined"), ("izsIPI7a", "MakeUp Ultra Fast")];

/// Пакет данных сцены (исходники — `src/filming/scene/`): путь внутри пакета → текст.
pub const SCENE: &[(&str, &str)] = &[
    ("pack.mcmeta", include_str!("filming/scene/pack.mcmeta")),
    ("data/minecraft/tags/function/load.json", include_str!("filming/scene/data/minecraft/tags/function/load.json")),
    ("data/minecraft/tags/function/tick.json", include_str!("filming/scene/data/minecraft/tags/function/tick.json")),
    ("data/vorda/function/load.mcfunction", include_str!("filming/scene/data/vorda/function/load.mcfunction")),
    ("data/vorda/function/tick.mcfunction", include_str!("filming/scene/data/vorda/function/tick.mcfunction")),
    ("data/vorda/function/scene.mcfunction", include_str!("filming/scene/data/vorda/function/scene.mcfunction")),
    ("data/vorda/function/reset.mcfunction", include_str!("filming/scene/data/vorda/function/reset.mcfunction")),
    ("data/vorda/function/hints.mcfunction", include_str!("filming/scene/data/vorda/function/hints.mcfunction")),
    ("data/vorda/function/clear_hints.mcfunction", include_str!("filming/scene/data/vorda/function/clear_hints.mcfunction")),
    ("data/vorda/function/golden.mcfunction", include_str!("filming/scene/data/vorda/function/golden.mcfunction")),
    ("data/vorda/function/sunset.mcfunction", include_str!("filming/scene/data/vorda/function/sunset.mcfunction")),
    ("data/vorda/function/creative.mcfunction", include_str!("filming/scene/data/vorda/function/creative.mcfunction")),
    ("data/vorda/function/help.mcfunction", include_str!("filming/scene/data/vorda/function/help.mcfunction")),
    ("data/vorda/function/role/host.mcfunction", include_str!("filming/scene/data/vorda/function/role/host.mcfunction")),
    ("data/vorda/function/role/friend.mcfunction", include_str!("filming/scene/data/vorda/function/role/friend.mcfunction")),
    ("data/vorda/function/role/crew.mcfunction", include_str!("filming/scene/data/vorda/function/role/crew.mcfunction")),
    ("data/vorda/function/internal/origin.mcfunction", include_str!("filming/scene/data/vorda/function/internal/origin.mcfunction")),
    ("data/vorda/function/internal/join.mcfunction", include_str!("filming/scene/data/vorda/function/internal/join.mcfunction")),
    ("data/vorda/function/internal/place_me.mcfunction", include_str!("filming/scene/data/vorda/function/internal/place_me.mcfunction")),
    ("data/vorda/function/internal/crew_index.mcfunction", include_str!("filming/scene/data/vorda/function/internal/crew_index.mcfunction")),
    ("data/vorda/function/build/all.mcfunction", include_str!("filming/scene/data/vorda/function/build/all.mcfunction")),
    ("data/vorda/function/build/clear.mcfunction", include_str!("filming/scene/data/vorda/function/build/clear.mcfunction")),
    ("data/vorda/function/build/ground.mcfunction", include_str!("filming/scene/data/vorda/function/build/ground.mcfunction")),
    ("data/vorda/function/build/meadow.mcfunction", include_str!("filming/scene/data/vorda/function/build/meadow.mcfunction")),
    ("data/vorda/function/build/trees.mcfunction", include_str!("filming/scene/data/vorda/function/build/trees.mcfunction")),
    ("data/vorda/function/build/path.mcfunction", include_str!("filming/scene/data/vorda/function/build/path.mcfunction")),
    ("data/vorda/function/build/house.mcfunction", include_str!("filming/scene/data/vorda/function/build/house.mcfunction")),
    ("data/vorda/function/build/interior.mcfunction", include_str!("filming/scene/data/vorda/function/build/interior.mcfunction")),
    ("data/vorda/function/build/door.mcfunction", include_str!("filming/scene/data/vorda/function/build/door.mcfunction")),
    ("data/vorda/function/build/yard.mcfunction", include_str!("filming/scene/data/vorda/function/build/yard.mcfunction")),
    ("data/vorda/function/build/hints.mcfunction", include_str!("filming/scene/data/vorda/function/build/hints.mcfunction")),
    ("data/vorda/function/bot/is_actor.mcfunction", include_str!("filming/scene/data/vorda/function/bot/is_actor.mcfunction")),
    ("data/vorda/function/bot/join.mcfunction", include_str!("filming/scene/data/vorda/function/bot/join.mcfunction")),
    ("data/vorda/function/bot/off.mcfunction", include_str!("filming/scene/data/vorda/function/bot/off.mcfunction")),
    ("data/vorda/function/bot/legacy.mcfunction", include_str!("filming/scene/data/vorda/function/bot/legacy.mcfunction")),
    ("data/vorda/function/bot/park.mcfunction", include_str!("filming/scene/data/vorda/function/bot/park.mcfunction")),
    ("data/vorda/function/bot/spawn.mcfunction", include_str!("filming/scene/data/vorda/function/bot/spawn.mcfunction")),
    ("data/vorda/function/cam/f01.mcfunction", include_str!("filming/scene/data/vorda/function/cam/f01.mcfunction")),
    ("data/vorda/function/cam/f02.mcfunction", include_str!("filming/scene/data/vorda/function/cam/f02.mcfunction")),
    ("data/vorda/function/cam/f03.mcfunction", include_str!("filming/scene/data/vorda/function/cam/f03.mcfunction")),
    ("data/vorda/function/cam/f04.mcfunction", include_str!("filming/scene/data/vorda/function/cam/f04.mcfunction")),
    ("data/vorda/function/cam/off.mcfunction", include_str!("filming/scene/data/vorda/function/cam/off.mcfunction")),
    ("data/vorda/function/dress_friend.mcfunction", include_str!("filming/scene/data/vorda/function/dress_friend.mcfunction")),
    ("data/vorda/function/internal/origin_scores.mcfunction", include_str!("filming/scene/data/vorda/function/internal/origin_scores.mcfunction")),
    ("data/vorda/function/internal/undress.mcfunction", include_str!("filming/scene/data/vorda/function/internal/undress.mcfunction")),
    ("data/vorda/function/take.mcfunction", include_str!("filming/scene/data/vorda/function/take.mcfunction")),
    ("data/vorda/function/take/cancel.mcfunction", include_str!("filming/scene/data/vorda/function/take/cancel.mcfunction")),
    ("data/vorda/function/take/door_open.mcfunction", include_str!("filming/scene/data/vorda/function/take/door_open.mcfunction")),
    ("data/vorda/function/take/end.mcfunction", include_str!("filming/scene/data/vorda/function/take/end.mcfunction")),
    ("data/vorda/function/take/go.mcfunction", include_str!("filming/scene/data/vorda/function/take/go.mcfunction")),
    ("data/vorda/function/take/ready.mcfunction", include_str!("filming/scene/data/vorda/function/take/ready.mcfunction")),
    ("data/vorda/function/take/missing.mcfunction", include_str!("filming/scene/data/vorda/function/take/missing.mcfunction")),
    ("data/vorda/function/take/stop.mcfunction", include_str!("filming/scene/data/vorda/function/take/stop.mcfunction")),
    ("data/vorda/function/take/t010.mcfunction", include_str!("filming/scene/data/vorda/function/take/t010.mcfunction")),
    ("data/vorda/function/take/t036.mcfunction", include_str!("filming/scene/data/vorda/function/take/t036.mcfunction")),
    ("data/vorda/function/take/t040.mcfunction", include_str!("filming/scene/data/vorda/function/take/t040.mcfunction")),
    ("data/vorda/function/take/t047.mcfunction", include_str!("filming/scene/data/vorda/function/take/t047.mcfunction")),
    ("data/vorda/function/take/t062.mcfunction", include_str!("filming/scene/data/vorda/function/take/t062.mcfunction")),
    ("data/vorda/function/take/t090.mcfunction", include_str!("filming/scene/data/vorda/function/take/t090.mcfunction")),
    ("data/vorda/function/take/t092.mcfunction", include_str!("filming/scene/data/vorda/function/take/t092.mcfunction")),
    ("data/vorda/function/take/t098.mcfunction", include_str!("filming/scene/data/vorda/function/take/t098.mcfunction")),
    ("data/vorda/function/take/t108.mcfunction", include_str!("filming/scene/data/vorda/function/take/t108.mcfunction")),
    ("data/vorda/function/take/t128.mcfunction", include_str!("filming/scene/data/vorda/function/take/t128.mcfunction")),
    ("data/vorda/function/take/t137.mcfunction", include_str!("filming/scene/data/vorda/function/take/t137.mcfunction")),
    ("data/vorda/function/take/t196.mcfunction", include_str!("filming/scene/data/vorda/function/take/t196.mcfunction")),
    ("data/vorda/function/take/t200.mcfunction", include_str!("filming/scene/data/vorda/function/take/t200.mcfunction")),
    ("data/vorda/function/take/t055.mcfunction", include_str!("filming/scene/data/vorda/function/take/t055.mcfunction")),
    ("data/vorda/function/take/t059.mcfunction", include_str!("filming/scene/data/vorda/function/take/t059.mcfunction")),
    ("data/vorda/function/take/t066.mcfunction", include_str!("filming/scene/data/vorda/function/take/t066.mcfunction")),
];

// ---------- состояние ----------

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    pub id: String,
    pub title: String,
    /// pending | running | ok | fail
    pub status: String,
    pub detail: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// running | done | failed | canceled
    pub state: String,
    /// Второй ПК (`vorda://filming/friend`): лёгкие шейдеры, в окне — «жди приглашения».
    pub friend: bool,
    pub slug: String,
    pub world: String,
    pub parts: Vec<Part>,
    /// Включённые шейдеры (имя файла в shaderpacks).
    pub shader: String,
    pub error: Option<String>,
}

static STATUS: Mutex<Option<Status>> = Mutex::new(None);
static CANCEL: Mutex<Option<Cancel>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Части установки для экрана — в том порядке, в каком ставятся.
pub fn plan(friend: bool) -> Vec<Part> {
    let part = |id: &str, title: String| Part { id: id.into(), title, status: "pending".into(), detail: String::new() };
    let mut parts = vec![part("pack", format!("Сборка Fabric {MINECRAFT} + VORDA Nexus и Link"))];
    parts.extend(MODS.iter().map(|(id, title)| part(id, (*title).to_string())));
    parts.extend(SHADERS.iter().map(|(id, title)| part(id, format!("Шейдеры {title}"))));
    parts.push(part("world", if friend { "Мир-сцена (на случай, если позовёшь сам)".into() } else { "Мир-сцена «VORDA Съёмка»: дом друга, поляна, закат".into() }));
    parts
}

fn set_part(id: &str, status: &str, detail: impl Into<String>) {
    let detail = detail.into();
    if let Some(s) = lock(&STATUS).as_mut() {
        if let Some(p) = s.parts.iter_mut().find(|p| p.id == id) {
            p.status = status.into();
            p.detail = detail;
        }
    }
}

pub fn view() -> Option<Value> {
    lock(&STATUS).as_ref().and_then(|s| serde_json::to_value(s).ok())
}

fn running() -> bool {
    lock(&STATUS).as_ref().is_some_and(|s| s.state == "running")
}

// ---------- файлы сборки ----------

/// Настройки игры для съёмки: красиво, но легко (дальность 14, FOV 70), без качания камеры и смены FOV при беге,
/// без музыки, окно не встаёт на паузу при переходе в OBS. Пишется только в новую сборку.
pub fn options_txt() -> String {
    [
        format!("version:{DATA_VERSION}"),
        "lang:ru_ru".into(),
        "fov:0.0".into(),
        "fovEffectScale:0.0".into(),
        "bobView:false".into(),
        "renderDistance:14".into(),
        "simulationDistance:8".into(),
        "graphicsMode:1".into(),
        "ao:true".into(),
        "biomeBlendRadius:3".into(),
        "renderClouds:\"true\"".into(),
        "particles:0".into(),
        "entityShadows:true".into(),
        "entityDistanceScaling:1.0".into(),
        "mipmapLevels:4".into(),
        "maxFps:144".into(),
        "enableVsync:false".into(),
        "pauseOnLostFocus:false".into(),
        "showSubtitles:false".into(),
        "soundCategory_music:0.0".into(),
        "onboardAccessibility:false".into(),
        "skipMultiplayerWarning:true".into(),
        "joinedFirstServer:true".into(),
        "tutorialStep:none".into(),
        "narrator:0".into(),
    ]
    .join("\n")
        + "\n"
}

/// `config/iris.properties`: шейдеры включены, сообщения об обновлении Iris в чате нет.
pub fn iris_properties(shader: &str) -> String {
    format!("enableShaders=true\nshaderPack={shader}\ndisableUpdateMessage=true\n")
}

/// Какие шейдеры включены в `iris.properties` (если файл есть).
pub fn iris_shader(text: &str) -> Option<String> {
    text.lines().find_map(|l| l.trim().strip_prefix("shaderPack=")).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Описание сборки: имя и метка «VORDA Съёмка», Fabric 1.21.1. Чужие поля описания (если игрок что-то менял) — как были.
pub fn manifest(existing: Map<String, Value>) -> Map<String, Value> {
    let mut m = existing;
    m.insert("name".into(), json!(NAME));
    m.insert("slug".into(), json!(SLUG));
    m.insert("source".into(), json!(SOURCE));
    if m.get("minecraft").and_then(Value::as_str) != Some(MINECRAFT) || !m.get("loader").and_then(Value::as_str).is_some_and(|l| l.starts_with("fabric")) {
        m.insert("minecraft".into(), json!(MINECRAFT));
        m.insert("loader".into(), json!("fabric"));
    }
    m.insert("version".into(), json!(format!("Minecraft {MINECRAFT}")));
    m.entry("createdAt").or_insert_with(|| json!(util::iso_now()));
    m
}

// ---------- мир ----------

enum Tag {
    Byte(i8),
    Int(i32),
    Long(i64),
    Str(String),
    /// Список строк (пустой — тип End).
    Strs(Vec<String>),
    /// Список составных тегов.
    Compounds(Vec<Tag>),
    Compound(Vec<(String, Tag)>),
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    // Только символы BMP без NUL: тогда «modified UTF-8» Java совпадает с UTF-8.
    let s: String = s.chars().filter(|c| *c != '\0' && (*c as u32) < 0x10000).collect();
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
            Tag::Strs(_) | Tag::Compounds(_) => 9,
            Tag::Compound(_) => 10,
        }
    }
    fn payload(&self, out: &mut Vec<u8>) {
        match self {
            Tag::Byte(v) => out.push(*v as u8),
            Tag::Int(v) => out.extend_from_slice(&v.to_be_bytes()),
            Tag::Long(v) => out.extend_from_slice(&v.to_be_bytes()),
            Tag::Str(s) => put_str(out, s),
            Tag::Strs(items) => {
                out.push(if items.is_empty() { 0 } else { 8 });
                out.extend_from_slice(&(items.len() as i32).to_be_bytes());
                for s in items {
                    put_str(out, s);
                }
            }
            Tag::Compounds(items) => {
                out.push(if items.is_empty() { 0 } else { 10 });
                out.extend_from_slice(&(items.len() as i32).to_be_bytes());
                for t in items {
                    t.payload(out);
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

/// Слои суперплоского мира снизу вверх (от дна мира −64): трава выходит на высоту 64 — как уровень моря, облака и
/// туман выглядят привычно. Блок → толщина.
pub const LAYERS: &[(&str, i32)] = &[("minecraft:bedrock", 1), ("minecraft:stone", 124), ("minecraft:dirt", 3), ("minecraft:grass_block", 1)];

/// Несжатое NBT `level.dat` мира-сцены (1.21.1). Обычный мир: верхний мир суперплоский (равнины, трава и цветы
/// растут, построек и озёр нет — `structure_overrides` пустой), Незер и Энд — обычные. Приключение (стучать в дверь
/// можно, сломать — нельзя; друзья по VORDA Link заходят в режиме мира), мирно, читы, «золотой час», циклы дня и
/// погоды и появление мобов выключены. `initialized = 0` — точку появления выберет игра; дальше её ставит пакет данных.
pub fn level_nbt(now_ms: u64) -> Vec<u8> {
    let noise = |kind: &str, settings: &str, preset: &str| {
        c(vec![
            ("type", s(kind)),
            ("generator", c(vec![("type", s("minecraft:noise")), ("settings", s(settings)), ("biome_source", c(vec![("type", s("minecraft:multi_noise")), ("preset", s(preset))]))])),
        ])
    };
    let layers = Tag::Compounds(LAYERS.iter().map(|(block, height)| c(vec![("block", s(block)), ("height", Tag::Int(*height))])).collect());
    let flat = c(vec![
        ("type", s("minecraft:overworld")),
        (
            "generator",
            c(vec![
                ("type", s("minecraft:flat")),
                ("settings", c(vec![("biome", s("minecraft:plains")), ("features", Tag::Byte(1)), ("lakes", Tag::Byte(0)), ("layers", layers), ("structure_overrides", Tag::Strs(vec![]))])),
            ]),
        ),
    ]);
    let end = c(vec![
        ("type", s("minecraft:the_end")),
        ("generator", c(vec![("type", s("minecraft:noise")), ("settings", s("minecraft:end")), ("biome_source", c(vec![("type", s("minecraft:the_end"))]))])),
    ]);
    let dims = c(vec![("minecraft:overworld", flat), ("minecraft:the_nether", noise("minecraft:the_nether", "minecraft:nether", "minecraft:nether")), ("minecraft:the_end", end)]);
    let rule = |v: &str| s(v);
    let rules = c(vec![
        ("doDaylightCycle", rule("false")),
        ("doWeatherCycle", rule("false")),
        ("doMobSpawning", rule("false")),
        ("doPatrolSpawning", rule("false")),
        ("doTraderSpawning", rule("false")),
        ("doInsomnia", rule("false")),
        ("disableRaids", rule("true")),
        ("doFireTick", rule("false")),
        ("mobGriefing", rule("false")),
        ("fallDamage", rule("false")),
        ("keepInventory", rule("true")),
        ("announceAdvancements", rule("false")),
        ("commandBlockOutput", rule("false")),
        ("spawnRadius", rule("0")),
    ]);
    let data = c(vec![
        ("DataVersion", Tag::Int(DATA_VERSION)),
        ("version", Tag::Int(19133)),
        ("Version", c(vec![("Id", Tag::Int(DATA_VERSION)), ("Name", s(MINECRAFT)), ("Series", s("main")), ("Snapshot", Tag::Byte(0))])),
        ("LevelName", s(WORLD_TITLE)),
        ("GameType", Tag::Int(2)),
        ("Difficulty", Tag::Byte(0)),
        ("DifficultyLocked", Tag::Byte(0)),
        ("hardcore", Tag::Byte(0)),
        ("allowCommands", Tag::Byte(1)),
        ("initialized", Tag::Byte(0)),
        ("WasModded", Tag::Byte(0)),
        ("LastPlayed", Tag::Long(now_ms as i64)),
        ("Time", Tag::Long(0)),
        ("DayTime", Tag::Long(GOLDEN_HOUR)),
        ("raining", Tag::Byte(0)),
        ("rainTime", Tag::Int(1_000_000)),
        ("thundering", Tag::Byte(0)),
        ("thunderTime", Tag::Int(1_000_000)),
        ("clearWeatherTime", Tag::Int(1_000_000)),
        ("GameRules", rules),
        ("DataPacks", c(vec![("Enabled", Tag::Strs(vec!["vanilla".into(), format!("file/{DATAPACK}")])), ("Disabled", Tag::Strs(vec![]))])),
        ("WorldGenSettings", c(vec![("seed", Tag::Long(SEED)), ("generate_features", Tag::Byte(1)), ("bonus_chest", Tag::Byte(0)), ("dimensions", dims)])),
    ]);
    let mut out = vec![10];
    put_str(&mut out, "");
    c(vec![("Data", data)]).payload(&mut out);
    out
}

pub fn level_dat(now_ms: u64) -> Res<Vec<u8>> {
    let mut gz = GzEncoder::new(Vec::new(), Compression::default());
    gz.write_all(&level_nbt(now_ms)).map_err(|_| "Не удалось собрать мир-сцену.")?;
    gz.finish().map_err(|_| "Не удалось собрать мир-сцену.".into())
}

/// Мир-сцена в `saves/`: `level.dat` — только если мира ещё нет (дубли и правки игрока не стираются); пакет данных
/// сцены — всегда заново (так доезжают исправления функций). true — мир создан сейчас.
pub fn write_world(game_dir: &Path, now_ms: u64) -> Res<bool> {
    let world = game_dir.join("saves").join(WORLD);
    if std::fs::symlink_metadata(&world).is_ok_and(|m| !m.is_dir()) {
        return Err("Папка мира «VORDA Съёмка» занята файлом.".into());
    }
    std::fs::create_dir_all(&world).map_err(|_| "Не удалось создать мир-сцену.")?;
    let created = !world.join("level.dat").is_file();
    if created {
        util::atomic_write(&world.join("level.dat"), &level_dat(now_ms)?)?;
    }
    util::atomic_write(&world.join(FILM_FILE), FILM.as_bytes())?;
    let pack = world.join("datapacks").join(DATAPACK);
    if pack.exists() {
        util::remove_dir_all_retry(&pack).map_err(|_| "Не удалось обновить пакет данных сцены (закрой игру и повтори).")?;
    }
    for (path, text) in SCENE {
        let dest = pack.join(path);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|_| "Не удалось записать пакет данных сцены.")?;
        }
        util::atomic_write(&dest, text.as_bytes())?;
    }
    Ok(created)
}

// ---------- установка ----------

async fn fetch_shader(dir: &Path, project: &str, title: &str, cancel: &Cancel) -> Res<String> {
    let url = format!("https://api.modrinth.com/v2/project/{project}/version?loaders=%5B%22iris%22%5D");
    let versions: Vec<Value> = net::get_json(&url, 4 * 1024 * 1024, Some(cancel)).await?;
    let missing = || format!("Шейдеры {title} не нашлись на Modrinth.");
    let version = versions.iter().find(|v| v["version_type"] == "release").or(versions.first()).ok_or_else(missing)?;
    let file = version["files"].as_array().into_iter().flatten().find(|f| f["primary"] == true).or_else(|| version["files"].get(0)).ok_or_else(missing)?;
    let (Some(name), Some(sha1), Some(url)) = (
        file["filename"].as_str().filter(|n| util::valid_file_name(n) && n.to_ascii_lowercase().ends_with(".zip")),
        file["hashes"]["sha1"].as_str().filter(|s| util::is_hex(s, 40)),
        file["url"].as_str().filter(|u| u.starts_with("https://cdn.modrinth.com/")),
    ) else {
        return Err(format!("Modrinth прислал непонятный файл шейдеров {title}."));
    };
    let item = Item {
        urls: vec![url.to_string()],
        dest: dir.join("shaderpacks").join(name),
        expect: Expect { sha1: Some(sha1.to_string()), sha256: None, size: file["size"].as_u64().filter(|s| *s > 0) },
        label: name.to_string(),
    };
    net::download_all(vec![item], 1, cancel, Arc::new(|_, _, _, _| {})).await?;
    Ok(name.to_string())
}

/// Папка сборки и её основа (описание, настройки, Nexus, options.txt). Настройки сборки — только у новой.
pub fn prepare_dir(instances: &Path) -> Res<(PathBuf, bool)> {
    if !util::real_dir(instances) {
        std::fs::create_dir_all(instances).map_err(|_| "Папка сборок VORDA недоступна.")?;
    }
    let dir = instances.join(SLUG);
    if std::fs::symlink_metadata(&dir).is_ok_and(|m| !m.is_dir()) {
        return Err("Папка сборки «VORDA Съёмка» занята файлом.".into());
    }
    let fresh = !dir.join(library::MANIFEST).is_file();
    for folder in ["mods", "saves", "config", "shaderpacks", ".vorda"] {
        std::fs::create_dir_all(dir.join(folder)).map_err(|_| "Не удалось создать сборку «VORDA Съёмка».")?;
    }
    let existing = if fresh { Map::new() } else { library::read_manifest(&dir).unwrap_or_default() };
    library::write_manifest(&dir, &manifest(existing))?;
    if fresh {
        // Автонастройка снизила бы дальность и графику, а бустер меняет моды — для съёмки оба выключены; Link включён.
        library::save_settings(&dir, &json!({"gameTuning": "off", "boost": "off", "link": "on"}))?;
    }
    crate::link::nexus::want_for_pack(&dir)?;
    if !dir.join("options.txt").exists() {
        util::atomic_write(&dir.join("options.txt"), options_txt().as_bytes())?;
    }
    Ok((dir, fresh))
}

async fn install(core: Arc<crate::Core>, friend: bool, cancel: Cancel) -> Res<()> {
    let instances = core.layout()?.instances();
    set_part("pack", "running", "");
    let (dir, fresh) = tokio::task::spawn_blocking(move || prepare_dir(&instances)).await.map_err(|_| "Установка прервалась.")??;
    set_part("pack", "ok", if fresh { "Сборка создана" } else { "Сборка уже была — доставляем недостающее" });

    for (project, title) in MODS {
        cancel.check()?;
        set_part(project, "running", "Скачиваем с Modrinth");
        let r = crate::modinstall::install(&dir, crate::modinstall::ModSource::Modrinth { project_id: (*project).into() }, &core.accounts, &cancel).await;
        match r {
            Ok(r) if r.ok || !r.added.is_empty() || !r.skipped.is_empty() => set_part(project, "ok", if r.added.is_empty() { "Уже стоит" } else { "Установлен, файл сверен" }),
            Ok(r) => {
                set_part(project, "fail", r.message.clone());
                return Err(format!("{title} не встал: {}", r.message));
            }
            Err(e) => {
                set_part(project, "fail", e.clone());
                return Err(format!("{title} не встал: {e}"));
            }
        }
    }

    let mut names = Vec::new();
    for (project, title) in SHADERS {
        cancel.check()?;
        set_part(project, "running", "Скачиваем с Modrinth");
        match fetch_shader(&dir, project, title, &cancel).await {
            Ok(name) => {
                set_part(project, "ok", "Скачаны, файл сверен");
                names.push(name);
            }
            Err(e) => {
                set_part(project, "fail", e.clone());
                return Err(e);
            }
        }
    }
    // Включаем шейдеры: на ПК съёмки — Complementary, на втором ПК — лёгкие MakeUp. Если игрок уже выбрал другие
    // шейдеры, которые лежат в shaderpacks, — его выбор остаётся.
    let iris = dir.join("config").join("iris.properties");
    let chosen = std::fs::read_to_string(&iris).ok().as_deref().and_then(iris_shader).filter(|n| dir.join("shaderpacks").join(n).exists());
    let shader = match chosen {
        Some(n) => n,
        None => {
            let pick = names.get(if friend { 1 } else { 0 }).or(names.first()).cloned().unwrap_or_default();
            util::atomic_write(&iris, iris_properties(&pick).as_bytes())?;
            pick
        }
    };

    cancel.check()?;
    set_part("world", "running", "Создаём мир и пакет данных сцены");
    let d = dir.clone();
    let created = tokio::task::spawn_blocking(move || write_world(&d, util::time_ms())).await.map_err(|_| "Установка прервалась.")??;
    set_part("world", "ok", if created { "Мир создан — сцена построится сама при первом входе" } else { "Мир уже был — обновлены функции сцены" });
    if let Some(st) = lock(&STATUS).as_mut() {
        st.shader = shader;
    }
    Ok(())
}

/// Начать (или повторить) установку. Ошибка — если уже идёт или сборка сейчас запущена.
pub fn start(core: Arc<crate::Core>, friend: bool) -> Res<Value> {
    if running() {
        return Ok(view().unwrap_or(Value::Null));
    }
    if core.game.running_slug().as_deref() == Some(SLUG) {
        return Err("Сначала закрой игру «VORDA Съёмка» — сборку обновляют, пока она не запущена.".into());
    }
    let cancel = Cancel::new();
    *lock(&CANCEL) = Some(cancel.clone());
    *lock(&STATUS) = Some(Status { state: "running".into(), friend, slug: SLUG.into(), world: WORLD.into(), parts: plan(friend), shader: String::new(), error: None });
    tauri::async_runtime::spawn(async move {
        let result = install(core, friend, cancel.clone()).await;
        if let Some(st) = lock(&STATUS).as_mut() {
            match result {
                Ok(()) => st.state = "done".into(),
                Err(_) if cancel.is_canceled() => st.state = "canceled".into(),
                Err(e) => {
                    st.state = "failed".into();
                    st.error = Some(e);
                    for p in st.parts.iter_mut().filter(|p| p.status == "running") {
                        p.status = "fail".into();
                    }
                }
            }
        }
    });
    Ok(view().unwrap_or(Value::Null))
}

// ---------- «Нарядить»: образ героя ролика на свой аккаунт ----------

/// Что надевается на свой аккаунт для ролика (слоты Мастерской; скин и остальное остаются как были). Те же вещи носит
/// роль «ты» в film.json. Не купленное отбросит сверка прав — как у «Надеть» в Мастерской.
pub const HERO: &[(&str, &str)] = &[("wings", "angel-gold"), ("hat", "royal"), ("aura", "sun-rays"), ("pet", "phoenix-chick"), ("cape", "none")];
/// Образ до «Нарядить» (в профиле лаунчера): «Вернуть мой образ» кладёт его обратно.
const BEFORE: &str = "filming-look-before.json";
/// Последний сохранённый образ и Skin+ (файлы wardrobe.rs: `STATE`, `SKINPLUS_STATE`).
const SAVED: &str = "wardrobe.json";
const SAVED_SKINPLUS: &str = "skinplus.json";

/// Образ «как у нового игрока» (modLook(DEFAULT_LOOK) Мастерской): скин аккаунта, ничего не надето.
fn default_wardrobe() -> Value {
    json!({"version": 1, "skin": "explorer", "hat": "none", "cape": "none", "emote": "Idle", "model": "default", "aura": "none",
        "extended": {"hat": "none", "hair": "none", "face": "none", "ears": "none", "body": "none", "cape": "none", "wings": "none", "pet": "none", "aura": "none", "emote": "Idle", "skin": "account"}})
}

/// Образ для мода с вещами героя поверх `saved`. Поля старых модов (hat, cape, aura) — «none»: вещей героя там нет.
pub fn dressed(saved: &Value) -> Value {
    let mut w = if saved.get("version").is_some() && saved.is_object() { saved.clone() } else { default_wardrobe() };
    if !w["extended"].is_object() {
        w["extended"] = json!({});
    }
    for (slot, id) in HERO {
        w["extended"][*slot] = json!(id);
    }
    for legacy in ["hat", "cape", "aura"] {
        w[legacy] = json!("none");
    }
    w
}

fn read_value(path: &Path) -> Option<Value> {
    util::read_json::<Value>(path, 256 * 1024).ok().flatten()
}

/// Надет ли сейчас образ ролика (есть что вернуть).
pub fn is_dressed(profile: &Path) -> bool {
    profile.join(BEFORE).is_file()
}

#[tauri::command]
pub async fn filming_dress(core: CoreState<'_>, on: bool) -> Res<Value> {
    let profile = core.profile.clone();
    let before_file = profile.join(BEFORE);
    let saved = read_value(&profile.join(SAVED)).unwrap_or(Value::Null);
    let skin_plus = read_value(&profile.join(SAVED_SKINPLUS));
    let owned_of = |v: &Value| if v["owned"].is_object() { v["owned"].clone() } else { json!({"version": 1, "moves": []}) };
    let (wardrobe, owned) = if on {
        // Прежний образ запоминаем один раз: повторное «Нарядить» не затирает его образом ролика.
        if !before_file.is_file() {
            util::write_json(&before_file, &json!({"wardrobe": saved["wardrobe"], "owned": saved["owned"], "at": util::iso_now()}))?;
        }
        (dressed(&saved["wardrobe"]), owned_of(&saved))
    } else {
        let Some(before) = read_value(&before_file) else { return Ok(json!({"dressed": false, "written": 0})) };
        let wardrobe = if before["wardrobe"].is_object() { before["wardrobe"].clone() } else { default_wardrobe() };
        (wardrobe, owned_of(&before))
    };
    let r = crate::wardrobe_sync(core, wardrobe, owned, skin_plus).await?;
    if !on {
        let _ = std::fs::remove_file(&before_file);
    }
    Ok(json!({"dressed": on, "written": r["written"]}))
}

#[tauri::command]
pub fn filming_dressed(core: CoreState<'_>) -> bool {
    is_dressed(&core.profile)
}

// ---------- команды ----------

type CoreState<'a> = tauri::State<'a, Arc<crate::Core>>;

#[tauri::command]
pub fn filming_start(core: CoreState<'_>, friend: Option<bool>) -> Res<Value> {
    start(core.inner().clone(), friend.unwrap_or(false))
}

#[tauri::command]
pub fn filming_status() -> Option<Value> {
    view()
}

#[tauri::command]
pub fn filming_cancel() -> bool {
    match lock(&CANCEL).as_ref() {
        Some(c) if running() => {
            c.cancel();
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    /// Маленький читатель NBT для проверки: путь → значение строкой.
    fn read_nbt(raw: &[u8]) -> std::collections::BTreeMap<String, String> {
        fn text(b: &[u8], i: &mut usize) -> String {
            let n = u16::from_be_bytes([b[*i], b[*i + 1]]) as usize;
            *i += 2;
            let s = String::from_utf8(b[*i..*i + n].to_vec()).unwrap();
            *i += n;
            s
        }
        fn payload(b: &[u8], i: &mut usize, id: u8, path: &str, out: &mut std::collections::BTreeMap<String, String>) {
            match id {
                1 => {
                    out.insert(path.into(), (b[*i] as i8).to_string());
                    *i += 1;
                }
                3 => {
                    out.insert(path.into(), i32::from_be_bytes(b[*i..*i + 4].try_into().unwrap()).to_string());
                    *i += 4;
                }
                4 => {
                    out.insert(path.into(), i64::from_be_bytes(b[*i..*i + 8].try_into().unwrap()).to_string());
                    *i += 8;
                }
                8 => {
                    let v = text(b, i);
                    out.insert(path.into(), v);
                }
                9 => {
                    let kind = b[*i];
                    *i += 1;
                    let n = i32::from_be_bytes(b[*i..*i + 4].try_into().unwrap());
                    *i += 4;
                    out.insert(format!("{path}#len"), n.to_string());
                    for k in 0..n {
                        payload(b, i, kind, &format!("{path}/{k}"), out);
                    }
                }
                10 => loop {
                    let t = b[*i];
                    *i += 1;
                    if t == 0 {
                        break;
                    }
                    let name = text(b, i);
                    payload(b, i, t, &format!("{path}/{name}"), out);
                },
                _ => panic!("неизвестный тег {id}"),
            }
        }
        let mut out = std::collections::BTreeMap::new();
        let mut i = 1;
        assert_eq!(raw[0], 10);
        let _root = text(raw, &mut i);
        payload(raw, &mut i, 10, "", &mut out);
        assert_eq!(i, raw.len(), "лишние байты в конце");
        out
    }

    #[test]
    fn level_dat_is_a_flat_1_21_1_world_ready_for_filming() {
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(&level_dat(1_700_000_000_000).unwrap()[..]).read_to_end(&mut raw).unwrap();
        let nbt = read_nbt(&raw);
        let get = |k: &str| nbt.get(k).cloned().unwrap_or_else(|| panic!("нет {k}"));
        assert_eq!(get("/Data/DataVersion"), "3955");
        assert_eq!(get("/Data/Version/Name"), "1.21.1");
        assert_eq!(get("/Data/LevelName"), "VORDA Съёмка");
        assert_eq!((get("/Data/GameType"), get("/Data/Difficulty"), get("/Data/allowCommands")), ("2".into(), "0".into(), "1".into()));
        assert_eq!(get("/Data/DayTime"), "11700");
        assert_eq!(get("/Data/GameRules/doDaylightCycle"), "false");
        assert_eq!(get("/Data/GameRules/doWeatherCycle"), "false");
        assert_eq!(get("/Data/GameRules/doMobSpawning"), "false");
        assert_eq!(get("/Data/DataPacks/Enabled/1"), "file/vorda-scene");
        assert_eq!(get("/Data/DataPacks/Disabled#len"), "0");
        let o = "/Data/WorldGenSettings/dimensions/minecraft:overworld/generator";
        assert_eq!(get(&format!("{o}/type")), "minecraft:flat");
        assert_eq!(get(&format!("{o}/settings/biome")), "minecraft:plains");
        assert_eq!(get(&format!("{o}/settings/structure_overrides#len")), "0");
        assert_eq!(get(&format!("{o}/settings/layers#len")), "4");
        assert_eq!(get(&format!("{o}/settings/layers/3/block")), "minecraft:grass_block");
        // слои в высоту мира (384) и трава на 64: −64 + сумма − 1
        let total: i32 = LAYERS.iter().map(|(_, h)| h).sum();
        assert!(total <= 384);
        assert_eq!(-64 + total - 1, 64);
        assert_eq!(get("/Data/WorldGenSettings/dimensions/minecraft:the_nether/generator/settings"), "minecraft:nether");
        assert_eq!(get("/Data/WorldGenSettings/dimensions/minecraft:the_end/generator/biome_source/type"), "minecraft:the_end");
    }

    #[test]
    fn world_is_created_once_and_scene_pack_is_refreshed() {
        let dir = std::env::temp_dir().join(format!("vorda-filming-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(write_world(&dir, 1).unwrap(), "новый мир");
        let world = dir.join("saves").join(WORLD);
        let level = std::fs::read(world.join("level.dat")).unwrap();
        let pack = world.join("datapacks").join(DATAPACK);
        for (path, _) in SCENE {
            assert!(pack.join(path).is_file(), "нет {path}");
        }
        // игрок поменял функцию, мир поиграли — повтор: мир тот же, функции — наши
        std::fs::write(pack.join("data/vorda/function/reset.mcfunction"), "say old").unwrap();
        std::fs::write(pack.join("stale.txt"), "x").unwrap();
        std::fs::write(world.join("level.dat"), b"played").unwrap();
        assert!(!write_world(&dir, 2).unwrap());
        assert_eq!(std::fs::read(world.join("level.dat")).unwrap(), b"played");
        assert!(std::fs::read_to_string(pack.join("data/vorda/function/reset.mcfunction")).unwrap().contains("vorda:internal/place_me"));
        assert!(!pack.join("stale.txt").exists());
        assert_ne!(level, b"played");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scene_pack_is_complete_and_for_1_21_1() {
        let meta: Value = serde_json::from_str(SCENE[0].1).unwrap();
        assert_eq!(meta["pack"]["pack_format"], 48, "пакет данных 1.21–1.21.1");
        // 1.21: папки function/ и tags/function/ (не functions/)
        assert!(SCENE.iter().all(|(p, _)| !p.contains("/functions/")));
        let names: Vec<String> = SCENE.iter().filter_map(|(p, _)| p.strip_prefix("data/vorda/function/")?.strip_suffix(".mcfunction").map(|n| format!("vorda:{n}"))).collect();
        for public in ["vorda:scene", "vorda:reset", "vorda:clear_hints", "vorda:hints", "vorda:help", "vorda:golden", "vorda:sunset"] {
            assert!(names.iter().any(|n| n == public), "нет {public}");
        }
        // каждая вызванная функция существует
        for (path, text) in SCENE {
            for word in text.split(|c: char| c.is_whitespace() || c == '"') {
                if let Some(called) = word.strip_prefix("vorda:").filter(|w| w.chars().all(|c| c.is_ascii_lowercase() || c == '_' || c == '/')) {
                    if text.contains(&format!("function vorda:{called}")) {
                        assert!(names.iter().any(|n| n == &format!("vorda:{called}")), "{path}: нет функции vorda:{called}");
                    }
                }
            }
        }
        // все файлы из исходной папки встроены
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/filming/scene");
        let mut on_disk = Vec::new();
        fn walk(base: &Path, d: &Path, out: &mut Vec<String>) {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                if e.path().is_dir() {
                    walk(base, &e.path(), out);
                } else {
                    out.push(e.path().strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/"));
                }
            }
        }
        walk(&src, &src, &mut on_disk);
        on_disk.sort();
        let mut embedded: Vec<String> = SCENE.iter().map(|(p, _)| p.to_string()).collect();
        embedded.sort();
        assert_eq!(on_disk, embedded, "файл сцены не добавлен в SCENE");
    }

    #[test]
    fn options_and_iris_files() {
        let o = options_txt();
        for line in ["version:3955", "renderDistance:14", "fov:0.0", "bobView:false", "pauseOnLostFocus:false", "lang:ru_ru"] {
            assert!(o.lines().any(|l| l == line), "нет {line}");
        }
        let p = iris_properties("ComplementaryReimagined_r5.4.zip");
        assert_eq!(iris_shader(&p).as_deref(), Some("ComplementaryReimagined_r5.4.zip"));
        assert!(p.contains("enableShaders=true"));
        assert_eq!(iris_shader("enableShaders=true\nshaderPack=\n"), None);
    }

    #[test]
    fn prepare_dir_creates_a_normal_library_pack_and_keeps_player_settings() {
        let root = std::env::temp_dir().join(format!("vorda-filming-pack-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (dir, fresh) = prepare_dir(&root).unwrap();
        assert!(fresh);
        let m = library::read_manifest(&dir).unwrap();
        assert_eq!((m["name"].as_str(), m["source"].as_str(), m["minecraft"].as_str(), m["loader"].as_str()), (Some(NAME), Some(SOURCE), Some(MINECRAFT), Some("fabric")));
        let st = library::read_settings(&dir);
        assert_eq!((st.game_tuning.as_str(), st.boost.as_str(), st.link.as_str()), ("off", "off", "on"));
        assert!(dir.join(".vorda").join("nexus-on").is_file());
        assert!(std::fs::read_to_string(dir.join("options.txt")).unwrap().contains("renderDistance:14"));
        // игрок поменял настройки и загрузчик сборки — повтор их не трогает
        std::fs::write(dir.join("options.txt"), "renderDistance:6\n").unwrap();
        library::save_settings(&dir, &json!({"gameTuning": "auto"})).unwrap();
        let mut m2 = m.clone();
        m2.insert("loader".into(), json!("fabric-0.16.9"));
        m2.insert("name".into(), json!("Моя"));
        library::write_manifest(&dir, &m2).unwrap();
        let (_, fresh) = prepare_dir(&root).unwrap();
        assert!(!fresh);
        assert_eq!(std::fs::read_to_string(dir.join("options.txt")).unwrap(), "renderDistance:6\n");
        assert_eq!(library::read_settings(&dir).game_tuning, "auto");
        let m3 = library::read_manifest(&dir).unwrap();
        assert_eq!((m3["loader"].as_str(), m3["name"].as_str()), (Some("fabric-0.16.9"), Some(NAME)));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn deep_link_opens_filming() {
        assert_eq!(crate::parse_deep_link("vorda://filming"), Some(json!({"kind": "filming", "friend": false})));
        assert_eq!(crate::parse_deep_link("vorda://filming/"), Some(json!({"kind": "filming", "friend": false})));
        assert_eq!(crate::parse_deep_link("vorda://filming/friend"), Some(json!({"kind": "filming", "friend": true})));
        assert_eq!(crate::parse_deep_link("vorda://filming/other"), None);
    }

    #[test]
    fn film_file_matches_the_take_and_the_mod() {
        let film: Value = serde_json::from_str(FILM).unwrap();
        assert_eq!(film["version"], 1);
        // роли, которые раздаёт пакет данных (теги + vorda.n): у друга — «до» и «после»
        for role in ["hero", "friend", "crew1", "crew2", "crew3"] {
            assert!(film["looks"][role].as_array().is_some_and(|v| !v.is_empty()), "нет образа {role}");
        }
        assert_eq!(film["looks"]["friend"].as_array().unwrap().len(), 2);
        // у героя в мире то же, что «Нарядить» надевает на аккаунт
        for (slot, id) in HERO.iter().filter(|(_, id)| *id != "none") {
            assert_eq!(film["looks"]["hero"][0][*slot], *id, "герой: {slot}");
        }
        // танцы: номер в vorda.dance = место в списке; дубль зовёт 1 «Танцпол» и 3 «Хмм…»
        let dances: Vec<&str> = film["dances"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert_eq!(dances.first(), Some(&"trend-dancefloor"));
        assert_eq!(dances.get(2), Some(&"villager-hmm"));
        // планы: склейки на ударах 0 · 1,95 · 3,9 · 5,85 с после секунды запаса — тики 20 · 59 · 98 · 137 дубля
        let shots = film["shots"].as_array().unwrap();
        let ids: Vec<&str> = shots.iter().filter_map(|s| s["id"].as_str()).collect();
        assert_eq!(ids, ["F01", "F02", "F03", "F04"]);
        for (shot, tick) in shots.iter().skip(1).zip([59, 98, 137]) {
            assert!((shot["start"].as_f64().unwrap() - tick as f64 / 20.0).abs() < 1e-6, "{shot}");
            assert!(SCENE.iter().any(|(p, _)| *p == format!("data/vorda/function/take/t{tick:03}.mcfunction")), "нет шага дубля на тике {tick}");
        }
        for shot in shots {
            for key in ["from", "look"] {
                assert_eq!(shot[key].as_array().map(Vec::len), Some(3), "{shot}");
            }
        }
        // вещи и танцы есть в моде (каталоги Nexus в проекте; в чужой сборке без папки mod/ — пропуск)
        let res = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mod/src/main/resources/assets/vorda_nexus");
        if let (Ok(items), Ok(moves)) = (std::fs::read_to_string(res.join("cosmetics/catalog.json")), std::fs::read_to_string(res.join("dances/catalog.json"))) {
            for look in film["looks"].as_object().unwrap().values().flat_map(|v| v.as_array().unwrap()) {
                for (slot, id) in look.as_object().unwrap() {
                    assert!(items.contains(&format!("\"{}\"", id.as_str().unwrap())), "{slot}: {id} нет в каталоге Nexus");
                }
            }
            for d in &dances {
                assert!(moves.contains(&format!("\"id\":\"{d}\"")) || moves.contains(&format!("\"id\": \"{d}\"")), "танца {d} нет в Nexus");
            }
        }
    }

    #[test]
    fn take_needs_carpet_and_the_film_file_is_written() {
        assert!(MODS.iter().any(|(id, _)| *id == "TQTTVgYE"), "Carpet (боты /player) в сборке");
        let bots: Vec<&str> = SCENE.iter().filter(|(_, t)| t.lines().any(|l| l.trim_start().starts_with("player ") || l.contains(" run player "))).map(|(p, _)| *p).collect();
        assert!(bots.iter().all(|p| p.contains("/take") || p.contains("/bot/")), "/player только в дубле и ботах: {bots:?}");
        let dir = std::env::temp_dir().join(format!("vorda-filming-film-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        write_world(&dir, 1).unwrap();
        let file = dir.join("saves").join(WORLD).join(FILM_FILE);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), FILM);
        std::fs::write(&file, "{}").unwrap();
        write_world(&dir, 2).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), FILM, "файл съёмки обновляется вместе с пакетом");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dressed_puts_the_hero_items_over_the_saved_look() {
        let saved = json!({"version": 1, "skin": "custom", "customSkin": "data:image/png;base64,AA", "hat": "crown", "cape": "aurora", "emote": "Idle", "model": "slim", "aura": "stars",
            "extended": {"hat": "crown", "cape": "aurora", "wings": "none", "aura": "stars", "skin": "custom", "body": "scarf"}});
        let w = dressed(&saved);
        for (slot, id) in HERO {
            assert_eq!(w["extended"][*slot], *id);
        }
        // свой скин, модель и прочее — как было; старые поля без вещей героя
        assert_eq!((w["skin"].as_str(), w["model"].as_str(), w["extended"]["body"].as_str()), (Some("custom"), Some("slim"), Some("scarf")));
        assert_eq!(w["customSkin"], saved["customSkin"]);
        assert_eq!((w["hat"].as_str(), w["cape"].as_str(), w["aura"].as_str()), (Some("none"), Some("none"), Some("none")));
        // образа ещё не было — основа «как у нового игрока» со скином аккаунта
        let fresh = dressed(&Value::Null);
        assert_eq!(fresh["extended"]["skin"], "account");
        assert_eq!(fresh["extended"]["wings"], "angel-gold");
        assert!(crate::wardrobe::validate(&fresh, &json!({"version": 1, "moves": []})).is_ok());
        assert!(crate::wardrobe::validate(&w, &json!({"version": 1, "moves": []})).is_ok());
    }

    #[test]
    fn plan_lists_every_part() {
        let p = plan(false);
        assert_eq!(p.len(), 1 + MODS.len() + SHADERS.len() + 1);
        assert!(p.iter().all(|x| x.status == "pending"));
        assert!(plan(true).last().unwrap().title.contains("позовёшь сам"));
    }
}
