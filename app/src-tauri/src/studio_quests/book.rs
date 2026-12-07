//! Студия · квесты: книга FTB Quests сборки — чтение в модель для интерфейса и запись правок обратно.
//!
//! Форматы (все встречаются в каталоге):
//! - **1.12** (`config/ftbquests/normal/`): папка на главу, файл на квест, id — имена файлов (8 hex). Только чтение.
//! - **1.15–1.16 ранние** (`quests/chapters/<папка>/chapter.snbt` + файл на квест). Только чтение.
//! - **1.16.5–1.20** (`quests/chapters/<имя>.snbt`): глава — один файл, тексты прямо в нём (`title`, `description`).
//! - **1.21** (то же + `quests/lang/`): тексты — в `lang/<язык>.snbt` или `lang/<язык>/chapters/<глава>.snbt`.
//! - **26.x** (`*.json5`): как 1.21, но JSON5.
//!
//! Запись — только поля, которые знает Студия; всё остальное в узлах (картинки глав, NBT предметов, поля модов,
//! комментарии) остаётся как было, нетронутые файлы не переписываются. Чтение формата — как у гида
//! (`mod/.../core/AtlasQuests.java`, `guide.rs`).

use super::json::{self, obj, Obj};
use super::snbt::{self, Dialect, Doc, Node, Val};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_FILES: usize = 6000;
const MAX_FILE: u64 = 8 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Legacy112,
    Folder116,
    Snbt,
    Json5,
}

impl Format {
    pub fn id(self) -> &'static str {
        match self {
            Format::Legacy112 => "legacy112",
            Format::Folder116 => "folder116",
            Format::Snbt => "snbt",
            Format::Json5 => "json5",
        }
    }
}

/// Где лежат тексты квестов.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LangMode {
    /// В самих файлах глав (`title:`), до FTB Quests 1.21.
    Inline,
    /// `lang/<язык>.snbt` — один файл на язык.
    Single,
    /// `lang/<язык>/chapters/<глава>.snbt` + `lang/<язык>/{chapter,chapter_group,file,reward_table}.snbt`.
    Split,
}

/// Как записан предмет: `"minecraft:stone"` (≤1.20 без NBT), `{ Count: 1b, id: … }` (≤1.20), `{ count: 1, id: … }` (1.21+).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemStyle {
    Plain,
    Legacy,
    Modern,
}

pub struct File {
    pub rel: String,
    pub doc: Doc,
    pub rev: String,
    pub new: bool,
}

impl File {
    pub(super) fn create(rel: String, dialect: Dialect, crlf: bool) -> File {
        File {
            rel,
            doc: Doc::new(dialect, crlf),
            rev: String::new(),
            new: true,
        }
    }
}

pub struct Book {
    /// Папка сборки.
    pub dir: PathBuf,
    /// `config/ftbquests/quests` или `…/normal` (1.12).
    pub base: String,
    pub format: Format,
    pub lang_mode: LangMode,
    pub item_style: ItemStyle,
    pub data: Option<File>,
    pub groups: Option<File>,
    pub chapters: Vec<File>,
    pub tables: Vec<File>,
    /// Языковые файлы: язык → файлы.
    pub lang: BTreeMap<String, Vec<File>>,
    /// Модель книги «только чтение» (папки в `quests/chapters`) собирается сразу при чтении.
    pub legacy: Option<Node>,
    /// Книга 1.12: чтение и запись по своим правилам (`legacy.rs`).
    pub old: Option<super::legacy::Old>,
    pub problems: Vec<(String, String)>,
    /// Переводы `{ключ}` из ресурсов KubeJS/ресурспаков сборки (ATM 9 пишет названия так).
    pub resource_lang: HashMap<String, String>,
    crlf: bool,
}

pub fn fnv(text: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in text.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn read_text(p: &Path) -> Option<String> {
    let meta = fs::metadata(p).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return None;
    }
    let bytes = fs::read(p).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn list_files(dir: &Path, ext: &[&str], depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 6 || out.len() >= MAX_FILES {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = rd.filter_map(Result::ok).map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let Ok(meta) = fs::symlink_metadata(&p) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            list_files(&p, ext, depth + 1, out);
        } else if p
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| ext.contains(&e))
        {
            out.push(p);
        }
    }
}

