//! Чтение данных сборки: рецепты, теги предметов, таблицы добычи, генерация руд, спавн мобов, торговля жителей, названия.
//! Перенос `AtlasRead` гида VORDA (mod/src/main/java/ru/playvorda/nexus/core/AtlasRead.java) на Rust с теми же правилами:
//! форматы 1.12.2 (`assets/<ns>/recipes`, ore dict) и 1.13–26.x (`recipes`/`recipe`, `loot_tables`/`loot_table`,
//! `tags/items`/`tags/item`), ингредиенты `{"item"}`/`{"tag"}`/строки/`#теги`, результат строкой/`{"item"}`/`{"id"}`,
//! условия Forge/NeoForge/Fabric, biome modifiers Forge/NeoForge. Рецепт без понятного результата пропускается, не угадывается.
//! Файлы подаются по одному (`add`), `finish` разворачивает теги и генерацию мира.
use super::data::*;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub struct Reader {
    pub pack: Pack,
    mods: Option<HashSet<String>>,
    legacy: bool,
    raw_recipes: HashMap<String, (String, Src)>,
    raw_loot: HashMap<String, (String, Src)>,
    raw_item_tags: HashMap<String, Vec<Value>>,
    biome_tags: HashMap<String, BTreeSet<String>>,
    placed: HashMap<String, (Value, Src)>,
    configured: HashMap<String, (Value, Src)>,
    dimensions: HashMap<String, Value>,
    dim_types: HashMap<String, Value>,
    /// placed feature → биомы
    biome_features: HashMap<String, BTreeSet<String>>,
    /// биом → правила спавна (последний файл биома главнее)
    biome_spawns: HashMap<String, Vec<(String, SpawnRule)>>,
    modifiers: Vec<(Value, Src, String)>,
    raw_trades: HashMap<String, (Value, Src)>,
    trade_tag_raw: HashMap<String, Vec<(Value, Src)>>,
    biomes: BTreeSet<String>,
}

/// [верх, ns, остаток] пути внутри корня.
fn split(path: &str) -> Option<(&str, &str, &str)> {
    let mut it = path.splitn(3, '/');
    Some((it.next()?, it.next()?, it.next()?))
}
fn id_of(ns: &str, rest: &str, prefix: &str) -> String {
    let s = &rest[prefix.len()..];
    format!("{ns}:{}", s.strip_suffix(".json").unwrap_or(s))
}

const RECIPE_DIRS: [&str; 2] = ["recipes/", "recipe/"];
const LOOT_DIRS: [&str; 2] = ["loot_tables/", "loot_table/"];
const ITEM_TAG_DIRS: [&str; 2] = ["tags/items/", "tags/item/"];

/// Нужно ли читать содержимое файла (зависит только от пути и того, старая ли версия — 1.12.2).
pub fn wants(path: &str, legacy: bool) -> bool {
    let Some((top, _, rest)) = split(path) else { return false };
    if top == "assets" {
        if matches!(rest, "lang/en_us.json" | "lang/ru_ru.json") {
            return true;
        }
        // 1.12.2: рецепты и таблицы добычи лежали в assets
        return legacy && rest.ends_with(".json") && (rest.starts_with("recipes/") || rest.starts_with("loot_tables/"));
    }
    if top != "data" || !rest.ends_with(".json") {
        return false;
    }
    RECIPE_DIRS.iter().chain(&LOOT_DIRS).chain(&ITEM_TAG_DIRS).any(|d| rest.starts_with(d))
        || [
            "tags/worldgen/biome/",
            "worldgen/placed_feature/",
            "worldgen/configured_feature/",
            "worldgen/feature/",
            "worldgen/biome/",
            "dimension/",
            "dimension_type/",
            "forge/biome_modifier/",
            "neoforge/biome_modifier/",
            "villager_trade/",
            "tags/villager_trade/",
        ]
        .iter()
        .any(|d| rest.starts_with(d))
}

/// Имена, которые запоминает `Reader::note` (модели, определения предметов, текстуры): остальное в кэш не кладём.
pub fn noteworthy(path: &str) -> bool {
    let Some((top, _, rest)) = split(path) else { return false };
    top == "assets" && ((rest.starts_with("models/") || rest.starts_with("items/")) && rest.ends_with(".json") || rest.starts_with("textures/") && rest.ends_with(".png"))
}

impl Reader {
    /// `mods` — id включённых модов (для условий `mod_loaded`); None — любое условие проходит.
    pub fn new(minecraft: &str, mods: Option<HashSet<String>>) -> Self {
        let fmt = Fmt::of(minecraft);
        let legacy = fmt.legacy();
        Reader {
            pack: Pack { fmt: Some(fmt), ..Pack::default() },
            mods,
            legacy,
            raw_recipes: HashMap::new(),
            raw_loot: HashMap::new(),
            raw_item_tags: HashMap::new(),
            biome_tags: HashMap::new(),
            placed: HashMap::new(),
            configured: HashMap::new(),
            dimensions: HashMap::new(),
            dim_types: HashMap::new(),
            biome_features: HashMap::new(),
            biome_spawns: HashMap::new(),
            modifiers: Vec::new(),
            raw_trades: HashMap::new(),
            trade_tag_raw: HashMap::new(),
            biomes: BTreeSet::new(),
        }
    }

    pub fn add_root(&mut self, label: &str, kind: &str, path: std::path::PathBuf, jar: bool) -> u16 {
        self.pack.roots.push(Root { label: label.into(), kind: kind.into(), path, jar });
        (self.pack.roots.len() - 1) as u16
    }

    pub fn legacy(&self) -> bool {
        self.legacy
    }

    /// Имя файла без чтения: модели и текстуры (иконки, список предметов).
    pub fn note(&mut self, root: u16, path: &str) {
        let Some((top, ns, rest)) = split(path) else { return };
        if top != "assets" {
            return;
        }
        let key = |prefix: &str, ext: &str| rest.strip_prefix(prefix).and_then(|r| r.strip_suffix(ext)).map(|r| r.to_string());
        if let Some(p) = key("models/item/", ".json") {
            // шаблоны моделей — не предметы
            if !(ns == "minecraft" && (p.starts_with("template_") || p.starts_with("handheld") || p == "generated" || p == "amethyst_bud")) {
                self.pack.items.insert(format!("{ns}:{p}"));
            }
            self.pack.assets.insert(format!("{ns}:models/item/{p}"), root);
        } else if let Some(p) = key("items/", ".json") {
            self.pack.items.insert(format!("{ns}:{p}"));
            self.pack.assets.insert(format!("{ns}:items/{p}"), root);
        } else if let Some(p) = key("models/block/", ".json") {
            self.pack.assets.insert(format!("{ns}:models/block/{p}"), root);
        } else if rest.starts_with("models/") && rest.ends_with(".json") {
            self.pack.assets.insert(format!("{ns}:{}", rest.trim_end_matches(".json")), root);
        } else if rest.starts_with("textures/") && rest.ends_with(".png") && !rest.contains("/entity/") && !rest.contains("/gui/") {
            self.pack.assets.insert(format!("{ns}:{}", rest.trim_end_matches(".png")), root);
        }
    }

