//! Проверка постройки из любого источника (файл игрока, Музей, ИИ-строитель) перед тем, как она попадёт в мир:
//! никаких командных блоков и команд в данных. Всё — белым списком, неизвестное выбрасывается:
//! • блоки: командные, блок структуры, jigsaw, пустота структуры → воздух (`edits::banned`);
//! • данные блоков: контейнер — только предметы (id, число, слот) и таблица добычи; табличка — только простой текст
//!   (без clickEvent и прочих событий); кафедра — книга с простым текстом; остальное — без данных (игра даст свои);
//! • сущности: только картина, рамка и стойка для брони, без имён, тегов, пассажиров, предметы — как у контейнера;
//! • таблицы добычи из датапака ИИ-строителя (docs: services/ai-builder/V2-FORMAT.md §4) — пересобираются из
//!   проверенных полей: предметы ванили не из запретного списка, функции set_count / set_damage / enchant_randomly.
use super::edits;
use super::formats::{self, c, s, Structure};
use crate::link::world::nbt::Tag;
use serde_json::{json, Map, Value};

/// Что убрано из постройки — для предупреждения автору.
#[derive(Debug, Default, PartialEq)]
pub struct Cleaned {
    /// блоков запрещённых видов (стали воздухом)
    pub blocks: usize,
    /// данных блоков, где что-то вырезано (команды, имена, теги предметов) или выброшено целиком
    pub data: usize,
    /// сущностей не из белого списка
    pub entities: usize,
    /// таблиц добычи, ссылок на них или предметов в них, не прошедших проверку
    pub loot: usize,
}

impl Cleaned {
    pub fn warning(&self) -> Option<String> {
        let mut what = Vec::new();
        if self.blocks > 0 {
            what.push(format!("запрещённых блоков (командные, блоки структур): {}", self.blocks));
        }
        if self.data > 0 {
            what.push(format!("данных блоков с командами, именами или особыми предметами: {}", self.data));
        }
        if self.entities > 0 {
            what.push(format!("сущностей: {}", self.entities));
        }
        if self.loot > 0 {
            what.push(format!("неподходящих таблиц добычи: {}", self.loot));
        }
        (!what.is_empty()).then(|| format!("Из постройки убрано — {}. Остальное на месте.", what.join(", ")))
    }
}

const AIR: &str = "minecraft:air";
const MAX_LINE: usize = 80;
const MAX_PAGE: usize = 512;
const MAX_PAGES: usize = 16;

fn id_of(t: &Tag) -> String {
    t.get("id").and_then(Tag::text).unwrap_or_default()
}
fn path_of(id: &str) -> &str {
    id.split_once(':').map(|p| p.1).unwrap_or(id)
}
fn keep(t: &Tag, keys: &[&str]) -> Vec<(Vec<u8>, Tag)> {
    match t {
        Tag::Compound(e) => e.iter().filter(|(k, _)| keys.iter().any(|x| x.as_bytes() == k.as_slice())).cloned().collect(),
        _ => Vec::new(),
    }
}
fn compound(e: Vec<(Vec<u8>, Tag)>) -> Tag {
    Tag::Compound(e)
}
fn entry(k: &str, v: Tag) -> (Vec<u8>, Tag) {
    (k.as_bytes().to_vec(), v)
}

/// Ресурс `ns:path` (таблица добычи, мотив картины): латиница, цифры, `_-./`.
pub fn valid_resource(id: &str) -> bool {
    super::valid_item(id) && !id.contains("..")
}