fn rel_of(dir: &Path, p: &Path) -> String {
    p.strip_prefix(dir)
        .unwrap_or(p)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Корень книги внутри сборки и её формат (None — FTB Quests в сборке нет).
pub fn locate(dir: &Path) -> Option<(String, Format)> {
    let q = dir.join("config/ftbquests/quests");
    let chapters = q.join("chapters");
    if chapters.is_dir() {
        let mut files = Vec::new();
        list_files(&chapters, &["snbt", "json5"], 0, &mut files);
        let json5 = files
            .iter()
            .any(|f| f.extension().is_some_and(|e| e == "json5"));
        let folders = files
            .iter()
            .any(|f| f.file_name().is_some_and(|n| n == "chapter.snbt"));
        let format = if json5 {
            Format::Json5
        } else if folders {
            Format::Folder116
        } else {
            Format::Snbt
        };
        return Some(("config/ftbquests/quests".into(), format));
    }
    if q.join("data.snbt").is_file() || q.join("data.json5").is_file() {
        let format = if q.join("data.json5").is_file() {
            Format::Json5
        } else {
            Format::Snbt
        };
        return Some(("config/ftbquests/quests".into(), format));
    }
    let n = dir.join("config/ftbquests/normal");
    if n.join("chapters").is_dir() || n.join("file.snbt").is_file() {
        return Some(("config/ftbquests/normal".into(), Format::Legacy112));
    }
    None
}

impl Book {
    pub fn ext(&self) -> &'static str {
        if self.format == Format::Json5 {
            "json5"
        } else {
            "snbt"
        }
    }
    pub fn dialect(&self) -> Dialect {
        if self.format == Format::Json5 {
            Dialect::Json5
        } else {
            Dialect::Snbt
        }
    }
    pub fn read_only(&self) -> Option<&'static str> {
        match self.format {
            // FTB Quests 1.14–1.20 пишет главу одним файлом; папки с chapter.snbt в `quests/chapters` — ручная
            // или переделанная книга, как её читает игра — неизвестно, поэтому Студия её не правит.
            Format::Folder116 => Some("Книга в нестандартном виде: главы — папки с chapter.snbt внутри config/ftbquests/quests. FTB Quests 1.14–1.20 так не пишет, поэтому Студия книгу показывает, но не правит. Если игра её читает — откройте книгу в игре и сохраните любую правку: FTB Quests перепишет её в обычный формат."),
            _ => None,
        }
    }

    // ------------------------------------------------------------------ чтение

    pub fn load(dir: &Path) -> Result<Book, String> {
        let (base, format) =
            locate(dir).ok_or("В сборке нет книги FTB Quests (папка config/ftbquests).")?;
        let root = dir.join(&base);
        let mut book = Book {
            dir: dir.to_path_buf(),
            base: base.clone(),
            format,
            lang_mode: LangMode::Inline,
            item_style: ItemStyle::Modern,
            data: None,
            groups: None,
            chapters: Vec::new(),
            tables: Vec::new(),
            lang: BTreeMap::new(),
            legacy: None,
            old: None,
            problems: Vec::new(),
            resource_lang: HashMap::new(),
            crlf: false,
        };
        book.resource_lang = resource_lang(dir);
        match format {
            Format::Legacy112 => {
                book.old = Some(super::legacy::Old::load(dir, &base));
                return Ok(book);
            }
            Format::Folder116 => {
                book.legacy = Some(folder_116(
                    &root,
                    &base,
                    &mut book.problems,
                    &book.resource_lang,
                ));
                return Ok(book);
            }
            _ => {}
        }
        let ext = book.ext();
        let load = |p: &Path, problems: &mut Vec<(String, String)>| -> Option<File> {
            let text = read_text(p)?;
            let rel = rel_of(dir, p);
            let dialect = if ext == "json5" {
                Dialect::Json5
            } else {
                snbt::guess_dialect(&rel, &text)
            };
            match snbt::parse(&text, dialect) {
                Ok(doc) => Some(File {
                    rev: fnv(&text),
                    rel,
                    doc,
                    new: false,
                }),
                Err(e) => {
                    problems.push((rel, format!("Файл не читается: {e}")));
                    None
                }
            }
        };
        let mut problems = Vec::new();
        book.data = load(&root.join(format!("data.{ext}")), &mut problems);
        book.groups = load(&root.join(format!("chapter_groups.{ext}")), &mut problems);
        let mut files = Vec::new();
        list_files(&root.join("chapters"), &[ext], 0, &mut files);
        for f in files {
            if let Some(file) = load(&f, &mut problems) {
                if file.doc.root.is_compound() {
                    book.chapters.push(file);
                }
            }
        }
        let mut files = Vec::new();
        list_files(&root.join("reward_tables"), &[ext], 0, &mut files);
        for f in files {
            if let Some(file) = load(&f, &mut problems) {
                book.tables.push(file);
            }
        }
        // тексты
        let lang_dir = root.join("lang");
        if lang_dir.is_dir() {
            let Ok(rd) = fs::read_dir(&lang_dir) else {
                return Ok(book);
            };
            let mut names: Vec<PathBuf> = rd.filter_map(Result::ok).map(|e| e.path()).collect();
            names.sort();
            for p in names {
                let name = p
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_string();
                if !valid_lang(&name) {
                    continue;
                }
                let mut files = Vec::new();
                if p.is_dir() {
                    book.lang_mode = LangMode::Split;
                    list_files(&p, &[ext], 0, &mut files);
                } else if p.extension().is_some_and(|e| e == ext) {
                    if book.lang_mode == LangMode::Inline {
                        book.lang_mode = LangMode::Single;
                    }
                    files.push(p.clone());
                }
                let docs: Vec<File> = files
                    .iter()
                    .filter_map(|f| load(f, &mut problems))
                    .collect();
                book.lang.entry(name).or_default().extend(docs);
            }
        }
        book.problems = problems;
        book.crlf = book
            .chapters
            .first()
            .map(|c| c.doc.write().contains("\r\n"))
            .unwrap_or(cfg!(windows) && false);
        book.item_style = detect_item_style(&book);
        book.chapters.sort_by_key(|c| {
            (
                c.doc.root.i64_at("order_index").unwrap_or(i64::MAX),
                c.rel.clone(),
            )
        });
        Ok(book)
    }

    /// Языки, на которых можно писать тексты (для книг с `lang/`).
    pub fn languages(&self) -> Vec<String> {
        self.lang.keys().cloned().collect()
    }

    /// Текст по ключу: язык автора, потом английский.
    fn lang_get(&self, lang: &str, key: &str) -> Option<&Node> {
        for l in [lang, "en_us"] {
            if let Some(files) = self.lang.get(l) {
                for f in files {
                    if let Some(n) = f.doc.root.get(key) {
                        return Some(n);
                    }
                }
            }
        }
        None
    }

    fn text(&self, lang: &str, node: &Node, inline_key: &str, lang_key: &str) -> Option<String> {
        if self.lang_mode == LangMode::Inline {
            return node.strings_at(inline_key).map(|l| l.join("\n"));
        }
        // книга с lang/: старые тексты прямо в файле тоже читаются (FTB берёт их, если ключа нет)
        self.lang_get(lang, lang_key)
            .and_then(|n| match &n.val {
                Val::List { .. } => Some(
                    n.items()
                        .iter()
                        .filter_map(|i| i.as_str())
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
                _ => n.as_str().map(str::to_string),
            })
            .or_else(|| node.strings_at(inline_key).map(|l| l.join("\n")))
    }

    fn lines(&self, lang: &str, node: &Node, inline_key: &str, lang_key: &str) -> Vec<String> {
        if self.lang_mode != LangMode::Inline {
            if let Some(n) = self.lang_get(lang, lang_key) {
                return match &n.val {
                    Val::List { .. } => n
                        .items()
                        .iter()
                        .filter_map(|i| i.as_str().map(str::to_string))
                        .collect(),
                    _ => n.as_str().map(|s| vec![s.to_string()]).unwrap_or_default(),
                };
            }
        }
        node.strings_at(inline_key).unwrap_or_default()
    }

    /// `{atm9.quest.x}` → текст из ресурсов сборки, если он там есть.
    pub fn shown(&self, raw: &str) -> Option<String> {
        let t = raw.trim();
        let key = t.strip_prefix('{')?.strip_suffix('}')?;
        self.resource_lang.get(key).cloned()
    }

    // ------------------------------------------------------------------ модель для интерфейса

    pub fn model(&self, lang: &str) -> Node {
        if let Some(o) = &self.old {
            return o.model();
        }
        if let Some(m) = &self.legacy {
            let mut m = m.clone();
            m.set("readOnly", json::null());
            m.set("readOnly", Node::str(self.read_only().unwrap_or_default()));
            return m;
        }
        // язык текстов: любой (для нового языка тексты создаются), показ — с запасным английским
        let lang = if valid_lang(lang) { lang } else { "en_us" };
        let mut groups = Vec::new();
        if let Some(g) = &self.groups {
            for n in g.doc.root.list_at("chapter_groups") {
                let Some(id) = n.str_at("id").and_then(norm_id) else {
                    continue;
                };
                let title = self
                    .text(lang, n, "title", &format!("chapter_group.{id}.title"))
                    .unwrap_or_default();
                groups.push(
                    obj()
                        .s("id", &id)
                        .s("title", &title)
                        .so("shown", self.shown(&title).as_deref())
                        .done(),
                );
            }
        }
        let mut chapters = Vec::new();
        for c in &self.chapters {
            chapters.push(self.chapter_model(c, lang));
        }
        let mut tables = Vec::new();
        for t in &self.tables {
            let r = &t.doc.root;
            let Some(id) = r
                .str_at("id")
                .and_then(norm_id)
                .or_else(|| table_id_from_file(&t.rel))
            else {
                continue;
            };
            let title = self
                .text(lang, r, "title", &format!("reward_table.{id}.title"))
                .unwrap_or_default();
            let mut items = Vec::new();
            for rw in r.list_at("rewards") {
                if let Some(it) = item_of(rw.get("item")) {
                    items.push(it);
                }
            }
            tables.push(
                obj()
                    .s("id", &id)
                    .s("title", &title)
                    .so("shown", self.shown(&title).as_deref())
                    .s("file", &t.rel)
                    .n("size", r.list_at("rewards").len() as f64)
                    .v("items", Node::list(items.into_iter().take(12).collect()))
                    .done(),
            );
        }
        let mut revs = Node::compound();
        for f in self.all_files() {
            revs.set(&f.rel, Node::str(&f.rev));
        }
        let problems: Vec<Node> = self
            .problems
            .iter()
            .map(|(f, e)| obj().s("file", f).s("error", e).done())
            .collect();
        let data = self.data.as_ref().map(|d| &d.doc.root);
        let title = data
            .and_then(|d| self.text(lang, d, "title", "file.0000000000000001.title"))
            .unwrap_or_default();
        obj()
            .s("format", self.format.id())
            .null("readOnly")
            .n(
                "version",
                data.and_then(|d| d.i64_at("version")).unwrap_or(0) as f64,
            )
            .s(
                "langMode",
                match self.lang_mode {
                    LangMode::Inline => "inline",
                    LangMode::Single => "single",
                    LangMode::Split => "split",
                },
            )
            .s("lang", lang)
            .strs("languages", &self.languages())
            .s(
                "itemStyle",
                match self.item_style {
                    ItemStyle::Plain => "plain",
                    ItemStyle::Legacy => "legacy",
                    ItemStyle::Modern => "modern",
                },
            )
            .s("title", &title)
            .s(
                "defaultShape",
                data.and_then(|d| d.str_at("default_quest_shape"))
                    .unwrap_or("circle"),
            )
            .v("groups", Node::list(groups))
            .v("chapters", Node::list(chapters))
            .v("tables", Node::list(tables))
            .v("revs", revs)
            .v("problems", Node::list(problems))
            .done()
    }

    fn chapter_model(&self, c: &File, lang: &str) -> Node {
        let r = &c.doc.root;
        let id = r.str_at("id").and_then(norm_id).unwrap_or_default();
        let filename = r
            .str_at("filename")
            .map(str::to_string)
            .unwrap_or_else(|| file_stem(&c.rel));
        let title = self
            .text(lang, r, "title", &format!("chapter.{id}.title"))
            .unwrap_or_default();
        let subtitle = self.lines(
            lang,
            r,
            "subtitle",
            &format!("chapter.{id}.chapter_subtitle"),
        );
        let mut quests = Vec::new();
        for q in r.list_at("quests") {
            if let Some(m) = self.quest_model(q, lang) {
                quests.push(m);
            }
        }
        let links: Vec<Node> = r
            .list_at("quest_links")
            .iter()
            .filter_map(|l| {
                Some(
                    obj()
                        .s("id", &norm_id(l.str_at("id")?)?)
                        .s("linked", &norm_id(l.str_at("linked_quest")?)?)
                        .n("x", l.f64_at("x").unwrap_or(0.0))
                        .n("y", l.f64_at("y").unwrap_or(0.0))
                        .done(),
                )
            })
            .collect();
        obj()
            .s("id", &id)
            .s("file", &c.rel)
            .s("filename", &filename)
            .s("title", &title)
            .so("shown", self.shown(&title).as_deref())
            .strs("subtitle", &subtitle)
            .s(
                "group",
                r.str_at("group").and_then(norm_id).as_deref().unwrap_or(""),
            )
            .v("icon", item_of(r.get("icon")).unwrap_or_else(json::null))
            .n("order", r.i64_at("order_index").unwrap_or(0) as f64)
            .s(
                "defaultShape",
                r.str_at("default_quest_shape").unwrap_or(""),
            )
            .b(
                "hideLines",
                r.bool_at("default_hide_dependency_lines").unwrap_or(false),
            )
            .v(
                "images",
                Node::list(
                    r.list_at("images")
                        .iter()
                        .enumerate()
                        .map(|(i, n)| image_model(i, n))
                        .collect(),
                ),
            )
            .v("links", Node::list(links))
            .v("quests", Node::list(quests))
            .done()
    }

    fn quest_model(&self, q: &Node, lang: &str) -> Option<Node> {
        let id = norm_id(q.str_at("id")?)?;
        let title = self
            .text(lang, q, "title", &format!("quest.{id}.title"))
            .unwrap_or_default();
        let subtitle = self
            .text(lang, q, "subtitle", &format!("quest.{id}.quest_subtitle"))
            .unwrap_or_default();
        let desc = self.lines(lang, q, "description", &format!("quest.{id}.quest_desc"));
        let deps: Vec<String> = q
            .list_at("dependencies")
            .iter()
            .filter_map(|d| d.as_str().and_then(norm_id))
            .collect();
        let tasks: Vec<Node> = q
            .list_at("tasks")
            .iter()
            .filter_map(|t| self.task_model(t, lang))
            .collect();
        let rewards: Vec<Node> = q
            .list_at("rewards")
            .iter()
            .filter_map(|t| self.reward_model(t, lang))
            .collect();
        let extra = q
            .entries()
            .iter()
            .filter(|e| !KNOWN_QUEST.contains(&e.key.as_str()))
            .count();
        Some(
            obj()
                .s("id", &id)
                .n("x", q.f64_at("x").unwrap_or(0.0))
                .n("y", q.f64_at("y").unwrap_or(0.0))
                .n("size", q.f64_at("size").unwrap_or(1.0))
                .s("shape", q.str_at("shape").unwrap_or(""))
                .s("title", &title)
                .so("shown", self.shown(&title).as_deref())
                .s("subtitle", &subtitle)
                .strs("description", &desc)
                .strs("deps", &deps)
                .v("icon", item_of(q.get("icon")).unwrap_or_else(json::null))
                .b("optional", q.bool_at("optional").unwrap_or(false))
                .b(
                    "hideLines",
                    q.bool_at("hide_dependency_lines").unwrap_or(false),
                )
                .v("tasks", Node::list(tasks))
                .v("rewards", Node::list(rewards))
                .n("extra", extra as f64)
                .done(),
        )
    }

    fn task_model(&self, t: &Node, lang: &str) -> Option<Node> {
        let id = norm_id(t.str_at("id")?)?;
        let ty = short_type(t.str_at("type").unwrap_or("item"));
        let title = self
            .text(lang, t, "title", &format!("task.{id}.title"))
            .unwrap_or_default();
        let count = match ty.as_str() {
            "item" => t.i64_at("count").unwrap_or(1),
            "kill" | "xp" | "stat" => t.i64_at("value").unwrap_or(1),
            _ => t.i64_at("count").or_else(|| t.i64_at("value")).unwrap_or(1),
        };
        let target = [
            "entity",
            "dimension",
            "advancement",
            "structure",
            "biome",
            "stat",
            "to_observe",
        ]
        .iter()
        .find_map(|k| t.str_at(k))
        .unwrap_or("");
        let mut o = obj()
            .s("id", &id)
            .s("type", &ty)
            .b("known", KNOWN_TASKS.contains(&ty.as_str()))
            .v("item", item_of(t.get("item")).unwrap_or_else(json::null))
            .n("count", count as f64)
            .s("target", target)
            .s("criterion", t.str_at("criterion").unwrap_or(""))
            .b("consume", t.bool_at("consume_items").unwrap_or(false))
            .s("title", &title);
        match ty.as_str() {
            "observation" => {
                o = o
                    .n("observe", t.i64_at("observe_type").unwrap_or(0) as f64)
                    .n("timer", t.i64_at("timer").unwrap_or(0) as f64);
            }
            "location" => {
                let ints = |k: &str| -> Node {
                    Node::list(t.list_at(k).iter().filter_map(|v| v.as_i64()).map(|v| json::num(v as f64)).collect())
                };
                o = o
                    .v("pos", ints("position"))
                    .v("size", ints("size"))
                    .b("ignoreDim", t.bool_at("ignore_dimension").unwrap_or(false));
            }
            _ => {}
        }
        Some(o.done())
    }

    fn reward_model(&self, r: &Node, lang: &str) -> Option<Node> {
        let id = norm_id(r.str_at("id")?)?;
        let ty = short_type(r.str_at("type").unwrap_or("item"));
        let title = self
            .text(lang, r, "title", &format!("reward.{id}.title"))
            .unwrap_or_default();
        let amount = match ty.as_str() {
            "xp" => r.i64_at("xp").unwrap_or(0),
            "xp_levels" => r.i64_at("xp_levels").unwrap_or(0),
            _ => r.i64_at("count").unwrap_or(1),
        };
        let table = r
            .get("table_id")
            .and_then(|n| n.as_i64())
            .map(|v| format!("{:016X}", v as u64))
            .unwrap_or_default();
        Some(
            obj()
                .s("id", &id)
                .s("type", &ty)
                .b("known", KNOWN_REWARDS.contains(&ty.as_str()))
                .v("item", item_of(r.get("item")).unwrap_or_else(json::null))
                .n("count", amount as f64)
                .s("command", r.str_at("command").unwrap_or(""))
                .s("table", &table)
                .s("title", &title)
                .done(),
        )
    }

    fn all_files(&self) -> impl Iterator<Item = &File> {
        self.data
            .iter()
            .chain(self.groups.iter())
            .chain(self.chapters.iter())
            .chain(self.tables.iter())
            .chain(self.lang.values().flatten())
    }
}

