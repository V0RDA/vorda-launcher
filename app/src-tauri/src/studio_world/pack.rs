//! Мир игрока из настроек «Мира и спавна»: датапак `vorda_studio_world` (постройка частями, спавн, правила, набор,
//! книга) и `level.dat` нового мира. Всё, что попадает в команды, — числа и строки после строгой проверки
//! (`WorldConfig::validate`), тексты — через экранирование JSON/SNBT, поэтому строка не может «выйти» из команды.
use super::formats::{self, c, s, Part, Structure};
use super::WorldConfig;
use crate::link::world::nbt::{self, Tag};
use crate::util::Res;

pub const PACK_DIR: &str = "vorda_studio_world";
const NS: &str = "vorda_studio";
const OBJ: &str = "vorda_studio";
/// Сколько раз пробуем поставить части (раз в 5 тиков): ~5 минут на генерацию чанков слабым ПК.
const TRIES: u32 = 1200;

/// Версия Minecraft: 1.20.1 → (1, 20, 1); «26.1» → (26, 1, 0). Непонятная — самая новая из известных.
pub fn ver(mc: &str) -> (u32, u32, u32) {
    let mut it = mc.split(['.', '-', ' ']).map(|p| p.parse::<u32>().ok());
    match (it.next().flatten(), it.next().flatten(), it.next().flatten()) {
        (Some(a), Some(b), c) => (a, b, c.unwrap_or(0)),
        _ => (1, 21, 8),
    }
}

/// Версия данных для level.dat и структур. Новее 1.21.8 — пишем 1.21.8: игра сама обновит формат (DataFixer).
pub fn data_version(mc: &str) -> (i32, &'static str) {
    const KNOWN: &[((u32, u32, u32), i32, &str)] = &[
        ((1, 19, 0), 3105, "1.19"), ((1, 19, 1), 3117, "1.19.1"), ((1, 19, 2), 3120, "1.19.2"), ((1, 19, 3), 3218, "1.19.3"),
        ((1, 19, 4), 3337, "1.19.4"), ((1, 20, 0), 3463, "1.20"), ((1, 20, 1), 3465, "1.20.1"), ((1, 20, 2), 3578, "1.20.2"),
        ((1, 20, 3), 3698, "1.20.3"), ((1, 20, 4), 3700, "1.20.4"), ((1, 20, 5), 3837, "1.20.5"), ((1, 20, 6), 3839, "1.20.6"),
        ((1, 21, 0), 3953, "1.21"), ((1, 21, 1), 3955, "1.21.1"), ((1, 21, 2), 4080, "1.21.2"), ((1, 21, 3), 4082, "1.21.3"),
        ((1, 21, 4), 4189, "1.21.4"), ((1, 21, 5), 4325, "1.21.5"), ((1, 21, 6), 4435, "1.21.6"), ((1, 21, 7), 4438, "1.21.7"),
        ((1, 21, 8), 4440, "1.21.8"),
    ];
    let v = ver(mc);
    KNOWN.iter().rev().find(|(k, ..)| *k <= v).map(|(_, d, n)| (*d, *n)).unwrap_or((3105, "1.19"))
}

/// Формат датапака по версии (pack_format).
pub fn pack_format(mc: &str) -> u32 {
    let v = ver(mc);
    const T: &[((u32, u32, u32), u32)] = &[
        ((1, 19, 0), 10), ((1, 19, 4), 12), ((1, 20, 0), 15), ((1, 20, 2), 18), ((1, 20, 3), 26), ((1, 20, 5), 41),
        ((1, 21, 0), 48), ((1, 21, 2), 57), ((1, 21, 4), 61), ((1, 21, 5), 71), ((1, 21, 6), 80), ((1, 21, 7), 81),
    ];
    T.iter().rev().find(|(k, _)| *k <= v).map(|(_, f)| *f).unwrap_or(10)
}

/// «Постройка в новом мире» работает с 1.19 (команда `place template`).
pub fn supports_structure(mc: &str) -> bool {
    ver(mc) >= (1, 19, 0)
}
/// «На поверхности» — с 1.19.4 (`execute positioned over`, `if loaded`).
pub fn supports_surface(mc: &str) -> bool {
    ver(mc) >= (1, 19, 4)
}
/// Имена правил мира camelCase действуют до 1.21.10 (в 1.21.11 их переименовали).
pub fn supports_rules(mc: &str) -> bool {
    ver(mc) < (1, 21, 11)
}

