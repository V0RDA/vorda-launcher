//! Свои достижения (advancements) автора сборки: модель интерфейса → файлы датапака `vorda_studio`.
//! Только std (тестируется отдельно, как и книга квестов). Куда класть датапак — решает склейка (`studio_quests.rs`).
//!
//! Модель: `{ tabs: [ { id, title, description, icon:{id,count}, background, advs: [ { id, parent, title, description,
//! icon, frame, hidden, toast, chat, criteria: [ {type, item, count, entity, dimension} ], rewards: {xp, loot[], function} } ] } ] }`.
//! Вкладка = корневое достижение `vorda_studio:<tab>/root`; дети — `vorda_studio:<tab>/<id>`; `parent` — id в той же
//! вкладке, пусто (= корень вкладки) или полный `ns:path` чужого достижения.

use super::json::{self, obj};
use super::snbt::Node;
use std::collections::{BTreeMap, HashMap, HashSet};

pub const NS: &str = "vorda_studio";

/// Версия Minecraft для сравнения: `1.20.1` → (1,20,1), `26.1` → (26,1,0).
pub fn ver(mc: &str) -> (u32, u32, u32) {
    let mut it = mc
        .split(|c: char| c == '.' || c == '-' || c == '+')
        .map(|p| p.parse::<u32>().unwrap_or(0));
    (
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
    )
}

pub fn supported(mc: &str) -> Result<(), String> {
    if ver(mc) < (1, 16, 0) {
        return Err(format!(
            "Свои достижения Студия пишет для Minecraft 1.16 и новее, а в сборке {mc}."
        ));
    }
    Ok(())
}

/// Папка достижений в датапаке: с 1.21 — в единственном числе.
pub fn folder(mc: &str) -> &'static str {
    if ver(mc) >= (1, 21, 0) {
        "advancement"
    } else {
        "advancements"
    }
}

/// Формат датапака, если из клиента игры его узнать не вышло.
pub fn pack_format_fallback(mc: &str) -> u32 {
    let v = ver(mc);
    match v {
        _ if v >= (1, 21, 9) => 88,
        _ if v >= (1, 21, 7) => 81,
        _ if v >= (1, 21, 6) => 80,
        _ if v >= (1, 21, 5) => 71,
        _ if v >= (1, 21, 4) => 61,
        _ if v >= (1, 21, 2) => 57,
        _ if v >= (1, 21, 0) => 48,
        _ if v >= (1, 20, 5) => 41,
        _ if v >= (1, 20, 3) => 26,
        _ if v >= (1, 20, 2) => 18,
        _ if v >= (1, 20, 0) => 15,
        _ if v >= (1, 19, 4) => 12,
        _ if v >= (1, 19, 0) => 10,
        _ if v >= (1, 18, 2) => 9,
        _ if v >= (1, 18, 0) => 8,
        _ if v >= (1, 17, 0) => 7,
        _ if v >= (1, 16, 2) => 6,
        _ => 5,
    }
}

pub fn mcmeta(format: u32) -> String {
    let mut s = String::from(
        "{\n  \"pack\": {\n    \"description\": \"VORDA Studio: свои достижения сборки\",\n",
    );
    if format >= 82 {
        // с 1.21.9 формат задаётся диапазоном
        s.push_str(&format!(
            "    \"min_format\": {format},\n    \"max_format\": {format},\n"
        ));
    }
    s.push_str(&format!("    \"pack_format\": {format}\n  }}\n}}\n"));
    s
}

