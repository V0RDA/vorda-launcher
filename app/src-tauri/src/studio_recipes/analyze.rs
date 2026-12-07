//! Анализ сборки: конфликты рецептов (одинаковая раскладка у разных модов) и одинаковые материалы из разных модов.
use super::data::*;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    /// Стабильный ключ: id рецептов через «+»
    pub key: String,
    /// shaped | shapeless | smelting | …
    pub group: String,
    pub recipes: Vec<String>,
    /// Что даёт каждый рецепт (по порядку `recipes`)
    pub outputs: Vec<String>,
    pub sources: Vec<String>,
}

/// Рецепт автора как рецепт сборки (для поиска конфликтов с ним).
pub fn spec_recipe(nr: &NewRecipe) -> Recipe {
    let ing = |s: &String| Ingredient { options: vec![s.clone()], count: 1, fluid: false };
    let group = match nr.kind.as_str() {
        "shaped" | "shapeless" | "smelting" | "blasting" | "smoking" | "campfire" | "stonecutting" | "smithing" => nr.kind.clone(),
        _ => "machine".into(),
    };
    let mut inputs: Vec<Ingredient> = Vec::new();
    let mut key = BTreeMap::new();
    if nr.kind == "shaped" {
        for (c, v) in &nr.key {
            key.insert(c.clone(), ing(v));
            let n = nr.pattern.iter().map(|r| r.matches(c.as_str()).count() as u32).sum::<u32>();
            if n > 0 {
                inputs.push(Ingredient { count: n, ..ing(v) });
            }
        }
    } else {
        for v in &nr.ingredients {
            match inputs.iter_mut().find(|i| i.options[0] == *v) {
                Some(i) => i.count += 1,
                None => inputs.push(ing(v)),
            }
        }
    }
    Recipe {
        id: format!("vorda_studio:{}", nr.name),
        kind: nr.kind.clone(),
        group,
        inputs,
        outputs: vec![Out { item: nr.result.clone(), count: nr.count.max(1), chance: 1.0, fluid: false }],
        station: None,
        pattern: if nr.kind == "shaped" { nr.pattern.clone() } else { Vec::new() },
        key,
        source: "Студия".into(),
        src: None,
    }
}

type Cells = Vec<Option<BTreeSet<String>>>;

/// Раскладка верстака без пустых краёв: (ширина, высота, клетки построчно).
fn grid(r: &Recipe, pack: &Pack) -> Option<(usize, usize, Cells)> {
    let rows: Vec<Vec<char>> = r.pattern.iter().map(|s| s.chars().collect()).collect();
    if rows.is_empty() {
        return None;
    }
    let w0 = rows.iter().map(Vec::len).max()?;
    let filled = |c: char| c != ' ';
    let used_rows: Vec<usize> = (0..rows.len()).filter(|&y| rows[y].iter().any(|&c| filled(c))).collect();
    let used_cols: Vec<usize> = (0..w0).filter(|&x| rows.iter().any(|row| row.get(x).is_some_and(|&c| filled(c)))).collect();
    let (y0, y1) = (*used_rows.first()?, *used_rows.last()?);
    let (x0, x1) = (*used_cols.first()?, *used_cols.last()?);
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    let mut cells = Vec::with_capacity(w * h);
    for row in &rows[y0..=y1] {
        for x in x0..=x1 {
            let c = row.get(x).copied().unwrap_or(' ');
            if c == ' ' {
                cells.push(None);
            } else {
                let ing = r.key.get(&c.to_string())?;
                cells.push(Some(items_of(&ing.options, pack)));
            }
        }
    }
    Some((w, h, cells))
}

/// Предметы ингредиента; пустой тег — сам тег (чтобы два одинаковых пустых тега тоже совпали).
fn items_of(options: &[String], pack: &Pack) -> BTreeSet<String> {
    let mut s = pack.expand(options);
    if s.is_empty() {
        s.extend(options.iter().cloned());
    }
    s
}

fn meet(a: &Option<BTreeSet<String>>, b: &Option<BTreeSet<String>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => x.iter().any(|i| y.contains(i)),
        _ => false,
    }
}

fn mirror(w: usize, cells: &Cells) -> Cells {
    let mut out = cells.clone();
    for (i, c) in cells.iter().enumerate() {
        let (x, y) = (i % w, i / w);
        out[y * w + (w - 1 - x)] = c.clone();
    }
    out
}

