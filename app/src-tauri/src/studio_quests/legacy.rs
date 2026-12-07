//! Студия · квесты: книга FTB Quests для Minecraft 1.12 (`config/ftbquests/normal/`) — чтение и запись.
//!
//! Устройство (ветка `1.12` FTB Quests, `QuestFile.writeDataFull/readDataFull`):
//! - `file.snbt` — настройки книги;
//! - `chapters/index.snbt` — `index: ["<id>", …]`: порядок глав. Игра читает **только** главы из этого списка;
//! - `chapters/<id главы>/chapter.snbt` — глава: `title`, `icon`, `description` (подзаголовок, список строк),
//!   `always_invisible`, `group`, `default_quest_shape`;
//! - `chapters/<id главы>/<id квеста>.snbt` — квест. Его id — имя файла. `description` — подзаголовок (строка),
//!   `text` — описание (список). Задачи и награды — с `uid`.
//!
//! id — 8 hex в нижнем регистре (`%08x` от int). Предмет — строка `"мод:предмет [количество [мета]]"` или стак
//! `{ id, Count, Damage, tag }`; в задаче с предметами — список `items: [{ item: "…" }]`.
//! Запись — как у новых форматов: правятся только поля, которые знает Студия; нетронутые файлы и узлы остаются
//! байт-в-байт; файлы пишутся с запятыми, как пишет FTB 1.12.

use super::book::{self, clean_line, field, fnv, item_of, norm_id, put, short_type, valid_item, valid_shape, File, Plan};
use super::json::{self, obj};
use super::snbt::{self, Dialect, Node, Val};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_FILE: u64 = 8 << 20;

/// Задачи, которые Студия умеет править в книге 1.12 (остальные сохраняются как есть).
const TASKS: &[&str] = &["item", "kill", "advancement", "dimension", "checkmark", "xp"];
/// Награды, которые Студия умеет править в книге 1.12.
const REWARDS: &[&str] = &["item", "xp", "xp_levels", "command"];

/// Что в книге 1.12 Студия не правит — показывается автору в панели.
pub const LIMITS: &[&str] = &[
    "Таблицы наград (случайная награда, лут, выбор) Студия показывает, но не меняет — их правят в игре.",
    "Группы глав в 1.12 правятся только в игре.",
    "Предмет выбирается без метаданных: цветную шерсть или краситель с номером ставь в игре.",
    "В задаче с несколькими предметами Студия меняет только первый, остальные сохраняются.",
    "Задачи «структура» и «биом» появились после 1.12 — в этой книге их нет.",
];

struct Quest {
    id: String,
    file: File,
}

struct Chapter {
    id: String,
    /// Папка главы от папки сборки: `config/ftbquests/normal/chapters/<id>`.
    dir: String,
    /// `chapter.snbt` (может не быть: глава из списка без папки).
    file: Option<File>,
    quests: Vec<Quest>,
}

pub struct Old {
    pub base: String,
    data: Option<File>,
    index: Option<File>,
    chapters: Vec<Chapter>,
    pub problems: Vec<(String, String)>,
    crlf: bool,
}

