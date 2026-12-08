//! «Рецепты и баланс» Студии: модель данных сборки и правок автора, версии форматов Minecraft, помощники JSON.
//! Чистый Rust (serde_json), без Tauri — тесты гоняются и отдельно (docs/handoff/studio-recipes.md).
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

// ---------------------------------------------------------------------------------------------
// Версии и форматы
// ---------------------------------------------------------------------------------------------

/// Версия Minecraft кортежем: `1.20.1` → (1, 20, 1), `26.1` → (26, 1, 0).
pub type Ver = (u32, u32, u32);

pub fn parse_ver(text: &str) -> Ver {
    let mut it = text.trim().split(|c: char| c == '.' || c == '-' || c == ' ').map(|p| p.parse::<u32>().unwrap_or(0));
    (it.next().unwrap_or(1), it.next().unwrap_or(0), it.next().unwrap_or(0))
}

/// Где что лежит и как пишется в этой версии.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fmt {
    pub minecraft: String,
    #[serde(skip)]
    pub ver: Ver,
    /// `recipes` до 1.20.6, `recipe` с 1.21
    pub recipe_dir: &'static str,
    pub loot_dir: &'static str,
    pub item_tags_dir: &'static str,
    /// Папка настроенных фич (размер жилы): `worldgen/configured_feature`, с 26.3 — `worldgen/feature`
    #[serde(skip)]
    pub feature_dir: &'static str,
    /// Датапаки есть (1.13+)
    pub datapacks: bool,
    /// Результат `{"id": …}` вместо `{"item": …}` (1.20.5+)
    pub result_id: bool,
    /// Ингредиенты строками `"minecraft:stick"` / `"#c:rods"` (1.21.2+)
    pub plain_ingredients: bool,
    /// Руды правятся датапаком (placed_feature, 1.18+)
    pub ores: bool,
    /// Спавн мобов правится датапаком (biome JSON / модификаторы, 1.19+)
    pub spawns: bool,
    /// Торговля жителей — данными (26.1+)
    pub trades: bool,
}

impl Fmt {
    pub fn of(minecraft: &str) -> Self {
        let v = parse_ver(minecraft);
        let new_dirs = v >= (1, 21, 0);
        Fmt {
            minecraft: minecraft.to_string(),
            ver: v,
            recipe_dir: if new_dirs { "recipe" } else { "recipes" },
            loot_dir: if new_dirs { "loot_table" } else { "loot_tables" },
            item_tags_dir: if new_dirs { "tags/item" } else { "tags/items" },
            feature_dir: if v >= (26, 3, 0) { "worldgen/feature" } else { "worldgen/configured_feature" },
            datapacks: v >= (1, 13, 0),
            result_id: v >= (1, 20, 5),
            plain_ingredients: v >= (1, 21, 2),
            ores: v >= (1, 18, 0),
            spawns: v >= (1, 19, 0),
            trades: v >= (26, 1, 0),
        }
    }
    pub fn legacy(&self) -> bool {
        self.ver < (1, 13, 0)
    }

    /// pack.mcmeta: формат данных из version.json клиента (если известен), иначе по таблице.
    pub fn pack_mcmeta(&self, data_format: Option<(u32, u32)>, description: &str) -> Value {
        let (major, minor) = data_format.unwrap_or_else(|| (pack_format_table(self.ver), 0));
        let mut pack = Map::new();
        pack.insert("description".into(), Value::String(description.into()));
        pack.insert("pack_format".into(), major.into());
        // 1.21.9+: обязательны min_format/max_format (с минорной частью)
        if self.ver >= (1, 21, 9) || major >= 82 {
            pack.insert("min_format".into(), serde_json::json!([major, minor]));
            pack.insert("max_format".into(), serde_json::json!([major, minor]));
        }
        serde_json::json!({ "pack": pack })
    }
}

/// Формат данных датапака по версии, когда version.json недоступен.
pub fn pack_format_table(v: Ver) -> u32 {
    match v {
        _ if v >= (26, 1, 0) => 101,
        _ if v >= (1, 21, 11) => 94,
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
        _ if v >= (1, 15, 0) => 5,
        _ => 4,
    }
}

