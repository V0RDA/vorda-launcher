//! Правки автора поверх постройки («Мир и спавн» → 3D-предпросмотр): поставить, убрать, заменить блок, линия и
//! заливка, содержимое сундуков, бочек и печей. Это отдельный слой в `config.json`: исходник (`source.vsw`) не
//! меняется, слой можно выключить или сбросить. При сохранении слой запекается в постройку, и её части ставятся той
//! же двухфазной расстановкой (`pack.rs`).
//!
//! Координаты и состояния — в системе исходной постройки (без поворота): игра сама поворачивает их при `place template`.
//! Убранный блок — `cave_air`: это воздух, но не «пустота», и он ставится даже без «Расчистить место».
//!
//! Безопасность: состояния и предметы — только по белому формату `ns:path[k=v]`, без командных блоков, блоков
//! структур и пазлов; у предметов нет NBT вовсе (только id и количество), так что команд в предметах быть не может;
//! таблицы добычи — из белого списка ванили.
use super::formats::{self, c, s, Structure};
use crate::link::world::nbt::Tag;
use crate::util::Res;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap, HashSet};

/// Не больше операций во всём слое (заливка — одна операция).
pub const MAX_OPS: usize = 5000;
/// Самая большая заливка.
pub const MAX_BOX: i64 = 64 * 64 * 64;
/// Так ставится убранный блок.
pub const REMOVED: &str = "minecraft:cave_air";
/// С этой версии данных (1.20.5) у предметов `count` (int) вместо `Count` (byte).
const ITEM_COUNT_DV: i32 = 3837;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct SlotItem {
    pub slot: u8,
    pub id: String,
    pub count: u8,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct EditOp {
    /// Углы коробки включительно (один блок — `from == to`)
    pub from: [i32; 3],
    pub to: [i32; 3],
    /// Состояние блока `ns:path[k=v,…]`; пусто — убрать (воздух)
    pub state: String,
    /// Содержимое контейнера (сундук, бочка, печь…)
    pub items: Vec<SlotItem>,
    /// Или таблица добычи ванили (`chests/…`), заполнится, когда игрок откроет
    pub loot: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct EditGroup {
    /// Устойчивый ключ группы (Студия вдвоём); пусто — старый конфиг
    #[serde(skip_serializing_if = "String::is_empty")]
    pub key: String,
    /// Что сделано — для списка правок («Сундук: 5 предметов», «Заливка 6×1×4: дубовые доски»)
    pub label: String,
    pub on: bool,
    pub ops: Vec<EditOp>,
}

impl Default for EditGroup {
    fn default() -> Self {
        Self { key: String::new(), label: String::new(), on: true, ops: Vec::new() }
    }
}

/// Таблицы добычи для сундуков «по смыслу» — есть во всех версиях с 1.19.
pub const LOOT: &[&str] = &[
    "chests/village/village_plains_house",
    "chests/village/village_taiga_house",
    "chests/village/village_weaponsmith",
    "chests/village/village_toolsmith",
    "chests/village/village_armorer",
    "chests/village/village_butcher",
    "chests/village/village_cartographer",
    "chests/village/village_temple",
    "chests/simple_dungeon",
    "chests/abandoned_mineshaft",
    "chests/desert_pyramid",
    "chests/jungle_temple",
    "chests/igloo_chest",
    "chests/shipwreck_supply",
    "chests/shipwreck_treasure",
    "chests/buried_treasure",
    "chests/pillager_outpost",
    "chests/ruined_portal",
    "chests/stronghold_corridor",
    "chests/woodland_mansion",
    "chests/spawn_bonus_chest",
];

/// Контейнер ванили: id блок-сущности и число ячеек.
pub fn container(state: &str) -> Option<(&'static str, u8)> {
    let name = formats::split_state(state).0;
    Some(match name {
        "minecraft:chest" => ("minecraft:chest", 27),
        "minecraft:trapped_chest" => ("minecraft:trapped_chest", 27),
        "minecraft:barrel" => ("minecraft:barrel", 27),
        "minecraft:furnace" => ("minecraft:furnace", 3),
        "minecraft:smoker" => ("minecraft:smoker", 3),
        "minecraft:blast_furnace" => ("minecraft:blast_furnace", 3),
        "minecraft:hopper" => ("minecraft:hopper", 5),
        "minecraft:dispenser" => ("minecraft:dispenser", 9),
        "minecraft:dropper" => ("minecraft:dropper", 9),
        _ => return None,
    })
}

/// Блоки и предметы, которых в правках не бывает: команды, структуры, пазлы, отладка.
pub fn banned(id: &str) -> bool {
    let path = id.split_once(':').map(|(_, p)| p).unwrap_or(id);
    path.contains("command_block") || matches!(path, "structure_block" | "jigsaw" | "structure_void" | "debug_stick" | "knowledge_book")
}

/// Строгая проверка слоя (из `WorldConfig::validate`): всё, что уйдёт в постройку, — по белому формату.
/// Ключи элементов: до 32 символов [A-Za-z0-9_-], без повторов (пустые — можно).
pub fn check_keys<'a>(keys: impl Iterator<Item = &'a str>) -> Res<()> {
    let mut seen = HashSet::new();
    for k in keys.filter(|k| !k.is_empty()) {
        if k.len() > 32 || !k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') || !seen.insert(k) {
            return Err("Ключ элемента в настройках мира задан неверно.".into());
        }
    }
    Ok(())
}

