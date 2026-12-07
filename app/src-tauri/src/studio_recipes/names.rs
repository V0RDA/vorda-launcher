//! Русские названия всего, что показывает Студия: предметы, мобы, биомы, измерения, таблицы добычи, руды, теги,
//! профессии. Источники по порядку: ru_ru игры и модов (ванильный — из ассетов лаунчера), свой словарь, перевод
//! по словам; если не вышло — аккуратное английское из id (без префиксов мода вроде «fd_»).
//! Переиспользуется квестами: `studio_recipes::names_for(layout, slug, kind, ids)`.
use super::data::*;

/// Вид названия: item | entity | biome | dimension | loot | feature | tag | profession | structure | advancement.
pub fn display(p: &Pack, kind: &str, id: &str) -> String {
    match kind {
        "entity" => entity(p, id),
        "biome" => biome(p, id),
        "dimension" => dimension(p, id),
        "loot" => loot(p, id, ""),
        "feature" => feature(p, id, &[]),
        "tag" => tag(p, id),
        "profession" => profession(p, id),
        "structure" => structure(p, id),
        "advancement" => advancement(p, id).0,
        _ if id.starts_with('#') => tag(p, id),
        _ => p.name(id),
    }
}

/// Строка языка: русская, иначе английская.
pub fn lang(p: &Pack, key: &str) -> Option<String> {
    p.lang_ru.get(key).or_else(|| p.lang_en.get(key)).cloned()
}

fn dotted(prefix: &str, id: &str) -> String {
    format!("{prefix}.{}.{}", namespace(id), path_of(id).replace('/', "."))
}

pub fn entity(p: &Pack, id: &str) -> String {
    lang(p, &dotted("entity", id)).unwrap_or_else(|| words(path_of(id)))
}

pub fn biome(p: &Pack, id: &str) -> String {
    lang(p, &dotted("biome", id)).unwrap_or_else(|| words(path_of(id)))
}

pub fn dimension(p: &Pack, id: &str) -> String {
    match full(id).as_str() {
        "minecraft:overworld" => "Верхний мир".into(),
        "minecraft:the_nether" => "Незер".into(),
        "minecraft:the_end" => "Край".into(),
        _ => lang(p, &dotted("dimension", id)).unwrap_or_else(|| words(path_of(id))),
    }
}

/// Профессия жителя: `entity.minecraft.villager.farmer` (у модов — `entity.<ns>.villager.<x>` или `…villager.<ns>.<x>`).
pub fn profession(p: &Pack, id: &str) -> String {
    let (ns, path) = (namespace(id), path_of(id));
    [format!("entity.minecraft.villager.{path}"), format!("entity.{ns}.villager.{path}"), format!("entity.minecraft.villager.{ns}.{path}")]
        .iter()
        .find_map(|k| lang(p, k))
        .unwrap_or_else(|| words(path))
}

pub fn structure(p: &Pack, id: &str) -> String {
    let path = path_of(id);
    lang(p, &dotted("structure", id)).or_else(|| place(path).map(str::to_string)).unwrap_or_else(|| words(path))
}

/// Достижение: (название, описание) из языка; ключ — `advancements.<путь через точки>.title`.
pub fn advancement(p: &Pack, id: &str) -> (String, String) {
    let base = format!("advancements.{}", path_of(id).replace('/', "."));
    let title = lang(p, &format!("{base}.title")).unwrap_or_else(|| words(path_of(id).rsplit('/').next().unwrap_or(id)));
    (title, lang(p, &format!("{base}.description")).unwrap_or_default())
}

/// Тег: строка языка (`tag.item.c.ingots.copper`, 1.21+), словарь по последнему слову, иначе первый предмет тега.
pub fn tag(p: &Pack, tag: &str) -> String {
    let t = tag.trim_start_matches('#');
    let ru = p.lang_ru.get(&dotted("tag.item", t)).or_else(|| p.lang_ru.get(&dotted("tag.block", t)));
    if let Some(s) = ru {
        return format!("{s} (тег)");
    }
    let path = path_of(t);
    let segs: Vec<&str> = path.split('/').collect();
    let last = segs.last().copied().unwrap_or(path);
    // общее слово (`planks`, `raw_meats`, `milk`) — из словаря
    if let Some(w) = TAG_WORDS.iter().find(|(k, _)| *k == last).map(|(_, v)| *v) {
        return format!("{w} (тег)");
    }
    // конкретная форма (`c:dyes/red`, `c:crops/wheat`) или неизвестное слово — по предмету тега
    let items = p.tag(t);
    let first = items.iter().find(|i| namespace(i) == "minecraft").or_else(|| items.iter().next());
    if let Some(it) = first.filter(|it| p.russian.contains_key(*it) || p.english.contains_key(*it)) {
        let n = p.name(it);
        return if items.len() > 1 { format!("{n} и похожие (тег)") } else { format!("{n} (тег)") };
    }
    if let Some(s) = p.lang_en.get(&dotted("tag.item", t)) {
        return format!("{s} (тег)");
    }
    format!("{} (тег)", words(path))
}

