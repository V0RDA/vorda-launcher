//! «Проверка VORDA» (04.12, владелец: «дай мне файл, при открытии которого проверятся нужные функции на моём ПК»).
//! На машине разработки нет видеокарты — Minecraft там не запускается. Здесь лаунчер сам, по шагам, проверяет на ПК
//! тестера всё, что видно только в игре, и собирает один отчёт `VORDA-проверка-<дата>.zip`:
//!
//! 1. система: OpenGL (`gl_check`), память, место, Java, вход VORDA, сайт и голос;
//! 2. голос: микрофон и WebRTC проверяет интерфейс (`selftest_voice`), ядро — что голос включён на сайте;
//! 3. четыре лёгкие тестовые сборки — служебные папки `instances/vorda-selftest-*` (метка `source = vorda-selftest`,
//!    Библиотека их не показывает; после проверки удаляются, оставшиеся от сбоя — при следующей проверке и при старте):
//!    Minecraft + OptiFine, Fabric + Sodium + Iris + шейдеры, Forge + OptiFine + шейдеры, копия сборки испытаний с
//!    FPS-бустером. Ставятся теми же механизмами, что у игрока (`modinstall`, `optifine`, `link::nexus`, бустер);
//!    общие файлы Minecraft (версии, библиотеки, ресурсы, Java) — общий кэш лаунчера, его проверка не трогает;
//! 4. каждая сборка запускается обычным `Game::launch` сразу в готовый мир (быстрый вход 1.20+: мир — `level.dat`
//!    старого формата, игра сама обновляет его и создаёт местность), признаки — из `latest.log` и журнала запуска,
//!    FPS — замер VORDA Nexus (`.vorda/perf.json`), связь мода с лаунчером — действия моста (`saw_bridge`),
//!    снимок окна игры (Windows), выход — остановка процесса;
//! 5. отчёт: `svodka.html` (зелёное / жёлтое / красное), `summary.json`, журналы через `redact_log` и без ника;
//!    «Отправить команде» — тем же `support/crash-report`, что карточка вылета (`crash_send.rs`).
//!
//! Игрок может прервать проверку в любой момент: подготовка отменяется, игра закрывается, тестовые папки удаляются.

use crate::game::{GameEvent, LaunchOptions};
use crate::library;
use crate::net::{self, Expect, Item};
use crate::util::{self, Cancel, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use std::io::{Read, Seek, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// Метка служебных сборок проверки (интерфейс прячет их из Библиотеки — bridge/tauri.ts).
pub const SOURCE: &str = "vorda-selftest";
pub const SLUG_PREFIX: &str = "vorda-selftest-";
/// Папка тестового мира (ASCII: имя идёт в аргумент `--quickPlaySingleplayer`).
pub const WORLD: &str = "VORDA-Proverka";
const WORLD_TITLE: &str = "VORDA Проверка";
const SEED: i64 = 4_122_026;
/// MakeUp Ultra Fast (Modrinth `izsIPI7a`, ~400 КБ): шейдеры для слабых ПК, есть для Iris и OptiFine.
const SHADER_PROJECT: &str = "izsIPI7a";
const SHADER_KEY: &str = "makeup";
const SODIUM: &str = "AANobbMI";
const IRIS: &str = "YL57xq9U";

/// Сколько ждать: до главного меню (Forge на слабом ПК — до 4–5 мин), от меню до мира, в мире.
const MENU_TIMEOUT_MS: u64 = 7 * 60_000;
const WORLD_TIMEOUT_MS: u64 = 4 * 60_000;
const IN_WORLD_MS: u64 = 45_000;
/// Замер Nexus — 5 с разогрева + 120 с игры без открытых окон.
/// Замер Nexus — 5 с разогрева + 120 с игры без открытых окон; загрузка местности и сборка шейдеров Iris идут сверх
/// (отчёты 2.0.19: 160 с не хватало).
const FPS_WAIT_MS: u64 = 210_000;
const FRIEND_WAIT_MS: u64 = 5 * 60_000;
const SHOT_AFTER_MS: u64 = 20_000;
const VOICE_WAIT_MS: u64 = 20_000;
const GUEST_WAIT_MS: u64 = 20 * 60_000;
/// Подготовка сборки (скачивание Minecraft, загрузчика, модов) — с запасом для медленного интернета.
const PREPARE_TIMEOUT_MS: u64 = 30 * 60_000;
/// Мало места — сборки не ставим (Minecraft, загрузчики и Java вместе — до ~2 ГБ при первом запуске).
const MIN_FREE_BYTES: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shaders {
    None,
    Iris,
    OptiFine,
}

#[derive(Clone, Copy, Debug)]
pub struct PackSpec {
    pub id: &'static str,
    pub title: &'static str,
    pub what: &'static str,
    pub minecraft: &'static str,
    pub loader: Option<&'static str>,
    pub optifine: bool,
    pub mods: &'static [&'static str],
    pub shaders: Shaders,
    pub nexus: bool,
    pub boost: bool,
    /// Здесь мир открывается друзьям (если тестер выбрал «Проверить вход друга»).
    pub friends: bool,
}

pub const PACKS: &[PackSpec] = &[
    PackSpec {
        id: "vanilla-optifine",
        title: "Minecraft 1.20.1 + OptiFine",
        what: "Игра без модов с OptiFine — лаунчер собирает её при запуске",
        minecraft: "1.20.1",
        loader: None,
        optifine: true,
        mods: &[],
        shaders: Shaders::None,
        nexus: false,
        boost: false,
        friends: false,
    },
    PackSpec {
        id: "fabric-iris",
        title: "Fabric 1.21.1 + Sodium + Iris",
        what: "Sodium, Iris и шейдеры MakeUp, VORDA Nexus и Link; здесь же — мир для друга",
        minecraft: "1.21.1",
        loader: Some("fabric"),
        optifine: false,
        mods: &[SODIUM, IRIS],
        shaders: Shaders::Iris,
        nexus: true,
        boost: false,
        friends: true,
    },
    PackSpec {
        id: "forge-optifine",
        title: "Forge 1.20.1 + OptiFine",
        what: "OptiFine как мод Forge, шейдеры MakeUp через OptiFine, VORDA Nexus и Link",
        minecraft: "1.20.1",
        loader: Some("forge"),
        optifine: true,
        mods: &[],
        shaders: Shaders::OptiFine,
        nexus: true,
        boost: false,
        friends: false,
    },
    PackSpec {
        id: "challenge",
        title: "Сборка испытаний (1.21.11)",
        what: "Как у «Испытаний VORDA»: Fabric, VORDA Nexus и FPS-бустер",
        minecraft: crate::challenge::MINECRAFT,
        loader: Some("fabric"),
        optifine: false,
        mods: &[],
        shaders: Shaders::None,
        nexus: true,
        boost: true,
        friends: false,
    },
];

pub fn spec(id: &str) -> Option<&'static PackSpec> {
    PACKS.iter().find(|p| p.id == id)
}

// ---------- состояние ----------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Pending,
    Running,
    Ok,
    Warn,
    Fail,
    Skip,
}

impl Status {
    fn word(self) -> &'static str {
        match self {
            Status::Ok => "Работает",
            Status::Warn => "Есть замечание",
            Status::Fail => "Не работает",
            Status::Skip => "Пропущено",
            Status::Running => "Идёт",
            Status::Pending => "Ждёт",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub id: String,
    pub title: String,
    pub status: Status,
    pub detail: String,
}

pub fn check(id: &str, title: &str, status: Status, detail: impl Into<String>) -> Check {
    Check { id: id.into(), title: title.into(), status, detail: detail.into() }
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub id: String,
    pub title: String,
    pub what: String,
    pub status: Status,
    /// Что идёт сейчас — строка прогресса.
    pub now: String,
    pub done: Option<u64>,
    pub total: Option<u64>,
    pub checks: Vec<Check>,
    pub started_at: Option<u64>,
    pub ended_at: Option<u64>,
    pub fps: Option<Value>,
    pub has_screenshot: bool,
    #[serde(skip)]
    pub screenshot: Option<Vec<u8>>,
}

impl Step {
    fn new(id: &str, title: &str, what: &str) -> Self {
        Step { id: id.into(), title: title.into(), what: what.into(), ..Step::default() }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Options {
    /// Мерить FPS (VORDA Nexus): +2 минуты в мире на сборку с модом.
    pub fps: bool,
    /// Ждать друга со второго ПК в мире сборки Fabric (до 5 минут, можно пропустить).
    pub friend: bool,
    /// Этот ПК — гость: в конце тестер подтверждает, удалось ли зайти к владельцу по приглашению.
    pub guest: bool,
    /// Какие сборки проверять (пусто — все).
    pub packs: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: String,
    pub started_at: String,
    pub finished_at: Option<String>,
    /// running | done | canceled
    pub state: String,
    pub options: Options,
    pub steps: Vec<Step>,
    pub current: Option<String>,
    /// Ждём человека или интерфейс: `voice` (проверка микрофона), `friend` (друг заходит), `guest` (подтверди вход).
    pub waiting: Option<String>,
    pub system: Value,
    pub launcher_version: String,
    /// Готовый архив отчёта.
    pub report: Option<String>,
    /// Номер обращения после «Отправить команде».
    pub sent: Option<String>,
    #[serde(skip)]
    pub work: PathBuf,
    #[serde(skip)]
    pub voice: Option<Value>,
    #[serde(skip)]
    pub guest: Option<Value>,
}

static RUN: Mutex<Option<Run>> = Mutex::new(None);
static CANCEL: Mutex<Option<Cancel>> = Mutex::new(None);
static SKIP: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicBool = AtomicBool::new(false);
static BRIDGE: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn update(change: impl FnOnce(&mut Run)) {
    if let Some(run) = lock(&RUN).as_mut() {
        change(run);
    }
}

fn update_step(id: &str, change: impl FnOnce(&mut Step)) {
    update(|run| {
        if let Some(step) = run.steps.iter_mut().find(|s| s.id == id) {
            change(step);
        }
    });
}

fn canceled() -> bool {
    lock(&CANCEL).as_ref().is_some_and(Cancel::is_canceled)
}

/// Действие моста от мода (game_bridge::dispatch): во время проверки — признак «мод говорит с лаунчером».
pub fn saw_bridge(action: &str) {
    if ACTIVE.load(Ordering::Relaxed) && action.len() <= 32 {
        let mut seen = lock(&BRIDGE);
        if seen.len() < 32 {
            seen.insert(action.to_string());
        }
    }
}

/// Снимок для интерфейса (опрос раз в секунду, всё из памяти).
pub fn view() -> Option<Value> {
    lock(&RUN).as_ref().and_then(|r| serde_json::to_value(r).ok())
}

pub fn running() -> bool {
    lock(&RUN).as_ref().is_some_and(|r| r.state == "running")
}

// ---------- признаки из журналов ----------

/// Что видно в `latest.log` игры.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Signals {
    /// Ник из «Setting user:» — его маскируем в отчёте.
    pub user: Option<String>,
    pub menu: bool,
    /// Вошедшие в мир (встроенный сервер: «Имя[…] logged in with entity id»), по порядку.
    pub players: Vec<String>,
    pub crash: Option<String>,
    pub optifine: Option<String>,
    /// Строка про шейдерпак проверки (MakeUp) — Iris или OptiFine его загрузили.
    pub shader_pack: bool,
    pub shader_errors: u32,
    pub iris: bool,
    pub sodium: bool,
    pub nexus: bool,
    /// «Started serving on» — мир открыт (VORDA Link или LAN).
    pub serving: bool,
    /// Штатный выход игры («Stopping!»): окно закрыли или игру закрыл мод (принятое в игре приглашение).
    pub stopping: bool,
    /// Версия VORDA Nexus из строки «VORDA Nexus 1.6.0 initialized».
    pub nexus_version: Option<String>,
    pub errors: u32,
}

fn nick(text: &str) -> Option<String> {
    let name = text.trim();
    ((1..=32).contains(&name.chars().count()) && !name.contains(char::is_whitespace) && !name.contains(['[', ']', '/', '\\'])).then(|| name.to_string())
}

impl Signals {
    pub fn feed(&mut self, line: &str) {
        let lower = line.to_lowercase();
        if self.user.is_none() {
            if let Some(i) = line.find("Setting user: ") {
                self.user = line[i + 14..].split_whitespace().next().and_then(nick);
            }
        }
        if line.contains("Sound engine started") || line.contains("OpenAL initialized") {
            self.menu = true;
        }
        if let Some(i) = line.find(" logged in with entity id") {
            let head = &line[..i];
            let message = head.rsplit("]: ").next().unwrap_or(head);
            if let Some(name) = message.split('[').next().and_then(nick) {
                if !self.players.contains(&name) {
                    self.players.push(name);
                }
            }
            self.menu = true;
        }
        if self.crash.is_none() {
            for marker in ["---- Minecraft Crash Report ----", "Game crashed!", "A fatal error has been detected by the Java Runtime", "Exception in thread \"main\"", "Reported exception thrown!"] {
                if line.contains(marker) {
                    self.crash = Some(util::clean_text(line.trim(), 200));
                }
            }
        }
        if self.optifine.is_none() {
            if let Some(i) = line.find("OptiFine_") {
                let token: String = line[i..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '.').collect();
                if token.len() > 10 {
                    self.optifine = Some(token);
                }
            } else if line.contains("[OptiFine]") {
                self.optifine = Some("OptiFine".into());
            }
        }
        if lower.contains("shader") {
            if lower.contains(SHADER_KEY) {
                self.shader_pack = true;
            }
            if lower.contains("error") || lower.contains("failed") || lower.contains("exception") {
                self.shader_errors += 1;
            }
        }
        let item = line.trim_start().trim_start_matches(['\t', '|', '-', ' ']);
        let listed = |id: &str| line.trim_start().starts_with('-') && item.starts_with(id) && item[id.len()..].starts_with(' ');
        if listed("iris") || line.contains("[Iris") || line.contains("Iris Shaders") {
            self.iris = true;
        }
        if listed("sodium") || line.contains("[Sodium") || line.contains("Sodium Renderer") {
            self.sodium = true;
        }
        if let Some(i) = line.find("VORDA Nexus ").filter(|_| line.contains("initialized")) {
            self.nexus = true;
            self.nexus_version = line[i + 12..].split_whitespace().next().filter(|v| v.starts_with(|c: char| c.is_ascii_digit())).map(|v| util::clean_text(v, 40));
        }
        if line.trim_end().ends_with("Stopping!") {
            self.stopping = true;
        }
        if line.contains("Started serving on") {
            self.serving = true;
        }
        if line.contains("/ERROR]") {
            self.errors += 1;
        }
    }