fn mask(cells: &Cells) -> u32 {
    cells.iter().enumerate().filter(|(_, c)| c.is_some()).fold(0, |m, (i, _)| m | 1 << i)
}

fn first_output(r: &Recipe) -> String {
    r.outputs.first().map(|o| o.item.clone()).unwrap_or_default()
}

/// Предмет → номера рецептов (в корзине), где он есть хоть в одной клетке.
fn index_of<'a, I, S>(list: I) -> HashMap<&'a str, Vec<usize>>
where
    I: Iterator<Item = S>,
    S: Iterator<Item = &'a BTreeSet<String>>,
{
    let mut index: HashMap<&str, Vec<usize>> = HashMap::new();
    for (k, sets) in list.enumerate() {
        for s in sets {
            for it in s {
                let v = index.entry(it.as_str()).or_default();
                if v.last() != Some(&k) {
                    v.push(k);
                }
            }
        }
    }
    index
}

/// Рецепты после `a`, у которых есть предмет из `first` (по возрастанию, без повторов).
fn candidates(index: &HashMap<&str, Vec<usize>>, first: &BTreeSet<String>, a: usize) -> Vec<usize> {
    let mut out: Vec<usize> = first.iter().filter_map(|it| index.get(it.as_str())).flat_map(|v| v.iter().copied().filter(|&b| b > a)).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Подбор пар ингредиентов бесформенных рецептов: каждому из A — свой из B, пересекающийся по предметам.
fn match_all(a: &[BTreeSet<String>], b: &[BTreeSet<String>], used: &mut Vec<bool>, i: usize) -> bool {
    if i == a.len() {
        return true;
    }
    for j in 0..b.len() {
        if !used[j] && a[i].iter().any(|x| b[j].contains(x)) {
            used[j] = true;
            if match_all(a, b, used, i + 1) {
                return true;
            }
            used[j] = false;
        }
    }
    false
}

/// Конфликты: одна и та же раскладка (форменная — с зеркалом, бесформенная — тот же набор, печь — тот же вход)
/// даёт разные предметы. Какой сработает в игре — зависит от порядка загрузки.
pub fn conflicts(pack: &Pack, extra: &[Recipe], removed: &BTreeSet<String>) -> Vec<Conflict> {
    let all: Vec<&Recipe> = pack.recipes.iter().chain(extra).filter(|r| !removed.contains(&r.id)).collect();
    let mut pairs: Vec<(usize, usize)> = Vec::new();

    // форменные
    let mut buckets: HashMap<(usize, usize, u32), Vec<(usize, Cells)>> = HashMap::new();
    for (i, r) in all.iter().enumerate().filter(|(_, r)| r.group == "shaped") {
        if let Some((w, h, cells)) = grid(r, pack) {
            let m = mask(&cells).min(mask(&mirror(w, &cells)));
            buckets.entry((w, h, m)).or_default().push((i, cells));
        }
    }
    for ((w, _, _), list) in &buckets {
        // кандидаты — только рецепты с общим предметом (раньше — все со всеми в корзине)
        let index = index_of(list.iter().map(|(_, cells)| cells.iter().flatten()));
        for a in 0..list.len() {
            let ma = mirror(*w, &list[a].1);
            let Some(first) = list[a].1.iter().flatten().next() else { continue };
            for b in candidates(&index, first, a) {
                let (ra, rb) = (all[list[a].0], all[list[b].0]);
                if first_output(ra) == first_output(rb) {
                    continue;
                }
                let same = |x: &Cells, y: &Cells| x.iter().zip(y).all(|(p, q)| meet(p, q));
                if same(&list[a].1, &list[b].1) || same(&ma, &list[b].1) {
                    pairs.push((list[a].0, list[b].0));
                }
            }
        }
    }

    // бесформенные: по числу предметов
    let mut shapeless: HashMap<u32, Vec<(usize, Vec<BTreeSet<String>>)>> = HashMap::new();
    for (i, r) in all.iter().enumerate().filter(|(_, r)| r.group == "shapeless") {
        let mut slots = Vec::new();
        for ing in &r.inputs {
            let s = items_of(&ing.options, pack);
            for _ in 0..ing.count.min(9) {
                slots.push(s.clone());
            }
        }
        if (1..=9).contains(&slots.len()) {
            shapeless.entry(slots.len() as u32).or_default().push((i, slots));
        }
    }
    for list in shapeless.values() {
        let index = index_of(list.iter().map(|(_, slots)| slots.iter()));
        for a in 0..list.len() {
            // каждому ингредиенту A нужен свой из B — значит, у B есть предмет первого ингредиента A
            for b in candidates(&index, &list[a].1[0], a) {
                let (ra, rb) = (all[list[a].0], all[list[b].0]);
                if first_output(ra) == first_output(rb) {
                    continue;
                }
                if match_all(&list[a].1, &list[b].1, &mut vec![false; list[b].1.len()], 0) {
                    pairs.push((list[a].0, list[b].0));
                }
            }
        }
    }

    // печи и камнерез не конфликтуют по смыслу так же: печь берёт первый подходящий рецепт — конфликт; камнерез показывает все
    let mut cooking: HashMap<&str, Vec<(usize, BTreeSet<String>)>> = HashMap::new();
    for (i, r) in all.iter().enumerate() {
        if matches!(r.group.as_str(), "smelting" | "blasting" | "smoking" | "campfire") {
            if let Some(ing) = r.inputs.first() {
                cooking.entry(r.group.as_str()).or_default().push((i, items_of(&ing.options, pack)));
            }
        }
    }
    for list in cooking.values() {
        // индекс предмет → рецепты, чтобы не сравнивать всё со всем
        let mut by_item: HashMap<&str, Vec<usize>> = HashMap::new();
        for (k, (_, s)) in list.iter().enumerate() {
            for it in s {
                by_item.entry(it.as_str()).or_default().push(k);
            }
        }
        let mut seen = BTreeSet::new();
        for ks in by_item.values() {
            for a in 0..ks.len() {
                for b in a + 1..ks.len() {
                    let (x, y) = (list[ks[a]].0, list[ks[b]].0);
                    if first_output(all[x]) != first_output(all[y]) && seen.insert((x.min(y), x.max(y))) {
                        pairs.push((x.min(y), x.max(y)));
                    }
                }
            }
        }
    }

    // пары → группы
    let mut parent: Vec<usize> = (0..all.len()).collect();
    fn find(p: &mut Vec<usize>, x: usize) -> usize {
        let mut r = x;
        while p[r] != r {
            r = p[r];
        }
        let mut c = x;
        while p[c] != r {
            let n = p[c];
            p[c] = r;
            c = n;
        }
        r
    }
    for &(a, b) in &pairs {
        let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
        if ra != rb {
            parent[ra] = rb;
        }
    }
    let mut groups: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for &(a, b) in &pairs {
        let r = find(&mut parent, a);
        groups.entry(r).or_default().extend([a, b]);
    }
    let mut out: Vec<Conflict> = groups
        .into_values()
        .map(|members| {
            let mut rs: Vec<&Recipe> = members.into_iter().map(|i| all[i]).collect();
            rs.sort_by(|a, b| a.id.cmp(&b.id));
            Conflict {
                key: rs.iter().map(|r| r.id.as_str()).collect::<Vec<_>>().join("+"),
                group: rs[0].group.clone(),
                recipes: rs.iter().map(|r| r.id.clone()).collect(),
                outputs: rs.iter().map(|r| first_output(r)).collect(),
                sources: rs.iter().map(|r| r.source.clone()).collect(),
            }
        })
        .collect();
    out.sort_by(|a, b| a.key.cmp(&b.key));
    out
}

// ---------------------------------------------------------------------------------------------
// Одинаковые материалы
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Form {
    /// ingots | nuggets | dusts | plates | gears | rods | raw_materials | storage_blocks | ores | wires
    pub form: String,
    pub tags: Vec<String>,
    pub items: Vec<String>,
    /// Главный по умолчанию (приоритет модов Almost Unified или VORDA)
    pub main: String,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Material {
    pub name: String,
    pub forms: Vec<Form>,
    pub mods: Vec<String>,
    /// Рецептов, которые дают не главный предмет
    pub recipes: usize,
    /// Генерация руд не главных модов (placed_feature)
    pub ores: Vec<String>,
}

pub const FORMS: [&str; 10] = ["ingots", "nuggets", "dusts", "plates", "gears", "rods", "raw_materials", "storage_blocks", "ores", "wires"];

/// Приоритет модов, когда Almost Unified не стоит: ваниль, потом крупные технические моды.
pub const DEFAULT_PRIORITY: [&str; 12] = [
    "minecraft", "create", "thermal", "mekanism", "immersiveengineering", "modern_industrialization", "techreborn", "ae2", "alltheores", "indrev", "tconstruct", "occultism",
];

/// Тег → (форма, материал): `c:ingots/copper`, `forge:ingots/copper`, Fabric 1.20 `c:copper_ingots`, `c:raw_copper_ores`.
pub fn tag_form(tag: &str) -> Option<(&'static str, String)> {
    let (ns, p) = (namespace(tag), path_of(tag));
    if ns != "c" && ns != "forge" {
        return None;
    }
    if let Some((form, mat)) = p.split_once('/') {
        let f = FORMS.iter().find(|f| **f == form)?;
        return (!mat.is_empty() && !mat.contains('/')).then(|| (*f, mat.to_string()));
    }
    if let Some(m) = p.strip_prefix("raw_").and_then(|r| r.strip_suffix("_ores")) {
        return Some(("raw_materials", m.to_string()));
    }
    let singular = [("ingots", "_ingots"), ("nuggets", "_nuggets"), ("dusts", "_dusts"), ("plates", "_plates"), ("gears", "_gears"), ("rods", "_rods"), ("storage_blocks", "_blocks"), ("ores", "_ores"), ("wires", "_wires")];
    for (form, suf) in singular {
        if let Some(m) = p.strip_suffix(suf) {
            if !m.is_empty() && !m.contains('/') && !m.starts_with("raw_") {
                return Some((FORMS.iter().find(|f| **f == form).copied()?, m.to_string()));
            }
        }
    }
    None
}

/// Формы и материалы, в теги которых входит предмет.
pub fn forms_of_item(pack: &Pack, item: &str) -> Vec<(&'static str, String)> {
    let mut out: Vec<(&'static str, String)> = pack.tags.iter().filter(|(_, items)| items.contains(item)).filter_map(|(t, _)| tag_form(t)).collect();
    out.sort();
    out.dedup();
    out
}

pub fn pick_main(items: &[String], priority: &[String]) -> String {
    for ns in priority {
        if let Some(i) = items.iter().find(|i| namespace(i) == ns) {
            return i.clone();
        }
    }
    items.iter().min().cloned().unwrap_or_default()
}

/// Материалы, у которых одна форма есть у двух и более модов.
pub fn materials(pack: &Pack, priority: &[String]) -> Vec<Material> {
    let mut by: BTreeMap<String, BTreeMap<&'static str, (BTreeSet<String>, BTreeSet<String>)>> = BTreeMap::new();
    for (tag, items) in &pack.tags {
        let Some((form, mat)) = tag_form(tag) else { continue };
        let e = by.entry(mat).or_default().entry(form).or_default();
        e.0.insert(tag.clone());
        e.1.extend(items.iter().cloned());
    }
    let mut out = Vec::new();
    for (name, forms) in by {
        let mut fs = Vec::new();
        let mut mods = BTreeSet::new();
        for form in FORMS {
            let Some((tags, items)) = forms.get(form) else { continue };
            let nss: BTreeSet<&str> = items.iter().map(|i| namespace(i)).collect();
            if nss.len() < 2 || items.len() < 2 {
                continue;
            }
            mods.extend(nss.iter().map(|s| s.to_string()));
            let list: Vec<String> = items.iter().cloned().collect();
            fs.push(Form { form: form.into(), tags: tags.iter().cloned().collect(), main: pick_main(&list, priority), items: list });
        }
        if fs.is_empty() {
            continue;
        }
        let others: BTreeSet<&String> = fs.iter().flat_map(|f| f.items.iter().filter(move |i| **i != f.main)).collect();
        let recipes = pack.recipes.iter().filter(|r| r.outputs.iter().any(|o| others.contains(&o.item))).count();
        let ore_blocks: BTreeSet<&String> = fs.iter().filter(|f| f.form == "ores").flat_map(|f| f.items.iter().filter(move |i| **i != f.main)).collect();
        let main_ns: BTreeSet<&str> = fs.iter().filter(|f| f.form == "ores").map(|f| namespace(&f.main)).collect();
        let ores = pack
            .ores
            .iter()
            .filter(|o| o.blocks.iter().any(|b| ore_blocks.contains(b)) && !o.blocks.iter().any(|b| main_ns.contains(namespace(b)) && !ore_blocks.contains(b)))
            .map(|o| o.id.clone())
            .collect();
        out.push(Material { name, forms: fs, mods: mods.into_iter().collect(), recipes, ores });
    }
    out
}