    /// Нужно ли читать содержимое файла.
    pub fn wants(&self, path: &str) -> bool {
        wants(path, self.legacy)
    }

    /// Один текстовый файл.
    pub fn add(&mut self, root: u16, path: &str, text: &str) {
        let Some((top, ns, rest)) = split(path) else { return };
        self.pack.files += 1;
        let src = Src { root, entry: path.to_string() };
        if top == "assets" {
            if rest == "lang/en_us.json" || rest == "lang/ru_ru.json" {
                self.lang(text, rest == "lang/ru_ru.json");
                return;
            }
            if let Some(d) = ["recipes/"].iter().find(|d| rest.starts_with(**d)) {
                self.raw_recipes.insert(id_of(ns, rest, d), (text.to_string(), src));
            } else if rest.starts_with("loot_tables/") {
                self.raw_loot.insert(id_of(ns, rest, "loot_tables/"), (text.to_string(), src));
            }
            return;
        }
        if let Some(d) = RECIPE_DIRS.iter().find(|d| rest.starts_with(**d)) {
            // текстом: разбор после того, как известны все предметы (рецепты для отсутствующих модов отсеются)
            self.raw_recipes.insert(id_of(ns, rest, d), (text.to_string(), src));
            return;
        }
        if let Some(d) = LOOT_DIRS.iter().find(|d| rest.starts_with(**d)) {
            self.raw_loot.insert(id_of(ns, rest, d), (text.to_string(), src));
            return;
        }
        let Some(o) = parse_json(text) else {
            self.pack.skipped += 1;
            return;
        };
        if !o.is_object() {
            return;
        }
        if let Some(d) = ITEM_TAG_DIRS.iter().find(|d| rest.starts_with(**d)) {
            self.raw_item_tags.entry(id_of(ns, rest, d)).or_default().push(o);
        } else if rest.starts_with("tags/worldgen/biome/") {
            let id = id_of(ns, rest, "tags/worldgen/biome/");
            let set = self.biome_tags.entry(id).or_default();
            if bool_of(&o, "replace") {
                set.clear();
            }
            set.extend(arr_of(&o, "values").iter().filter_map(tag_value));
        } else if rest.starts_with("worldgen/placed_feature/") {
            self.placed.insert(id_of(ns, rest, "worldgen/placed_feature/"), (o, src));
        } else if rest.starts_with("worldgen/configured_feature/") {
            self.configured.insert(id_of(ns, rest, "worldgen/configured_feature/"), (o, src));
        } else if rest.starts_with("worldgen/feature/") {
            // 26.3+: configured_feature переименована в feature
            self.configured.insert(id_of(ns, rest, "worldgen/feature/"), (o, src));
        } else if rest.starts_with("worldgen/biome/") {
            self.biome(id_of(ns, rest, "worldgen/biome/"), &o, src);
        } else if rest.starts_with("dimension/") {
            self.dimensions.insert(id_of(ns, rest, "dimension/"), o);
        } else if rest.starts_with("dimension_type/") {
            self.dim_types.insert(id_of(ns, rest, "dimension_type/"), o);
        } else if rest.contains("biome_modifier/") {
            let id = id_of(ns, rest, if rest.starts_with("forge/") { "forge/biome_modifier/" } else { "neoforge/biome_modifier/" });
            self.modifiers.push((o, src, id));
        } else if rest.starts_with("villager_trade/") {
            self.raw_trades.insert(id_of(ns, rest, "villager_trade/"), (o, src));
        } else if rest.starts_with("tags/villager_trade/") {
            self.trade_tag_raw.entry(id_of(ns, rest, "tags/villager_trade/")).or_default().push((o, src));
        }
    }

/// Ключи языка, которые нужны кроме предметов: мобы, биомы, измерения, теги, достижения, профессии (`entity.…villager.…`).
    const LANG_PREFIXES: [&'static str; 8] = ["entity.", "biome.", "dimension.", "tag.item.", "tag.block.", "advancements.", "structure.", "filled_map."];

    /// Файл языка (`en_us.json` / `ru_ru.json`): JAR, датапак или русский язык игры из ассетов лаунчера.
    pub fn lang(&mut self, text: &str, ru: bool) {
        let Some(Value::Object(map)) = parse_json(text) else { return };
        // сначала предметы, потом блоки: у пшеницы item — «Пшеница», а block — «Ростки пшеницы»
        let mut map: Vec<(String, Value)> = map.into_iter().collect();
        map.sort_by_key(|(k, _)| !k.starts_with("item."));
        for (k, v) in map {
            let Some(name) = v.as_str() else { continue };
            if Self::LANG_PREFIXES.iter().any(|p| k.starts_with(p)) {
                let clean: String = strip_format(name).chars().take(200).collect();
                if !clean.is_empty() {
                    let target = if ru { &mut self.pack.lang_ru } else { &mut self.pack.lang_en };
                    target.entry(k).or_insert(clean);
                }
                continue;
            }
            let id = k.strip_prefix("item.").or_else(|| k.strip_prefix("block."));
            let Some(id) = id else { continue };
            let mut parts = id.splitn(3, '.');
            let (Some(ns), Some(p), None) = (parts.next(), parts.next(), parts.next()) else { continue };
            let full = format!("{ns}:{p}");
            let clean: String = strip_format(name).chars().take(80).collect();
            if clean.is_empty() {
                continue;
            }
            let target = if ru { &mut self.pack.russian } else { &mut self.pack.english };
            target.entry(full).or_insert(clean);
        }
    }

    // ------------------------------------------------------------------------------------- рецепты

    fn recipe(&mut self, id: &str, o: &Value, src: &Src) {
        if !self.conditions(o) || str_of(o, "vorda_studio") == Some("removed") {
            return; // условия не выполнены или рецепт убран Студией
        }
        let Some(kind) = str_of(o, "type") else { return };
        if kind.ends_with(":conditional") {
            // forge:conditional — первый вариант, чьи условия выполнены
            if let Some(first) = arr_of(o, "recipes").iter().find(|e| self.conditions(e) && e.get("recipe").is_some()) {
                let inner = first["recipe"].clone();
                self.recipe(id, &inner, src);
            }
            return;
        }
        let kind = full(kind);
        let path = path_of(&kind).to_string();
        let mut r = Recipe {
            id: id.to_string(),
            kind: kind.clone(),
            group: "machine".into(),
            inputs: Vec::new(),
            outputs: Vec::new(),
            station: None,
            pattern: Vec::new(),
            key: BTreeMap::new(),
            source: self.pack.roots.get(src.root as usize).map(|x| x.label.clone()).unwrap_or_default(),
            src: Some(src.clone()),
        };
        let shaped = kind == "minecraft:crafting_shaped"
            || path == "shaped"
            || path == "ore_shaped"
            || (path.ends_with("_shaped") && o.get("pattern").is_some() && o.get("key").is_some());
        if shaped {
            r.group = "shaped".into();
            self.shaped(o, &mut r);
        } else if kind.starts_with("minecraft:crafting_special") || kind == "minecraft:smithing_trim" || kind == "minecraft:crafting_decorated_pot" {
            return;
        } else if kind == "minecraft:crafting_shapeless" || path == "shapeless" || path == "ore_shapeless" || path.ends_with("_shapeless") {
            r.group = "shapeless".into();
            for x in arr_of(o, "ingredients") {
                add_in(&mut r.inputs, ingredient(x), 1);
            }
            if r.inputs.is_empty() {
                if let Some(x) = o.get("ingredients") {
                    add_in(&mut r.inputs, ingredient(x), 1);
                }
            }
        } else if let Some(g) = match kind.as_str() {
            "minecraft:smelting" => Some("smelting"),
            "minecraft:blasting" => Some("blasting"),
            "minecraft:smoking" => Some("smoking"),
            "minecraft:campfire_cooking" => Some("campfire"),
            "minecraft:stonecutting" => Some("stonecutting"),
            _ => None,
        } {
            r.group = g.into();
            add_in(&mut r.inputs, o.get("ingredient").and_then(ingredient), 1);
        } else if kind == "minecraft:smithing_transform" || kind == "minecraft:smithing" {
            r.group = "smithing".into();
            for k in ["template", "base", "addition"] {
                add_in(&mut r.inputs, o.get(k).and_then(ingredient), 1);
            }
        } else if kind == "minecraft:crafting_transmute" {
            r.group = "special".into();
            add_in(&mut r.inputs, o.get("input").and_then(ingredient), 1);
            add_in(&mut r.inputs, o.get("material").and_then(ingredient), 1);
        } else if kind == "create:sequenced_assembly" {
            add_in(&mut r.inputs, o.get("ingredient").and_then(ingredient), 1);
            let loops = int_of(o.get("loops"), 1).max(1) as u32;
            for s in arr_of(o, "sequence") {
                for x in arr_of(s, "ingredients").iter().skip(1) {
                    add_in(&mut r.inputs, ingredient(x), loops);
                }
            }
        } else {
            generic_inputs(o, &mut r.inputs);
        }
        outputs(o, &mut r.outputs);
        let pack = &self.pack;
        r.outputs.retain(|x| x.fluid || pack.exists(&x.item));
        if r.outputs.is_empty() || r.inputs.is_empty() {
            return;
        }
        r.station = station(&kind, pack);
        let idx = self.pack.recipes.len();
        self.pack.recipe_index.insert(r.id.clone(), idx);
        self.pack.recipes.push(r);
    }

    fn shaped(&self, o: &Value, r: &mut Recipe) {
        let key = o.get("key").cloned().unwrap_or(Value::Null);
        let mut count: BTreeMap<char, u32> = BTreeMap::new();
        for row in arr_of(o, "pattern") {
            if let Some(s) = row.as_str() {
                r.pattern.push(s.to_string());
                for c in s.chars().filter(|c| *c != ' ') {
                    *count.entry(c).or_default() += 1;
                }
            }
        }
        for (c, n) in count {
            let ing = key.get(c.to_string()).and_then(ingredient);
            if let Some(i) = &ing {
                r.key.insert(c.to_string(), i.clone());
            }
            add_in(&mut r.inputs, ing, n);
        }
    }

    /// `mod_loaded` / `not` / `and` / `or` Forge, NeoForge, Fabric; неизвестные — проходят.
    fn conditions(&self, o: &Value) -> bool {
        for k in ["conditions", "forge:conditions", "neoforge:conditions", "fabric:load_conditions"] {
            if let Some(Value::Array(list)) = o.get(k) {
                if !list.iter().all(|c| self.condition(c)) {
                    return false;
                }
            }
        }
        true
    }
    fn condition(&self, c: &Value) -> bool {
        let Some(mods) = &self.mods else { return true };
        if !c.is_object() {
            return true;
        }
        let Some(t) = str_of(c, "type").or_else(|| str_of(c, "condition")) else { return true };
        let vals = |c: &Value| -> Vec<Value> {
            let key = if c.get("values").is_some() { "values" } else { "conditions" };
            arr_of(c, key).to_vec()
        };
        match path_of(t) {
            "mod_loaded" => str_of(c, "modid").is_none_or(|m| mods.contains(m)),
            "all_mods_loaded" => arr_of(c, "values").iter().filter_map(Value::as_str).all(|m| mods.contains(m)),
            "any_mods_loaded" => {
                let v = arr_of(c, "values");
                v.is_empty() || v.iter().filter_map(Value::as_str).any(|m| mods.contains(m))
            }
            "not" => c.get("value").or_else(|| c.get("condition")).is_none_or(|v| !self.condition(v)),
            "and" => vals(c).iter().all(|v| self.condition(v)),
            "or" => {
                let v = vals(c);
                v.is_empty() || v.iter().any(|x| self.condition(x))
            }
            "false" => false,
            "item_exists" => str_of(c, "item").is_none_or(|i| self.pack.exists(&full(i))),
            _ => true,
        }
    }

    // ------------------------------------------------------------------------------------- генерация мира

    fn biome(&mut self, id: String, o: &Value, src: Src) {
        self.biomes.insert(id.clone());
        for step in arr_of(o, "features") {
            for f in strings(step) {
                self.biome_features.entry(full(&f)).or_default().insert(id.clone());
            }
        }
        let mut rules = Vec::new();
        if let Some(Value::Object(sp)) = biome_spawners(o) {
            for (cat, list) in sp {
                for s in list.as_array().into_iter().flatten() {
                    if let Some(t) = str_of(s, "type") {
                        rules.push((full(t), spawn_rule("biome", &id, cat, s, &src)));
                    }
                }
            }
        }
        self.pack.biome_src.insert(id.clone(), src);
        self.biome_spawns.insert(id, rules);
    }

    fn biomes_of(&self, tag_or_id: &str, seen: &mut HashSet<String>) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        if let Some(t) = tag_or_id.strip_prefix('#') {
            let t = full(t);
            if !seen.insert(t.clone()) {
                return out;
            }
            for v in self.biome_tags.get(&t).cloned().unwrap_or_default() {
                out.extend(self.biomes_of(&v, seen));
            }
        } else {
            out.insert(full(tag_or_id));
        }
        out
    }

