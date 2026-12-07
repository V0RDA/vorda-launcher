//! Студия · квесты: справочник сборки по-русски — мобы, достижения, биомы, постройки, измерения, статистика и
//! названия предметов (русское и английское — для поиска).
//!
//! Источники подаются по порядку важности, от слабого к сильному: ваниль (`client.jar` + `ru_ru` из ассетов игры) →
//! JAR модов → `kubejs/assets|data` → ресурспак перевода Студии. Позднее перекрывает раннее. Читаются только нужные
//! файлы (`wants`): `assets/<ns>/lang/{ru_ru,en_us}.json`, достижения, таблицы добычи мобов, постройки, биомы,
//! измерения. Без zip и tauri — JAR читает склейка, тесты подают файлы сами.

use super::json::{self, obj};
use super::snbt::{Node, Val};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Версия формата справочника (кэш на диске сборки сбрасывается при смене).
pub const VERSION: u32 = 1;

#[derive(Default)]
pub struct Collector {
    ru: HashMap<String, String>,
    en: HashMap<String, String>,
    advancements: BTreeMap<String, Node>,
    mob_loot: HashSet<String>,
    structures: BTreeSet<String>,
    structure_tags: BTreeSet<String>,
    biomes: BTreeSet<String>,
    biome_tags: BTreeSet<String>,
    dimensions: BTreeSet<String>,
    /// Пространство имён → название мода (для фильтра «по моду»).
    pub mods: BTreeMap<String, String>,
    pub files: usize,
}

/// `data/<ns>/<rest>` или `assets/<ns>/<rest>` → (верх, ns, rest).
fn split(path: &str) -> Option<(&str, &str, &str)> {
    let mut it = path.splitn(3, '/');
    let top = it.next()?;
    let ns = it.next()?;
    let rest = it.next()?;
    if !matches!(top, "assets" | "data") || ns.is_empty() {
        return None;
    }
    Some((top, ns, rest))
}

const ADV_DIRS: &[&str] = &["advancements/", "advancement/"];
const MOB_LOOT: &[&str] = &["loot_tables/entities/", "loot_table/entities/"];

fn strip<'a>(rest: &'a str, dirs: &[&str], ext: &str) -> Option<&'a str> {
    dirs.iter()
        .find_map(|d| rest.strip_prefix(d))
        .and_then(|p| p.strip_suffix(ext))
        .filter(|p| !p.is_empty())
}

impl Collector {
    pub fn new() -> Collector {
        Collector::default()
    }

    /// Нужен ли файл (путь внутри JAR/папки: `assets/…` или `data/…`).
    pub fn wants(path: &str) -> bool {
        let Some((top, _, rest)) = split(path) else {
            return false;
        };
        if top == "assets" {
            return matches!(rest, "lang/ru_ru.json" | "lang/en_us.json");
        }
        if !rest.ends_with(".json") {
            return false;
        }
        ADV_DIRS.iter().any(|d| rest.starts_with(d) && !rest[d.len()..].starts_with("recipes/"))
            || MOB_LOOT.iter().any(|d| rest.starts_with(d))
            || rest.starts_with("worldgen/structure/")
            || rest.starts_with("worldgen/biome/")
            || rest.starts_with("tags/worldgen/biome/")
            || rest.starts_with("tags/worldgen/structure/")
            || rest.starts_with("dimension/")
    }