// ---------------------------------------------------------------------------------------------
// Данные сборки (что прочитали из JAR модов и датапаков)
// ---------------------------------------------------------------------------------------------

/// Откуда файл: корень (JAR мода, папка датапака) и путь внутри.
#[derive(Clone, Debug, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct Src {
    pub root: u16,
    pub entry: String,
}

/// Ингредиент: варианты (предметы или `#теги`), количество, жидкость.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Ingredient {
    pub options: Vec<String>,
    pub count: u32,
    pub fluid: bool,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Out {
    pub item: String,
    pub count: u32,
    pub chance: f32,
    pub fluid: bool,
}

/// Рецепт любого мода. Для верстака сохраняется раскладка (`pattern` + `key`) — по ней ищутся конфликты.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recipe {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    /// shaped | shapeless | smelting | blasting | smoking | campfire | stonecutting | smithing | machine
    pub group: String,
    pub inputs: Vec<Ingredient>,
    pub outputs: Vec<Out>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub station: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pattern: Vec<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub key: BTreeMap<String, Ingredient>,
    /// Мод или датапак, откуда рецепт
    pub source: String,
    #[serde(skip)]
    pub src: Option<Src>,
}

/// Строка таблицы добычи для редактора: прямой элемент пула (предмет или тег).
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LootEntry {
    pub pool: usize,
    pub entry: usize,
    /// item | tag | nested (alternatives, group, таблица внутри — только чтение)
    pub kind: String,
    pub name: String,
    pub weight: f32,
    pub min: f32,
    pub max: f32,
    pub player: bool,
}

/// Итог по предмету: шанс получить хотя бы раз за открытие сундука / убийство / блок.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Drop {
    pub item: String,
    pub chance: f32,
    pub min: u32,
    pub max: u32,
    pub player: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Loot {
    pub id: String,
    /// chest | entity | block | fishing | archaeology | gameplay | other
    pub kind: String,
    pub drops: Vec<Drop>,
    pub entries: Vec<LootEntry>,
    pub rolls: Vec<[f32; 2]>,
    pub source: String,
    #[serde(skip)]
    pub src: Option<Src>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ore {
    /// placed_feature
    pub id: String,
    pub blocks: Vec<String>,
    pub size: u32,
    pub per_chunk: f32,
    pub min_y: i32,
    pub max_y: i32,
    pub shape: String,
    pub dimension: String,
    pub biomes: usize,
    /// Биомы известны (из модификаторов/биомов), а не угаданы по имени
    pub known: bool,
    pub source: String,
    #[serde(skip)]
    pub src: Option<Src>,
    /// configured_feature отдельным файлом (размер жилы)
    #[serde(skip)]
    pub conf_src: Option<(String, Src)>,
}

/// Правило спавна: в каком файле (биом или модификатор) и с какими числами.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SpawnRule {
    /// biome | modifier
    pub file_kind: String,
    pub file: String,
    pub category: String,
    pub weight: u32,
    pub min: u32,
    pub max: u32,
    #[serde(skip)]
    pub src: Option<Src>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Spawn {
    pub entity: String,
    pub category: String,
    pub biomes: usize,
    pub weight_min: u32,
    pub weight_max: u32,
    pub group_min: u32,
    pub group_max: u32,
    pub rules: Vec<SpawnRule>,
}

/// Сделка жителя (26.1+: `villager_trade/…`).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trade {
    pub id: String,
    pub profession: String,
    pub level: u32,
    pub wants: Vec<(String, u32)>,
    pub gives: (String, u32),
    pub max_uses: u32,
    pub xp: u32,
    /// Есть ли функции/условия, которых простой редактор не показывает
    pub complex: bool,
    pub source: String,
    #[serde(skip)]
    pub src: Option<Src>,
}

/// Корень, из которого читали: ваниль, JAR мода, датапак, папка KubeJS.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Root {
    pub label: String,
    /// vanilla | mod | datapack | kubejs
    pub kind: String,
    #[serde(skip)]
    pub path: std::path::PathBuf,
    #[serde(skip)]
    pub jar: bool,
}