    fn modifier_biomes(&self, m: &Value) -> BTreeSet<String> {
        let mut bs = BTreeSet::new();
        if let Some(b) = m.get("biomes") {
            for x in strings(b) {
                bs.extend(self.biomes_of(&x, &mut HashSet::new()));
            }
            if b.is_object() && str_of(b, "type").map(path_of) == Some("any") {
                bs.extend(self.biomes.iter().cloned());
            }
        }
        bs
    }

    fn dimension_heights(&self) -> HashMap<String, [i32; 2]> {
        let mut h = HashMap::new();
        h.insert("minecraft:overworld".to_string(), [-64, 319]);
        h.insert("minecraft:the_nether".to_string(), [0, 127]);
        h.insert("minecraft:the_end".to_string(), [0, 255]);
        if self.pack.fmt.as_ref().is_some_and(|f| f.ver < (1, 18, 0)) {
            h.insert("minecraft:overworld".to_string(), [0, 255]);
        }
        for (id, d) in &self.dimensions {
            let ty = match d.get("type") {
                Some(Value::Object(_)) => d.get("type").cloned(),
                Some(Value::String(s)) => self.dim_types.get(&full(s)).cloned(),
                _ => None,
            };
            let Some(ty) = ty else { continue };
            let min = int_of(ty.get("min_y"), 0) as i32;
            let height = int_of(ty.get("height"), 256) as i32;
            let logical = int_of(ty.get("logical_height"), height as i64) as i32;
            h.insert(id.clone(), [min, min + height.min(logical) - 1]);
        }
        h
    }