    /// Файл из JAR или папки. Для достижений и таблиц важен только путь, содержимое разбирается лишь у достижений и языков.
    pub fn add(&mut self, path: &str, text: &str) {
        let Some((top, ns, rest)) = split(path) else {
            return;
        };
        self.files += 1;
        if top == "assets" {
            match rest {
                "lang/ru_ru.json" => self.lang(text, true),
                "lang/en_us.json" => self.lang(text, false),
                _ => {}
            }
            return;
        }
        if let Some(p) = strip(rest, ADV_DIRS, ".json") {
            if !p.starts_with("recipes/") {
                if let Ok(n) = json::parse(text) {
                    if n.is_compound() {
                        self.advancements.insert(format!("{ns}:{p}"), n);
                    }
                }
            }
        } else if let Some(p) = strip(rest, MOB_LOOT, ".json") {
            self.mob_loot.insert(format!("{ns}:{p}"));
        } else if let Some(p) = strip(rest, &["worldgen/structure/"], ".json") {
            self.structures.insert(format!("{ns}:{p}"));
        } else if let Some(p) = strip(rest, &["worldgen/biome/"], ".json") {
            self.biomes.insert(format!("{ns}:{p}"));
        } else if let Some(p) = strip(rest, &["tags/worldgen/biome/"], ".json") {
            self.biome_tags.insert(format!("#{ns}:{p}"));
        } else if let Some(p) = strip(rest, &["tags/worldgen/structure/"], ".json") {
            self.structure_tags.insert(format!("#{ns}:{p}"));
        } else if let Some(p) = strip(rest, &["dimension/"], ".json") {
            self.dimensions.insert(format!("{ns}:{p}"));
        }
    }

    /// Языковой файл; `ru` — русский. Позднее перекрывает раннее.
    pub fn lang(&mut self, text: &str, ru: bool) {
        let Ok(n) = json::parse(text) else {
            return;
        };
        let map = if ru { &mut self.ru } else { &mut self.en };
        if let Val::Compound { entries, .. } = &n.val {
            for e in entries {
                if let Some(v) = e.node.as_str() {
                    let clean = strip_format(v);
                    if !clean.trim().is_empty() {
                        map.insert(e.key.clone(), clean);
                    }
                }
            }
        }
    }

    fn tr(&self, key: &str) -> (Option<&str>, Option<&str>) {
        (
            self.ru.get(key).map(String::as_str),
            self.en.get(key).map(String::as_str),
        )
    }

    /// Русское название по ключу, иначе английское, иначе запасное.
    fn name_of(&self, keys: &[String], fallback: &str) -> (String, String) {
        let ru = keys.iter().find_map(|k| self.ru.get(k)).cloned();
        let en = keys.iter().find_map(|k| self.en.get(k)).cloned();
        let shown = ru.clone().or_else(|| en.clone()).unwrap_or_else(|| fallback.to_string());
        (shown, en.unwrap_or_else(|| fallback.to_string()))
    }

    // ------------------------------------------------------------------------------------- итог

    pub fn finish(&self) -> Node {
        let mut items = Vec::new();
        let mut seen = HashSet::new();
        // список — по английскому из client.jar и модов: `ru_ru` из ассетов игры бывает новее версии сборки
        let mut keys: Vec<&String> = self.en.keys().collect();
        keys.sort();
        for k in keys {
            let Some(id) = item_key(k) else { continue };
            if !seen.insert(id.clone()) {
                continue;
            }
            let (ru, en) = (self.item_lang(&id, true), self.item_lang(&id, false));
            items.push(Node::list(vec![
                Node::str(&id),
                Node::str(ru.unwrap_or("")),
                Node::str(en.unwrap_or("")),
            ]));
        }
        obj()
            .n("version", VERSION as f64)
            .v("items", Node::list(items))
            .v("entities", Node::list(self.entities()))
            .v("advancements", Node::list(self.advancements()))
            .v("biomes", Node::list(self.biomes()))
            .v("structures", Node::list(self.structures()))
            .v("dimensions", Node::list(self.dimensions()))
            .v("stats", Node::list(self.stats()))
            .v("mods", {
                let mut m = Node::compound();
                for (k, v) in &self.mods {
                    m.set(k, Node::str(v));
                }
                m
            })
            .done()
    }

    fn item_lang(&self, id: &str, ru: bool) -> Option<&str> {
        let (ns, p) = id.split_once(':')?;
        let map = if ru { &self.ru } else { &self.en };
        map.get(&format!("item.{ns}.{p}"))
            .or_else(|| map.get(&format!("block.{ns}.{p}")))
            .map(String::as_str)
    }