/// Всё прочитанное о сборке.
#[derive(Default)]
pub struct Pack {
    pub fmt: Option<Fmt>,
    pub roots: Vec<Root>,
    pub recipes: Vec<Recipe>,
    pub recipe_index: HashMap<String, usize>,
    pub tags: HashMap<String, BTreeSet<String>>,
    pub loot: Vec<Loot>,
    pub ores: Vec<Ore>,
    pub spawns: Vec<Spawn>,
    pub trades: Vec<Trade>,
    /// Торговые теги: `minecraft:farmer/level_1` → id сделок
    pub trade_tags: HashMap<String, Vec<String>>,
    pub trade_tag_src: HashMap<String, Src>,
    /// Предметы, о которых известно (модели, названия, рецепты)
    pub items: BTreeSet<String>,
    pub english: HashMap<String, String>,
    pub russian: HashMap<String, String>,
    /// Прочие строки языка целиком по ключу (`entity.minecraft.zombie`, `biome.…`, `tag.item.…`, `advancements.…`)
    pub lang_en: HashMap<String, String>,
    pub lang_ru: HashMap<String, String>,
    /// Ресурсы для иконок: `ns:items/x` | `ns:models/item/x` | `ns:textures/item/x` → корень
    pub assets: HashMap<String, u16>,
    /// Биомы: id → корень/файл (для правок спавна)
    pub biome_src: HashMap<String, Src>,
    pub files: usize,
    pub skipped: usize,
}

impl Pack {
    pub fn recipe(&self, id: &str) -> Option<&Recipe> {
        self.recipe_index.get(id).map(|&i| &self.recipes[i])
    }
    pub fn name(&self, id: &str) -> String {
        self.russian.get(id).or_else(|| self.english.get(id)).cloned().unwrap_or_else(|| pretty(id))
    }
    pub fn exists(&self, id: &str) -> bool {
        self.items.is_empty() || self.items.contains(id)
    }
    /// Предметы тега (`#ns:path` или `ns:path`), уже развёрнутые.
    pub fn tag(&self, tag: &str) -> BTreeSet<String> {
        self.tags.get(tag.trim_start_matches('#')).cloned().unwrap_or_default()
    }
    /// Варианты ингредиента — конкретными предметами (теги развёрнуты), не больше 256.
    pub fn expand(&self, options: &[String]) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for o in options {
            if let Some(t) = o.strip_prefix('#') {
                out.extend(self.tag(t).into_iter().take(256));
            } else {
                out.insert(o.clone());
            }
            if out.len() >= 256 {
                break;
            }
        }
        out
    }
    pub fn source_of(&self, src: &Option<Src>) -> String {
        src.as_ref().and_then(|s| self.roots.get(s.root as usize)).map(|r| r.label.clone()).unwrap_or_default()
    }
}

// ---------------------------------------------------------------------------------------------
// Правки автора («Изменения»): из них собираются датапак, скрипт KubeJS, настройки Almost Unified
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Spec {
    pub schema: u32,
    /// auto | worlds | global | kubejs
    pub target: String,
    pub recipes: Vec<NewRecipe>,
    /// id рецептов, которые убрать
    pub removed: Vec<String>,
    pub unify: Vec<UnifyRule>,
    pub loot: Vec<LootEdit>,
    pub ores: Vec<OreEdit>,
    pub spawns: Vec<SpawnEdit>,
    pub trades: Vec<TradeEdit>,
    /// Almost Unified: новый порядок модов (`modPriorities`); пусто — не менять
    pub au_priorities: Vec<String>,
    /// «Характеристики»: правки чисел предметов и мобов → патч агента VORDA Balance (`config/vorda/patches/studio.json`)
    pub stats: Vec<StatEdit>,
}

/// Правка одного числа. `param` — как у агента: `attr:<атрибут>@<слот>` (сумма модификаторов «прибавить»), `max_damage`,
/// `max_stack_size`; у моба — `attr:<атрибут>`. `from` — значение из снимка без патча: разошлось с игрой — агент строку
/// не ставит («устарел»).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct StatEdit {
    /// item | entity
    pub kind: String,
    pub id: String,
    pub param: String,
    pub from: Option<f64>,
    pub to: f64,
}