/// Сид: число — как есть; текст — как в игре (String.hashCode); пусто — случайный.
pub fn seed_of(text: &str) -> i64 {
    let t = text.trim();
    if t.is_empty() {
        let now = crate::util::time_ms() as i64;
        return now.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
    }
    if let Ok(v) = t.parse::<i64>() {
        return v;
    }
    let mut h: i32 = 0;
    for u in t.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(u as i32);
    }
    h as i64
}

// ---------------------------------------------------------------------------------------------
// Экранирование текстов

/// Строка SNBT в двойных кавычках (1.21.5+ понимает \n).
fn snbt(t: &str) -> String {
    let mut o = String::from("\"");
    for ch in t.chars() {
        match ch {
            '\\' => o.push_str("\\\\"),
            '"' => o.push_str("\\\""),
            '\n' => o.push_str("\\n"),
            '\r' | '\t' => o.push(' '),
            c if c.is_control() => {}
            c => o.push(c),
        }
    }
    o.push('"');
    o
}
/// JSON-текст (компонент) внутри SNBT-строки в одинарных кавычках: '"..."'.
fn json_in_snbt(t: &str) -> String {
    let json = serde_json::to_string(t).unwrap_or_else(|_| "\"\"".into());
    format!("'{}'", json.replace('\\', "\\\\").replace('\'', "\\'"))
}

// ---------------------------------------------------------------------------------------------
// Геометрия постройки в мире

/// Поворот `place template` и точка опоры, при которой повёрнутая постройка начинается в `min` (x, z).
pub fn rotation(cfg: &WorldConfig, st: &Structure) -> (&'static str, [i32; 2], [usize; 2]) {
    let (sx, sz) = (st.sx as i32, st.sz as i32);
    let [x, _, z] = cfg.place;
    match (cfg.rotation / 90) % 4 {
        1 => ("clockwise_90", [x + sz - 1, z], [st.sz, st.sx]),
        2 => ("180", [x + sx - 1, z + sz - 1], [st.sx, st.sz]),
        3 => ("counterclockwise_90", [x, z + sx - 1], [st.sz, st.sx]),
        _ => ("none", [x, z], [st.sx, st.sz]),
    }
}

/// Сдвиг части (ox, oz) после поворота вокруг опоры: CLOCKWISE_90 — (x, z) → (−z, x).
fn rot_offset(q: u16, ox: i32, oz: i32) -> (i32, i32) {
    match (q / 90) % 4 {
        1 => (-oz, ox),
        2 => (-ox, -oz),
        3 => (oz, -ox),
        _ => (ox, oz),
    }
}