pub const KNOWN_QUEST: &[&str] = &[
    "id",
    "x",
    "y",
    "size",
    "shape",
    "title",
    "subtitle",
    "description",
    "dependencies",
    "icon",
    "optional",
    "hide_dependency_lines",
    "tasks",
    "rewards",
];
pub const KNOWN_TASKS: &[&str] = &[
    "item",
    "kill",
    "advancement",
    "dimension",
    "checkmark",
    "structure",
    "biome",
    "xp",
    "stat",
    "observation",
    "location",
];
pub const KNOWN_REWARDS: &[&str] = &[
    "item",
    "xp",
    "xp_levels",
    "command",
    "random",
    "loot",
    "choice",
    "all_table",
];

fn valid_lang(s: &str) -> bool {
    (2..=12).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b == b'_' || b.is_ascii_digit())
}

/// id FTB: 1–16 hex → 16 знаков в верхнем регистре (как пишет FTB).
pub fn norm_id(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() || t.len() > 16 || !t.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("{:0>16}", t.to_ascii_uppercase()))
}

pub(super) fn short_type(t: &str) -> String {
    t.strip_prefix("ftbquests:").unwrap_or(t).to_string()
}

fn file_stem(rel: &str) -> String {
    rel.rsplit('/')
        .next()
        .unwrap_or(rel)
        .rsplit_once('.')
        .map(|(a, _)| a)
        .unwrap_or(rel)
        .to_string()
}

fn table_id_from_file(rel: &str) -> Option<String> {
    norm_id(&file_stem(rel))
}

/// Предмет из записи FTB: строка или `{ id, Count/count, tag/components }`.
pub fn item_of(n: Option<&Node>) -> Option<Node> {
    let n = n?;
    let (id, count, nbt) = match &n.val {
        Val::Compound { .. } => {
            let id = n.str_at("id").or_else(|| n.str_at("item"))?;
            let count = n.i64_at("count").or_else(|| n.i64_at("Count")).unwrap_or(1);
            let nbt = n.get("tag").is_some_and(|t| !t.entries().is_empty())
                || n.get("components").is_some_and(|t| !t.entries().is_empty())
                || n.get("nbt").is_some();
            (id.to_string(), count, nbt)
        }
        _ => {
            let s = n.as_str()?;
            // 1.12: «minecraft:stone 4 0» — id, количество, мета
            let mut parts = s.split_whitespace();
            let id = parts.next()?.to_string();
            let count = parts.next().and_then(|c| c.parse().ok()).unwrap_or(1);
            (id, count, false)
        }
    };
    if id.is_empty() || id == "minecraft:air" {
        return None;
    }
    // своя картинка FTB: `ftbquests:custom_icon` + `tag.Icon` — текстура
    let texture = (id == CUSTOM_ICON)
        .then(|| n.get("tag").and_then(|t| t.str_at("Icon")))
        .flatten();
    let mut o = obj().s("id", &id).n("count", count as f64).b("nbt", nbt);
    if let Some(t) = texture {
        o = o.s("texture", t);
    }
    Some(o.done())
}

fn detect_item_style(book: &Book) -> ItemStyle {
    let (mut plain, mut legacy, mut modern) = (0, 0, 0);
    for c in &book.chapters {
        for q in c.doc.root.list_at("quests") {
            for t in q.list_at("tasks").into_iter().chain(q.list_at("rewards")) {
                match t.get("item").map(|i| &i.val) {
                    Some(Val::Str { .. } | Val::Bare(_)) => plain += 1,
                    Some(Val::Compound { .. }) => {
                        let it = t.get("item").unwrap();
                        if it.get("Count").is_some() {
                            legacy += 1
                        } else if it.get("count").is_some() {
                            modern += 1
                        }
                    }
                    _ => {}
                }
            }
            if plain + legacy + modern > 400 {
                break;
            }
        }
    }
    if modern > 0 && modern >= legacy || book.format == Format::Json5 {
        ItemStyle::Modern
    } else if plain >= legacy && plain > 0 {
        ItemStyle::Plain
    } else if legacy > 0 {
        ItemStyle::Legacy
    } else if book.lang_mode != LangMode::Inline {
        ItemStyle::Modern
    } else {
        ItemStyle::Plain
    }
}

/// `kubejs/assets/*/lang/{en_us,ru_ru}.json` и такие же в ресурспаках-папках: для `{ключ}` в названиях.
fn resource_lang(dir: &Path) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut roots = vec![dir.join("kubejs/assets")];
    if let Ok(rd) = fs::read_dir(dir.join("resourcepacks")) {
        for e in rd.filter_map(Result::ok).take(64) {
            if e.path().is_dir() {
                roots.push(e.path().join("assets"));
            }
        }
    }
    for lang in ["en_us", "ru_ru"] {
        for r in &roots {
            let Ok(rd) = fs::read_dir(r) else { continue };
            for ns in rd.filter_map(Result::ok).take(256) {
                let p = ns.path().join("lang").join(format!("{lang}.json"));
                let Some(text) = read_text(&p) else { continue };
                let Ok(doc) = snbt::parse(&text, Dialect::Json5) else {
                    continue;
                };
                for e in doc.root.entries() {
                    if let Some(s) = e.node.as_str() {
                        out.insert(e.key.clone(), s.to_string());
                    }
                }
                if out.len() > 400_000 {
                    return out;
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Старые форматы — только чтение
// ---------------------------------------------------------------------------------------------

fn legacy_quest(id: &str, q: &Node, x_default: f64) -> Node {
    let tasks: Vec<Node> = q
        .list_at("tasks")
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let ty = short_type(t.str_at("type").unwrap_or("item"));
            let item = item_of(t.get("item")).or_else(|| {
                t.list_at("items")
                    .first()
                    .and_then(|it| item_of(it.get("item")).or_else(|| item_of(Some(it))))
            });
            let tid = t
                .str_at("uid")
                .or_else(|| t.str_at("id"))
                .and_then(norm_id)
                .unwrap_or_else(|| format!("{id}{i:X}"));
            obj()
                .s("id", &tid)
                .s("type", &ty)
                .b("known", KNOWN_TASKS.contains(&ty.as_str()))
                .v("item", item.unwrap_or_else(json::null))
                .n(
                    "count",
                    t.i64_at("count").or_else(|| t.i64_at("value")).unwrap_or(1) as f64,
                )
                .s(
                    "target",
                    ["entity", "dimension", "advancement"]
                        .iter()
                        .find_map(|k| t.str_at(k))
                        .unwrap_or(""),
                )
                .s("criterion", "")
                .b("consume", false)
                .s("title", t.str_at("title").unwrap_or(""))
                .done()
        })
        .collect();
    let rewards: Vec<Node> = q
        .list_at("rewards")
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let ty = short_type(r.str_at("type").unwrap_or("item"));
            let rid = r
                .str_at("uid")
                .or_else(|| r.str_at("id"))
                .and_then(norm_id)
                .unwrap_or_else(|| format!("{id}R{i:X}"));
            obj()
                .s("id", &rid)
                .s("type", &ty)
                .b("known", KNOWN_REWARDS.contains(&ty.as_str()))
                .v("item", item_of(r.get("item")).unwrap_or_else(json::null))
                .n(
                    "count",
                    r.i64_at("count").or_else(|| r.i64_at("xp")).unwrap_or(1) as f64,
                )
                .s("command", r.str_at("command").unwrap_or(""))
                .s("table", "")
                .s("title", "")
                .done()
        })
        .collect();
    let deps: Vec<String> = q
        .list_at("dependencies")
        .iter()
        .filter_map(|d| d.as_str().and_then(norm_id))
        .collect();
    obj()
        .s("id", id)
        .n("x", q.f64_at("x").unwrap_or(x_default))
        .n("y", q.f64_at("y").unwrap_or(0.0))
        .n("size", q.f64_at("size").unwrap_or(1.0))
        .s("shape", q.str_at("shape").unwrap_or(""))
        .s("title", q.str_at("title").unwrap_or(""))
        .null("shown")
        .s("subtitle", q.str_at("subtitle").unwrap_or(""))
        .strs(
            "description",
            &q.strings_at("description")
                .or_else(|| q.strings_at("text"))
                .unwrap_or_default(),
        )
        .strs("deps", &deps)
        .v("icon", item_of(q.get("icon")).unwrap_or_else(json::null))
        .b("optional", q.bool_at("optional").unwrap_or(false))
        .b("hideLines", false)
        .v("tasks", Node::list(tasks))
        .v("rewards", Node::list(rewards))
        .n("extra", 0.0)
        .done()
}