impl Spec {
    pub fn is_empty(&self) -> bool {
        self.recipes.is_empty()
            && self.removed.is_empty()
            && self.unify.is_empty()
            && self.loot.is_empty()
            && self.ores.is_empty()
            && self.spawns.is_empty()
            && self.trades.is_empty()
            && self.au_priorities.is_empty()
    }

    /// Пределы черновика — и своего, и пришедшего от друга в «Студии вдвоём»: правки там адресуются по ключам
    /// списков (`recipes[name]`, `loot[table]`…), дубль ключа сломал бы адресацию, а черновик больше 4 МБ ядро
    /// уже не прочтёт (молча получит пустой).
    pub fn check(&self) -> Result<(), String> {
        if !matches!(self.target.as_str(), "" | "auto" | "worlds" | "global" | "kubejs") {
            return Err("Непонятно, куда записать.".into());
        }
        let size = serde_json::to_vec(self).map(|v| v.len()).unwrap_or(usize::MAX);
        if size > DRAFT_LIMIT {
            return Err(format!("Черновик правок слишком большой ({:.1} МБ) — Студия хранит до 3 МБ. Примени часть правок в игре и начни новый.", size as f64 / 1048576.0));
        }
        fn once<'a>(what: &str, keys: impl Iterator<Item = &'a str>) -> Result<(), String> {
            let mut seen = HashSet::new();
            for k in keys {
                if !seen.insert(k) {
                    return Err(format!("{what} «{k}» в черновике дважды."));
                }
            }
            Ok(())
        }
        once("Рецепт", self.recipes.iter().map(|r| r.name.trim()))?;
        once("Материал", self.unify.iter().map(|u| u.material.as_str()))?;
        once("Таблица добычи", self.loot.iter().map(|l| l.table.as_str()))?;
        once("Руда", self.ores.iter().map(|o| o.feature.as_str()))?;
        once("Моб", self.spawns.iter().map(|s| s.entity.as_str()))?;
        once("Сделка", self.trades.iter().filter_map(|t| t.id.as_deref()))?;
        let keys: Vec<String> = self.stats.iter().map(|e| format!("{} {} {}", e.kind, e.id, e.param)).collect();
        once("Характеристика", keys.iter().map(String::as_str))?;
        if self.stats.len() > 2000 {
            return Err("Правок характеристик больше 2000 — примени часть и начни новый черновик.".into());
        }
        for e in &self.stats {
            let id_ok = e.id.split_once(':').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty()) && e.id.len() <= 200;
            let param_ok = matches!(e.param.as_str(), "max_damage" | "max_stack_size") || (e.param.starts_with("attr:") && e.param.len() <= 200);
            if !matches!(e.kind.as_str(), "item" | "entity") || !id_ok || !param_ok || !e.to.is_finite() || e.from.is_some_and(|f| !f.is_finite()) {
                return Err(format!("Непонятная правка характеристики «{} {}».", e.id, e.param));
            }
        }
        Ok(())
    }
}

/// Предел черновика (сериализованный JSON).
pub const DRAFT_LIMIT: usize = 3 << 20;

