//! «Первое впечатление»: что увидит новый игрок при первом запуске сборки. Всё это — файлы ВЫПУСКА: в игре автора
//! ничего не меняем (его options.txt и servers.dat не трогаем), они появляются только в архиве .mrpack/.zip и в
//! заявке в каталог VORDA.
//!   - настройки и клавиши по умолчанию — `options.txt` из пресета + клавиши автора;
//!   - меню — ресурспак `vorda_studio_menu.zip` (панорама, музыка, логотип: это умеет игра без модов); кнопки,
//!     картинка вместо панорамы и видео — только с модом FancyMenu, его наличие честно показываем;
//!   - серверы — `servers.dat`;
//!   - стартовая книга — скрипт KubeJS (если KubeJS стоит), иначе честно «нужен KubeJS».
use crate::link::world::nbt::Tag;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{Cursor, Write};

pub const MENU_PACK: &str = "vorda_studio_menu.zip";
pub const BOOK_SCRIPT: &str = "kubejs/server_scripts/vorda_studio_starter_book.js";

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct FirstRun {
    /// weak | normal | pretty | mine — «мои» = настройки автора как есть (без личного).
    pub preset: String,
    /// Взять клавиши автора (`key_*` из его options.txt).
    pub author_keys: bool,
    /// Свои значения поверх пресета (ключ options.txt → значение), только из белого списка.
    pub overrides: BTreeMap<String, String>,
    pub servers: Vec<Server>,
    pub book: Option<Book>,
    pub menu: Menu,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Server {
    pub name: String,
    pub address: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Book {
    pub title: String,
    pub author: String,
    pub pages: Vec<String>,
}

/// Файлы меню лежат в `.vorda/studio/publish/menu/` (их кладёт автор через интерфейс): `panorama_0..5.png`,
/// `music.ogg`, `logo.png`. Здесь — только что включено.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Menu {
    pub panorama: bool,
    pub music: bool,
    pub logo: bool,
}

// ---------------------------------------------------------------------------------------------
// options.txt
// ---------------------------------------------------------------------------------------------

/// Ключи options.txt, которые можно задавать новичку. Личное (последний сервер, громкость голоса, ник в чате,
/// разрешение окна, полноэкранный режим под монитор автора) не переносим.
const SAFE_KEYS: &[&str] = &[
    "renderDistance", "simulationDistance", "graphicsMode", "fancyGraphics", "renderClouds", "particles", "maxFps", "enableVsync", "entityShadows",
    "ao", "biomeBlendRadius", "mipmapLevels", "fov", "gamma", "guiScale", "autoJump", "lang", "narrator", "tutorialStep", "chatOpacity",
    "soundCategory_master", "soundCategory_music", "soundCategory_record", "soundCategory_weather", "soundCategory_block", "soundCategory_hostile",
    "soundCategory_neutral", "soundCategory_player", "soundCategory_ambient", "soundCategory_voice", "resourcePacks", "incompatibleResourcePacks",
    "toggleCrouch", "toggleSprint", "darkMojangStudiosBackground", "hideLightningFlashes", "showSubtitles", "skipMultiplayerWarning", "onboardAccessibility",
    "mouseSensitivity", "invertYMouse", "bobView", "attackIndicator", "mainHand", "advancedItemTooltips", "pauseOnLostFocus", "chatScale", "chatWidth",
];

pub fn safe_key(key: &str) -> bool {
    SAFE_KEYS.contains(&key) || key.starts_with("key_")
}

/// Сравнение версий Minecraft вида 1.20.1 / 26.1.
fn mc_at_least(mc: &str, want: (u32, u32, u32)) -> bool {
    let mut p = mc.split(['.', '-']).map(|x| x.parse::<u32>().unwrap_or(0));
    let v = (p.next().unwrap_or(0), p.next().unwrap_or(0), p.next().unwrap_or(0));
    v >= want
}

/// Пресет → значения. Graphics: до 1.16 — `fancyGraphics`, с 1.16 — `graphicsMode` (0 fast, 1 fancy).
pub fn preset_values(preset: &str, minecraft: &str) -> BTreeMap<String, String> {
    let (rd, sd, graphics, clouds, particles, mips) = match preset {
        "weak" => (6, 5, 0, "false", 2, 0),
        "pretty" => (16, 10, 1, "true", 0, 4),
        _ => (10, 8, 1, "\"fast\"", 0, 2),
    };
    let mut v = BTreeMap::new();
    let mut set = |k: &str, x: String| {
        v.insert(k.to_string(), x);
    };
    set("renderDistance", rd.to_string());
    if mc_at_least(minecraft, (1, 18, 0)) {
        set("simulationDistance", sd.to_string());
    }
    if mc_at_least(minecraft, (1, 16, 0)) {
        set("graphicsMode", graphics.to_string());
    } else {
        set("fancyGraphics", (graphics == 1).to_string());
    }
    set("renderClouds", clouds.to_string());
    set("particles", particles.to_string());
    set("mipmapLevels", mips.to_string());
    set("autoJump", "false".into());
    set("narrator", "0".into());
    set("soundCategory_music", "0.4".into());
    // Язык игры: до 1.11 — ru_RU, дальше ru_ru.
    set("lang", if mc_at_least(minecraft, (1, 11, 0)) { "ru_ru" } else { "ru_RU" }.into());
    if mc_at_least(minecraft, (1, 19, 0)) {
        set("onboardAccessibility", "false".into());
    }
    v
}

/// Итоговый options.txt для новичка: пресет (или «мои» — безопасные ключи автора), клавиши автора по желанию,
/// свои правки автора, ресурспак меню. Ключи — в порядке, который понимает любая версия (строки `ключ:значение`).
pub fn options_txt(cfg: &FirstRun, author: &BTreeMap<String, String>, minecraft: &str, menu_pack: bool) -> String {
    let mut out: BTreeMap<String, String> = if cfg.preset == "mine" {
        author.iter().filter(|(k, _)| safe_key(k) && !k.starts_with("key_")).map(|(k, v)| (k.clone(), v.clone())).collect()
    } else {
        preset_values(if cfg.preset.is_empty() { "normal" } else { &cfg.preset }, minecraft)
    };
    if cfg.author_keys {
        for (k, v) in author.iter().filter(|(k, _)| k.starts_with("key_")) {
            out.insert(k.clone(), v.clone());
        }
    }
    for (k, v) in &cfg.overrides {
        if safe_key(k) && !v.contains(['\n', '\r']) && v.len() <= 2000 {
            out.insert(k.clone(), v.clone());
        }
    }
    if menu_pack {
        let mut packs = parse_pack_list(out.get("resourcePacks").or_else(|| author.get("resourcePacks")).map(String::as_str).unwrap_or(""));
        let ours = format!("file/{MENU_PACK}");
        if !packs.iter().any(|p| p == &ours) {
            if packs.is_empty() {
                packs.push("vanilla".into());
            }
            packs.push(ours);
        }
        out.insert("resourcePacks".into(), serde_json::to_string(&packs).unwrap_or_else(|_| "[]".into()));
    }
    // Номер данных игры. Без строки `version` игра (1.13+) считает файл старым и переводит клавиши `key_*` из чисел:
    // `key.keyboard.…` → NumberFormatException, весь options.txt сбрасывается (язык — английский, клавиши — по умолчанию).
    // Проверено в игре 07.12 (Fabric 1.20.1). Берём номер из options.txt автора, иначе — из таблицы версий.
    if let Some(v) = author.get("version").filter(|v| !v.is_empty() && v.len() <= 6 && v.bytes().all(|b| b.is_ascii_digit())).cloned().or_else(|| options_data_version(minecraft).map(|v| v.to_string())) {
        out.insert("version".into(), v);
    }
    let mut text = String::new();
    for (k, v) in out {
        text.push_str(&format!("{k}:{v}\n"));
    }
    text
}

/// DataVersion клиента для строки `version` в options.txt — только для точно известных версий (иначе строку не пишем).
fn options_data_version(minecraft: &str) -> Option<u32> {
    const KNOWN: &[(&str, u32)] = &[
        ("1.13.2", 1631), ("1.14.4", 1976), ("1.15.2", 2230), ("1.16.1", 2567), ("1.16.5", 2586), ("1.17.1", 2730), ("1.18.1", 2865), ("1.18.2", 2975),
        ("1.19", 3105), ("1.19.2", 3120), ("1.19.3", 3218), ("1.19.4", 3337), ("1.20", 3463), ("1.20.1", 3465), ("1.20.2", 3578), ("1.20.3", 3698),
        ("1.20.4", 3700), ("1.20.5", 3837), ("1.20.6", 3839), ("1.21", 3953), ("1.21.1", 3955), ("1.21.2", 4080), ("1.21.3", 4082), ("1.21.4", 4189),
        ("1.21.5", 4325), ("1.21.6", 4435), ("1.21.7", 4438), ("1.21.8", 4440),
    ];
    KNOWN.iter().find(|(v, _)| *v == minecraft).map(|(_, d)| *d)
}

/// Убирает из списков ресурспаков автора паки-файлы (`file/…`), которые в выпуск не попадут: личный пак перевода
/// (метка personal-use), удалённые. Встроенные (`vanilla`, `fabric`, `mod_resources`) остаются.
pub fn keep_shipped_packs(author: &mut BTreeMap<String, String>, shipped: impl Fn(&str) -> bool) {
    for key in ["resourcePacks", "incompatibleResourcePacks"] {
        let Some(raw) = author.get(key).cloned() else { continue };
        let list: Vec<String> = parse_pack_list(&raw).into_iter().filter(|p| p.strip_prefix("file/").is_none_or(|n| shipped(n))).collect();
        author.insert(key.into(), serde_json::to_string(&list).unwrap_or_else(|_| "[]".into()));
    }
}

fn parse_pack_list(raw: &str) -> Vec<String> {
    serde_json::from_str::<Vec<String>>(raw.trim()).unwrap_or_default()
}

/// Клавиши автора, которые отличаются от стандартных (для показа в интерфейсе: «Z — зум»).
pub fn author_keys(author: &BTreeMap<String, String>) -> Vec<(String, String)> {
    author.iter().filter(|(k, _)| k.starts_with("key_")).map(|(k, v)| (k.clone(), v.clone())).collect()
}

/// Клавиши, которые стоит назначить новичку: (ключ options.txt, значение, зачем). FTB Quests на 1.20.1 не назначает
/// клавишу книги квестов (в коде мода −1) — без неё игрок книгу клавишей не откроет (docs/reports/studio-test, пункт 8).
/// Предлагаем, только если в выпуске её ещё нет: ни в «отдельных настройках», ни среди клавиш автора.
pub fn suggest_keys(mod_ids: &[String], author: &BTreeMap<String, String>, cfg: &FirstRun) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    if mod_ids.iter().any(|i| i == "ftbquests") {
        let id = "key_key.ftbquests.quests";
        let bound = |v: Option<&String>| v.is_some_and(|v| !v.trim().is_empty() && v != "key.keyboard.unknown");
        let ships = bound(cfg.overrides.get(id)) || cfg.author_keys && bound(author.get(id));
        if !ships {
            let value = author.get(id).filter(|v| bound(Some(v))).cloned().unwrap_or_else(|| "key.keyboard.grave.accent".into());
            out.push((id.to_string(), value, "В FTB Quests клавиша книги квестов по умолчанию не назначена — новичок не откроет книгу с клавиатуры.".into()));
        }
    }
    out
}