fn rel_of(dir: &Path, p: &Path) -> String {
    p.strip_prefix(dir)
        .unwrap_or(p)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Файл книги 1.12: всегда диалект с запятыми (так пишет FTB 1.12).
fn load(dir: &Path, p: &Path, problems: &mut Vec<(String, String)>) -> Option<File> {
    let meta = fs::symlink_metadata(p).ok()?;
    if !meta.is_file() {
        return None;
    }
    let rel = rel_of(dir, p);
    if meta.len() > MAX_FILE {
        problems.push((rel, "Файл больше 8 МБ — Студия его не трогает.".into()));
        return None;
    }
    let text = String::from_utf8_lossy(&fs::read(p).ok()?).into_owned();
    match snbt::parse(&text, Dialect::Snbt112) {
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
}

/// id 1.12 (строка hex или число) → 16 hex, как во всей Студии.
fn id_of(n: Option<&Node>) -> Option<String> {
    let n = n?;
    if let Some(s) = n.as_str() {
        return id_str(s);
    }
    n.as_i64().map(|v| format!("{:016X}", v as u32 as u64))
}

fn id_str(s: &str) -> Option<String> {
    norm_id(s).filter(|v| v.starts_with("00000000"))
}

/// 16 hex → имя в книге 1.12: 8 hex в нижнем регистре.
fn code(id: &str) -> String {
    id[id.len().saturating_sub(8)..].to_ascii_lowercase()
}

fn dim_name(v: i64) -> String {
    match v {
        0 => "minecraft:overworld".into(),
        -1 => "minecraft:the_nether".into(),
        1 => "minecraft:the_end".into(),
        _ => v.to_string(),
    }
}

fn dim_num(s: &str) -> Option<i64> {
    match s.trim() {
        "minecraft:overworld" | "overworld" => Some(0),
        "minecraft:the_nether" | "the_nether" | "nether" => Some(-1),
        "minecraft:the_end" | "the_end" | "end" => Some(1),
        t => t.parse().ok(),
    }
}

/// Предмет из элемента `items` задачи: `{ item: "…" }`, `{ item: { id … } }` или сам стак `{ id … }`.
fn elem_item(e: &Node) -> Option<Node> {
    item_of(e.get("item")).or_else(|| item_of(Some(e)))
}

/// id предмета записи (без количества и меты).
fn stack_id(n: &Node) -> Option<String> {
    match &n.val {
        Val::Compound { .. } => n
            .str_at("id")
            .map(str::to_string)
            .or_else(|| n.get("item").and_then(stack_id)),
        _ => n
            .as_str()
            .and_then(|s| s.split_whitespace().next())
            .map(str::to_string),
    }
}

fn index_ids(root: &Node) -> Vec<String> {
    match root.get("index") {
        Some(n) => n.items().into_iter().filter_map(|x| id_of(Some(x))).collect(),
        None => Vec::new(),
    }
}

impl Old {
    pub fn load(dir: &Path, base: &str) -> Old {
        let root = dir.join(base);
        let mut problems = Vec::new();
        let data = load(dir, &root.join("file.snbt"), &mut problems);
        let index = load(dir, &root.join("chapters/index.snbt"), &mut problems);
        let mut dirs: BTreeMap<String, PathBuf> = BTreeMap::new();
        if let Ok(rd) = fs::read_dir(root.join("chapters")) {
            let mut list: Vec<PathBuf> = rd.filter_map(Result::ok).map(|e| e.path()).collect();
            list.sort();
            for p in list {
                let is_dir = fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir());
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                if let (true, Some(id)) = (is_dir, id_str(name)) {
                    dirs.insert(id, p);
                }
            }
        }
        let order: Vec<String> = match &index {
            Some(f) => {
                let ids = index_ids(&f.doc.root);
                for (id, p) in &dirs {
                    if !ids.contains(id) {
                        problems.push((
                            rel_of(dir, p),
                            "Папки нет в chapters/index.snbt — игра эту главу не показывает.".into(),
                        ));
                    }
                }
                ids
            }
            // без списка — все папки по имени (выдержки и полусобранные книги)
            None => dirs.keys().cloned().collect(),
        };
        let mut chapters = Vec::new();
        for id in order {
            let rel_dir = format!("{base}/chapters/{}", code(&id));
            let Some(p) = dirs.get(&id) else {
                // в списке есть, папки нет: игра покажет пустую главу без названия
                chapters.push(Chapter {
                    id,
                    dir: rel_dir,
                    file: None,
                    quests: Vec::new(),
                });
                continue;
            };
            let file = load(dir, &p.join("chapter.snbt"), &mut problems);
            let mut files: Vec<PathBuf> = fs::read_dir(p)
                .map(|rd| rd.filter_map(Result::ok).map(|e| e.path()).collect())
                .unwrap_or_default();
            files.sort();
            let mut quests = Vec::new();
            for f in files {
                let name = f.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                if name.starts_with("chapter.") {
                    continue;
                }
                if name.ends_with(".nbt") {
                    problems.push((
                        rel_of(dir, &f),
                        "Старый двоичный файл квеста — открой книгу в игре, FTB Quests перепишет его в .snbt.".into(),
                    ));
                    continue;
                }
                let Some(qid) = name.strip_suffix(".snbt").and_then(id_str) else {
                    continue;
                };
                if let Some(file) = load(dir, &f, &mut problems) {
                    if file.doc.root.is_compound() {
                        quests.push(Quest { id: qid, file });
                    }
                }
            }
            chapters.push(Chapter {
                id,
                dir: rel_dir,
                file,
                quests,
            });
        }
        let crlf = data
            .iter()
            .chain(chapters.iter().flat_map(|c| c.quests.iter().map(|q| &q.file)))
            .next()
            .is_some_and(|f| f.doc.write().contains("\r\n"));
        Old {
            base: base.to_string(),
            data,
            index,
            chapters,
            problems,
            crlf,
        }
    }

    fn files(&self) -> impl Iterator<Item = &File> {
        self.data
            .iter()
            .chain(self.index.iter())
            .chain(self.chapters.iter().flat_map(|c| {
                c.file
                    .iter()
                    .chain(c.quests.iter().map(|q| &q.file))
            }))
    }

    // ------------------------------------------------------------------ модель

    pub fn model(&self) -> Node {
        let data = self.data.as_ref().map(|d| &d.doc.root);
        let chapters: Vec<Node> = self
            .chapters
            .iter()
            .enumerate()
            .map(|(i, c)| chapter_model(c, i))
            .collect();
        let mut revs = Node::compound();
        for f in self.files() {
            revs.set(&f.rel, Node::str(&f.rev));
        }
        let problems: Vec<Node> = self
            .problems
            .iter()
            .map(|(f, e)| obj().s("file", f).s("error", e).done())
            .collect();
        let limits: Vec<String> = LIMITS.iter().map(|s| s.to_string()).collect();
        obj()
            .s("format", book::Format::Legacy112.id())
            .null("readOnly")
            .n(
                "version",
                data.and_then(|d| d.i64_at("version")).unwrap_or(0) as f64,
            )
            .s("langMode", "inline")
            .s("lang", "en_us")
            .strs("languages", &[])
            .s("itemStyle", "plain")
            .s(
                "title",
                data.and_then(|d| d.str_at("title")).unwrap_or_default(),
            )
            .s(
                "defaultShape",
                data.and_then(|d| d.str_at("default_quest_shape"))
                    .filter(|s| !s.is_empty())
                    .unwrap_or("circle"),
            )
            .v("groups", Node::list(vec![]))
            .v("chapters", Node::list(chapters))
            .v("tables", Node::list(vec![]))
            .v("revs", revs)
            .v("problems", Node::list(problems))
            .strs("limits", &limits)
            .done()
    }

    // ------------------------------------------------------------------ запись

    pub fn apply(&mut self, model: &Node) -> Result<Plan, String> {
        if let Some(revs) = model.get("revs") {
            for f in self.files() {
                if let Some(r) = revs.str_at(&f.rel) {
                    if r != f.rev {
                        return Err(format!("Файл {} изменился после открытия Студии (его мог сохранить FTB Quests в игре). Обновите книгу — несохранённые правки придётся повторить.", f.rel));
                    }
                }
            }
        }
        let mut changes = Vec::new();
        let mut writes: Vec<(String, Option<String>)> = Vec::new();
        let mut ids = BTreeMap::new();
        if model.get("chapters").is_none() {
            return Ok(Plan {
                writes,
                changes,
                ids,
            });
        }
        let mut taken: HashSet<String> = HashSet::new();
        for c in &self.chapters {
            taken.insert(c.id.clone());
            for q in &c.quests {
                taken.insert(q.id.clone());
                collect_uids(&q.file.doc.root, &mut taken);
            }
        }
        if let Some(f) = &self.index {
            taken.extend(index_ids(&f.doc.root));
        }
        let old_order: Vec<String> = self.chapters.iter().map(|c| c.id.clone()).collect();
        let crlf = self.crlf;
        let base = self.base.clone();
        let d = Dialect::Snbt112;
        // все квесты — в общий пул: квест может перейти в другую главу
        let mut pool: HashMap<String, (Quest, String)> = HashMap::new();
        let mut old_chapters = std::mem::take(&mut self.chapters);
        for c in old_chapters.iter_mut() {
            for q in std::mem::take(&mut c.quests) {
                pool.insert(q.id.clone(), (q, c.dir.clone()));
            }
        }
        let mut result: Vec<Chapter> = Vec::new();
        let mut moved: Vec<String> = Vec::new();
        {
            let mut cx = Cx {
                taken: &mut taken,
                ids: &mut ids,
                changes: &mut changes,
                d,
            };
            for mc in model.list_at("chapters") {
                let cid = cx.id(mc.str_at("id").unwrap_or_default())?;
                if result.iter().any(|c| c.id == cid) {
                    return Err("Одна и та же глава в книге дважды.".into());
                }
                let known = old_chapters.iter().position(|c| c.id == cid);
                let mut ch = match known {
                    Some(i) => old_chapters.remove(i),
                    None => {
                        cx.changes.push(format!(
                            "Новая глава «{}»",
                            mc.str_at("title").unwrap_or("без названия")
                        ));
                        Chapter {
                            dir: format!("{base}/chapters/{}", code(&cid)),
                            id: cid.clone(),
                            file: None,
                            quests: Vec::new(),
                        }
                    }
                };
                let fresh = ch.file.is_none();
                // глава из списка без папки: файл появится, только если автор что-то в ней задал
                let blank = mc.str_at("title").unwrap_or("").is_empty()
                    && mc.list_at("subtitle").is_empty()
                    && mc.get("icon").is_none_or(|i| json::is_null(Some(i)));
                if !(fresh && known.is_some() && blank) {
                    let file = ch.file.get_or_insert_with(|| {
                        File::create(format!("{}/chapter.snbt", ch.dir), d, crlf)
                    });
                    apply_chapter(&mut file.doc.root, mc, &mut cx, fresh);
                }
                for m in mc.list_at("quests") {
                    let qid = cx.id(m.str_at("id").unwrap_or_default())?;
                    let rel = format!("{}/{}.snbt", ch.dir, code(&qid));
                    let mut q = match pool.remove(&qid) {
                        Some((mut q, from)) => {
                            if from != ch.dir {
                                // файл переезжает в папку другой главы: старый — удалить, новый — записать целиком
                                writes.push((q.file.rel.clone(), None));
                                q.file.rel = rel.clone();
                                moved.push(rel.clone());
                                cx.changes.push(format!(
                                    "Квест «{}» перенесён в другую главу",
                                    m.str_at("title").unwrap_or(&code(&qid))
                                ));
                            }
                            q
                        }
                        None if ch.quests.iter().any(|q| q.id == qid) => {
                            return Err("Один и тот же квест в книге дважды.".into());
                        }
                        None => {
                            cx.changes.push(format!(
                                "Новый квест «{}»",
                                m.str_at("title").unwrap_or("без названия")
                            ));
                            Quest {
                                id: qid.clone(),
                                file: File::create(rel.clone(), d, crlf),
                            }
                        }
                    };
                    let fresh = q.file.new;
                    apply_quest(&mut q.file.doc.root, m, &mut cx, fresh, &qid)?;
                    ch.quests.push(q);
                }
                result.push(ch);
            }
        }
        // удалённые квесты и главы
        let removed_quests = pool.len();
        for (_, (q, _)) in pool {
            writes.push((q.file.rel, None));
        }
        if removed_quests > 0 {
            changes.push(format!("Квестов удалено: {removed_quests}"));
        }
        for c in old_chapters {
            changes.push(format!("Глава удалена ({})", code(&c.id)));
            if let Some(f) = c.file {
                if !f.new {
                    writes.push((f.rel, None));
                }
            }
        }
        // порядок глав: chapters/index.snbt
        let order: Vec<String> = result.iter().map(|c| c.id.clone()).collect();
        let set_changed = {
            let a: HashSet<&String> = order.iter().collect();
            let b: HashSet<&String> = old_order.iter().collect();
            a != b
        };
        let index_now = self.index.as_ref().map(|f| index_ids(&f.doc.root));
        if index_now.as_ref() != Some(&order) && (self.index.is_some() || set_changed) {
            let f = self.index.get_or_insert_with(|| {
                File::create(format!("{base}/chapters/index.snbt"), d, crlf)
            });
            f.doc.root.set(
                "index",
                Node::list(order.iter().map(|id| Node::str(&code(id))).collect()),
            );
            if index_now.is_some() && !set_changed {
                changes.push("Порядок глав".into());
            }
        }
        self.chapters = result;
        // план записи
        for f in self.files() {
            if f.new || f.doc.changed() || moved.contains(&f.rel) {
                writes.push((f.rel.clone(), Some(f.doc.write())));
            }
        }
        if writes.is_empty() {
            changes.clear();
        }
        Ok(Plan {
            writes,
            changes,
            ids,
        })
    }
}

fn collect_uids(n: &Node, out: &mut HashSet<String>) {
    match &n.val {
        Val::Compound { entries, .. } => {
            for e in entries {
                if e.key == "uid" {
                    if let Some(id) = id_of(Some(&e.node)) {
                        out.insert(id);
                    }
                } else {
                    collect_uids(&e.node, out);
                }
            }
        }
        Val::List { items, .. } => items.iter().for_each(|i| collect_uids(&i.node, out)),
        _ => {}
    }
}

// ---------------------------------------------------------------------------------------------
// Модель
// ---------------------------------------------------------------------------------------------

fn chapter_model(c: &Chapter, i: usize) -> Node {
    let empty = Node::compound();
    let r = c.file.as_ref().map(|f| &f.doc.root).unwrap_or(&empty);
    let name = code(&c.id);
    obj()
        .s("id", &c.id)
        .s("file", &c.dir)
        .s("filename", &name)
        .s("title", r.str_at("title").unwrap_or_default())
        .null("shown")
        .strs("subtitle", &r.strings_at("description").unwrap_or_default())
        .s("group", "")
        .v("icon", item_of(r.get("icon")).unwrap_or_else(json::null))
        .n("order", i as f64)
        .s("defaultShape", r.str_at("default_quest_shape").unwrap_or(""))
        .n("images", r.list_at("images").len() as f64)
        .v("links", Node::list(vec![]))
        .v(
            "quests",
            Node::list(
                c.quests
                    .iter()
                    .map(|q| quest_model(&q.id, &q.file.doc.root))
                    .collect(),
            ),
        )
        .done()
}

/// Поля квеста 1.12, которые знает Студия (остальные — «ещё N настроек»).
const KNOWN_QUEST: &[&str] = &[
    "x",
    "y",
    "size",
    "shape",
    "title",
    "description",
    "text",
    "dependencies",
    "icon",
    "optional",
    "hide_dependency_lines",
    "tasks",
    "rewards",
];

fn quest_model(id: &str, q: &Node) -> Node {
    let tasks: Vec<Node> = q
        .list_at("tasks")
        .iter()
        .filter_map(|t| task_model(t))
        .collect();
    let rewards: Vec<Node> = q
        .list_at("rewards")
        .iter()
        .filter_map(|r| reward_model(r))
        .collect();
    let deps: Vec<String> = q
        .list_at("dependencies")
        .iter()
        .filter_map(|d| id_of(Some(d)))
        .collect();
    let extra = q
        .entries()
        .iter()
        .filter(|e| !KNOWN_QUEST.contains(&e.key.as_str()))
        .count();
    obj()
        .s("id", id)
        .n("x", q.f64_at("x").unwrap_or(0.0))
        .n("y", q.f64_at("y").unwrap_or(0.0))
        .n("size", q.f64_at("size").unwrap_or(1.0))
        .s("shape", q.str_at("shape").filter(|s| *s != "default").unwrap_or(""))
        .s("title", q.str_at("title").unwrap_or(""))
        .null("shown")
        .s("subtitle", q.str_at("description").unwrap_or(""))
        .strs("description", &q.strings_at("text").unwrap_or_default())
        .strs("deps", &deps)
        .v("icon", item_of(q.get("icon")).unwrap_or_else(json::null))
        .b("optional", q.bool_at("optional").unwrap_or(false))
        .b("hideLines", q.bool_at("hide_dependency_lines").unwrap_or(false))
        .v("tasks", Node::list(tasks))
        .v("rewards", Node::list(rewards))
        .n("extra", extra as f64)
        .done()
}

fn task_model(t: &Node) -> Option<Node> {
    let id = id_of(t.get("uid")).or_else(|| id_of(t.get("id")))?;
    let ty = short_type(t.str_at("type").unwrap_or("item"));
    let items = t.list_at("items");
    let item = items
        .first()
        .and_then(|e| elem_item(e))
        .or_else(|| item_of(t.get("item")));
    let count = match ty.as_str() {
        "item" => t.i64_at("count").unwrap_or(1),
        "kill" | "xp" => t.i64_at("value").unwrap_or(1),
        _ => 1,
    };
    let target = match ty.as_str() {
        "kill" => t.str_at("entity").unwrap_or("").to_string(),
        "advancement" => t.str_at("advancement").unwrap_or("").to_string(),
        "dimension" => dim_name(t.i64_at("dim").unwrap_or(0)),
        _ => String::new(),
    };
    let mut o = obj()
        .s("id", &id)
        .s("type", &ty)
        .b("known", TASKS.contains(&ty.as_str()))
        .v("item", item.unwrap_or_else(json::null))
        .n("count", count as f64)
        .s("target", &target)
        .s("criterion", t.str_at("criterion").unwrap_or(""))
        .b("consume", t.bool_at("consume_items").unwrap_or(false))
        .s("title", t.str_at("title").unwrap_or(""));
    if items.len() > 1 {
        o = o.n("more", (items.len() - 1) as f64);
    }
    Some(o.done())
}

fn reward_model(r: &Node) -> Option<Node> {
    let id = id_of(r.get("uid")).or_else(|| id_of(r.get("id")))?;
    let ty = short_type(r.str_at("type").unwrap_or("item"));
    let count = match ty.as_str() {
        "xp" => r.i64_at("xp").unwrap_or(0),
        "xp_levels" => r.i64_at("xp_levels").unwrap_or(0),
        _ => r.i64_at("count").unwrap_or(1),
    };
    let known = REWARDS.contains(&ty.as_str());
    let mut o = obj()
        .s("id", &id)
        .s("type", &ty)
        .b("known", known)
        .v("item", item_of(r.get("item")).unwrap_or_else(json::null))
        .n("count", count as f64)
        .s("command", r.str_at("command").unwrap_or(""))
        .s("table", "")
        .s("title", r.str_at("title").unwrap_or(""));
    if matches!(ty.as_str(), "random" | "loot" | "choice" | "all_table") {
        o = o.s("note", "таблица наград 1.12 — правится в игре, Студия сохранит как есть");
    }
    Some(o.done())
}

// ---------------------------------------------------------------------------------------------
// Правка
// ---------------------------------------------------------------------------------------------

struct Cx<'a> {
    taken: &'a mut HashSet<String>,
    ids: &'a mut BTreeMap<String, String>,
    changes: &'a mut Vec<String>,
    d: Dialect,
}