/// Команды `forceload add/remove` на прямоугольник (не больше 256 чанков на команду — полосами по x).
fn forceload(verb: &str, x0: i32, z0: i32, x1: i32, z1: i32) -> Vec<String> {
    let (cx0, cx1, cz0, cz1) = (x0.div_euclid(16), x1.div_euclid(16), z0.div_euclid(16), z1.div_euclid(16));
    let rows = (cz1 - cz0 + 1).max(1);
    let per = (256 / rows).max(1);
    let mut out = Vec::new();
    let mut cx = cx0;
    while cx <= cx1 {
        let end = (cx + per - 1).min(cx1);
        if rows > 256 {
            // очень длинная полоса — режем и по z
            let mut cz = cz0;
            while cz <= cz1 {
                let ez = (cz + 255).min(cz1);
                out.push(format!("forceload {verb} {} {} {} {}", cx * 16, cz * 16, cx * 16 + 15, ez * 16 + 15));
                cz = ez + 1;
            }
        } else {
            out.push(format!("forceload {verb} {} {} {} {}", cx * 16, cz0 * 16, end * 16 + 15, cz1 * 16 + 15));
        }
        cx = end + 1;
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Датапак

pub struct Datapack {
    /// Пути внутри папки датапака → содержимое.
    pub files: Vec<(String, Vec<u8>)>,
    pub warnings: Vec<String>,
    pub parts: usize,
}

/// Собрать датапак. `st` — постройка (режим «Постройка в новом мире»), None — мир-шаблон.
pub fn datapack(cfg: &WorldConfig, mc: &str, st: Option<&Structure>) -> Res<Datapack> {
    let v = ver(mc);
    let new_dirs = v >= (1, 21, 0);
    let (fdir, sdir, tdir) = if new_dirs { ("function", "structure", "tags/function") } else { ("functions", "structures", "tags/functions") };
    let mut warnings = Vec::new();
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let f = pack_format(mc);
    let mut meta = serde_json::json!({"pack": {"pack_format": f, "description": format!("VORDA Студия: мир «{}»", cfg.name)}});
    if v >= (1, 20, 2) {
        meta["pack"]["supported_formats"] = serde_json::json!({"min_inclusive": f, "max_inclusive": 999});
    }
    if v > (1, 21, 8) {
        meta["pack"]["min_format"] = serde_json::json!(f);
        meta["pack"]["max_format"] = serde_json::json!(999);
    }
    files.push(("pack.mcmeta".into(), serde_json::to_vec_pretty(&meta).unwrap_or_default()));
    let fun = |name: &str| format!("data/{NS}/{fdir}/{name}.mcfunction");
    files.push((format!("data/minecraft/{tdir}/load.json"), br#"{"values":["vorda_studio:load"]}"#.to_vec()));
    files.push((format!("data/minecraft/{tdir}/tick.json"), br#"{"values":["vorda_studio:tick"]}"#.to_vec()));
    let head = "# VORDA Студия → «Мир и спавн». Создано лаунчером VORDA; правь в лаунчере: Сборка → Студия.\n";

    files.push((fun("load"), format!("{head}scoreboard objectives add {OBJ} dummy\nexecute unless score #setup {OBJ} matches 1 run function {NS}:setup\n").into_bytes()));

    // --- setup: один раз на мир
    let mut setup = vec![head.trim_end().to_string(), format!("scoreboard players set #setup {OBJ} 1"), format!("difficulty {}", cfg.difficulty)];
    if supports_rules(mc) {
        setup.push("gamerule spawnRadius 0".into());
        for (k, val) in &cfg.rules {
            setup.push(format!("gamerule {k} {}", rule_value(val)));
        }
    } else if !cfg.rules.is_empty() {
        warnings.push(format!("Правила мира в Minecraft {mc} переименованы — их пока не ставим, задай их в игре."));
    }
    let [spx, spy, spz] = cfg.spawn;
    let surface = cfg.surface && st.is_some();
    if !surface {
        setup.push(format!("setworldspawn {spx} {spy} {spz}"));
    }
    let mut parts_n = 0;
    let mut extra: Vec<(String, Vec<u8>)> = Vec::new();
    match st {
        None => setup.push(format!("scoreboard players set #ready {OBJ} 1")),
        Some(st) => {
            if !supports_structure(mc) {
                return Err(format!("Постройка в новом мире работает с Minecraft 1.19. Для {mc} выбери «Мир-шаблон»."));
            }
            if surface && !supports_surface(mc) {
                return Err(format!("«На поверхности» работает с Minecraft 1.19.4. Для {mc} задай высоту числом."));
            }
            let (rot, pivot, foot) = rotation(cfg, st);
            let parts = formats::split(st, cfg.clear_air, data_version(mc).0);
            if parts.is_empty() {
                return Err("В постройке нечего ставить.".into());
            }
            parts_n = parts.len();
            let [px, py, pz] = cfg.place;
            let (x0, z0, x1, z1) = (px, pz, px + foot[0] as i32 - 1, pz + foot[1] as i32 - 1);
            setup.extend(forceload("add", x0, z0, x1, z1));
            setup.push(format!("scoreboard players set #tries {OBJ} 0"));
            setup.push(format!("schedule function {NS}:place 1t"));

            // --- place: ставим каждую часть, пока все не встанут (чанки грузятся не сразу)
            let mut place = vec![format!("scoreboard players add #tries {OBJ} 1"), format!("scoreboard players set #left {OBJ} 0")];
            let anchor = format!("@e[type=minecraft:marker,tag={NS}_anchor,limit=1]");
            let (cx, cz) = ((x0 + x1) / 2, (z0 + z1) / 2);
            if surface {
                place.push(format!(
                    "execute unless entity {anchor} if loaded {cx} 0 {cz} positioned {cx} 0 {cz} positioned over world_surface run summon minecraft:marker ~ ~ ~ {{Tags:[\"{NS}_anchor\"]}}"
                ));
                place.push(format!("execute unless entity {anchor} run scoreboard players add #left {OBJ} 1"));
            }
            for p in &parts {
                let Part { index: i, offset: o, .. } = p;
                let (dx, dz) = rot_offset(cfg.rotation, o[0] as i32, o[2] as i32);
                let target = format!("{NS}:part_{i}");
                let run = if surface {
                    // Основание постройки — на поверхности в её центре, минус заглубление.
                    format!("execute at {anchor} unless score #p{i} {OBJ} matches 1 store success score #p{i} {OBJ} run place template {target} {} ~{} {} {rot}", pivot[0] + dx, o[1] as i32 - cfg.sink, pivot[1] + dz)
                } else {
                    format!("execute unless score #p{i} {OBJ} matches 1 store success score #p{i} {OBJ} run place template {target} {} {} {} {rot}", pivot[0] + dx, py + o[1] as i32, pivot[1] + dz)
                };
                place.push(run);
                place.push(format!("execute unless score #p{i} {OBJ} matches 1 run scoreboard players add #left {OBJ} 1"));
                extra.push((format!("data/{NS}/{sdir}/part_{i}.nbt"), p.nbt.clone()));
            }
            place.push(format!("execute if score #left {OBJ} matches 0 run function {NS}:placed"));
            place.push(format!("execute if score #left {OBJ} matches 1.. if score #tries {OBJ} matches ..{TRIES} run schedule function {NS}:place 5t"));
            place.push(format!("execute if score #left {OBJ} matches 1.. if score #tries {OBJ} matches {}.. run function {NS}:failed", TRIES + 1));
            extra.push((fun("place"), (place.join("\n") + "\n").into_bytes()));

            // --- placed: постройка стоит — точка спавна и готовность
            let mut placed = Vec::new();
            placed.extend(forceload("remove", x0, z0, x1, z1));
            if surface {
                let dy = spy - py;
                placed.push(format!("execute at {anchor} run summon minecraft:marker {spx} ~{dy} {spz} {{Tags:[\"{NS}_spawn\"]}}"));
                placed.push(format!("execute at {anchor} run setworldspawn {spx} ~{dy} {spz}"));
                placed.push(format!("kill @e[type=minecraft:marker,tag={NS}_anchor]"));
                // точку появления держим загруженной: по ней телепортируем новых игроков
                placed.push(format!("forceload add {spx} {spz}"));
            }
            placed.push(format!("scoreboard players set #ready {OBJ} 1"));
            extra.push((fun("placed"), (placed.join("\n") + "\n").into_bytes()));
            let fail = format!(
                "tellraw @a {{\"text\":\"VORDA: постройку не удалось поставить целиком. Сообщи автору сборки.\",\"color\":\"red\"}}\n{}\nscoreboard players set #ready {OBJ} 1\n",
                forceload("remove", x0, z0, x1, z1).join("\n")
            );
            extra.push((fun("failed"), fail.into_bytes()));
        }
    }
    files.push((fun("setup"), (setup.join("\n") + "\n").into_bytes()));

    // --- tick: пока мир готовится — тёмный экран и защита; потом новичкам — спавн, режим, набор, книга
    let tick = format!(
        "execute unless score #ready {OBJ} matches 1 run effect give @a[tag=!{NS}_joined] minecraft:blindness 2 0 true\n\
         execute unless score #ready {OBJ} matches 1 run effect give @a[tag=!{NS}_joined] minecraft:resistance 2 4 true\n\
         execute if score #ready {OBJ} matches 1 as @a[tag=!{NS}_joined] run function {NS}:join\n"
    );
    files.push((fun("tick"), tick.into_bytes()));
    let mut join = Vec::new();
    let look = format!("{} {}", fmt_angle(cfg.yaw), fmt_angle(cfg.pitch));
    if surface {
        join.push(format!("execute at @e[type=minecraft:marker,tag={NS}_spawn,limit=1] run tp @s {spx}.5 ~ {spz}.5 {look}"));
    } else {
        join.push(format!("tp @s {spx}.5 {spy} {spz}.5 {look}"));
    }
    join.push(format!("gamemode {} @s", cfg.gamemode));
    join.push("effect clear @s minecraft:blindness".into());
    for k in &cfg.kit {
        join.push(format!("give @s {} {}", k.id, k.count));
    }
    if let Some(book) = cfg.book.as_ref().filter(|b| !b.pages.iter().all(|p| p.trim().is_empty())) {
        join.push(book_command(book, v));
    }
    join.push(format!("tag @s add {NS}_joined"));
    files.push((fun("join"), (join.join("\n") + "\n").into_bytes()));
    files.extend(extra);
    Ok(Datapack { files, warnings, parts: parts_n })
}

fn fmt_angle(a: f32) -> String {
    let r = (a * 10.0).round() / 10.0;
    if r.fract() == 0.0 { format!("{}", r as i32) } else { format!("{r:.1}") }
}

fn rule_value(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Number(n) => n.as_i64().unwrap_or(0).to_string(),
        _ => "false".into(),
    }
}

/// Стартовая книга: формат команды по версии (NBT → компоненты с JSON → компоненты SNBT).
fn book_command(b: &super::Book, v: (u32, u32, u32)) -> String {
    let title = if b.title.trim().is_empty() { "Книга" } else { b.title.trim() };
    let author = if b.author.trim().is_empty() { "VORDA" } else { b.author.trim() };
    let pages: Vec<&String> = b.pages.iter().filter(|p| !p.trim().is_empty()).collect();
    if v >= (1, 21, 5) {
        let p: Vec<String> = pages.iter().map(|p| snbt(p)).collect();
        format!("give @s minecraft:written_book[minecraft:written_book_content={{title:{},author:{},pages:[{}]}}]", snbt(title), snbt(author), p.join(","))
    } else if v >= (1, 20, 5) {
        let p: Vec<String> = pages.iter().map(|p| json_in_snbt(p)).collect();
        format!("give @s minecraft:written_book[minecraft:written_book_content={{title:{},author:{},pages:[{}]}}]", snbt(title), snbt(author), p.join(","))
    } else {
        let p: Vec<String> = pages.iter().map(|p| json_in_snbt(p)).collect();
        format!("give @s minecraft:written_book{{title:{},author:{},pages:[{}]}}", snbt(title), snbt(author), p.join(","))
    }
}

// ---------------------------------------------------------------------------------------------
// level.dat

fn rules_tag(cfg: &WorldConfig) -> Tag {
    let mut e = vec![("spawnRadius".to_string(), s("0"))];
    for (k, v) in &cfg.rules {
        e.push((k.clone(), s(&rule_value(v))));
    }
    Tag::Compound(e.into_iter().map(|(k, v)| (k.into_bytes(), v)).collect())
}

fn game_type(mode: &str) -> i32 {
    match mode {
        "creative" => 1,
        "adventure" => 2,
        "spectator" => 3,
        _ => 0,
    }
}
fn difficulty(d: &str) -> i8 {
    match d {
        "peaceful" => 0,
        "easy" => 1,
        "hard" => 3,
        _ => 2,
    }
}

fn dimensions(cfg: &WorldConfig) -> Tag {
    let overworld_gen = match cfg.generator.as_str() {
        "flat" | "void" => {
            let layers = if cfg.generator == "void" {
                vec![c(vec![("block", s("minecraft:air")), ("height", Tag::Int(1))])]
            } else {
                vec![
                    c(vec![("block", s("minecraft:bedrock")), ("height", Tag::Int(1))]),
                    c(vec![("block", s("minecraft:dirt")), ("height", Tag::Int(2))]),
                    c(vec![("block", s("minecraft:grass_block")), ("height", Tag::Int(1))]),
                ]
            };
            let biome = if cfg.generator == "void" { "minecraft:the_void" } else { "minecraft:plains" };
            c(vec![
                ("type", s("minecraft:flat")),
                ("settings", c(vec![("layers", Tag::List(10, layers)), ("biome", s(biome)), ("lakes", Tag::Byte(0)), ("features", Tag::Byte(0)), ("structure_overrides", Tag::List(8, vec![]))])),
            ])
        }
        _ => c(vec![
            ("type", s("minecraft:noise")),
            ("settings", s("minecraft:overworld")),
            ("biome_source", c(vec![("type", s("minecraft:multi_noise")), ("preset", s("minecraft:overworld"))])),
        ]),
    };
    c(vec![
        ("minecraft:overworld", c(vec![("type", s("minecraft:overworld")), ("generator", overworld_gen)])),
        (
            "minecraft:the_nether",
            c(vec![
                ("type", s("minecraft:the_nether")),
                ("generator", c(vec![("type", s("minecraft:noise")), ("settings", s("minecraft:nether")), ("biome_source", c(vec![("type", s("minecraft:multi_noise")), ("preset", s("minecraft:nether"))]))])),
            ]),
        ),
        (
            "minecraft:the_end",
            c(vec![
                ("type", s("minecraft:the_end")),
                ("generator", c(vec![("type", s("minecraft:noise")), ("settings", s("minecraft:end")), ("biome_source", c(vec![("type", s("minecraft:the_end"))]))])),
            ]),
        ),
    ])
}

/// level.dat нового мира (1.19–1.21.8; новее — в формате 1.21.8, игра обновит сама). Уже «инициализирован»:
/// игра не ищет спавн сама и ставит игрока в нашу точку.
pub fn new_level(cfg: &WorldConfig, mc: &str, seed: i64) -> Vec<u8> {
    let (dv, name) = data_version(mc);
    let [x, y, z] = cfg.spawn;
    let data = c(vec![
        ("DataVersion", Tag::Int(dv)),
        ("version", Tag::Int(19133)),
        ("Version", c(vec![("Id", Tag::Int(dv)), ("Name", s(name)), ("Series", s("main")), ("Snapshot", Tag::Byte(0))])),
        ("LevelName", s(&cfg.name)),
        ("initialized", Tag::Byte(1)),
        ("GameType", Tag::Int(game_type(&cfg.gamemode))),
        ("Difficulty", Tag::Byte(difficulty(&cfg.difficulty))),
        ("DifficultyLocked", Tag::Byte(0)),
        ("hardcore", Tag::Byte(cfg.hardcore as i8)),
        ("allowCommands", Tag::Byte(cfg.cheats as i8)),
        ("SpawnX", Tag::Int(x)),
        ("SpawnY", Tag::Int(y)),
        ("SpawnZ", Tag::Int(z)),
        ("SpawnAngle", Tag::Float(cfg.yaw)),
        ("Time", Tag::Long(0)),
        ("DayTime", Tag::Long(cfg.day_time.max(0))),
        ("LastPlayed", Tag::Long(crate::util::time_ms() as i64)),
        ("raining", Tag::Byte(0)),
        ("thundering", Tag::Byte(0)),
        ("rainTime", Tag::Int(0)),
        ("thunderTime", Tag::Int(0)),
        ("clearWeatherTime", Tag::Int(0)),
        ("WanderingTraderSpawnChance", Tag::Int(25)),
        ("WanderingTraderSpawnDelay", Tag::Int(24000)),
        ("GameRules", rules_tag(cfg)),
        (
            "WorldGenSettings",
            c(vec![("seed", Tag::Long(seed)), ("generate_features", Tag::Byte(cfg.structures as i8)), ("bonus_chest", Tag::Byte(0)), ("dimensions", dimensions(cfg))]),
        ),
        ("DataPacks", c(vec![("Enabled", Tag::List(8, vec![s("vanilla"), s(&format!("file/{PACK_DIR}"))])), ("Disabled", Tag::List(8, vec![]))])),
        ("ServerBrands", Tag::List(8, vec![s("vorda-studio")])),
    ]);
    nbt::write_gzip(b"", &c(vec![("Data", data)]))
}

/// level.dat мира-шаблона: без игрока автора, с нашими сложностью, режимом, спавном и именем.
pub fn template_level(raw: &[u8], cfg: &WorldConfig, mc: &str) -> Res<Vec<u8>> {
    let (name, mut root) = nbt::read_gzip(raw)?;
    let data = root.get_mut("Data").ok_or("level.dat повреждён.")?;
    let Tag::Compound(entries) = data else { return Err("level.dat повреждён.".into()) };
    entries.retain(|(k, _)| !matches!(k.as_slice(), b"Player" | b"LevelName" | b"GameType" | b"Difficulty" | b"hardcore" | b"allowCommands"));
    entries.push((b"LevelName".to_vec(), s(&cfg.name)));
    entries.push((b"GameType".to_vec(), Tag::Int(game_type(&cfg.gamemode))));
    entries.push((b"Difficulty".to_vec(), Tag::Byte(difficulty(&cfg.difficulty))));
    entries.push((b"hardcore".to_vec(), Tag::Byte(cfg.hardcore as i8)));
    entries.push((b"allowCommands".to_vec(), Tag::Byte(cfg.cheats as i8)));
    let [x, y, z] = cfg.spawn;
    let has_new_spawn = entries.iter().any(|(k, v)| k == b"spawn" && matches!(v, Tag::Compound(_)));
    if has_new_spawn {
        // 1.21.9+: Data.spawn {pos, yaw, pitch, dimension}
        if let Some((_, Tag::Compound(sp))) = entries.iter_mut().find(|(k, _)| k == b"spawn") {
            sp.retain(|(k, _)| !matches!(k.as_slice(), b"pos" | b"yaw"));
            sp.push((b"pos".to_vec(), Tag::IntArray(vec![x, y, z])));
            sp.push((b"yaw".to_vec(), Tag::Float(cfg.yaw)));
        }
    } else {
        entries.retain(|(k, _)| !matches!(k.as_slice(), b"SpawnX" | b"SpawnY" | b"SpawnZ" | b"SpawnAngle"));
        entries.push((b"SpawnX".to_vec(), Tag::Int(x)));
        entries.push((b"SpawnY".to_vec(), Tag::Int(y)));
        entries.push((b"SpawnZ".to_vec(), Tag::Int(z)));
        entries.push((b"SpawnAngle".to_vec(), Tag::Float(cfg.yaw)));
    }
    if supports_rules(mc) {
        if let Some((_, Tag::Compound(rules))) = entries.iter_mut().find(|(k, _)| k == b"GameRules") {
            let mut set = |k: &str, v: String| {
                rules.retain(|(key, _)| key != k.as_bytes());
                rules.push((k.as_bytes().to_vec(), s(&v)));
            };
            set("spawnRadius", "0".into());
            for (k, v) in &cfg.rules {
                set(k, rule_value(v));
            }
        }
    }
    Ok(nbt::write_gzip(&name, &root))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio_world::{Book, KitItem};

    fn cfg() -> WorldConfig {
        let mut c = WorldConfig::default();
        c.name = "Мельница".into();
        c.place = [-96, 62, -96];
        c.spawn = [12, 71, 38];
        c.yaw = 180.0;
        c.kit = vec![KitItem { id: "minecraft:bread".into(), count: 8 }];
        c.book = Some(Book { title: "Дневник \"мельника\"".into(), author: "Автор".into(), pages: vec!["Строка 1\nСтрока 2 'кавычки' \\ конец".into()] });
        c.rules.insert("doDaylightCycle".into(), serde_json::json!(false));
        c
    }

    fn file<'a>(dp: &'a Datapack, suffix: &str) -> &'a str {
        std::str::from_utf8(&dp.files.iter().find(|(p, _)| p.ends_with(suffix)).unwrap_or_else(|| panic!("нет {suffix}")).1).unwrap()
    }

    #[test]
    fn versions() {
        assert_eq!(ver("1.20.1"), (1, 20, 1));
        assert_eq!(ver("1.21"), (1, 21, 0));
        assert_eq!(ver("26.1"), (26, 1, 0));
        assert_eq!(data_version("1.20.1").0, 3465);
        assert_eq!(data_version("1.21.10"), (4440, "1.21.8"));
        assert_eq!(pack_format("1.20.1"), 15);
        assert_eq!(pack_format("1.21.1"), 48);
        assert!(!supports_structure("1.18.2"));
        assert!(supports_surface("1.20.1") && !supports_surface("1.19.2"));
        assert_eq!(seed_of("12345"), 12345);
        assert_eq!(seed_of("vorda"), "vorda".chars().fold(0i32, |h, ch| h.wrapping_mul(31).wrapping_add(ch as i32)) as i64);
    }

    #[test]
    fn template_mode_datapack_1_20_1() {
        let dp = datapack(&cfg(), "1.20.1", None).unwrap();
        assert!(dp.files.iter().any(|(p, _)| p == "data/minecraft/tags/functions/load.json"), "1.20 — папки во множественном числе");
        let setup = file(&dp, "setup.mcfunction");
        assert!(setup.contains("gamerule doDaylightCycle false"));
        assert!(setup.contains("setworldspawn 12 71 38"));
        assert!(setup.contains("scoreboard players set #ready vorda_studio 1"));
        let join = file(&dp, "join.mcfunction");
        assert!(join.contains("tp @s 12.5 71 38.5 180 0"));
        assert!(join.contains("give @s minecraft:bread 8"));
        // 1.20.1: книга NBT, страница — JSON внутри одинарных кавычек; перевод строки не рвёт команду
        let book = join.lines().find(|l| l.contains("written_book")).unwrap();
        assert!(book.starts_with("give @s minecraft:written_book{title:\"Дневник \\\"мельника\\\"\""), "{book}");
        assert!(book.contains(r#"'"Строка 1\\nСтрока 2 \'кавычки\' \\\\ конец"'"#), "{book}");
        assert_eq!(join.lines().count(), 6);
    }

    #[test]
    fn structure_mode_places_parts_with_rotation() {
        let mut st = Structure::empty(100, 10, 50).unwrap();
        st.palette.push("minecraft:stone".into());
        st.blocks.iter_mut().for_each(|b| *b = 1);
        let mut c = cfg();
        c.rotation = 90;
        let dp = datapack(&c, "1.21.1", Some(&st)).unwrap();
        assert_eq!(dp.parts, 3 * 1 * 2);
        assert!(dp.files.iter().any(|(p, _)| p == "data/vorda_studio/structure/part_0.nbt"), "1.21 — папки в единственном числе");
        let place = file(&dp, "place.mcfunction");
        // Повёрнутая на 90° постройка 100×50 занимает x ∈ [-96, -47], z ∈ [-96, 3]: опора — (-96+50-1, -96).
        assert!(place.contains("place template vorda_studio:part_0 -47 62 -96 clockwise_90"), "{place}");
        // Часть со сдвигом x=48 после поворота уходит по z на +48.
        assert!(place.contains("place template vorda_studio:part_1 -47 62 -48 clockwise_90"), "{place}");
        let setup = file(&dp, "setup.mcfunction");
        assert!(setup.contains("forceload add"));
        // книга 1.21.1 — компоненты с JSON
        assert!(file(&dp, "join.mcfunction").contains("written_book[minecraft:written_book_content={title:"));
    }

    #[test]
    fn surface_mode_and_old_versions() {
        let mut st = Structure::empty(4, 4, 4).unwrap();
        st.palette.push("minecraft:stone".into());
        st.blocks[0] = 1;
        let mut c = cfg();
        c.surface = true;
        c.sink = 3;
        let dp = datapack(&c, "1.20.1", Some(&st)).unwrap();
        let place = file(&dp, "place.mcfunction");
        assert!(place.contains("positioned over world_surface run summon minecraft:marker"));
        assert!(place.contains("run place template vorda_studio:part_0 -96 ~-3 -96 none"), "{place}");
        assert!(file(&dp, "placed.mcfunction").contains("setworldspawn 12 ~9 38"));
        assert!(datapack(&c, "1.19.2", Some(&st)).is_err());
        assert!(datapack(&cfg(), "1.18.2", Some(&st)).is_err());
        // 1.21.5+: книга SNBT
        assert!(file(&datapack(&cfg(), "1.21.5", None).unwrap(), "join.mcfunction").contains("pages:[\"Строка 1\\nСтрока 2 'кавычки' \\\\ конец\"]"));
    }

    #[test]
    fn forceload_is_cut_to_256_chunks() {
        let cmds = forceload("add", 0, 0, 511, 511);
        assert!(cmds.len() >= 4);
        for cmd in &cmds {
            let n: Vec<i32> = cmd.split(' ').skip(2).map(|v| v.parse().unwrap()).collect();
            let chunks = ((n[2] - n[0]) / 16 + 1) * ((n[3] - n[1]) / 16 + 1);
            assert!(chunks <= 256, "{cmd}");
        }
    }

    #[test]
    fn levels() {
        let c = cfg();
        let (_, root) = nbt::read_gzip(&new_level(&c, "1.21.1", 42)).unwrap();
        let d = root.get("Data").unwrap();
        assert_eq!(d.get("SpawnX"), Some(&Tag::Int(12)));
        assert_eq!(d.get("WorldGenSettings").and_then(|w| w.get("seed")), Some(&Tag::Long(42)));
        assert_eq!(d.get("LevelName").and_then(Tag::text).as_deref(), Some("Мельница"));
        // шаблон: игрок автора убран, спавн наш
        let lvl = c_level_with_player();
        let out = template_level(&lvl, &c, "1.20.1").unwrap();
        let (_, r) = nbt::read_gzip(&out).unwrap();
        let d = r.get("Data").unwrap();
        assert!(d.get("Player").is_none());
        assert_eq!(d.get("SpawnZ"), Some(&Tag::Int(38)));
        assert_eq!(d.get("GameRules").and_then(|g| g.get("doDaylightCycle")).and_then(Tag::text).as_deref(), Some("false"));
    }

    fn c_level_with_player() -> Vec<u8> {
        let data = c(vec![
            ("LevelName", s("Мой мир")),
            ("Player", c(vec![("Health", Tag::Float(20.0))])),
            ("SpawnX", Tag::Int(0)),
            ("SpawnY", Tag::Int(64)),
            ("SpawnZ", Tag::Int(0)),
            ("GameRules", c(vec![("doDaylightCycle", s("true"))])),
        ]);
        nbt::write_gzip(b"", &c(vec![("Data", data)]))
    }
}