pub fn validate(groups: &mut [EditGroup], clean: impl Fn(&str, usize) -> String) -> Res<()> {
    check_keys(groups.iter().map(|g| g.key.as_str()))?;
    let total: usize = groups.iter().map(|g| g.ops.len()).sum();
    if groups.len() > MAX_OPS || total > MAX_OPS {
        return Err(format!("Правок слишком много — не больше {MAX_OPS}."));
    }
    for g in groups.iter_mut() {
        g.label = clean(g.label.trim(), 80).replace('\n', " ");
        for op in &mut g.ops {
            let ok_pos = |p: &[i32; 3]| p.iter().all(|v| (0..4096).contains(v));
            if !ok_pos(&op.from) || !ok_pos(&op.to) {
                return Err("Правка вне постройки.".into());
            }
            let vol: i64 = (0..3).map(|i| (op.from[i] - op.to[i]).abs() as i64 + 1).product();
            if vol > MAX_BOX {
                return Err("Заливка больше 64×64×64 — раздели её.".into());
            }
            op.state = op.state.trim().to_string();
            if !op.state.is_empty() && (!formats::valid_state(&op.state) || op.state.len() > 300 || banned(formats::split_state(&op.state).0)) {
                return Err(format!("Блок «{}» в правках недопустим.", clean(&op.state, 60)));
            }
            let room = container(&op.state).map(|(_, n)| n);
            if (!op.items.is_empty() || !op.loot.is_empty()) && (room.is_none() || vol != 1) {
                return Err("Содержимое бывает только у одного сундука, бочки или печи.".into());
            }
            if !op.items.is_empty() && !op.loot.is_empty() {
                return Err("У сундука — либо свои предметы, либо таблица добычи.".into());
            }
            if !op.loot.is_empty() && (!LOOT.contains(&op.loot.as_str()) || room == Some(3)) {
                return Err("Неизвестная таблица добычи.".into());
            }
            let mut slots = HashSet::new();
            for it in &mut op.items {
                it.id = it.id.trim().to_ascii_lowercase();
                if !it.id.contains(':') {
                    it.id = format!("minecraft:{}", it.id);
                }
                if !super::valid_item(&it.id) || banned(&it.id) || !(1..=64).contains(&it.count) || it.slot >= room.unwrap_or(0) || !slots.insert(it.slot) {
                    return Err(format!("Предмет «{}» в сундуке задан неверно.", clean(&it.id, 60)));
                }
            }
        }
    }
    Ok(())
}