/// Две и больше привязок на одну клавишу (кроме «не назначено») — конфликт, как подсвечивает игра.
pub fn key_conflicts(keys: &[(String, String)]) -> Vec<(String, Vec<String>)> {
    let mut by: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (k, v) in keys {
        let v = v.trim();
        if v.is_empty() || v == "key.keyboard.unknown" || v == "0" {
            continue;
        }
        by.entry(v.to_string()).or_default().push(k.trim_start_matches("key_").to_string());
    }
    by.into_iter().filter(|(_, list)| list.len() > 1).collect()
}

// ---------------------------------------------------------------------------------------------
// servers.dat
// ---------------------------------------------------------------------------------------------

pub fn valid_address(address: &str) -> bool {
    let a = address.trim();
    !a.is_empty() && a.len() <= 255 && a.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '_' | '[' | ']'))
}

/// servers.dat (несжатый NBT): `{servers: [{name, ip, acceptTextures?}]}`.
pub fn servers_dat(servers: &[Server]) -> Result<Vec<u8>, String> {
    let mut list = Vec::new();
    for s in servers.iter().take(50) {
        if !valid_address(&s.address) {
            return Err(format!("Адрес сервера «{}» выглядит неверно.", s.address));
        }
        let name = if s.name.trim().is_empty() { s.address.trim() } else { s.name.trim() };
        let name: String = name.chars().take(64).collect();
        list.push(Tag::Compound(vec![(b"name".to_vec(), Tag::String(name.into_bytes())), (b"ip".to_vec(), Tag::String(s.address.trim().as_bytes().to_vec()))]));
    }
    Ok(crate::link::world::nbt::write(b"", &Tag::Compound(vec![(b"servers".to_vec(), Tag::List(10, list))])))
}