    pub fn world(&self) -> bool {
        !self.players.is_empty()
    }

    /// Кто зашёл, кроме хозяина (первого вошедшего).
    pub fn guest(&self) -> Option<&String> {
        let host = self.players.first()?;
        self.players.iter().find(|p| *p != host)
    }
}

/// Строки журнала запуска лаунчера (`logs/vorda-launch.log`), которые нужны проверке.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LaunchNotes {
    pub nexus: Option<String>,
    pub link: Option<String>,
    pub boost: Option<String>,
    pub wardrobe_error: Option<String>,
}

pub fn launch_notes(text: &str) -> LaunchNotes {
    let mut out = LaunchNotes::default();
    for line in text.lines() {
        let Some(i) = line.find("[VORDA] ") else { continue };
        let msg = util::clean_text(&line[i + 8..], 240);
        if msg.starts_with("Nexus:") {
            out.nexus = Some(msg);
        } else if msg.starts_with("VORDA Link:") && out.link.is_none() {
            out.link = Some(msg);
        } else if msg.contains("FPS-бустер") {
            out.boost = Some(msg);
        } else if msg.starts_with("Образ Мастерской не записан") {
            out.wardrobe_error = Some(msg);
        }
    }
    out
}

/// Чтение растущего журнала кусками: только новые байты, неполная строка ждёт следующего раза.
struct Tail {
    path: PathBuf,
    offset: u64,
    carry: String,
}

impl Tail {
    fn new(path: PathBuf) -> Self {
        Tail { path, offset: 0, carry: String::new() }
    }

