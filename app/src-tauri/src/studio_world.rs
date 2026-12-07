//! «Студия» → «Мир и спавн» (docs/handoff/studio-world.md, каркас — docs/handoff/studio.md).
//!
//! Автор сборки прикладывает карту: свой мир из сборки, постройку из Музея, файл `.nbt`/`.schem`/`.litematic` или
//! результат ИИ-строителя. Два режима:
//!   • «Мир-шаблон» — копия мира автора (без его инвентаря и статистики);
//!   • «Постройка в новом мире» — свой `level.dat` (сид, генерация, правила) и датапак, который при первом входе
//!     ставит постройку частями (`place template`) и встречает игрока: точка спавна, взгляд, режим, стартовый набор.
//!   Стартовой книги здесь нет: она одна на сборку, в «Проверке и выпуске» (studio_publish). Старое поле `book`
//!   в config.json просто пропускается при чтении.
//! В сборке: `vorda-studio/world/` — `config.json`, `source.vsw` (постройка), `template.zip` (стартовый мир целиком).
//! Мир игрока — `saves/<папка>` + метка `vorda-studio.json`; что уже создано — `.vorda/studio-world.json`.
//!
//! Безопасность: до любого изменения файлов сборки — снимок «Машины времени» (packtools::begin, откат — undo);
//! мир игрока не перезаписывается никогда (новая версия карты — новый мир рядом, по согласию игрока); пути — только
//! внутри сборки (`util::safe_relative`, `valid_file_name`), размеры файлов и миров ограничены.
pub mod formats;
pub mod pack;

use crate::{library, museum, packtools, util, Core, Res};
use formats::Structure;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::State;

const DIR: &str = "vorda-studio/world";
const CONFIG: &str = "config.json";
const SOURCE: &str = "source.vsw";
const TEMPLATE: &str = "template.zip";
/// Постройка, выбранная, но ещё не сохранённая («Сохранить» переносит её в сборку). Вне снимков и выпуска.
const STAGED: &str = ".vorda/studio-world-staged.vsw";
/// Что уже создано у этого игрока: папка мира и версия карты.
const PLAYED: &str = ".vorda/studio-world.json";
const MARK: &str = "vorda-studio.json";
const UNDO_KIND: &str = "studio-world";
/// Мир-шаблон — до 1,5 ГБ: он едет вместе со сборкой.
const MAX_WORLD: u64 = 1_536 * 1024 * 1024;
const MAX_ENTRIES: usize = 200_000;
/// Запас на диске сверх размера мира.
const SPARE: u64 = 300 * 1024 * 1024;

type CoreState<'a> = State<'a, Arc<Core>>;