// ---------------------------------------------------------------------------------------------
// Стартовая книга (KubeJS)
// ---------------------------------------------------------------------------------------------

fn js_string(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into())
}

/// Скрипт KubeJS: при первом входе игрока в мир — книга в руки (метка-стадия, чтобы не выдать второй раз).
/// Форматы предмета разные: до 1.20.4 — NBT, с 1.20.5 — компоненты. До 1.16 KubeJS нет — `Err`.
/// Проверено по документации KubeJS; в игре нужно проверить на каждой версии (записка, «что осталось»).
pub fn book_script(book: &Book, minecraft: &str) -> Result<String, String> {
    book_script_with(book, minecraft, false)
}

/// Номер модели стартовой книги (`CustomModelData`): по нему ресурспак сборки рисует свою иконку книги, остальные
/// подписанные книги остаются обычными.
pub const BOOK_MODEL: u32 = 7301;

/// `icon` — у книги своя картинка: предмету ставится `CustomModelData` (1.14+ — NBT, 1.20.5+ — компонент,
/// 1.21.4+ — компонент со списком чисел), а модель лежит в ресурспаке сборки (см. `menu_pack`).
pub fn book_script_with(book: &Book, minecraft: &str, icon: bool) -> Result<String, String> {
    if book.pages.is_empty() {
        return Err("В книге нет ни одной страницы.".into());
    }
    let title: String = book.title.chars().take(32).collect();
    let author: String = book.author.chars().take(32).collect();
    let pages: Vec<String> = book.pages.iter().take(50).map(|p| p.chars().take(1000).collect::<String>()).collect();
    // Страница книги — текстовый компонент JSON в строке.
    let page_json: Vec<String> = pages.iter().map(|p| serde_json::to_string(&serde_json::json!({"text": p})).unwrap_or_default()).collect();
    let head = "// VORDA Студия: стартовая книга. Файл создан лаунчером — правь в Студии, а не здесь.\n";
    let cmd = if icon { format!(", CustomModelData: {BOOK_MODEL}") } else { String::new() };
    if !mc_at_least(minecraft, (1, 16, 0)) {
        return Err("Стартовая книга через KubeJS — для Minecraft 1.16 и новее.".into());
    }
    if !mc_at_least(minecraft, (1, 19, 0)) {
        // KubeJS 1605/1802: onEvent
        let nbt = format!("{{title: {}, author: {}, pages: [{}]{cmd}}}", js_string(&title), js_string(&author), page_json.iter().map(|p| js_string(p)).collect::<Vec<_>>().join(", "));
        return Ok(format!(
            "{head}onEvent('player.logged_in', event => {{\n  const player = event.player\n  if (player.stages.has('vorda_studio_book')) return\n  player.stages.add('vorda_studio_book')\n  player.give(Item.of('minecraft:written_book', {nbt}))\n}})\n"
        ));
    }
    let give = if mc_at_least(minecraft, (1, 20, 5)) {
        // Компоненты: written_book_content{title, author, pages: [JSON-текст]}
        let pages = page_json.iter().map(|p| format!("'{}'", p.replace('\\', "\\\\").replace('\'', "\\'"))).collect::<Vec<_>>().join(",");
        let model = match (icon, mc_at_least(minecraft, (1, 21, 4))) {
            (false, _) => String::new(),
            (true, false) => format!(",custom_model_data={BOOK_MODEL}"),
            (true, true) => format!(",custom_model_data={{floats:[{BOOK_MODEL}f]}}"),
        };
        let id = format!("minecraft:written_book[written_book_content={{title:{},author:{},pages:[{}]}}{model}]", js_string(&title), js_string(&author), pages);
        format!("player.give(Item.of({}))", js_string(&id))
    } else {
        let nbt = format!("{{title: {}, author: {}, pages: [{}]{cmd}}}", js_string(&title), js_string(&author), page_json.iter().map(|p| js_string(p)).collect::<Vec<_>>().join(", "));
        format!("player.give(Item.of('minecraft:written_book', {nbt}))")
    };
    Ok(format!(
        "{head}PlayerEvents.loggedIn(event => {{\n  const player = event.player\n  if (player.stages.has('vorda_studio_book')) return\n  player.stages.add('vorda_studio_book')\n  {give}\n}})\n"
    ))
}