    fn entry(id: &str, name: &str, en: &str) -> super::json::Obj {
        let (ns, _) = id.trim_start_matches('#').split_once(':').unwrap_or(("minecraft", id));
        obj().s("id", id).s("name", name).s("en", en).s("mod", ns)
    }

    /// Мобы: есть `entity.<ns>.<имя>` и яйцо призыва или таблица добычи моба (так отсеиваются стрелы, лодки, вагонетки).
    fn entities(&self) -> Vec<Node> {
        let mut ids = BTreeSet::new();
        for k in self.en.keys() {
            let Some(rest) = k.strip_prefix("entity.") else { continue };
            let mut it = rest.split('.');
            let (Some(ns), Some(p), None) = (it.next(), it.next(), it.next()) else {
                continue;
            };
            ids.insert(format!("{ns}:{p}"));
        }
        let mut out = Vec::new();
        for id in ids {
            let (ns, p) = id.split_once(':').unwrap();
            let egg = format!("{ns}:{p}_spawn_egg");
            let has_egg = self.item_lang(&egg, false).is_some();
            let boss = BOSS_ICONS.iter().find(|b| b.0 == id).map(|b| b.1);
            if !(has_egg || boss.is_some() || self.mob_loot.contains(&id)) {
                continue;
            }
            if NOT_MOBS.contains(&id.as_str()) {
                continue;
            }
            let (name, en) = self.name_of(&[format!("entity.{ns}.{p}")], &pretty(&id));
            let icon = if has_egg { egg } else { boss.unwrap_or("").to_string() };
            out.push(Self::entry(&id, &name, &en).s("icon", &icon).done());
        }
        out
    }

    /// Достижения с `display` (рецептные и скрытые служебные без вида — не нужны автору).
    fn advancements(&self) -> Vec<Node> {
        let mut out = Vec::new();
        for (id, a) in &self.advancements {
            let Some(d) = a.get("display").filter(|d| d.is_compound()) else {
                continue;
            };
            let (title, title_en) = self.text(d.get("title"));
            if title.is_empty() {
                continue;
            }
            let (desc, _) = self.text(d.get("description"));
            let icon = d
                .get("icon")
                .and_then(|i| i.str_at("item").or_else(|| i.str_at("id")))
                .unwrap_or("");
            // вкладка — название корня цепочки
            let mut root = id.clone();
            let mut guard = 0;
            while let Some(p) = self.advancements.get(&root).and_then(|a| a.str_at("parent")) {
                if guard > 64 || !self.advancements.contains_key(p) {
                    break;
                }
                root = p.to_string();
                guard += 1;
            }
            let tab = self
                .advancements
                .get(&root)
                .and_then(|r| r.get("display"))
                .map(|d| self.text(d.get("title")).0)
                .unwrap_or_default();
            let criteria: Vec<String> = a.get("criteria").map(|c| c.entries().iter().map(|e| e.key.clone()).collect()).unwrap_or_default();
            out.push(
                Self::entry(id, &title, &title_en)
                    .s("desc", &desc)
                    .s("icon", icon)
                    .s("tab", &tab)
                    .s("frame", d.str_at("frame").unwrap_or("task"))
                    .b("hidden", d.bool_at("hidden").unwrap_or(false))
                    .so("parent", a.str_at("parent"))
                    .strs("criteria", &criteria)
                    .done(),
            );
        }
        out
    }

    /// Текст JSON-компонента: строка, `{text}`, `{translate, fallback}`, список — по-русски и по-английски.
    fn text(&self, n: Option<&Node>) -> (String, String) {
        fn walk(c: &Collector, n: &Node, ru: bool, out: &mut String) {
            match &n.val {
                Val::Compound { .. } => {
                    if let Some(k) = n.str_at("translate") {
                        let (r, e) = c.tr(k);
                        let v = if ru { r.or(e) } else { e };
                        out.push_str(v.or(n.str_at("fallback")).unwrap_or(k));
                    } else if let Some(t) = n.str_at("text") {
                        out.push_str(t);
                    }
                    for x in n.list_at("extra") {
                        walk(c, x, ru, out);
                    }
                }
                Val::List { .. } => n.items().into_iter().for_each(|x| walk(c, x, ru, out)),
                _ => {
                    if let Some(s) = n.as_str() {
                        out.push_str(s);
                    }
                }
            }
        }
        let Some(n) = n else {
            return (String::new(), String::new());
        };
        let (mut ru, mut en) = (String::new(), String::new());
        walk(self, n, true, &mut ru);
        walk(self, n, false, &mut en);
        (strip_format(&ru), strip_format(&en))
    }

