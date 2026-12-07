//! Что в сборке можно перевести и что уже переведено. Только чтение: JAR модов, ресурспаки, `kubejs/`, квесты FTB,
//! словарь самой игры. Форматы — как у гида `/vorda` в моде (`mod/…/core/AtlasRead.java`, `AtlasQuests.java`):
//! - lang модов: `assets/<ns>/lang/en_us.json` (1.13+) или `en_us.lang` / `en_US.lang` (1.12.2 и старше);
//! - Patchouli: `assets/<ns>/patchouli_books/<книга>/en_us/**.json` (поля name, description, pages[].title/text);
//!   книги в `data/` ресурспаком не переопределить — они только считаются;
//! - FTB Quests: `config/ftbquests/quests/lang/en_us.snbt` (новые версии) или строки прямо в главах (старые);
//! - словарь игры: `en_us.json` из клиентского JAR и `ru_ru.json` из ассетов этой версии.
use super::fmt::{self, Kind};
use crate::util;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{Read, Seek};
use std::path::Path;

const LANG_LIMIT: u64 = 8 * 1024 * 1024;
const BOOK_LIMIT: u64 = 1024 * 1024;
const QUEST_LIMIT: u64 = 4 * 1024 * 1024;
const BOOK_FILES_MAX: usize = 6000;
const QUEST_FILES_MAX: usize = 2000;
/// Наша папка ресурспака: её переводы — наши, а не автора; при чтении паков пропускаем.
pub const PACK_DIR: &str = "vorda_studio_ru";
/// Поля страниц Patchouli, которые видит игрок.
const BOOK_FIELDS: &[&str] = &["name", "description", "title", "text", "subtitle"];
/// Поля квестов FTB со словами для игрока (в старом формате — прямо в главах).
const QUEST_FIELDS: &[&str] = &["title", "subtitle", "description", "text"];

#[derive(Clone, Debug)]
pub struct Source {
    /// `mod:<файл>`, `kubejs`, `quests`, `book:<ns>/<книга>`
    pub id: String,
    pub title: String,
    pub kind: Kind,
    pub version: Option<String>,
    pub mod_id: Option<String>,
    /// Почему часть строк не переводится (книга в data/, скрипты KubeJS…)
    pub note: Option<String>,
}

#[derive(Clone, Debug)]
pub struct RawLine {
    pub src: usize,
    pub kind: Kind,
    /// Ключ внутри источника: lang-ключ, `<ns>/<книга>/<файл>#pages.2.text`, `chapters/x.snbt#3`
    pub key: String,
    /// Пространство имён (для `assets/<ns>/lang/ru_ru.json` нашего ресурспака)
    pub ns: String,
    pub en: String,
    /// Перевод, который уже есть: в самом моде (`own`) или в ресурспаке/файле автора (`!own`)
    pub ru: Option<(String, bool)>,
}

/// Книга Patchouli: английский файл целиком — русский файл пишется копией с переведёнными полями.
#[derive(Clone, Debug)]
pub struct BookDoc {
    pub ns: String,
    pub book: String,
    pub rel: String,
    pub en: Value,
    pub ru: Option<Value>,
}

/// Строка внутри главы старого формата FTB: где лежит в файле (байты, вместе с кавычками).
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub value: String,
}

#[derive(Clone, Debug)]
pub struct QuestFile {
    pub rel: String,
    pub spans: Vec<Span>,
}

#[derive(Clone, Debug, Default)]
pub enum Quests {
    #[default]
    None,
    /// `lang/en_us.snbt`: ключ → список ли (описания — списком строк)
    Lang { lists: HashMap<String, bool> },
    Inline { files: Vec<QuestFile> },
}

#[derive(Clone, Debug, Default)]
pub struct Scan {
    pub minecraft: String,
    /// 1.12.2 и старше: .lang вместо .json
    pub legacy: bool,
    pub sources: Vec<Source>,
    pub lines: Vec<RawLine>,
    pub books: Vec<BookDoc>,
    pub quests: Quests,
    /// Словарь игры: английское название → русское (только однозначные)
    pub game: HashMap<String, String>,
    /// Подсказки в скриптах KubeJS (только считаем)
    pub script_lines: usize,
    /// Книги в data/ — их не переопределить ресурспаком
    pub data_books: usize,
}