// ---------------------------------------------------------------------------------------------
// Меню: ресурспак без модов
// ---------------------------------------------------------------------------------------------

/// pack_format ресурспака по версии Minecraft (таблица Minecraft Wiki). Чужая версия — ближайший меньший.
pub fn pack_format(minecraft: &str) -> u32 {
    const TABLE: &[((u32, u32, u32), u32)] = &[
        ((1, 21, 11), 75),
        ((1, 21, 9), 69),
        ((1, 21, 7), 64),
        ((1, 21, 6), 63),
        ((1, 21, 5), 55),
        ((1, 21, 4), 46),
        ((1, 21, 2), 42),
        ((1, 21, 0), 34),
        ((1, 20, 5), 32),
        ((1, 20, 3), 22),
        ((1, 20, 2), 18),
        ((1, 20, 0), 15),
        ((1, 19, 4), 13),
        ((1, 19, 3), 12),
        ((1, 19, 0), 9),
        ((1, 18, 0), 8),
        ((1, 17, 0), 7),
        ((1, 16, 2), 6),
        ((1, 15, 0), 5),
        ((1, 13, 0), 4),
        ((1, 11, 0), 3),
        ((1, 9, 0), 2),
    ];
    if !minecraft.starts_with("1.") {
        return 75; // 26.x и новее: формат «major.minor», ставим последний известный
    }
    TABLE.iter().find(|(v, _)| mc_at_least(minecraft, *v)).map(|(_, f)| *f).unwrap_or(1)
}