    fn biomes(&self) -> Vec<Node> {
        let mut ids: BTreeSet<String> = self.biomes.clone();
        for k in self.en.keys() {
            if let Some(rest) = k.strip_prefix("biome.") {
                let mut it = rest.split('.');
                if let (Some(ns), Some(p), None) = (it.next(), it.next(), it.next()) {
                    ids.insert(format!("{ns}:{p}"));
                }
            }
        }
        let mut out = Vec::new();
        for id in ids {
            let (ns, p) = id.split_once(':').unwrap();
            let (name, en) = self.name_of(&[format!("biome.{ns}.{p}")], &pretty(&id));
            out.push(Self::entry(&id, &name, &en).done());
        }
        for tag in &self.biome_tags {
            let fallback = format!("Группа биомов: {}", pretty(tag));
            let name = BIOME_TAGS.iter().find(|t| t.0 == tag).map(|t| t.1.to_string()).unwrap_or(fallback);
            out.push(Self::entry(tag, &name, &pretty(tag)).b("tag", true).done());
        }
        out
    }

    fn structures(&self) -> Vec<Node> {
        let mut out = Vec::new();
        for id in &self.structures {
            let (ns, p) = id.split_once(':').unwrap();
            let fallback = STRUCTURES.iter().find(|s| s.0 == id).map(|s| s.1.to_string()).unwrap_or_else(|| pretty(id));
            let (name, en) = self.name_of(&[format!("structure.{ns}.{p}"), format!("{ns}.structure.{p}")], &fallback);
            out.push(Self::entry(id, &name, &en).done());
        }
        for tag in &self.structure_tags {
            out.push(Self::entry(tag, &format!("Группа построек: {}", pretty(tag)), &pretty(tag)).b("tag", true).done());
        }
        out
    }

    fn dimensions(&self) -> Vec<Node> {
        let mut ids: BTreeSet<String> = DIMENSIONS.iter().map(|d| d.0.to_string()).collect();
        ids.extend(self.dimensions.iter().cloned());
        ids.into_iter()
            .map(|id| {
                let (ns, p) = id.split_once(':').unwrap();
                let fallback = DIMENSIONS.iter().find(|d| d.0 == id).map(|d| d.1.to_string()).unwrap_or_else(|| pretty(&id));
                let keys = [format!("dimension.{ns}.{p}"), format!("{ns}.dimension.{p}"), format!("dimension.{ns}.{p}.name")];
                let (name, en) = if DIMENSIONS.iter().any(|d| d.0 == id) {
                    (fallback.clone(), pretty(&id))
                } else {
                    self.name_of(&keys, &fallback)
                };
                Self::entry(&id, &name, &en).done()
            })
            .collect()
    }

    /// Статистика FTB (`stat`) — «свои» счётчики игры: `stat.<ns>.<имя>`.
    fn stats(&self) -> Vec<Node> {
        let mut ids = BTreeSet::new();
        for k in self.en.keys() {
            if let Some(rest) = k.strip_prefix("stat.") {
                let mut it = rest.split('.');
                if let (Some(ns), Some(p), None) = (it.next(), it.next(), it.next()) {
                    ids.insert(format!("{ns}:{p}"));
                }
            }
        }
        ids.into_iter()
            .map(|id| {
                let (ns, p) = id.split_once(':').unwrap();
                let (name, en) = self.name_of(&[format!("stat.{ns}.{p}")], &pretty(&id));
                let unit = if p.ends_with("_one_cm") {
                    "cm"
                } else if p.contains("time") || p == "play_one_minute" {
                    "ticks"
                } else {
                    ""
                };
                Self::entry(&id, &name, &en).s("unit", unit).done()
            })
            .collect()
    }
}