impl Cx<'_> {
    fn id(&mut self, raw: &str) -> Result<String, String> {
        if raw.starts_with("new:") && raw.len() <= 40 {
            if let Some(id) = self.ids.get(raw) {
                return Ok(id.clone());
            }
            let id = fresh_id(self.taken);
            self.ids.insert(raw.to_string(), id.clone());
            return Ok(id);
        }
        id_str(raw).ok_or_else(|| {
            format!(
                "id «{}» не подходит для книги 1.12 (там id — 8 знаков hex).",
                raw.chars().take(20).collect::<String>()
            )
        })
    }
}

/// Новый id 1.12: 32 бита, не ноль, не занят.
fn fresh_id(taken: &mut HashSet<String>) -> String {
    let mut scratch = HashSet::new();
    loop {
        let big = book::new_id(&mut scratch);
        let v = u64::from_str_radix(&big, 16).unwrap_or(0) as u32;
        if v <= 1 {
            continue;
        }
        let id = format!("{:016X}", v as u64);
        if taken.insert(id.clone()) {
            return id;
        }
    }
}

fn apply_chapter(r: &mut Node, m: &Node, cx: &mut Cx, fresh: bool) {
    let title = clean_line(m.str_at("title").unwrap_or(""), 200);
    field(r, "title", Node::str(&title), Node::str(""));
    if m.get("icon").is_some() {
        put_stack(r, "icon", m.get("icon"));
    }
    let sub: Vec<String> = m
        .list_at("subtitle")
        .iter()
        .filter_map(|l| l.as_str())
        .map(|l| clean_line(l, 300))
        .filter(|l| !l.is_empty())
        .take(20)
        .collect();
    if r.strings_at("description").unwrap_or_default() != sub {
        put(
            r,
            "description",
            (!sub.is_empty()).then(|| Node::list(sub.iter().map(|l| Node::str(l)).collect())),
        );
    }
    if fresh {
        // как пишет FTB 1.12 новую главу
        r.set("always_invisible", Node::bool(false));
        r.set("group", Node::int(0));
    }
    let _ = cx.d;
    if let Some(s) = m.str_at("defaultShape").filter(|s| valid_shape(s)) {
        if r.get("default_quest_shape").is_some() || fresh {
            r.set("default_quest_shape", Node::str(s));
        }
    }
    if fresh {
        order_keys(r, CHAPTER_ORDER);
    }
}