    fn read(&mut self, signals: &mut Signals) {
        let Ok(mut file) = std::fs::File::open(&self.path) else { return };
        let len = file.metadata().map(|m| m.len()).unwrap_or(0);
        if len < self.offset {
            // журнал начат заново (игра переименовала прошлый) — читаем с начала
            self.offset = 0;
            self.carry.clear();
        }
        if len == self.offset || file.seek(SeekFrom::Start(self.offset)).is_err() {
            return;
        }
        let mut buf = Vec::new();
        let read = (&mut file).take(1024 * 1024).read_to_end(&mut buf).unwrap_or(0);
        self.offset += read as u64;
        self.carry.push_str(&String::from_utf8_lossy(&buf));
        let complete = self.carry.rfind('\n').map(|i| i + 1).unwrap_or(0);
        let lines: String = self.carry.drain(..complete).collect();
        for line in lines.lines() {
            signals.feed(line);
        }
        if self.carry.len() > 64 * 1024 {
            self.carry.clear();
        }
    }
}

// ---------- тестовый мир ----------

enum Tag {
    Byte(i8),
    Int(i32),
    Long(i64),
    Str(String),
    Compound(Vec<(&'static str, Tag)>),
}

impl Tag {
    fn id(&self) -> u8 {
        match self {
            Tag::Byte(_) => 1,
            Tag::Int(_) => 3,
            Tag::Long(_) => 4,
            Tag::Str(_) => 8,
            Tag::Compound(_) => 10,
        }
    }
}

fn nbt_string(out: &mut Vec<u8>, s: &str) {
    // Только символы BMP без NUL: тогда «modified UTF-8» Java совпадает с UTF-8.
    let s: String = s.chars().filter(|c| *c != '\0' && (*c as u32) < 0x10000).collect();
    out.extend_from_slice(&(s.len() as u16).to_be_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn nbt_payload(out: &mut Vec<u8>, tag: &Tag) {
    match tag {
        Tag::Byte(v) => out.push(*v as u8),
        Tag::Int(v) => out.extend_from_slice(&v.to_be_bytes()),
        Tag::Long(v) => out.extend_from_slice(&v.to_be_bytes()),
        Tag::Str(s) => nbt_string(out, s),
        Tag::Compound(items) => {
            for (name, value) in items {
                out.push(value.id());
                nbt_string(out, name);
                nbt_payload(out, value);
            }
            out.push(0);
        }
    }
}

/// `level.dat` нового мира в формате 1.12.2 (DataVersion 1343, Anvil 19133): любая версия 1.13+ сама обновляет такой
/// мир при открытии (как старый мир игрока) и создаёт местность по зерну — так быстрый вход (`--quickPlaySingleplayer`,
/// 1.20+) попадает сразу в новый мир, без экрана «Создать мир». Творческий режим, мирно, полдень, без смены погоды и
/// мобов — чтобы за минуты в мире ничего не убило игрока и замер FPS не плавал от ночи и дождя.
pub fn level_dat(title: &str, seed: i64, now_ms: u64) -> Vec<u8> {
    let rules = Tag::Compound(vec![
        ("doDaylightCycle", Tag::Str("false".into())),
        ("doWeatherCycle", Tag::Str("false".into())),
        ("doMobSpawning", Tag::Str("false".into())),
        ("announceAdvancements", Tag::Str("false".into())),
    ]);
    let data = Tag::Compound(vec![
        ("LevelName", Tag::Str(title.into())),
        ("version", Tag::Int(19133)),
        ("DataVersion", Tag::Int(1343)),
        ("Version", Tag::Compound(vec![("Id", Tag::Int(1343)), ("Name", Tag::Str("1.12.2".into())), ("Snapshot", Tag::Byte(0))])),
        ("RandomSeed", Tag::Long(seed)),
        ("generatorName", Tag::Str("default".into())),
        ("generatorVersion", Tag::Int(1)),
        ("generatorOptions", Tag::Str(String::new())),
        ("MapFeatures", Tag::Byte(1)),
        ("GameType", Tag::Int(1)),
        ("hardcore", Tag::Byte(0)),
        ("allowCommands", Tag::Byte(1)),
        ("initialized", Tag::Byte(0)),
        ("Difficulty", Tag::Byte(0)),
        ("DifficultyLocked", Tag::Byte(0)),
        ("Time", Tag::Long(0)),
        ("DayTime", Tag::Long(6000)),
        ("LastPlayed", Tag::Long(now_ms as i64)),
        ("raining", Tag::Byte(0)),
        ("rainTime", Tag::Int(1_000_000)),
        ("thundering", Tag::Byte(0)),
        ("thunderTime", Tag::Int(1_000_000)),
        ("clearWeatherTime", Tag::Int(1_000_000)),
        ("GameRules", rules),
    ]);
    let mut raw = vec![10u8];
    nbt_string(&mut raw, "");
    nbt_payload(&mut raw, &Tag::Compound(vec![("Data", data)]));
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = gz.write_all(&raw);
    gz.finish().unwrap_or_default()
}

/// Настройки игры тестовой сборки: окно игры не встаёт на паузу без фокуса (иначе замер FPS не идёт), без экранов
/// первого запуска, FPS без ограничения кадров — честный замер. Остальное (язык, графику) поправит запуск сам.
pub fn options_txt(minecraft: &str) -> String {
    let lang = if crate::runtime::version::mc_at_least(minecraft, 11) { "ru_ru" } else { "ru_RU" };
    [
        format!("lang:{lang}"),
        "pauseOnLostFocus:false".into(),
        "onboardAccessibility:false".into(),
        "skipMultiplayerWarning:true".into(),
        "joinedFirstServer:true".into(),
        "tutorialStep:none".into(),
        "narrator:0".into(),
        "enableVsync:false".into(),
        "maxFps:260".into(),
        "renderDistance:8".into(),
        "simulationDistance:8".into(),
    ]
    .join("\n")
        + "\n"
}

// ---------- снимок окна игры ----------

/// PNG (RGB, 8 бит) без сторонних библиотек: zlib — flate2, CRC — здесь.
pub fn png(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    fn crc32(parts: &[&[u8]]) -> u32 {
        let mut crc = 0xffff_ffffu32;
        for part in parts {
            for &b in *part {
                crc ^= b as u32;
                for _ in 0..8 {
                    crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
                }
            }
        }
        !crc
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        out.extend_from_slice(&crc32(&[kind, data]).to_be_bytes());
    }
    let row = width as usize * 3;
    let mut raw = Vec::with_capacity((row + 1) * height as usize);
    for y in 0..height as usize {
        raw.push(0);
        raw.extend_from_slice(rgb.get(y * row..(y + 1) * row).unwrap_or(&[]));
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(6));
    let _ = z.write_all(&raw);
    let data = z.finish().unwrap_or_default();
    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 2, 0, 0, 0]);
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"IDAT", &data);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// BGRA сверху вниз → RGB не шире `max_w` (усреднение квадратов). `None` — кадр чёрный (окно не отдало картинку).
pub fn shrink_bgra(width: usize, height: usize, bgra: &[u8], max_w: usize) -> Option<(u32, u32, Vec<u8>)> {
    if width == 0 || height == 0 || bgra.len() < width * height * 4 {
        return None;
    }
    let k = width.div_ceil(max_w.max(1)).max(1);
    let (w, h) = (width / k, height / k);
    if w == 0 || h == 0 {
        return None;
    }
    let mut out = Vec::with_capacity(w * h * 3);
    let mut light = 0u64;
    for y in 0..h {
        for x in 0..w {
            let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
            for dy in 0..k {
                for dx in 0..k {
                    let i = ((y * k + dy) * width + x * k + dx) * 4;
                    b += bgra[i] as u32;
                    g += bgra[i + 1] as u32;
                    r += bgra[i + 2] as u32;
                }
            }
            let n = (k * k) as u32;
            let px = [(r / n) as u8, (g / n) as u8, (b / n) as u8];
            light += px.iter().map(|&c| c as u64).sum::<u64>();
            out.extend_from_slice(&px);
        }
    }
    // средняя яркость меньше 2 из 255 — пустой кадр
    (light / (w * h * 3) as u64 >= 2).then_some((w as u32, h as u32, out))
}

#[cfg(windows)]
mod shot {
    use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SelectObject, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HDC, SRCCOPY,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetClientRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PW_RENDERFULLCONTENT};

    #[link(name = "user32")]
    unsafe extern "system" {
        fn PrintWindow(hwnd: HWND, hdc: HDC, flags: u32) -> i32;
    }

    struct Find {
        pid: u32,
        best: HWND,
        area: i64,
    }

    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> windows_sys::core::BOOL {
        // SAFETY: data — указатель на Find из capture(), живой на время EnumWindows.
        let find = unsafe { &mut *(data as *mut Find) };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid == find.pid && unsafe { IsWindowVisible(hwnd) } != 0 && unsafe { IsIconic(hwnd) } == 0 {
            let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            if unsafe { GetClientRect(hwnd, &mut rect) } != 0 {
                let area = (rect.right - rect.left) as i64 * (rect.bottom - rect.top) as i64;
                if area > find.area {
                    find.area = area;
                    find.best = hwnd;
                }
            }
        }
        1
    }

    /// Клиентская часть самого большого видимого окна процесса игры → BGRA сверху вниз.
    pub fn capture(pid: u32) -> Option<(usize, usize, Vec<u8>)> {
        let mut find = Find { pid, best: std::ptr::null_mut(), area: 0 };
        // SAFETY: обратный вызов получает указатель на локальную find, EnumWindows синхронный.
        unsafe { EnumWindows(Some(each), &mut find as *mut Find as LPARAM) };
        if find.best.is_null() || find.area < 320 * 200 {
            return None;
        }
        let hwnd = find.best;
        let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY: всё созданное ниже освобождается в обратном порядке; размеры проверены.
        unsafe {
            GetClientRect(hwnd, &mut rect);
            let (w, h) = ((rect.right - rect.left).max(0), (rect.bottom - rect.top).max(0));
            if w < 320 || h < 200 || w > 8192 || h > 8192 {
                return None;
            }
            let screen = GetDC(std::ptr::null_mut());
            let mem = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(mem, bitmap);
            let read = |mem: HDC| {
                let mut info: BITMAPINFO = std::mem::zeroed();
                info.bmiHeader = BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..std::mem::zeroed()
                };
                let mut buf = vec![0u8; w as usize * h as usize * 4];
                let lines = GetDIBits(mem, bitmap, 0, h as u32, buf.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
                (lines == h).then_some(buf)
            };
            // Сначала — окно целиком, даже если его чем-то закрыли (DWM, Windows 8.1+); пустой кадр — с экрана.
            let mut pixels = (PrintWindow(hwnd, mem, 1 | PW_RENDERFULLCONTENT) != 0).then(|| read(mem)).flatten();
            if pixels.as_ref().is_none_or(|p| p.chunks(4).all(|px| px[0] < 3 && px[1] < 3 && px[2] < 3)) {
                let mut origin = POINT { x: 0, y: 0 };
                ClientToScreen(hwnd, &mut origin);
                if BitBlt(mem, 0, 0, w, h, screen, origin.x, origin.y, SRCCOPY) != 0 {
                    pixels = read(mem);
                }
            }
            SelectObject(mem, old);
            DeleteObject(bitmap);
            DeleteDC(mem);
            ReleaseDC(std::ptr::null_mut(), screen);
            pixels.map(|p| (w as usize, h as usize, p))
        }
    }
}

/// Снимок окна игры в PNG шириной до 960 пикселей. Только Windows; не вышло — `None` (это не ошибка проверки).
pub fn screenshot(pid: u32) -> Option<Vec<u8>> {
    #[cfg(windows)]
    {
        let (w, h, bgra) = shot::capture(pid)?;
        let (sw, sh, rgb) = shrink_bgra(w, h, &bgra, 960)?;
        Some(png(sw, sh, &rgb))
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        None
    }
}

// ---------- отчёт ----------

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Итог шага по его проверкам.
pub fn verdict(checks: &[Check]) -> Status {
    if checks.iter().any(|c| c.status == Status::Fail) {
        Status::Fail
    } else if checks.iter().any(|c| c.status == Status::Warn) {
        Status::Warn
    } else if checks.iter().all(|c| c.status == Status::Skip) && !checks.is_empty() {
        Status::Skip
    } else {
        Status::Ok
    }
}

/// Счёт для заголовка: (работает, замечания, не работает).
pub fn tally(run: &Run) -> (usize, usize, usize) {
    let all = run.steps.iter().flat_map(|s| s.checks.iter());
    all.fold((0, 0, 0), |(ok, warn, fail), c| match c.status {
        Status::Ok => (ok + 1, warn, fail),
        Status::Warn => (ok, warn + 1, fail),
        Status::Fail => (ok, warn, fail + 1),
        _ => (ok, warn, fail),
    })
}

fn b64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

/// Сводка для человека: один файл, без внешних ссылок, снимки — внутри.
pub fn report_html(run: &Run) -> String {
    let (ok, warn, fail) = tally(run);
    let head = if fail > 0 {
        format!("Не работает: {fail}. Замечаний: {warn}. Работает: {ok}.")
    } else if warn > 0 {
        format!("Всё запускается. Замечаний: {warn}. Работает: {ok}.")
    } else {
        format!("Всё работает: {ok} проверок.")
    };
    let tone = if fail > 0 { "fail" } else if warn > 0 { "warn" } else { "ok" };
    let mut h = String::with_capacity(64 * 1024);
    h.push_str("<!doctype html><html lang=\"ru\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">");
    h.push_str("<title>Проверка VORDA</title><style>");
    h.push_str("body{margin:0;background:#101214;color:#e9ecef;font:15px/1.5 Segoe UI,system-ui,sans-serif}main{max-width:980px;margin:0 auto;padding:32px 20px 60px}");
    h.push_str("h1{font-size:26px;margin:0 0 4px}h2{font-size:18px;margin:0}.muted{color:#9aa3ab}.top{padding:18px 20px;border-radius:14px;margin:18px 0 26px;font-size:17px;font-weight:600}");
    h.push_str(".top.ok{background:#12361f}.top.warn{background:#3a3112}.top.fail{background:#401617}section{background:#171a1d;border-radius:14px;padding:18px 20px;margin:0 0 14px}");
    h.push_str(".sh{display:flex;align-items:baseline;gap:12px;justify-content:space-between;flex-wrap:wrap}.b{display:inline-block;padding:2px 10px;border-radius:99px;font-size:13px;font-weight:600;white-space:nowrap}");
    h.push_str(".b.ok{background:#1f5a34;color:#bff3cf}.b.warn{background:#5a4a14;color:#f7e3a4}.b.fail{background:#6a2023;color:#ffc9c9}.b.skip,.b.pending,.b.running{background:#2a2f34;color:#b9c1c8}");
    h.push_str("table{width:100%;border-collapse:collapse;margin-top:10px}td{padding:7px 8px;border-top:1px solid #23282d;vertical-align:top}td.t{width:34%}td.s{width:130px}");
    h.push_str("img{display:block;max-width:100%;border-radius:10px;margin-top:12px}.kv td{border:0;padding:2px 8px 2px 0}code{font:13px Consolas,monospace;color:#c8d0d6}");
    h.push_str("</style></head><body><main>");
    h.push_str(&format!(
        "<h1>Проверка VORDA</h1><div class=\"muted\">{} · лаунчер {}{}</div>",
        esc(&run.started_at.replace('T', " ").chars().take(16).collect::<String>()),
        esc(&run.launcher_version),
        if run.state == "canceled" { " · прервана тестером" } else { "" }
    ));
    h.push_str(&format!("<div class=\"top {tone}\">{}</div>", esc(&head)));
    if let Some(sys) = run.system.as_object() {
        h.push_str("<section><h2>Компьютер</h2><table class=\"kv\">");
        for (key, label) in [("os", "Система"), ("cpu", "Процессор"), ("gpu", "Видеокарта"), ("gl", "OpenGL"), ("ram", "Память"), ("disk", "Свободно на диске")] {
            if let Some(v) = sys.get(key).and_then(Value::as_str).filter(|v| !v.is_empty()) {
                h.push_str(&format!("<tr><td class=\"muted\">{label}</td><td>{}</td></tr>", esc(v)));
            }
        }
        h.push_str("</table></section>");
    }
    for step in &run.steps {
        h.push_str(&format!(
            "<section><div class=\"sh\"><h2>{}</h2><span class=\"b {}\">{}</span></div>",
            esc(&step.title),
            serde_json::to_value(step.status).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default(),
            step.status.word()
        ));
        if !step.what.is_empty() {
            h.push_str(&format!("<div class=\"muted\">{}</div>", esc(&step.what)));
        }
        if !step.checks.is_empty() {
            h.push_str("<table>");
            for c in &step.checks {
                let tone = serde_json::to_value(c.status).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default();
                h.push_str(&format!(
                    "<tr><td class=\"t\">{}</td><td class=\"s\"><span class=\"b {tone}\">{}</span></td><td>{}</td></tr>",
                    esc(&c.title),
                    c.status.word(),
                    esc(&c.detail)
                ));
            }
            h.push_str("</table>");
        }
        if let Some(png) = &step.screenshot {
            h.push_str(&format!("<img alt=\"Снимок окна игры: {}\" src=\"data:image/png;base64,{}\">", esc(&step.title), b64(png)));
        }
        h.push_str("</section>");
    }
    h.push_str("<p class=\"muted\">Журналы игры — в папке <code>logs</code> этого архива, по сборкам. Ник, имя пользователя Windows, адреса, токены и чат в них скрыты. ");
    h.push_str("Что видно только глазами (как выглядят шейдеры, косметика, интерфейс мода) — на снимках выше; если снимка нет, проверь в игре сам.</p>");
    h.push_str("</main></body></html>");
    h
}

/// Машиночитаемая сводка (для оркестратора и `ui-diagnostics.jsonl` на сайте).
pub fn summary_json(run: &Run) -> Value {
    let (ok, warn, fail) = tally(run);
    json!({
        "kind": "vorda-selftest", "version": 1, "id": run.id, "startedAt": run.started_at, "finishedAt": run.finished_at,
        "state": run.state, "launcher": run.launcher_version, "options": run.options, "system": run.system,
        "tally": {"ok": ok, "warn": warn, "fail": fail},
        "steps": run.steps.iter().map(|s| json!({"id": s.id, "title": s.title, "status": s.status, "fps": s.fps, "checks": s.checks})).collect::<Vec<_>>(),
    })
}

/// Текст для обращения на сайте (до 1400 знаков): итог и всё, что не зелёное.
pub fn send_message(run: &Run) -> String {
    let (ok, warn, fail) = tally(run);
    let mut text = format!("Проверка VORDA {}: работает {ok}, замечаний {warn}, не работает {fail}.", run.launcher_version);
    for step in &run.steps {
        for c in step.checks.iter().filter(|c| matches!(c.status, Status::Fail | Status::Warn)) {
            let mark = if c.status == Status::Fail { "НЕТ" } else { "!" };
            text.push_str(&format!(" [{mark}] {} — {}: {}.", step.title, c.title, c.detail));
        }
    }
    text.chars().take(1400).collect()
}

/// Маскирует ники (свой и гостей) в журнале.
pub fn mask_names(text: &str, names: &[String]) -> String {
    let mut out = text.to_string();
    for (i, name) in names.iter().enumerate().filter(|(_, n)| n.chars().count() >= 3) {
        out = out.replace(name.as_str(), if i == 0 { "<ник>" } else { "<ник друга>" });
    }
    out
}

/// Тело `POST support/crash-report`: сводка + журналы сборки, где что-то не так (или последней), до 4 файлов и 512 КБ.
pub fn send_payload(run: &Run, id: String) -> Value {
    let logs = run.work.join("logs");
    let bad = run.steps.iter().find(|s| s.status == Status::Fail && logs.join(&s.id).is_dir()).or_else(|| run.steps.iter().rev().find(|s| logs.join(&s.id).is_dir()));
    let mut files = vec![json!({"name": "ui-diagnostics.jsonl", "text": run.steps.iter().map(|s| json!({"step": s.id, "status": s.status, "fps": s.fps, "checks": s.checks}).to_string()).collect::<Vec<_>>().join("\n")})];
    let mut pack = Value::Null;
    if let Some(step) = bad {
        pack = json!(step.id);
        let dir = logs.join(&step.id);
        let mut names: Vec<String> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        names.sort_by_key(|n| if n.starts_with("crash-") || n.starts_with("hs_err") { 0 } else if n == "latest.log" { 1 } else { 2 });
        for name in names.into_iter().filter(|n| crate::crash_send::site_name_ok(n)).take(3) {
            let max = if name == "vorda-launch.log" { 60 * 1024 } else { 150 * 1024 };
            if let Some(text) = util::read_tail(&dir.join(&name), max).filter(|t| !t.trim().is_empty()) {
                files.push(json!({"name": name, "text": text}));
            }
        }
    }
    let spec = pack.as_str().and_then(spec);
    json!({
        "id": id, "kind": "game", "reason": "unknown",
        "pack": "VORDA Проверка", "packId": format!("{SLUG_PREFIX}{}", pack.as_str().unwrap_or("all")).chars().take(64).collect::<String>(),
        "minecraft": spec.map(|s| s.minecraft).unwrap_or_default(),
        "loader": spec.and_then(|s| s.loader).unwrap_or_default(),
        "launcherVersion": run.launcher_version,
        "occurredAt": run.finished_at.clone().unwrap_or_else(|| run.started_at.clone()),
        "message": send_message(run),
        "files": files,
    })
}

fn uuid4() -> Option<String> {
    let mut b = [0u8; 16];
    crate::game_bridge::fill_random(&mut b).ok()?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    Some(format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32]))
}

/// Архив отчёта: сводка, summary.json и журналы рабочей папки.
pub fn write_zip(run: &Run, out: &Path) -> Res<()> {
    use zip::write::SimpleFileOptions;
    let tmp = out.with_extension("zip.part");
    let file = std::fs::File::create(&tmp).map_err(|e| format!("Не удалось создать отчёт ({e})."))?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut put = |name: &str, bytes: &[u8]| -> Res<()> {
        zip.start_file(name, opts).map_err(|e| e.to_string())?;
        zip.write_all(bytes).map_err(|e| e.to_string())
    };
    put("svodka.html", report_html(run).as_bytes())?;
    put("summary.json", serde_json::to_string_pretty(&summary_json(run)).unwrap_or_default().as_bytes())?;
    let logs = run.work.join("logs");
    for pack in std::fs::read_dir(&logs).into_iter().flatten().flatten() {
        let pack_name = pack.file_name().to_string_lossy().to_string();
        if !util::real_dir(&pack.path()) || !util::valid_file_name(&pack_name) {
            continue;
        }
        for file in std::fs::read_dir(pack.path()).into_iter().flatten().flatten() {
            let name = file.file_name().to_string_lossy().to_string();
            if util::real_file(&file.path()) && util::valid_file_name(&name) {
                if let Ok(bytes) = std::fs::read(file.path()) {
                    put(&format!("logs/{pack_name}/{name}"), &bytes)?;
                }
            }
        }
    }
    zip.finish().map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, out).map_err(|e| format!("Не удалось сохранить отчёт ({e})."))
}

// ---------- уборка ----------

/// Служебные сборки проверки — только те, что помечены `source = vorda-selftest` (чужую папку с похожим именем не трогаем).
pub fn leftovers(instances: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(instances)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(SLUG_PREFIX))
        .map(|e| e.path())
        .filter(|p| util::real_dir(p) && library::read_manifest(p).ok().is_some_and(|m| m.get("source").and_then(Value::as_str) == Some(SOURCE)))
        .collect()
}

/// Удалить оставшиеся служебные сборки (после сбоя лаунчера во время проверки). Возвращает, сколько удалено.
pub fn cleanup(instances: &Path) -> usize {
    leftovers(instances).iter().filter(|p| remove_dir(p)).count()
}