fn legacy_book(
    format: Format,
    chapters: Vec<Node>,
    problems: &[(String, String)],
    title: &str,
) -> Node {
    obj()
        .s("format", format.id())
        .null("readOnly")
        .n("version", 0.0)
        .s("langMode", "inline")
        .s("lang", "en_us")
        .strs("languages", &[])
        .s("itemStyle", "plain")
        .s("title", title)
        .s("defaultShape", "circle")
        .v("groups", Node::list(vec![]))
        .v("chapters", Node::list(chapters))
        .v("tables", Node::list(vec![]))
        .v("revs", Node::compound())
        .v(
            "problems",
            Node::list(
                problems
                    .iter()
                    .map(|(f, e)| obj().s("file", f).s("error", e).done())
                    .collect(),
            ),
        )
        .done()
}

fn parse_file(p: &Path, base_dir: &Path, problems: &mut Vec<(String, String)>) -> Option<Node> {
    let text = read_text(p)?;
    match snbt::parse(&text, snbt::guess_dialect(&p.to_string_lossy(), &text)) {
        Ok(d) => Some(d.root),
        Err(e) => {
            problems.push((rel_of(base_dir, p), format!("Файл не читается: {e}")));
            None
        }
    }
}

/// Ранние 1.15–1.16: `quests/chapters/<имя>/chapter.snbt` + `<id квеста>.snbt` (id внутри файла).
fn folder_116(
    root: &Path,
    _base: &str,
    problems: &mut Vec<(String, String)>,
    _res: &HashMap<String, String>,
) -> Node {
    let title = parse_file(&root.join("data.snbt"), root, problems)
        .and_then(|f| f.str_at("title").map(str::to_string))
        .unwrap_or_default();
    let mut dirs: Vec<PathBuf> = fs::read_dir(root.join("chapters"))
        .map(|rd| {
            rd.filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect()
        })
        .unwrap_or_default();
    dirs.sort();
    let mut chapters = Vec::new();
    for d in dirs {
        let Some(ch) = parse_file(&d.join("chapter.snbt"), root, problems) else {
            continue;
        };
        let Some(cid) = ch.str_at("id").and_then(norm_id) else {
            continue;
        };
        let mut files: Vec<PathBuf> = fs::read_dir(&d)
            .map(|rd| rd.filter_map(Result::ok).map(|e| e.path()).collect())
            .unwrap_or_default();
        files.sort();
        let mut quests = Vec::new();
        for f in &files {
            if f.file_name().is_some_and(|n| n == "chapter.snbt") {
                continue;
            }
            let Some(q) = parse_file(f, root, problems) else {
                continue;
            };
            let Some(qid) = q
                .str_at("id")
                .and_then(norm_id)
                .or_else(|| f.file_stem().and_then(|s| s.to_str()).and_then(norm_id))
            else {
                continue;
            };
            quests.push(legacy_quest(&qid, &q, 0.0));
        }
        let name = d
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        chapters.push(
            obj()
                .s("id", &cid)
                .s("file", &rel_of(root, &d))
                .s("filename", &name)
                .s("title", ch.str_at("title").unwrap_or(&name))
                .null("shown")
                .strs("subtitle", &ch.strings_at("subtitle").unwrap_or_default())
                .s(
                    "group",
                    ch.str_at("group")
                        .and_then(norm_id)
                        .as_deref()
                        .unwrap_or(""),
                )
                .v("icon", item_of(ch.get("icon")).unwrap_or_else(json::null))
                .n("order", ch.i64_at("order_index").unwrap_or(0) as f64)
                .s(
                    "defaultShape",
                    ch.str_at("default_quest_shape").unwrap_or(""),
                )
                .n("images", 0.0)
                .v("links", Node::list(vec![]))
                .v("quests", Node::list(quests))
                .done(),
        );
    }
    legacy_book(Format::Folder116, chapters, problems, &title)
}

// ---------------------------------------------------------------------------------------------
// Запись правок
// ---------------------------------------------------------------------------------------------

/// Что записать: путь от папки сборки → новый текст (`None` — удалить файл).
pub struct Plan {
    pub writes: Vec<(String, Option<String>)>,
    /// Человеческий список изменений для отчёта.
    pub changes: Vec<String>,
    /// Новые id (временный id интерфейса → id в книге).
    pub ids: BTreeMap<String, String>,
}

/// Случайный id FTB (16 hex), не совпадающий с уже занятыми.
pub fn new_id(taken: &mut HashSet<String>) -> String {
    use std::hash::{BuildHasher, Hasher};
    let state = std::collections::hash_map::RandomState::new();
    for n in 0u64.. {
        let mut h = state.build_hasher();
        h.write_u64(n);
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
        );
        let v = h.finish() & 0x7FFF_FFFF_FFFF_FFFF; // FTB печатает id без знака, но храним положительные
        let id = format!("{v:016X}");
        if v > 1 && taken.insert(id.clone()) {
            return id;
        }
    }
    unreachable!()
}

/// Временный id интерфейса для нового объекта: `new:…`.
fn is_temp(id: &str) -> bool {
    id.starts_with("new:") && id.len() <= 40
}

struct Ctx<'a> {
    d: Dialect,
    style: ItemStyle,
    taken: &'a mut HashSet<String>,
    ids: &'a mut BTreeMap<String, String>,
    changes: &'a mut Vec<String>,
}

impl Ctx<'_> {
    fn id(&mut self, raw: &str) -> Result<String, String> {
        if is_temp(raw) {
            if let Some(id) = self.ids.get(raw) {
                return Ok(id.clone());
            }
            let id = new_id(self.taken);
            self.ids.insert(raw.to_string(), id.clone());
            return Ok(id);
        }
        norm_id(raw).ok_or_else(|| {
            format!(
                "Неверный id «{}».",
                raw.chars().take(20).collect::<String>()
            )
        })
    }
}

/// Ставит/убирает ключ: значение по умолчанию — ключа нет (как пишет FTB).
pub(super) fn put(n: &mut Node, key: &str, v: Option<Node>) -> bool {
    match v {
        Some(v) => n.set(key, v),
        None => n.remove(key).is_some(),
    }
}

/// Поле со значением по умолчанию: совпадает по смыслу — не трогаем; ключа нет и новое = по умолчанию — не добавляем.
pub(super) fn field(n: &mut Node, key: &str, new: Node, default: Node) -> bool {
    match n.get(key) {
        Some(cur) if cur.same(&new) => false,
        Some(_) => n.set(key, new),
        None if new.same(&default) => false,
        None => n.set(key, new),
    }
}

fn s_or_none(s: &str) -> Option<Node> {
    (!s.is_empty()).then(|| Node::str(s))
}

thread_local! {
    /// Ошибка записи предмета (своя картинка не подходит книге) — проверяется в конце `apply`.
    static ITEM_ERROR: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Предмет FTB для своей картинки (текстура в `tag.Icon`).
pub const CUSTOM_ICON: &str = "ftbquests:custom_icon";

/// Своя картинка: `{ id: "ftbquests:custom_icon", Count: 1b, tag: { Icon: "<текстура>" } }` (FTB до 1.20.4).
fn put_texture(n: &mut Node, key: &str, texture: &str, cx: &Ctx) -> Result<bool, String> {
    if let Some(old) = n.get(key) {
        if old.str_at("id") == Some(CUSTOM_ICON) && old.get("tag").and_then(|t| t.str_at("Icon")) == Some(texture) {
            return Ok(false); // та же картинка (в том числе чужая текстура книги) — как была
        }
    }
    let valid = texture.split_once(':').is_some_and(|(ns, p)| {
        !ns.is_empty() && p.ends_with(".png") && !p.contains("..")
            && texture.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_:/.-".contains(&b))
    });
    if !valid {
        return Err("Неверная своя картинка.".into());
    }
    if cx.style == ItemStyle::Modern {
        return Err("Свои картинки квестов пока работают только в сборках до 1.20.4 (FTB Quests хранит их иначе в 1.21).".into());
    }
    let mut tag = Node::inline_compound();
    tag.set("Icon", Node::str(texture));
    let mut c = Node::compound();
    c.set("id", Node::str(CUSTOM_ICON));
    c.set("Count", Node::byte(1, cx.d));
    c.set("tag", tag);
    Ok(n.set(key, c))
}

/// Предмет в стиле книги. Существующая запись с тем же предметом не трогается (NBT сохраняется).
fn put_item(n: &mut Node, key: &str, item: Option<&Node>, cx: &Ctx) -> bool {
    let Some(item) = item.filter(|i| !json::is_null(Some(i))) else {
        return n.remove(key).is_some();
    };
    if let Some(t) = item.str_at("texture").filter(|t| !t.is_empty()) {
        return match put_texture(n, key, t, cx) {
            Ok(changed) => changed,
            Err(e) => {
                ITEM_ERROR.with(|x| *x.borrow_mut() = Some(e));
                false
            }
        };
    }
    let Some(id) = item.str_at("id").filter(|s| valid_item(s)) else {
        return false;
    };
    let count = item.i64_at("count").unwrap_or(1).clamp(1, 1 << 30);
    if let Some(old) = n.get_mut(key) {
        let old_id = match &old.val {
            Val::Compound { .. } => old.str_at("id").map(str::to_string),
            _ => old
                .as_str()
                .map(|s| s.split_whitespace().next().unwrap_or("").to_string()),
        };
        if old_id.as_deref() == Some(id) {
            // тот же предмет: поменять разве что количество в самом стаке
            if old.is_compound() {
                let k = if old.get("Count").is_some() {
                    "Count"
                } else {
                    "count"
                };
                let cur = old.i64_at(k).unwrap_or(1);
                if cur != count && !(cur == 1 && count == 1) {
                    let v = if k == "Count" {
                        Node::byte(count, cx.d)
                    } else {
                        Node::int(count)
                    };
                    return old.set(k, v);
                }
            }
            return false;
        }
        if old.is_compound() {
            // другой предмет: NBT старого к нему не относится
            old.remove("tag");
            old.remove("components");
            old.set("id", Node::str(id));
            return true;
        }
    }
    let node = match cx.style {
        ItemStyle::Plain if count == 1 => Node::str(id),
        ItemStyle::Plain | ItemStyle::Legacy => {
            let mut c = Node::compound();
            c.set("Count", Node::byte(count.min(127), cx.d));
            c.set("id", Node::str(id));
            c
        }
        ItemStyle::Modern => {
            let mut c = if cx.d == Dialect::Json5 {
                Node::compound()
            } else {
                Node::inline_compound()
            };
            if cx.d == Dialect::Json5 {
                c.set("id", Node::str(id));
                c.set("count", Node::int(count));
            } else {
                c.set("count", Node::int(count));
                c.set("id", Node::str(id));
            }
            c
        }
    };
    n.set(key, node)
}

pub fn valid_item(s: &str) -> bool {
    let s = s.strip_prefix('#').unwrap_or(s);
    let Some((ns, path)) = s.split_once(':') else {
        return false;
    };
    !ns.is_empty()
        && !path.is_empty()
        && s.len() <= 200
        && ns
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-.".contains(&b))
        && path
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-./".contains(&b))
}

pub(super) fn valid_shape(s: &str) -> bool {
    s.len() <= 24 && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
}

pub(super) fn clean_line(s: &str, max: usize) -> String {
    s.chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(max)
        .collect()
}

/// Сложить список узлов (задачи/награды/квесты) по порядку модели: существующие — на месте, по id.
fn sync_list<F>(
    list: &mut Node,
    model: &[&Node],
    cx: &mut Ctx,
    mut apply: F,
    label: &str,
) -> Result<(), String>
where
    F: FnMut(&mut Node, &Node, &mut Ctx, bool) -> Result<(), String>,
{
    let mut want = Vec::new();
    for m in model {
        let raw = m.str_at("id").unwrap_or_default();
        want.push(cx.id(raw)?);
    }
    let keep: HashSet<&String> = want.iter().collect();
    let removed = list.retain(|n| {
        n.str_at("id")
            .and_then(norm_id)
            .is_some_and(|id| keep.contains(&id))
    });
    if removed > 0 {
        cx.changes.push(format!("{label}: удалено {removed}"));
    }
    for (m, id) in model.iter().zip(&want) {
        let pos = list
            .items()
            .iter()
            .position(|n| n.str_at("id").and_then(norm_id).as_deref() == Some(id.as_str()));
        match pos {
            Some(i) => {
                let node = &mut list.items_mut()[i];
                apply(node, m, cx, false)?;
            }
            None => {
                let mut node = Node::compound();
                node.set("id", Node::str(id));
                apply(&mut node, m, cx, true)?;
                list.push(node);
            }
        }
    }
    let order: Vec<usize> = want
        .iter()
        .filter_map(|id| {
            list.items()
                .iter()
                .position(|n| n.str_at("id").and_then(norm_id).as_deref() == Some(id.as_str()))
        })
        .collect();
    list.reorder(&order);
    Ok(())
}

fn ensure_list<'a>(n: &'a mut Node, key: &str) -> &'a mut Node {
    if n.get(key)
        .is_none_or(|v| !matches!(v.val, Val::List { .. }))
    {
        n.set(key, Node::list(vec![]));
    }
    n.get_mut(key).unwrap()
}