    fn biome_dimensions(&self) -> HashMap<String, String> {
        let mut out = HashMap::new();
        for (id, d) in &self.dimensions {
            let mut found = BTreeSet::new();
            collect_biomes(d.get("generator"), &mut found);
            for b in found {
                for x in self.biomes_of(&b, &mut HashSet::new()) {
                    out.entry(x).or_insert_with(|| id.clone());
                }
            }
        }
        for (tag, dim) in [("minecraft:is_overworld", "minecraft:overworld"), ("minecraft:is_nether", "minecraft:the_nether"), ("minecraft:is_end", "minecraft:the_end")] {
            for b in self.biomes_of(&format!("#{tag}"), &mut HashSet::new()) {
                out.entry(b).or_insert_with(|| dim.to_string());
            }
        }
        out
    }

    fn worldgen(&mut self) {
        let mods: Vec<(Value, Src, String)> = std::mem::take(&mut self.modifiers);
        let mut extra_spawns: Vec<(String, SpawnRule, usize)> = Vec::new();
        for (m, src, id) in &mods {
            let t = str_of(m, "type").map(path_of).unwrap_or("");
            let bs = self.modifier_biomes(m);
            if t == "add_features" {
                if let Some(f) = m.get("features") {
                    for x in strings(f).into_iter().filter(|x| !x.starts_with('#')) {
                        self.biome_features.entry(full(&x)).or_default().extend(bs.iter().cloned());
                    }
                }
            } else if t == "add_spawns" {
                let list: Vec<Value> = match m.get("spawners") {
                    Some(Value::Array(a)) => a.clone(),
                    Some(o @ Value::Object(_)) => vec![o.clone()],
                    _ => Vec::new(),
                };
                for s in list {
                    if let Some(ty) = str_of(&s, "type") {
                        extra_spawns.push((full(ty), spawn_rule("modifier", id, "", &s, src), bs.len()));
                    }
                }
            }
        }
        self.spawns(extra_spawns);
        let heights = self.dimension_heights();
        let dim_of = self.biome_dimensions();
        let placed = std::mem::take(&mut self.placed);
        let mut ores = Vec::new();
        for (id, (p, src)) in &placed {
            let (conf, conf_src) = match p.get("feature") {
                Some(Value::Object(_)) => (p.get("feature").cloned(), None),
                Some(Value::String(s)) => match self.configured.get(&full(s)) {
                    Some((c, cs)) => (Some(c.clone()), Some((full(s), cs.clone()))),
                    None => (None, None),
                },
                _ => (None, None),
            };
            let Some(conf) = conf else { continue };
            let mut blocks = BTreeSet::new();
            let Some(size) = ore_blocks(&conf, &mut blocks) else { continue };
            blocks.retain(|b| b != "minecraft:air" && b != "minecraft:cave_air");
            if blocks.is_empty() {
                continue;
            }
            let bs = self.biome_features.get(id).cloned().unwrap_or_default();
            let mut dims: HashMap<&str, usize> = HashMap::new();
            for b in &bs {
                if let Some(d) = dim_of.get(b) {
                    *dims.entry(d.as_str()).or_default() += 1;
                }
            }
            let best = dims.iter().max_by_key(|(_, n)| **n).map(|(d, _)| d.to_string());
            let known = best.is_some();
            let dim = best.unwrap_or_else(|| guess_dimension(id));
            let hb = heights.get(&dim).copied().unwrap_or([-64, 319]);
            let Some(pl) = placement(p, hb) else { continue }; // поверхность, деревья — не «где копать»
            let lo = pl.y[0].max(hb[0]);
            let hi = pl.y[1].min(hb[1]);
            if lo > hi {
                continue;
            }
            ores.push(Ore {
                id: id.clone(),
                blocks: {
                    // обычная руда раньше глубинносланцевой: по ней название и иконка
                    let mut b: Vec<String> = blocks.into_iter().collect();
                    b.sort_by_key(|x| x.contains("deepslate_") || x.contains("nether_") && !x.contains("ore"));
                    b
                },
                size,
                per_chunk: pl.per_chunk,
                min_y: lo,
                max_y: hi,
                shape: pl.shape,
                dimension: dim,
                biomes: bs.len(),
                known,
                source: self.pack.source_of(&Some(src.clone())),
                src: Some(src.clone()),
                conf_src,
            });
        }
        ores.sort_by(|a, b| a.id.cmp(&b.id));
        self.pack.ores = ores;
    }

    fn spawns(&mut self, extra: Vec<(String, SpawnRule, usize)>) {
        let mut by: BTreeMap<String, (String, BTreeSet<String>, Vec<SpawnRule>, usize)> = BTreeMap::new();
        for (biome, rules) in &self.biome_spawns {
            for (entity, r) in rules {
                let e = by.entry(entity.clone()).or_default();
                if e.0.is_empty() {
                    e.0 = r.category.clone();
                }
                e.1.insert(biome.clone());
                e.2.push(r.clone());
            }
        }
        for (entity, r, n) in extra {
            let e = by.entry(entity).or_default();
            e.3 += n;
            e.2.push(r);
        }
        self.pack.spawns = by
            .into_iter()
            .filter(|(_, v)| !v.2.is_empty())
            .map(|(entity, (cat, biomes, rules, extra))| Spawn {
                entity,
                category: if cat.is_empty() { "creature".into() } else { cat },
                biomes: biomes.len() + extra,
                weight_min: rules.iter().map(|r| r.weight).min().unwrap_or(0),
                weight_max: rules.iter().map(|r| r.weight).max().unwrap_or(0),
                group_min: rules.iter().map(|r| r.min).min().unwrap_or(1),
                group_max: rules.iter().map(|r| r.max).max().unwrap_or(1),
                rules,
            })
            .collect();
    }

    // ------------------------------------------------------------------------------------- теги, торговля

    fn resolve_item_tags(&mut self) {
        let mut raw: HashMap<String, BTreeSet<String>> = HashMap::new();
        for (id, files) in &self.raw_item_tags {
            let mut s = BTreeSet::new();
            for o in files {
                if bool_of(o, "replace") {
                    s.clear();
                }
                s.extend(arr_of(o, "values").iter().filter_map(tag_value));
            }
            raw.insert(id.clone(), s);
        }
        for tag in raw.keys() {
            let flat = flatten(tag, &raw, &mut HashSet::new(), &self.pack);
            self.pack.tags.insert(tag.clone(), flat);
        }
    }