/// Таблица добычи. `source` — мод, откуда таблица (для «· дополнение <мод>»), можно пустым.
pub fn loot(p: &Pack, id: &str, source: &str) -> String {
    let ns = namespace(id);
    let path = path_of(id);
    let mut segs: Vec<String> = path.split('/').map(str::to_string).collect();
    // префикс мода у последней части: «fd_abandoned_mineshaft» → «abandoned_mineshaft» (это дополнение к ванильной)
    let mut addon = false;
    if ns != "minecraft" {
        if let Some(last) = segs.last_mut() {
            if let Some((pre, rest)) = last.split_once('_') {
                if pre.len() <= 3 && !rest.is_empty() && !WORDS.iter().any(|(k, _)| *k == pre) && (place(rest).is_some() || is_abbr(pre, ns)) {
                    *last = rest.to_string();
                    addon = true;
                }
            }
        }
    }
    let head = segs.first().map(String::as_str).unwrap_or("");
    let rest: Vec<&str> = segs.iter().skip(1).map(String::as_str).collect();
    let tail = rest.join("/");
    let name = match head {
        "chests" => place(&tail).map(str::to_string).or_else(|| village(&rest)).unwrap_or_else(|| words(&tail)),
        "entities" => {
            let mob = rest.first().map(|m| entity(p, &format!("{ns}:{m}"))).unwrap_or_default();
            match rest.get(1) {
                Some(v) => format!("{mob}: {}", COLORS.iter().find(|(k, _)| k == v).map(|(_, c)| c.to_string()).unwrap_or_else(|| words(v).to_lowercase())),
                None => mob,
            }
        }
        "blocks" => {
            let block = format!("{ns}:{tail}");
            if p.russian.contains_key(&block) || p.english.contains_key(&block) {
                p.name(&block)
            } else {
                words(&tail)
            }
        }
        "gameplay" => gameplay(p, &rest),
        "archaeology" => format!("Археология: {}", place(&tail).map(|s| lower_first(s)).unwrap_or_else(|| words(&tail).to_lowercase())),
        "equipment" => format!("Снаряжение: {}", place(&tail).map(|s| lower_first(s)).unwrap_or_else(|| words(&tail).to_lowercase())),
        "spawners" => format!("Спавнер: {}", place(&tail).map(|s| lower_first(s)).unwrap_or_else(|| words(&tail).to_lowercase())),
        "shearing" => format!("Стрижка: {}", rest.first().map(|m| entity(p, &format!("{ns}:{m}")).to_lowercase()).unwrap_or_default()),
        "dispensers" => format!("Раздатчик: {}", words(&tail).to_lowercase()),
        "pots" => format!("Горшок: {}", words(&tail).to_lowercase()),
        "brush" => format!("Кисть: {}", words(&tail).to_lowercase()),
        _ => place(path).map(str::to_string).unwrap_or_else(|| words(path)),
    };
    if addon {
        let who = if source.is_empty() { ns.to_string() } else { source.to_string() };
        format!("{name} · дополнение {who}")
    } else {
        name
    }
}

/// Материал (`copper`, `tin`…) — как в разделе «Одинаковые материалы».
pub fn material(name: &str) -> String {
    MATERIALS.iter().find(|(k, _)| *k == name).map(|(_, v)| v.to_string()).unwrap_or_else(|| words(name))
}

