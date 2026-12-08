//! Мир игрока из настроек «Мира и спавна»: датапак `vorda_studio_world` (постройка частями, спавн, правила, стартовый
//! набор) и `level.dat` нового мира. Всё, что попадает в команды, — числа и id после строгой проверки
//! (`WorldConfig::validate`), свободного текста в командах нет. Стартовая книга — одна на сборку, в «Проверке и выпуске».
use super::formats::{self, c, s, Part, Structure};
use super::WorldConfig;
use crate::link::world::nbt::{self, Tag};
use crate::util::Res;

pub const PACK_DIR: &str = "vorda_studio_world";
const NS: &str = "vorda_studio";
const OBJ: &str = "vorda_studio";
/// Сколько раз пробуем поставить части (раз в 5 тиков): ~5 минут на генерацию чанков слабым ПК.
const TRIES: u32 = 1200;
/// На сколько блоков самое большее поднимаем игрока, если точка спавна оказалась в земле.
const RISE: u32 = 128;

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
            // имена блоков — как в этой версии игры (short_grass → grass для 1.20.1 и т. п.)
            let st_game = formats::for_game(st, mc);
            let st: &Structure = &st_game;
            if !supports_structure(mc) {
                return Err(format!("Постройка в новом мире работает с Minecraft 1.19. Для {mc} выбери «Мир-шаблон»."));
            }
            if surface && !supports_surface(mc) {
                return Err(format!("«На поверхности» работает с Minecraft 1.19.4. Для {mc} задай высоту числом."));
            }
            let (rot, pivot, foot) = rotation(cfg, st);
            // «Расчистить место» — две фазы: сначала весь объём воздухом, через 5 тиков сама постройка (без воздуха).
            // Одним проходом снизу вверх посевы вставали, пока над ними ещё лежала природная земля: без неба и света
            // игра их ломала при первом же обновлении соседа, и игрок на входе подбирал семена и пшеницу.
            let dv = data_version(mc).0;
            let parts = formats::split(st, false, dv);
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
            // Команда «поставить шаблон» для ячейки со сдвигом `o`; `guard` — условия до `store`.
            let put = |guard: &str, score: &str, target: &str, o: [usize; 3]| {
                let (dx, dz) = rot_offset(cfg.rotation, o[0] as i32, o[2] as i32);
                if surface {
                    // Основание постройки — на поверхности в её центре, минус заглубление.
                    format!("execute at {anchor} {guard}unless score {score} {OBJ} matches 1 store success score {score} {OBJ} run place template {target} {} ~{} {} {rot}", pivot[0] + dx, o[1] as i32 - cfg.sink, pivot[1] + dz)
                } else {
                    format!("execute {guard}unless score {score} {OBJ} matches 1 store success score {score} {OBJ} run place template {target} {} {} {} {rot}", pivot[0] + dx, py + o[1] as i32, pivot[1] + dz)
                }
            };
            // `kill` по объёму постройки с запасом в 2 блока (`what` — фильтр сущностей).
            let h = st.sy as i32;
            let sweep = |guard: &str, what: &str| {
                let (dx, dy, dz) = (foot[0] as i32 + 3, h + 3, foot[1] as i32 + 3);
                if surface {
                    format!("execute {guard}at {anchor} positioned {} ~{} {} run kill @e[{what},dx={dx},dy={dy},dz={dz}]", x0 - 2, -cfg.sink - 2, z0 - 2)
                } else {
                    format!("execute {guard}run kill @e[{what},x={},y={},z={},dx={dx},dy={dy},dz={dz}]", x0 - 2, py - 2, z0 - 2)
                }
            };
            let mut guard = String::new();
            if cfg.clear_air {
                // животные из природы в объёме иначе задохнутся в стенах или вытопчут грядки; их добычу уберёт placed
                place.push(sweep(&format!("unless score #cleared {OBJ} matches 1 "), "type=!minecraft:player,type=!minecraft:marker,type=!minecraft:item"));
                // фаза 1: воздух во всех ячейках; шаблон воздуха — один на каждый размер ячейки
                place.push(format!("scoreboard players set #cleft {OBJ} 0"));
                let mut sizes: Vec<[usize; 3]> = Vec::new();
                for (n, (o, size)) in formats::grid(st).into_iter().enumerate() {
                    let k = sizes.iter().position(|s| *s == size).unwrap_or_else(|| {
                        sizes.push(size);
                        extra.push((format!("data/{NS}/{sdir}/clear_{}.nbt", sizes.len() - 1), formats::air_part(size, dv)));
                        sizes.len() - 1
                    });
                    place.push(put("", &format!("#c{n}"), &format!("{NS}:clear_{k}"), o));
                    place.push(format!("execute unless score #c{n} {OBJ} matches 1 run scoreboard players add #cleft {OBJ} 1"));
                }
                place.push(format!("scoreboard players operation #left {OBJ} += #cleft {OBJ}"));
                guard = format!("if score #cleared {OBJ} matches 1 ");
            }
            // фаза 2: сама постройка — только после расчистки и не раньше следующего захода (свет и небо уже новые)
            for p in &parts {
                let Part { index: i, offset: o, .. } = p;
                place.push(put(&guard, &format!("#p{i}"), &format!("{NS}:part_{i}"), *o));
                place.push(format!("execute unless score #p{i} {OBJ} matches 1 run scoreboard players add #left {OBJ} 1"));
                extra.push((format!("data/{NS}/{sdir}/part_{i}.nbt"), p.nbt.clone()));
            }
            if cfg.clear_air {
                place.push(format!("execute if score #cleft {OBJ} matches 0 run scoreboard players set #cleared {OBJ} 1"));
            }
            place.push(format!("execute if score #left {OBJ} matches 0 run function {NS}:placed"));
            place.push(format!("execute if score #left {OBJ} matches 1.. if score #tries {OBJ} matches ..{TRIES} run schedule function {NS}:place 5t"));
            place.push(format!("execute if score #left {OBJ} matches 1.. if score #tries {OBJ} matches {}.. run function {NS}:failed", TRIES + 1));
            extra.push((fun("place"), (place.join("\n") + "\n").into_bytes()));

            // --- placed: постройка стоит — точка спавна и готовность
            let mut placed = Vec::new();
            // всё, что выпало при расчистке и стройке (семена с травы, цветы, добыча), — иначе игрок подберёт на входе
            placed.push(sweep("", "type=minecraft:item"));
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

    // --- tick: пока мир готовится — тёмный экран и защита; потом новичкам — спавн, режим, набор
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
    // Точка внутри блоков (рельеф выше задуманного, промах с высотой) — поднимаем, пока ноги и голова не свободны.
    join.push(format!("scoreboard players set #rise {OBJ} 0"));
    join.push(format!("function {NS}:rise"));
    join.push(format!("gamemode {} @s", cfg.gamemode));
    join.push("effect clear @s minecraft:blindness".into());
    for k in &cfg.kit {
        join.push(format!("give @s {} {}", k.id, k.count));
    }
    join.push(format!("tag @s add {NS}_joined"));
    files.push((fun("join"), (join.join("\n") + "\n").into_bytes()));
    let free = format!("#{NS}:free");
    files.push((
        fun("rise"),
        format!(
            "scoreboard players add #rise {OBJ} 1\n\
             execute if score #rise {OBJ} matches ..{RISE} at @s unless block ~ ~ ~ {free} run function {NS}:rise_up\n\
             execute if score #rise {OBJ} matches ..{RISE} at @s unless block ~ ~1 ~ {free} run function {NS}:rise_up\n"
        )
        .into_bytes(),
    ));
    files.push((fun("rise_up"), format!("tp @s ~ ~1 ~\nfunction {NS}:rise\n").into_bytes()));
    let bdir = if new_dirs { "tags/block" } else { "tags/blocks" };
    files.push((format!("data/{NS}/{bdir}/free.json"), free_blocks_tag()));
    files.extend(extra);
    // таблицы добычи постройки (ИИ-строитель v2): обе папки — 1.21+ читает loot_table, старые версии — loot_tables
    for (name, json) in st.map(|s| s.loot.as_slice()).unwrap_or_default() {
        if let Some((ns, path)) = name.split_once(':') {
            for dir in ["loot_table", "loot_tables"] {
                files.push((format!("data/{ns}/{dir}/{path}.json"), json.clone().into_bytes()));
            }
        }
    }
    Ok(Datapack { files, warnings, parts: parts_n })
}