fn apply_quest(q: &mut Node, m: &Node, cx: &mut Cx, fresh: bool, id: &str) -> Result<(), String> {
    let before = (!fresh).then(|| q.clone());
    let d = cx.d;
    let x = m.f64_at("x").unwrap_or(0.0);
    let y = m.f64_at("y").unwrap_or(0.0);
    if !(x.is_finite() && y.is_finite() && x.abs() < 1e6 && y.abs() < 1e6) {
        return Err("Квест улетел за край холста.".into());
    }
    let title = clean_line(m.str_at("title").unwrap_or(""), 300);
    // порядок ключей нового квеста — как у FTB 1.12: title, icon, x, y, …
    field(q, "title", Node::str(&title), Node::str(""));
    if m.get("icon").is_some() {
        put_stack(q, "icon", m.get("icon"));
    }
    q.set("x", Node::double(x, d));
    q.set("y", Node::double(y, d));
    let shape = m.str_at("shape").unwrap_or("");
    if valid_shape(shape) {
        field(q, "shape", Node::str(shape), Node::str(""));
    }
    let subtitle = clean_line(m.str_at("subtitle").unwrap_or(""), 300);
    field(q, "description", Node::str(&subtitle), Node::str(""));
    let text: Vec<String> = m
        .list_at("description")
        .iter()
        .filter_map(|l| l.as_str())
        .map(|l| clean_line(l, 4000))
        .take(200)
        .collect();
    let text = trim_tail(text);
    if q.strings_at("text").unwrap_or_default() != text {
        put(
            q,
            "text",
            (!text.is_empty()).then(|| Node::list(text.iter().map(|l| Node::str(l)).collect())),
        );
    }
    field(
        q,
        "hide_dependency_lines",
        Node::bool(m.bool_at("hideLines").unwrap_or(false)),
        Node::bool(false),
    );
    let mut deps = Vec::new();
    for dm in m.list_at("deps") {
        if let Some(raw) = dm.as_str() {
            let did = cx.id(raw)?;
            if did != id && !deps.contains(&did) {
                deps.push(did);
            }
        }
    }
    let cur: Vec<String> = q
        .list_at("dependencies")
        .iter()
        .filter_map(|x| id_of(Some(x)))
        .collect();
    if cur != deps {
        put(
            q,
            "dependencies",
            (!deps.is_empty()).then(|| Node::list(deps.iter().map(|x| Node::str(&code(x))).collect())),
        );
    }
    let size = m.f64_at("size").unwrap_or(1.0).clamp(0.25, 8.0);
    field(q, "size", Node::double(size, d), Node::double(1.0, d));
    field(
        q,
        "optional",
        Node::bool(m.bool_at("optional").unwrap_or(false)),
        Node::bool(false),
    );
    sync(q, "tasks", &m.list_at("tasks"), cx, apply_task)?;
    sync(q, "rewards", &m.list_at("rewards"), cx, apply_reward)?;
    if fresh {
        order_keys(q, QUEST_ORDER);
    }
    if let Some(b) = before {
        if !b.same(q) {
            cx.changes.push(format!(
                "Квест «{}» изменён",
                if title.is_empty() { code(id) } else { title }
            ));
        }
    }
    Ok(())
}