const MATERIALS: &[(&str, &str)] = &[
    ("copper", "Медь"),
    ("tin", "Олово"),
    ("lead", "Свинец"),
    ("silver", "Серебро"),
    ("nickel", "Никель"),
    ("aluminum", "Алюминий"),
    ("zinc", "Цинк"),
    ("osmium", "Осмий"),
    ("uranium", "Уран"),
    ("iron", "Железо"),
    ("gold", "Золото"),
    ("bronze", "Бронза"),
    ("steel", "Сталь"),
    ("electrum", "Электрум"),
    ("invar", "Инвар"),
    ("constantan", "Константан"),
    ("platinum", "Платина"),
    ("iridium", "Иридий"),
    ("brass", "Латунь"),
    ("coal", "Уголь"),
    ("diamond", "Алмаз"),
    ("emerald", "Изумруд"),
    ("quartz", "Кварц"),
    ("sulfur", "Сера"),
];

/// Руда (placed_feature): название блока + уточнение из id («верхние жилы», «крупные»…).
pub fn feature(p: &Pack, id: &str, blocks: &[String]) -> String {
    let path = path_of(id);
    let base = blocks.first().map(|b| p.name(b)).unwrap_or_else(|| words(path));
    let mut extra: Vec<&str> = Vec::new();
    for (k, v) in FEATURE_WORDS {
        if path.split(['_', '/']).any(|w| w == *k) {
            extra.push(v);
        }
    }
    if extra.is_empty() {
        base
    } else {
        format!("{base} · {}", extra.join(", "))
    }
}

fn gameplay(p: &Pack, rest: &[&str]) -> String {
    match rest {
        ["fishing"] => "Рыбалка".into(),
        ["fishing", x] => format!("Рыбалка: {}", match *x { "fish" => "рыба", "junk" => "мусор", "treasure" => "сокровища", o => return format!("Рыбалка: {}", words(o).to_lowercase()) }),
        ["hero_of_the_village", g] => format!("Подарок героя деревни: {}", profession(p, &format!("minecraft:{}", g.trim_end_matches("_gift"))).to_lowercase()),
        ["cat_morning_gift"] => "Утренний подарок кошки".into(),
        ["piglin_bartering"] => "Обмен с пиглинами".into(),
        ["sniffer_digging"] => "Находки нюхача".into(),
        ["armadillo_shed"] => "Щитки броненосца".into(),
        ["panda_sneeze"] => "Чих панды".into(),
        ["chicken_lay"] => "Курица несёт яйцо".into(),
        _ => words(&rest.join("_")),
    }
}

fn village(rest: &[&str]) -> Option<String> {
    let last = rest.last()?.strip_prefix("village_")?;
    Some(format!("Деревня: {}", VILLAGE.iter().find(|(k, _)| *k == last).map(|(_, v)| v.to_string()).unwrap_or_else(|| words(last).to_lowercase())))
}