    fn trades(&mut self) {
        let mut tags: HashMap<String, Vec<String>> = HashMap::new();
        for (id, files) in &self.trade_tag_raw {
            let mut v: Vec<String> = Vec::new();
            for (o, src) in files {
                if bool_of(o, "replace") {
                    v.clear();
                }
                for x in arr_of(o, "values").iter().filter_map(tag_value) {
                    if !v.contains(&x) {
                        v.push(x);
                    }
                }
                self.pack.trade_tag_src.insert(id.clone(), src.clone());
            }
            tags.insert(id.clone(), v);
        }
        // профессия и уровень — из тега (`minecraft:farmer/level_1`), иначе из пути сделки (`farmer/1/…`)
        let mut place: HashMap<String, (String, u32)> = HashMap::new();
        for (tag, list) in &tags {
            let p = path_of(tag);
            if let Some((prof, lvl)) = p.rsplit_once("/level_") {
                for x in list {
                    place.insert(full(x), (prof.to_string(), lvl.parse().unwrap_or(1)));
                }
            }
        }
        let mut out = Vec::new();
        for (id, (o, src)) in &self.raw_trades {
            let (prof, level) = place.get(id).cloned().unwrap_or_else(|| {
                let mut seg = path_of(id).split('/');
                (seg.next().unwrap_or("").to_string(), seg.next().and_then(|l| l.parse().ok()).unwrap_or(1))
            });
            let stack = |v: Option<&Value>| -> Option<(String, u32)> {
                let v = v?;
                Some((full(str_of(v, "id").or_else(|| str_of(v, "item"))?), int_of(v.get("count"), 1).max(1) as u32))
            };
            let Some(gives) = stack(o.get("gives")) else { continue };
            let mut wants: Vec<(String, u32)> = stack(o.get("wants")).into_iter().collect();
            wants.extend(stack(o.get("additional_wants")));
            let complex = o.get("given_item_modifier").is_some()
                || o.get("merchant_predicate").is_some()
                || o.get("gives").is_some_and(|g| g.get("components").is_some())
                || o.get("wants").is_some_and(|w| w.get("predicates").is_some() || !w.get("count").is_none_or(Value::is_number));
            out.push(Trade {
                id: id.clone(),
                profession: prof,
                level,
                wants,
                gives,
                max_uses: int_of(o.get("max_uses"), 12).max(0) as u32,
                xp: int_of(o.get("xp"), 1).max(0) as u32,
                complex,
                source: self.pack.source_of(&Some(src.clone())),
                src: Some(src.clone()),
            });
        }
        out.sort_by(|a, b| (&a.profession, a.level, &a.id).cmp(&(&b.profession, b.level, &b.id)));
        self.pack.trades = out;
        self.pack.trade_tags = tags;
    }

    /// Разворачивает теги, разбирает рецепты и добычу, генерацию мира.
    pub fn finish(mut self) -> Pack {
        // предметы из названий тоже существуют (блоки без моделей предметов в старых версиях)
        if self.legacy {
            self.pack.items.clear(); // в 1.12 моделей по id нет — не отсеиваем
        }
        self.resolve_item_tags();
        let mut recipes: Vec<(String, (String, Src))> = std::mem::take(&mut self.raw_recipes).into_iter().collect();
        recipes.sort_by(|a, b| a.0.cmp(&b.0));
        for (id, (text, src)) in recipes {
            match parse_json(&text) {
                Some(o) if o.is_object() => self.recipe(&id, &o, &src),
                _ => self.pack.skipped += 1,
            }
        }
        let mut loot: Vec<(String, (String, Src))> = std::mem::take(&mut self.raw_loot).into_iter().collect();
        loot.sort_by(|a, b| a.0.cmp(&b.0));
        for (id, (text, src)) in loot {
            let Some(o) = parse_json(&text) else {
                self.pack.skipped += 1;
                continue;
            };
            let view = loot_view(&o, &self.pack);
            if view.drops.is_empty() && view.entries.is_empty() {
                continue;
            }
            let source = self.pack.source_of(&Some(src.clone()));
            self.pack.loot.push(Loot { kind: loot_kind(&id, str_of(&o, "type")), id, drops: view.drops, entries: view.entries, rolls: view.rolls, source, src: Some(src) });
        }
        self.worldgen();
        self.trades();
        // предметы из результатов рецептов и тегов — для выбора в конструкторе
        let extra: Vec<String> = self.pack.recipes.iter().flat_map(|r| r.outputs.iter().filter(|o| !o.fluid).map(|o| o.item.clone())).collect();
        self.pack.items.extend(extra);
        self.pack
    }
}

fn spawn_rule(file_kind: &str, file: &str, cat: &str, s: &Value, src: &Src) -> SpawnRule {
    SpawnRule {
        file_kind: file_kind.into(),
        file: file.into(),
        category: cat.into(),
        weight: int_of(s.get("weight"), 1).max(0) as u32,
        min: group_of(s).0,
        max: group_of(s).1,
        src: Some(src.clone()),
    }
}

fn tag_value(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Object(_) => str_of(v, "id").map(str::to_string),
        _ => None,
    }
}

fn flatten(tag: &str, raw: &HashMap<String, BTreeSet<String>>, seen: &mut HashSet<String>, pack: &Pack) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    if !seen.insert(tag.to_string()) {
        return out;
    }
    for v in raw.get(tag).into_iter().flatten() {
        if let Some(t) = v.strip_prefix('#') {
            out.extend(flatten(&full(t), raw, seen, pack));
        } else {
            let id = full(v);
            if pack.exists(&id) {
                out.insert(id);
            }
        }
    }
    out
}

fn collect_biomes(e: Option<&Value>, out: &mut BTreeSet<String>) {
    match e {
        Some(Value::Array(a)) => a.iter().for_each(|x| collect_biomes(Some(x), out)),
        Some(Value::Object(o)) => {
            for (k, v) in o {
                match (k.as_str(), v) {
                    ("biome" | "biomes", Value::String(s)) => {
                        out.insert(s.clone());
                    }
                    ("preset", Value::String(p)) => {
                        out.insert(if p.contains("nether") { "#minecraft:is_nether".into() } else { "#minecraft:is_overworld".into() });
                    }
                    _ => collect_biomes(Some(v), out),
                }
            }
        }
        _ => {}
    }
}

fn guess_dimension(feature: &str) -> String {
    let p = path_of(feature);
    if p.contains("nether") {
        "minecraft:the_nether".into()
    } else if p.contains("end_") || p.contains("_end") {
        "minecraft:the_end".into()
    } else {
        "minecraft:overworld".into()
    }
}