#[derive(Default)]
pub struct MenuFiles {
    pub panorama: Option<[Vec<u8>; 6]>,
    pub music: Option<Vec<u8>>,
    pub logo: Option<Vec<u8>>,
    /// Иконка стартовой книги (16–128 px, квадрат).
    pub book_icon: Option<Vec<u8>>,
    /// Иконка сборки — `pack.png` ресурспака.
    pub icon: Option<Vec<u8>>,
}

/// Ресурспак меню. Панорама — `textures/gui/title/background/panorama_0..5.png`; музыка — замена события
/// `music.menu` своим ogg; логотип — `textures/gui/title/minecraft.png` (раскладка картинки меняется между версиями:
/// автору показываем шаблон своей версии).
pub fn menu_pack(files: &MenuFiles, minecraft: &str, name: &str) -> Result<Vec<u8>, String> {
    use zip::write::SimpleFileOptions;
    if files.panorama.is_none() && files.music.is_none() && files.logo.is_none() && files.book_icon.is_none() {
        return Err("Для ресурспака сборки не выбрано ни панорамы, ни музыки, ни логотипа, ни иконки книги.".into());
    }
    let format = pack_format(minecraft);
    let mcmeta = serde_json::json!({
        "pack": {
            "pack_format": format,
            "description": format!("Сборка «{}»: меню и картинки (VORDA Студия)", name.chars().take(40).collect::<String>()),
            "supported_formats": [format.min(15), 99],
            "min_format": format.min(15),
            "max_format": 99
        }
    });
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let put = |zip: &mut zip::ZipWriter<Cursor<Vec<u8>>>, path: &str, bytes: &[u8]| -> Result<(), String> {
        zip.start_file(path, SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).map_err(|e| e.to_string())?;
        zip.write_all(bytes).map_err(|e| e.to_string())
    };
    put(&mut zip, "pack.mcmeta", serde_json::to_string_pretty(&mcmeta).unwrap_or_default().as_bytes())?;
    if let Some(faces) = &files.panorama {
        for (i, face) in faces.iter().enumerate() {
            put(&mut zip, &format!("assets/minecraft/textures/gui/title/background/panorama_{i}.png"), face)?;
        }
    }
    if let Some(music) = &files.music {
        put(&mut zip, "assets/vorda_studio/sounds/menu.ogg", music)?;
        let sounds = serde_json::json!({"music.menu": {"replace": true, "sounds": [{"name": "vorda_studio:menu", "stream": true}]}});
        put(&mut zip, "assets/minecraft/sounds.json", serde_json::to_string_pretty(&sounds).unwrap_or_default().as_bytes())?;
    }
    if let Some(logo) = &files.logo {
        put(&mut zip, "assets/minecraft/textures/gui/title/minecraft.png", logo)?;
    }
    if let Some(icon) = &files.icon {
        put(&mut zip, "pack.png", icon)?;
    }
    if let Some(book) = &files.book_icon {
        let json = |v: serde_json::Value| serde_json::to_string_pretty(&v).unwrap_or_default();
        put(&mut zip, "assets/vorda_studio/textures/item/starter_book.png", book)?;
        put(&mut zip, "assets/vorda_studio/models/item/starter_book.json", json(serde_json::json!({"parent": "minecraft:item/generated", "textures": {"layer0": "vorda_studio:item/starter_book"}})).as_bytes())?;
        if mc_at_least(minecraft, (1, 21, 4)) {
            // 1.21.4+: описание предмета (items/), выбор модели по custom_model_data
            let def = serde_json::json!({"model": {
                "type": "minecraft:range_dispatch", "property": "minecraft:custom_model_data", "index": 0,
                "entries": [{"threshold": BOOK_MODEL as f32, "model": {"type": "minecraft:model", "model": "vorda_studio:item/starter_book"}}],
                "fallback": {"type": "minecraft:model", "model": "minecraft:item/written_book"}
            }});
            put(&mut zip, "assets/minecraft/items/written_book.json", json(def).as_bytes())?;
        } else {
            let model = serde_json::json!({
                "parent": "minecraft:item/generated", "textures": {"layer0": "minecraft:item/written_book"},
                "overrides": [{"predicate": {"custom_model_data": BOOK_MODEL}, "model": "vorda_studio:item/starter_book"}]
            });
            put(&mut zip, "assets/minecraft/models/item/written_book.json", json(model).as_bytes())?;
        }
    }
    zip.finish().map(|c| c.into_inner()).map_err(|e| e.to_string())
}

