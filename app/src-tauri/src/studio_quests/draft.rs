//! Черновик главы по рецептам мода: какие предметы мода из каких делаются → квесты и связи между ними.
//! Только std. Рецепты приходят из модуля «Рецепты и баланс» (с правками KubeJS сборки), здесь — граф и раскладка.
//! Результат — глава в модели интерфейса с временными id `new:…`; в книгу она попадает обычным сохранением.

use super::json::{self, obj};
use super::snbt::Node;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Default)]
pub struct Recipe {
    /// id рецепта (`farmersdelight:cabbage_from_crate`) и его тип (`farmersdelight:cutting`)
    pub id: String,
    pub kind: String,
    pub outputs: Vec<(String, u32)>,
    /// Ингредиенты: в каждом — варианты предметов (тег уже раскрыт).
    pub inputs: Vec<Vec<String>>,
    /// Сколько штук всех ингредиентов вместе.
    pub in_count: u32,
    /// Станция, без которой рецепт не сделать (котёл, разделочная доска) — тоже ступень книги.
    pub station: Option<String>,
}

/// Слова в id или типе рецепта разборки и переработки: такие рецепты — не ступень, а обратная дорога.
const BREAKDOWN: &[&str] = &["cutting", "unpack", "uncraft", "decompos", "salvag", "recycl", "disassembl", "_from_crate", "_from_bag", "_from_bale", "_from_block", "_from_storage"];

/// Рецепт разборки: по словам в id/типе или «обратный»: из одного предмета X больше штук Y, а X сам делается из Y
/// (ящик капусты → 9 капуст, тюк риса → рисовые метёлки).
fn is_breakdown(r: &Recipe, makes: &HashMap<&str, Vec<&Recipe>>) -> bool {
    let text = format!("{} {}", r.id, r.kind).to_ascii_lowercase();
    if BREAKDOWN.iter().any(|w| text.contains(w)) {
        return true;
    }
    let distinct: BTreeSet<&String> = r.inputs.iter().filter_map(|o| o.first()).collect();
    if distinct.len() != 1 {
        return false;
    }
    let x = *distinct.iter().next().unwrap();
    let out_total: u32 = r.outputs.iter().map(|o| o.1).sum();
    if out_total <= r.in_count.max(1) {
        return false;
    }
    r.outputs.iter().any(|(y, _)| {
        makes
            .get(x.as_str())
            .is_some_and(|rs| rs.iter().any(|back| back.inputs.iter().any(|opts| opts.contains(y))))
    })
}

pub struct Opts {
    /// Пространство имён мода (`create`).
    pub ns: String,
    /// Название главы.
    pub title: String,
    /// Сколько квестов не больше.
    pub size: usize,
    /// 0 — без наград, 1 — скромные, 2 — щедрые.
    pub rewards: u8,
    pub russian: bool,
}

fn ns(id: &str) -> &str {
    id.split_once(':').map(|p| p.0).unwrap_or("minecraft")
}

/// Граф: предмет мода → предметы мода, из которых он делается (по первому рецепту, где они есть).
fn graph(recipes: &[Recipe], mod_ns: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut makes: HashMap<&str, Vec<&Recipe>> = HashMap::new();
    for r in recipes {
        for (out, _) in &r.outputs {
            makes.entry(out.as_str()).or_default().push(r);
        }
    }
    let mut g: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for r in recipes.iter().filter(|r| !is_breakdown(r, &makes)) {
        for (out, _) in &r.outputs {
            if ns(out) != mod_ns {
                continue;
            }
            let mut deps: BTreeSet<String> = r
                .inputs
                .iter()
                .filter_map(|opts| opts.iter().find(|o| ns(o) == mod_ns && *o != out).cloned())
                .collect();
            // станция мода (котёл, разделочная доска) — тоже предшественник
            if let Some(st) = r.station.as_ref().filter(|s| ns(s) == mod_ns && *s != out) {
                deps.insert(st.clone());
            }
            let e = g.entry(out.clone()).or_default();
            // у предмета может быть несколько рецептов: берём самый «ранний» — с меньшим числом деталей мода
            if e.is_empty() || (!deps.is_empty() && deps.len() < e.len()) {
                *e = deps;
            }
            for d in g.get(out).cloned().unwrap_or_default() {
                g.entry(d).or_default();
            }
        }
    }
    g
}