/// Свой рецепт. `kind`: shaped | shapeless | smelting | blasting | smoking | campfire | stonecutting | smithing |
/// create:pressing | create:crushing | create:milling | create:cutting | create:splashing | create:haunting | create:mixing.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct NewRecipe {
    /// Путь id в пространстве `vorda_studio` (латиница, цифры, `_`, `/`)
    pub name: String,
    pub kind: String,
    pub pattern: Vec<String>,
    /// Буква → предмет или `#тег`
    pub key: BTreeMap<String, String>,
    /// Бесформенный, печь, камнерез, машины: ингредиенты (для кузнечного стола — шаблон, основа, добавка)
    pub ingredients: Vec<String>,
    pub result: String,
    pub count: u32,
    pub experience: f32,
    pub time: u32,
    /// Рецепт, который этот заменяет (будет убран)
    pub replaces: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct UnifyRule {
    pub material: String,
    /// Главный предмет каждой формы: `ingots` → `minecraft:copper_ingot`
    pub main: BTreeMap<String, String>,
    /// Остальные предметы тех же форм — их рецепты и добыча ведут к главному
    pub others: Vec<String>,
    /// Выключить генерацию руд других модов этого материала
    pub disable_ores: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct LootEdit {
    pub table: String,
    pub entries: Vec<LootEntryEdit>,
    pub add: Vec<LootAdd>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct LootEntryEdit {
    pub pool: usize,
    pub entry: usize,
    pub weight: Option<f32>,
    pub min: Option<f32>,
    pub max: Option<f32>,
    pub remove: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct LootAdd {
    pub pool: usize,
    pub item: String,
    pub weight: f32,
    pub min: u32,
    pub max: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct OreEdit {
    pub feature: String,
    /// Новая частота, жил на чанк
    pub per_chunk: Option<f32>,
    pub min_y: Option<i32>,
    pub max_y: Option<i32>,
    pub size: Option<u32>,
    pub off: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct SpawnEdit {
    pub entity: String,
    pub weight: Option<u32>,
    pub min: Option<u32>,
    pub max: Option<u32>,
    pub off: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct TradeEdit {
    /// Существующая сделка (правка/удаление) или пусто — новая
    pub id: Option<String>,
    pub profession: String,
    pub level: u32,
    pub wants: String,
    pub wants_count: u32,
    pub gives: String,
    pub gives_count: u32,
    pub max_uses: u32,
    pub remove: bool,
}

impl TradeEdit {
    /// Сделка из сборки, которую правят или убирают. Новая — без id или с `new/…` (устойчивый ключ, чтобы
    /// «Студия вдвоём» правила её отдельно, а не весь список сделок).
    pub fn existing(&self) -> Option<&str> {
        self.id.as_deref().filter(|id| !id.starts_with("new/"))
    }
}

// ---------------------------------------------------------------------------------------------
// Помощники
// ---------------------------------------------------------------------------------------------

/// `iron_ingot` → `minecraft:iron_ingot`, строчными.
pub fn full(id: &str) -> String {
    let s = id.trim().to_lowercase();
    if s.contains(':') {
        s
    } else {
        format!("minecraft:{s}")
    }
}

pub fn namespace(id: &str) -> &str {
    id.split_once(':').map(|(a, _)| a).unwrap_or("minecraft")
}
pub fn path_of(id: &str) -> &str {
    id.split_once(':').map(|(_, b)| b).unwrap_or(id)
}

/// `minecraft:copper_ingot` → «Copper ingot» (когда нет названия из lang).
pub fn pretty(id: &str) -> String {
    let p = path_of(id.trim_start_matches('#'));
    let last = p.rsplit('/').next().unwrap_or(p).replace('_', " ");
    let mut c = last.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Годится как id ресурса Minecraft: `ns:path` из [a-z0-9_.-/].
pub fn valid_id(id: &str) -> bool {
    let Some((ns, p)) = id.split_once(':') else { return false };
    !ns.is_empty()
        && !p.is_empty()
        && id.len() <= 200
        && ns.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b))
        && p.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-/".contains(&b))
        && !p.split('/').any(|s| s.is_empty() || s == "." || s == "..")
}

/// Предмет или `#тег`.
pub fn valid_ingredient(s: &str) -> bool {
    valid_id(s.strip_prefix('#').unwrap_or(s))
}

pub fn str_of<'a>(o: &'a Value, k: &str) -> Option<&'a str> {
    o.get(k).and_then(Value::as_str)
}
pub fn arr_of<'a>(o: &'a Value, k: &str) -> &'a [Value] {
    o.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}
pub fn int_of(v: Option<&Value>, or: i64) -> i64 {
    match v {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f.round() as i64)).unwrap_or(or),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(or),
        _ => or,
    }
}
pub fn bool_of(o: &Value, k: &str) -> bool {
    o.get(k).and_then(Value::as_bool).unwrap_or(false)
}