// ---------------------------------------------------------------------------------------------
// Настройки

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct SourceInfo {
    /// world | museum | file | ai | "" (не выбрано)
    pub kind: String,
    /// Папка мира, id снимка Музея или имя файла
    pub reference: String,
    pub title: String,
    pub size: [usize; 3],
    pub blocks: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct KitItem {
    pub id: String,
    pub count: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct WorldConfig {
    /// Версия карты: растёт при каждом «Сохранить». Игрок со старой версией получает вопрос.
    pub version: u32,
    /// template — мир-шаблон; structure — постройка в новом мире
    pub mode: String,
    pub source: SourceInfo,
    /// Имя мира у игрока
    pub name: String,
    pub seed: String,
    /// normal | flat | void
    pub generator: String,
    /// Деревни, храмы и прочие структуры генерации
    pub structures: bool,
    /// Нижний угол постройки после поворота (x, y, z)
    pub place: [i32; 3],
    /// 0 | 90 | 180 | 270 — по часовой
    pub rotation: u16,
    /// Ставить и воздух постройки (расчистить место)
    pub clear_air: bool,
    /// Высота — по поверхности мира в центре постройки (place.y тогда — только для превью)
    pub surface: bool,
    /// Насколько основание уходит под поверхность (режим surface)
    pub sink: i32,
    pub spawn: [i32; 3],
    /// Поворот взгляда: 0 — юг, 90 — запад, 180 — север, -90 — восток (как в игре)
    pub yaw: f32,
    pub pitch: f32,
    /// peaceful | easy | normal | hard
    pub difficulty: String,
    /// survival | creative | adventure | spectator
    pub gamemode: String,
    pub hardcore: bool,
    pub cheats: bool,
    /// Время суток при старте (0 — утро, 6000 — полдень, 13000 — ночь)
    pub day_time: i64,
    /// gamerule → true/false или число
    pub rules: BTreeMap<String, Value>,
    pub kit: Vec<KitItem>,
    /// «Играть» в карточке сборки — сразу в этот мир
    pub autostart: bool,
}

impl Default for WorldConfig {
    fn default() -> Self {
        Self {
            version: 0,
            mode: "structure".into(),
            source: SourceInfo::default(),
            name: "Мир".into(),
            seed: String::new(),
            generator: "normal".into(),
            structures: true,
            place: [0, 64, 0],
            rotation: 0,
            clear_air: true,
            surface: false,
            sink: 0,
            spawn: [0, 65, 0],
            yaw: 180.0,
            pitch: 0.0,
            difficulty: "normal".into(),
            gamemode: "survival".into(),
            hardcore: false,
            cheats: false,
            day_time: 1000,
            rules: BTreeMap::new(),
            kit: Vec::new(),
            autostart: true,
        }
    }
}

const MAX_XZ: i32 = 29_999_000;

fn clean_text(t: &str, max_chars: usize) -> String {
    t.chars().filter(|c| !c.is_control() || *c == '\n').take(max_chars).collect::<String>()
}

/// Предмет `ns:path` — латиница в нижнем регистре, цифры, `_-./`.
pub fn valid_item(id: &str) -> bool {
    id.len() <= 120 && formats::valid_state(id) && !id.contains('[')
}

impl WorldConfig {
    /// Строгая проверка: всё, что идёт в команды датапака, — из белых списков, чисел и чистого текста.
    pub fn validate(&mut self) -> Res<()> {
        let one_of = |v: &str, list: &[&str], what: &str| if list.contains(&v) { Ok(()) } else { Err(format!("Неизвестное значение «{what}».")) };
        one_of(&self.mode, &["template", "structure"], "режим")?;
        one_of(&self.generator, &["normal", "flat", "void"], "генерация")?;
        one_of(&self.difficulty, &["peaceful", "easy", "normal", "hard"], "сложность")?;
        one_of(&self.gamemode, &["survival", "creative", "adventure", "spectator"], "режим игры")?;
        self.name = clean_text(self.name.trim(), 48).replace('\n', " ");
        if self.name.trim().is_empty() {
            self.name = "Мир".into();
        }
        self.seed = clean_text(self.seed.trim(), 32).replace('\n', "");
        for p in [&self.place, &self.spawn] {
            if p[0].abs() > MAX_XZ || p[2].abs() > MAX_XZ || !(-64..=319).contains(&p[1]) {
                return Err("Координаты вне мира: x и z — до ±29 999 000, высота — от −64 до 319.".into());
            }
        }
        if ![0, 90, 180, 270].contains(&self.rotation) {
            return Err("Поворот — 0, 90, 180 или 270°.".into());
        }
        self.sink = self.sink.clamp(0, 128);
        self.yaw = if self.yaw.is_finite() { ((self.yaw + 180.0).rem_euclid(360.0)) - 180.0 } else { 0.0 };
        self.pitch = if self.pitch.is_finite() { self.pitch.clamp(-90.0, 90.0) } else { 0.0 };
        self.day_time = self.day_time.clamp(0, 24_000);
        if self.rules.len() > 40 {
            return Err("Слишком много правил мира.".into());
        }
        for (k, v) in &self.rules {
            let key_ok = (2..=40).contains(&k.len()) && k.bytes().all(|b| b.is_ascii_alphabetic());
            let val_ok = v.is_boolean() || v.as_i64().is_some_and(|n| (i32::MIN as i64..=i32::MAX as i64).contains(&n));
            if !key_ok || !val_ok {
                return Err(format!("Правило мира «{}» задано неверно.", clean_text(k, 40)));
            }
        }
        if self.kit.len() > 36 {
            return Err("В стартовом наборе — не больше 36 предметов.".into());
        }
        for k in &mut self.kit {
            k.id = k.id.trim().to_ascii_lowercase();
            if !k.id.contains(':') {
                k.id = format!("minecraft:{}", k.id);
            }
            if !valid_item(&k.id) || !(1..=6400).contains(&k.count) {
                return Err(format!("Предмет «{}» задан неверно.", clean_text(&k.id, 60)));
            }
        }
        let kinds = ["", "world", "museum", "file", "ai"];
        one_of(&self.source.kind, &kinds, "источник карты")?;
        self.source.title = clean_text(&self.source.title, 80).replace('\n', " ");
        if self.mode == "template" && (self.source.kind != "world" || !util::valid_file_name(&self.source.reference)) {
            return Err("Для мира-шаблона выбери мир из этой сборки.".into());
        }
        if self.mode == "structure" && self.source.kind == "world" {
            return Err("Свой мир идёт только «Миром-шаблоном».".into());
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------
// Пути и чтение

fn root(dir: &Path) -> PathBuf {
    dir.join(DIR)
}

pub fn read_config(dir: &Path) -> Option<WorldConfig> {
    util::read_json::<WorldConfig>(&root(dir).join(CONFIG), 256 * 1024).ok().flatten()
}

fn pack_mc(dir: &Path) -> Res<(String, String)> {
    let m = library::read_manifest(dir)?;
    let t = |k: &str| m.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    Ok((t("minecraft"), t("loader")))
}

fn read_structure(path: &Path) -> Res<Structure> {
    let raw = util::read_limited(path, (formats::MAX_FILE * 4) as u64)?.ok_or("Постройка не найдена — выбери карту заново.")?;
    formats::load(&raw)
}

fn save_dir(dir: &Path, folder: &str) -> Res<PathBuf> {
    if !util::valid_file_name(folder) || folder.starts_with('.') {
        return Err("Мир не найден.".into());
    }
    let p = dir.join("saves").join(folder);
    if !util::real_dir(&p) || !util::real_file(&p.join("level.dat")) {
        return Err("Мир не найден.".into());
    }
    Ok(p)
}

/// base64 (стандартный алфавит) → байты, с пределом размера.
fn unbase64(s: &str, limit: usize) -> Res<Vec<u8>> {
    let s = s.split_once(',').filter(|(head, _)| head.starts_with("data:")).map(|(_, b)| b).unwrap_or(s);
    if s.len() / 4 * 3 > limit + 3 {
        return Err("Файл больше 32 МБ.".into());
    }
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        } as u32)
    };
    let clean: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace() && *b != b'=').collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    for chunk in clean.chunks(4) {
        let mut n = 0u32;
        for (i, &c) in chunk.iter().enumerate() {
            n |= val(c).ok_or("Файл повреждён при передаче.")? << (18 - 6 * i);
        }
        out.push((n >> 16) as u8);
        if chunk.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(n as u8);
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------------------------
// Состояние для панели

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveInfo {
    pub folder: String,
    pub name: String,
    pub bytes: u64,
    /// Мир создан Студией (копия карты) — шаблоном его брать не стоит
    pub studio: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MuseumItem {
    pub id: String,
    pub title: String,
    pub size: [usize; 3],
    pub blocks: usize,
}

#[derive(Debug, Default, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct Played {
    pub folder: String,
    pub version: u32,
    #[serde(skip_deserializing)]
    pub exists: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldState {
    pub config: Option<WorldConfig>,
    pub mc: String,
    pub loader: String,
    pub supports_structure: bool,
    pub supports_surface: bool,
    pub supports_rules: bool,
    pub worlds: Vec<SaveInfo>,
    pub museum: Vec<MuseumItem>,
    pub template_bytes: Option<u64>,
    pub played: Option<Played>,
    pub can_undo: bool,
}

fn level_name(world: &Path) -> Option<String> {
    let raw = util::read_limited(&world.join("level.dat"), 8 * 1024 * 1024).ok()??;
    let (_, root) = crate::link::world::nbt::read_gzip(&raw).ok()?;
    root.get("Data")?.get("LevelName")?.text()
}

pub fn state(dir: &Path, layout: &crate::runtime::Layout) -> Res<WorldState> {
    let (mc, loader) = pack_mc(dir)?;
    let mut worlds = Vec::new();
    for e in fs::read_dir(dir.join("saves")).into_iter().flatten().filter_map(Result::ok).take(500) {
        let folder = e.file_name().to_string_lossy().into_owned();
        let p = e.path();
        if folder.starts_with('.') || !util::valid_file_name(&folder) || !util::real_dir(&p) || !p.join("level.dat").is_file() {
            continue;
        }
        let name = level_name(&p).unwrap_or_else(|| folder.clone());
        worlds.push(SaveInfo { name, bytes: util::dir_size(&p), studio: p.join(MARK).is_file(), folder });
    }
    worlds.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    let museum = museum::local_list(layout)
        .into_iter()
        .filter(|b| b.error.is_none())
        .take(200)
        .map(|b| MuseumItem { id: b.id, title: b.title, size: b.size, blocks: b.blocks })
        .collect();
    let template = root(dir).join(TEMPLATE);
    let played = util::read_json::<Played>(&dir.join(PLAYED), 16 * 1024).ok().flatten().map(|mut p| {
        p.exists = save_dir(dir, &p.folder).is_ok();
        p
    });
    Ok(WorldState {
        config: read_config(dir),
        supports_structure: pack::supports_structure(&mc),
        supports_surface: pack::supports_surface(&mc),
        supports_rules: pack::supports_rules(&mc),
        mc,
        loader,
        worlds,
        museum,
        template_bytes: fs::metadata(&template).ok().map(|m| m.len()),
        played,
        can_undo: dir.join(".vorda").join(format!("{UNDO_KIND}-undo.json")).is_file(),
    })
}

// ---------------------------------------------------------------------------------------------
// Выбор карты

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Picked {
    pub source: SourceInfo,
    pub mode: String,
    /// Предложение: где поставить постройку и где появиться игроку
    pub place: [i32; 3],
    pub spawn: [i32; 3],
    pub yaw: f32,
    pub parts: usize,
    pub warnings: Vec<String>,
}

/// Моды, чьи блоки есть в постройке, а в сборке мода нет. Мод узнаём по `assets/<ns>/` или `data/<ns>/` внутри
/// jar из `mods/` (так же, как игра находит его блоки). Без мода игра поставит вместо таких блоков воздух.
pub fn missing_mods(dir: &Path, st: &Structure) -> Vec<String> {
    let mut left: BTreeSet<String> = st
        .palette
        .iter()
        .filter_map(|p| p.split_once(':').map(|(ns, _)| ns))
        .filter(|ns| *ns != "minecraft" && !ns.is_empty())
        .map(String::from)
        .collect();
    if left.is_empty() {
        return Vec::new();
    }
    if let Ok(rd) = fs::read_dir(dir.join("mods")) {
        for e in rd.flatten().take(3000) {
            // только обычные файлы .jar (ссылки и выключенные .jar.disabled — мимо)
            if !e.file_type().is_ok_and(|t| t.is_file()) || !e.file_name().to_string_lossy().to_ascii_lowercase().ends_with(".jar") {
                continue;
            }
            let Ok(file) = fs::File::open(e.path()) else { continue };
            let Ok(z) = zip::ZipArchive::new(file) else { continue };
            for name in z.file_names().take(200_000) {
                let rest = name.strip_prefix("assets/").or_else(|| name.strip_prefix("data/"));
                if let Some(ns) = rest.and_then(|r| r.split_once('/')).map(|(ns, _)| ns) {
                    left.remove(ns);
                }
            }
            if left.is_empty() {
                break;
            }
        }
    }
    left.into_iter().collect()
}

fn missing_mods_warning(dir: &Path, st: &Structure) -> Option<String> {
    let miss = missing_mods(dir, st);
    if miss.is_empty() {
        return None;
    }
    let mut list = miss.iter().take(6).cloned().collect::<Vec<_>>().join(", ");
    if miss.len() > 6 {
        list.push_str(&format!(" и ещё {}", miss.len() - 6));
    }
    let word = if miss.len() == 1 { "мода" } else { "модов" };
    Some(format!("В постройке блоки {word} {list} — в сборке {} нет, игра заменит их воздухом.", if miss.len() == 1 { "его" } else { "их" }))
}

/// Подсказка спавна: у «фасада» (юг) по центру — на верхнем блоке внутри, если там есть земля, иначе перед постройкой.
fn suggest(st: &Structure, place: [i32; 3]) -> [i32; 3] {
    let x = st.sx / 2;
    let air = st.palette.iter().position(|p| p == formats::AIR);
    let solid = |x: usize, y: usize, z: usize| {
        let b = st.blocks[st.idx(x, y, z)];
        b != 0 && Some(b as usize) != air
    };
    let z_in = st.sz.saturating_sub(3);
    if st.sz > 6 {
        if let Some(y) = (0..st.sy).rev().find(|&y| solid(x, y, z_in)) {
            if y + 1 < st.sy.saturating_sub(4) || !solid(x, st.sy - 1, z_in) {
                return [place[0] + x as i32, place[1] + y as i32 + 1, place[2] + z_in as i32];
            }
        }
    }
    [place[0] + x as i32, place[1], place[2] + st.sz as i32 + 3]
}

pub fn pick(dir: &Path, layout: &crate::runtime::Layout, kind: &str, reference: &str, name: &str, data: Option<&str>) -> Res<Picked> {
    let (mc, _) = pack_mc(dir)?;
    if kind == "world" {
        let p = save_dir(dir, reference)?;
        let bytes = util::dir_size(&p);
        if bytes > MAX_WORLD {
            return Err(format!("Мир весит {} МБ — шаблоном можно до 1,5 ГБ. Удали лишнее (например, через MCA Selector) или выбери постройку.", bytes / 1024 / 1024));
        }
        let (x, y, z) = crate::world_preview::spawn_of(&p)?;
        let title = level_name(&p).unwrap_or_else(|| reference.to_string());
        let _ = fs::remove_file(dir.join(STAGED));
        let mut warnings = Vec::new();
        if p.join(MARK).is_file() {
            warnings.push("Этот мир создан Студией из прошлой карты. Шаблоном лучше брать твой исходный мир.".into());
        }
        return Ok(Picked { source: SourceInfo { kind: "world".into(), reference: reference.into(), title, size: [0; 3], blocks: 0 }, mode: "template".into(), place: [x, y, z], spawn: [x, y, z], yaw: 180.0, parts: 0, warnings });
    }
    let (st, title, reference) = match kind {
        "museum" => {
            let b64 = museum::local_read(layout, reference)?;
            let b = museum::decode(&unbase64(&b64, formats::MAX_FILE)?)?;
            let title = if b.title.is_empty() { "Постройка из Музея".to_string() } else { b.title.clone() };
            (formats::from_vmus(&b)?, title, reference.to_string())
        }
        "file" | "ai" => {
            let file = name.rsplit(['/', '\\']).next().unwrap_or_default();
            if !util::valid_file_name(file) {
                return Err("Неверное имя файла.".into());
            }
            let lower = file.to_ascii_lowercase();
            if ![".nbt", ".schem", ".schematic", ".litematic", ".zip", ".vmus"].iter().any(|e| lower.ends_with(e)) {
                return Err("Подходят файлы .nbt, .schem, .litematic и датапак .zip.".into());
            }
            let bytes = unbase64(data.ok_or("Файл не передан.")?, formats::MAX_FILE)?;
            let st = formats::parse_file(file, &bytes)?;
            let title = file.rsplit_once('.').map(|(a, _)| a).unwrap_or(file).replace(['_', '-'], " ");
            (st, title, file.to_string())
        }
        _ => return Err("Неизвестный источник карты.".into()),
    };
    if st.solid() == 0 {
        return Err("В постройке нет ни одного блока.".into());
    }
    let mut warnings = Vec::new();
    let (dv, _) = pack::data_version(&mc);
    if st.data_version > dv && pack::ver(&mc) <= (1, 21, 8) {
        warnings.push(format!("Постройка сохранена в более новой версии Minecraft, чем {mc}: новые блоки могут пропасть."));
    }
    if !st.entities.is_empty() || !st.block_nbt.is_empty() {
        warnings.push(format!("Сундуков и табличек: {}, сущностей: {} — переносятся вместе с постройкой.", st.block_nbt.len(), st.entities.len()));
    }
    warnings.extend(missing_mods_warning(dir, &st));
    let parts = formats::split(&st, true, dv).len();
    let place = [-(st.sx as i32 / 2), 64, -(st.sz as i32 / 2)];
    let spawn = suggest(&st, place);
    let source = SourceInfo { kind: kind.into(), reference, title: clean_text(&title, 80), size: [st.sx, st.sy, st.sz], blocks: st.solid() };
    util::atomic_write(&dir.join(STAGED), &formats::store(&st))?;
    Ok(Picked { source, mode: "structure".into(), place, spawn, yaw: 180.0, parts, warnings })
}

// ---------------------------------------------------------------------------------------------
// Превью: VMUW + где он лежит в мире

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    /// VMUW в base64 (тот же формат, что у Витрины: lib/museum/world.ts)
    pub vmuw: String,
    /// Мировые координаты начала области превью (для постройки — (0,0,0): интерфейс ставит её сам по place)
    pub origin: [i32; 3],
    pub size: [usize; 3],
}

pub fn preview(dir: &Path, kind: &str, world: Option<&str>, rotation: u16) -> Res<Preview> {
    let (mc, _) = pack_mc(dir)?;
    if kind == "world" {
        let p = save_dir(dir, world.unwrap_or_default())?;
        let bytes = crate::world_preview::build(&p, 128)?;
        let (x, y, z) = crate::world_preview::spawn_of(&p)?;
        let u16at = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as i32;
        // VMUW: [6..12) — размер области, [12..18) — спавн внутри неё
        let (ax, ay, az) = (u16at(6), u16at(8), u16at(10));
        let origin = [x - u16at(12), y - u16at(14), z - u16at(16)];
        return Ok(Preview { vmuw: library::base64(&bytes), origin, size: [ax as usize, ay as usize, az as usize] });
    }
    let staged = dir.join(STAGED);
    let st = read_structure(&if staged.is_file() { staged } else { root(dir).join(SOURCE) })?;
    let st = formats::rotated(&st, ((rotation / 90) % 4) as u8);
    let bytes = formats::preview(&st, &mc)?;
    Ok(Preview { vmuw: library::base64(&bytes), origin: [0; 3], size: [st.sx, st.sy, st.sz] })
}

// ---------------------------------------------------------------------------------------------
// Сохранение: настройки + стартовый мир (template.zip)

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveReport {
    pub config: WorldConfig,
    pub template_bytes: u64,
    pub parts: usize,
    pub warnings: Vec<String>,
    pub snapshot_id: String,
    /// Что изменилось в сборке — для отчёта «что поменяли»
    pub changed: Vec<String>,
}

fn zip_opts(path: &str) -> zip::write::SimpleFileOptions {
    let stored = [".mca", ".mcc", ".png", ".gz", ".zip", ".jar"].iter().any(|e| path.to_ascii_lowercase().ends_with(e)) || path.ends_with(".nbt");
    zip::write::SimpleFileOptions::default()
        .compression_method(if stored { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated })
        .large_file(false)
}

/// Файлы мира автора, которые в шаблон не идут: игрок и его прогресс, замок сессии, наш прежний датапак.
fn skip_in_template(rel: &str) -> bool {
    let first = rel.split('/').next().unwrap_or_default();
    matches!(first, "playerdata" | "players" | "stats" | "advancements" | "session.lock" | "level.dat_old" | MARK | "icon.png.vorda")
        || rel.starts_with(&format!("datapacks/{}", pack::PACK_DIR))
        || rel.ends_with(".tmp")
}

fn walk(base: &Path, rel: &str, out: &mut Vec<(String, PathBuf, u64)>, depth: usize) -> Res<()> {
    if depth > 16 || out.len() > MAX_ENTRIES {
        return Err("В мире слишком много файлов.".into());
    }
    let here = if rel.is_empty() { base.to_path_buf() } else { base.join(rel) };
    for e in fs::read_dir(&here).map_err(|e| format!("Не читается папка мира ({e}).",))?.filter_map(Result::ok) {
        let name = e.file_name().to_string_lossy().into_owned();
        let r = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
        let Ok(m) = fs::symlink_metadata(e.path()) else { continue };
        if util::is_link(&m) || !util::valid_file_name(&name) || skip_in_template(&r) {
            continue;
        }
        if m.is_dir() {
            walk(base, &r, out, depth + 1)?;
        } else if m.is_file() {
            out.push((r, e.path(), m.len()));
        }
    }
    Ok(())
}

fn ensure_room(dir: &Path, need: u64) -> Res<()> {
    if let Some(free) = crate::migrate::free_space(dir) {
        if free < need + SPARE {
            return Err(format!("На диске не хватает места: нужно ещё {} МБ.", (need + SPARE - free) / 1024 / 1024 + 1));
        }
    }
    Ok(())
}

fn build_template(dir: &Path, cfg: &mut WorldConfig, mc: &str) -> Res<(u64, usize, Vec<String>)> {
    let out_path = root(dir).join(TEMPLATE);
    let tmp = root(dir).join(".template.zip.tmp");
    fs::create_dir_all(root(dir)).map_err(|e| format!("Не создать папку Студии ({e})."))?;
    let file = fs::File::create(&tmp).map_err(|e| format!("Не записать стартовый мир ({e})."))?;
    let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(file));
    let result = (|| -> Res<(usize, Vec<String>)> {
        let (dp, mut warnings) = if cfg.mode == "template" {
            let world = save_dir(dir, &cfg.source.reference)?;
            if crate::cloud_world::world_busy(&world) {
                return Err("Мир сейчас открыт в игре — закрой его и сохрани снова.".into());
            }
            let mut files = Vec::new();
            walk(&world, "", &mut files, 0)?;
            let total: u64 = files.iter().map(|f| f.2).sum();
            if total > MAX_WORLD {
                return Err("Мир больше 1,5 ГБ — шаблоном его не взять.".into());
            }
            ensure_room(dir, total)?;
            for (rel, path, _) in &files {
                if rel == "level.dat" {
                    let raw = util::read_limited(path, 16 * 1024 * 1024)?.ok_or("level.dat пропал.")?;
                    zip.start_file(rel.as_str(), zip_opts(rel)).map_err(|e| e.to_string())?;
                    zip.write_all(&pack::template_level(&raw, cfg, mc)?).map_err(|e| e.to_string())?;
                    continue;
                }
                zip.start_file(rel.as_str(), zip_opts(rel)).map_err(|e| e.to_string())?;
                let mut f = fs::File::open(path).map_err(|e| format!("Не читается файл мира {rel} ({e})."))?;
                std::io::copy(&mut f, &mut zip).map_err(|e| format!("Не записать стартовый мир ({e})."))?;
            }
            let dp = pack::datapack(cfg, mc, None)?;
            let w = dp.warnings.clone();
            (dp, w)
        } else {
            let st = read_structure(&root(dir).join(SOURCE))?;
            if cfg.seed.trim().is_empty() {
                // Один сид на всех игроков: рельеф вокруг постройки у всех одинаковый.
                cfg.seed = pack::seed_of("").to_string();
            }
            let dp = pack::datapack(cfg, mc, Some(&st))?;
            zip.start_file("level.dat", zip_opts("level.dat")).map_err(|e| e.to_string())?;
            zip.write_all(&pack::new_level(cfg, mc, pack::seed_of(&cfg.seed))).map_err(|e| e.to_string())?;
            let mut w = dp.warnings.clone();
            w.extend(missing_mods_warning(dir, &st));
            (dp, w)
        };
        for (rel, bytes) in &dp.files {
            let p = format!("datapacks/{}/{rel}", pack::PACK_DIR);
            zip.start_file(p.as_str(), zip_opts(&p)).map_err(|e| e.to_string())?;
            zip.write_all(bytes).map_err(|e| e.to_string())?;
        }
        warnings.dedup();
        Ok((dp.parts, warnings))
    })();
    let finished = zip.finish().map_err(|e| e.to_string()).and_then(|w| w.into_inner().map_err(|e| e.to_string()).map(|_| ()));
    match result.and_then(|r| finished.map(|_| r)) {
        Ok((parts, warnings)) => {
            util::retry_busy(|| fs::rename(&tmp, &out_path)).map_err(|e| format!("Не сохранить стартовый мир ({e})."))?;
            Ok((fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0), parts, warnings))
        }
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

pub fn save(dir: &Path, mut cfg: WorldConfig) -> Res<SaveReport> {
    let (mc, _) = pack_mc(dir)?;
    cfg.validate()?;
    if cfg.source.kind.is_empty() {
        return Err("Сначала выбери карту.".into());
    }
    if cfg.mode == "structure" && !pack::supports_structure(&mc) {
        return Err(format!("Постройка в новом мире работает с Minecraft 1.19. Для {mc} выбери «Мир-шаблон»."));
    }
    let staged = dir.join(STAGED);
    if cfg.mode == "structure" && !staged.is_file() && !root(dir).join(SOURCE).is_file() {
        return Err("Постройка не найдена — выбери карту заново.".into());
    }
    let cancel = util::Cancel::new();
    let snapshot_id = packtools::begin(dir, UNDO_KIND, "Студия: мир и спавн", &cancel)?;
    let mut changed = Vec::new();
    if cfg.mode == "structure" && staged.is_file() {
        fs::create_dir_all(root(dir)).map_err(|e| format!("Не создать папку Студии ({e})."))?;
        util::retry_busy(|| fs::rename(&staged, root(dir).join(SOURCE))).map_err(|e| format!("Не сохранить постройку ({e})."))?;
        changed.push(format!("{DIR}/{SOURCE} — постройка «{}»", cfg.source.title));
    }
    if cfg.mode == "template" {
        let _ = fs::remove_file(root(dir).join(SOURCE));
    }
    let prev = read_config(dir);
    cfg.version = prev.as_ref().map(|p| p.version).unwrap_or(0) + 1;
    let (bytes, parts, warnings) = build_template(dir, &mut cfg, &mc)?;
    util::write_json(&root(dir).join(CONFIG), &cfg)?;
    changed.push(format!("{DIR}/{CONFIG} — настройки мира, версия карты {}", cfg.version));
    changed.push(format!("{DIR}/{TEMPLATE} — стартовый мир ({} КБ)", bytes / 1024));
    packtools::finish(dir, UNDO_KIND);
    Ok(SaveReport { config: cfg, template_bytes: bytes, parts, warnings, snapshot_id, changed })
}

/// Убрать карту из сборки (со снимком — вернуть можно откатом). Миры игрока остаются.
pub fn remove(dir: &Path) -> Res<String> {
    let cancel = util::Cancel::new();
    let id = packtools::begin(dir, UNDO_KIND, "Студия: мир и спавн", &cancel)?;
    util::remove_dir_all_retry(&root(dir)).map_err(|e| format!("Не убрать карту ({e})."))?;
    let _ = fs::remove_file(dir.join(STAGED));
    packtools::finish(dir, UNDO_KIND);
    Ok(id)
}

// ---------------------------------------------------------------------------------------------
// «Играть»: мир игрока из шаблона

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayPrep {
    /// ready — можно запускать в world; update — у игрока старая версия карты, нужен ответ (keep | new)
    pub status: String,
    pub world: String,
    pub name: String,
    pub created: bool,
    pub have_version: u32,
    pub new_version: u32,
}

fn unique_folder(dir: &Path, name: &str) -> String {
    let base = {
        let s = util::slugify(name);
        let s: String = s.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(40).collect();
        if s.is_empty() || util::reserved_name(&s) { "studio-world".to_string() } else { s }
    };
    let saves = dir.join("saves");
    (1..1000).map(|i| if i == 1 { base.clone() } else { format!("{base}-{i}") }).find(|f| !saves.join(f).exists()).unwrap_or_else(|| format!("{base}-{}", util::time_ms()))
}

/// Распаковать шаблон в новую папку saves/ (сначала во временную — полумир не появится в списке).
fn extract(dir: &Path, folder: &str) -> Res<()> {
    let zip_path = root(dir).join(TEMPLATE);
    let f = fs::File::open(&zip_path).map_err(|_| "Карта сборки не найдена — открой Студию и сохрани её.")?;
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(f)).map_err(|_| "Карта сборки повреждена — сохрани её в Студии заново.")?;
    if zip.len() > MAX_ENTRIES {
        return Err("Карта сборки повреждена.".into());
    }
    let total: u64 = (0..zip.len()).filter_map(|i| zip.by_index_raw(i).ok().map(|e| e.size())).sum();
    if total > MAX_WORLD * 2 {
        return Err("Карта сборки слишком большая.".into());
    }
    ensure_room(dir, total)?;
    let saves = dir.join("saves");
    let tmp = saves.join(format!(".{folder}.studio-tmp"));
    let _ = util::remove_dir_all_retry(&tmp);
    let mut run = || -> Res<()> {
        let mut written = 0u64;
        for i in 0..zip.len() {
            let mut e = zip.by_index(i).map_err(|_| "Карта сборки повреждена.")?;
            if e.is_dir() {
                continue;
            }
            let rel = util::safe_relative(e.name()).ok_or("Карта сборки повреждена: неверный путь внутри.")?;
            let out = tmp.join(&rel);
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("Не создать папку мира ({e})."))?;
            }
            let mut w = fs::File::create(&out).map_err(|e| format!("Не записать мир ({e})."))?;
            let n = std::io::copy(&mut (&mut e).take(MAX_WORLD * 2 - written), &mut w).map_err(|e| format!("Не записать мир ({e})."))?;
            written += n;
            if written >= MAX_WORLD * 2 {
                return Err("Карта сборки слишком большая.".into());
            }
        }
        if !tmp.join("level.dat").is_file() {
            return Err("В карте сборки нет level.dat.".into());
        }
        Ok(())
    };
    if let Err(e) = run() {
        let _ = util::remove_dir_all_retry(&tmp);
        return Err(e);
    }
    util::retry_busy(|| fs::rename(&tmp, saves.join(folder))).map_err(|e| format!("Не создать мир ({e})."))
}