/// Блоки рудоподобной фичи (состояния её целей, слои, жеоды); Some(размер жилы, 0 — неизвестен) или None — не руда.
pub fn ore_blocks(conf: &Value, out: &mut BTreeSet<String>) -> Option<u32> {
    let t = str_of(conf, "type").map(path_of).unwrap_or("");
    let config = conf.get("config").filter(|c| c.is_object()).unwrap_or(conf);
    if !(t.contains("ore") || t.contains("geode") || has_key(config, "targets", 0)) {
        return None;
    }
    states(config, out, 0);
    Some(int_of(config.get("size"), 0).max(0) as u32)
}
fn has_key(e: &Value, key: &str, depth: u32) -> bool {
    if depth > 6 {
        return false;
    }
    match e {
        Value::Object(o) => o.iter().any(|(k, v)| k == key || has_key(v, key, depth + 1)),
        Value::Array(a) => a.iter().any(|x| has_key(x, key, depth + 1)),
        _ => false,
    }
}
fn states(e: &Value, out: &mut BTreeSet<String>, depth: u32) {
    if depth > 8 {
        return;
    }
    match e {
        Value::Object(o) => {
            for (k, v) in o {
                if matches!(k.as_str(), "target" | "replaceable" | "cannot_replace" | "invalid_blocks") {
                    continue; // что заменяет, а не что ставит
                }
                if k == "Name" {
                    if let Some(s) = v.as_str() {
                        out.insert(full(s));
                    }
                } else if k == "state" && v.is_string() {
                    // 26.3+: состояние блока строкой "minecraft:diamond_ore"
                    if let Some(s) = v.as_str() {
                        out.insert(full(s.split('[').next().unwrap_or(s)));
                    }
                } else {
                    states(v, out, depth + 1);
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|x| states(x, out, depth + 1)),
        _ => {}
    }
}

/// Вертикальный якорь → абсолютная Y.
pub fn anchor(e: Option<&Value>, dim: [i32; 2]) -> i32 {
    match e {
        Some(Value::Number(n)) => n.as_i64().unwrap_or(dim[0] as i64) as i32,
        Some(o @ Value::Object(_)) => {
            if let Some(v) = o.get("absolute") {
                int_of(Some(v), 0) as i32
            } else if let Some(v) = o.get("above_bottom") {
                dim[0] + int_of(Some(v), 0) as i32
            } else if let Some(v) = o.get("below_top") {
                dim[1] - int_of(Some(v), 0) as i32
            } else {
                dim[0]
            }
        }
        _ => dim[0],
    }
}

pub struct Placement {
    pub per_chunk: f32,
    pub y: [i32; 2],
    pub shape: String,
}

/// Частота и высоты из `placement` (count × rarity, height_range); None — без высот (поверхность).
pub fn placement(p: &Value, hb: [i32; 2]) -> Option<Placement> {
    let mut per_chunk = 1.0f32;
    let mut y: Option<[i32; 2]> = None;
    let mut shape = "uniform".to_string();
    for m in arr_of(p, "placement") {
        match str_of(m, "type").map(path_of).unwrap_or("") {
            "count" | "count_on_every_layer" => per_chunk *= number(m.get("count"), 1.0).max(0.0),
            "rarity_filter" => per_chunk /= number(m.get("chance"), 1.0).max(1.0),
            "noise_based_count" => per_chunk *= number(m.get("noise_to_count_ratio"), 1.0).max(1.0) / 2.0,
            "height_range" => {
                let Some(h) = m.get("height").filter(|h| h.is_object()) else { continue };
                let ht = str_of(h, "type").map(path_of).unwrap_or("");
                if ht == "constant" || h.get("absolute").is_some() || h.get("above_bottom").is_some() || h.get("below_top").is_some() {
                    let v = anchor(Some(h.get("value").unwrap_or(h)), hb);
                    y = Some([v, v]);
                    shape = "uniform".into();
                } else {
                    let lo = anchor(h.get("min_inclusive"), hb);
                    let hi = anchor(h.get("max_inclusive"), hb);
                    y = Some([lo.min(hi), lo.max(hi)]);
                    shape = if ht.is_empty() { "uniform".into() } else { ht.to_string() };
                }
            }
            _ => {}
        }
    }
    y.map(|y| Placement { per_chunk, y, shape })
}

// ------------------------------------------------------------------------------------------- ингредиенты

/// Любая форма ингредиента любого загрузчика и версии; None — ничего понятного.
pub fn ingredient(e: &Value) -> Option<Ingredient> {
    match e {
        Value::Null => None,
        Value::String(s) => {
            let s = s.trim();
            if s.is_empty() {
                return None;
            }
            Some(Ingredient { options: vec![opt(s)], count: 1, fluid: false })
        }
        Value::Array(a) => {
            let mut opts: Vec<String> = Vec::new();
            let mut fluid = false;
            for x in a {
                if let Some(i) = ingredient(x) {
                    fluid |= i.fluid;
                    for o in i.options {
                        if !opts.contains(&o) {
                            opts.push(o);
                        }
                    }
                }
            }
            (!opts.is_empty()).then_some(Ingredient { options: opts, count: 1, fluid })
        }
        Value::Object(o) => {
            let count = int_of(o.get("count").or_else(|| o.get("amount")), 1).max(1) as u32;
            for fk in ["fluid", "fluidTag", "fluid_tag", "gas", "chemical", "infuse_type", "slurry", "pigment"] {
                if let Some(Value::String(id)) = o.get(fk) {
                    let tag = fk == "fluidTag" || fk == "fluid_tag" || id.starts_with('#');
                    let id = full(id.trim_start_matches('#'));
                    return Some(Ingredient {
                        options: vec![if tag { format!("#{id}") } else { id }],
                        count: int_of(o.get("amount"), 1000).max(1) as u32,
                        fluid: true,
                    });
                }
            }
            // 1.12.2 Forge: словарь руд
            if let (Some("forge:ore_dict"), Some(ore)) = (str_of(e, "type"), str_of(e, "ore")) {
                return Some(Ingredient { options: vec![format!("#ore:{ore}")], count, fluid: false });
            }
            if let Some(Value::String(i)) = o.get("item") {
                return Some(Ingredient { options: vec![full(i)], count, fluid: false });
            }
            if let Some(Value::String(t)) = o.get("tag") {
                return Some(Ingredient { options: vec![format!("#{}", full(t))], count, fluid: false });
            }
            if let (Some(Value::String(i)), false) = (o.get("id"), o.contains_key("type")) {
                return Some(Ingredient { options: vec![full(i)], count, fluid: false });
            }
            for k in ["ingredient", "items", "children", "base", "value", "item", "tag"] {
                let Some(n) = o.get(k) else { continue };
                if n.is_string() && (k == "item" || k == "tag") {
                    continue;
                }
                if k == "items" {
                    if let Some(s) = n.as_str() {
                        return Some(Ingredient { options: vec![opt(s)], count, fluid: false });
                    }
                }
                if let Some(i) = ingredient(n) {
                    let c = if i.fluid { i.count } else { count.max(i.count) };
                    return Some(Ingredient { options: i.options, count: c, fluid: i.fluid });
                }
            }
            None
        }
        _ => None,
    }
}

fn opt(s: &str) -> String {
    match s.strip_prefix('#') {
        Some(t) => format!("#{}", full(t)),
        None => full(s),
    }
}

/// Одинаковый ингредиент дважды (бесформенный: 3 доски) — одна строка с суммой.
fn add_in(list: &mut Vec<Ingredient>, x: Option<Ingredient>, times: u32) {
    let Some(x) = x else { return };
    if x.options.is_empty() {
        return;
    }
    if let Some(y) = list.iter_mut().find(|y| y.options == x.options && y.fluid == x.fluid) {
        y.count += x.count * times;
        return;
    }
    list.push(Ingredient { count: x.count * times, ..x });
}

const IN_KEYS: [&str; 21] = [
    "ingredients", "ingredient", "input", "inputs", "itemInput", "item_input", "itemInputs", "mainInput", "main_input", "extraInput", "extra_input",
    "secondaryInput", "inputSolid", "solidInput", "item", "base", "addition", "template", "catalyst", "input_items", "inputItems",
];
pub const OUT_KEYS: [&str; 14] = [
    "result", "results", "output", "outputs", "itemOutput", "item_output", "mainOutput", "main_output", "secondaryOutput", "secondary_output",
    "outputItem", "output_item", "secondaries", "outputs_items",
];

fn generic_inputs(o: &Value, list: &mut Vec<Ingredient>) {
    for k in IN_KEYS {
        let Some(e) = o.get(k) else { continue };
        if k == "item" && o.get("result").is_none() && o.get("output").is_none() && o.get("results").is_none() {
            continue;
        }
        let alternatives = matches!(k, "ingredient" | "base" | "addition" | "template");
        match e {
            Value::Array(a) if !alternatives => a.iter().for_each(|x| add_in(list, ingredient(x), 1)),
            _ => add_in(list, ingredient(e), 1),
        }
    }
}

fn outputs(o: &Value, out: &mut Vec<Out>) {
    for k in OUT_KEYS {
        if let Some(e) = o.get(k) {
            output(e, out, o, 1.0);
        }
    }
}

fn output(e: &Value, out: &mut Vec<Out>, recipe: &Value, chance: f32) {
    match e {
        Value::String(s) => {
            // 1.20.1 печь/камнерез: результат — строка, количество рядом
            if !s.is_empty() && !s.starts_with('#') {
                out.push(Out { item: full(s), count: int_of(recipe.get("count"), 1).max(1) as u32, chance, fluid: false });
            }
        }
        Value::Array(a) => a.iter().for_each(|x| output(x, out, recipe, chance)),
        Value::Object(o) => {
            let c = o.get("chance").and_then(Value::as_f64).map(|c| c as f32).unwrap_or(chance);
            if o.contains_key("output") && !o.contains_key("item") && !o.contains_key("id") {
                output(&o["output"], out, recipe, c);
                return;
            }
            let count_v = o.get("count").or_else(|| if o.contains_key("fluid") { None } else { o.get("amount") }).or_else(|| o.get("Count"));
            let count = int_of(count_v, 1).max(1) as u32;
            for fk in ["fluid", "gas", "chemical"] {
                if let Some(Value::String(f)) = o.get(fk) {
                    out.push(Out { item: full(f), count: int_of(o.get("amount"), 1000).max(1) as u32, chance: c, fluid: true });
                    return;
                }
            }
            let item = o.get("item").or_else(|| o.get("id")).or_else(|| o.get("result"));
            match item {
                Some(Value::String(s)) if !s.is_empty() && !s.starts_with('#') => out.push(Out { item: full(s), count, chance: c.clamp(0.0, 1.0), fluid: false }),
                Some(inner @ Value::Object(_)) => {
                    if let Some(s) = str_of(inner, "id").or_else(|| str_of(inner, "item")) {
                        let n = int_of(inner.get("count").or_else(|| inner.get("Count")), 1).max(1) as u32;
                        out.push(Out { item: full(s), count: count.max(n), chance: c.clamp(0.0, 1.0), fluid: false });
                    }
                }
                _ => {}
            }
        }
        _ => {}
    }
}

/// Где делается рецепт: ваниль и крупные моды машин; иначе блок мода, названный как тип.
fn station(kind: &str, pack: &Pack) -> Option<String> {
    const STATIONS: &[(&str, &str)] = &[
        ("minecraft:crafting_shaped", "minecraft:crafting_table"),
        ("minecraft:crafting_shapeless", "minecraft:crafting_table"),
        ("minecraft:crafting_transmute", "minecraft:crafting_table"),
        ("minecraft:smelting", "minecraft:furnace"),
        ("minecraft:blasting", "minecraft:blast_furnace"),
        ("minecraft:smoking", "minecraft:smoker"),
        ("minecraft:campfire_cooking", "minecraft:campfire"),
        ("minecraft:stonecutting", "minecraft:stonecutter"),
        ("minecraft:smithing_transform", "minecraft:smithing_table"),
        ("minecraft:smithing", "minecraft:smithing_table"),
        ("create:crushing", "create:crushing_wheel"),
        ("create:milling", "create:millstone"),
        ("create:pressing", "create:mechanical_press"),
        ("create:mixing", "create:mechanical_mixer"),
        ("create:compacting", "create:mechanical_press"),
        ("create:cutting", "create:mechanical_saw"),
        ("create:deploying", "create:deployer"),
        ("create:filling", "create:spout"),
        ("create:emptying", "create:item_drain"),
        ("create:splashing", "create:encased_fan"),
        ("create:haunting", "create:encased_fan"),
        ("create:mechanical_crafting", "create:mechanical_crafter"),
        ("create:sequenced_assembly", "create:deployer"),
        ("create:sandpaper_polishing", "create:sand_paper"),
        ("mekanism:crushing", "mekanism:crusher"),
        ("mekanism:enriching", "mekanism:enrichment_chamber"),
        ("mekanism:smelting", "mekanism:energized_smelter"),
        ("mekanism:combining", "mekanism:combiner"),
        ("mekanism:metallurgic_infusing", "mekanism:metallurgic_infuser"),
        ("mekanism:purifying", "mekanism:purification_chamber"),
        ("mekanism:injecting", "mekanism:chemical_injection_chamber"),
        ("mekanism:compressing", "mekanism:osmium_compressor"),
        ("mekanism:sawing", "mekanism:precision_sawmill"),
        ("mekanism:dissolution", "mekanism:chemical_dissolution_chamber"),
        ("mekanism:crystallizing", "mekanism:chemical_crystallizer"),
        ("mekanism:reaction", "mekanism:pressurized_reaction_chamber"),
        ("immersiveengineering:crusher", "immersiveengineering:crusher"),
        ("immersiveengineering:metal_press", "immersiveengineering:metal_press"),
        ("immersiveengineering:alloy", "immersiveengineering:alloybrick"),
        ("immersiveengineering:blast_furnace", "immersiveengineering:blastbrick"),
        ("ae2:inscriber", "ae2:inscriber"),
        ("ae2:charger", "ae2:charger"),
        ("farmersdelight:cooking", "farmersdelight:cooking_pot"),
        ("farmersdelight:cutting", "farmersdelight:cutting_board"),
        ("botania:mana_infusion", "botania:mana_pool"),
        ("botania:runic_altar", "botania:runic_altar"),
        ("botania:petal_apothecary", "botania:apothecary_default"),
    ];
    if let Some((_, s)) = STATIONS.iter().find(|(k, _)| *k == kind) {
        return (pack.items.is_empty() || pack.items.contains(*s)).then(|| s.to_string());
    }
    if pack.items.is_empty() {
        return None;
    }
    let (ns, p) = (namespace(kind), path_of(kind));
    let stem = p.strip_suffix("ing").unwrap_or(p);
    [format!("{ns}:{p}"), format!("{ns}:machine_{p}"), format!("{ns}:{stem}er"), format!("{ns}:{stem}or"), format!("{ns}:{stem}ing_machine"), format!("{ns}:{p}_machine")]
        .into_iter()
        .find(|c| pack.items.contains(c))
}

// ------------------------------------------------------------------------------------------- добыча

pub fn loot_kind(id: &str, ty: Option<&str>) -> String {
    let p = path_of(id);
    for (pre, k) in [("chests/", "chest"), ("entities/", "entity"), ("entity/", "entity"), ("blocks/", "block"), ("archaeology/", "archaeology"), ("gameplay/fishing", "fishing")] {
        if p.starts_with(pre) {
            return k.into();
        }
    }
    if let Some(t) = ty.map(path_of) {
        if matches!(t, "chest" | "entity" | "block" | "archaeology" | "fishing") {
            return t.into();
        }
    }
    if p.starts_with("gameplay/") { "gameplay".into() } else { "other".into() }
}

pub struct LootView {
    pub drops: Vec<Drop>,
    pub entries: Vec<LootEntry>,
    pub rolls: Vec<[f32; 2]>,
}

/// Разбор таблицы добычи: шанс каждого предмета (хотя бы раз за открытие) и прямые элементы пулов для редактора.
pub fn loot_view(o: &Value, pack: &Pack) -> LootView {
    let mut drops: Vec<(String, [f32; 4])> = Vec::new(); // [шанс, min, max, игрок]
    let mut entries_out = Vec::new();
    let mut rolls_out = Vec::new();
    for (pi, pool) in arr_of(o, "pools").iter().enumerate() {
        let r = range(pool.get("rolls"));
        rolls_out.push(r);
        let rolls = ((r[0] + r[1]) / 2.0).max(0.0);
        let pool_chance = chance_of(arr_of(pool, "conditions"));
        let pool_player = needs_player(arr_of(pool, "conditions"));
        let mut list: Vec<(Option<String>, f32, f32, f32, f32, bool)> = Vec::new(); // предмет, вес, шанс, min, max, игрок
        for (ei, e) in arr_of(pool, "entries").iter().enumerate() {
            let before = list.len();
            entry(e, &mut list, 1.0, false, pack);
            let ty = str_of(e, "type").map(full).unwrap_or_else(|| "minecraft:item".into());
            let kind = match path_of(&ty) {
                "item" => "item",
                "tag" => "tag",
                "empty" => "empty",
                _ => "nested",
            };
            let cnt = count(arr_of(e, "functions"));
            entries_out.push(LootEntry {
                pool: pi,
                entry: ei,
                kind: kind.into(),
                name: str_of(e, "name").map(full).unwrap_or_default(),
                weight: number(e.get("weight"), 1.0).max(0.0),
                min: cnt[0],
                max: cnt[1],
                player: list[before..].iter().any(|x| x.5) || pool_player,
            });
        }
        let total: f32 = list.iter().map(|x| x.1).sum();
        if total <= 0.0 {
            continue;
        }
        for (item, w, c, min, max, pl) in list {
            let Some(item) = item else { continue };
            let per_roll = (w / total * c * pool_chance).min(1.0);
            let once = 1.0 - (1.0 - per_roll).powf(rolls);
            let player = pl || pool_player;
            match drops.iter_mut().find(|d| d.0 == item) {
                Some(d) => {
                    d.1[0] = 1.0 - (1.0 - d.1[0]) * (1.0 - once);
                    d.1[1] = d.1[1].min(min);
                    d.1[2] = d.1[2].max(max);
                }
                None => drops.push((item, [once, min, max, if player { 1.0 } else { 0.0 }])),
            }
        }
    }
    LootView {
        drops: drops
            .into_iter()
            .filter(|(i, _)| pack.exists(i))
            .map(|(item, d)| Drop { item, chance: d[0].min(1.0), min: d[1].round().max(0.0) as u32, max: d[2].round().max(1.0) as u32, player: d[3] > 0.0 })
            .collect(),
        entries: entries_out,
        rolls: rolls_out,
    }
}

type LootRow = (Option<String>, f32, f32, f32, f32, bool);

fn entry(e: &Value, out: &mut Vec<LootRow>, chance: f32, player: bool, pack: &Pack) {
    if !e.is_object() {
        return;
    }
    let ty = str_of(e, "type").map(full).unwrap_or_else(|| "minecraft:item".into());
    let conds = arr_of(e, "conditions");
    let c = chance * chance_of(conds);
    let p = player || needs_player(conds);
    let weight = number(e.get("weight"), 1.0).max(0.0);
    match path_of(&ty) {
        "alternatives" => {
            // блок: сначала ветка шёлкового касания/ножниц, потом обычная — берём обычную
            let kids = arr_of(e, "children");
            let pick = kids.iter().find(|k| !needs_tool(k)).or_else(|| kids.last());
            if let Some(k) = pick {
                entry(k, out, c, p, pack);
            }
        }
        "group" | "sequence" => arr_of(e, "children").iter().for_each(|k| entry(k, out, c, p, pack)),
        "empty" => out.push((None, weight, c, 0.0, 0.0, p)),
        "item" => {
            let Some(name) = str_of(e, "name") else { return };
            let cnt = count(arr_of(e, "functions"));
            out.push((Some(full(name)), weight, c, cnt[0], cnt[1], p));
        }
        "tag" => {
            let Some(name) = str_of(e, "name") else { return };
            let items = pack.tag(&full(name));
            if items.is_empty() {
                return;
            }
            let cnt = count(arr_of(e, "functions"));
            let each = if bool_of(e, "expand") { weight } else { weight / items.len() as f32 };
            for it in items {
                out.push((Some(it), each, c, cnt[0], cnt[1], p));
            }
        }
        _ => out.push((None, weight, c, 0.0, 0.0, p)), // таблица внутри таблицы: бросок, который здесь ничего названного не даёт
    }
}

fn needs_tool(k: &Value) -> bool {
    arr_of(k, "conditions").iter().any(|c| str_of(c, "condition").map(path_of) == Some("match_tool"))
}
fn chance_of(conds: &[Value]) -> f32 {
    let mut c = 1.0f32;
    for o in conds {
        let t = str_of(o, "condition").map(path_of).unwrap_or("");
        if t.starts_with("random_chance") {
            let v = if o.get("chance").is_some() { number(o.get("chance"), 1.0) } else { number(o.get("unenchanted_chance"), 1.0) };
            c *= v.clamp(0.0, 1.0);
        } else if t == "table_bonus" {
            if let Some(first) = arr_of(o, "chances").first().and_then(Value::as_f64) {
                c *= first as f32;
            }
        }
    }
    c
}
fn needs_player(conds: &[Value]) -> bool {
    conds.iter().any(|c| str_of(c, "condition").map(path_of) == Some("killed_by_player"))
}
/// [min, max] из set_count (без него 1..1).
fn count(functions: &[Value]) -> [f32; 2] {
    let (mut min, mut max) = (1.0f32, 1.0f32);
    for f in functions {
        if str_of(f, "function").map(path_of) != Some("set_count") {
            continue;
        }
        let r = range(f.get("count"));
        if bool_of(f, "add") {
            min += r[0];
            max += r[1];
        } else {
            min = r[0];
            max = r[1];
        }
    }
    [min, max]
}

/// Название без кодов форматирования `§a`.
fn strip_format(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut skip = false;
    for c in s.chars() {
        if skip {
            skip = false;
            continue;
        }
        if c == '§' {
            skip = true;
            continue;
        }
        out.push(c);
    }
    out.trim().to_string()
}