fn apply_task(t: &mut Node, m: &Node, cx: &mut Ctx, fresh: bool) -> Result<(), String> {
    let ty = m.str_at("type").unwrap_or("item");
    if !valid_shape(&ty.replace(':', "_")) {
        return Err("Неверный тип задачи.".into());
    }
    if fresh {
        t.set("type", Node::str(ty));
    }
    let cur = short_type(t.str_at("type").unwrap_or("item"));
    if cur != ty && !fresh {
        // смена типа: всё, что относилось к прежнему, убираем
        t.retain_keys(&["id", "title", "icon", "optional_task"]);
        t.set("type", Node::str(ty));
    }
    let count = m.i64_at("count").unwrap_or(1).max(1);
    let target = m.str_at("target").unwrap_or("");
    match ty {
        "item" => {
            put_item(t, "item", m.get("item"), cx);
            field(t, "count", Node::long(count, cx.d), Node::long(1, cx.d));
            field(
                t,
                "consume_items",
                Node::bool(m.bool_at("consume").unwrap_or(false)),
                Node::bool(false),
            );
        }
        "kill" => {
            put(t, "entity", s_or_none(target));
            t.set("value", Node::long(count, cx.d));
        }
        "advancement" => {
            put(t, "advancement", s_or_none(target));
            t.set_default("criterion", Node::str(""));
            if let Some(c) = m.str_at("criterion") {
                t.set("criterion", Node::str(c));
            }
        }
        "dimension" => {
            put(t, "dimension", s_or_none(target));
        }
        "structure" => {
            put(t, "structure", s_or_none(target));
        }
        "biome" => {
            put(t, "biome", s_or_none(target));
        }
        "xp" => {
            t.set("value", Node::long(count, cx.d));
        }
        "stat" => {
            put(t, "stat", s_or_none(target));
            t.set("value", Node::int(count.min(i32::MAX as i64)));
        }
        "observation" => {
            // «посмотреть на блок»: 0 — блок, 1 — тег блоков, 5 — сущность (ObservationTask.ObserveType)
            let kind = m.i64_at("observe").unwrap_or(0).clamp(0, 6);
            t.set("timer", Node::long(m.i64_at("timer").unwrap_or(0).clamp(0, 72_000), cx.d));
            t.set("observe_type", Node::int(kind));
            t.set("to_observe", Node::str(target));
        }
        "location" => {
            let ints = |k: &str, min: i64, max: i64, def: i64| -> Vec<i64> {
                let v: Vec<i64> = m.list_at(k).iter().filter_map(|x| x.as_f64()).map(|x| (x.round() as i64).clamp(min, max)).collect();
                if v.len() == 3 { v } else { vec![def; 3] }
            };
            let arr = |v: Vec<i64>| {
                let mut n = Node::list(v.into_iter().map(Node::int).collect());
                if let Val::List { prefix, .. } = &mut n.val {
                    *prefix = Some('I');
                }
                n
            };
            put(t, "dimension", Some(Node::str(if target.is_empty() { "minecraft:overworld" } else { target })));
            t.set("ignore_dimension", Node::bool(m.bool_at("ignoreDim").unwrap_or(false)));
            t.set("position", arr(ints("pos", -30_000_000, 30_000_000, 0)));
            t.set("size", arr(ints("size", 1, 4096, 1)));
        }
        _ => {}
    }
    Ok(())
}

fn apply_reward(r: &mut Node, m: &Node, cx: &mut Ctx, fresh: bool) -> Result<(), String> {
    let ty = m.str_at("type").unwrap_or("item");
    if !valid_shape(&ty.replace(':', "_")) {
        return Err("Неверный тип награды.".into());
    }
    let cur = short_type(r.str_at("type").unwrap_or("item"));
    if fresh || cur != ty {
        if !fresh {
            r.retain_keys(&[
                "id",
                "title",
                "icon",
                "team_reward",
                "exclude_from_claim_all",
            ]);
        }
        r.set("type", Node::str(ty));
    }
    let count = m.i64_at("count").unwrap_or(1).max(0);
    match ty {
        "item" => {
            put_item(r, "item", m.get("item"), cx);
            field(r, "count", Node::int(count.max(1)), Node::int(1));
        }
        "xp" => {
            r.set("xp", Node::int(count));
        }
        "xp_levels" => {
            r.set("xp_levels", Node::int(count));
        }
        "command" => {
            let c = m.str_at("command").unwrap_or("").trim();
            r.set("command", Node::str(&clean_line(c, 2000)));
        }
        "random" | "loot" | "choice" | "all_table" => {
            if let Some(t) = m.str_at("table").and_then(norm_id) {
                let v = u64::from_str_radix(&t, 16).unwrap_or(0) as i64;
                r.set("table_id", Node::long(v, cx.d));
            }
        }
        _ => {}
    }
    Ok(())
}

impl Node {
    /// Оставляет в записи только эти ключи.
    pub fn retain_keys(&mut self, keep: &[&str]) {
        let drop: Vec<String> = self
            .entries()
            .iter()
            .filter(|e| !keep.contains(&e.key.as_str()))
            .map(|e| e.key.clone())
            .collect();
        for k in drop {
            self.remove(&k);
        }
    }
}

/// Тексты, которые надо положить в книгу: (ключ lang, значение, файл главы для split).
struct Texts {
    items: Vec<(String, Option<Node>, String)>,
}