fn mark_old(world: &Path, name: &str) {
    // Только имя в списке миров; файл level.dat перед правкой — копией рядом.
    let lvl = world.join("level.dat");
    let Ok(Some(raw)) = util::read_limited(&lvl, 16 * 1024 * 1024) else { return };
    let Ok((root_name, mut root)) = crate::link::world::nbt::read_gzip(&raw) else { return };
    if fs::write(world.join("level.dat.vorda-bak"), &raw).is_err() {
        return;
    }
    if let Some(crate::link::world::nbt::Tag::Compound(e)) = root.get_mut("Data") {
        e.retain(|(k, _)| k != b"LevelName");
        e.push((b"LevelName".to_vec(), formats::s(&format!("{name} (прежняя версия)"))));
        let _ = util::atomic_write(&lvl, &crate::link::world::nbt::write_gzip(&root_name, &root));
    }
}

pub fn prepare(dir: &Path, choice: Option<&str>) -> Res<PlayPrep> {
    let cfg = read_config(dir).ok_or("В сборке нет карты — открой Студию → «Мир и спавн».")?;
    if !root(dir).join(TEMPLATE).is_file() {
        return Err("Карта сборки не собрана — открой Студию и нажми «Сохранить».".into());
    }
    let played = util::read_json::<Played>(&dir.join(PLAYED), 16 * 1024).ok().flatten();
    let prep = |status: &str, world: &str, created: bool, have: u32| PlayPrep { status: status.into(), world: world.into(), name: cfg.name.clone(), created, have_version: have, new_version: cfg.version };
    if let Some(p) = played.as_ref().filter(|p| save_dir(dir, &p.folder).is_ok()) {
        if p.version >= cfg.version {
            return Ok(prep("ready", &p.folder, false, p.version));
        }
        match choice {
            None => return Ok(prep("update", &p.folder, false, p.version)),
            Some("keep") => {
                util::write_json(&dir.join(PLAYED), &Played { folder: p.folder.clone(), version: cfg.version, exists: true })?;
                return Ok(prep("ready", &p.folder, false, p.version));
            }
            Some("new") => mark_old(&dir.join("saves").join(&p.folder), &cfg.name),
            Some(_) => return Err("Неизвестный ответ.".into()),
        }
    }
    let folder = unique_folder(dir, &cfg.name);
    extract(dir, &folder)?;
    let mark = serde_json::json!({"studio": "world", "version": cfg.version, "createdAt": util::iso_now()});
    let _ = util::write_json(&dir.join("saves").join(&folder).join(MARK), &mark);
    util::write_json(&dir.join(PLAYED), &Played { folder: folder.clone(), version: cfg.version, exists: true })?;
    Ok(prep("ready", &folder, true, played.map(|p| p.version).unwrap_or(0)))
}