/// Пустые строки в конце описания (последний перенос в поле) не пишем.
fn trim_tail(mut v: Vec<String>) -> Vec<String> {
    while v.last().is_some_and(|l| l.trim().is_empty()) {
        v.pop();
    }
    v
}

/// Порядок ключей, как их пишет FTB 1.12 (`writeData`), — для новых записей.
const QUEST_ORDER: &[&str] = &[
    "title", "icon", "x", "y", "shape", "description", "text", "guide_page", "custom_click", "dependencies",
    "hide", "hide_dependency_lines", "size", "optional", "tasks", "rewards",
];
const CHAPTER_ORDER: &[&str] = &["title", "icon", "description", "always_invisible", "group", "default_quest_shape"];
const RECORD_ORDER: &[&str] = &[
    "uid", "type", "title", "icon", "items", "item", "count", "entity", "value", "advancement", "criterion", "dim",
    "xp", "xp_levels", "command",
];

/// Ключи новой записи — по порядку FTB 1.12 (незнакомые — в конце, как были).
fn order_keys(n: &mut Node, order: &[&str]) {
    if let Val::Compound { entries, .. } = &mut n.val {
        entries.sort_by_key(|e| order.iter().position(|k| *k == e.key).unwrap_or(order.len()));
    }
}

type Apply = fn(&mut Node, &Node, &mut Cx, bool) -> Result<(), String>;