impl Book {
    /// Применяет модель интерфейса и возвращает план записи. Ничего не пишет на диск.
    pub fn apply(&mut self, model: &Node) -> Result<Plan, String> {
        if let Some(o) = &mut self.old {
            return o.apply(model);
        }
        if let Some(why) = self.read_only() {
            return Err(why.into());
        }
        ITEM_ERROR.with(|x| *x.borrow_mut() = None);
        // сверка: файлы не менялись после открытия (например, FTB Quests в игре сохранил книгу)
        if let Some(revs) = model.get("revs") {
            for f in self.all_files() {
                if let Some(r) = revs.str_at(&f.rel) {
                    if r != f.rev {
                        return Err(format!("Файл {} изменился после открытия Студии (его мог сохранить FTB Quests в игре). Обновите книгу — несохранённые правки придётся повторить.", f.rel));
                    }
                }
            }
        }
        let lang = model
            .str_at("lang")
            .filter(|l| valid_lang(l))
            .unwrap_or("en_us")
            .to_string();
        let d = self.dialect();
        let style = self.item_style;
        let mut taken: HashSet<String> = HashSet::new();
        for f in self.all_files() {
            collect_ids(&f.doc.root, &mut taken);
        }
        let mut before: HashSet<String> = HashSet::new();
        for f in self
            .chapters
            .iter()
            .chain(self.groups.iter())
            .chain(self.tables.iter())
        {
            collect_ids(&f.doc.root, &mut before);
        }
        let mut ids = BTreeMap::new();
        let mut changes = Vec::new();
        let mut texts = Texts { items: Vec::new() };
        let mut writes: Vec<(String, Option<String>)> = Vec::new();

        // название книги (data.snbt / file.0000000000000001.title)
        if let Some(t) = model.str_at("title") {
            let title = clean_line(t, 200);
            let old = self
                .data
                .as_ref()
                .and_then(|d| self.text(&lang, &d.doc.root, "title", BOOK_TITLE_KEY))
                .unwrap_or_default();
            if title != old && self.data.is_some() {
                if self.lang_mode == LangMode::Inline {
                    let root = &mut self.data.as_mut().unwrap().doc.root;
                    field(root, "title", Node::str(&title), Node::str(""));
                } else {
                    texts
                        .items
                        .push((BOOK_TITLE_KEY.into(), s_or_none(&title), String::new()));
                }
                changes.push(format!("Название книги: «{title}»"));
            }
        }
        // фигура квестов по умолчанию для всей книги (data.snbt default_quest_shape)
        if let (Some(s), Some(data)) = (model.str_at("defaultShape").filter(|s| valid_shape(s)), self.data.as_mut()) {
            let root = &mut data.doc.root;
            if root.str_at("default_quest_shape").unwrap_or("") != s && !(s.is_empty() && root.get("default_quest_shape").is_none()) {
                root.set("default_quest_shape", Node::str(s));
                changes.push(format!("Фигура квестов в книге: {}", if s.is_empty() { "круг" } else { s }));
            }
        }

        // группы глав
        let model_groups = model.list_at("groups");
        if model.get("groups").is_some() && (self.groups.is_some() || !model_groups.is_empty()) {
            if self.groups.is_none() {
                self.groups = Some(File::create(
                    format!("{}/chapter_groups.{}", self.base, self.ext()),
                    d,
                    self.crlf,
                ));
            }
            let gfile = self.groups.as_mut().unwrap();
            let list = ensure_list(&mut gfile.doc.root, "chapter_groups");
            let lang_mode = self.lang_mode;
            let mut cx = Ctx {
                d,
                style,
                taken: &mut taken,
                ids: &mut ids,
                changes: &mut changes,
            };
            let mut group_texts = Vec::new();
            sync_list(
                list,
                &model_groups,
                &mut cx,
                |g, m, cx, fresh| {
                    if fresh {
                        // группы FTB 1.20 пишутся в одну строку
                        if let Val::Compound { style, .. } = &mut g.val {
                            if cx.d != Dialect::Json5 {
                                *style = snbt::Style::Inline;
                            }
                        }
                    }
                    let title = clean_line(m.str_at("title").unwrap_or(""), 200);
                    let id = g.str_at("id").unwrap_or_default().to_string();
                    if lang_mode == LangMode::Inline {
                        field(g, "title", Node::str(&title), Node::str(""));
                    } else {
                        group_texts.push((
                            format!("chapter_group.{id}.title"),
                            s_or_none(&title),
                            String::new(),
                        ));
                    }
                    Ok(())
                },
                "Группы глав",
            )?;
            texts.items.extend(group_texts);
        }

        // главы
        let mut pool: HashMap<String, Node> = HashMap::new();
        for c in &self.chapters {
            for q in c.doc.root.list_at("quests") {
                if let Some(id) = q.str_at("id").and_then(norm_id) {
                    pool.insert(id, q.clone().detached());
                }
            }
        }
        let model_chapters = model.list_at("chapters");
        let mut seen_files: HashSet<String> = HashSet::new();
        let mut keep_chapters: HashSet<String> = HashSet::new();
        for (ci, mc) in model_chapters.iter().enumerate() {
            let raw = mc.str_at("id").unwrap_or_default();
            let mut cx = Ctx {
                d,
                style,
                taken: &mut taken,
                ids: &mut ids,
                changes: &mut changes,
            };
            let cid = cx.id(raw)?;
            keep_chapters.insert(cid.clone());
            let mut fresh_chapter = false;
            let idx = match self.chapters.iter().position(|c| {
                c.doc.root.str_at("id").and_then(norm_id).as_deref() == Some(cid.as_str())
            }) {
                Some(i) => i,
                None => {
                    fresh_chapter = true;
                    // новая глава: свой файл с уникальным именем
                    let wanted = slug(
                        mc.str_at("filename")
                            .filter(|s| !s.is_empty())
                            .or_else(|| mc.str_at("title"))
                            .unwrap_or("chapter"),
                    );
                    let mut name = wanted.clone();
                    let mut k = 2;
                    while self.chapters.iter().any(|c| file_stem(&c.rel) == name)
                        || seen_files.contains(&name)
                    {
                        name = format!("{wanted}_{k}");
                        k += 1;
                    }
                    seen_files.insert(name.clone());
                    let mut f = File::create(
                        format!("{}/chapters/{name}.{}", self.base, self.ext()),
                        d,
                        self.crlf,
                    );
                    let r = &mut f.doc.root;
                    if d == Dialect::Json5 {
                        r.set("id", Node::str(&cid));
                        r.set("filename", Node::str(&name));
                        r.set("order_index", Node::int(ci as i64));
                    } else {
                        r.set("default_hide_dependency_lines", Node::bool(false));
                        r.set("default_quest_shape", Node::str(""));
                        r.set("filename", Node::str(&name));
                        r.set("id", Node::str(&cid));
                        r.set("order_index", Node::int(ci as i64));
                        r.set("quest_links", Node::list(vec![]));
                        r.set("quests", Node::list(vec![]));
                    }
                    cx.changes.push(format!(
                        "Новая глава «{}»",
                        mc.str_at("title").unwrap_or(&name)
                    ));
                    self.chapters.push(f);
                    self.chapters.len() - 1
                }
            };
            let filename = self.chapters[idx]
                .doc
                .root
                .str_at("filename")
                .map(str::to_string)
                .unwrap_or_else(|| file_stem(&self.chapters[idx].rel));
            let lang_mode = self.lang_mode;
            let sub_key = format!("chapter.{cid}.chapter_subtitle");
            let old_title = self
                .text(&lang, &self.chapters[idx].doc.root, "title", &format!("chapter.{cid}.title"))
                .unwrap_or_default();
            let old_sub = self.lines(&lang, &self.chapters[idx].doc.root, "subtitle", &sub_key);
            let root = &mut self.chapters[idx].doc.root;
            // поля главы
            let title = clean_line(mc.str_at("title").unwrap_or(""), 200);
            if !fresh_chapter && title != old_title {
                cx.changes.push(if old_title.trim().is_empty() {
                    format!("Глава названа «{title}»")
                } else {
                    format!("Глава «{}» переименована в «{title}»", old_title.trim())
                });
            }
            // подзаголовок главы — список строк, как описание квеста
            if mc.get("subtitle").is_some() {
                let sub: Vec<String> = mc
                    .list_at("subtitle")
                    .iter()
                    .filter_map(|l| l.as_str())
                    .map(|l| clean_line(l, 300))
                    .take(20)
                    .collect();
                let sub_empty = sub.iter().all(|l| l.is_empty());
                let old_empty = old_sub.iter().all(|l| l.is_empty());
                if sub != old_sub && !(sub_empty && old_empty) {
                    let node = (!sub_empty).then(|| Node::list(sub.iter().map(|l| Node::str(l)).collect()));
                    if lang_mode == LangMode::Inline {
                        put(root, "subtitle", node);
                    } else {
                        texts.items.push((sub_key.clone(), node, String::new()));
                    }
                    if !fresh_chapter {
                        cx.changes.push(format!("Глава «{title}»: подзаголовок"));
                    }
                }
            }
            if lang_mode == LangMode::Inline {
                field(root, "title", Node::str(&title), Node::str(""));
            } else {
                texts.items.push((
                    format!("chapter.{cid}.title"),
                    s_or_none(&title),
                    String::new(),
                ));
            }
            let group = mc.str_at("group").and_then(norm_id);
            let old_group = root.str_at("group").and_then(norm_id);
            if group != old_group {
                put(root, "group", group.map(|g| Node::str(&g)));
            }
            if mc.get("icon").is_some() {
                put_item(root, "icon", mc.get("icon"), &cx);
            }
            if let Some(o) = mc.i64_at("order") {
                if root.i64_at("order_index") != Some(o) {
                    root.set("order_index", Node::int(o));
                }
            }
            if let Some(s) = mc.str_at("defaultShape").filter(|s| valid_shape(s)) {
                if root.get("default_quest_shape").is_some() || !s.is_empty() {
                    root.set("default_quest_shape", Node::str(s));
                }
            }
            if let Some(h) = mc.bool_at("hideLines") {
                field(
                    root,
                    "default_hide_dependency_lines",
                    Node::bool(h),
                    Node::bool(false),
                );
            }
            // квесты
            let model_quests = mc.list_at("quests");
            let list = ensure_list(root, "quests");
            let mut quest_texts = Vec::new();
            let pool_ref = &mut pool;
            sync_list_with_pool(list, &model_quests, &mut cx, pool_ref, |q, m, cx, fresh| {
                apply_quest(q, m, cx, fresh, lang_mode, &mut quest_texts, &filename)
            })?;
            texts.items.extend(quest_texts);
            // картинки на холсте главы: после квестов — «показать после квеста» может ссылаться на новый квест
            if let Some(list) = mc.get("images").filter(|n| matches!(n.val, Val::List { .. })) {
                let old: Vec<Node> = root.list_at("images").into_iter().cloned().collect();
                let mut out = Vec::new();
                for m in list.items().into_iter().take(500) {
                    let mut n = m
                        .i64_at("k")
                        .and_then(|k| usize::try_from(k).ok())
                        .and_then(|k| old.get(k).cloned())
                        .unwrap_or_else(Node::compound);
                    apply_image(&mut n, m, &mut cx)?;
                    out.push(n);
                }
                let same = old.len() == out.len() && old.iter().zip(&out).all(|(a, b)| a.same(b));
                if !same {
                    if out.is_empty() {
                        root.remove("images");
                    } else {
                        root.set("images", Node::list(out));
                    }
                    cx.changes.push(format!("Глава «{title}»: картинки на холсте ({})", list.items().len()));
                }
            }
        }
        // удалённые главы
        let mut removed_chapters = Vec::new();
        self.chapters.retain(|c| {
            let id = c
                .doc
                .root
                .str_at("id")
                .and_then(norm_id)
                .unwrap_or_default();
            let keep = keep_chapters.contains(&id) || model.get("chapters").is_none();
            if !keep {
                removed_chapters.push((
                    c.rel.clone(),
                    id,
                    c.doc
                        .root
                        .str_at("filename")
                        .map(str::to_string)
                        .unwrap_or_else(|| file_stem(&c.rel)),
                ));
            }
            keep
        });
        for (rel, id, filename) in &removed_chapters {
            changes.push(format!("Глава удалена ({})", file_stem(rel)));
            writes.push((rel.clone(), None));
            texts
                .items
                .push((format!("chapter.{id}.title"), None, String::new()));
            if self.lang_mode == LangMode::Split {
                for l in self.lang.keys() {
                    let lrel = format!("{}/lang/{l}/chapters/{filename}.{}", self.base, self.ext());
                    if self.lang[l].iter().any(|f| f.rel == lrel) {
                        writes.push((lrel, None));
                    }
                }
            }
        }

        // тексты квестов и глав в lang/
        if self.lang_mode != LangMode::Inline {
            // ключи того, что удалили в этой правке (старые «осиротевшие» ключи переводчиков не трогаем)
            let mut alive = HashSet::new();
            for c in &self.chapters {
                collect_ids(&c.doc.root, &mut alive);
            }
            for g in self.groups.iter() {
                collect_ids(&g.doc.root, &mut alive);
            }
            for t in &self.tables {
                collect_ids(&t.doc.root, &mut alive);
            }
            for files in self.lang.values_mut() {
                for f in files.iter_mut() {
                    if writes.iter().any(|w| w.0 == f.rel) {
                        continue;
                    }
                    let dead: Vec<String> = f
                        .doc
                        .root
                        .entries()
                        .iter()
                        .filter(|e| {
                            let mut parts = e.key.split('.');
                            let kind = parts.next().unwrap_or("");
                            matches!(
                                kind,
                                "quest" | "task" | "reward" | "chapter" | "chapter_group"
                            ) && parts
                                .next()
                                .and_then(norm_id)
                                .is_some_and(|id| before.contains(&id) && !alive.contains(&id))
                        })
                        .map(|e| e.key.clone())
                        .collect();
                    for k in dead {
                        f.doc.root.remove(&k);
                    }
                }
            }
            self.put_texts(&lang, &texts.items);
        }

        // план записи
        for f in self.all_files() {
            if writes.iter().any(|w| w.0 == f.rel) {
                continue;
            }
            if f.new || f.doc.changed() {
                writes.push((f.rel.clone(), Some(f.doc.write())));
            }
        }
        if writes.is_empty() {
            changes.clear();
        }
        if let Some(e) = ITEM_ERROR.with(|x| x.borrow_mut().take()) {
            return Err(e);
        }
        Ok(Plan {
            writes,
            changes,
            ids,
        })
    }