/// game.rs: «Играть» без выбранного мира у сборки с картой автора — сразу в мир игрока. Новую версию карты
/// без вопроса не ставим: идём в прежний мир (вопрос задаёт Студия/карточка).
pub fn auto_world(dir: &Path) -> Option<String> {
    let cfg = read_config(dir)?;
    if !cfg.autostart {
        return None;
    }
    match prepare(dir, None) {
        Ok(p) => Some(p.world),
        Err(e) => {
            crate::game::log_line(dir, &format!("[VORDA] Студия, мир сборки: {e}"));
            None
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Команды

async fn blocking<T: Send + 'static>(task: impl FnOnce() -> Res<T> + Send + 'static) -> Res<T> {
    tauri::async_runtime::spawn_blocking(task).await.map_err(|_| "Операция прервалась.".to_string())?
}

fn dir_of(core: &Core, slug: &str) -> Res<(PathBuf, crate::runtime::Layout)> {
    let layout = core.layout()?;
    Ok((library::instance_dir(&layout, slug)?, layout))
}

#[tauri::command]
pub async fn studio_world_get(core: CoreState<'_>, slug: String) -> Res<WorldState> {
    let core = core.inner().clone();
    blocking(move || {
        let (dir, layout) = dir_of(&core, &slug)?;
        state(&dir, &layout)
    })
    .await
}

#[tauri::command]
pub async fn studio_world_pick(core: CoreState<'_>, slug: String, kind: String, reference: Option<String>, name: Option<String>, data: Option<String>) -> Res<Picked> {
    let core = core.inner().clone();
    blocking(move || {
        let (dir, layout) = dir_of(&core, &slug)?;
        pick(&dir, &layout, &kind, reference.as_deref().unwrap_or_default(), name.as_deref().unwrap_or_default(), data.as_deref())
    })
    .await
}

#[tauri::command]
pub async fn studio_world_preview(core: CoreState<'_>, slug: String, kind: String, world: Option<String>, rotation: Option<u16>) -> Res<Preview> {
    let core = core.inner().clone();
    blocking(move || {
        let (dir, _) = dir_of(&core, &slug)?;
        preview(&dir, &kind, world.as_deref(), rotation.unwrap_or(0))
    })
    .await
}

#[tauri::command]
pub async fn studio_world_save(core: CoreState<'_>, slug: String, config: WorldConfig) -> Res<SaveReport> {
    let core = core.inner().clone();
    blocking(move || {
        let (dir, _) = dir_of(&core, &slug)?;
        save(&dir, config)
    })
    .await
}

#[tauri::command]
pub async fn studio_world_play(core: CoreState<'_>, slug: String, choice: Option<String>) -> Res<PlayPrep> {
    let core = core.inner().clone();
    let c2 = core.clone();
    let s2 = slug.clone();
    let r = blocking(move || {
        let (dir, _) = dir_of(&core, &slug)?;
        prepare(&dir, choice.as_deref())
    })
    .await?;
    if r.created {
        c2.emit("vorda:library-changed", serde_json::json!({"slug": s2}));
    }
    Ok(r)
}

#[tauri::command]
pub async fn studio_world_undo(core: CoreState<'_>, slug: String) -> Res<String> {
    let core = core.inner().clone();
    blocking(move || {
        let (dir, _) = dir_of(&core, &slug)?;
        let _ = fs::remove_file(dir.join(STAGED));
        packtools::undo(&dir, UNDO_KIND, &util::Cancel::new())
    })
    .await
}

#[tauri::command]
pub async fn studio_world_remove(core: CoreState<'_>, slug: String) -> Res<String> {
    let core = core.inner().clone();
    blocking(move || {
        let (dir, _) = dir_of(&core, &slug)?;
        remove(&dir)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack_dir(mc: &str) -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        fs::write(t.path().join("vorda-instance.json"), format!(r#"{{"name":"Тест","minecraft":"{mc}","loader":"fabric"}}"#)).unwrap();
        fs::create_dir_all(t.path().join("saves")).unwrap();
        t
    }

    #[test]
    fn validate_rejects_injection() {
        let mut c = WorldConfig { source: SourceInfo { kind: "file".into(), ..Default::default() }, ..Default::default() };
        assert!(c.clone().validate().is_ok());
        let mut bad = c.clone();
        bad.rules.insert("keepInventory true\nop @a".into(), Value::Bool(true));
        assert!(bad.validate().is_err());
        let mut bad = c.clone();
        bad.kit.push(KitItem { id: "minecraft:stone{display:1}".into(), count: 1 });
        assert!(bad.validate().is_err());
        let mut bad = c.clone();
        bad.spawn = [0, 999, 0];
        assert!(bad.validate().is_err());
        c.kit.push(KitItem { id: "bread".into(), count: 8 });
        c.name = "Мельница\nвторая строка".into();
        c.yaw = 270.0;
        c.validate().unwrap();
        assert_eq!(c.kit[0].id, "minecraft:bread");
        assert!(!c.name.contains('\n'));
        assert_eq!(c.yaw, -90.0);
        let mut t = WorldConfig { mode: "template".into(), source: SourceInfo { kind: "world".into(), reference: "../x".into(), ..Default::default() }, ..Default::default() };
        assert!(t.validate().is_err());
    }

    #[test]
    fn old_config_with_book_still_reads() {
        // до 07.12 в «Мире и спавне» была своя книга; теперь она одна на сборку — в «Проверке и выпуске»
        let json = r#"{"version":2,"mode":"structure","kit":[{"id":"minecraft:bread","count":2}],"book":{"title":"Т","author":"А","pages":["x"]}}"#;
        let c: WorldConfig = serde_json::from_str(json).unwrap();
        assert_eq!((c.version, c.kit.len()), (2, 1));
        assert!(!serde_json::to_string(&c).unwrap().contains("book"));
    }

    #[test]
    fn mod_blocks_without_mod_are_reported() {
        let t = pack_dir("1.20.1");
        let dir = t.path();
        let mut st = Structure::empty(2, 1, 1).unwrap();
        st.palette.extend(["minecraft:stone".to_string(), "create:shaft[axis=y]".into(), "tallcrops:tall_wheat".into()]);
        st.blocks = vec![2, 3];
        assert_eq!(missing_mods(dir, &st), vec!["create".to_string(), "tallcrops".into()]);
        // мод create в сборке есть (jar с assets/create/), tallcrops — нет
        fs::create_dir_all(dir.join("mods")).unwrap();
        let mut z = zip::ZipWriter::new(fs::File::create(dir.join("mods/create-1.0.jar")).unwrap());
        z.start_file("assets/create/blockstates/shaft.json", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b"{}").unwrap();
        z.finish().unwrap();
        fs::write(dir.join("mods/tallcrops.jar.disabled"), b"x").unwrap();
        assert_eq!(missing_mods(dir, &st), vec!["tallcrops".to_string()]);
        let w = missing_mods_warning(dir, &st).unwrap();
        assert_eq!(w, "В постройке блоки мода tallcrops — в сборке его нет, игра заменит их воздухом.");
        st.palette.truncate(2);
        st.blocks = vec![1, 1];
        assert!(missing_mods_warning(dir, &st).is_none(), "ванильные блоки — без предупреждения");
    }

    #[test]
    fn base64_roundtrip() {
        let data: Vec<u8> = (0..=255).collect();
        assert_eq!(unbase64(&library::base64(&data), 1000).unwrap(), data);
        assert_eq!(unbase64("data:application/octet-stream;base64,AQID", 10).unwrap(), vec![1, 2, 3]);
        assert!(unbase64("!!!!", 10).is_err());
    }

    #[test]
    fn template_folders_are_cleaned() {
        assert!(skip_in_template("playerdata/abc.dat"));
        assert!(skip_in_template("session.lock"));
        assert!(skip_in_template("datapacks/vorda_studio_world/pack.mcmeta"));
        assert!(!skip_in_template("region/r.0.0.mca"));
        assert!(!skip_in_template("datapacks/other/pack.mcmeta"));
    }

    #[test]
    fn structure_flow_save_play_update_keep_new() {
        let t = pack_dir("1.21.1");
        let dir = t.path();
        // постройка 3×2×3, как будто её выбрали из файла
        let mut st = Structure::empty(3, 2, 3).unwrap();
        st.palette.push("minecraft:stone".into());
        st.blocks.iter_mut().take(9).for_each(|b| *b = 1);
        fs::create_dir_all(dir.join(".vorda")).unwrap();
        util::atomic_write(&dir.join(STAGED), &formats::store(&st)).unwrap();
        let cfg = WorldConfig { name: "Мельница".into(), source: SourceInfo { kind: "file".into(), reference: "mill.nbt".into(), title: "mill".into(), size: [3, 2, 3], blocks: 9 }, ..Default::default() };
        let r = save(dir, cfg.clone()).unwrap();
        assert_eq!(r.config.version, 1);
        assert!(!r.config.seed.is_empty(), "сид фиксируется один на всех");
        assert!(root(dir).join(SOURCE).is_file() && !dir.join(STAGED).exists());
        assert_eq!(r.parts, 1);
        // первый запуск — новый мир из шаблона
        let p = prepare(dir, None).unwrap();
        assert_eq!((p.status.as_str(), p.created), ("ready", true));
        let w = dir.join("saves").join(&p.world);
        assert!(w.join("level.dat").is_file() && w.join(MARK).is_file());
        assert!(w.join("datapacks/vorda_studio_world/data/vorda_studio/structure/part_0.nbt").is_file());
        assert!(p.world.is_ascii());
        // повторный — тот же мир
        assert_eq!(prepare(dir, None).unwrap().world, p.world);
        // автор обновил карту: спрашиваем, мир игрока не трогаем
        fs::write(w.join("region.marker"), b"my progress").unwrap();
        save(dir, r.config.clone()).unwrap();
        let u = prepare(dir, None).unwrap();
        assert_eq!(u.status, "update");
        assert!(w.join("region.marker").is_file());
        // «В свой мир»
        let k = prepare(dir, Some("keep")).unwrap();
        assert_eq!((k.status.as_str(), k.world.as_str()), ("ready", p.world.as_str()));
        // ещё обновление → «Новая версия»: новый мир рядом, старый на месте
        save(dir, r.config.clone()).unwrap();
        let n = prepare(dir, Some("new")).unwrap();
        assert_ne!(n.world, p.world);
        assert!(w.join("region.marker").is_file() && w.join("level.dat.vorda-bak").is_file());
        assert_eq!(level_name(&w).unwrap(), "Мельница (прежняя версия)");
    }

    #[test]
    fn template_mode_copies_world_without_player() {
        let t = pack_dir("1.20.1");
        let dir = t.path();
        let w = dir.join("saves").join("Остров");
        fs::create_dir_all(w.join("region")).unwrap();
        fs::create_dir_all(w.join("playerdata")).unwrap();
        fs::write(w.join("region/r.0.0.mca"), vec![7u8; 4096]).unwrap();
        fs::write(w.join("playerdata/me.dat"), b"inventory").unwrap();
        let lvl = formats::c(vec![("Data", formats::c(vec![("LevelName", formats::s("Остров")), ("Player", formats::c(vec![])), ("SpawnX", crate::link::world::nbt::Tag::Int(5)), ("SpawnY", crate::link::world::nbt::Tag::Int(70)), ("SpawnZ", crate::link::world::nbt::Tag::Int(5))]))]);
        fs::write(w.join("level.dat"), crate::link::world::nbt::write_gzip(b"", &lvl)).unwrap();
        let cfg = WorldConfig { mode: "template".into(), name: "Остров VORDA".into(), source: SourceInfo { kind: "world".into(), reference: "Остров".into(), ..Default::default() }, spawn: [5, 70, 5], ..Default::default() };
        save(dir, cfg).unwrap();
        let p = prepare(dir, None).unwrap();
        let nw = dir.join("saves").join(&p.world);
        assert!(nw.join("region/r.0.0.mca").is_file());
        assert!(!nw.join("playerdata").exists(), "инвентарь автора не едет к игроку");
        assert_eq!(level_name(&nw).unwrap(), "Остров VORDA");
        assert!(nw.join("datapacks/vorda_studio_world/data/vorda_studio/functions/join.mcfunction").is_file());
    }

    /// Мир для проверки в настоящей игре (docs/handoff/studio-world.md, «В игре»): не входит в обычный прогон.
    /// VORDA_STUDIO_DEMO_NBT — постройка (.nbt/.schem/.litematic/.zip), VORDA_STUDIO_DEMO_MC — версия,
    /// VORDA_STUDIO_DEMO_OUT — папка saves тестовой сборки, куда положить готовый мир.
    #[test]
    #[ignore]
    fn demo_world_for_game() {
        let (Ok(src), Ok(out)) = (std::env::var("VORDA_STUDIO_DEMO_NBT"), std::env::var("VORDA_STUDIO_DEMO_OUT")) else { return };
        let mc = std::env::var("VORDA_STUDIO_DEMO_MC").unwrap_or_else(|_| "1.21.1".into());
        let t = pack_dir(&mc);
        let dir = t.path();
        let name = Path::new(&src).file_name().unwrap().to_string_lossy().to_string();
        let st = formats::parse_file(&name, &fs::read(&src).unwrap()).unwrap();
        let place = [-(st.sx as i32) / 2, 64, -(st.sz as i32) / 2];
        let spawn = suggest(&st, place);
        let size = [st.sx, st.sy, st.sz];
        let blocks = st.solid();
        fs::create_dir_all(dir.join(".vorda")).unwrap();
        util::atomic_write(&dir.join(STAGED), &formats::store(&st)).unwrap();
        // VORDA_STUDIO_DEMO_VIEW="x,y,z,yaw,pitch,режим" — свой спавн (например, обзор сверху наблюдателем)
        let view: Vec<String> = std::env::var("VORDA_STUDIO_DEMO_VIEW").unwrap_or_default().split(',').map(|v| v.trim().to_string()).collect();
        let (spawn, yaw, pitch, gamemode) = if view.len() == 6 {
            ([view[0].parse().unwrap(), view[1].parse().unwrap(), view[2].parse().unwrap()], view[3].parse().unwrap(), view[4].parse().unwrap(), view[5].clone())
        } else {
            (spawn, 180.0, 0.0, "creative".to_string())
        };
        let cfg = WorldConfig {
            name: std::env::var("VORDA_STUDIO_DEMO_NAME").unwrap_or_else(|_| "Студия: проверка".into()),
            source: SourceInfo { kind: "ai".into(), reference: name.clone(), title: name, size, blocks },
            place,
            spawn,
            yaw,
            pitch,
            gamemode,
            day_time: 6000,
            kit: vec![KitItem { id: "minecraft:lantern".into(), count: 1 }, KitItem { id: "minecraft:bread".into(), count: 8 }],
            ..Default::default()
        };
        let r = save(dir, cfg).unwrap();
        let p = prepare(dir, None).unwrap();
        let to = Path::new(&out).join(&p.world);
        assert!(!to.exists(), "мир уже есть: {}", to.display());
        copy_tree(&dir.join("saves").join(&p.world), &to);
        println!("WORLD {} parts={} spawn={:?} place={:?} warnings={:?}", p.world, r.parts, r.config.spawn, r.config.place, r.warnings);
    }

    fn copy_tree(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for e in fs::read_dir(from).unwrap() {
            let e = e.unwrap();
            let t = to.join(e.file_name());
            if e.file_type().unwrap().is_dir() {
                copy_tree(&e.path(), &t);
            } else {
                fs::copy(e.path(), &t).unwrap();
            }
        }
    }
}