/// Глубина каждого предмета (длиннейший путь от «сырья»); циклы рецептов (слиток ↔ блок) разрываются.
fn depths(g: &BTreeMap<String, BTreeSet<String>>) -> HashMap<String, usize> {
    fn go(
        id: &str,
        g: &BTreeMap<String, BTreeSet<String>>,
        memo: &mut HashMap<String, usize>,
        stack: &mut HashSet<String>,
    ) -> usize {
        if let Some(&d) = memo.get(id) {
            return d;
        }
        if !stack.insert(id.to_string()) {
            return 0;
        }
        let d = g
            .get(id)
            .map(|deps| {
                deps.iter()
                    .map(|x| go(x, g, memo, stack) + 1)
                    .max()
                    .unwrap_or(0)
            })
            .unwrap_or(0);
        stack.remove(id);
        memo.insert(id.to_string(), d);
        d
    }
    let mut memo = HashMap::new();
    for id in g.keys() {
        go(id, g, &mut memo, &mut HashSet::new());
    }
    memo
}

pub fn build(
    recipes: &[Recipe],
    names: &HashMap<String, String>,
    o: &Opts,
) -> Result<Node, String> {
    let mut g = graph(recipes, &o.ns);
    if g.is_empty() {
        return Err(format!("У мода «{}» в этой сборке нет рецептов с его предметами — черновик собрать не из чего.", o.ns));
    }
    let depth = depths(&g);
    // связи только «вниз» по глубине: так циклов в книге не будет
    for (id, deps) in g.iter_mut() {
        let d = depth[id];
        deps.retain(|x| depth[x] < d);
    }
    // сколько предметов мода из него делается — чем больше, тем важнее
    let mut fan: HashMap<&str, usize> = HashMap::new();
    for deps in g.values() {
        for d in deps {
            *fan.entry(d.as_str()).or_default() += 1;
        }
    }
    let mut order: Vec<&String> = g.keys().collect();
    order.sort_by_key(|id| {
        (
            std::cmp::Reverse(fan.get(id.as_str()).copied().unwrap_or(0)),
            depth[*id],
            (*id).clone(),
        )
    });
    let limit = o.size.clamp(3, 80);
    let mut chosen: BTreeSet<String> = BTreeSet::new();
    for id in order {
        if chosen.len() >= limit {
            break;
        }
        // вместе с предметом — всё, без чего его не сделать (если влезает)
        let mut need = vec![id.clone()];
        let mut i = 0;
        while i < need.len() {
            for d in &g[&need[i]] {
                if !need.contains(d) && !chosen.contains(d) {
                    need.push(d.clone());
                }
            }
            i += 1;
        }
        need.retain(|x| !chosen.contains(x));
        if chosen.len() + need.len() <= limit {
            chosen.extend(need);
        }
    }
    // лишние связи (A→C, если уже есть A→B→C) убрать — схема читается легче
    let reach = |from: &str, to: &str, skip: &str| -> bool {
        let mut st = vec![from.to_string()];
        let mut seen = HashSet::new();
        while let Some(x) = st.pop() {
            for d in &g[&x] {
                if x == from && d == skip {
                    continue;
                }
                if d == to {
                    return true;
                }
                if chosen.contains(d) && seen.insert(d.clone()) {
                    st.push(d.clone());
                }
            }
        }
        false
    };
    let mut deps: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for id in &chosen {
        let ds: Vec<String> = g[id]
            .iter()
            .filter(|d| chosen.contains(*d))
            .filter(|d| !reach(id, d, d))
            .cloned()
            .collect();
        deps.insert(id.clone(), ds);
    }
    // раскладка: колонка = глубина среди выбранных, в колонке — по порядку родителей
    let mut col: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    let mut level: HashMap<String, usize> = HashMap::new();
    let mut by_depth: Vec<&String> = chosen.iter().collect();
    by_depth.sort_by_key(|id| (depth[*id], (*id).clone()));
    for id in by_depth {
        let l = deps[id].iter().map(|d| level[d] + 1).max().unwrap_or(0);
        level.insert(id.clone(), l);
        col.entry(l).or_default().push(id.clone());
    }
    let mut pos: HashMap<String, (f64, f64)> = HashMap::new();
    for (l, ids) in col.iter_mut() {
        ids.sort_by(|a, b| {
            let ya = deps[a]
                .iter()
                .filter_map(|d| pos.get(d).map(|p| p.1))
                .fold(0.0, f64::max);
            let yb = deps[b]
                .iter()
                .filter_map(|d| pos.get(d).map(|p| p.1))
                .fold(0.0, f64::max);
            ya.partial_cmp(&yb)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.cmp(b))
        });
        let n = ids.len() as f64;
        for (i, id) in ids.iter().enumerate() {
            pos.insert(
                id.clone(),
                (*l as f64 * 2.0, (i as f64 - (n - 1.0) / 2.0) * 1.5),
            );
        }
    }
    let name = |id: &str| {
        names
            .get(id)
            .cloned()
            .unwrap_or_else(|| id.split(':').nth(1).unwrap_or(id).replace('_', " "))
    };
    let mut users: HashMap<&str, Vec<&str>> = HashMap::new();
    for (id, ds) in &deps {
        for d in ds {
            users.entry(d.as_str()).or_default().push(id.as_str());
        }
    }
    let out_count: HashMap<&str, u32> = recipes
        .iter()
        .flat_map(|r| r.outputs.iter())
        .map(|(i, c)| (i.as_str(), *c))
        .collect();
    let mut quests = Vec::new();
    let qid = |id: &str| format!("new:d:{id}");
    let mut ordered: Vec<&String> = chosen.iter().collect();
    ordered.sort_by(|a, b| {
        pos[*a]
            .0
            .partial_cmp(&pos[*b].0)
            .unwrap()
            .then(pos[*a].1.partial_cmp(&pos[*b].1).unwrap())
    });
    for (i, id) in ordered.iter().enumerate() {
        let (x, y) = pos[*id];
        let l = level[*id];
        let used: Vec<String> = users
            .get(id.as_str())
            .map(|u| u.iter().take(4).map(|x| name(x)).collect())
            .unwrap_or_default();
        let desc: Vec<String> = if used.is_empty() {
            Vec::new()
        } else if o.russian {
            vec![format!("Нужно для: {}.", used.join(", "))]
        } else {
            vec![format!("Used for: {}.", used.join(", "))]
        };
        let count = if deps[*id].is_empty() && !out_count.contains_key(id.as_str()) {
            16
        } else {
            1
        };
        let item = obj().s("id", id).n("count", 1.0).done();
        let task = obj()
            .s("id", &format!("new:dt{i}"))
            .s("type", "item")
            .v("item", item.clone())
            .n("count", count as f64)
            .s("target", "")
            .s("title", "")
            .done();
        let mut rewards = Vec::new();
        if o.rewards > 0 {
            let xp = if o.rewards == 1 {
                10 + 10 * l
            } else {
                25 + 25 * l
            };
            rewards.push(
                obj()
                    .s("id", &format!("new:dr{i}"))
                    .s("type", "xp")
                    .n("count", xp as f64)
                    .done(),
            );
        }
        if o.rewards > 1 && !deps[*id].is_empty() {
            let gift = &deps[*id][0];
            rewards.push(
                obj()
                    .s("id", &format!("new:dg{i}"))
                    .s("type", "item")
                    .v("item", obj().s("id", gift).n("count", 1.0).done())
                    .n("count", 4.0)
                    .done(),
            );
        }
        let important = fan.get(id.as_str()).copied().unwrap_or(0) >= 3;
        quests.push(
            obj()
                .s("id", &qid(id))
                .n("x", x)
                .n("y", y)
                .n("size", if important { 1.25 } else { 1.0 })
                .s("shape", if important { "hexagon" } else { "" })
                // по-русски — название предмета прямо в квесте; иначе пусто: FTB подпишет предмет на языке игрока
                .s("title", &if o.russian { names.get(id.as_str()).cloned().unwrap_or_default() } else { String::new() })
                .s("subtitle", "")
                .v(
                    "description",
                    Node::list(desc.iter().map(|d| Node::str(d)).collect()),
                )
                .v(
                    "deps",
                    Node::list(deps[*id].iter().map(|d| Node::str(&qid(d))).collect()),
                )
                .v("icon", json::null())
                .b("optional", false)
                .b("hideLines", false)
                .v("tasks", Node::list(vec![task]))
                .v("rewards", Node::list(rewards))
                .done(),
        );
    }
    let icon_id = ordered
        .iter()
        .max_by_key(|id| fan.get(id.as_str()).copied().unwrap_or(0))
        .map(|s| s.as_str())
        .unwrap_or("minecraft:book");
    Ok(obj()
        .s("id", "new:draft")
        .s("filename", "")
        .s("title", &o.title)
        .v("subtitle", Node::list(vec![]))
        .s("group", "")
        .v("icon", obj().s("id", icon_id).n("count", 1.0).done())
        .n("order", 9999.0)
        .s("defaultShape", "")
        .v("quests", Node::list(quests))
        .done())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(out: &str, ins: &[&str]) -> Recipe {
        Recipe {
            outputs: vec![(out.into(), 1)],
            inputs: ins.iter().map(|i| vec![i.to_string()]).collect(),
            in_count: ins.len() as u32,
            ..Default::default()
        }
    }

    #[test]
    fn breakdown_recipes_and_stations() {
        let mut crate_back = r("fd:cabbage", &["fd:cabbage_crate"]);
        crate_back.outputs[0].1 = 9;
        let mut leaf = r("fd:cabbage_leaf", &["fd:cabbage"]);
        leaf.kind = "fd:cutting".into();
        leaf.outputs[0].1 = 2;
        let mut bale = r("fd:rice_panicle", &["fd:rice_bale"]);
        bale.id = "fd:rice_panicle_from_bale".into();
        let mut stew = r("fd:beef_stew", &["minecraft:beef", "fd:cabbage"]);
        stew.station = Some("fd:cooking_pot".into());
        let mut soup = r("fd:vegetable_soup", &["minecraft:carrot"]);
        soup.station = Some("fd:cooking_pot".into());
        let recipes = vec![
            r("fd:cabbage_crate", &["fd:cabbage"; 9]),
            crate_back,
            leaf,
            r("fd:rice_bale", &["fd:rice_panicle"; 9]),
            bale,
            r("fd:cooking_pot", &["minecraft:iron_ingot", "minecraft:brick"]),
            stew,
            soup,
        ];
        let g = graph(&recipes, "fd");
        assert!(g["fd:cabbage"].is_empty(), "капуста не из ящика: {:?}", g["fd:cabbage"]);
        assert!(g["fd:rice_panicle"].is_empty(), "метёлка не из тюка");
        assert!(g.get("fd:cabbage_leaf").is_none_or(|d| d.is_empty()), "разделочная доска — разборка");
        assert_eq!(g["fd:cabbage_crate"].iter().collect::<Vec<_>>(), ["fd:cabbage"]);
        assert!(g["fd:beef_stew"].contains("fd:cooking_pot") && g["fd:beef_stew"].contains("fd:cabbage"));
        assert_eq!(g["fd:vegetable_soup"].iter().collect::<Vec<_>>(), ["fd:cooking_pot"], "суп связан через котёл");
        let names = HashMap::from([("fd:cooking_pot".to_string(), "Котёл".to_string())]);
        let ch = build(&recipes, &names, &Opts { ns: "fd".into(), title: "FD".into(), size: 16, rewards: 0, russian: true }).unwrap();
        let pot = ch.list_at("quests").into_iter().find(|q| q.str_at("id") == Some("new:d:fd:cooking_pot")).unwrap().clone();
        assert_eq!(pot.str_at("title"), Some("Котёл"), "русское название в квесте");
    }

    #[test]
    fn chapter_follows_recipes() {
        let recipes = vec![
            r(
                "create:andesite_alloy",
                &["minecraft:andesite", "minecraft:iron_nugget"],
            ),
            r("create:shaft", &["create:andesite_alloy"]),
            r("create:cogwheel", &["create:shaft", "minecraft:oak_planks"]),
            r(
                "create:mechanical_press",
                &[
                    "create:andesite_alloy",
                    "create:shaft",
                    "create:andesite_casing",
                ],
            ),
            r(
                "create:andesite_casing",
                &["create:andesite_alloy", "minecraft:stripped_oak_log"],
            ),
            // слиток ↔ блок: цикл рецептов не должен ломать черновик
            r("create:brass_ingot", &["create:brass_block"]),
            r("create:brass_block", &["create:brass_ingot"]),
            r("minecraft:stick", &["minecraft:oak_planks"]),
        ];
        let names = HashMap::from([(
            "create:andesite_alloy".to_string(),
            "Андезитовый сплав".to_string(),
        )]);
        let ch = build(
            &recipes,
            &names,
            &Opts {
                ns: "create".into(),
                title: "Create".into(),
                size: 20,
                rewards: 2,
                russian: true,
            },
        )
        .unwrap();
        let qs = ch.list_at("quests");
        assert_eq!(qs.len(), 7);
        let q = |id: &str| {
            qs.iter()
                .find(|q| q.str_at("id") == Some(&format!("new:d:{id}")))
                .map(|q| (**q).clone())
                .unwrap()
        };
        let press = q("create:mechanical_press");
        let deps: Vec<&str> = press
            .list_at("deps")
            .iter()
            .filter_map(|d| d.as_str())
            .collect();
        // сплав достижим через вал и корпус — прямой связи нет
        assert_eq!(
            deps,
            vec!["new:d:create:andesite_casing", "new:d:create:shaft"]
        );
        assert!(q("create:andesite_alloy").list_at("deps").is_empty());
        assert!(q("create:andesite_alloy").list_at("description")[0]
            .as_str()
            .unwrap()
            .starts_with("Нужно для:"));
        assert_eq!(q("create:andesite_alloy").str_at("shape"), Some("hexagon"));
        assert!(press.f64_at("x").unwrap() > q("create:shaft").f64_at("x").unwrap());
        // в книгу глава уходит обычным сохранением: связи без циклов
        let b = q("create:brass_ingot");
        let bb = q("create:brass_block");
        assert!(b.list_at("deps").is_empty() || bb.list_at("deps").is_empty());
        assert_eq!(ch.str_at("id"), Some("new:draft"));
    }

    #[test]
    fn size_limit_keeps_prerequisites() {
        let recipes = vec![
            r("m:a", &[]),
            r("m:b", &["m:a"]),
            r("m:c", &["m:b"]),
            r("m:d", &["m:c"]),
            r("m:x", &["m:a"]),
            r("m:y", &["m:a"]),
        ];
        let ch = build(
            &recipes,
            &HashMap::new(),
            &Opts {
                ns: "m".into(),
                title: "M".into(),
                size: 3,
                rewards: 0,
                russian: false,
            },
        )
        .unwrap();
        let ids: Vec<String> = ch
            .list_at("quests")
            .iter()
            .map(|q| q.str_at("id").unwrap().to_string())
            .collect();
        assert_eq!(ids.len(), 3);
        // у каждого выбранного квеста все его предшественники тоже в главе
        for q in ch.list_at("quests") {
            for d in q.list_at("deps") {
                assert!(ids.iter().any(|i| Some(i.as_str()) == d.as_str()));
            }
            assert!(q.list_at("rewards").is_empty());
        }
        assert!(build(
            &recipes,
            &HashMap::new(),
            &Opts {
                ns: "zzz".into(),
                title: "".into(),
                size: 10,
                rewards: 0,
                russian: true
            }
        )
        .is_err());
    }
}