/// `item.ns.path` / `block.ns.path` → `ns:path` (без подключей вроде `.desc`).
fn item_key(k: &str) -> Option<String> {
    let rest = k.strip_prefix("item.").or_else(|| k.strip_prefix("block."))?;
    let mut it = rest.split('.');
    let (Some(ns), Some(p), None) = (it.next(), it.next(), it.next()) else {
        return None;
    };
    (!ns.is_empty() && !p.is_empty()).then(|| format!("{ns}:{p}"))
}

/// Коды форматирования `§x` / `&x` прочь.
pub fn strip_format(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '§' {
            it.next();
            continue;
        }
        out.push(c);
    }
    out.trim().to_string()
}

/// Запасное английское имя из id: `minecraft:village_plains` → «Village Plains».
pub fn pretty(id: &str) -> String {
    let p = id.trim_start_matches('#').rsplit([':', '/']).next().unwrap_or(id);
    p.split(['_', '-', '.'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Мобы без яйца призыва — иконкой берём их голову или добычу.
const BOSS_ICONS: &[(&str, &str)] = &[
    ("minecraft:ender_dragon", "minecraft:dragon_head"),
    ("minecraft:wither", "minecraft:nether_star"),
    ("minecraft:giant", "minecraft:zombie_head"),
    ("minecraft:illusioner", "minecraft:bow"),
];

/// Сущности с таблицей добычи, которые не мобы.
const NOT_MOBS: &[&str] = &["minecraft:armor_stand", "minecraft:player"];

/// Измерения ванили (у них нет ключей перевода).
const DIMENSIONS: &[(&str, &str)] = &[
    ("minecraft:overworld", "Верхний мир"),
    ("minecraft:the_nether", "Незер"),
    ("minecraft:the_end", "Энд"),
];

/// Постройки ванили по-русски (у них нет ключей перевода).
const STRUCTURES: &[(&str, &str)] = &[
    ("minecraft:ancient_city", "Древний город"),
    ("minecraft:bastion_remnant", "Остатки бастиона"),
    ("minecraft:buried_treasure", "Зарытое сокровище"),
    ("minecraft:desert_pyramid", "Пустынный храм"),
    ("minecraft:end_city", "Город Энда"),
    ("minecraft:fortress", "Крепость Незера"),
    ("minecraft:igloo", "Иглу"),
    ("minecraft:jungle_pyramid", "Храм в джунглях"),
    ("minecraft:mansion", "Лесной особняк"),
    ("minecraft:mineshaft", "Заброшенная шахта"),
    ("minecraft:mineshaft_mesa", "Заброшенная шахта в пустошах"),
    ("minecraft:monument", "Подводная крепость"),
    ("minecraft:nether_fossil", "Окаменелость в Незере"),
    ("minecraft:ocean_ruin_cold", "Подводные руины (холодный океан)"),
    ("minecraft:ocean_ruin_warm", "Подводные руины (тёплый океан)"),
    ("minecraft:pillager_outpost", "Аванпост разбойников"),
    ("minecraft:ruined_portal", "Разрушенный портал"),
    ("minecraft:ruined_portal_desert", "Разрушенный портал (пустыня)"),
    ("minecraft:ruined_portal_jungle", "Разрушенный портал (джунгли)"),
    ("minecraft:ruined_portal_mountain", "Разрушенный портал (горы)"),
    ("minecraft:ruined_portal_nether", "Разрушенный портал (Незер)"),
    ("minecraft:ruined_portal_ocean", "Разрушенный портал (океан)"),
    ("minecraft:ruined_portal_swamp", "Разрушенный портал (болото)"),
    ("minecraft:shipwreck", "Затонувший корабль"),
    ("minecraft:shipwreck_beached", "Корабль на берегу"),
    ("minecraft:stronghold", "Крепость с порталом в Энд"),
    ("minecraft:swamp_hut", "Хижина ведьмы"),
    ("minecraft:trail_ruins", "Руины древней тропы"),
    ("minecraft:trial_chambers", "Испытательные залы"),
    ("minecraft:village_desert", "Деревня (пустыня)"),
    ("minecraft:village_plains", "Деревня (равнины)"),
    ("minecraft:village_savanna", "Деревня (саванна)"),
    ("minecraft:village_snowy", "Деревня (снега)"),
    ("minecraft:village_taiga", "Деревня (тайга)"),
];

/// Частые группы биомов ванили.
const BIOME_TAGS: &[(&str, &str)] = &[
    ("#minecraft:is_overworld", "Любой биом Верхнего мира"),
    ("#minecraft:is_nether", "Любой биом Незера"),
    ("#minecraft:is_end", "Любой биом Энда"),
    ("#minecraft:is_forest", "Любой лес"),
    ("#minecraft:is_taiga", "Любая тайга"),
    ("#minecraft:is_jungle", "Любые джунгли"),
    ("#minecraft:is_savanna", "Любая саванна"),
    ("#minecraft:is_badlands", "Любые пустоши"),
    ("#minecraft:is_mountain", "Любые горы"),
    ("#minecraft:is_hill", "Любые холмы"),
    ("#minecraft:is_beach", "Любой пляж"),
    ("#minecraft:is_river", "Любая река"),
    ("#minecraft:is_ocean", "Любой океан"),
    ("#minecraft:is_deep_ocean", "Любой глубокий океан"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Collector {
        let mut c = Collector::new();
        c.add("assets/minecraft/lang/en_us.json", r#"{"entity.minecraft.zombie":"Zombie","item.minecraft.zombie_spawn_egg":"Zombie Spawn Egg","entity.minecraft.arrow":"Arrow","entity.minecraft.ender_dragon":"Ender Dragon","biome.minecraft.plains":"Plains","stat.minecraft.walk_one_cm":"Distance Walked","stat.minecraft.jump":"Jumps","advancements.story.root.title":"Minecraft","advancements.story.mine_stone.title":"Stone Age","advancements.story.mine_stone.description":"Mine Stone with your new Pickaxe","block.minecraft.stone":"Stone"}"#);
        c.add("assets/minecraft/lang/ru_ru.json", r#"{"entity.minecraft.zombie":"Зомби","entity.minecraft.ender_dragon":"Эндер-дракон","biome.minecraft.plains":"Равнины","stat.minecraft.walk_one_cm":"Преодолено пешком","advancements.story.root.title":"Minecraft","advancements.story.mine_stone.title":"Каменный век","advancements.story.mine_stone.description":"Добудьте камень новой киркой","block.minecraft.stone":"§7Камень"}"#);
        c.add("data/minecraft/advancements/story/root.json", r#"{"display":{"title":{"translate":"advancements.story.root.title"},"icon":{"item":"minecraft:grass_block"}},"criteria":{"crafting_table":{}}}"#);
        c.add("data/minecraft/advancements/story/mine_stone.json", r#"{"parent":"minecraft:story/root","display":{"title":{"translate":"advancements.story.mine_stone.title"},"description":{"translate":"advancements.story.mine_stone.description"},"icon":{"item":"minecraft:wooden_pickaxe"}},"criteria":{"get_stone":{}}}"#);
        c.add("data/minecraft/advancements/recipes/misc/x.json", r#"{"criteria":{}}"#);
        c.add("data/minecraft/loot_tables/entities/ender_dragon.json", "{}");
        c.add("data/minecraft/worldgen/structure/village_plains.json", "{}");
        c.add("data/farmersdelight/worldgen/structure/fd_abandoned_mineshaft.json", "{}");
        c.add("data/minecraft/tags/worldgen/biome/is_forest.json", "{}");
        // мод перекрывает ваниль, перевод автора — мод
        c.add("assets/farmersdelight/lang/en_us.json", r#"{"entity.farmersdelight.rotten_tomato":"Rotten Tomato","item.farmersdelight.tomato":"Tomato"}"#);
        c.add("assets/farmersdelight/lang/ru_ru.json", r#"{"item.farmersdelight.tomato":"Помидор"}"#);
        c
    }

    #[test]
    fn names_are_russian_with_english_fallback() {
        let r = sample().finish();
        let find = |list: &str, id: &str| r.list_at(list).into_iter().find(|n| n.str_at("id") == Some(id)).cloned();
        let z = find("entities", "minecraft:zombie").unwrap();
        assert_eq!((z.str_at("name"), z.str_at("en"), z.str_at("icon")), (Some("Зомби"), Some("Zombie"), Some("minecraft:zombie_spawn_egg")));
        assert_eq!(find("entities", "minecraft:ender_dragon").unwrap().str_at("icon"), Some("minecraft:dragon_head"));
        assert!(find("entities", "minecraft:arrow").is_none(), "стрела — не моб");
        assert!(find("entities", "farmersdelight:rotten_tomato").is_none(), "снаряд мода без яйца и добычи — не моб");
        let a = find("advancements", "minecraft:story/mine_stone").unwrap();
        assert_eq!(a.str_at("name"), Some("Каменный век"));
        assert_eq!(a.str_at("desc"), Some("Добудьте камень новой киркой"));
        assert_eq!(a.str_at("tab"), Some("Minecraft"));
        assert_eq!(a.str_at("icon"), Some("minecraft:wooden_pickaxe"));
        assert_eq!(a.strings_at("criteria").unwrap(), ["get_stone"]);
        assert!(find("advancements", "minecraft:recipes/misc/x").is_none());
        assert_eq!(find("biomes", "minecraft:plains").unwrap().str_at("name"), Some("Равнины"));
        assert_eq!(find("biomes", "#minecraft:is_forest").unwrap().str_at("name"), Some("Любой лес"));
        assert_eq!(find("structures", "minecraft:village_plains").unwrap().str_at("name"), Some("Деревня (равнины)"));
        assert_eq!(find("structures", "farmersdelight:fd_abandoned_mineshaft").unwrap().str_at("mod"), Some("farmersdelight"));
        assert_eq!(find("dimensions", "minecraft:the_nether").unwrap().str_at("name"), Some("Незер"));
        let s = find("stats", "minecraft:walk_one_cm").unwrap();
        assert_eq!((s.str_at("name"), s.str_at("unit")), (Some("Преодолено пешком"), Some("cm")));
        assert_eq!(find("stats", "minecraft:jump").unwrap().str_at("name"), Some("Jumps"));
        let items: Vec<Vec<String>> = r.list_at("items").iter().map(|i| i.items().iter().map(|x| x.as_str().unwrap().to_string()).collect()).collect();
        assert!(items.contains(&vec!["minecraft:stone".into(), "Камень".into(), "Stone".into()]), "{items:?}");
        assert!(items.contains(&vec!["farmersdelight:tomato".into(), "Помидор".into(), "Tomato".into()]));
    }

    #[test]
    fn wants_only_what_it_reads() {
        assert!(Collector::wants("assets/create/lang/ru_ru.json"));
        assert!(!Collector::wants("assets/create/lang/de_de.json"));
        assert!(Collector::wants("data/create/advancements/root.json"));
        assert!(Collector::wants("data/minecraft/advancement/story/root.json"));
        assert!(!Collector::wants("data/minecraft/advancements/recipes/misc/bread.json"));
        assert!(Collector::wants("data/minecraft/loot_tables/entities/zombie.json"));
        assert!(!Collector::wants("data/minecraft/loot_tables/chests/igloo.json"));
        assert!(Collector::wants("data/minecraft/worldgen/structure/igloo.json"));
        assert!(!Collector::wants("data/minecraft/recipes/bread.json"));
        assert_eq!(pretty("farmersdelight:fd_abandoned_mineshaft"), "Fd Abandoned Mineshaft");
    }
}