/// Блоки, в которых можно стоять: воздух, трава, цветы, снег, вода, посевы… Записи необязательные: в версии без
/// такого блока или тега игра их просто пропустит.
fn free_blocks_tag() -> Vec<u8> {
    const FREE: &[&str] = &[
        "minecraft:air", "minecraft:cave_air", "minecraft:void_air", "minecraft:structure_void", "#minecraft:replaceable_plants",
        "#minecraft:flowers", "#minecraft:saplings", "#minecraft:crops", "#minecraft:signs", "#minecraft:banners",
        "#minecraft:wool_carpets", "#minecraft:buttons", "#minecraft:pressure_plates", "#minecraft:rails",
        "minecraft:grass", "minecraft:short_grass", "minecraft:tall_grass", "minecraft:fern", "minecraft:large_fern",
        "minecraft:snow", "minecraft:water", "minecraft:torch", "minecraft:wall_torch", "minecraft:lantern",
        "minecraft:redstone_wire", "minecraft:tripwire", "minecraft:ladder", "minecraft:vine", "minecraft:light",
        "minecraft:dead_bush", "minecraft:glow_lichen", "minecraft:seagrass", "minecraft:tall_seagrass",
    ];
    let values: Vec<serde_json::Value> = FREE.iter().map(|id| serde_json::json!({"id": id, "required": false})).collect();
    serde_json::to_vec_pretty(&serde_json::json!({"values": values})).unwrap_or_default()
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
    use crate::studio_world::KitItem;

    fn cfg() -> WorldConfig {
        let mut c = WorldConfig::default();
        c.name = "Мельница".into();
        c.place = [-96, 62, -96];
        c.spawn = [12, 71, 38];
        c.yaw = 180.0;
        c.kit = vec![KitItem { key: String::new(), id: "minecraft:bread".into(), count: 8 }];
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
        // книги нет: она одна на сборку, в «Проверке и выпуске»
        assert!(!join.contains("written_book"));
        assert_eq!(join.lines().count(), 7);
    }

    /// Спавн в земле (баг «Мельницы»): после телепорта игрока поднимает, пока ноги и голова не в свободных блоках.
    #[test]
    fn join_lifts_player_out_of_ground() {
        for (mc, tag_dir, fun_dir) in [("1.20.1", "tags/blocks", "functions"), ("1.21.1", "tags/block", "function")] {
            let dp = datapack(&cfg(), mc, None).unwrap();
            let join = file(&dp, "join.mcfunction");
            let tp = join.find("tp @s").unwrap();
            let rise = join.find("function vorda_studio:rise").expect("подъём после телепорта");
            assert!(tp < rise && rise < join.find("give @s").unwrap(), "{join}");
            let r = file(&dp, &format!("{fun_dir}/rise.mcfunction"));
            assert!(r.contains("unless block ~ ~ ~ #vorda_studio:free run function vorda_studio:rise_up"), "{r}");
            assert!(r.contains("unless block ~ ~1 ~ #vorda_studio:free"), "голова тоже");
            assert!(r.contains(&format!("matches ..{RISE}")), "подъём ограничен");
            assert!(file(&dp, "rise_up.mcfunction").starts_with("tp @s ~ ~1 ~\n"));
            let tag: serde_json::Value = serde_json::from_str(file(&dp, &format!("data/vorda_studio/{tag_dir}/free.json"))).unwrap();
            let ids: Vec<&str> = tag["values"].as_array().unwrap().iter().map(|v| v["id"].as_str().unwrap()).collect();
            assert!(ids.contains(&"minecraft:air") && ids.contains(&"minecraft:short_grass") && ids.contains(&"minecraft:grass"));
            assert!(!ids.contains(&"minecraft:lava") && !ids.contains(&"minecraft:dirt"));
            assert!(tag["values"].as_array().unwrap().iter().all(|v| v["required"] == false), "старые версии не должны падать");
        }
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
    }

    /// Посевы осыпались («Мельница»): расчистка — первой фазой, постройка — только после неё, на следующем заходе.
    #[test]
    fn clearing_goes_first_then_structure() {
        // 100×60×50: камень только внизу; ячеек 3×2×2, непустых частей — 3×2 (нижний слой)
        let mut st = Structure::empty(100, 60, 50).unwrap();
        st.palette.push("minecraft:stone".into());
        for z in 0..50 {
            for x in 0..100 {
                let i = st.idx(x, 0, z);
                st.blocks[i] = 1;
            }
        }
        let dp = datapack(&cfg(), "1.20.1", Some(&st)).unwrap();
        assert_eq!(dp.parts, 3 * 2, "постройка — только непустые части нижнего слоя");
        let place = file(&dp, "place.mcfunction");
        let clears = place.lines().filter(|l| l.contains("place template vorda_studio:clear_")).count();
        assert_eq!(clears, 3 * 2 * 2, "воздух — во всех ячейках, и в пустых");
        // шаблоны воздуха — по одному на размер: 48·48·48, 4·48·48, 48·12·48, 4·12·48, 48·48·2, 4·48·2, 48·12·2, 4·12·2
        let air_files = dp.files.iter().filter(|(p, _)| p.contains("/clear_")).count();
        assert_eq!(air_files, 8);
        let first_build = place.lines().position(|l| l.contains("vorda_studio:part_")).unwrap();
        let last_clear = place.lines().enumerate().filter(|(_, l)| l.contains("vorda_studio:clear_")).map(|(i, _)| i).last().unwrap();
        assert!(last_clear < first_build);
        for l in place.lines().filter(|l| l.contains("place template vorda_studio:part_")) {
            assert!(l.contains("if score #cleared vorda_studio matches 1 unless score #p"), "{l}");
        }
        // «расчищено» ставится в конце захода — постройка пойдёт на следующем (через 5 тиков)
        let cleared = place.lines().position(|l| l.contains("set #cleared")).unwrap();
        assert!(cleared > first_build);
        // части постройки — без воздуха, шаблон воздуха — только воздух
        let part0 = &dp.files.iter().find(|(p, _)| p.ends_with("part_0.nbt")).unwrap().1;
        let (_, r) = nbt::read_gzip(part0).unwrap();
        assert!(formats::list(r.get("palette")).iter().all(|p| p.get("Name").and_then(Tag::text).as_deref() != Some("minecraft:air")));
        let clear0 = &dp.files.iter().find(|(p, _)| p.ends_with("clear_0.nbt")).unwrap().1;
        let (_, a) = nbt::read_gzip(clear0).unwrap();
        assert_eq!(formats::list(a.get("blocks")).len(), 48 * 48 * 48);
        // без расчистки — одна фаза, как раньше
        let mut keep = cfg();
        keep.clear_air = false;
        let place = file(&datapack(&keep, "1.20.1", Some(&st)).unwrap(), "place.mcfunction").to_string();
        assert!(!place.contains("clear_") && !place.contains("#cleared"));
    }

    #[test]
    fn short_grass_becomes_grass_in_1_20_1() {
        let mut st = Structure::empty(2, 2, 1).unwrap();
        st.palette.extend(["minecraft:grass_block[snowy=false]".to_string(), "minecraft:short_grass".into()]);
        st.blocks = vec![1, 1, 2, 2];
        st.data_version = 3955;
        let names = |mc: &str| -> Vec<String> {
            let dp = datapack(&cfg(), mc, Some(&st)).unwrap();
            let part = &dp.files.iter().find(|(p, _)| p.ends_with("part_0.nbt")).unwrap().1;
            let (_, r) = nbt::read_gzip(part).unwrap();
            formats::list(r.get("palette")).iter().filter_map(|p| p.get("Name").and_then(Tag::text)).map(|s| s.to_string()).collect()
        };
        let old = names("1.20.1");
        assert!(old.contains(&"minecraft:grass".to_string()) && !old.contains(&"minecraft:short_grass".to_string()), "{old:?}");
        assert!(names("1.21.1").contains(&"minecraft:short_grass".to_string()));
    }

    #[test]
    fn drops_from_clearing_are_swept() {
        let mut st = Structure::empty(10, 8, 6).unwrap();
        st.palette.push("minecraft:wheat".into());
        st.blocks[0] = 1;
        let dp = datapack(&cfg(), "1.20.1", Some(&st)).unwrap();
        let place = file(&dp, "place.mcfunction");
        let mobs = place.lines().find(|l| l.contains("run kill @e[type=!minecraft:player")).expect("мобы в объёме");
        assert!(mobs.starts_with("execute unless score #cleared vorda_studio matches 1 run kill"), "{mobs}");
        assert!(mobs.contains("type=!minecraft:marker") && mobs.contains("dx=13,dy=11,dz=9"), "{mobs}");
        let placed = file(&dp, "placed.mcfunction");
        assert!(placed.lines().next().unwrap().contains("kill @e[type=minecraft:item,"), "{placed}");
        // на поверхности — от якоря, до его удаления
        let mut c = cfg();
        c.surface = true;
        c.sink = 1;
        let placed = file(&datapack(&c, "1.20.1", Some(&st)).unwrap(), "placed.mcfunction").to_string();
        let sweep = placed.lines().position(|l| l.contains("type=minecraft:item")).unwrap();
        assert!(placed.lines().nth(sweep).unwrap().contains("at @e[type=minecraft:marker,tag=vorda_studio_anchor,limit=1] positioned"));
        assert!(placed.lines().nth(sweep).unwrap().contains(" ~-3 "));
        assert!(sweep < placed.lines().position(|l| l.contains("kill @e[type=minecraft:marker")).unwrap());
        // без расчистки мобов не трогаем
        let mut keep = cfg();
        keep.clear_air = false;
        assert!(!file(&datapack(&keep, "1.20.1", Some(&st)).unwrap(), "place.mcfunction").contains("kill"));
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

    #[test]
    fn ai_datapack_brings_loot_tables_into_the_world() {
        use crate::link::world::nbt::Tag;
        use std::io::Write;
        // датапак ИИ-строителя v2: сундук со ссылкой на свою таблицу и сама таблица в обеих папках
        let chest = c(vec![("Name", s("minecraft:chest")), ("Properties", c(vec![("facing", s("north")), ("type", s("single")), ("waterlogged", s("false"))]))]);
        let block = c(vec![
            ("pos", Tag::List(3, vec![Tag::Int(0), Tag::Int(0), Tag::Int(0)])),
            ("state", Tag::Int(0)),
            ("nbt", c(vec![("id", s("minecraft:chest")), ("LootTable", s("vorda:mill/kitchen"))])),
        ]);
        let root = c(vec![("DataVersion", Tag::Int(3465)), ("size", Tag::List(3, vec![Tag::Int(1), Tag::Int(1), Tag::Int(1)])), ("palette", Tag::List(10, vec![chest])), ("blocks", Tag::List(10, vec![block]))]);
        let table = r#"{"type":"minecraft:chest","pools":[{"rolls":{"min":2,"max":4},"entries":[{"type":"minecraft:item","name":"minecraft:bread","weight":5}]}]}"#;
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("pack.mcmeta", o).unwrap();
            z.write_all(br#"{"pack":{"pack_format":15,"description":"x"}}"#).unwrap();
            z.start_file("data/vorda/structure/mill.nbt", o).unwrap();
            z.write_all(&nbt::write_gzip(b"", &root)).unwrap();
            for dir in ["loot_table", "loot_tables"] {
                z.start_file(format!("data/vorda/{dir}/mill/kitchen.json"), o).unwrap();
                z.write_all(table.as_bytes()).unwrap();
            }
            z.finish().unwrap();
        }
        let mut st = formats::parse_file("scene.zip", buf.get_ref()).unwrap();
        assert_eq!(st.loot.len(), 1, "одна таблица, хоть и в двух папках");
        assert_eq!(crate::studio_world::safety::sanitize(&mut st).loot, 0);
        // хранение в сборке не теряет таблицы
        let st = formats::load(&formats::store(&st)).unwrap();
        let dp = datapack(&cfg(), "1.20.1", Some(&st)).unwrap();
        for p in ["data/vorda/loot_tables/mill/kitchen.json", "data/vorda/loot_table/mill/kitchen.json"] {
            assert!(dp.files.iter().any(|(f, _)| f == p), "{p}");
        }
        let part = dp.files.iter().find(|(f, _)| f.ends_with("part_0.nbt")).unwrap();
        let (_, nbt_root) = nbt::read_gzip(&part.1).unwrap();
        let be = formats::list(nbt_root.get("blocks")).iter().find_map(|b| b.get("nbt")).unwrap();
        assert_eq!(be.get("LootTable").and_then(Tag::text).as_deref(), Some("vorda:mill/kitchen"));
    }
}