/// Ширина и высота PNG из заголовка IHDR (без декодирования).
pub fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if !is_png(bytes) || bytes.len() < 24 || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let be = |b: &[u8]| u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
    Some((be(&bytes[16..20]), be(&bytes[20..24])))
}

/// Проверка картинки автора по назначению: формат, размер файла и стороны. Ошибки — человеческими словами.
pub fn check_image(kind: &str, bytes: &[u8]) -> Result<(u32, u32), String> {
    let Some((w, h)) = png_size(bytes) else { return Err("Нужна картинка PNG. JPG, WebP и GIF Minecraft не читает — пересохрани в PNG.".into()) };
    let kb = bytes.len() / 1024;
    let limit_kb = |max: usize| if kb > max { Err(format!("Файл весит {kb} КБ, а можно до {max} КБ — уменьши картинку.")) } else { Ok(()) };
    match kind {
        "icon" => {
            limit_kb(1024)?;
            if w != h {
                return Err(format!("Иконка сборки должна быть квадратной, а у этой {w}×{h}."));
            }
            if !(64..=1024).contains(&w) {
                return Err(format!("Иконка сборки — от 64×64 до 1024×1024, а у этой {w}×{h}. Лучше всего 256×256 или 512×512."));
            }
        }
        "book_icon" => {
            limit_kb(256)?;
            if w != h || !matches!(w, 16 | 32 | 64 | 128) {
                return Err(format!("Иконка книги — квадрат 16×16, 32×32, 64×64 или 128×128 (как текстуры предметов), а у этой {w}×{h}."));
            }
        }
        "logo" => {
            limit_kb(4096)?;
            if !(64..=4096).contains(&w) || h == 0 || h > w {
                return Err(format!("Логотип — шире, чем выше, шириной от 64 до 4096 точек, а у этого {w}×{h}."));
            }
        }
        k if k.starts_with("panorama_") => {
            limit_kb(8192)?;
            if w != h {
                return Err(format!("Сторона панорамы должна быть квадратной, а у этой {w}×{h}."));
            }
            if !(256..=4096).contains(&w) {
                return Err(format!("Сторона панорамы — от 256×256 до 4096×4096, а у этой {w}×{h}. В игре обычно 1024×1024."));
            }
        }
        _ => return Err("Неизвестная картинка.".into()),
    }
    Ok((w, h))
}

/// PNG ли это (по сигнатуре) и OGG ли.
pub fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
}

pub fn is_ogg(bytes: &[u8]) -> bool {
    bytes.starts_with(b"OggS")
}