fn valid_part(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 48
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// `ns:path` (path может содержать `/`), как у ресурсов игры.
pub fn valid_res(s: &str) -> bool {
    let Some((ns, path)) = s.split_once(':') else {
        return false;
    };
    !ns.is_empty()
        && ns
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-.".contains(&b))
        && !path.is_empty()
        && path.split('/').all(|p| {
            !p.is_empty()
                && p != ".."
                && p.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-.".contains(&b))
        })
}

fn item_res(s: &str) -> bool {
    valid_res(s.strip_prefix('#').unwrap_or(s))
}

/// Иконка: до 1.20.5 — `{item}`, после — `{id, count}`.
fn icon(mc: &str, n: Option<&Node>) -> Node {
    // своя картинка — предмет FTB Quests `custom_icon` с NBT (есть только с FTB Quests, до 1.20.4)
    if let Some(t) = n.and_then(|n| n.str_at("texture")).filter(|t| super::icons::files_of(t).is_some()) {
        if ver(mc) < (1, 20, 5) {
            return obj().s("item", "ftbquests:custom_icon").s("nbt", &format!("{{Icon:\"{t}\"}}")).done();
        }
    }
    let id = n
        .and_then(|n| n.str_at("id"))
        .filter(|i| valid_res(i))
        .unwrap_or("minecraft:book");
    if ver(mc) >= (1, 20, 5) {
        obj().s("id", id).done()
    } else {
        obj().s("item", id).done()
    }
}

fn text(s: &str) -> Node {
    obj().s("text", s).done()
}

/// Фон вкладки: до 1.21.5 — путь к png, после — id текстуры без `textures/` и `.png`.
fn background(mc: &str, raw: &str) -> String {
    let raw = raw.trim();
    let base = if raw.is_empty() {
        "minecraft:block/stone"
    } else {
        raw
    };
    let (ns, path) = base.split_once(':').unwrap_or(("minecraft", base));
    let path = path
        .trim_start_matches("textures/")
        .trim_end_matches(".png");
    if ver(mc) >= (1, 21, 5) {
        format!("{ns}:{path}")
    } else {
        format!("{ns}:textures/{path}.png")
    }
}

/// Условие → (имя, JSON). Ошибка — понятным текстом.
fn criterion(mc: &str, c: &Node, i: usize, who: &str) -> Result<(String, Node), String> {
    let v = ver(mc);
    let kind = c.str_at("type").unwrap_or("");
    let name = format!("c{i}");
    let trig = |t: &str, cond: Option<Node>| {
        let mut o = obj().s("trigger", t);
        if let Some(cond) = cond {
            o = o.v("conditions", cond);
        }
        o.done()
    };
    Ok(match kind {
        "item" => {
            let item = c.str_at("item").unwrap_or("").trim();
            if !item_res(item) {
                return Err(format!("«{who}»: выбери предмет для условия."));
            }
            let count = c.i64_at("count").unwrap_or(1).clamp(1, 10_000);
            let mut pred = Node::compound();
            if let Some(tag) = item.strip_prefix('#') {
                if v >= (1, 20, 5) {
                    pred.set("items", Node::str(item));
                } else {
                    pred.set("tag", Node::str(tag));
                }
            } else if v >= (1, 20, 5) {
                pred.set("items", Node::str(item));
            } else if v >= (1, 17, 0) {
                pred.set("items", Node::list(vec![Node::str(item)]));
            } else {
                pred.set("item", Node::str(item));
            }
            if count > 1 {
                pred.set("count", obj().n("min", count as f64).done());
            }
            (
                name,
                trig(
                    "minecraft:inventory_changed",
                    Some(obj().v("items", Node::list(vec![pred])).done()),
                ),
            )
        }
        "kill" => {
            let e = c.str_at("entity").unwrap_or("").trim();
            if !valid_res(e) {
                return Err(format!("«{who}»: выбери, кого убить."));
            }
            (
                name,
                trig(
                    "minecraft:player_killed_entity",
                    Some(obj().v("entity", obj().s("type", e).done()).done()),
                ),
            )
        }
        "dimension" => {
            let d = c.str_at("dimension").unwrap_or("").trim();
            if !valid_res(d) {
                return Err(format!("«{who}»: выбери измерение."));
            }
            (
                name,
                trig("minecraft:changed_dimension", Some(obj().s("to", d).done())),
            )
        }
        "tick" => (name, trig("minecraft:tick", None)),
        "impossible" => (name, trig("minecraft:impossible", None)),
        other => return Err(format!("«{who}»: неизвестное условие «{other}».")),
    })
}

fn rewards(r: Option<&Node>, who: &str) -> Result<Option<Node>, String> {
    let Some(r) = r else { return Ok(None) };
    let mut o = Node::compound();
    let xp = r.i64_at("xp").unwrap_or(0);
    if xp > 0 {
        o.set("experience", json::num(xp.min(1_000_000) as f64));
    }
    let loot: Vec<String> = r
        .list_at("loot")
        .iter()
        .filter_map(|l| l.as_str())
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect();
    for l in &loot {
        if !valid_res(l) {
            return Err(format!("«{who}»: непонятная лут-таблица «{l}»."));
        }
    }
    if !loot.is_empty() {
        o.set(
            "loot",
            Node::list(loot.iter().map(|l| Node::str(l)).collect()),
        );
    }
    if let Some(f) = r
        .str_at("function")
        .map(str::trim)
        .filter(|f| !f.is_empty())
    {
        if !valid_res(f) {
            return Err(format!("«{who}»: непонятная функция «{f}»."));
        }
        o.set("function", Node::str(f));
    }
    Ok((!o.entries().is_empty()).then_some(o))
}

fn advancement(
    mc: &str,
    a: &Node,
    parent: Option<String>,
    root: bool,
    who: &str,
    tab_bg: Option<&str>,
) -> Result<Node, String> {
    let mut criteria = Node::compound();
    let mut names = Vec::new();
    for (i, c) in a.list_at("criteria").iter().enumerate() {
        let (n, j) = criterion(mc, c, i, who)?;
        criteria.set(&n, j);
        names.push(n);
    }
    if names.is_empty() {
        // у достижения обязано быть условие: корень открывается сразу, остальное — командой
        let (n, j) = criterion(
            mc,
            &obj()
                .s("type", if root { "tick" } else { "impossible" })
                .done(),
            0,
            who,
        )?;
        criteria.set(&n, j);
        names.push(n);
    }
    let any = a.str_at("mode") == Some("any");
    let requirements = if any {
        Node::list(vec![Node::list(
            names.iter().map(|n| Node::str(n)).collect(),
        )])
    } else {
        Node::list(
            names
                .iter()
                .map(|n| Node::list(vec![Node::str(n)]))
                .collect(),
        )
    };
    let frame = match a.str_at("frame").unwrap_or("task") {
        f @ ("task" | "goal" | "challenge") => f,
        _ => "task",
    };
    let title = a.str_at("title").unwrap_or("").trim();
    if title.is_empty() {
        return Err(format!("{who}: у достижения нет названия."));
    }
    let mut display = obj()
        .v("icon", icon(mc, a.get("icon")))
        .v("title", text(title))
        .v(
            "description",
            text(a.str_at("description").unwrap_or("").trim()),
        )
        .s("frame", frame)
        .b("show_toast", a.bool_at("toast").unwrap_or(!root))
        .b("announce_to_chat", a.bool_at("chat").unwrap_or(!root))
        .b("hidden", a.bool_at("hidden").unwrap_or(false))
        .done();
    if let Some(bg) = tab_bg {
        display.set("background", Node::str(&background(mc, bg)));
    }
    let mut o = Node::compound();
    if let Some(p) = parent {
        o.set("parent", Node::str(&p));
    }
    o.set("display", display);
    o.set("criteria", criteria);
    o.set("requirements", requirements);
    if let Some(r) = rewards(a.get("rewards"), title)? {
        o.set("rewards", r);
    }
    Ok(o)
}

/// Модель → файлы датапака (путь внутри датапака → текст). Ошибки — по-русски, первая найденная.
pub fn build(mc: &str, model: &Node, pack_format: u32) -> Result<BTreeMap<String, String>, String> {
    supported(mc)?;
    let dir = folder(mc);
    let mut out = BTreeMap::new();
    let mut tab_ids = HashSet::new();
    for tab in model.list_at("tabs") {
        let tid = tab.str_at("id").unwrap_or("");
        let ttitle = tab.str_at("title").unwrap_or(tid);
        if !valid_part(tid) {
            return Err(format!(
                "Вкладка «{ttitle}»: id — только латиница, цифры и _."
            ));
        }
        if !tab_ids.insert(tid.to_string()) {
            return Err(format!("Две вкладки с id «{tid}»."));
        }
        let root = advancement(
            mc,
            tab,
            None,
            true,
            &format!("Вкладка «{ttitle}»"),
            Some(tab.str_at("background").unwrap_or("")),
        )?;
        out.insert(format!("data/{NS}/{dir}/{tid}/root.json"), pretty(&root));
        let advs = tab.list_at("advs");
        let mut ids: HashMap<&str, Option<&str>> = HashMap::new();
        for a in &advs {
            let id = a.str_at("id").unwrap_or("");
            let who = a.str_at("title").unwrap_or(id);
            if !valid_part(id) || id == "root" {
                return Err(format!(
                    "«{who}»: id — только латиница, цифры и _ (и не «root»)."
                ));
            }
            if ids
                .insert(
                    id,
                    a.str_at("parent").filter(|p| !p.is_empty() && *p != "root"),
                )
                .is_some()
            {
                return Err(format!("Во вкладке «{ttitle}» два достижения с id «{id}»."));
            }
        }
        for a in &advs {
            let id = a.str_at("id").unwrap_or("");
            let who = a.str_at("title").unwrap_or(id);
            let parent = match ids[id] {
                None => format!("{NS}:{tid}/root"),
                Some(p) if p.contains(':') => {
                    if !valid_res(p) {
                        return Err(format!(
                            "«{who}»: непонятное родительское достижение «{p}»."
                        ));
                    }
                    p.to_string()
                }
                Some(p) => {
                    if !ids.contains_key(p) {
                        return Err(format!("«{who}»: родителя «{p}» во вкладке нет."));
                    }
                    // цикл родителей: игра такое дерево не покажет
                    let mut cur = Some(p);
                    let mut steps = 0;
                    while let Some(c) = cur {
                        if c == id || steps > advs.len() {
                            return Err(format!(
                                "«{who}»: достижения ссылаются друг на друга по кругу."
                            ));
                        }
                        cur = ids.get(c).copied().flatten().filter(|x| !x.contains(':'));
                        steps += 1;
                    }
                    format!("{NS}:{tid}/{p}")
                }
            };
            let j = advancement(mc, a, Some(parent), false, &format!("«{who}»"), None)?;
            out.insert(format!("data/{NS}/{dir}/{tid}/{id}.json"), pretty(&j));
        }
    }
    if !out.is_empty() {
        out.insert("pack.mcmeta".into(), mcmeta(pack_format));
    }
    Ok(out)
}

/// JSON с отступами (2 пробела) — читать автору удобнее, игре всё равно.
pub fn pretty(n: &Node) -> String {
    let mut s = String::new();
    put(n, 0, &mut s);
    s.push('\n');
    s
}

fn put(n: &Node, depth: usize, out: &mut String) {
    use super::snbt::Val;
    let pad = |d: usize, out: &mut String| out.push_str(&"  ".repeat(d));
    match &n.val {
        Val::Compound { entries, .. } if !entries.is_empty() => {
            out.push_str("{\n");
            for (i, e) in entries.iter().enumerate() {
                pad(depth + 1, out);
                out.push_str(&json::write(&Node::str(&e.key)));
                out.push_str(": ");
                put(&e.node, depth + 1, out);
                if i + 1 < entries.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            pad(depth, out);
            out.push('}');
        }
        Val::List { items, .. } if !items.is_empty() => {
            out.push_str("[\n");
            for (i, it) in items.iter().enumerate() {
                pad(depth + 1, out);
                put(&it.node, depth + 1, out);
                if i + 1 < items.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            pad(depth, out);
            out.push(']');
        }
        _ => out.push_str(&json::write(n)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> Node {
        json::parse(
            r##"{"tabs":[{"id":"iron_path","title":"Железный путь","description":"","icon":{"id":"minecraft:iron_pickaxe","count":1},"background":"minecraft:block/stone",
              "advs":[
                {"id":"iron","parent":"","title":"Железо!","description":"Переплавь руду","icon":{"id":"minecraft:iron_ingot"},"frame":"task","criteria":[{"type":"item","item":"minecraft:iron_ingot","count":8}],"rewards":{"xp":50}},
                {"id":"deep","parent":"iron","title":"Глубже некуда","icon":{"id":"minecraft:diamond"},"frame":"goal","criteria":[{"type":"item","item":"#c:gems/diamond"},{"type":"dimension","dimension":"minecraft:the_nether"}],"mode":"any"},
                {"id":"blaze","parent":"minecraft:nether/root","title":"Огонь","criteria":[{"type":"kill","entity":"minecraft:blaze"}],"rewards":{"loot":["minecraft:chests/simple_dungeon"],"function":"vorda_studio:hello"}}
              ]}]}"##,
        )
        .unwrap()
    }

    #[test]
    fn writes_1_20_format() {
        let f = build("1.20.1", &model(), 15).unwrap();
        let root = &f["data/vorda_studio/advancements/iron_path/root.json"];
        assert!(
            root.contains(r#""background": "minecraft:textures/block/stone.png""#),
            "{root}"
        );
        assert!(root.contains(r#""item": "minecraft:iron_pickaxe""#));
        assert!(root.contains(r#""trigger": "minecraft:tick""#));
        let iron = json::parse(&f["data/vorda_studio/advancements/iron_path/iron.json"]).unwrap();
        assert_eq!(iron.str_at("parent"), Some("vorda_studio:iron_path/root"));
        let items = &iron
            .get("criteria")
            .unwrap()
            .get("c0")
            .unwrap()
            .get("conditions")
            .unwrap()
            .list_at("items")[0];
        assert_eq!(
            items.list_at("items")[0].as_str(),
            Some("minecraft:iron_ingot")
        );
        assert_eq!(items.get("count").unwrap().f64_at("min"), Some(8.0));
        assert_eq!(
            iron.get("rewards").unwrap().f64_at("experience"),
            Some(50.0)
        );
        let deep = json::parse(&f["data/vorda_studio/advancements/iron_path/deep.json"]).unwrap();
        assert_eq!(deep.str_at("parent"), Some("vorda_studio:iron_path/iron"));
        let tag = &deep
            .get("criteria")
            .unwrap()
            .get("c0")
            .unwrap()
            .get("conditions")
            .unwrap()
            .list_at("items")[0];
        assert_eq!(tag.str_at("tag"), Some("c:gems/diamond"));
        // «любое из условий» — одна группа требований
        assert_eq!(deep.list_at("requirements").len(), 1);
        let blaze = json::parse(&f["data/vorda_studio/advancements/iron_path/blaze.json"]).unwrap();
        assert_eq!(blaze.str_at("parent"), Some("minecraft:nether/root"));
        assert!(f["pack.mcmeta"].contains("\"pack_format\": 15"));
    }

    #[test]
    fn writes_1_21_and_1_16_formats() {
        let f = build("1.21.1", &model(), 48).unwrap();
        let iron = json::parse(&f["data/vorda_studio/advancement/iron_path/iron.json"]).unwrap();
        let items = &iron
            .get("criteria")
            .unwrap()
            .get("c0")
            .unwrap()
            .get("conditions")
            .unwrap()
            .list_at("items")[0];
        assert_eq!(items.str_at("items"), Some("minecraft:iron_ingot"));
        assert_eq!(
            iron.get("display")
                .unwrap()
                .get("icon")
                .unwrap()
                .str_at("id"),
            Some("minecraft:iron_ingot")
        );
        let root = &f["data/vorda_studio/advancement/iron_path/root.json"];
        assert!(
            root.contains("minecraft:textures/block/stone.png"),
            "{root}"
        );
        let new = build("1.21.5", &model(), 71).unwrap();
        assert!(new["data/vorda_studio/advancement/iron_path/root.json"]
            .contains(r#""background": "minecraft:block/stone""#));
        let old = build("1.16.5", &model(), 6).unwrap();
        let iron = json::parse(&old["data/vorda_studio/advancements/iron_path/iron.json"]).unwrap();
        let items = &iron
            .get("criteria")
            .unwrap()
            .get("c0")
            .unwrap()
            .get("conditions")
            .unwrap()
            .list_at("items")[0];
        assert_eq!(items.str_at("item"), Some("minecraft:iron_ingot"));
        assert!(mcmeta(88).contains("\"min_format\": 88"));
    }

    #[test]
    fn explains_mistakes() {
        let bad = |s: &str| build("1.20.1", &json::parse(s).unwrap(), 15).err().unwrap();
        let e = bad(r#"{"tabs":[{"id":"Т","title":"x","advs":[]}]}"#);
        assert!(e.contains("латиница"), "{e}");
        let e = bad(
            r#"{"tabs":[{"id":"t","title":"x","advs":[{"id":"a","parent":"b","title":"A"},{"id":"b","parent":"a","title":"B"}]}]}"#,
        );
        assert!(e.contains("по кругу"), "{e}");
        let e = bad(
            r#"{"tabs":[{"id":"t","title":"x","advs":[{"id":"a","parent":"zzz","title":"A"}]}]}"#,
        );
        assert!(e.contains("родителя"), "{e}");
        let e = bad(
            r#"{"tabs":[{"id":"t","title":"x","advs":[{"id":"a","title":"A","criteria":[{"type":"item","item":""}]}]}]}"#,
        );
        assert!(e.contains("предмет"), "{e}");
        assert!(build("1.12.2", &model(), 3).is_err());
        // без условий: корень — сразу, остальное — командой
        let f = build(
            "1.20.1",
            &json::parse(r#"{"tabs":[{"id":"t","title":"x","advs":[{"id":"a","title":"A"}]}]}"#)
                .unwrap(),
            15,
        )
        .unwrap();
        assert!(f["data/vorda_studio/advancements/t/a.json"].contains("minecraft:impossible"));
        assert!(build("1.20.1", &json::parse(r#"{"tabs":[]}"#).unwrap(), 15)
            .unwrap()
            .is_empty());
    }
}