/// Задачи/награды по `uid`: существующие — на месте, новые — в конец, порядок — как в модели.
fn sync(q: &mut Node, key: &str, model: &[&Node], cx: &mut Cx, apply: Apply) -> Result<(), String> {
    if model.is_empty() && q.get(key).is_none() {
        return Ok(());
    }
    let mut want = Vec::new();
    for m in model {
        want.push(cx.id(m.str_at("id").unwrap_or_default())?);
    }
    if q.get(key).is_none_or(|v| !matches!(v.val, Val::List { .. })) {
        q.set(key, Node::list(vec![]));
    }
    let list = q.get_mut(key).unwrap();
    let keep: HashSet<&String> = want.iter().collect();
    let uid = |n: &Node| id_of(n.get("uid")).or_else(|| id_of(n.get("id")));
    let removed = list.retain(|n| uid(n).is_some_and(|i| keep.contains(&i)));
    if removed > 0 {
        cx.changes.push(format!(
            "{}: удалено {removed}",
            if key == "tasks" { "Задачи" } else { "Награды" }
        ));
    }
    for (m, id) in model.iter().zip(&want) {
        let pos = list.items().iter().position(|n| uid(n).as_deref() == Some(id.as_str()));
        match pos {
            Some(i) => {
                let node = &mut list.items_mut()[i];
                apply(node, m, cx, false)?;
            }
            None => {
                let mut node = Node::compound();
                node.set("uid", Node::str(&code(id)));
                apply(&mut node, m, cx, true)?;
                order_keys(&mut node, RECORD_ORDER);
                list.push(node);
            }
        }
    }
    let order: Vec<usize> = want
        .iter()
        .filter_map(|id| list.items().iter().position(|n| uid(n).as_deref() == Some(id.as_str())))
        .collect();
    list.reorder(&order);
    if list.items().is_empty() {
        q.remove(key);
    }
    Ok(())
}