    fn put_texts(&mut self, lang: &str, items: &[(String, Option<Node>, String)]) {
        // только то, что отличается от показанного автору (с запасным английским): иначе сохранение без правок
        // скопировало бы все английские тексты в другой язык
        let empty = |n: &Node| {
            n.as_str().is_some_and(str::is_empty)
                || matches!(&n.val, Val::List { items, .. } if items.is_empty())
        };
        let items: Vec<(String, Option<Node>, String)> = items
            .iter()
            .filter(|(key, value, _)| match (self.lang_get(lang, key), value) {
                (None, None) => false,
                (Some(cur), None) => !empty(cur),
                (None, Some(v)) => !empty(v),
                (Some(cur), Some(v)) => !cur.same(v),
            })
            .cloned()
            .collect();
        let items = &items;
        let ext = self.ext();
        let d = self.dialect();
        let base = self.base.clone();
        let mode = self.lang_mode;
        let crlf = self.crlf;
        let files = self.lang.entry(lang.to_string()).or_default();
        for (key, value, chapter) in items {
            // уже есть в каком-то файле языка — правим там
            if let Some(f) = files.iter_mut().find(|f| f.doc.root.get(key).is_some()) {
                match value {
                    Some(v) => {
                        f.doc.root.set(key, v.clone());
                    }
                    None => {
                        f.doc.root.remove(key);
                    }
                }
                continue;
            }
            let Some(v) = value else { continue };
            let rel = match mode {
                LangMode::Single => format!("{base}/lang/{lang}.{ext}"),
                _ if key.starts_with("chapter_group.") => {
                    format!("{base}/lang/{lang}/chapter_group.{ext}")
                }
                _ if key.starts_with("chapter.") => format!("{base}/lang/{lang}/chapter.{ext}"),
                _ if key.starts_with("reward_table.") => {
                    format!("{base}/lang/{lang}/reward_table.{ext}")
                }
                _ if key.starts_with("file.") => format!("{base}/lang/{lang}/file.{ext}"),
                _ => format!("{base}/lang/{lang}/chapters/{chapter}.{ext}"),
            };
            let idx = match files.iter().position(|f| f.rel == rel) {
                Some(i) => i,
                None => {
                    files.push(File::create(rel, d, crlf));
                    files.len() - 1
                }
            };
            files[idx].doc.root.set(key, v.clone());
        }
    }
}

/// Как `sync_list`, но квест может прийти из другой главы — тогда переносится целиком (с неизвестными полями).
fn sync_list_with_pool<F>(
    list: &mut Node,
    model: &[&Node],
    cx: &mut Ctx,
    pool: &mut HashMap<String, Node>,
    mut apply: F,
) -> Result<(), String>
where
    F: FnMut(&mut Node, &Node, &mut Ctx, bool) -> Result<(), String>,
{
    let mut want = Vec::new();
    for m in model {
        want.push(cx.id(m.str_at("id").unwrap_or_default())?);
    }
    let keep: HashSet<&String> = want.iter().collect();
    let removed = list.retain(|n| {
        n.str_at("id")
            .and_then(norm_id)
            .is_some_and(|id| keep.contains(&id))
    });
    if removed > 0 {
        cx.changes
            .push(format!("Квестов убрано из главы: {removed}"));
    }
    for (m, id) in model.iter().zip(&want) {
        let pos = list
            .items()
            .iter()
            .position(|n| n.str_at("id").and_then(norm_id).as_deref() == Some(id.as_str()));
        match pos {
            Some(i) => apply(&mut list.items_mut()[i], m, cx, false)?,
            None => {
                let (mut node, fresh) = match pool.remove(id) {
                    Some(n) => (n, false),
                    None => {
                        let mut n = Node::compound();
                        n.set("id", Node::str(id));
                        cx.changes.push(format!("Новый квест «{}»", quest_label(m)));
                        (n, true)
                    }
                };
                apply(&mut node, m, cx, fresh)?;
                list.push(node);
            }
        }
    }
    let order: Vec<usize> = want
        .iter()
        .filter_map(|id| {
            list.items()
                .iter()
                .position(|n| n.str_at("id").and_then(norm_id).as_deref() == Some(id.as_str()))
        })
        .collect();
    list.reorder(&order);
    Ok(())
}

fn apply_quest(
    q: &mut Node,
    m: &Node,
    cx: &mut Ctx,
    fresh: bool,
    mode: LangMode,
    texts: &mut Vec<(String, Option<Node>, String)>,
    chapter_file: &str,
) -> Result<(), String> {
    let id = q.str_at("id").and_then(norm_id).unwrap_or_default();
    let before = if fresh { None } else { Some(q.clone()) };
    // позиция и вид
    let x = m.f64_at("x").unwrap_or(0.0);
    let y = m.f64_at("y").unwrap_or(0.0);
    if !(x.is_finite() && y.is_finite() && x.abs() < 1e6 && y.abs() < 1e6) {
        return Err("Квест улетел за край холста.".into());
    }
    q.set("x", Node::double(x, cx.d));
    q.set("y", Node::double(y, cx.d));
    let size = m.f64_at("size").unwrap_or(1.0).clamp(0.25, 8.0);
    field(q, "size", Node::double(size, cx.d), Node::double(1.0, cx.d));
    let shape = m.str_at("shape").unwrap_or("");
    if valid_shape(shape) {
        field(q, "shape", Node::str(shape), Node::str(""));
    }
    field(
        q,
        "optional",
        Node::bool(m.bool_at("optional").unwrap_or(false)),
        Node::bool(false),
    );
    field(
        q,
        "hide_dependency_lines",
        Node::bool(m.bool_at("hideLines").unwrap_or(false)),
        Node::bool(false),
    );
    if m.get("icon").is_some() {
        put_item(q, "icon", m.get("icon"), cx);
    }
    // зависимости
    let mut deps = Vec::new();
    for d in m.list_at("deps") {
        if let Some(raw) = d.as_str() {
            let did = cx.id(raw)?;
            if did != id && !deps.contains(&did) {
                deps.push(did);
            }
        }
    }
    let same_deps = q
        .list_at("dependencies")
        .iter()
        .filter_map(|d| d.as_str().and_then(norm_id))
        .collect::<Vec<_>>()
        == deps;
    if !same_deps {
        put(
            q,
            "dependencies",
            (!deps.is_empty()).then(|| Node::list(deps.iter().map(|d| Node::str(d)).collect())),
        );
    }
    // тексты
    let title = clean_line(m.str_at("title").unwrap_or(""), 300);
    let subtitle = clean_line(m.str_at("subtitle").unwrap_or(""), 300);
    let desc: Vec<String> = m
        .list_at("description")
        .iter()
        .filter_map(|l| l.as_str())
        .map(|l| clean_line(l, 4000))
        .take(200)
        .collect();
    if mode == LangMode::Inline {
        field(q, "title", Node::str(&title), Node::str(""));
        field(q, "subtitle", Node::str(&subtitle), Node::str(""));
        let same = q.strings_at("description").unwrap_or_default() == desc;
        if !same {
            field(
                q,
                "description",
                Node::list(desc.iter().map(|l| Node::str(l)).collect()),
                Node::list(vec![]),
            );
        }
    } else {
        texts.push((
            format!("quest.{id}.title"),
            s_or_none(&title),
            chapter_file.to_string(),
        ));
        texts.push((
            format!("quest.{id}.quest_subtitle"),
            s_or_none(&subtitle),
            chapter_file.to_string(),
        ));
        texts.push((
            format!("quest.{id}.quest_desc"),
            (!desc.is_empty()).then(|| Node::list(desc.iter().map(|l| Node::str(l)).collect())),
            chapter_file.to_string(),
        ));
    }
    // задачи и награды
    let tasks = m.list_at("tasks");
    if !tasks.is_empty() || q.get("tasks").is_some() {
        let list = ensure_list(q, "tasks");
        sync_list(list, &tasks, cx, apply_task, "Задачи")?;
        if list.items().is_empty() {
            q.remove("tasks");
        }
    }
    let rewards = m.list_at("rewards");
    if !rewards.is_empty() || q.get("rewards").is_some() {
        let list = ensure_list(q, "rewards");
        sync_list(list, &rewards, cx, apply_reward, "Награды")?;
        if list.items().is_empty() {
            q.remove("rewards");
        }
    }
    // тексты задач и наград в lang/ (заголовки задач)
    if mode != LangMode::Inline {
        for (key, list) in [("task", &tasks), ("reward", &rewards)] {
            for t in list.iter() {
                if let (Some(raw), Some(tt)) = (t.str_at("id"), t.str_at("title")) {
                    let tid = cx.id(raw)?;
                    texts.push((
                        format!("{key}.{tid}.title"),
                        s_or_none(&clean_line(tt, 300)),
                        chapter_file.to_string(),
                    ));
                }
            }
        }
    } else {
        for (key, list) in [("tasks", &tasks), ("rewards", &rewards)] {
            for t in list.iter() {
                let (Some(raw), Some(tt)) = (t.str_at("id"), t.str_at("title")) else {
                    continue;
                };
                let tid = cx.id(raw)?;
                if let Some(node) = q.get_mut(key).and_then(|l| {
                    l.items_mut()
                        .into_iter()
                        .find(|n| n.str_at("id").and_then(norm_id).as_deref() == Some(tid.as_str()))
                }) {
                    field(
                        node,
                        "title",
                        Node::str(&clean_line(tt, 300)),
                        Node::str(""),
                    );
                }
            }
        }
    }
    if let Some(b) = before {
        if !b.same(q) {
            cx.changes.push(format!("Квест «{}» изменён", quest_label(m)));
        }
    }
    Ok(())
}