/// Моды, которые меняют меню целиком. Наличие — из modId сборки.
pub fn menu_mod(mod_ids: &[String]) -> Option<&'static str> {
    if mod_ids.iter().any(|m| m == "fancymenu") {
        Some("FancyMenu")
    } else if mod_ids.iter().any(|m| m == "custommainmenu") {
        Some("Custom Main Menu")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn quests_key_suggested_until_shipped() {
        use super::*;
        let ids = vec!["ftbquests".to_string()];
        let mut author = BTreeMap::new();
        let mut cfg = FirstRun::default();
        let s = suggest_keys(&ids, &author, &cfg);
        assert_eq!((s[0].0.as_str(), s[0].1.as_str()), ("key_key.ftbquests.quests", "key.keyboard.grave.accent"));
        author.insert("key_key.ftbquests.quests".to_string(), "key.keyboard.j".to_string());
        assert_eq!(suggest_keys(&ids, &author, &cfg)[0].1, "key.keyboard.j", "клавиша автора — в подсказку");
        cfg.author_keys = true;
        assert!(suggest_keys(&ids, &author, &cfg).is_empty(), "клавиши автора уже идут в выпуск");
        cfg.author_keys = false;
        cfg.overrides.insert("key_key.ftbquests.quests".into(), "key.keyboard.grave.accent".into());
        assert!(suggest_keys(&ids, &author, &cfg).is_empty());
        assert!(suggest_keys(&["jade".to_string()], &BTreeMap::new(), &FirstRun::default()).is_empty());
    }

    use super::*;

    fn author() -> BTreeMap<String, String> {
        [("renderDistance", "24"), ("lastServer", "mc.secret.net"), ("key_key.jump", "key.keyboard.space"), ("key_key.zoom", "key.keyboard.z"), ("key_key.jei", "key.keyboard.z"), ("resourcePacks", "[\"vanilla\",\"file/Faithful.zip\"]")]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn preset_for_versions() {
        let new = preset_values("normal", "1.20.1");
        assert_eq!(new["lang"], "ru_ru");
        assert_eq!(new["simulationDistance"], "8");
        assert_eq!(new["graphicsMode"], "1");
        let old = preset_values("weak", "1.12.2");
        assert_eq!(old["fancyGraphics"], "false");
        assert!(!old.contains_key("simulationDistance"));
        assert_eq!(preset_values("normal", "1.10.2")["lang"], "ru_RU");
    }

    #[test]
    fn options_never_carry_personal_keys() {
        let cfg = FirstRun { preset: "mine".into(), author_keys: true, ..Default::default() };
        let text = options_txt(&cfg, &author(), "1.20.1", true);
        assert!(text.contains("renderDistance:24"));
        assert!(text.contains("key_key.zoom:key.keyboard.z"));
        assert!(!text.contains("lastServer"), "{text}");
        assert!(text.contains(r#"resourcePacks:["vanilla","file/Faithful.zip","file/vorda_studio_menu.zip"]"#), "{text}");
        let cfg = FirstRun { preset: "weak".into(), overrides: [("lastServer".to_string(), "x".to_string()), ("fov".to_string(), "0.5".to_string())].into(), ..Default::default() };
        let text = options_txt(&cfg, &author(), "1.20.1", false);
        assert!(text.contains("renderDistance:6") && text.contains("fov:0.5") && !text.contains("lastServer") && !text.contains("key_"));
    }

    #[test]
    fn options_carry_data_version_for_key_names() {
        // без `version` игра 1.13+ читает `key.keyboard.…` как число и сбрасывает весь options.txt
        let cfg = FirstRun { preset: "weak".into(), overrides: [("key_key.ftbquests.quests".to_string(), "key.keyboard.grave.accent".to_string())].into(), ..Default::default() };
        let text = options_txt(&cfg, &author(), "1.20.1", false);
        assert!(text.contains("version:3465\n") && text.contains("key_key.ftbquests.quests:key.keyboard.grave.accent"), "{text}");
        let mut a = author();
        a.insert("version".into(), "3955".into());
        assert!(options_txt(&cfg, &a, "1.21.1", false).contains("version:3955\n"));
        // неизвестная версия без options.txt автора — строку не выдумываем
        assert!(!options_txt(&cfg, &author(), "1.12.2", false).contains("version:"));
        a.insert("version".into(), "3955\nlastServer:x".into());
        assert!(!options_txt(&cfg, &a, "1.12.2", false).contains("lastServer"));
    }

    #[test]
    fn personal_packs_dropped_from_player_options() {
        let mut a = author();
        a.insert("resourcePacks".into(), r#"["vanilla","file/vorda_studio_ru","file/Faithful.zip"]"#.into());
        keep_shipped_packs(&mut a, |n| n == "Faithful.zip");
        let cfg = FirstRun { preset: "normal".into(), ..Default::default() };
        let text = options_txt(&cfg, &a, "1.20.1", true);
        assert!(text.contains(r#"resourcePacks:["vanilla","file/Faithful.zip","file/vorda_studio_menu.zip"]"#), "{text}");
        assert!(!text.contains("vorda_studio_ru"), "{text}");
    }

    #[test]
    fn key_conflicts_found() {
        let c = key_conflicts(&author_keys(&author()));
        assert_eq!(c, vec![("key.keyboard.z".to_string(), vec!["key.jei".to_string(), "key.zoom".to_string()])]);
    }

    #[test]
    fn servers_dat_roundtrip() {
        let bytes = servers_dat(&[Server { name: "VORDA Hub".into(), address: "hub.playvorda.ru".into() }, Server { name: String::new(), address: "mc.example.com:25566".into() }]).unwrap();
        let (_, root) = crate::link::world::nbt::read(&bytes).unwrap();
        let Some(Tag::List(10, list)) = root.get("servers") else { panic!("нет списка") };
        assert_eq!(list.len(), 2);
        assert_eq!(list[1].get("name").and_then(Tag::text).as_deref(), Some("mc.example.com:25566"));
        assert!(servers_dat(&[Server { name: "x".into(), address: "bad address; rm".into() }]).is_err());
    }

    #[test]
    fn book_script_by_version() {
        let book = Book { title: "Добро пожаловать".into(), author: "Автор".into(), pages: vec!["Привет, 'мир'".into()] };
        assert!(book_script(&book, "1.18.2").unwrap().contains("onEvent('player.logged_in'"));
        let s = book_script(&book, "1.20.1").unwrap();
        assert!(s.contains("PlayerEvents.loggedIn") && s.contains("Item.of('minecraft:written_book', {title: "), "{s}");
        let s = book_script(&book, "1.21.1").unwrap();
        assert!(s.contains("written_book_content"), "{s}");
        assert!(book_script(&book, "1.12.2").is_err());
        assert!(book_script(&Book::default(), "1.20.1").is_err());
        assert!(book_script_with(&book, "1.18.2", true).unwrap().contains("CustomModelData: 7301"));
        assert!(book_script_with(&book, "1.20.1", true).unwrap().contains("CustomModelData: 7301"));
        assert!(book_script_with(&book, "1.21.1", true).unwrap().contains(",custom_model_data=7301]"));
        assert!(book_script_with(&book, "1.21.4", true).unwrap().contains("custom_model_data={floats:[7301f]}"));
        assert!(!book_script(&book, "1.21.4").unwrap().contains("custom_model_data"));
    }

    fn png(w: u32, h: u32, extra: usize) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        b.extend_from_slice(&w.to_be_bytes());
        b.extend_from_slice(&h.to_be_bytes());
        b.resize(b.len() + extra, 0);
        b
    }

    #[test]
    fn images_checked_by_purpose() {
        assert_eq!(png_size(&png(256, 128, 0)), Some((256, 128)));
        assert!(png_size(b"GIF89a....").is_none());
        assert!(check_image("icon", &png(256, 256, 10)).is_ok());
        assert!(check_image("icon", &png(256, 200, 10)).unwrap_err().contains("квадратной"));
        assert!(check_image("icon", &png(32, 32, 10)).unwrap_err().contains("от 64×64"));
        assert!(check_image("book_icon", &png(16, 16, 10)).is_ok());
        assert!(check_image("book_icon", &png(48, 48, 10)).is_err());
        assert!(check_image("book_icon", &png(64, 64, 300 * 1024)).unwrap_err().contains("КБ"));
        assert!(check_image("logo", &png(1024, 256, 10)).is_ok());
        assert!(check_image("logo", &png(256, 1024, 10)).is_err());
        assert!(check_image("panorama_3", &png(1024, 1024, 10)).is_ok());
        assert!(check_image("panorama_3", &png(1024, 512, 10)).is_err());
        assert!(check_image("icon", b"\xff\xd8\xff jpeg").unwrap_err().contains("PNG"));
    }

    #[test]
    fn menu_pack_has_meta_and_sounds() {
        assert_eq!(pack_format("1.20.1"), 15);
        assert_eq!(pack_format("1.21.1"), 34);
        assert_eq!(pack_format("1.16.5"), 6);
        let bytes = menu_pack(&MenuFiles { music: Some(b"OggS....".to_vec()), icon: Some(png(256, 256, 0)), ..Default::default() }, "1.20.1", "Заря").unwrap();
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        assert!(zip.by_name("pack.mcmeta").is_ok());
        assert!(zip.by_name("pack.png").is_ok());
        assert!(zip.by_name("assets/minecraft/sounds.json").is_ok());
        assert!(menu_pack(&MenuFiles::default(), "1.20.1", "x").is_err());
        assert!(menu_pack(&MenuFiles { icon: Some(png(256, 256, 0)), ..Default::default() }, "1.20.1", "x").is_err(), "одна иконка — не повод для ресурспака");
        // Иконка книги: 1.20.1 — overrides в модели, 1.21.4+ — описание предмета
        let old = menu_pack(&MenuFiles { book_icon: Some(png(16, 16, 0)), ..Default::default() }, "1.20.1", "x").unwrap();
        let mut z = zip::ZipArchive::new(Cursor::new(old)).unwrap();
        let mut model = String::new();
        std::io::Read::read_to_string(&mut z.by_name("assets/minecraft/models/item/written_book.json").unwrap(), &mut model).unwrap();
        assert!(model.contains("\"custom_model_data\": 7301"), "{model}");
        assert!(z.by_name("assets/vorda_studio/textures/item/starter_book.png").is_ok());
        let new = menu_pack(&MenuFiles { book_icon: Some(png(16, 16, 0)), ..Default::default() }, "1.21.4", "x").unwrap();
        let mut z = zip::ZipArchive::new(Cursor::new(new)).unwrap();
        assert!(z.by_name("assets/minecraft/items/written_book.json").is_ok());
        assert!(z.by_name("assets/minecraft/models/item/written_book.json").is_err());
    }
}