/// Похоже на сокращение мода: «fd» для farmersdelight — первая буква совпадает, остальные идут по порядку.
fn is_abbr(pre: &str, ns: &str) -> bool {
    if pre.len() < 2 || !ns.starts_with(&pre[..1]) {
        return false;
    }
    let mut rest = ns[1..].chars();
    pre[1..].chars().all(|c| rest.any(|x| x == c))
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_lowercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Постройки и места (последняя часть пути таблицы).
pub fn place(path: &str) -> Option<&'static str> {
    let key = path.trim_start_matches("chests/");
    PLACES.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// Перевод id по словам: «ancient_city_ice_box» → «Древний город ледник». Неизвестные слова — как есть.
pub fn words(path: &str) -> String {
    let last = path.rsplit('/').next().unwrap_or(path);
    let parts: Vec<String> = last
        .split(['_', '-', '.'])
        .filter(|w| !w.is_empty())
        .map(|w| WORDS.iter().find(|(k, _)| *k == w).map(|(_, v)| v.to_string()).unwrap_or_else(|| w.to_string()))
        .filter(|w| !w.is_empty())
        .collect();
    let s = parts.join(" ");
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

const PLACES: &[(&str, &str)] = &[
    ("abandoned_mineshaft", "Заброшенная шахта"),
    ("ancient_city", "Древний город"),
    ("ancient_city_ice_box", "Древний город: ледник"),
    ("bastion_bridge", "Бастион: мост"),
    ("bastion_hoglin_stable", "Бастион: загон хоглинов"),
    ("bastion_other", "Бастион: прочие сундуки"),
    ("bastion_treasure", "Бастион: сокровищница"),
    ("buried_treasure", "Зарытый клад"),
    ("desert_pyramid", "Пустынная пирамида"),
    ("desert_well", "Пустынный колодец"),
    ("end_city_treasure", "Город Края"),
    ("igloo_chest", "Иглу"),
    ("jungle_temple", "Храм в джунглях"),
    ("jungle_temple_dispenser", "Храм в джунглях: раздатчик"),
    ("nether_bridge", "Крепость Незера"),
    ("pillager_outpost", "Аванпост разбойников"),
    ("ruined_portal", "Разрушенный портал"),
    ("shipwreck_map", "Затонувший корабль: карты"),
    ("shipwreck_supply", "Затонувший корабль: припасы"),
    ("shipwreck_treasure", "Затонувший корабль: сокровища"),
    ("simple_dungeon", "Подземелье"),
    ("spawn_bonus_chest", "Бонусный сундук"),
    ("stronghold_corridor", "Крепость Края: коридор"),
    ("stronghold_crossing", "Крепость Края: развилка"),
    ("stronghold_library", "Крепость Края: библиотека"),
    ("underwater_ruin_big", "Подводные руины: большие"),
    ("underwater_ruin_small", "Подводные руины: малые"),
    ("woodland_mansion", "Лесной особняк"),
    ("ocean_ruin_cold", "Холодные подводные руины"),
    ("ocean_ruin_warm", "Тёплые подводные руины"),
    ("trail_ruins_common", "Руины тропы: обычные находки"),
    ("trail_ruins_rare", "Руины тропы: редкие находки"),
    ("trial_chambers/corridor", "Испытательные палаты: коридор"),
    ("trial_chambers/entrance", "Испытательные палаты: вход"),
    ("trial_chambers/intersection", "Испытательные палаты: перекрёсток"),
    ("trial_chambers/intersection_barrel", "Испытательные палаты: бочка на перекрёстке"),
    ("trial_chambers/reward", "Испытательные палаты: награда"),
    ("trial_chambers/reward_common", "Испытательные палаты: обычная награда"),
    ("trial_chambers/reward_rare", "Испытательные палаты: редкая награда"),
    ("trial_chambers/reward_unique", "Испытательные палаты: особая награда"),
    ("trial_chambers/reward_ominous", "Испытательные палаты: зловещая награда"),
    ("trial_chambers/supply", "Испытательные палаты: припасы"),
    ("trial_chamber", "Испытательные палаты"),
    ("trial_chambers", "Испытательные палаты"),
    ("mineshaft", "Заброшенная шахта"),
    ("village", "Деревня"),
    ("stronghold", "Крепость Края"),
    ("fortress", "Крепость Незера"),
    ("monument", "Подводная крепость"),
    ("ocean_monument", "Подводная крепость"),
    ("mansion", "Лесной особняк"),
    ("swamp_hut", "Хижина ведьмы"),
    ("igloo", "Иглу"),
    ("shipwreck", "Затонувший корабль"),
    ("end_city", "Город Края"),
    ("bastion_remnant", "Бастион"),
    ("trail_ruins", "Руины тропы"),
    ("ocean_ruin", "Подводные руины"),
];

const VILLAGE: &[(&str, &str)] = &[
    ("armorer", "дом бронника"),
    ("butcher", "дом мясника"),
    ("cartographer", "дом картографа"),
    ("mason", "дом каменщика"),
    ("shepherd", "дом пастуха"),
    ("tannery", "дом кожевника"),
    ("weaponsmith", "дом оружейника"),
    ("toolsmith", "дом инструментальщика"),
    ("temple", "храм"),
    ("fisher", "дом рыбака"),
    ("fletcher", "дом лучника"),
    ("baker", "дом пекаря"),
    ("desert_house", "пустынный дом"),
    ("plains_house", "дом на равнине"),
    ("savanna_house", "дом в саванне"),
    ("snowy_house", "заснеженный дом"),
    ("taiga_house", "дом в тайге"),
];

const COLORS: &[(&str, &str)] = &[
    ("white", "белая"),
    ("orange", "оранжевая"),
    ("magenta", "сиреневая"),
    ("light_blue", "голубая"),
    ("yellow", "жёлтая"),
    ("lime", "лаймовая"),
    ("pink", "розовая"),
    ("gray", "серая"),
    ("light_gray", "светло-серая"),
    ("cyan", "бирюзовая"),
    ("purple", "фиолетовая"),
    ("blue", "синяя"),
    ("brown", "коричневая"),
    ("green", "зелёная"),
    ("red", "красная"),
    ("black", "чёрная"),
];

const FEATURE_WORDS: &[(&str, &str)] = &[
    ("upper", "верхние жилы"),
    ("middle", "средние жилы"),
    ("lower", "нижние жилы"),
    ("small", "мелкие"),
    ("large", "крупные"),
    ("buried", "скрытые"),
    ("extra", "дополнительные"),
    ("deltas", "в дельтах"),
    ("nether", "в Незере"),
    ("end", "в Крае"),
    ("deepslate", "глубинные"),
    ("medium", "средние"),
    ("rare", "редкие"),
    ("geode", "жеода"),
    ("dripstone", "капельник"),
];

/// Последнее слово тега → что это (множественное число).
const TAG_WORDS: &[(&str, &str)] = &[
    ("planks", "Доски"),
    ("logs", "Брёвна"),
    ("logs_that_burn", "Горючие брёвна"),
    ("wooden_slabs", "Деревянные плиты"),
    ("wooden_stairs", "Деревянные ступеньки"),
    ("wool", "Шерсть"),
    ("ingots", "Слитки"),
    ("nuggets", "Самородки"),
    ("dusts", "Пыль"),
    ("gems", "Самоцветы"),
    ("plates", "Пластины"),
    ("gears", "Шестерни"),
    ("rods", "Стержни"),
    ("ores", "Руды"),
    ("raw_materials", "Сырьё"),
    ("storage_blocks", "Блоки хранения"),
    ("dyes", "Красители"),
    ("eggs", "Яйца"),
    ("bones", "Кости"),
    ("milk", "Молоко"),
    ("milks", "Молоко"),
    ("mushrooms", "Грибы"),
    ("chocolate", "Шоколад"),
    ("berries", "Ягоды"),
    ("breads", "Хлеб"),
    ("doughs", "Тесто"),
    ("pastas", "Макароны"),
    ("vegetables", "Овощи"),
    ("fruits", "Фрукты"),
    ("crops", "Урожай"),
    ("seeds", "Семена"),
    ("raw_fishes", "Сырая рыба"),
    ("cooked_fishes", "Жареная рыба"),
    ("raw_meats", "Сырое мясо"),
    ("cooked_meats", "Жареное мясо"),
    ("salad_ingredients", "Для салата"),
    ("foods", "Еда"),
    ("water", "Вёдра воды"),
    ("buckets", "Вёдра"),
    ("canvas_signs", "Холщовые таблички"),
    ("hanging_canvas_signs", "Висячие холщовые таблички"),
    ("knives", "Ножи"),
    ("tools", "Инструменты"),
    ("swords", "Мечи"),
    ("axes", "Топоры"),
    ("pickaxes", "Кирки"),
    ("shovels", "Лопаты"),
    ("hoes", "Мотыги"),
    ("stone", "Камень"),
    ("cobblestone", "Булыжник"),
    ("sand", "Песок"),
    ("glass", "Стекло"),
    ("glass_panes", "Стеклянные панели"),
    ("chests", "Сундуки"),
    ("leaves", "Листва"),
    ("saplings", "Саженцы"),
    ("flowers", "Цветы"),
    ("small_flowers", "Цветы"),
    ("coals", "Уголь"),
    ("string", "Нити"),
    ("strings", "Нити"),
    ("leather", "Кожа"),
    ("feathers", "Перья"),
    ("slimeballs", "Слизь"),
    ("gunpowder", "Порох"),
    ("sugar", "Сахар"),
];

/// Словарь для перевода по словам (id таблиц, руд, биомов модов).
const WORDS: &[(&str, &str)] = &[
    ("chest", "сундук"),
    ("chests", "сундуки"),
    ("village", "деревня"),
    ("house", "дом"),
    ("houses", "дома"),
    ("treasure", "сокровища"),
    ("supply", "припасы"),
    ("supplies", "припасы"),
    ("ruin", "руины"),
    ("ruins", "руины"),
    ("ruined", "разрушенный"),
    ("portal", "портал"),
    ("temple", "храм"),
    ("tower", "башня"),
    ("castle", "замок"),
    ("dungeon", "подземелье"),
    ("mineshaft", "шахта"),
    ("abandoned", "заброшенная"),
    ("ancient", "древний"),
    ("city", "город"),
    ("end", "Край"),
    ("nether", "Незер"),
    ("desert", "пустыня"),
    ("jungle", "джунгли"),
    ("ocean", "океан"),
    ("underwater", "подводный"),
    ("big", "большой"),
    ("small", "малый"),
    ("common", "обычное"),
    ("uncommon", "необычное"),
    ("rare", "редкое"),
    ("epic", "эпическое"),
    ("legendary", "легендарное"),
    ("loot", "добыча"),
    ("fishing", "рыбалка"),
    ("fish", "рыба"),
    ("junk", "мусор"),
    ("gift", "подарок"),
    ("barrel", "бочка"),
    ("crate", "ящик"),
    ("library", "библиотека"),
    ("kitchen", "кухня"),
    ("storage", "склад"),
    ("armory", "оружейная"),
    ("camp", "лагерь"),
    ("outpost", "аванпост"),
    ("mansion", "особняк"),
    ("fortress", "крепость"),
    ("bridge", "мост"),
    ("stable", "загон"),
    ("cellar", "погреб"),
    ("farm", "ферма"),
    ("mine", "шахта"),
    ("ship", "корабль"),
    ("shipwreck", "затонувший корабль"),
    ("igloo", "иглу"),
    ("witch", "ведьма"),
    ("hut", "хижина"),
    ("pyramid", "пирамида"),
    ("well", "колодец"),
    ("stronghold", "крепость Края"),
    ("corridor", "коридор"),
    ("crossing", "развилка"),
    ("bonus", "бонусный"),
    ("room", "комната"),
    ("hall", "зал"),
    ("vault", "хранилище"),
    ("reward", "награда"),
    ("chamber", "палата"),
    ("chambers", "палаты"),
    ("food", "еда"),
    ("tools", "инструменты"),
    ("weapons", "оружие"),
    ("armor", "броня"),
    ("ore", "руда"),
    ("ores", "руды"),
    ("misc", "разное"),
    ("basic", "простое"),
    ("lower", "нижний"),
    ("upper", "верхний"),
    ("middle", "средний"),
    ("large", "крупный"),
    ("buried", "скрытый"),
    ("extra", "дополнительно"),
    ("cave", "пещера"),
    ("caves", "пещеры"),
    ("forest", "лес"),
    ("plains", "равнины"),
    ("swamp", "болото"),
    ("mountain", "гора"),
    ("mountains", "горы"),
    ("snowy", "снежный"),
    ("frozen", "замёрзший"),
    ("taiga", "тайга"),
    ("savanna", "саванна"),
    ("badlands", "пустошь"),
    ("beach", "пляж"),
    ("river", "река"),
    ("deep", "глубокий"),
    ("dark", "тёмный"),
    ("birch", "берёзовый"),
    ("oak", "дубовый"),
    ("spruce", "еловый"),
    ("cherry", "вишнёвый"),
    ("mushroom", "гриб"),
    ("lush", "пышный"),
    ("grove", "роща"),
    ("meadow", "луг"),
    ("peaks", "пики"),
    ("pirate", "пиратский"),
    ("cabin", "хижина"),
    ("graveyard", "кладбище"),
    ("tomb", "гробница"),
    ("crypt", "склеп"),
    ("altar", "алтарь"),
    ("shrine", "святилище"),
    ("lab", "лаборатория"),
    ("laboratory", "лаборатория"),
    ("workshop", "мастерская"),
    ("bakery", "пекарня"),
    ("baker", "пекарь"),
    ("tavern", "таверна"),
    ("inn", "трактир"),
    ("market", "рынок"),
    ("shop", "лавка"),
    ("blacksmith", "кузница"),
    ("smithy", "кузница"),
    ("bandit", "бандиты"),
    ("pillager", "разбойники"),
    ("pillagers", "разбойники"),
    ("illager", "иллагеры"),
    ("zombie", "зомби"),
    ("skeleton", "скелет"),
    ("spider", "паук"),
    ("creeper", "крипер"),
    ("blaze", "ифрит"),
    ("dragon", "дракон"),
    ("wither", "иссушитель"),
    ("boss", "босс"),
    ("entities", "мобы"),
    ("blocks", "блоки"),
    ("gameplay", "игра"),
    ("archaeology", "археология"),
    ("overworld", "Верхний мир"),
    ("the", ""),
    ("of", ""),
    ("and", "и"),
    ("with", "с"),
    ("in", "в"),
];