pub fn minor_of(minecraft: &str) -> u32 {
    let mut p = minecraft.split('.');
    match (p.next().and_then(|a| a.parse::<u32>().ok()), p.next().and_then(|b| b.parse::<u32>().ok())) {
        (Some(1), Some(minor)) => minor,
        (Some(major), _) if major >= 20 => 99, // 26.1 и дальше
        _ => 99,
    }
}

// ---------------------------------------------------------------------------------------------
// Разбор lang
// ---------------------------------------------------------------------------------------------

/// lang JSON: плоский объект строк. Бывают BOM, комментарии `//` и запятая перед `}` — терпим.
pub fn parse_lang_json(bytes: &[u8]) -> BTreeMap<String, String> {
    let bytes = util::strip_bom(bytes);
    let value: Option<Value> = serde_json::from_slice(bytes).ok().or_else(|| {
        let text = String::from_utf8_lossy(bytes);
        let cleaned: String = text.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        let cleaned = cleaned.replace(",\n}", "\n}").replace(",}", "}");
        serde_json::from_str(&cleaned).ok()
    });
    let mut out = BTreeMap::new();
    if let Some(Value::Object(map)) = value {
        for (k, v) in map {
            if let Value::String(s) = v {
                if !k.is_empty() && k.len() <= 300 {
                    out.insert(k, s);
                }
            }
        }
    }
    out
}

/// Старый `.lang`: `key=value` построчно, `#` — комментарий. `\n` внутри значения остаётся двумя символами.
pub fn parse_lang_legacy(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let k = k.trim();
            if !k.is_empty() && k.len() <= 300 {
                out.insert(k.to_string(), v.to_string());
            }
        }
    }
    out
}

fn read_entry<R: Read + Seek>(zip: &mut zip::ZipArchive<R>, name: &str, limit: u64) -> Option<Vec<u8>> {
    let file = zip.by_name(name).ok()?;
    if file.size() > limit || file.is_dir() {
        return None;
    }
    let mut bytes = Vec::with_capacity(file.size() as usize);
    file.take(limit + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= limit).then_some(bytes)
}

fn lang_of(bytes: &[u8], legacy: bool) -> BTreeMap<String, String> {
    if legacy { parse_lang_legacy(&String::from_utf8_lossy(bytes)) } else { parse_lang_json(bytes) }
}

fn valid_ns(ns: &str) -> bool {
    (1..=64).contains(&ns.len()) && ns.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b))
}

// ---------------------------------------------------------------------------------------------
// Архив или папка — одинаково
// ---------------------------------------------------------------------------------------------

/// Файлы источника: JAR/ZIP или папка (ресурспак-папка, `kubejs/`).
pub trait Files {
    fn names(&self) -> Vec<String>;
    fn read(&mut self, name: &str, limit: u64) -> Option<Vec<u8>>;
}

pub struct ZipFiles<R: Read + Seek>(pub zip::ZipArchive<R>);
impl<R: Read + Seek> Files for ZipFiles<R> {
    fn names(&self) -> Vec<String> {
        self.0.file_names().map(str::to_owned).collect()
    }
    fn read(&mut self, name: &str, limit: u64) -> Option<Vec<u8>> {
        read_entry(&mut self.0, name, limit)
    }
}

pub struct DirFiles {
    pub root: std::path::PathBuf,
}
impl Files for DirFiles {
    fn names(&self) -> Vec<String> {
        let mut out = Vec::new();
        walk(&self.root, "", &mut out, 0);
        out
    }
    fn read(&mut self, name: &str, limit: u64) -> Option<Vec<u8>> {
        let rel = util::safe_relative(name)?;
        util::read_limited(&self.root.join(rel), limit).ok().flatten()
    }
}

fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>, depth: usize) {
    if depth > 12 || out.len() > 50_000 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.filter_map(Result::ok) {
        let Ok(meta) = fs::symlink_metadata(e.path()) else { continue };
        if util::is_link(&meta) {
            continue;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        let rel = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
        if meta.is_dir() {
            walk(&e.path(), &rel, out, depth + 1);
        } else if meta.is_file() {
            out.push(rel);
        }
    }
}

pub fn open_zip(path: &Path) -> Option<ZipFiles<fs::File>> {
    let file = fs::File::open(path).ok()?;
    zip::ZipArchive::new(file).ok().map(ZipFiles)
}

// ---------------------------------------------------------------------------------------------
// Один источник: lang + книги
// ---------------------------------------------------------------------------------------------

/// Строки lang и книги Patchouli одного архива/папки. `src` — индекс источника в `scan.sources`.
pub fn read_assets(files: &mut dyn Files, src: usize, legacy: bool, scan: &mut Scan) -> usize {
    let names = files.names();
    let mut found = 0;
    for name in &names {
        let Some(rest) = name.strip_prefix("assets/") else { continue };
        let Some((ns, tail)) = rest.split_once('/') else { continue };
        if !valid_ns(ns) || ns == "minecraft" || ns == "realms" {
            continue;
        }
        let is_en = if legacy { tail.eq_ignore_ascii_case("lang/en_us.lang") } else { tail == "lang/en_us.json" };
        if !is_en {
            continue;
        }
        let Some(bytes) = files.read(name, LANG_LIMIT) else { continue };
        let en = lang_of(&bytes, legacy);
        let mut ru = BTreeMap::new();
        let ru_names: Vec<String> = if legacy {
            vec![format!("assets/{ns}/lang/ru_ru.lang"), format!("assets/{ns}/lang/ru_RU.lang")]
        } else {
            vec![format!("assets/{ns}/lang/ru_ru.json")]
        };
        for r in ru_names {
            if let Some(b) = files.read(&r, LANG_LIMIT) {
                ru.extend(lang_of(&b, legacy));
            }
        }
        for (key, value) in en {
            if value.trim().is_empty() {
                continue;
            }
            let own = ru.get(&key).filter(|r| !r.trim().is_empty()).map(|r| (r.clone(), true));
            scan.lines.push(RawLine { src, kind: Kind::Lang, key, ns: ns.to_string(), en: value, ru: own });
            found += 1;
        }
    }
    found += read_books(files, &names, src, scan);
    found
}

/// Книги Patchouli в assets: строки полей + сам документ (для русского файла).
fn read_books(files: &mut dyn Files, names: &[String], src: usize, scan: &mut Scan) -> usize {
    let mut found = 0;
    let mut docs = 0;
    for name in names {
        let parts: Vec<&str> = name.split('/').collect();
        // data/<ns>/patchouli_books/<книга>/en_us/... — не переопределить ресурспаком: только считаем
        if parts.len() >= 6 && parts[0] == "data" && parts[2] == "patchouli_books" && parts[4] == "en_us" && name.ends_with(".json") {
            scan.data_books += 1;
            continue;
        }
        if parts.len() < 6 || parts[0] != "assets" || parts[2] != "patchouli_books" || parts[4] != "en_us" || !name.ends_with(".json") {
            continue;
        }
        let (ns, book) = (parts[1], parts[3]);
        if !valid_ns(ns) || !valid_ns(book) || docs >= BOOK_FILES_MAX {
            continue;
        }
        let rel = parts[5..].join("/");
        let Some(bytes) = files.read(name, BOOK_LIMIT) else { continue };
        let Ok(en) = serde_json::from_slice::<Value>(util::strip_bom(&bytes)) else { continue };
        let ru_name = format!("assets/{ns}/patchouli_books/{book}/ru_ru/{rel}");
        let ru = files.read(&ru_name, BOOK_LIMIT).and_then(|b| serde_json::from_slice::<Value>(util::strip_bom(&b)).ok());
        let mut fields = Vec::new();
        book_fields(&en, "", &mut fields, 0);
        for (path, text) in fields {
            if text.trim().is_empty() {
                continue;
            }
            let own = ru.as_ref().and_then(|r| value_at(r, &path)).filter(|t| !t.trim().is_empty() && *t != text).map(|t| (t, true));
            scan.lines.push(RawLine { src, kind: Kind::Book, key: format!("{ns}/{book}/{rel}#{path}"), ns: ns.to_string(), en: text, ru: own });
            found += 1;
        }
        scan.books.push(BookDoc { ns: ns.to_string(), book: book.to_string(), rel, en, ru });
        docs += 1;
    }
    found
}

/// Текстовые поля книги: name, description, pages[i].text… Путь — `pages.2.text`.
pub fn book_fields(v: &Value, path: &str, out: &mut Vec<(String, String)>, depth: usize) {
    if depth > 6 {
        return;
    }
    match v {
        Value::Object(map) => {
            for (k, child) in map {
                let p = if path.is_empty() { k.clone() } else { format!("{path}.{k}") };
                match child {
                    Value::String(s) if BOOK_FIELDS.contains(&k.as_str()) && depth <= 2 => out.push((p, s.clone())),
                    Value::Array(_) if k == "pages" && depth == 0 => book_fields(child, &p, out, depth + 1),
                    _ => {}
                }
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                book_fields(item, &format!("{path}.{i}"), out, depth + 1);
            }
        }
        _ => {}
    }
}

pub fn value_at(v: &Value, path: &str) -> Option<String> {
    let mut cur = v;
    for seg in path.split('.') {
        cur = match seg.parse::<usize>() {
            Ok(i) => cur.get(i)?,
            Err(_) => cur.get(seg)?,
        };
    }
    cur.as_str().map(str::to_owned)
}

pub fn set_at(v: &mut Value, path: &str, text: &str) -> bool {
    let mut cur = v;
    for seg in path.split('.') {
        let next = match seg.parse::<usize>() {
            Ok(i) => cur.get_mut(i),
            Err(_) => cur.get_mut(seg),
        };
        match next {
            Some(n) => cur = n,
            None => return false,
        }
    }
    if cur.is_string() {
        *cur = Value::String(text.to_string());
        true
    } else {
        false
    }
}

// ---------------------------------------------------------------------------------------------
// Ресурспаки автора: их ru_ru — уже готовый перевод
// ---------------------------------------------------------------------------------------------

/// Включённые в options.txt ресурспаки (кроме нашего): `file/X.zip` → путь.
pub fn enabled_packs(dir: &Path) -> Vec<std::path::PathBuf> {
    let text = fs::read_to_string(dir.join("options.txt")).unwrap_or_default();
    let raw = text.lines().find_map(|l| l.strip_prefix("resourcePacks:")).unwrap_or("[]");
    let list: Vec<String> = serde_json::from_str(raw).unwrap_or_default();
    list.iter()
        .filter_map(|p| p.strip_prefix("file/").or(Some(p.as_str())).filter(|n| *n != "vanilla" && *n != "fabric" && !n.is_empty()))
        .filter(|n| *n != PACK_DIR && util::valid_file_name(n))
        .map(|n| dir.join("resourcepacks").join(n))
        .filter(|p| p.exists())
        .collect()
}

/// Ключ → русский из ресурспаков автора (поздние в списке побеждают — как в игре).
pub fn pack_russian(dir: &Path, legacy: bool) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for path in enabled_packs(dir) {
        let mut files: Box<dyn Files> = if path.is_dir() {
            Box::new(DirFiles { root: path.clone() })
        } else {
            match open_zip(&path) {
                Some(z) => Box::new(z),
                None => continue,
            }
        };
        for name in files.names() {
            let lower = name.to_ascii_lowercase();
            let ok = if legacy { lower.ends_with("/lang/ru_ru.lang") } else { lower.ends_with("/lang/ru_ru.json") };
            if !ok || !lower.starts_with("assets/") {
                continue;
            }
            if let Some(bytes) = files.read(&name, LANG_LIMIT) {
                out.extend(lang_of(&bytes, legacy));
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// FTB Quests
// ---------------------------------------------------------------------------------------------

/// Плоские ключи lang-файла FTB: `{quest: {X: {title: …}}}` и `quest.X.title: …` → `quest.X.title`.
/// Список строк → строки через `\n` (и пометка «список» — писать назад тоже списком).
pub fn flatten_ftb(v: &Value, prefix: &str, out: &mut Vec<(String, String, bool)>, depth: usize) {
    let Value::Object(map) = v else { return };
    if depth > 8 {
        return;
    }
    for (k, child) in map {
        let key = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
        match child {
            Value::String(s) => out.push((key, s.clone(), false)),
            Value::Array(items) => {
                let lines: Vec<&str> = items.iter().filter_map(Value::as_str).collect();
                if !lines.is_empty() {
                    out.push((key, lines.join("\n"), true));
                }
            }
            Value::Object(_) => flatten_ftb(child, &key, out, depth + 1),
            _ => {}
        }
    }
}

fn read_text(path: &Path, limit: u64) -> Option<String> {
    util::read_limited(path, limit).ok().flatten().map(|b| String::from_utf8_lossy(util::strip_bom(&b)).into_owned())
}

pub fn quests_dir(dir: &Path) -> std::path::PathBuf {
    dir.join("config").join("ftbquests").join("quests")
}

/// Квесты сборки: lang-файл или строки в главах.
pub fn read_quests(dir: &Path, src: usize, scan: &mut Scan) -> usize {
    let base = quests_dir(dir);
    if !util::real_dir(&base) {
        return 0;
    }
    let en_path = base.join("lang").join("en_us.snbt");
    if let Some(text) = read_text(&en_path, QUEST_LIMIT) {
        let Some(en) = crate::guide::parse_snbt(&text) else { return 0 };
        let ru = read_text(&base.join("lang").join("ru_ru.snbt"), QUEST_LIMIT).and_then(|t| crate::guide::parse_snbt(&t));
        let mut ru_flat = Vec::new();
        if let Some(r) = &ru {
            flatten_ftb(r, "", &mut ru_flat, 0);
        }
        let ru_map: HashMap<String, String> = ru_flat.into_iter().map(|(k, v, _)| (k, v)).collect();
        let mut flat = Vec::new();
        flatten_ftb(&en, "", &mut flat, 0);
        let mut lists = HashMap::new();
        let mut found = 0;
        for (key, text, list) in flat {
            if text.trim().is_empty() {
                continue;
            }
            lists.insert(key.clone(), list);
            let own = ru_map.get(&key).filter(|r| !r.trim().is_empty()).map(|r| (r.clone(), false));
            scan.lines.push(RawLine { src, kind: Kind::Quest, key, ns: String::new(), en: text, ru: own });
            found += 1;
        }
        scan.quests = Quests::Lang { lists };
        return found;
    }
    // Старый формат: строки прямо в главах (и в файлах квестов у 1.16).
    let mut paths = Vec::new();
    snbt_files(&base, &mut paths, 0);
    paths.sort();
    let mut files = Vec::new();
    let mut found = 0;
    for path in paths {
        let Some(text) = read_text(&path, QUEST_LIMIT) else { continue };
        let Ok(rel) = path.strip_prefix(&base) else { continue };
        let rel = rel.to_string_lossy().replace('\\', "/");
        if rel.starts_with("lang/") {
            continue;
        }
        let spans: Vec<Span> = snbt_spans(&text).into_iter().filter(|s| !s.value.trim().is_empty() && !s.value.trim_start().starts_with('{')).collect();
        for (i, s) in spans.iter().enumerate() {
            scan.lines.push(RawLine { src, kind: Kind::Quest, key: format!("{rel}#{i}"), ns: String::new(), en: s.value.clone(), ru: None });
            found += 1;
        }
        if !spans.is_empty() {
            files.push(QuestFile { rel, spans });
        }
    }
    if !files.is_empty() {
        scan.quests = Quests::Inline { files };
    }
    found
}

fn snbt_files(dir: &Path, out: &mut Vec<std::path::PathBuf>, depth: usize) {
    if depth > 4 || out.len() >= QUEST_FILES_MAX {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.filter_map(Result::ok) {
        let p = e.path();
        if util::real_dir(&p) {
            snbt_files(&p, out, depth + 1);
        } else if p.extension().is_some_and(|x| x == "snbt") && util::real_file(&p) && out.len() < QUEST_FILES_MAX {
            out.push(p);
        }
    }
}

/// Строки-значения ключей title/subtitle/description/text в SNBT — с точным местом в тексте, чтобы заменить
/// только их и не переписать файл автора целиком. Комментариев в SNBT FTB нет.
pub fn snbt_spans(text: &str) -> Vec<Span> {
    let s = text.as_bytes();
    let mut out = Vec::new();
    // (список ли, ключ контейнера)
    let mut stack: Vec<(bool, Option<String>)> = Vec::new();
    let mut pending: Option<String> = None;
    let mut i = 0;
    let skip_ws = |i: &mut usize| {
        while *i < s.len() && (s[*i].is_ascii_whitespace() || s[*i] == b',') {
            *i += 1;
        }
    };
    while i < s.len() {
        skip_ws(&mut i);
        if i >= s.len() || stack.len() > 64 {
            break;
        }
        match s[i] {
            b'{' => {
                stack.push((false, pending.take()));
                i += 1;
            }
            b'[' => {
                stack.push((true, pending.take()));
                i += 1;
                // типизированные массивы [I; 1, 2]
                if i + 1 < s.len() && matches!(s[i], b'I' | b'L' | b'B') && s[i + 1] == b';' {
                    i += 2;
                }
            }
            b'}' | b']' => {
                stack.pop();
                pending = None;
                i += 1;
            }
            b'"' | b'\'' => {
                let start = i;
                let Some((value, end)) = quoted(s, i) else { break };
                i = end;
                let mut j = i;
                while j < s.len() && (s[j] == b' ' || s[j] == b'\t') {
                    j += 1;
                }
                let in_object = stack.last().is_some_and(|t| !t.0);
                if in_object && j < s.len() && s[j] == b':' {
                    pending = Some(value);
                    i = j + 1;
                    continue;
                }
                let key = if stack.last().is_some_and(|t| t.0) { stack.last().and_then(|t| t.1.clone()) } else { pending.take() };
                if key.is_some_and(|k| QUEST_FIELDS.contains(&k.as_str())) {
                    out.push(Span { start, end, value });
                }
            }
            _ => {
                let start = i;
                while i < s.len() && !s[i].is_ascii_whitespace() && !b",:{}[]\"'".contains(&s[i]) {
                    i += 1;
                }
                if i == start {
                    i += 1; // одиночный «:» и прочее
                    continue;
                }
                let word = String::from_utf8_lossy(&s[start..i]).into_owned();
                let mut j = i;
                while j < s.len() && (s[j] == b' ' || s[j] == b'\t') {
                    j += 1;
                }
                if stack.last().is_some_and(|t| !t.0) && j < s.len() && s[j] == b':' {
                    pending = Some(word);
                    i = j + 1;
                } else {
                    pending = None;
                }
            }
        }
    }
    out
}

/// Строка в кавычках с экранированием `\"`, `\\`, `\n` → (значение, позиция после закрывающей кавычки).
fn quoted(s: &[u8], at: usize) -> Option<(String, usize)> {
    let q = s[at];
    let mut bytes = Vec::new();
    let mut i = at + 1;
    while i < s.len() {
        match s[i] {
            b'\\' if i + 1 < s.len() => {
                match s[i + 1] {
                    b'n' => bytes.push(b'\n'),
                    b't' => bytes.push(b'\t'),
                    other => bytes.push(other),
                }
                i += 2;
            }
            c if c == q => return Some((String::from_utf8_lossy(&bytes).into_owned(), i + 1)),
            c => {
                bytes.push(c);
                i += 1;
            }
        }
    }
    None
}

/// Строка SNBT в двойных кавычках.
pub fn snbt_quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

// ---------------------------------------------------------------------------------------------
// Скрипты KubeJS — только считаем подсказки
// ---------------------------------------------------------------------------------------------

pub fn count_script_lines(dir: &Path) -> usize {
    let mut names = Vec::new();
    walk(&dir.join("kubejs").join("client_scripts"), "", &mut names, 0);
    let mut n = 0;
    for name in names.iter().filter(|n| n.ends_with(".js")).take(500) {
        let Some(text) = read_text(&dir.join("kubejs").join("client_scripts").join(name), 2 * 1024 * 1024) else { continue };
        n += text.lines().filter(|l| (l.contains("tooltip") || l.contains("Text.of(")) && (l.contains('\'') || l.contains('"'))).count();
    }
    n
}

// ---------------------------------------------------------------------------------------------
// Словарь игры: официальные русские названия ванили
// ---------------------------------------------------------------------------------------------

const GAME_PREFIXES: &[&str] = &["item.minecraft.", "block.minecraft.", "entity.minecraft.", "effect.minecraft.", "enchantment.minecraft.", "biome.minecraft.", "fluid.minecraft."];

/// `en_us.json` из клиентского JAR этой версии и `ru_ru.json` из её ассетов → «Iron Ingot» → «Железный слиток».
/// Названия, которые переводятся по-разному в разных ключах, выбрасываются (неоднозначно).
pub fn game_dictionary(minecraft_root: &Path, minecraft: &str) -> HashMap<String, String> {
    let legacy = minor_of(minecraft) < 13;
    let version = minecraft_root.join("versions").join(minecraft);
    let Some(mut jar) = open_zip(&version.join(format!("{minecraft}.jar"))) else { return HashMap::new() };
    let en_name = if legacy { "assets/minecraft/lang/en_us.lang" } else { "assets/minecraft/lang/en_us.json" };
    let Some(en) = jar.read(en_name, LANG_LIMIT).map(|b| lang_of(&b, legacy)) else { return HashMap::new() };
    let Some(ru) = game_russian(minecraft_root, &version, minecraft, legacy) else { return HashMap::new() };
    dictionary_from(&en, &ru)
}

pub fn dictionary_from(en: &BTreeMap<String, String>, ru: &BTreeMap<String, String>) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = HashMap::new();
    let mut bad: HashSet<String> = HashSet::new();
    for (key, en_text) in en {
        if !GAME_PREFIXES.iter().any(|p| key.starts_with(p)) || key.matches('.').count() > 2 {
            continue;
        }
        let Some(ru_text) = ru.get(key) else { continue };
        if en_text.len() > 48 || ru_text.trim().is_empty() || en_text.contains('%') {
            continue;
        }
        match out.get(en_text) {
            Some(prev) if prev != ru_text => {
                bad.insert(en_text.clone());
            }
            _ => {
                out.insert(en_text.clone(), ru_text.clone());
            }
        }
    }
    for b in bad {
        out.remove(&b);
    }
    out
}

fn game_russian(root: &Path, version: &Path, minecraft: &str, legacy: bool) -> Option<BTreeMap<String, String>> {
    let profile: Value = util::read_json(&version.join(format!("{minecraft}.json")), 4 * 1024 * 1024).ok().flatten()?;
    let index_id = profile.get("assetIndex").and_then(|a| a.get("id")).and_then(Value::as_str)?;
    if !util::valid_file_name(index_id) {
        return None;
    }
    let index: Value = util::read_json(&root.join("assets").join("indexes").join(format!("{index_id}.json")), 32 * 1024 * 1024).ok().flatten()?;
    let objects: &Map<String, Value> = index.get("objects")?.as_object()?;
    let names: &[&str] = if legacy { &["minecraft/lang/ru_ru.lang", "minecraft/lang/ru_RU.lang"] } else { &["minecraft/lang/ru_ru.json"] };
    let hash = names.iter().find_map(|n| objects.get(*n)).and_then(|o| o.get("hash")).and_then(Value::as_str)?;
    if !util::is_hex(hash, 40) {
        return None;
    }
    let bytes = util::read_limited(&root.join("assets").join("objects").join(&hash[..2]).join(hash), LANG_LIMIT).ok().flatten()?;
    Some(lang_of(&bytes, legacy))
}

// ---------------------------------------------------------------------------------------------
// Формат ресурспака этой версии
// ---------------------------------------------------------------------------------------------

/// `pack_format` ресурспака: из version.json клиентского JAR, если он есть, иначе по таблице (как в 1.x).
pub fn pack_format(minecraft_root: &Path, minecraft: &str) -> u32 {
    let jar = minecraft_root.join("versions").join(minecraft).join(format!("{minecraft}.jar"));
    if let Some(mut z) = open_zip(&jar) {
        if let Some(v) = z.read("version.json", 64 * 1024).and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
            let f = v.get("pack_version").and_then(|p| p.get("resource").or_else(|| p.get("resource_major"))).and_then(Value::as_u64);
            if let Some(f) = f.filter(|f| (1..10_000).contains(f)) {
                return f as u32;
            }
        }
    }
    pack_format_table(minecraft)
}

pub fn pack_format_table(minecraft: &str) -> u32 {
    let minor = minor_of(minecraft);
    let patch: u32 = minecraft.split('.').nth(2).and_then(|p| p.parse().ok()).unwrap_or(0);
    match minor {
        99 => 64,
        21 => match patch {
            0 | 1 => 34,
            2 | 3 => 42,
            4 => 46,
            5 => 55,
            6 => 63,
            7 | 8 => 64,
            _ => 69,
        },
        20 => match patch {
            0 | 1 => 15,
            2 => 18,
            3 | 4 => 22,
            _ => 32,
        },
        19 => match patch {
            0..=2 => 9,
            3 => 12,
            _ => 13,
        },
        18 => 8,
        17 => 7,
        16 => 6,
        15 => 5,
        13 | 14 => 4,
        11 | 12 => 3,
        9 | 10 => 2,
        _ => 1,
    }
}

/// Не переводится ли строка автоматически без ИИ: без букв, идентификатор или название из словаря игры.
pub fn auto_russian(en: &str, game: &HashMap<String, String>) -> Option<(String, &'static str)> {
    if fmt::untranslatable(en) {
        return Some((en.to_string(), "same"));
    }
    game.get(en).map(|r| (r.clone(), "game"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn lang_files_with_comments_and_legacy_format() {
        let j = parse_lang_json(b"\xEF\xBB\xBF{\n// mod\n\"item.x.a\": \"Gear\",\n\"n\": 5,\n\"item.x.b\": \"Plate\",\n}");
        assert_eq!(j.get("item.x.a").map(String::as_str), Some("Gear"));
        assert_eq!(j.len(), 2, "числа не строки — пропущены");
        let l = parse_lang_legacy("# c\nitem.x.name=Copper Gear\ntile.y.name=Line one\\nLine two\n");
        assert_eq!(l["tile.y.name"], "Line one\\nLine two");
    }

    #[test]
    fn book_fields_only_player_text() {
        let doc = json!({"name": "Mana", "icon": "minecraft:book", "category": "x:basics",
            "pages": [{"type": "patchouli:text", "text": "Mana is $(item)power$()."}, {"type": "patchouli:spotlight", "item": "x:jar", "title": "Jar", "text": "Holds mana."}]});
        let mut f = Vec::new();
        book_fields(&doc, "", &mut f, 0);
        let mut keys: Vec<&str> = f.iter().map(|(k, _)| k.as_str()).collect();
        keys.sort();
        assert_eq!(keys, vec!["name", "pages.0.text", "pages.1.text", "pages.1.title"]);
        let mut ru = doc.clone();
        assert!(set_at(&mut ru, "pages.1.title", "Банка"));
        assert_eq!(value_at(&ru, "pages.1.title").as_deref(), Some("Банка"));
        assert!(!set_at(&mut ru, "pages.1.item.x", "nope"));
    }

    #[test]
    fn ftb_lang_flattens_nested_and_lists() {
        let v = json!({"chapter.0A.title": "Start", "quest": {"1B": {"title": "Iron", "quest_desc": ["Line A", "Line B"]}}});
        let mut out = Vec::new();
        flatten_ftb(&v, "", &mut out, 0);
        out.sort();
        assert_eq!(out[0], ("chapter.0A.title".into(), "Start".into(), false));
        assert!(out.contains(&("quest.1B.quest_desc".into(), "Line A\nLine B".into(), true)));
    }

    #[test]
    fn snbt_spans_find_only_player_text_and_exact_places() {
        let text = "{\n\tid: \"0A1B\"\n\ttitle: \"Getting Started\"\n\tquests: [{\n\t\tdescription: [\n\t\t\t\"Craft a \\\"table\\\"\"\n\t\t\t\"{@pagebreak}\"\n\t\t]\n\t\ticon: \"minecraft:stone\"\n\t\tsubtitle: 'Easy'\n\t\ttasks: [{ type: \"item\", item: \"minecraft:oak_log\", title: \"Logs\" }]\n\t}]\n}";
        let spans = snbt_spans(text);
        let values: Vec<&str> = spans.iter().map(|s| s.value.as_str()).collect();
        assert_eq!(values, vec!["Getting Started", "Craft a \"table\"", "{@pagebreak}", "Easy", "Logs"]);
        let s = &spans[1];
        assert_eq!(&text[s.start..s.end], "\"Craft a \\\"table\\\"\"");
        assert_eq!(snbt_quote("Скрафти \"стол\"\nи всё"), "\"Скрафти \\\"стол\\\"\\nи всё\"");
    }

    #[test]
    fn game_dictionary_keeps_only_unambiguous_names() {
        let en: BTreeMap<String, String> = [("item.minecraft.iron_ingot", "Iron Ingot"), ("block.minecraft.oak_log", "Oak Log"), ("item.minecraft.a", "Same"), ("block.minecraft.b", "Same"), ("gui.done", "Done"), ("item.minecraft.potion.effect.x", "Potion of X")]
            .into_iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let ru: BTreeMap<String, String> = [("item.minecraft.iron_ingot", "Железный слиток"), ("block.minecraft.oak_log", "Дубовое бревно"), ("item.minecraft.a", "Один"), ("block.minecraft.b", "Другой"), ("gui.done", "Готово")]
            .into_iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let d = dictionary_from(&en, &ru);
        assert_eq!(d.get("Iron Ingot").map(String::as_str), Some("Железный слиток"));
        assert!(!d.contains_key("Same"), "неоднозначное — выброшено");
        assert!(!d.contains_key("Done"), "меню игры — не словарь названий");
        assert_eq!(auto_russian("Oak Log", &d).map(|x| x.1), Some("game"));
        assert_eq!(auto_russian("42", &d).map(|x| x.1), Some("same"));
    }

    #[test]
    fn pack_formats_by_version() {
        assert_eq!(pack_format_table("1.20.1"), 15);
        assert_eq!(pack_format_table("1.21.1"), 34);
        assert_eq!(pack_format_table("1.21.4"), 46);
        assert_eq!(pack_format_table("1.19.2"), 9);
        assert_eq!(pack_format_table("1.12.2"), 3);
        assert_eq!(minor_of("1.7.10"), 7);
    }
}