fn apply_task(t: &mut Node, m: &Node, cx: &mut Cx, fresh: bool) -> Result<(), String> {
    let ty = m.str_at("type").unwrap_or("item");
    let cur = short_type(t.str_at("type").unwrap_or("item"));
    if !fresh && m.bool_at("known") == Some(false) && cur == ty {
        return Ok(()); // задача, которую Студия не правит, — как была
    }
    if !TASKS.contains(&ty) {
        if fresh || cur != ty {
            return Err(format!("В книге 1.12 нет задачи «{ty}»."));
        }
        return Ok(());
    }
    if fresh {
        t.set("type", Node::str(ty));
    } else if cur != ty {
        t.retain_keys(&["uid", "title", "icon"]);
        t.set("type", Node::str(ty));
    }
    let title = clean_line(m.str_at("title").unwrap_or(""), 300);
    field(t, "title", Node::str(&title), Node::str(""));
    let d = cx.d;
    let count = m.i64_at("count").unwrap_or(1).max(1);
    let target = m.str_at("target").unwrap_or("").trim();
    match ty {
        "item" => {
            put_task_item(t, m.get("item"));
            field(t, "count", Node::long(count, d), Node::long(1, d));
        }
        "kill" => {
            put(t, "entity", (!target.is_empty()).then(|| Node::str(target)));
            t.set("value", Node::long(count, d));
        }
        "advancement" => {
            put(t, "advancement", (!target.is_empty()).then(|| Node::str(target)));
            t.set_default("criterion", Node::str(""));
            if let Some(c) = m.str_at("criterion") {
                t.set("criterion", Node::str(c));
            }
        }
        "dimension" => {
            let v = dim_num(target).ok_or_else(|| {
                format!("Измерение «{target}»: в 1.12 это номер (0, -1, 1) или minecraft:the_nether / the_end / overworld.")
            })?;
            t.set("dim", Node::int(v));
        }
        "xp" => {
            t.set("value", Node::long(count, d));
        }
        _ => {}
    }
    Ok(())
}