/// Блок-сущность контейнера для части постройки. Формат предметов — по версии данных `dv`.
fn container_nbt(be: &str, op: &EditOp, dv: i32) -> Tag {
    if !op.loot.is_empty() {
        return c(vec![("id", s(be)), ("LootTable", s(&format!("minecraft:{}", op.loot)))]);
    }
    let items = op
        .items
        .iter()
        .map(|it| {
            if dv >= ITEM_COUNT_DV {
                c(vec![("Slot", Tag::Byte(it.slot as i8)), ("id", s(&it.id)), ("count", Tag::Int(it.count as i32))])
            } else {
                c(vec![("Slot", Tag::Byte(it.slot as i8)), ("id", s(&it.id)), ("Count", Tag::Byte(it.count as i8))])
            }
        })
        .collect();
    c(vec![("id", s(be)), ("Items", Tag::List(10, items))])
}

/// Запечь включённые правки в постройку. `item_dv` — версия данных для предметов (меньшая из постройки и игры:
/// старая игра новый формат не прочтёт, новая обновит старый сама). `known` — блоки игры и модов сборки; блок не из
/// них пропускается с предупреждением (None — проверить не по чему).
pub fn apply<'a>(st: &'a Structure, groups: &[EditGroup], on: bool, item_dv: i32, known: Option<&BTreeSet<String>>) -> (Cow<'a, Structure>, Vec<String>) {
    if !on || groups.iter().all(|g| !g.on || g.ops.is_empty()) {
        return (Cow::Borrowed(st), Vec::new());
    }
    let mut out = st.clone();
    let mut ids: HashMap<String, u16> = out.palette.iter().enumerate().map(|(i, p)| (p.clone(), i as u16)).collect();
    let mut unknown = BTreeSet::new();
    let mut outside = 0usize;
    let mut touched: HashSet<[i32; 3]> = HashSet::new();
    let mut nbt: HashMap<[i32; 3], Tag> = HashMap::new();
    let size = [out.sx as i32, out.sy as i32, out.sz as i32];
    for op in groups.iter().filter(|g| g.on).flat_map(|g| &g.ops) {
        let state = if op.state.is_empty() { REMOVED } else { op.state.as_str() };
        let name = formats::split_state(state).0;
        if state != REMOVED && known.is_some_and(|k| !k.contains(name)) {
            unknown.insert(name.to_string());
            continue;
        }
        if ids.len() >= u16::MAX as usize - 1 && !ids.contains_key(state) {
            continue;
        }
        let pi = *ids.entry(state.to_string()).or_insert_with(|| {
            out.palette.push(state.to_string());
            (out.palette.len() - 1) as u16
        });
        let lo = [0, 1, 2].map(|i| op.from[i].min(op.to[i]));
        let hi = [0, 1, 2].map(|i| op.from[i].max(op.to[i]));
        let be = container(state).filter(|_| !op.items.is_empty() || !op.loot.is_empty());
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                for x in lo[0]..=hi[0] {
                    if x >= size[0] || y >= size[1] || z >= size[2] {
                        outside += 1;
                        continue;
                    }
                    let i = out.idx(x as usize, y as usize, z as usize);
                    out.blocks[i] = pi;
                    touched.insert([x, y, z]);
                    match be {
                        Some((id, _)) => nbt.insert([x, y, z], container_nbt(id, op, item_dv)),
                        None => nbt.remove(&[x, y, z]),
                    };
                }
            }
        }
    }
    // прежние блок-сущности на изменённых местах — прочь (камень на месте сундука не должен нести его предметы)
    out.block_nbt.retain(|(p, _)| !touched.contains(p));
    let mut fresh: Vec<_> = nbt.into_iter().collect();
    fresh.sort_by_key(|(p, _)| *p);
    out.block_nbt.extend(fresh);
    let mut warnings = Vec::new();
    if !unknown.is_empty() {
        let list = unknown.iter().take(6).cloned().collect::<Vec<_>>().join(", ");
        warnings.push(format!("Правки: блоков {list} нет в игре и модах сборки — эти правки пропущены."));
    }
    if outside > 0 {
        warnings.push(format!("Правки: {outside} блок(ов) вне постройки — пропущены."));
    }
    (Cow::Owned(out), warnings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::world::nbt;

    fn op(at: [i32; 3], state: &str) -> EditOp {
        EditOp { from: at, to: at, state: state.into(), ..Default::default() }
    }
    fn clean(t: &str, n: usize) -> String {
        t.chars().take(n).collect()
    }

    #[test]
    fn layer_sets_removes_fills_and_fills_chests() {
        let mut st = Structure::empty(6, 4, 6).unwrap();
        st.palette.push("minecraft:stone".into());
        st.palette.push("minecraft:chest[facing=north]".into());
        for b in st.blocks.iter_mut().take(36) {
            *b = 1; // нижний слой — камень
        }
        let i = st.idx(5, 1, 5);
        st.blocks[i] = 2;
        st.block_nbt.push(([5, 1, 5], c(vec![("id", s("minecraft:chest"))])));
        st.data_version = 3955;
        let chest = EditOp { items: vec![SlotItem { slot: 0, id: "minecraft:bread".into(), count: 8 }, SlotItem { slot: 13, id: "minecraft:iron_ingot".into(), count: 3 }], ..op([1, 1, 1], "minecraft:chest[facing=south,type=single,waterlogged=false]") };
        let groups = vec![
            EditGroup { key: String::new(), label: "Лестница".into(), on: true, ops: (1..4).map(|y| op([0, y, 0], "minecraft:ladder[facing=north,waterlogged=false]")).collect() },
            EditGroup { key: String::new(), label: "Убрать".into(), on: true, ops: vec![op([3, 0, 3], "")] },
            EditGroup { key: String::new(), label: "Пол".into(), on: true, ops: vec![EditOp { from: [2, 2, 2], to: [4, 2, 3], state: "minecraft:oak_planks".into(), ..Default::default() }] },
            EditGroup { key: String::new(), label: "Сундук".into(), on: true, ops: vec![chest] },
            EditGroup { key: String::new(), label: "Сундук → камень".into(), on: true, ops: vec![op([5, 1, 5], "minecraft:stone")] },
            EditGroup { key: String::new(), label: "Выключено".into(), on: false, ops: vec![op([5, 3, 5], "minecraft:gold_block")] },
        ];
        let (out, w) = apply(&st, &groups, true, 3465, None);
        assert!(w.is_empty(), "{w:?}");
        let at = |x, y, z| out.palette[out.blocks[out.idx(x, y, z)] as usize].clone();
        assert_eq!(at(0, 3, 0), "minecraft:ladder[facing=north,waterlogged=false]");
        assert_eq!(at(3, 0, 3), REMOVED, "убранный — воздух, который ставится и без расчистки");
        assert_eq!((at(2, 2, 2), at(4, 2, 3)), ("minecraft:oak_planks".to_string(), "minecraft:oak_planks".to_string()));
        assert_eq!(at(5, 1, 5), "minecraft:stone");
        assert_eq!(out.blocks[out.idx(5, 3, 5)], 0, "выключенная правка не ставится");
        assert_eq!(st.blocks[st.idx(3, 0, 3)], 1, "исходник не тронут");
        // NBT: старый сундук на месте камня убран, новый — с предметами в формате 1.20.1 (Count — байт)
        assert!(!out.block_nbt.iter().any(|(p, _)| *p == [5, 1, 5]));
        let (_, t) = out.block_nbt.iter().find(|(p, _)| *p == [1, 1, 1]).unwrap();
        let bytes = nbt::write_gzip(b"", t);
        let (_, back) = nbt::read_gzip(&bytes).unwrap();
        assert_eq!(back.get("id").and_then(Tag::text).as_deref(), Some("minecraft:chest"));
        let items = formats::list(back.get("Items"));
        assert_eq!(items.len(), 2);
        assert_eq!(items[1].get("id").and_then(Tag::text).as_deref(), Some("minecraft:iron_ingot"));
        assert!(matches!(items[1].get("Count"), Some(Tag::Byte(3))) && matches!(items[1].get("Slot"), Some(Tag::Byte(13))));
        // 1.21: count — int
        let (new, _) = apply(&st, &groups, true, 3955, None);
        let (_, t) = new.block_nbt.iter().find(|(p, _)| *p == [1, 1, 1]).unwrap();
        assert!(matches!(formats::list(t.get("Items"))[0].get("count"), Some(Tag::Int(8))));
        // слой выключен целиком — постройка та же
        assert!(matches!(apply(&st, &groups, false, 3465, None).0, Cow::Borrowed(_)));
    }

    #[test]
    fn unknown_and_outside_blocks_are_skipped_with_warning() {
        let st = Structure::empty(4, 4, 4).unwrap();
        let known: BTreeSet<String> = ["minecraft:stone".to_string()].into();
        let groups = vec![EditGroup { key: String::new(), label: "x".into(), on: true, ops: vec![op([0, 0, 0], "minecraft:stone"), op([1, 0, 0], "somemod:ghost"), op([9, 0, 0], "minecraft:stone")] }];
        let (out, w) = apply(&st, &groups, true, 3465, Some(&known));
        assert_eq!(out.palette[out.blocks[0] as usize], "minecraft:stone");
        assert_eq!(out.blocks[1], 0);
        assert!(w[0].contains("somemod:ghost") && w[1].contains("1 блок"), "{w:?}");
    }

    #[test]
    fn validation_rejects_commands_and_bad_chests() {
        let ok = || vec![EditGroup { key: String::new(), label: "Сундук".into(), on: true, ops: vec![EditOp { items: vec![SlotItem { slot: 0, id: "bread".into(), count: 8 }], ..op([1, 1, 1], "minecraft:chest[facing=north]") }] }];
        let mut g = ok();
        validate(&mut g, clean).unwrap();
        assert_eq!(g[0].ops[0].items[0].id, "minecraft:bread");
        let bad = |f: &dyn Fn(&mut Vec<EditGroup>)| {
            let mut g = ok();
            f(&mut g);
            validate(&mut g, clean).is_err()
        };
        assert!(bad(&|g| g[0].ops[0].state = "minecraft:command_block".into()));
        // ключи групп (Студия вдвоём): без повторов и без чужих символов
        assert!(bad(&|g| {
            g[0].key = "g1".into();
            let mut d = g[0].clone();
            d.ops[0].from = [2, 1, 1];
            d.ops[0].to = [2, 1, 1];
            g.push(d);
        }));
        assert!(bad(&|g| g[0].key = "../x".into()));
        assert!(bad(&|g| g[0].ops[0].state = "minecraft:stone{Command:\"op @a\"}".into()));
        assert!(bad(&|g| g[0].ops[0].items[0].id = "minecraft:command_block_minecart".into()));
        assert!(bad(&|g| g[0].ops[0].items[0].id = "minecraft:stone{display:{}}".into()));
        assert!(bad(&|g| g[0].ops[0].items[0].slot = 27));
        assert!(bad(&|g| g[0].ops[0].items[0].count = 0));
        assert!(bad(&|g| g[0].ops[0].state = "minecraft:stone".into()), "предметы — только у контейнера");
        assert!(bad(&|g| g[0].ops[0].loot = "chests/simple_dungeon".into()), "и предметы, и добыча сразу");
        assert!(bad(&|g| {
            g[0].ops[0].items.clear();
            g[0].ops[0].loot = "../../evil".into();
        }));
        assert!(bad(&|g| g[0].ops[0].to = [100, 100, 100]), "заливка больше 64³");
        assert!(bad(&|g| g[0].ops[0].from = [-1, 0, 0]));
        let mut furnace = ok();
        furnace[0].ops[0].state = "minecraft:furnace[facing=east,lit=false]".into();
        furnace[0].ops[0].items[0].slot = 2;
        assert!(validate(&mut furnace, clean).is_ok());
        furnace[0].ops[0].items[0].slot = 3;
        assert!(validate(&mut furnace, clean).is_err(), "у печи 3 ячейки");
    }
}