/// Предмет: только id (существующий вид, не запрещённый), число и слот. Теги и компоненты (книги, имена, зачарования,
/// «команды в предметах») — выбрасываются.
fn clean_item(t: &Tag, slot: bool) -> Option<Tag> {
    let id = id_of(t);
    if !super::valid_item(&id) || edits::banned(&id) {
        return None;
    }
    let mut e = vec![entry("id", s(&id))];
    match (t.get("Count"), t.get("count")) {
        (Some(Tag::Byte(n)), _) if (1..=64).contains(n) => e.push(entry("Count", Tag::Byte(*n))),
        (_, Some(Tag::Int(n))) if (1..=99).contains(n) => e.push(entry("count", Tag::Int(*n))),
        (None, None) => {}
        _ => return None,
    }
    if slot {
        match t.get("Slot") {
            Some(Tag::Byte(n)) if *n >= 0 => e.push(entry("Slot", Tag::Byte(*n))),
            _ => return None,
        }
    }
    Some(compound(e))
}

fn clean_items(t: Option<&Tag>, slot: bool, changed: &mut bool) -> Option<Tag> {
    let Some(Tag::List(_, items)) = t else { return None };
    let out: Vec<Tag> = items
        .iter()
        .filter_map(|it| {
            let c = if let Tag::Compound(e) = it {
                if e.is_empty() {
                    return Some(Tag::Compound(Vec::new())); // пустой слот брони/руки
                }
                clean_item(it, slot)
            } else {
                None
            };
            if c.as_ref() != Some(it) {
                *changed = true;
            }
            c
        })
        .collect();
    Some(Tag::List(10, out))
}

/// Строка таблички или страница книги → простой текст. JSON-строка, объект `{"text": …}` с оформлением — текст;
/// события (clickEvent, hoverEvent), селекторы, переводы, вложенные части — пустая строка.
pub fn plain_text(raw: &str, max: usize, newlines: bool) -> String {
    const STYLE: &[&str] = &["text", "color", "bold", "italic", "underlined", "strikethrough", "obfuscated", "type"];
    let t = raw.trim();
    let text = match serde_json::from_str::<Value>(t) {
        Ok(Value::String(v)) => v,
        Ok(Value::Object(o)) if o.keys().all(|k| STYLE.contains(&k.as_str())) => o.get("text").and_then(Value::as_str).unwrap_or_default().to_string(),
        Ok(_) => String::new(),
        // не JSON: обычный текст, если он не похож на компонент (SNBT с событиями)
        Err(_) if !t.starts_with(['{', '[']) => t.to_string(),
        Err(_) => String::new(),
    };
    text.chars().filter(|ch| !ch.is_control() || (newlines && *ch == '\n')).take(max).collect()
}

fn line_tag(t: &Tag) -> Tag {
    s(&serde_json::to_string(&plain_text(&t.text().unwrap_or_default(), MAX_LINE, false)).unwrap_or_else(|_| "\"\"".into()))
}

fn clean_sign(t: &Tag) -> Tag {
    let mut e = keep(t, &["id", "is_waxed", "Color", "GlowingText"]);
    for side in ["front_text", "back_text"] {
        if let Some(st @ Tag::Compound(_)) = t.get(side) {
            let mut se = keep(st, &["color", "has_glowing_text"]);
            let lines: Vec<Tag> = formats::list(st.get("messages")).iter().take(4).map(line_tag).collect();
            se.push(entry("messages", Tag::List(8, lines)));
            e.push(entry(side, compound(se)));
        }
    }
    for k in ["Text1", "Text2", "Text3", "Text4"] {
        if let Some(l) = t.get(k) {
            e.push(entry(k, line_tag(l)));
        }
    }
    compound(e)
}