fn remove_dir(dir: &Path) -> bool {
    // Java ещё может держать файлы пару секунд после выхода.
    for _ in 0..10 {
        if std::fs::remove_dir_all(dir).is_ok() || !dir.exists() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    false
}

// ---------- сам сценарий ----------

type CoreArc = Arc<crate::Core>;

fn work_root(core: &crate::Core) -> Res<PathBuf> {
    Ok(core.layout()?.root.join("selftest"))
}

/// Начать проверку. Ошибка — если уже идёт или открыта игра.
pub fn start(core: CoreArc, mut options: Options) -> Res<Value> {
    if running() {
        return Err("Проверка уже идёт.".into());
    }
    if core.game.running_slug().is_some() {
        return Err("Сначала закрой Minecraft — проверка запускает игру сама.".into());
    }
    if core.accounts.cached_user().is_none() {
        return Err("Войди в аккаунт VORDA — без него игра не запускается.".into());
    }
    options.packs.retain(|p| spec(p).is_some());
    let picked: Vec<&PackSpec> = PACKS.iter().filter(|p| options.packs.is_empty() || options.packs.iter().any(|x| x == p.id)).collect();
    let stamp = util::iso_now();
    let id = stamp.chars().filter(char::is_ascii_digit).take(14).collect::<String>();
    let root = work_root(&core)?;
    // прошлые рабочие папки — прочь (отчёт уже в архиве)
    let _ = std::fs::remove_dir_all(&root);
    let work = root.join(&id);
    std::fs::create_dir_all(work.join("logs")).map_err(|_| "Не удалось создать папку проверки.")?;

    let mut steps = vec![
        Step::new("system", "Компьютер", "Видеокарта и OpenGL, память, место, Java, вход VORDA и связь с сайтом"),
        Step::new("voice", "Голосовой чат", "Микрофон, WebRTC и голос на сайте"),
    ];
    for p in &picked {
        steps.push(Step::new(p.id, p.title, p.what));
    }
    if options.guest {
        steps.push(Step::new("guest", "Вход к другу по приглашению", "Второй ПК: прими приглашение владельца — лаунчер сам зайдёт в его мир"));
    }
    let run = Run {
        id,
        started_at: stamp,
        state: "running".into(),
        options: options.clone(),
        steps,
        system: json!({}),
        launcher_version: env!("CARGO_PKG_VERSION").into(),
        work,
        ..Run::default()
    };
    *lock(&RUN) = Some(run);
    *lock(&CANCEL) = Some(Cancel::new());
    SKIP.store(false, Ordering::Relaxed);
    lock(&BRIDGE).clear();
    ACTIVE.store(true, Ordering::Relaxed);
    tauri::async_runtime::spawn(drive(core));
    Ok(view().unwrap_or(Value::Null))
}

/// Прервать: подготовка отменяется, игра закрывается, тестовые сборки удаляются (в конце сценария).
pub fn cancel(core: &crate::Core) -> bool {
    let Some(c) = lock(&CANCEL).clone() else { return false };
    c.cancel();
    if core.game.running_slug().is_some_and(|s| s.starts_with(SLUG_PREFIX)) {
        let _ = core.game.cancel();
        let _ = core.game.stop();
    }
    true
}

/// «Пропустить»: не ждать друга / подтверждения гостя.
pub fn skip() {
    SKIP.store(true, Ordering::Relaxed);
}

/// Результат проверки голоса из интерфейса: `{mic: ok|denied|none|silent|error, level, rtc, devices, error?}`.
pub fn voice_result(result: Value) {
    update(|r| r.voice = Some(result));
}

/// Гость подтвердил (или нет) вход к владельцу: `{joined: bool, note}`.
pub fn guest_result(result: Value) {
    update(|r| r.guest = Some(result));
}

/// Забыть законченную проверку (интерфейс возвращается к началу).
pub fn clear() -> bool {
    let mut slot = lock(&RUN);
    if slot.as_ref().is_some_and(|r| r.state == "running") {
        return false;
    }
    *slot = None;
    true
}

async fn wait(ms: u64) {
    tokio::time::sleep(Duration::from_millis(ms)).await;
}

async fn drive(core: CoreArc) {
    let options = lock(&RUN).as_ref().map(|r| r.options.clone()).unwrap_or_default();
    let layout = core.layout();
    if let Ok(layout) = &layout {
        let instances = layout.instances();
        tokio::task::spawn_blocking(move || cleanup(&instances)).await.ok();
    }

    // 1. Компьютер
    update(|r| r.current = Some("system".into()));
    update_step("system", |s| {
        s.status = Status::Running;
        s.now = "Смотрим видеокарту, память и место".into();
        s.started_at = Some(util::time_ms());
    });
    let (checks, system, enough_disk) = system_checks(&core).await;
    update(|r| r.system = system);
    finish_step("system", checks);

    // 2. Голос: ядро спрашивает сайт, интерфейс — микрофон (ждём его ответа до 20 с)
    update(|r| {
        r.current = Some("voice".into());
        r.waiting = Some("voice".into());
    });
    update_step("voice", |s| {
        s.status = Status::Running;
        s.now = "Проверяем микрофон и голос на сайте".into();
        s.started_at = Some(util::time_ms());
    });
    let site_voice = core.accounts.api("GET", "voice/state", None).await.map(|r| r.status);
    let since = util::time_ms();
    while lock(&RUN).as_ref().is_some_and(|r| r.voice.is_none()) && util::time_ms() - since < VOICE_WAIT_MS && !canceled() {
        wait(300).await;
    }
    let voice = lock(&RUN).as_ref().and_then(|r| r.voice.clone());
    update(|r| r.waiting = None);
    finish_step("voice", voice_checks(site_voice, voice.as_ref()));

    // 3. Сборки — по одной
    let picked: Vec<&PackSpec> = PACKS.iter().filter(|p| options.packs.is_empty() || options.packs.iter().any(|x| x == p.id)).collect();
    for spec in picked {
        if canceled() {
            break;
        }
        update(|r| r.current = Some(spec.id.into()));
        update_step(spec.id, |s| {
            s.status = Status::Running;
            s.now = "Готовим тестовую сборку".into();
            s.started_at = Some(util::time_ms());
        });
        if !enough_disk {
            finish_step(spec.id, vec![check("prepare", "Подготовка", Status::Skip, "Мало места на диске — сборку не ставили")]);
            continue;
        }
        let checks = match &layout {
            Ok(layout) => pack(&core, layout, spec, &options).await,
            Err(e) => vec![check("prepare", "Подготовка", Status::Fail, e.clone())],
        };
        finish_step(spec.id, checks);
    }

    // 4. Гость
    if options.guest && !canceled() {
        update(|r| {
            r.current = Some("guest".into());
            r.waiting = Some("guest".into());
        });
        update_step("guest", |s| {
            s.status = Status::Running;
            s.now = "Прими приглашение владельца и зайди к нему в мир, потом нажми «Зашёл» или «Не получилось»".into();
            s.started_at = Some(util::time_ms());
        });
        SKIP.store(false, Ordering::Relaxed);
        let since = util::time_ms();
        while lock(&RUN).as_ref().is_some_and(|r| r.guest.is_none()) && util::time_ms() - since < GUEST_WAIT_MS && !canceled() && !SKIP.load(Ordering::Relaxed) {
            wait(500).await;
        }
        let guest = lock(&RUN).as_ref().and_then(|r| r.guest.clone());
        update(|r| r.waiting = None);
        finish_step("guest", guest_checks(guest.as_ref()));
    }

    // 5. Итог и архив
    let was_canceled = canceled();
    update(|r| {
        r.current = None;
        r.waiting = None;
        r.finished_at = Some(util::iso_now());
        for s in r.steps.iter_mut().filter(|s| matches!(s.status, Status::Pending | Status::Running)) {
            s.status = Status::Skip;
            s.now.clear();
            if s.checks.is_empty() {
                s.checks.push(check("skip", "Проверка", Status::Skip, if was_canceled { "Прервано тестером" } else { "Не дошли" }));
            }
        }
    });
    ACTIVE.store(false, Ordering::Relaxed);
    if let Ok(layout) = &layout {
        let instances = layout.instances();
        tokio::task::spawn_blocking(move || cleanup(&instances)).await.ok();
    }
    let report = build_report(&core).ok();
    update(|r| {
        r.report = report.map(|p| p.display().to_string());
        r.state = if was_canceled { "canceled".into() } else { "done".into() };
    });
    *lock(&CANCEL) = None;
    if let Some(w) = core.window() {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn finish_step(id: &str, checks: Vec<Check>) {
    update_step(id, |s| {
        s.status = if canceled() && checks.is_empty() { Status::Skip } else { verdict(&checks) };
        s.checks = checks;
        s.now.clear();
        s.done = None;
        s.total = None;
        s.ended_at = Some(util::time_ms());
    });
}

async fn system_checks(core: &CoreArc) -> (Vec<Check>, Value, bool) {
    let layout = core.layout().ok();
    let prefs = core.prefs.get();
    let (info, gl, free) = tokio::task::spawn_blocking({
        let root = layout.as_ref().map(|l| l.root.clone());
        move || (crate::system::info(), crate::gl_check::info(), root.and_then(|r| crate::migrate::free_space(&r)))
    })
    .await
    .unwrap_or_else(|_| (crate::system::info(), crate::gl_check::GlInfo { version: String::new(), renderer: String::new(), vendor: String::new(), major: 0, minor: 0, remote: false, software: false, failed: true }, None));
    let mut checks = Vec::new();
    let gl_text = if gl.failed { "нет".to_string() } else { format!("{} · {} · {}", gl.version, gl.renderer, gl.vendor) };
    checks.push(match gl.verdict(crate::challenge::MINECRAFT) {
        Ok(()) => check("opengl", "Видеокарта и OpenGL", Status::Ok, format!("OpenGL {}.{} — {}", gl.major, gl.minor, gl.renderer)),
        Err(e) => check("opengl", "Видеокарта и OpenGL", Status::Fail, e),
    });
    let ram_gb = info.ram_mb as f64 / 1024.0;
    checks.push(check(
        "memory",
        "Оперативная память",
        if info.ram_mb >= 7 * 1024 { Status::Ok } else { Status::Warn },
        format!("{ram_gb:.1} ГБ, свободно {:.1} ГБ{}", info.free_ram_mb as f64 / 1024.0, if info.ram_mb < 7 * 1024 { " — мало, сборки будут грузиться медленно" } else { "" }),
    ));
    let free_gb = free.map(|f| f as f64 / 1024f64.powi(3));
    checks.push(match free {
        Some(f) if f >= 2 * MIN_FREE_BYTES => check("disk", "Место на диске", Status::Ok, format!("Свободно {:.1} ГБ", free_gb.unwrap_or(0.0))),
        Some(f) if f >= MIN_FREE_BYTES => check("disk", "Место на диске", Status::Warn, format!("Свободно {:.1} ГБ — впритык", free_gb.unwrap_or(0.0))),
        Some(_) => check("disk", "Место на диске", Status::Fail, format!("Свободно {:.1} ГБ — для тестовых сборок нужно хотя бы 2 ГБ", free_gb.unwrap_or(0.0))),
        None => check("disk", "Место на диске", Status::Warn, "Не удалось узнать"),
    });
    checks.push(if prefs.java_mode == "custom" && !prefs.java_path.is_empty() {
        let path = PathBuf::from(&prefs.java_path);
        let major = tokio::task::spawn_blocking(move || crate::runtime::java::major_of(&path)).await.ok().flatten();
        match major {
            Some(m) => check("java", "Java", Status::Ok, format!("Своя Java {m} из настроек")),
            None => check("java", "Java", Status::Fail, "В настройках указана своя Java, но она не запускается — выбери «Java от Mojang»"),
        }
    } else {
        check("java", "Java", Status::Ok, "Java от Mojang — лаунчер скачает нужную версию сам")
    });
    checks.push(match core.accounts.cached_user() {
        Some(_) => check("account", "Аккаунт VORDA", Status::Ok, "Вход выполнен"),
        None => check("account", "Аккаунт VORDA", Status::Fail, "Не выполнен вход"),
    });
    checks.push(match core.accounts.api("GET", "session", None).await {
        Ok(r) if r.status == 200 => check("site", "Связь с сайтом", Status::Ok, "playvorda.ru отвечает"),
        Ok(r) if r.status == 503 => check("site", "Связь с сайтом", Status::Fail, "Нет связи с playvorda.ru"),
        Ok(r) => check("site", "Связь с сайтом", Status::Warn, format!("Сайт ответил ошибкой {}", r.status)),
        Err(e) => check("site", "Связь с сайтом", Status::Fail, e),
    });
    let system = json!({
        "os": info.os, "cpu": format!("{} ({} потоков)", info.cpu_name, info.cpu_threads), "gpu": info.gpu_name, "gl": gl_text,
        "ram": format!("{ram_gb:.1} ГБ"), "disk": free_gb.map(|g| format!("{g:.1} ГБ")).unwrap_or_default(), "weak": info.weak,
    });
    (checks, system, free.is_none_or(|f| f >= MIN_FREE_BYTES))
}

pub fn voice_checks(site: Res<u16>, ui: Option<&Value>) -> Vec<Check> {
    let mut checks = vec![match site {
        Ok(200) => check("voice-site", "Голос на сайте", Status::Ok, "Включён"),
        Ok(404) => check("voice-site", "Голос на сайте", Status::Warn, "Выключен на сайте (VOICE_ENABLED) — в лаунчере голоса не будет"),
        Ok(401) => check("voice-site", "Голос на сайте", Status::Warn, "Сайт не пустил: войди в аккаунт VORDA заново"),
        Ok(403) => check("voice-site", "Голос на сайте", Status::Warn, "Голос выключен в этой сборке лаунчера (VORDA_VOICE=0)"),
        Ok(503) => check("voice-site", "Голос на сайте", Status::Fail, "Нет связи с playvorda.ru"),
        Ok(s) => check("voice-site", "Голос на сайте", Status::Warn, format!("Сайт ответил {s}")),
        Err(e) => check("voice-site", "Голос на сайте", Status::Fail, e),
    }];
    let Some(ui) = ui else {
        checks.push(check("mic", "Микрофон", Status::Skip, "Окно лаунчера не ответило — проверь микрофон в «Настройки → Звук»"));
        return checks;
    };
    let level = ui["level"].as_f64().unwrap_or(0.0);
    let devices = ui["devices"].as_u64().unwrap_or(0);
    checks.push(match ui["mic"].as_str().unwrap_or("") {
        "ok" => check("mic", "Микрофон", Status::Ok, format!("Слышно (уровень {:.0} %), устройств ввода: {devices}", level * 100.0)),
        "silent" => check("mic", "Микрофон", Status::Warn, "Микрофон открылся, но тишина — он выключен или выбран не тот"),
        "denied" => check("mic", "Микрофон", Status::Fail, "Windows не дала доступ к микрофону (Параметры → Конфиденциальность → Микрофон)"),
        "none" => check("mic", "Микрофон", Status::Warn, "Микрофона нет"),
        _ => check("mic", "Микрофон", Status::Fail, util::clean_text(ui["error"].as_str().unwrap_or("Не удалось открыть микрофон"), 200)),
    });
    checks.push(if ui["rtc"].as_bool() == Some(true) {
        check("rtc", "Связь для голоса (WebRTC)", Status::Ok, "Работает")
    } else {
        check("rtc", "Связь для голоса (WebRTC)", Status::Fail, "WebView не дал WebRTC — голос не подключится")
    });
    checks
}

pub fn guest_checks(guest: Option<&Value>) -> Vec<Check> {
    match guest {
        Some(g) if g["joined"].as_bool() == Some(true) => vec![check("guest", "Вход в мир владельца", Status::Ok, format!("Зашёл. {}", util::clean_text(g["note"].as_str().unwrap_or(""), 300)).trim().to_string())],
        Some(g) => vec![check("guest", "Вход в мир владельца", Status::Fail, format!("Не получилось. {}", util::clean_text(g["note"].as_str().unwrap_or(""), 300)).trim().to_string())],
        None => vec![check("guest", "Вход в мир владельца", Status::Skip, "Пропущено")],
    }
}

/// Что подготовить в сборке; ошибки — понятным текстом.
async fn prepare(core: &CoreArc, layout: &crate::runtime::Layout, spec: &PackSpec, cancel: &Cancel) -> Res<PathBuf> {
    let instances = layout.instances();
    std::fs::create_dir_all(&instances).map_err(|_| "Папка сборок VORDA недоступна.")?;
    let slug = format!("{SLUG_PREFIX}{}", spec.id);
    let dir = instances.join(&slug);
    if dir.exists() && !remove_dir(&dir) {
        return Err("Не удалось убрать прошлую тестовую сборку.".into());
    }
    for folder in ["mods", "saves", "config", "shaderpacks", "resourcepacks", ".vorda"] {
        std::fs::create_dir_all(dir.join(folder)).map_err(|_| "Не удалось создать тестовую сборку.")?;
    }
    let mut manifest = Map::new();
    manifest.insert("name".into(), json!(format!("Проверка VORDA · {}", spec.title)));
    manifest.insert("slug".into(), json!(slug));
    manifest.insert("source".into(), json!(SOURCE));
    manifest.insert("minecraft".into(), json!(spec.minecraft));
    manifest.insert("loader".into(), json!(spec.loader));
    manifest.insert("version".into(), json!(format!("Minecraft {}", spec.minecraft)));
    manifest.insert("createdAt".into(), json!(util::iso_now()));
    library::write_manifest(&dir, &manifest)?;
    library::save_settings(&dir, &json!({"boost": if spec.boost { "on" } else { "off" }}))?;
    if spec.boost {
        // Обычно первый запуск с Nexus идёт без бустера (замер «было»); в проверке бустер нужен сразу.
        std::fs::create_dir_all(dir.join(".vorda").join("boost")).map_err(|_| "Не удалось создать тестовую сборку.")?;
        util::write_json(&dir.join(".vorda").join("boost").join("state.json"), &json!({"baselineTried": true}))?;
    }
    if spec.nexus {
        crate::link::nexus::want_for_pack(&dir)?;
    }
    util::atomic_write(&dir.join("options.txt"), options_txt(spec.minecraft).as_bytes())?;
    let world = dir.join("saves").join(WORLD);
    std::fs::create_dir_all(&world).map_err(|_| "Не удалось создать тестовый мир.")?;
    util::atomic_write(&world.join("level.dat"), &level_dat(WORLD_TITLE, SEED, util::time_ms()))?;
    for project in spec.mods {
        cancel.check()?;
        update_step(spec.id, |s| s.now = "Ставим моды с Modrinth".into());
        let r = crate::modinstall::install(&dir, crate::modinstall::ModSource::Modrinth { project_id: (*project).into() }, &core.accounts, cancel).await?;
        if !r.ok && r.added.is_empty() && r.skipped.is_empty() {
            return Err(format!("Моды не встали: {}", r.message));
        }
    }
    if spec.optifine {
        cancel.check()?;
        update_step(spec.id, |s| s.now = "Скачиваем OptiFine".into());
        let info = crate::optifine::enable(&layout.root, &dir, Some(&core.accounts), true, cancel).await?;
        if !info.enabled {
            return Err(format!("OptiFine не включился: {}", info.reason));
        }
    }
    if spec.shaders != Shaders::None {
        cancel.check()?;
        update_step(spec.id, |s| s.now = "Скачиваем шейдеры MakeUp".into());
        let loader = if spec.shaders == Shaders::Iris { "iris" } else { "optifine" };
        let name = fetch_shader(&dir, loader, cancel).await?;
        if spec.shaders == Shaders::Iris {
            util::atomic_write(&dir.join("config").join("iris.properties"), format!("enableShaders=true\nshaderPack={name}\n").as_bytes())?;
        } else {
            util::atomic_write(&dir.join("optionsshaders.txt"), format!("shaderPack={name}\n").as_bytes())?;
        }
    }
    Ok(dir)
}

async fn fetch_shader(dir: &Path, loader: &str, cancel: &Cancel) -> Res<String> {
    let url = format!("https://api.modrinth.com/v2/project/{SHADER_PROJECT}/version?loaders=%5B%22{loader}%22%5D");
    let versions: Vec<Value> = net::get_json(&url, 4 * 1024 * 1024, Some(cancel)).await?;
    let version = versions.iter().find(|v| v["version_type"] == "release").or(versions.first()).ok_or("Шейдеры MakeUp не нашлись на Modrinth.")?;
    let file = version["files"].as_array().into_iter().flatten().find(|f| f["primary"] == true).or_else(|| version["files"].get(0)).ok_or("Шейдеры MakeUp не нашлись на Modrinth.")?;
    let (Some(name), Some(sha1), Some(url)) = (
        file["filename"].as_str().filter(|n| util::valid_file_name(n) && n.to_ascii_lowercase().ends_with(".zip")),
        file["hashes"]["sha1"].as_str().filter(|s| util::is_hex(s, 40)),
        file["url"].as_str().filter(|u| u.starts_with("https://cdn.modrinth.com/")),
    ) else {
        return Err("Modrinth прислал непонятный файл шейдеров.".into());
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

fn phase_text(phase: &str) -> &'static str {
    match phase {
        "verify" => "Проверяем сборку",
        "account" => "Проверяем аккаунт",
        "minecraft" => "Скачиваем Minecraft",
        "java" => "Скачиваем Java",
        "loader" => "Ставим загрузчик",
        "libraries" => "Скачиваем библиотеки",
        "assets" => "Скачиваем ресурсы игры",
        "mods" => "Готовим моды VORDA",
        "tuning" => "Настраиваем игру",
        "running" => "Игра запущена",
        _ => "Готовим запуск",
    }
}

/// Одна сборка: подготовка → запуск → меню → мир → время в мире (замер FPS, друг) → снимок → выход → проверки.
async fn pack(core: &CoreArc, layout: &crate::runtime::Layout, spec: &PackSpec, options: &Options) -> Vec<Check> {
    let cancel = lock(&CANCEL).clone().unwrap_or_default();
    let mut checks = Vec::new();
    let dir = match tokio::time::timeout(Duration::from_millis(PREPARE_TIMEOUT_MS), prepare(core, layout, spec, &cancel)).await {
        Ok(Ok(dir)) => dir,
        Ok(Err(e)) => {
            checks.push(check("prepare", "Подготовка сборки", if cancel.is_canceled() { Status::Skip } else { Status::Fail }, e));
            return checks;
        }
        Err(_) => {
            checks.push(check("prepare", "Подготовка сборки", Status::Fail, "Подготовка шла дольше 30 минут"));
            return checks;
        }
    };
    let mut prepared = vec![];
    if !spec.mods.is_empty() {
        prepared.push("моды с Modrinth");
    }
    if spec.optifine {
        prepared.push("OptiFine");
    }
    if spec.shaders != Shaders::None {
        prepared.push("шейдеры MakeUp");
    }
    checks.push(check(
        "prepare",
        "Подготовка сборки",
        Status::Ok,
        if prepared.is_empty() { "Сборка и тестовый мир созданы".to_string() } else { format!("Сборка и мир созданы, скачаны: {}", prepared.join(", ")) },
    ));

    let slug = format!("{SLUG_PREFIX}{}", spec.id);
    let friend = spec.friends && options.friend;
    let events: Arc<Mutex<Vec<GameEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let mut deps = match crate::game_deps(core) {
        Ok(d) => d,
        Err(e) => {
            checks.push(check("start", "Запуск игры", Status::Fail, e));
            return finish_pack(spec, &dir, checks, &Signals::default(), None);
        }
    };
    deps.prefs.auto_open_world = false;
    {
        let (events, id) = (events.clone(), spec.id);
        // События игры — только проверке: интерфейс не показывает экран игры и карточку вылета тестовой сборки.
        deps.emit = Arc::new(move |e: &GameEvent| {
            lock(&events).push(e.clone());
            if !matches!(e.phase.as_str(), "closed" | "failed") {
                let text = phase_text(&e.phase);
                let (done, total) = (e.done, e.total);
                update_step(id, |s| {
                    s.now = text.into();
                    s.done = done;
                    s.total = total.filter(|t| *t > 0);
                });
            }
        });
    }
    let (c1, c2) = (core.clone(), core.clone());
    deps.on_exit = Arc::new(move || {
        crate::hotkey::arm(false);
        c1.sleep.set_game(false);
    });
    deps.on_crash = Arc::new(move || {
        crate::hotkey::arm(false);
        c2.sleep.set_game(false);
    });
    let launch = LaunchOptions { world: Some(WORLD.into()), open_world: friend, ..LaunchOptions::default() };
    update_step(spec.id, |s| s.now = "Готовим запуск".into());
    if let Err(e) = core.game.launch(deps, slug.clone(), launch).await {
        let status = if cancel.is_canceled() { Status::Skip } else { Status::Fail };
        let failed = lock(&events).iter().find(|e| e.phase == "failed").cloned();
        checks.push(check("start", "Запуск игры", status, launch_failure(&e, failed.as_ref())));
        return finish_pack(spec, &dir, checks, &Signals::default(), None);
    }
    checks.push(check("start", "Запуск игры", Status::Ok, "Java запустилась"));
    update_step(spec.id, |s| {
        s.now = "Игра загружается".into();
        s.done = None;
        s.total = None;
    });

    let mut signals = Signals::default();
    let mut tail = Tail::new(dir.join("logs").join("latest.log"));
    let started = util::time_ms();
    let (mut menu_at, mut world_at) = (None::<u64>, None::<u64>);
    let mut fps: Option<Value> = None;
    let mut shot: Option<Vec<u8>> = None;
    let ended: &str;
    let want_fps = options.fps && spec.nexus;
    let closed = |events: &Arc<Mutex<Vec<GameEvent>>>| lock(events).iter().any(|e| e.phase == "closed");
    loop {
        wait(1000).await;
        tail.read(&mut signals);
        let now = util::time_ms();
        if closed(&events) {
            ended = "exited";
            break;
        }
        if cancel.is_canceled() {
            ended = "canceled";
            break;
        }
        if signals.menu && menu_at.is_none() {
            menu_at = Some(now);
            update_step(spec.id, |s| s.now = "Главное меню — открываем тестовый мир".into());
        }
        if signals.world() && world_at.is_none() {
            world_at = Some(now);
        }
        match (menu_at, world_at) {
            (None, _) if now - started > MENU_TIMEOUT_MS => {
                ended = "menu-timeout";
                break;
            }
            (Some(m), None) if now - m > WORLD_TIMEOUT_MS => {
                ended = "world-timeout";
                break;
            }
            (_, Some(w)) => {
                let in_world = now - w;
                if fps.is_none() && want_fps {
                    fps = util::read_json::<Value>(&dir.join(".vorda").join("perf.json"), 64 * 1024).ok().flatten().filter(|v| v["avgFps"].as_f64().is_some());
                }
                if shot.is_none() && in_world >= SHOT_AFTER_MS {
                    let pid = core.game.state()["running"]["pid"].as_u64().unwrap_or(0) as u32;
                    if pid != 0 {
                        shot = tokio::task::spawn_blocking(move || screenshot(pid)).await.ok().flatten();
                    }
                    // пустой кадр (окно свёрнуто) — второй попытки не делаем
                    shot.get_or_insert_with(Vec::new);
                }
                let fps_done = !want_fps || fps.is_some() || in_world >= FPS_WAIT_MS;
                let friend_done = !friend || signals.guest().is_some() || SKIP.load(Ordering::Relaxed) || in_world >= FRIEND_WAIT_MS;
                let waiting_friend = friend && !friend_done;
                update(|r| r.waiting = waiting_friend.then(|| "friend".into()));
                let left = if !fps_done { FPS_WAIT_MS.saturating_sub(in_world) } else { IN_WORLD_MS.saturating_sub(in_world) };
                update_step(spec.id, |s| {
                    s.now = if waiting_friend {
                        "В мире. Позови друга: в игре Alt+V → «Позвать» или в лаунчере «Друзья» → «Позвать»".into()
                    } else if !fps_done {
                        format!("В мире: замер FPS, ещё ~{} с", left / 1000)
                    } else {
                        format!("В мире, ещё ~{} с", left / 1000)
                    };
                });
                if in_world >= IN_WORLD_MS && fps_done && friend_done {
                    ended = "done";
                    break;
                }
            }
            _ => {}
        }
    }
    update(|r| r.waiting = None);
    // Выход: остановить процесс (если он ещё идёт) и дождаться закрытия.
    if ended != "exited" {
        update_step(spec.id, |s| s.now = "Закрываем игру".into());
        let _ = core.game.stop();
        let since = util::time_ms();
        while !closed(&events) && util::time_ms() - since < 40_000 {
            wait(500).await;
        }
    }
    tail.read(&mut signals);
    let exited_clean = closed(&events);
    let crash_event = lock(&events).iter().find(|e| e.phase == "closed").and_then(|e| e.crash.clone());

    // Проверки по признакам
    checks.push(if signals.menu {
        check("menu", "Главное меню", Status::Ok, format!("Через {} с после запуска", (menu_at.unwrap_or(started) - started) / 1000))
    } else if ended == "menu-timeout" {
        check("menu", "Главное меню", Status::Fail, "Игра не дошла до меню за 7 минут")
    } else {
        check("menu", "Главное меню", Status::Fail, "Игра закрылась раньше меню")
    });
    checks.push(match (world_at, menu_at) {
        (Some(w), Some(m)) => check("world", "Новый мир", Status::Ok, format!("Создан и загружен за {} с", w.saturating_sub(m) / 1000)),
        (Some(_), None) => check("world", "Новый мир", Status::Ok, "Загружен"),
        _ if ended == "world-timeout" => check("world", "Новый мир", Status::Fail, "Мир не открылся за 4 минуты после меню — посмотри снимок и журнал"),
        _ if signals.menu => check("world", "Новый мир", Status::Fail, "До мира не дошли"),
        _ => check("world", "Новый мир", Status::Skip, "Не дошли"),
    });
    let exit = Exit {
        by_itself: ended == "exited",
        code: lock(&events).iter().find(|e| e.phase == "closed").and_then(|e| e.code),
        crash: crash_event.as_ref().map(|c| {
            // все причины разбора вылета, не только первая (crash.rs → diagnoses)
            let full = core.game.last_crash(Some(&slug));
            let mut list = vec![util::clean_text(c["title"].as_str().unwrap_or("Игра вылетела"), 200)];
            for d in full.as_ref().and_then(|r| r["diagnoses"].as_array()).into_iter().flatten() {
                let text = [d["title"].as_str(), d["explain"].as_str()].into_iter().flatten().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(": ");
                if !text.is_empty() {
                    list.push(util::clean_text(&text, 300));
                }
            }
            list
        }),
        in_world_ms: world_at.map(|w| util::time_ms().saturating_sub(w)),
        accepted_invite: lock(&BRIDGE).contains("socialAnswer"),
    };
    checks.push(stable_check(&exit, &signals));
    if spec.optifine {
        checks.push(match &signals.optifine {
            Some(v) => check("optifine", "OptiFine", Status::Ok, v.replace('_', " ")),
            None if signals.menu => check("optifine", "OptiFine", Status::Fail, "В журнале игры OptiFine нет — он не загрузился"),
            None => check("optifine", "OptiFine", Status::Skip, "Игра не дошла до меню"),
        });
    }
    if !spec.mods.is_empty() {
        checks.push(if signals.sodium { check("sodium", "Sodium", Status::Ok, "Загружен") } else { check("sodium", "Sodium", if signals.menu { Status::Fail } else { Status::Skip }, "В журнале не видно") });
        checks.push(if signals.iris { check("iris", "Iris", Status::Ok, "Загружен") } else { check("iris", "Iris", if signals.menu { Status::Fail } else { Status::Skip }, "В журнале не видно") });
    }
    if spec.shaders != Shaders::None {
        let via = if spec.shaders == Shaders::Iris { "Iris" } else { "OptiFine" };
        checks.push(if signals.shader_pack && signals.shader_errors == 0 {
            check("shaders", "Шейдеры", Status::Ok, format!("MakeUp загружены через {via}"))
        } else if signals.shader_pack {
            check("shaders", "Шейдеры", Status::Warn, format!("MakeUp загружены через {via}, но в журнале есть ошибки шейдеров: {}", signals.shader_errors))
        } else if world_at.is_some() {
            check("shaders", "Шейдеры", Status::Warn, format!("В журнале не видно, что {via} включил MakeUp — посмотри на снимок"))
        } else {
            check("shaders", "Шейдеры", Status::Skip, "В мир не попали")
        });
    }
    let notes = util::read_tail(&dir.join("logs").join("vorda-launch.log"), 256 * 1024).map(|t| launch_notes(&t)).unwrap_or_default();
    if spec.nexus {
        checks.push(if signals.nexus {
            check("nexus", "VORDA Nexus", Status::Ok, "Мод загрузился")
        } else {
            check("nexus", "VORDA Nexus", if signals.menu { Status::Fail } else { Status::Skip }, notes.nexus.clone().unwrap_or_else(|| "Мод не загрузился".into()))
        });
        let seen: Vec<String> = lock(&BRIDGE).iter().cloned().collect();
        checks.push(if !seen.is_empty() {
            check("bridge", "Мод ↔ лаунчер", Status::Ok, format!("Мод обращается к лаунчеру: {}", seen.join(", ")))
        } else if signals.nexus {
            check("bridge", "Мод ↔ лаунчер", Status::Warn, "Мод не обратился к лаунчеру (Alt+V, друзья и голос в игре не заработают)")
        } else {
            check("bridge", "Мод ↔ лаунчер", Status::Skip, "Мод не загрузился")
        });
        let look = dir.join("config").join("vorda-wardrobe.json");
        checks.push(match (&notes.wardrobe_error, util::real_file(&look)) {
            (Some(e), _) => check("cosmetics", "Косметика", Status::Fail, e.clone()),
            (None, true) => check("cosmetics", "Косметика", Status::Ok, "Образ из Мастерской передан моду — как выглядит, видно в игре (F5)"),
            (None, false) if signals.nexus => check("cosmetics", "Косметика", Status::Skip, "Образ в Мастерской не сохранён — нечего показывать"),
            (None, false) => check("cosmetics", "Косметика", Status::Skip, "Мод не загрузился"),
        });
        checks.push(match &fps {
            Some(f) => {
                let avg = f["avgFps"].as_f64().unwrap_or(0.0);
                let low = f["low1"].as_f64().unwrap_or(0.0);
                let detail = format!("В среднем {avg:.0} FPS, 1 % худших кадров — {low:.0} FPS");
                check("fps", "FPS", if avg >= 30.0 { Status::Ok } else { Status::Warn }, if avg >= 30.0 { detail } else { format!("{detail} — играть тяжело") })
            }
            None if !options.fps => check("fps", "FPS", Status::Skip, "Замер выключен"),
            None if world_at.is_some() && signals.nexus => check("fps", "FPS", Status::Warn, fps_missing(spec.minecraft, &signals, &exit)),
            None => check("fps", "FPS", Status::Skip, "Замера нет"),
        });
    }
    if spec.loader.is_some() {
        checks.push(match &notes.link {
            Some(l) if l.contains("мод на месте") => check("link", "VORDA Link", Status::Ok, l.trim_start_matches("VORDA Link: ").to_string()),
            Some(l) => check("link", "VORDA Link", Status::Warn, l.trim_start_matches("VORDA Link: ").to_string()),
            None => check("link", "VORDA Link", Status::Warn, "Лаунчер не отметил мод VORDA Link"),
        });
    }
    if spec.boost {
        let active = util::read_json::<Value>(&dir.join(".vorda").join("boost").join("state.json"), 256 * 1024).ok().flatten().and_then(|s| s["active"].as_array().map(Vec::len)).unwrap_or(0);
        checks.push(if active > 0 {
            check("boost", "FPS-бустер", Status::Ok, format!("Подключено модов: {active}"))
        } else {
            check("boost", "FPS-бустер", Status::Warn, notes.boost.clone().unwrap_or_else(|| "Бустер не подключился".into()))
        });
    }
    if friend {
        checks.push(if signals.serving {
            check("friends-open", "Мир открыт друзьям", Status::Ok, "VORDA Link открыл мир")
        } else {
            check("friends-open", "Мир открыт друзьям", if world_at.is_some() { Status::Fail } else { Status::Skip }, "Мир не открылся друзьям")
        });
        checks.push(match signals.guest() {
            Some(_) => check("friend-join", "Друг зашёл в мир", Status::Ok, "Друг со второго ПК вошёл в мир"),
            None if SKIP.load(Ordering::Relaxed) => check("friend-join", "Друг зашёл в мир", Status::Skip, "Пропущено"),
            None if world_at.is_some() => check("friend-join", "Друг зашёл в мир", Status::Warn, "За 5 минут никто не зашёл"),
            None => check("friend-join", "Друг зашёл в мир", Status::Skip, "В мир не попали"),
        });
        SKIP.store(false, Ordering::Relaxed);
    }
    checks.push(if exited_clean {
        check("exit", "Выход из игры", Status::Ok, if ended == "exited" { "Игра закрылась" } else { "Игра закрыта проверкой" })
    } else {
        check("exit", "Выход из игры", Status::Warn, "Игра не закрылась за 40 с")
    });
    if signals.errors > 0 {
        checks.push(check("errors", "Ошибки в журнале", Status::Ok, format!("Строк с ERROR: {} (для команды; на игру могут не влиять)", signals.errors)));
    }
    if cancel.is_canceled() {
        for c in checks.iter_mut().filter(|c| c.status == Status::Fail) {
            c.status = Status::Skip;
            c.detail = format!("Прервано тестером. {}", c.detail);
        }
    }
    let shot = shot.filter(|s| !s.is_empty());
    if let Some(f) = fps {
        update_step(spec.id, |s| s.fps = Some(json!({"avgFps": f["avgFps"], "low1": f["low1"], "seconds": f["seconds"]})));
    }
    finish_pack(spec, &dir, checks, &signals, shot)
}

/// Неудачный запуск: текст ошибки, этап и все найденные проблемы модов (событие `failed`).
pub fn launch_failure(error: &str, failed: Option<&GameEvent>) -> String {
    let mut reasons = vec![util::clean_text(error, 300)];
    if let Some(e) = failed {
        if let Some(phase) = e.phase_failed.as_deref().filter(|p| !p.is_empty()) {
            reasons.push(format!("этап: {}", phase_text(phase)));
        }
        for issue in e.issues.as_ref().and_then(Value::as_array).into_iter().flatten().take(8) {
            if let Some(d) = issue["detail"].as_str().filter(|d| !d.is_empty() && !error.contains(*d)) {
                reasons.push(util::clean_text(d, 200));
            }
        }
    }
    reasons.join(" · ")
}

/// Как закончилась игра — для проверки «Без вылетов» и объяснения пропавшего замера.
#[derive(Clone, Debug, Default)]
pub struct Exit {
    /// Игра закрылась сама, не проверкой.
    pub by_itself: bool,
    pub code: Option<i32>,
    /// Разбор вылета ядром: заголовок и все находки.
    pub crash: Option<Vec<String>>,
    pub in_world_ms: Option<u64>,
    /// Мод звал «socialAnswer» — в игре приняли приглашение (Nexus сам выходит из мира и закрывает игру).
    pub accepted_invite: bool,
}

fn code_text(code: Option<i32>) -> Option<String> {
    code.map(|c| if c.unsigned_abs() > 0xffff { format!("код выхода {c} (0x{:08X})", c as u32) } else { format!("код выхода {c}") })
}

/// «Без вылетов»: вылет — красное со всеми причинами; штатный выход посреди проверки — жёлтое с объяснением
/// (отчёт 2.0.19: игра вышла сама через 143 с в мире со «Stopping!», проверка писала «вылет»).
pub fn stable_check(exit: &Exit, signals: &Signals) -> Check {
    let world_s = exit.in_world_ms.map(|ms| format!("через {} с в мире", ms / 1000));
    if let Some(list) = &exit.crash {
        let mut reasons = list.clone();
        reasons.extend(signals.crash.iter().map(|l| format!("в журнале: {l}")));
        reasons.extend(code_text(exit.code));
        reasons.extend(world_s);
        return check("stable", "Без вылетов", Status::Fail, reasons.join(" · "));
    }
    if !exit.by_itself {
        return match exit.in_world_ms {
            Some(ms) => check("stable", "Без вылетов", Status::Ok, format!("{} с в мире", ms / 1000)),
            None => check("stable", "Без вылетов", Status::Skip, "В мир не попали"),
        };
    }
    if let Some(line) = &signals.crash {
        let mut reasons = vec![format!("Игра упала: {line}")];
        reasons.extend(code_text(exit.code));
        reasons.extend(world_s);
        return check("stable", "Без вылетов", Status::Fail, reasons.join(" · "));
    }
    if signals.stopping || exit.accepted_invite {
        let mut reasons = vec![format!("Игра закрылась сама, без вылета{}", world_s.map(|w| format!(" ({w})")).unwrap_or_default())];
        if exit.accepted_invite {
            reasons.push("в игре приняли приглашение друга — Nexus выходит из мира и закрывает игру сам".into());
        } else {
            reasons.push("штатный выход («Stopping!»): окно игры закрыли или игру закрыл мод".into());
        }
        reasons.push("замер и остальные проверки сборки — по тому, что успели".into());
        reasons.extend(code_text(exit.code).filter(|_| exit.code != Some(0)));
        return check("stable", "Без вылетов", Status::Warn, reasons.join(" · "));
    }
    let mut reasons = vec!["Игра закрылась сама раньше времени, отчёта о вылете нет".to_string()];
    reasons.extend(code_text(exit.code));
    reasons.extend(world_s);
    let status = if exit.code.is_some_and(|c| c != 0) { Status::Fail } else { Status::Warn };
    check("stable", "Без вылетов", status, reasons.join(" · "))
}

/// Почему нет замера FPS — все причины, какие видно.
pub fn fps_missing(minecraft: &str, signals: &Signals, exit: &Exit) -> String {
    let mut reasons = vec![format!("Nexus{} не записал замер (.vorda/perf.json)", signals.nexus_version.as_ref().map(|v| format!(" {v}")).unwrap_or_default())];
    if let Some(ms) = exit.in_world_ms {
        reasons.push(format!("в мире {} с", ms / 1000));
    }
    let old = signals.nexus_version.as_deref().is_some_and(|v| crate::content::compare_versions(v, "1.6.1").is_lt());
    if old && minecraft != crate::challenge::MINECRAFT {
        reasons.push(format!("в Nexus до 1.6.1 замер FPS был только в сборке для {} — для {minecraft} его нет", crate::challenge::MINECRAFT));
    }
    if exit.by_itself {
        reasons.push("игра закрылась раньше, чем замер закончился".into());
    }
    reasons.push("замеру нужны 2 минуты в мире без открытых окон (пауза, чат, Alt+V его останавливают)".into());
    reasons.join(" · ")
}

/// Журналы сборки — в рабочую папку (без личного), снимок — в шаг, сборка — прочь.
fn finish_pack(spec: &PackSpec, dir: &Path, checks: Vec<Check>, signals: &Signals, shot: Option<Vec<u8>>) -> Vec<Check> {
    let work = lock(&RUN).as_ref().map(|r| r.work.join("logs").join(spec.id));
    if let Some(out) = work {
        let _ = std::fs::create_dir_all(&out);
        let mut names: Vec<String> = signals.user.iter().cloned().collect();
        names.extend(signals.players.iter().filter(|p| Some(*p) != signals.user.as_ref()).cloned());
        let copy = |from: &Path, name: &str, max: u64| {
            if let Some(text) = util::read_tail(from, max) {
                let clean = mask_names(&crate::redact::redact_log(&text), &names).replace('\u{0}', "");
                let _ = std::fs::write(out.join(name), clean);
            }
        };
        copy(&dir.join("logs").join("latest.log"), "latest.log", 2 * 1024 * 1024);
        copy(&dir.join("logs").join("vorda-launch.log"), "vorda-launch.log", 512 * 1024);
        let mut crashes: Vec<PathBuf> = std::fs::read_dir(dir.join("crash-reports")).into_iter().flatten().flatten().map(|e| e.path()).collect();
        crashes.extend(std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("hs_err_pid"))));
        for path in crashes.iter().filter(|p| util::real_file(p)).take(3) {
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if crate::crash_send::site_name_ok(&name) {
                copy(path, &name, 1024 * 1024);
            }
        }
    }
    let has = shot.is_some();
    update_step(spec.id, |s| {
        s.screenshot = shot;
        s.has_screenshot = has;
    });
    remove_dir(dir);
    checks
}

/// Сохранить архив отчёта на рабочий стол (нет его — в папку проверки).
pub fn build_report(core: &crate::Core) -> Res<PathBuf> {
    let run = lock(&RUN).clone().ok_or("Проверки ещё не было.")?;
    let date: String = run.started_at.chars().take(10).collect();
    let desktop = core.app.get().and_then(|a| tauri::Manager::path(a).desktop_dir().ok()).filter(|d| util::real_dir(d));
    let folder = desktop.unwrap_or_else(|| run.work.clone());
    let mut out = folder.join(format!("VORDA-проверка-{date}.zip"));
    let mut n = 2;
    while out.exists() && run.report.as_deref() != Some(&out.display().to_string()) {
        out = folder.join(format!("VORDA-проверка-{date}-{n}.zip"));
        n += 1;
    }
    write_zip(&run, &out)?;
    Ok(out)
}

/// «Отправить команде»: обращение на сайте с итогом и журналами сборки, где что-то не так.
pub async fn send(core: &crate::Core) -> Res<String> {
    let run = lock(&RUN).clone().ok_or("Проверки ещё не было.")?;
    if run.state == "running" {
        return Err("Дождись конца проверки.".into());
    }
    let payload = send_payload(&run, uuid4().ok_or("Не удалось подготовить отчёт.")?);
    let reply = core.accounts.api("POST", "support/crash-report", Some(payload)).await?;
    if !(200..300).contains(&reply.status) {
        let text = reply.data["error"].as_str().map(|t| util::clean_text(t, 200)).filter(|t| !t.is_empty());
        return Err(text.unwrap_or_else(|| if reply.status == 429 { "Сайт принимает не больше 5 отчётов в час — попробуй позже.".into() } else { format!("Сайт не принял отчёт (HTTP {}).", reply.status) }));
    }
    let id = reply.data["id"].as_str().map(|s| util::clean_text(s, 64)).unwrap_or_else(|| "—".into());
    update(|r| r.sent = Some(id.clone()));
    Ok(id)
}

// ---------- команды ----------

type CoreState<'a> = tauri::State<'a, Arc<crate::Core>>;

#[tauri::command]
pub fn selftest_status() -> Option<Value> {
    view()
}

#[tauri::command]
pub fn selftest_start(core: CoreState<'_>, options: Option<Options>) -> Res<Value> {
    start(core.inner().clone(), options.unwrap_or(Options { fps: true, ..Options::default() }))
}

#[tauri::command]
pub async fn selftest_cancel(core: CoreState<'_>) -> Res<bool> {
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || cancel(&core)).await.map_err(|_| "Операция прервалась.".to_string())
}

#[tauri::command]
pub fn selftest_skip() {
    skip();
}

#[tauri::command]
pub fn selftest_voice(result: Value) {
    voice_result(result);
}

#[tauri::command]
pub fn selftest_guest(joined: bool, note: Option<String>) {
    guest_result(json!({"joined": joined, "note": util::clean_text(note.as_deref().unwrap_or(""), 300)}));
}

#[tauri::command]
pub async fn selftest_report(core: CoreState<'_>) -> Res<String> {
    let core = core.inner().clone();
    let path = tauri::async_runtime::spawn_blocking(move || build_report(&core)).await.map_err(|_| "Операция прервалась.".to_string())??;
    let text = path.display().to_string();
    update(|r| r.report = Some(text.clone()));
    Ok(text)
}

/// Показать архив в Проводнике (папку, где он лежит).
#[tauri::command]
pub fn selftest_open_report() -> Res<()> {
    let path = lock(&RUN).as_ref().and_then(|r| r.report.clone()).ok_or("Отчёта ещё нет.")?;
    let folder = Path::new(&path).parent().ok_or("Папка отчёта не найдена.")?.to_path_buf();
    crate::system::open_folder(&folder)
}

#[tauri::command]
pub async fn selftest_send(core: CoreState<'_>) -> Res<String> {
    let core = core.inner().clone();
    send(&core).await
}

#[tauri::command]
pub fn selftest_clear() -> bool {
    clear()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Мини-читатель NBT для проверки level.dat: (тип, имя) верхнего уровня и плоский список имён → значение.
    fn read_nbt(bytes: &[u8]) -> Vec<(String, String)> {
        fn s(b: &[u8], i: &mut usize) -> String {
            let n = u16::from_be_bytes([b[*i], b[*i + 1]]) as usize;
            *i += 2;
            let out = String::from_utf8(b[*i..*i + n].to_vec()).unwrap();
            *i += n;
            out
        }
        fn payload(b: &[u8], i: &mut usize, kind: u8, path: &str, out: &mut Vec<(String, String)>) {
            match kind {
                1 => {
                    out.push((path.into(), (b[*i] as i8).to_string()));
                    *i += 1;
                }
                3 => {
                    out.push((path.into(), i32::from_be_bytes(b[*i..*i + 4].try_into().unwrap()).to_string()));
                    *i += 4;
                }
                4 => {
                    out.push((path.into(), i64::from_be_bytes(b[*i..*i + 8].try_into().unwrap()).to_string()));
                    *i += 8;
                }
                8 => {
                    let v = s(b, i);
                    out.push((path.into(), v));
                }
                10 => loop {
                    let k = b[*i];
                    *i += 1;
                    if k == 0 {
                        break;
                    }
                    let name = s(b, i);
                    payload(b, i, k, &format!("{path}/{name}"), out);
                },
                _ => panic!("тип {kind}"),
            }
        }
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(bytes).read_to_end(&mut raw).unwrap();
        let mut i = 0;
        assert_eq!(raw[0], 10);
        i += 1;
        let root = s(&raw, &mut i);
        assert_eq!(root, "");
        let mut out = Vec::new();
        payload(&raw, &mut i, 10, "", &mut out);
        assert_eq!(i, raw.len(), "лишние байты в конце");
        out
    }

    #[test]
    fn level_dat_is_valid_old_format_world() {
        let fields = read_nbt(&level_dat("VORDA Проверка", SEED, 1_700_000_000_000));
        let get = |k: &str| fields.iter().find(|(p, _)| p == k).map(|(_, v)| v.as_str());
        assert_eq!(get("/Data/LevelName"), Some("VORDA Проверка"));
        assert_eq!(get("/Data/version"), Some("19133"));
        assert_eq!(get("/Data/DataVersion"), Some("1343"));
        assert_eq!(get("/Data/Version/Name"), Some("1.12.2"));
        assert_eq!(get("/Data/RandomSeed"), Some(SEED.to_string().as_str()));
        assert_eq!(get("/Data/generatorName"), Some("default"));
        assert_eq!(get("/Data/initialized"), Some("0"));
        assert_eq!(get("/Data/Difficulty"), Some("0"));
        assert_eq!(get("/Data/GameRules/doMobSpawning"), Some("false"));
    }

    /// Мир для живой проверки выделенным сервером Minecraft (он открывает `world/level.dat` так же, как игра):
    /// `VORDA_SELFTEST_WORLD=<папка> cargo test --lib selftest_world_file -- --ignored`.
    #[test]
    #[ignore]
    fn selftest_world_file() {
        let dir = PathBuf::from(std::env::var("VORDA_SELFTEST_WORLD").expect("VORDA_SELFTEST_WORLD"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("level.dat"), level_dat(WORLD_TITLE, SEED, util::time_ms())).unwrap();
    }

    #[test]
    fn signals_from_vanilla_forge_fabric_logs() {
        let log = "\
[18:00:01] [main/INFO]: Setting user: Steve_77
[18:00:02] [main/INFO]: Loading 85 mods:
\t- fabricloader 0.16.10
\t- iris 1.8.8+mc1.21.1
\t- sodium 0.6.13+mc1.21.1
\t   |-- fabric-api-base 0.4.42
[18:00:03] [main/INFO]: [OptiFine] OptiFine_1.20.1_HD_U_I6
[18:00:10] [Render thread/INFO]: VORDA Nexus 1.5.3 initialized. Panel, emote wheel (103 moves)
[18:00:20] [Render thread/INFO]: Sound engine started
[18:00:30] [Render thread/INFO]: [Iris] Using shaderpack: MakeUp-UltraFast-9.6b.zip
[18:00:40] [Server thread/INFO]: Steve_77[local:E:1a2b3c] logged in with entity id 12 at (0.5, 70.0, 0.5)
[18:00:41] [Server thread/INFO]: [STDOUT]: [VORDA] Started serving on 51234
[18:00:42] [Server thread/ERROR]: something broke
[18:01:40] [Server thread/INFO]: Alex_2[/127.0.0.1:50000] logged in with entity id 40 at (1.0, 70.0, 1.0)
";
        let mut s = Signals::default();
        for line in log.lines() {
            s.feed(line);
        }
        assert_eq!(s.user.as_deref(), Some("Steve_77"));
        assert!(s.menu && s.world() && s.nexus && s.iris && s.sodium && s.shader_pack && s.serving);
        assert_eq!(s.optifine.as_deref(), Some("OptiFine_1.20.1_HD_U_I6"));
        assert_eq!(s.players, vec!["Steve_77".to_string(), "Alex_2".to_string()]);
        assert_eq!(s.guest().map(String::as_str), Some("Alex_2"));
        assert_eq!((s.errors, s.shader_errors), (1, 0));
        assert!(s.crash.is_none());
        let mut c = Signals::default();
        c.feed("[18:02:00] [Render thread/FATAL]: #@!@# Game crashed! Crash report saved to: #@!@# C:\\x\\crash.txt");
        assert!(c.crash.is_some() && !c.world());
        // мод «iris-addon» и строка про ирисы — не Iris
        let mut n = Signals::default();
        n.feed("\t- irisflw 1.0");
        n.feed("[main/INFO]: planting irises");
        assert!(!n.iris);
    }

    /// Отчёт Player2 (2.0.19, Fabric + Iris): в мире с 09:44:02, в 09:46:25 штатное «Stopping!» — это не вылет.
    #[test]
    fn clean_exit_is_not_a_crash_and_all_reasons_are_listed() {
        let mut s = Signals::default();
        for line in [
            "[09:43:40] [Render thread/INFO]: VORDA Nexus 1.6.0 initialized. Panel, emote wheel (103 moves)",
            "[09:44:02] [Server thread/INFO]: Steve[local:E:1] logged in with entity id 1 at (0.5, 70.0, 0.5)",
            "[09:46:25] [Render thread/INFO]: Stopping!",
        ] {
            s.feed(line);
        }
        assert!(s.stopping && s.world());
        assert_eq!(s.nexus_version.as_deref(), Some("1.6.0"));
        let exit = Exit { by_itself: true, code: Some(0), in_world_ms: Some(143_000), ..Exit::default() };
        let c = stable_check(&exit, &s);
        assert_eq!(c.status, Status::Warn, "{}", c.detail);
        assert!(c.detail.contains("без вылета") && c.detail.contains("143 с") && c.detail.contains("Stopping!"), "{}", c.detail);
        // в игре приняли приглашение (мост видел socialAnswer)
        let c = stable_check(&Exit { accepted_invite: true, ..exit.clone() }, &s);
        assert!(c.detail.contains("приняли приглашение"), "{}", c.detail);
        // замер FPS: все причины, включая старый Nexus для 1.21.1
        let why = fps_missing("1.21.1", &s, &exit);
        assert!(why.contains("Nexus 1.6.0") && why.contains("для 1.21.1 его нет") && why.contains("закрылась раньше") && why.contains("2 минуты"), "{why}");
        assert!(!fps_missing(crate::challenge::MINECRAFT, &s, &Exit { by_itself: false, ..exit.clone() }).contains("его нет"));
        // настоящий вылет: все находки разбора, строка журнала и код выхода
        let mut crash = Signals::default();
        crash.feed("[09:45:00] [Render thread/FATAL]: Game crashed!");
        let c = stable_check(
            &Exit { by_itself: true, code: Some(-1_073_740_940), crash: Some(vec!["Шейдеры уронили игру".into(), "Драйвер: обнови драйвер".into()]), in_world_ms: Some(60_000), accepted_invite: false },
            &crash,
        );
        assert_eq!(c.status, Status::Fail);
        for part in ["Шейдеры уронили игру", "Драйвер: обнови драйвер", "Game crashed!", "0xC0000374", "60 с"] {
            assert!(c.detail.contains(part), "{part} нет в «{}»", c.detail);
        }
        // закрылась сама с ненулевым кодом без отчёта — красное; проверка закрыла сама — зелёное
        assert_eq!(stable_check(&Exit { by_itself: true, code: Some(1), ..Exit::default() }, &Signals::default()).status, Status::Fail);
        assert_eq!(stable_check(&Exit { by_itself: false, in_world_ms: Some(130_000), ..Exit::default() }, &s).status, Status::Ok);
        // неудачный запуск — ошибка, этап и все проблемы модов
        let failed = GameEvent { phase: "failed".into(), phase_failed: Some("mods".into()), issues: Some(json!([{"detail": "Мод A требует B"}, {"detail": "Мод C конфликтует с D"}])), ..GameEvent::default() };
        let t = launch_failure("Сборка не запустится: Мод A требует B", Some(&failed));
        assert_eq!(t, "Сборка не запустится: Мод A требует B · этап: Готовим моды VORDA · Мод C конфликтует с D");
    }

    #[test]
    fn tail_reads_only_new_complete_lines() {
        let dir = std::env::temp_dir().join(format!("vorda-selftest-tail-{}", util::time_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("latest.log");
        std::fs::write(&path, "[main/INFO]: Sound engine started\n[Server thread/INFO]: Bob[local] logged in with en").unwrap();
        let mut tail = Tail::new(path.clone());
        let mut s = Signals::default();
        tail.read(&mut s);
        assert!(s.menu && !s.world());
        std::fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(b"tity id 1 at (0, 0, 0)\n").unwrap();
        tail.read(&mut s);
        assert_eq!(s.players, vec!["Bob".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn launch_notes_pick_vorda_lines() {
        let n = launch_notes("[12:00] [VORDA] Nexus: добавлен в сборку\n[12:00] [VORDA] VORDA Link: мод на месте 1.0.4 (сайт)\nx\n[12:01] [VORDA] FPS-бустер: 5 модов подключено, без: —.\n[12:01] [VORDA] Образ Мастерской не записан: нет места");
        assert_eq!(n.nexus.as_deref(), Some("Nexus: добавлен в сборку"));
        assert!(n.link.unwrap().contains("мод на месте"));
        assert!(n.boost.unwrap().contains("5 модов"));
        assert!(n.wardrobe_error.is_some());
    }

    #[test]
    fn png_and_shrink() {
        // 4×2 BGRA: левая половина красная, правая синяя → 2×1 после уменьшения вдвое
        let mut bgra = Vec::new();
        for _ in 0..2 {
            for x in 0..4 {
                bgra.extend_from_slice(if x < 2 { &[0, 0, 200, 255] } else { &[200, 0, 0, 255] });
            }
        }
        let (w, h, rgb) = shrink_bgra(4, 2, &bgra, 2).unwrap();
        assert_eq!((w, h), (2, 1));
        assert_eq!(rgb, vec![200, 0, 0, 0, 0, 200]);
        assert!(shrink_bgra(4, 2, &[0u8; 32], 4).is_none(), "чёрный кадр");
        let png = png(w, h, &rgb);
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
        assert_eq!(&png[12..16], b"IHDR");
        // CRC IHDR известного заголовка 2×1 RGB8
        assert_eq!(u32::from_be_bytes(png[29..33].try_into().unwrap()), crc_ref(&png[12..29]));
        assert!(png.ends_with(&[0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82]));
    }

    fn crc_ref(bytes: &[u8]) -> u32 {
        let mut crc = !0u32;
        for &b in bytes {
            crc ^= b as u32;
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xedb8_8320 & (!(crc & 1)).wrapping_add(1));
            }
        }
        !crc
    }

    fn sample_run(work: PathBuf) -> Run {
        let mut a = Step::new("fabric-iris", "Fabric <1.21.1>", "что");
        a.checks = vec![check("menu", "Главное меню", Status::Ok, "За 30 с"), check("shaders", "Шейдеры", Status::Warn, "не видно")];
        a.status = verdict(&a.checks);
        a.screenshot = Some(png(1, 1, &[10, 20, 30]));
        let mut b = Step::new("forge-optifine", "Forge", "");
        b.checks = vec![check("optifine", "OptiFine", Status::Fail, "нет")];
        b.status = verdict(&b.checks);
        Run { id: "1".into(), started_at: "2026-12-04T18:00:00Z".into(), state: "done".into(), launcher_version: "2.0.19".into(), steps: vec![a, b], work, system: json!({"os": "Windows 10", "gpu": "GTX <1060>"}), ..Run::default() }
    }

    #[test]
    fn verdicts_report_and_payload() {
        assert_eq!(verdict(&[check("a", "", Status::Ok, ""), check("b", "", Status::Skip, "")]), Status::Ok);
        assert_eq!(verdict(&[check("a", "", Status::Skip, "")]), Status::Skip);
        assert_eq!(verdict(&[check("a", "", Status::Warn, ""), check("b", "", Status::Fail, "")]), Status::Fail);
        let dir = std::env::temp_dir().join(format!("vorda-selftest-report-{}", util::time_ms()));
        std::fs::create_dir_all(dir.join("logs").join("forge-optifine")).unwrap();
        std::fs::write(dir.join("logs").join("forge-optifine").join("latest.log"), "[main/INFO]: hello").unwrap();
        std::fs::write(dir.join("logs").join("forge-optifine").join("crash-2026-12-04_18.00.01-client.txt"), "boom").unwrap();
        std::fs::write(dir.join("logs").join("forge-optifine").join("notes.txt"), "не для сайта").unwrap();
        let run = sample_run(dir.clone());
        assert_eq!(tally(&run), (1, 1, 1));
        let html = report_html(&run);
        assert!(html.contains("Не работает: 1") && html.contains("Fabric &lt;1.21.1&gt;") && html.contains("GTX &lt;1060&gt;"));
        assert!(html.contains("data:image/png;base64,iVBORw0KGgo"));
        assert!(!html.contains("http://") && !html.contains("https://"), "без внешних ссылок");
        let p = send_payload(&run, "00000000-0000-4000-8000-000000000000".into());
        assert_eq!(p["packId"], "vorda-selftest-forge-optifine");
        assert_eq!(p["loader"], "forge");
        let names: Vec<&str> = p["files"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect();
        assert_eq!(names, vec!["ui-diagnostics.jsonl", "crash-2026-12-04_18.00.01-client.txt", "latest.log"]);
        assert!(p["message"].as_str().unwrap().contains("[НЕТ] Forge — OptiFine: нет."));
        let zip_path = dir.join("r.zip");
        write_zip(&run, &zip_path).unwrap();
        let mut z = zip::ZipArchive::new(std::fs::File::open(&zip_path).unwrap()).unwrap();
        let mut names: Vec<String> = (0..z.len()).map(|i| z.by_index(i).unwrap().name().to_string()).collect();
        names.sort();
        assert!(names.contains(&"svodka.html".to_string()) && names.contains(&"summary.json".to_string()) && names.contains(&"logs/forge-optifine/latest.log".to_string()));
        let mut summary = String::new();
        z.by_name("summary.json").unwrap().read_to_string(&mut summary).unwrap();
        let v: Value = serde_json::from_str(&summary).unwrap();
        assert_eq!(v["tally"]["fail"], 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn names_masked_and_voice_guest_checks() {
        let masked = mask_names("Setting user: Steve_77\nAlex_2 joined; Steve_77 left; Al stays", &["Steve_77".into(), "Alex_2".into(), "Al".into()]);
        assert_eq!(masked, "Setting user: <ник>\n<ник друга> joined; <ник> left; Al stays");
        let v = voice_checks(Ok(200), Some(&json!({"mic": "ok", "level": 0.12, "rtc": true, "devices": 2})));
        assert_eq!(v.iter().map(|c| c.status).collect::<Vec<_>>(), vec![Status::Ok, Status::Ok, Status::Ok]);
        let v = voice_checks(Ok(404), Some(&json!({"mic": "denied", "rtc": false})));
        assert_eq!(v.iter().map(|c| c.status).collect::<Vec<_>>(), vec![Status::Warn, Status::Fail, Status::Fail]);
        assert_eq!(voice_checks(Err("нет сети".into()), None)[1].status, Status::Skip);
        assert_eq!(guest_checks(Some(&json!({"joined": true, "note": ""})))[0].detail, "Зашёл.");
        assert_eq!(guest_checks(None)[0].status, Status::Skip);
    }

    #[test]
    fn leftovers_only_marked_folders() {
        let root = std::env::temp_dir().join(format!("vorda-selftest-left-{}", util::time_ms()));
        let ours = root.join("vorda-selftest-fabric-iris");
        let foreign = root.join("vorda-selftest-mine");
        std::fs::create_dir_all(&ours).unwrap();
        std::fs::create_dir_all(&foreign).unwrap();
        let mut m = Map::new();
        m.insert("source".into(), json!(SOURCE));
        library::write_manifest(&ours, &m).unwrap();
        let mut f = Map::new();
        f.insert("source".into(), json!("custom"));
        library::write_manifest(&foreign, &f).unwrap();
        assert_eq!(leftovers(&root), vec![ours.clone()]);
        assert_eq!(cleanup(&root), 1);
        assert!(!ours.exists() && foreign.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn packs_and_options() {
        assert_eq!(PACKS.len(), 4);
        assert!(PACKS.iter().all(|p| util::valid_slug(&format!("{SLUG_PREFIX}{}", p.id))));
        assert!(spec("challenge").unwrap().boost && spec("fabric-iris").unwrap().friends);
        let o = options_txt("1.20.1");
        assert!(o.contains("pauseOnLostFocus:false\n") && o.contains("lang:ru_ru") && o.contains("onboardAccessibility:false"));
        assert_eq!(b64(b"Ma"), "TWE=");
        assert_eq!(b64(b"Man"), "TWFu");
        assert_eq!(crate::parse_deep_link("vorda://selftest").unwrap(), json!({"kind": "selftest", "guest": false}));
        assert_eq!(crate::parse_deep_link("vorda://selftest/guest").unwrap()["guest"], true);
        assert!(crate::parse_deep_link("vorda://selftest/evil").is_none());
    }
}