/// Мобы биома: до 26.3 — `spawners`, с 26.3 — атрибут `minecraft:gameplay/natural_mob_spawns` (значение или {argument}).
pub fn biome_spawners(o: &Value) -> Option<&Value> {
    if let Some(s) = o.get("spawners") {
        return Some(s);
    }
    let a = o.get("attributes")?.get(NATURAL_SPAWNS)?;
    a.get("argument").unwrap_or(a).get("spawns_by_category")
}
pub fn biome_spawners_mut(o: &mut Value) -> Option<&mut Value> {
    if o.get("spawners").is_some() {
        return o.get_mut("spawners");
    }
    let a = o.get_mut("attributes")?.get_mut(NATURAL_SPAWNS)?;
    let a = if a.get("argument").is_some() { a.get_mut("argument")? } else { a };
    a.get_mut("spawns_by_category")
}
pub const NATURAL_SPAWNS: &str = "minecraft:gameplay/natural_mob_spawns";

/// Размер стаи: `minCount`/`maxCount` до 26.3, `count` (число или провайдер) с 26.3.
pub fn group_of(s: &Value) -> (u32, u32) {
    if s.get("minCount").is_none() && s.get("maxCount").is_none() {
        if let Some(c) = s.get("count") {
            let r = range(Some(c));
            return (r[0].max(0.0).round() as u32, r[1].max(0.0).round() as u32);
        }
    }
    (int_of(s.get("minCount"), 1).max(0) as u32, int_of(s.get("maxCount"), 1).max(0) as u32)
}

/// Числовой провайдер (лут, генерация): число, {min,max}, uniform, binomial {n,p}, constant {value} → [min, max].
pub fn range(e: Option<&Value>) -> [f32; 2] {
    let Some(e) = e else { return [1.0, 1.0] };
    match e {
        Value::Number(n) => {
            let v = n.as_f64().unwrap_or(1.0) as f32;
            [v, v]
        }
        Value::Object(o) => {
            if let Some(v) = o.get("value") {
                return range(Some(v));
            }
            if o.contains_key("n") && o.contains_key("p") {
                let n = number(o.get("n"), 0.0);
                return [0.0, n.max(0.0)];
            }
            for (a, b) in [("min", "max"), ("min_inclusive", "max_inclusive")] {
                if o.contains_key(a) || o.contains_key(b) {
                    let lo = if o.contains_key(a) { number(o.get(a), 0.0) } else { 0.0 };
                    let hi = if o.contains_key(b) { number(o.get(b), lo) } else { lo };
                    return [lo.min(hi), lo.max(hi)];
                }
            }
            if let Some(Value::Array(d)) = o.get("distribution") {
                let (mut lo, mut hi, mut any) = (f32::MAX, f32::MIN, false);
                for x in d {
                    let r = range(x.get("data"));
                    lo = lo.min(r[0]);
                    hi = hi.max(r[1]);
                    any = true;
                }
                return if any { [lo, hi] } else { [1.0, 1.0] };
            }
            if let Some(s) = o.get("source") {
                return range(Some(s));
            }
            [1.0, 1.0]
        }
        _ => [1.0, 1.0],
    }
}

/// Среднее числового провайдера.
pub fn number(e: Option<&Value>, or: f32) -> f32 {
    match e {
        None | Some(Value::Null) => or,
        Some(v) => {
            let r = range(Some(v));
            (r[0] + r[1]) / 2.0
        }
    }
}

/// Все строки внутри значения (строка, массив строк, вложенные массивы).
pub fn strings(v: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![v];
    while let Some(x) = stack.pop() {
        match x {
            Value::String(s) => out.push(s.clone()),
            Value::Array(a) => stack.extend(a.iter().rev()),
            _ => {}
        }
    }
    out
}

/// JSON без BOM и с комментариями `//` в начале строки (их пишут некоторые моды).
pub fn parse_json(text: &str) -> Option<Value> {
    let t = text.trim_start_matches('\u{feff}');
    serde_json::from_str(t).ok().or_else(|| {
        let cleaned: String = t.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        serde_json::from_str(&cleaned).ok()
    })
}