/// Книга на кафедре → книга с пером из простого текста (до 16 страниц по 512 знаков), в формате своей версии.
fn clean_book(b: &Tag) -> Option<Tag> {
    let id = id_of(b);
    if id != "minecraft:writable_book" && id != "minecraft:written_book" {
        return None;
    }
    let written = id == "minecraft:written_book";
    let page = |p: &Tag| -> String {
        let raw = p.text().or_else(|| p.get("raw").and_then(Tag::text)).unwrap_or_default();
        if written {
            plain_text(&raw, MAX_PAGE, true)
        } else {
            raw.chars().filter(|ch| !ch.is_control() || *ch == '\n').take(MAX_PAGE).collect()
        }
    };
    if let Some(comp) = b.get("components") {
        let content = comp.get("minecraft:writable_book_content").or_else(|| comp.get("minecraft:written_book_content"));
        let pages: Vec<Tag> = formats::list(content.and_then(|c| c.get("pages"))).iter().take(MAX_PAGES).map(|p| c(vec![("raw", s(&page(p)))])).collect();
        Some(c(vec![
            ("id", s("minecraft:writable_book")),
            ("count", Tag::Int(1)),
            ("components", c(vec![("minecraft:writable_book_content", c(vec![("pages", Tag::List(10, pages))]))])),
        ]))
    } else {
        let pages: Vec<Tag> = formats::list(b.get("tag").and_then(|t| t.get("pages"))).iter().take(MAX_PAGES).map(|p| s(&page(p))).collect();
        Some(c(vec![("id", s("minecraft:writable_book")), ("Count", Tag::Byte(1)), ("tag", c(vec![("pages", Tag::List(8, pages))]))]))
    }
}

fn is_container(path: &str) -> bool {
    path.ends_with("chest") || path.ends_with("barrel") || path.ends_with("shulker_box") || matches!(path, "hopper" | "dispenser" | "dropper" | "furnace" | "smoker" | "blast_furnace" | "brewing_stand" | "chiseled_bookshelf")
}

/// Данные блока по виду блока на этом месте. None — выбросить (блок стал воздухом). bool — что-то вырезано.
fn clean_block_nbt(state: &str, t: &Tag, loot_ok: &dyn Fn(&str) -> bool) -> (Option<Tag>, bool, bool) {
    let name = formats::split_state(state).0;
    let path = path_of(name);
    let mut loot_bad = false;
    let out = if is_container(path) {
        let mut e = keep(t, &["id"]);
        let mut changed = false;
        if let Some(items) = clean_items(t.get("Items"), true, &mut changed) {
            e.push(entry("Items", items));
        }
        match t.get("LootTable").and_then(Tag::text) {
            Some(l) if valid_resource(&l) && loot_ok(&l) => {
                e.push(entry("LootTable", s(&l)));
                if let Some(seed @ Tag::Long(_)) = t.get("LootTableSeed") {
                    e.push(entry("LootTableSeed", seed.clone()));
                }
            }
            Some(_) => loot_bad = true,
            None => {}
        }
        compound(e)
    } else if path.ends_with("sign") {
        clean_sign(t)
    } else if path == "lectern" {
        let mut e = keep(t, &["id"]);
        if let Some(book) = t.get("Book").and_then(clean_book) {
            e.push(entry("Book", book));
            if let Some(p @ Tag::Int(n)) = t.get("Page") {
                if (0..MAX_PAGES as i32).contains(n) {
                    e.push(entry("Page", p.clone()));
                }
            }
        }
        compound(e)
    } else {
        compound(keep(t, &["id"]))
    };
    let changed = &out != t;
    (Some(out), changed, loot_bad)
}