/// Ключ названия книги в lang/ (FTB 1.21+: `file.0000000000000001.title`).
const BOOK_TITLE_KEY: &str = "file.0000000000000001.title";

/// FTB 2001 показывает подсказку картинки игроку, только если у неё есть `click` (ChapterImageButton.checkMouseOver,
/// проверено в игре). Этот щелчок ничего не делает: `custom:` уходит в CustomClickEvent, а слушателя у него нет.
const HOVER_CLICK: &str = "custom:vorda_studio:hover";

/// Картинка на холсте главы (`ChapterImage` FTB Quests 2001): позиция, размер, поворот, текстура и необязательное.
/// `k` — номер в файле: по нему при сохранении берётся старый узел, и чужие поля остаются.
fn image_model(i: usize, n: &Node) -> Node {
    obj()
        .n("k", i as f64)
        .n("x", n.f64_at("x").unwrap_or(0.0))
        .n("y", n.f64_at("y").unwrap_or(0.0))
        .n("width", n.f64_at("width").unwrap_or(1.0))
        .n("height", n.f64_at("height").unwrap_or(1.0))
        .n("rotation", n.f64_at("rotation").unwrap_or(0.0))
        .s("image", n.str_at("image").unwrap_or(""))
        .strs("hover", &n.strings_at("hover").unwrap_or_default())
        .s("click", n.str_at("click").filter(|c| *c != HOVER_CLICK).unwrap_or(""))
        .n("color", n.i64_at("color").unwrap_or(0xFFFFFF) as f64)
        .n("alpha", n.i64_at("alpha").unwrap_or(255) as f64)
        .n("order", n.i64_at("order").unwrap_or(0) as f64)
        .s("dependency", n.str_at("dependency").and_then(norm_id).as_deref().unwrap_or(""))
        .b("corner", n.bool_at("corner").unwrap_or(false))
        .b("dev", n.bool_at("dev").unwrap_or(false))
        .done()
}

/// Ставит ключ, только если значение по смыслу другое (чтобы не менять `1.0d` на `1d` зря).
fn set_same(n: &mut Node, key: &str, v: Node) {
    if !n.get(key).is_some_and(|c| c.same(&v)) {
        n.set(key, v);
    }
}

fn apply_image(n: &mut Node, m: &Node, cx: &mut Ctx) -> Result<(), String> {
    let num = |k: &str, def: f64, lo: f64, hi: f64| m.f64_at(k).filter(|v| v.is_finite()).unwrap_or(def).clamp(lo, hi);
    let image = m.str_at("image").unwrap_or("").trim();
    if !super::theme::texture_ok(image) {
        return Err(format!("Картинка на холсте: неверный путь «{}».", image.chars().take(60).collect::<String>()));
    }
    // как пишет FTB: x, y, размер, поворот и картинка — всегда; остальное — только если не по умолчанию
    set_same(n, "x", Node::double(num("x", 0.0, -1e5, 1e5), cx.d));
    set_same(n, "y", Node::double(num("y", 0.0, -1e5, 1e5), cx.d));
    set_same(n, "width", Node::double(num("width", 1.0, 0.05, 64.0), cx.d));
    set_same(n, "height", Node::double(num("height", 1.0, 0.05, 64.0), cx.d));
    set_same(n, "rotation", Node::double(num("rotation", 0.0, -360.0, 360.0), cx.d));
    set_same(n, "image", Node::str(image));
    let hover: Vec<String> = m
        .list_at("hover")
        .iter()
        .filter_map(|l| l.as_str())
        .map(|l| clean_line(l, 300))
        .take(10)
        .collect();
    let hover_old = n.strings_at("hover").unwrap_or_default();
    if hover != hover_old {
        put(n, "hover", (!hover.iter().all(String::is_empty)).then(|| Node::list(hover.iter().map(|l| Node::str(l)).collect())));
    }
    let mut click = clean_line(m.str_at("click").unwrap_or(""), 300);
    let has_hover = !hover.iter().all(String::is_empty);
    let fresh = m.f64_at("k").unwrap_or(-1.0) < 0.0;
    if click.is_empty() && has_hover && (fresh || hover != hover_old || n.str_at("click") == Some(HOVER_CLICK)) {
        click = HOVER_CLICK.into();
    }
    field(n, "click", Node::str(&click), Node::str(""));
    if click.is_empty() {
        n.remove("click");
    }
    let int = |k: &str, def: i64, lo: i64, hi: i64| m.i64_at(k).unwrap_or(def).clamp(lo, hi);
    for (k, def, lo, hi) in [("color", 0xFFFFFF, 0, 0xFFFFFF), ("alpha", 255, 0, 255), ("order", 0, -1000, 1000)] {
        let v = int(k, def, lo, hi);
        if v == def {
            n.remove(k);
        } else {
            set_same(n, k, Node::int(v));
        }
    }
    for k in ["corner", "dev"] {
        field(n, k, Node::bool(m.bool_at(k).unwrap_or(false)), Node::bool(false));
    }
    let dep = m.str_at("dependency").unwrap_or("").trim();
    if dep.is_empty() {
        n.remove("dependency");
    } else {
        let id = cx.id(dep)?;
        set_same(n, "dependency", Node::str(&id));
    }
    Ok(())
}

/// Подпись квеста для сводки: название, иначе то, что показывает интерфейс (`label`), иначе по первой задаче.
fn quest_label(m: &Node) -> String {
    let t = clean_line(m.str_at("title").unwrap_or(""), 120);
    if !t.trim().is_empty() {
        return t.trim().to_string();
    }
    if let Some(l) = m.str_at("label").map(|l| clean_line(l, 120)).filter(|l| !l.trim().is_empty()) {
        return l.trim().to_string();
    }
    for t in m.list_at("tasks") {
        if let Some(id) = t.get("item").and_then(|i| i.str_at("id")) {
            let n = t.i64_at("count").unwrap_or(1);
            return if n > 1 { format!("{n}× {id}") } else { id.to_string() };
        }
        if let Some(target) = t.str_at("target").filter(|s| !s.is_empty()) {
            return target.to_string();
        }
    }
    "без названия".into()
}

fn collect_ids(n: &Node, out: &mut HashSet<String>) {
    match &n.val {
        Val::Compound { entries, .. } => {
            for e in entries {
                if e.key == "id" {
                    if let Some(id) = e.node.as_str().and_then(norm_id) {
                        out.insert(id);
                    }
                } else {
                    collect_ids(&e.node, out);
                }
            }
        }
        Val::List { items, .. } => items.iter().for_each(|i| collect_ids(&i.node, out)),
        _ => {}
    }
}

/// Имя файла главы из названия: латиница, цифры, `_` (как делает FTB).
pub fn slug(title: &str) -> String {
    let mut out = String::new();
    for c in strip_format(title).to_lowercase().chars() {
        let mapped = match c {
            'a'..='z' | '0'..='9' => Some(c.to_string()),
            ' ' | '-' | '_' => Some("_".into()),
            c => translit(c).map(str::to_string),
        };
        if let Some(m) = mapped {
            if !(m == "_" && (out.is_empty() || out.ends_with('_'))) {
                out.push_str(&m);
            }
        }
        if out.len() >= 48 {
            break;
        }
    }
    let out = out.trim_matches('_').to_string();
    if out.is_empty() {
        "chapter".into()
    } else {
        out
    }
}

/// Форматирование FTB (`&a`, `§l`) — прочь.
pub fn strip_format(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if (c == '&' || c == '§') && it.peek().is_some_and(|n| n.is_ascii_alphanumeric()) {
            it.next();
            continue;
        }
        out.push(c);
    }
    out
}

fn translit(c: char) -> Option<&'static str> {
    Some(match c {
        'а' => "a",
        'б' => "b",
        'в' => "v",
        'г' => "g",
        'д' => "d",
        'е' | 'ё' | 'э' => "e",
        'ж' => "zh",
        'з' => "z",
        'и' | 'й' => "i",
        'к' => "k",
        'л' => "l",
        'м' => "m",
        'н' => "n",
        'о' => "o",
        'п' => "p",
        'р' => "r",
        'с' => "s",
        'т' => "t",
        'у' => "u",
        'ф' => "f",
        'х' => "h",
        'ц' => "c",
        'ч' => "ch",
        'ш' => "sh",
        'щ' => "sch",
        'ы' => "y",
        'ю' => "yu",
        'я' => "ya",
        'ь' | 'ъ' => "",
        _ => return None,
    })
}

/// Записывает план на диск: каждый файл — через временный рядом и переименование. Пути — только внутри книги.
pub fn write_plan(dir: &Path, base: &str, plan: &Plan) -> Result<(), String> {
    for (rel, text) in &plan.writes {
        if !rel.starts_with(base)
            || rel.split('/').any(|p| p == ".." || p.is_empty())
            || rel.contains(':')
            || rel.contains('\\')
        {
            return Err(format!("Недопустимый путь {rel}."));
        }
        let path = dir.join(rel);
        match text {
            Some(t) => {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|e| format!("Не удалось создать папку для {rel} ({e})."))?;
                }
                let tmp = path.with_extension("vorda-tmp");
                fs::write(&tmp, t.as_bytes())
                    .map_err(|e| format!("Не удалось записать {rel} ({e})."))?;
                fs::rename(&tmp, &path).map_err(|e| {
                    let _ = fs::remove_file(&tmp);
                    format!("Не удалось записать {rel} ({e}).")
                })?;
            }
            None => {
                if path.is_file() {
                    fs::remove_file(&path)
                        .map_err(|e| format!("Не удалось удалить {rel} ({e})."))?;
                }
            }
        }
    }
    Ok(())
}

/// Готовая обёртка для ответа интерфейсу: план → JSON.
pub fn plan_json(plan: &Plan) -> Node {
    let mut ids = Node::compound();
    for (k, v) in &plan.ids {
        ids.set(k, Node::str(v));
    }
    obj()
        .strs(
            "files",
            &plan
                .writes
                .iter()
                .map(|(r, t)| {
                    if t.is_some() {
                        r.clone()
                    } else {
                        format!("− {r}")
                    }
                })
                .collect::<Vec<_>>(),
        )
        .strs("changes", &plan.changes)
        .v("ids", ids)
        .done()
}

#[allow(dead_code)]
fn _unused(_: Obj) {}