fn apply_reward(r: &mut Node, m: &Node, cx: &mut Cx, fresh: bool) -> Result<(), String> {
    let ty = m.str_at("type").unwrap_or("item");
    let cur = short_type(r.str_at("type").unwrap_or("item"));
    if !REWARDS.contains(&ty) {
        if fresh || cur != ty {
            return Err(if matches!(ty, "random" | "loot" | "choice" | "all_table") {
                "Таблицы наград в книге 1.12 ставятся в игре.".into()
            } else {
                format!("В книге 1.12 нет награды «{ty}».")
            });
        }
        return Ok(());
    }
    if fresh {
        r.set("type", Node::str(ty));
    } else if cur != ty {
        r.retain_keys(&["uid", "title", "icon", "team_reward", "auto"]);
        r.set("type", Node::str(ty));
    }
    let title = clean_line(m.str_at("title").unwrap_or(""), 300);
    field(r, "title", Node::str(&title), Node::str(""));
    let count = m.i64_at("count").unwrap_or(1).max(0);
    match ty {
        "item" => {
            put_stack(r, "item", m.get("item"));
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
        _ => {}
    }
    let _ = cx.d;
    Ok(())
}

fn model_item_id(item: Option<&Node>) -> Option<String> {
    let item = item.filter(|i| !json::is_null(Some(i)))?;
    item.str_at("id")
        .filter(|s| valid_item(s) && !s.starts_with('#'))
        .map(str::to_string)
}

/// Иконка или предмет награды: тот же предмет — запись не трогаем (мета и NBT остаются).
fn put_stack(n: &mut Node, key: &str, item: Option<&Node>) -> bool {
    if item.is_none_or(|i| json::is_null(Some(i))) {
        return n.remove(key).is_some();
    }
    let Some(id) = model_item_id(item) else {
        return false;
    };
    if n.get(key).and_then(stack_id).as_deref() == Some(id.as_str()) {
        return false;
    }
    n.set(key, Node::str(&id))
}

/// Предмет задачи: первый элемент `items` (остальные — как были).
fn put_task_item(t: &mut Node, item: Option<&Node>) -> bool {
    let Some(id) = model_item_id(item) else {
        return false;
    };
    if t.get("items").is_none() && t.get("item").is_some() {
        // совсем старая запись: один предмет в `item`
        if t.get("item").and_then(stack_id).as_deref() == Some(id.as_str()) {
            return false;
        }
        return t.set("item", Node::str(&id));
    }
    let first = t.list_at("items").first().and_then(|e| elem_item(e));
    if first.as_ref().and_then(|i| i.str_at("id")) == Some(id.as_str()) {
        return false;
    }
    let mut e = Node::compound();
    e.set("item", Node::str(&id));
    match t.get_mut("items") {
        Some(list) if !list.items().is_empty() => {
            // узел без исходного текста — список и задача перепишутся, остальные элементы — байт-в-байт
            *list.items_mut().remove(0) = e;
            true
        }
        _ => t.set("items", Node::list(vec![e])),
    }
}