fn clean_entity(t: &Tag) -> Option<Tag> {
    let id = id_of(t);
    let allowed = matches!(id.as_str(), "minecraft:painting" | "minecraft:item_frame" | "minecraft:glow_item_frame" | "minecraft:armor_stand");
    if !allowed {
        return None;
    }
    const DROP: &[&str] = &["CustomName", "CustomNameVisible", "Tags", "Passengers", "Command", "Item", "ArmorItems", "HandItems", "equipment", "Brain", "leash", "Leash", "data", "Offers", "active_effects", "ActiveEffects", "attributes", "Attributes", "DeathLootTable"];
    let Tag::Compound(e) = t else { return None };
    let mut out: Vec<(Vec<u8>, Tag)> = e
        .iter()
        .filter(|(k, v)| !DROP.iter().any(|d| d.as_bytes() == k.as_slice()) && !matches!(v, Tag::Compound(_) | Tag::List(10, _)) || k.as_slice() == b"Pose")
        .filter(|(_, v)| match v {
            Tag::String(_) => v.text().is_some_and(|x| valid_resource(&x) || x.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_')),
            _ => true,
        })
        .cloned()
        .collect();
    let mut changed = false;
    if let Some(it) = t.get("Item").and_then(|i| clean_item(i, false)) {
        out.push(entry("Item", it));
    }
    for k in ["ArmorItems", "HandItems"] {
        if let Some(l) = clean_items(t.get(k), false, &mut changed) {
            out.push(entry(k, l));
        }
    }
    Some(compound(out))
}

/// Проверить постройку на месте. Блоки запрещённых видов → воздух, данные и сущности — белым списком.
pub fn sanitize(st: &mut Structure) -> Cleaned {
    let mut out = Cleaned::default();
    // таблицы добычи из датапака — сначала они: на них ссылаются сундуки
    let mut kept = Vec::new();
    for (name, text) in std::mem::take(&mut st.loot) {
        match (valid_resource(&name)).then(|| valid_loot(&text)).flatten() {
            Some(t) => kept.push((name, t)),
            None => out.loot += 1,
        }
    }
    st.loot = kept;
    let air = match st.palette.iter().position(|p| p == AIR) {
        Some(i) => i as u16,
        None => {
            st.palette.push(AIR.into());
            (st.palette.len() - 1) as u16
        }
    };
    let bad: Vec<bool> = st.palette.iter().enumerate().map(|(i, p)| i != 0 && edits::banned(formats::split_state(p).0)).collect();
    if bad.iter().any(|b| *b) {
        for b in st.blocks.iter_mut() {
            if bad[*b as usize] {
                *b = air;
                out.blocks += 1;
            }
        }
    }
    // своя таблица (vorda:…) — только если она есть в датапаке; ванильные и модов — по имени
    let ours: std::collections::HashSet<String> = st.loot.iter().map(|(n, _)| n.clone()).collect();
    let loot_ok = |l: &str| !l.starts_with("vorda:") || ours.contains(l);
    let (sx, sy, sz) = (st.sx as i32, st.sy as i32, st.sz as i32);
    let old = std::mem::take(&mut st.block_nbt);
    for (p, t) in old {
        let inside = p.iter().all(|v| *v >= 0) && p[0] < sx && p[1] < sy && p[2] < sz;
        let v = if inside { st.blocks[st.idx(p[0] as usize, p[1] as usize, p[2] as usize)] } else { 0 };
        if v == 0 || v == air {
            out.data += 1;
            continue;
        }
        let (tag, changed, loot_bad) = clean_block_nbt(&st.palette[v as usize], &t, &loot_ok);
        out.data += changed as usize;
        out.loot += loot_bad as usize;
        if let Some(tag) = tag {
            st.block_nbt.push((p, tag));
        }
    }
    let old = std::mem::take(&mut st.entities);
    for (p, t) in old {
        match clean_entity(&t) {
            Some(e) => st.entities.push((p, e)),
            None => out.entities += 1,
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Таблицы добычи (V2-FORMAT §4)

/// Запрещённые в добыче предметы — сверх `edits::banned`.
fn loot_banned(id: &str) -> bool {
    let p = path_of(id);
    edits::banned(id)
        || p.starts_with("diamond")
        || p.starts_with("netherite")
        || p.ends_with("_spawn_egg")
        || matches!(p, "elytra" | "totem_of_undying" | "enchanted_golden_apple" | "written_book" | "nether_star" | "dragon_egg" | "beacon")
}

fn range(v: &Value, lo: f64, hi: f64) -> Option<Value> {
    let ok = |x: &Value| x.as_f64().filter(|n| (lo..=hi).contains(n)).map(|_| x.clone());
    match v {
        Value::Number(_) => ok(v),
        Value::Object(o) => {
            let (a, b) = (ok(o.get("min")?)?, ok(o.get("max")?)?);
            (a.as_f64()? <= b.as_f64()?).then(|| json!({ "min": a, "max": b }))
        }
        _ => None,
    }
}

/// Таблица добычи → пересобранный из проверенных полей JSON (None — не подходит целиком).
pub fn valid_loot(text: &str) -> Option<String> {
    if text.len() > 8 * 1024 {
        return None;
    }
    let v: Value = serde_json::from_str(text).ok()?;
    if v.get("type").is_some_and(|t| t != "minecraft:chest") {
        return None;
    }
    let pools = v.get("pools")?.as_array()?;
    if pools.is_empty() || pools.len() > 4 {
        return None;
    }
    let mut out_pools = Vec::new();
    for pool in pools {
        let rolls = range(pool.get("rolls")?, 0.0, 8.0)?;
        let entries = pool.get("entries")?.as_array()?;
        if entries.is_empty() || entries.len() > 16 {
            return None;
        }
        let mut out_entries = Vec::new();
        for e in entries {
            let mut o = Map::new();
            match e.get("type")?.as_str()? {
                "minecraft:empty" => {
                    o.insert("type".into(), json!("minecraft:empty"));
                }
                "minecraft:item" => {
                    let name = e.get("name")?.as_str()?;
                    if !super::valid_item(name) || !name.starts_with("minecraft:") || loot_banned(name) {
                        return None;
                    }
                    o.insert("type".into(), json!("minecraft:item"));
                    o.insert("name".into(), json!(name));
                    let mut fns = Vec::new();
                    for f in e.get("functions").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default().iter().take(4) {
                        fns.push(match f.get("function")?.as_str()? {
                            "minecraft:set_count" => json!({ "function": "minecraft:set_count", "count": range(f.get("count")?, 1.0, 16.0)? }),
                            "minecraft:set_damage" => json!({ "function": "minecraft:set_damage", "damage": range(f.get("damage")?, 0.0, 1.0)? }),
                            "minecraft:enchant_randomly" => json!({ "function": "minecraft:enchant_randomly" }),
                            _ => return None,
                        });
                    }
                    if !fns.is_empty() {
                        o.insert("functions".into(), Value::Array(fns));
                    }
                }
                _ => return None,
            }
            if let Some(w) = e.get("weight") {
                o.insert("weight".into(), range(w, 1.0, 100.0).filter(Value::is_number)?);
            }
            out_entries.push(Value::Object(o));
        }
        out_pools.push(json!({ "rolls": rolls, "entries": out_entries }));
    }
    serde_json::to_string(&json!({ "type": "minecraft:chest", "pools": out_pools })).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st_with(states: &[&str]) -> Structure {
        let mut st = Structure::empty(states.len(), 1, 1).unwrap();
        for (i, p) in states.iter().enumerate() {
            st.palette.push(p.to_string());
            st.blocks[i] = (i + 1) as u16;
        }
        st
    }

    #[test]
    fn command_blocks_become_air_and_their_data_goes() {
        let mut st = st_with(&["minecraft:command_block[conditional=false,facing=up]", "minecraft:stone"]);
        st.block_nbt.push(([0, 0, 0], c(vec![("id", s("minecraft:command_block")), ("Command", s("op @a"))])));
        let r = sanitize(&mut st);
        assert_eq!(r.blocks, 1);
        assert_eq!(st.palette[st.blocks[0] as usize], "minecraft:air");
        assert!(st.block_nbt.is_empty());
        assert!(r.warning().unwrap().contains("запрещённых блоков"));
    }

    #[test]
    fn chest_keeps_plain_items_and_loot_only() {
        let mut st = st_with(&["minecraft:chest[facing=north,type=single,waterlogged=false]", "minecraft:barrel[facing=up,open=false]"]);
        let book = c(vec![("id", s("minecraft:written_book")), ("Count", Tag::Byte(1)), ("Slot", Tag::Byte(1)), ("tag", c(vec![("pages", Tag::List(8, vec![s(r#"{"text":"x","clickEvent":{"action":"run_command","value":"/op @p"}}"#)]))]))]);
        let bread = c(vec![("id", s("minecraft:bread")), ("Count", Tag::Byte(8)), ("Slot", Tag::Byte(0))]);
        let cart = c(vec![("id", s("minecraft:command_block_minecart")), ("Count", Tag::Byte(1)), ("Slot", Tag::Byte(2))]);
        st.block_nbt.push(([0, 0, 0], c(vec![("id", s("minecraft:chest")), ("CustomName", s("{\"text\":\"x\"}")), ("Items", Tag::List(10, vec![bread.clone(), book, cart]))])));
        st.block_nbt.push(([1, 0, 0], c(vec![("id", s("minecraft:barrel")), ("LootTable", s("vorda:mill/kitchen"))])));
        st.loot.push(("vorda:mill/kitchen".into(), r#"{"type":"minecraft:chest","pools":[{"rolls":{"min":2,"max":4},"entries":[{"type":"minecraft:item","name":"minecraft:bread","weight":5,"functions":[{"function":"minecraft:set_count","count":{"min":1,"max":4}}]}]}]}"#.into()));
        let r = sanitize(&mut st);
        let chest = &st.block_nbt[0].1;
        let items = formats::list(chest.get("Items"));
        // книга без тега — просто книга; вагонетка с командным блоком — выброшена
        assert_eq!(items.len(), 2);
        assert_eq!(items[0], bread);
        assert_eq!(items[1].get("tag"), None);
        assert_eq!(chest.get("CustomName"), None);
        assert_eq!(st.block_nbt[1].1.get("LootTable").and_then(Tag::text).as_deref(), Some("vorda:mill/kitchen"));
        assert_eq!(r.data, 1);
        assert_eq!(r.loot, 0);
        assert_eq!(st.loot.len(), 1);
    }

    #[test]
    fn missing_or_bad_loot_is_dropped() {
        let mut st = st_with(&["minecraft:chest[facing=north,type=single,waterlogged=false]"]);
        st.block_nbt.push(([0, 0, 0], c(vec![("id", s("minecraft:chest")), ("LootTable", s("vorda:mill/none"))])));
        st.loot.push(("vorda:mill/rich".into(), r#"{"pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:diamond"}]}]}"#.into()));
        let r = sanitize(&mut st);
        assert_eq!(r.loot, 2, "алмазы в таблице и ссылка на несуществующую");
        assert!(st.loot.is_empty());
        assert_eq!(st.block_nbt[0].1.get("LootTable"), None);
        // ванильная таблица — по имени
        let mut st = st_with(&["minecraft:chest[facing=north,type=single,waterlogged=false]"]);
        st.block_nbt.push(([0, 0, 0], c(vec![("id", s("minecraft:chest")), ("LootTable", s("minecraft:chests/village/village_plains_house"))])));
        assert_eq!(sanitize(&mut st).loot, 0);
    }

    #[test]
    fn loot_is_rebuilt_from_checked_fields() {
        let t = valid_loot(r#"{"type":"minecraft:chest","pools":[{"rolls":2,"entries":[{"type":"minecraft:item","name":"minecraft:iron_ingot","weight":3,"extra":"x","functions":[{"function":"minecraft:set_count","count":{"min":1,"max":3}},{"function":"minecraft:set_damage","damage":0.5}]},{"type":"minecraft:empty","weight":1}]}]}"#).unwrap();
        assert!(!t.contains("extra"));
        assert!(t.contains("minecraft:set_damage"));
        for bad in [
            r#"{"pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:iron_ingot","functions":[{"function":"minecraft:set_nbt","tag":"{}"}]}]}]}"#,
            r#"{"pools":[{"rolls":1,"entries":[{"type":"minecraft:loot_table","name":"minecraft:chests/end_city_treasure"}]}]}"#,
            r#"{"pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"create:brass_ingot"}]}]}"#,
            r#"{"pools":[{"rolls":99,"entries":[{"type":"minecraft:item","name":"minecraft:bread"}]}]}"#,
            r#"{"type":"minecraft:entity","pools":[]}"#,
        ] {
            assert_eq!(valid_loot(bad), None, "{bad}");
        }
    }

    #[test]
    fn signs_and_books_keep_plain_text_only() {
        assert_eq!(plain_text(r#""Склад""#, 80, false), "Склад");
        assert_eq!(plain_text(r#"{"text":"Мельница","color":"gold"}"#, 80, false), "Мельница");
        assert_eq!(plain_text(r#"{"text":"x","clickEvent":{"action":"run_command","value":"/op @p"}}"#, 80, false), "");
        assert_eq!(plain_text(r#"{"selector":"@a"}"#, 80, false), "");
        assert_eq!(plain_text(r#"[{"text":"a"}]"#, 80, false), "");
        let mut st = st_with(&["minecraft:oak_sign[rotation=0,waterlogged=false]", "minecraft:lectern[facing=north,has_book=true,powered=false]"]);
        let msgs = Tag::List(8, vec![s(r#""Склад""#), s(r#"{"text":"x","clickEvent":{"action":"run_command","value":"/op @p"}}"#), s(r#""""#), s(r#""""#)]);
        st.block_nbt.push(([0, 0, 0], c(vec![("id", s("minecraft:sign")), ("front_text", c(vec![("messages", msgs), ("color", s("black"))]))])));
        let book = c(vec![("id", s("minecraft:writable_book")), ("count", Tag::Int(1)), ("components", c(vec![("minecraft:writable_book_content", c(vec![("pages", Tag::List(10, vec![c(vec![("raw", s("Мука — в амбаре.\nЗерно — наверху."))])]))]))]))]);
        st.block_nbt.push(([1, 0, 0], c(vec![("id", s("minecraft:lectern")), ("Book", book.clone()), ("Page", Tag::Int(0))])));
        sanitize(&mut st);
        let lines = formats::list(st.block_nbt[0].1.get("front_text").and_then(|f| f.get("messages")));
        assert_eq!(lines[0].text().as_deref(), Some("\"Склад\""));
        assert_eq!(lines[1].text().as_deref(), Some("\"\""), "строка с командой — пустая");
        assert_eq!(st.block_nbt[1].1.get("Book"), Some(&book), "книга с пером из простого текста не меняется");
    }

    #[test]
    fn only_harmless_entities_stay() {
        let mut st = st_with(&["minecraft:stone"]);
        st.entities.push(([0.5, 0.5, 0.5], c(vec![("id", s("minecraft:command_block_minecart")), ("Command", s("op @a"))])));
        st.entities.push(([0.5, 0.5, 0.5], c(vec![("id", s("minecraft:villager"))])));
        let frame_item = c(vec![("id", s("minecraft:compass")), ("Count", Tag::Byte(1)), ("tag", c(vec![("display", c(vec![]))]))]);
        st.entities.push(([0.5, 0.5, 0.5], c(vec![("id", s("minecraft:item_frame")), ("Facing", Tag::Byte(2)), ("CustomName", s("{}")), ("Item", frame_item)])));
        let r = sanitize(&mut st);
        assert_eq!(r.entities, 2);
        assert_eq!(st.entities.len(), 1);
        let f = &st.entities[0].1;
        assert_eq!(f.get("Facing"), Some(&Tag::Byte(2)));
        assert_eq!(f.get("CustomName"), None);
        assert_eq!(f.get("Item").and_then(|i| i.get("tag")), None);
    }
}
