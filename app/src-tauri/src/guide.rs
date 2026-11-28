//! «Путеводитель по сборке» (docs/features/guide.md, за флагом интерфейса): ядро читает книгу квестов сборки
//! и прогресс игрока из последнего мира — локально, без отправки файлов — и кладёт готовый путеводитель
//! в `.vorda/guide.json` для VORDA Nexus.
//! - Квесты: FTB Quests (`config/ftbquests/quests/**.snbt`, заголовки из `lang/ru_ru|en_us.snbt`),
//!   BetterQuesting (`config/betterquesting/DefaultQuests.json`). Heracles — пока нет.
//! - Прогресс: `saves/<мир>/advancements/<uuid>.json` (выполненные), `stats/<uuid>.json`
//!   (`minecraft:crafted`, `minecraft:picked_up`), FTB Quests — `saves/<мир>/ftbquests/*.snbt` (`completed`).
use crate::util::{self, Res};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

const CHAPTERS_MAX: usize = 80;
const QUESTS_MAX: usize = 1000;
const TASKS_MAX: usize = 12;
const DEPS_MAX: usize = 12;
const FILE_LIMIT: u64 = 4 * 1024 * 1024;
const FILES_MAX: usize = 400;
const GUIDE_LIMIT: usize = 600 * 1024;

// ---------------------------------------------------------------------------------------------
// SNBT (текстовый NBT, как пишет FTB Quests) → JSON
// ---------------------------------------------------------------------------------------------

struct Snbt<'a> {
    s: &'a [u8],
    i: usize,
    depth: usize,
}

/// Разбор SNBT: составные `{k: v}`, списки `[…]` и `[I; …]`, строки "…"/'…', числа с суффиксами (1L, 1.0d, 1b),
/// true/false, голые слова. Разделители — запятые или переводы строк. Глубина — не больше 64.
pub fn parse_snbt(text: &str) -> Option<Value> {
    let mut p = Snbt { s: text.as_bytes(), i: 0, depth: 0 };
    let v = p.value()?;
    p.ws();
    Some(v)
}

impl Snbt<'_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && (self.s[self.i].is_ascii_whitespace() || self.s[self.i] == b',') {
            self.i += 1;
        }
    }
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }
    fn value(&mut self) -> Option<Value> {
        self.ws();
        match self.peek()? {
            b'{' => self.compound(),
            b'[' => self.list(),
            b'"' | b'\'' => self.quoted().map(Value::String),
            _ => Some(scalar(&self.bare(false)?)),
        }
    }
    fn enter(&mut self) -> Option<()> {
        self.depth += 1;
        (self.depth <= 64).then_some(())
    }
    fn compound(&mut self) -> Option<Value> {
        self.enter()?;
        self.i += 1;
        let mut map = Map::new();
        loop {
            self.ws();
            if self.peek()? == b'}' {
                self.i += 1;
                break;
            }
            let key = if matches!(self.peek()?, b'"' | b'\'') { self.quoted()? } else { self.bare(true)? };
            self.ws();
            if self.peek()? != b':' {
                return None;
            }
            self.i += 1;
            let v = self.value()?;
            map.insert(key, v);
        }
        self.depth -= 1;
        Some(Value::Object(map))
    }
    fn list(&mut self) -> Option<Value> {
        self.enter()?;
        self.i += 1;
        // Типизированный массив: [I; 1, 2], [L; …], [B; …].
        if self.s.get(self.i + 1) == Some(&b';') && matches!(self.peek(), Some(b'I' | b'L' | b'B')) {
            self.i += 2;
        }
        let mut out = Vec::new();
        loop {
            self.ws();
            if self.peek()? == b']' {
                self.i += 1;
                break;
            }
            out.push(self.value()?);
        }
        self.depth -= 1;
        Some(Value::Array(out))
    }
    fn quoted(&mut self) -> Option<String> {
        let q = self.peek()?;
        self.i += 1;
        let mut out = Vec::new();
        while let Some(c) = self.peek() {
            self.i += 1;
            match c {
                b'\\' => {
                    out.push(self.peek()?);
                    self.i += 1;
                }
                c if c == q => return String::from_utf8(out).ok(),
                c => out.push(c),
            }
        }
        None
    }
    /// Голое слово. В ключе двоеточие — конец ключа; в значении — часть слова (minecraft:stone).
    fn bare(&mut self, key: bool) -> Option<String> {
        let start = self.i;
        while let Some(c) = self.peek() {
            if c.is_ascii_whitespace() || matches!(c, b',' | b'}' | b']' | b'{' | b'[') || (key && c == b':') {
                break;
            }
            self.i += 1;
        }
        (self.i > start).then(|| String::from_utf8_lossy(&self.s[start..self.i]).into_owned())
    }
}

/// Голое слово SNBT: число с суффиксом, логическое или строка.
fn scalar(word: &str) -> Value {
    match word {
        "true" => return json!(true),
        "false" => return json!(false),
        _ => {}
    }
    let digits = word.trim_end_matches(['b', 'B', 's', 'S', 'l', 'L', 'f', 'F', 'd', 'D']);
    if let Ok(n) = digits.parse::<i64>() {
        return json!(n);
    }
    if let Ok(f) = digits.parse::<f64>() {
        if f.is_finite() && digits.contains('.') {
            return json!(f);
        }
    }
    json!(word)
}

// ---------------------------------------------------------------------------------------------
// Книга квестов сборки → структура для POST /api/guide
// ---------------------------------------------------------------------------------------------

fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn valid_key(id: &str) -> bool {
    id.split_once(':').is_some_and(|(ns, path)| {
        !ns.is_empty() && !path.is_empty() && id.len() <= 128 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-./:".contains(&b))
    })
}

/// Заголовок: без кодов форматирования (&a, §a), тегов и лишних пробелов, до 120 знаков.
fn clean_title(raw: &str) -> String {
    let mut out = String::new();
    let mut chars = raw.chars().peekable();
    let mut in_tag = false;
    while let Some(c) = chars.next() {
        match c {
            '&' | '§' if chars.peek().is_some_and(|n| n.is_ascii_alphanumeric()) => {
                chars.next();
            }
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    util::clean_text(&out.split_whitespace().collect::<Vec<_>>().join(" "), 120)
}

fn read_text(path: &Path) -> Option<String> {
    let bytes = util::read_limited(path, FILE_LIMIT).ok().flatten()?;
    String::from_utf8(util::strip_bom(&bytes).to_vec()).ok()
}

fn snbt_files(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 4 || out.len() >= FILES_MAX {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut list: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    list.sort();
    for path in list {
        if util::real_dir(&path) {
            snbt_files(&path, out, depth + 1);
        } else if path.extension().is_some_and(|e| e == "snbt") && out.len() < FILES_MAX {
            out.push(path);
        }
    }
}

fn ftb_task(task: &Value) -> Value {
    let kind = task["type"].as_str().unwrap_or_default().rsplit(':').next().unwrap_or_default();
    let (kind, id) = match kind {
        "item" => ("item", task["item"]["id"].as_str().or(task["item"].as_str())),
        "advancement" => ("advancement", task["advancement"].as_str()),
        "kill" => ("kill", task["entity"].as_str()),
        "checkmark" => ("checkmark", None),
        "dimension" => ("dimension", task["dimension"].as_str()),
        _ => ("other", None),
    };
    let mut t = json!({"kind": kind});
    if let Some(id) = id.filter(|i| valid_key(i)) {
        t["id"] = json!(id);
    }
    if let Some(n) = task["count"].as_i64().or(task["item"]["Count"].as_i64()).or(task["item"]["count"].as_i64()).filter(|n| *n > 1) {
        t["count"] = json!(n.min(1_000_000));
    }
    t
}

fn ftb_quest(q: &Value, lang: &Value) -> Option<Value> {
    let id = q["id"].as_str().filter(|i| valid_id(i))?;
    let title = lang[format!("quest.{id}.title")].as_str().or(q["title"].as_str()).map(clean_title).unwrap_or_default();
    let tasks: Vec<Value> = q["tasks"].as_array().into_iter().flatten().take(TASKS_MAX).map(ftb_task).collect();
    let deps: Vec<&str> = q["dependencies"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|d| valid_id(d)).take(DEPS_MAX).collect();
    let title = if title.is_empty() {
        // Без заголовка — по первой задаче («iron_ingot» → «iron ingot»).
        tasks.first().and_then(|t| t["id"].as_str()).and_then(|i| i.split(':').nth(1)).map(|p| p.replace('_', " ")).unwrap_or_default()
    } else {
        title
    };
    Some(json!({"id": id, "title": title, "deps": deps, "tasks": tasks}))
}

/// FTB Quests: `config/ftbquests/quests/chapters/*.snbt` (1.18+) или папки глав (1.16).
fn ftb_quests(dir: &Path) -> Option<Value> {
    let base = dir.join("config").join("ftbquests").join("quests");
    let chapters_dir = base.join("chapters");
    if !util::real_dir(&chapters_dir) {
        return None;
    }
    let lang = ["ru_ru", "en_us"].iter().find_map(|l| read_text(&base.join("lang").join(format!("{l}.snbt"))).and_then(|t| parse_snbt(&t))).unwrap_or_default();
    let mut files = Vec::new();
    snbt_files(&chapters_dir, &mut files, 0);
    let mut chapters: Vec<(i64, Value)> = Vec::new();
    let mut quests_total = 0;
    // Старый формат: папка главы = chapter.snbt + по файлу на квест.
    let mut folders: std::collections::BTreeMap<PathBuf, (Option<Value>, Vec<Value>)> = std::collections::BTreeMap::new();
    for file in &files {
        let Some(data) = read_text(file).and_then(|t| parse_snbt(&t)) else { continue };
        let parent = file.parent().unwrap_or(&chapters_dir).to_path_buf();
        if parent == chapters_dir {
            if data["quests"].is_array() {
                chapters.push((data["order_index"].as_i64().unwrap_or(i64::MAX), data));
            }
        } else if file.file_name().is_some_and(|n| n == "chapter.snbt") {
            folders.entry(parent).or_default().0 = Some(data);
        } else {
            folders.entry(parent).or_default().1.push(data);
        }
    }
    for (_, (chapter, quests)) in folders {
        if let Some(mut chapter) = chapter {
            chapter["quests"] = json!(quests);
            chapters.push((chapter["order_index"].as_i64().unwrap_or(i64::MAX), chapter));
        }
    }
    chapters.sort_by_key(|(order, _)| *order);
    let mut out = Vec::new();
    for (_, chapter) in chapters.into_iter().take(CHAPTERS_MAX) {
        let id = chapter["id"].as_str().filter(|i| valid_id(i)).map(str::to_string).unwrap_or_else(|| format!("c{}", out.len()));
        let title = lang[format!("chapter.{id}.title")].as_str().or(chapter["title"].as_str()).or(chapter["filename"].as_str()).map(clean_title).unwrap_or_default();
        let mut quests = Vec::new();
        for q in chapter["quests"].as_array().into_iter().flatten() {
            if quests_total >= QUESTS_MAX {
                break;
            }
            if let Some(q) = ftb_quest(q, &lang) {
                quests.push(q);
                quests_total += 1;
            }
        }
        out.push(json!({"id": id, "title": title, "quests": quests}));
    }
    (quests_total > 0).then(|| json!({"source": "ftbquests", "chapters": out}))
}

/// BetterQuesting хранит NBT как JSON с ключами «имя:тип»: ищем по имени до двоеточия.
fn bq<'a>(v: &'a Value, name: &str) -> &'a Value {
    v.as_object()
        .and_then(|o| o.iter().find(|(k, _)| k.as_str() == name || k.split(':').next() == Some(name)).map(|(_, v)| v))
        .unwrap_or(&Value::Null)
}

/// Список BetterQuesting: массив или объект «0:10», «1:10»…
fn bq_items(v: &Value) -> Vec<&Value> {
    match v {
        Value::Array(a) => a.iter().collect(),
        Value::Object(o) => o.values().collect(),
        _ => Vec::new(),
    }
}

fn bq_number(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_f64().map(|f| f as i64))
}

/// BetterQuesting (1.12): `config/betterquesting/DefaultQuests.json`.
fn bq_quests(dir: &Path) -> Option<Value> {
    let text = read_text(&dir.join("config").join("betterquesting").join("DefaultQuests.json"))?;
    let root: Value = serde_json::from_str(&text).ok()?;
    let mut quests: std::collections::BTreeMap<i64, Value> = std::collections::BTreeMap::new();
    for q in bq_items(bq(&root, "questDatabase")).into_iter().take(QUESTS_MAX) {
        let Some(id) = bq_number(bq(q, "questID")) else { continue };
        let name = bq(bq(bq(q, "properties"), "betterquesting"), "name").as_str().map(clean_title).unwrap_or_default();
        let deps: Vec<String> = bq_items(bq(q, "preRequisites")).into_iter().filter_map(bq_number).take(DEPS_MAX).map(|d| d.to_string()).collect();
        let tasks: Vec<Value> = bq_items(bq(q, "tasks"))
            .into_iter()
            .take(TASKS_MAX)
            .map(|t| {
                let kind = bq(t, "taskID").as_str().unwrap_or_default();
                match kind {
                    "bq_standard:retrieval" | "bq_standard:crafting" => {
                        let item = bq_items(bq(t, "requiredItems")).into_iter().next();
                        let mut task = json!({"kind": "item"});
                        if let Some(id) = item.and_then(|i| bq(i, "id").as_str()).filter(|i| valid_key(i)) {
                            task["id"] = json!(id);
                        }
                        if let Some(n) = item.and_then(|i| bq_number(bq(i, "Count"))).filter(|n| *n > 1) {
                            task["count"] = json!(n);
                        }
                        task
                    }
                    "bq_standard:checkbox" => json!({"kind": "checkmark"}),
                    "bq_standard:hunt" => match bq(t, "target").as_str().filter(|i| valid_key(i)) {
                        Some(id) => json!({"kind": "kill", "id": id}),
                        None => json!({"kind": "kill"}),
                    },
                    "bq_standard:advancement" => match bq(t, "advancement_id").as_str().filter(|i| valid_key(i)) {
                        Some(id) => json!({"kind": "advancement", "id": id}),
                        None => json!({"kind": "advancement"}),
                    },
                    _ => json!({"kind": "other"}),
                }
            })
            .collect();
        quests.insert(id, json!({"id": id.to_string(), "title": name, "deps": deps, "tasks": tasks}));
    }
    if quests.is_empty() {
        return None;
    }
    // Главы — линии квестов; квесты вне линий — в общую главу.
    let mut chapters = Vec::new();
    let mut placed = std::collections::BTreeSet::new();
    for (n, line) in bq_items(bq(&root, "questLines")).into_iter().take(CHAPTERS_MAX).enumerate() {
        let title = bq(bq(bq(line, "properties"), "betterquesting"), "name").as_str().map(clean_title).unwrap_or_default();
        let list: Vec<Value> = bq_items(bq(line, "quests")).into_iter().filter_map(|e| bq_number(bq(e, "id"))).filter_map(|id| quests.get(&id).cloned().inspect(|_| {
            placed.insert(id);
        })).collect();
        let id = bq_number(bq(line, "lineID")).map(|i| format!("line{i}")).unwrap_or_else(|| format!("line{n}"));
        chapters.push(json!({"id": id, "title": title, "quests": list}));
    }
    let rest: Vec<Value> = quests.iter().filter(|(id, _)| !placed.contains(*id)).map(|(_, q)| q.clone()).collect();
    if !rest.is_empty() && chapters.len() < CHAPTERS_MAX {
        chapters.push(json!({"id": "other", "title": "Прочее", "quests": rest}));
    }
    Some(json!({"source": "betterquesting", "chapters": chapters}))
}

/// Книга квестов сборки или `None` (тогда сайт строит путеводитель по цепочкам).
pub fn quests(dir: &Path) -> Option<Value> {
    ftb_quests(dir).or_else(|| bq_quests(dir))
}

// ---------------------------------------------------------------------------------------------
// Прогресс игрока из последнего мира
// ---------------------------------------------------------------------------------------------

/// Самый свежий файл в папке (в одиночной игре это файл самого игрока).
fn newest(dir: &Path, ext: &str) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == ext) && e.path().is_file())
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
        .map(|e| e.path())
}

/// `{advancements, quests, items, world}` из мира, в котором играли последним. Мир на сайт не уходит.
pub fn progress(dir: &Path) -> Value {
    let empty = json!({"advancements": [], "quests": [], "items": [], "world": null});
    let Some(world) = crate::library::worlds(dir).into_iter().next() else { return empty };
    let base = dir.join("saves").join(&world.folder);
    let mut advancements = Vec::new();
    let mut items = Vec::new();
    if let Some(file) = newest(&base.join("advancements"), "json") {
        if let Some(v) = read_text(&file).and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
            for (k, v) in v.as_object().into_iter().flatten() {
                if v["done"] == true && !k.contains(":recipes/") && valid_key(k) && advancements.len() < 2000 {
                    advancements.push(k.clone());
                }
            }
        }
        // Статистика того же игрока (тот же uuid).
        let stats = base.join("stats").join(file.file_name().unwrap_or_default());
        if let Some(v) = read_text(&stats).and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
            for group in ["minecraft:crafted", "minecraft:picked_up"] {
                for k in v["stats"][group].as_object().into_iter().flatten().map(|(k, _)| k) {
                    if valid_key(k) && !items.contains(k) && items.len() < 500 {
                        items.push(k.clone());
                    }
                }
            }
        }
    }
    let mut quests = Vec::new();
    let mut files = Vec::new();
    snbt_files(&base.join("ftbquests"), &mut files, 0);
    for file in files {
        if let Some(v) = read_text(&file).and_then(|t| parse_snbt(&t)) {
            for k in v["completed"].as_object().into_iter().flatten().map(|(k, _)| k) {
                if valid_id(k) && !quests.contains(k) && quests.len() < 2000 {
                    quests.push(k.clone());
                }
            }
        }
    }
    json!({"advancements": advancements, "quests": quests, "items": items, "world": world.name})
}

/// Путеводитель для мода: `.vorda/guide.json` = `{key, guide}`.
pub fn save(dir: &Path, key: &str, guide: &Value) -> Res<()> {
    if key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Неверный ключ путеводителя.".into());
    }
    if !guide.is_object() || guide.to_string().len() > GUIDE_LIMIT {
        return Err("Путеводитель слишком большой.".into());
    }
    let meta = dir.join(".vorda");
    std::fs::create_dir_all(&meta).map_err(|_| "Папка сборки недоступна.")?;
    util::write_json(&meta.join("guide.json"), &json!({"key": key.to_ascii_lowercase(), "guide": guide}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn snbt_reads_ftb_quests_shapes() {
        let v = parse_snbt("{\n\tid: \"0F1A\"\n\tcount: 4L\n\tdone: true\n\tx: -2.5d\n\tnums: [I; 1, 2]\n\tname: 'single'\n\titem: { id: \"minecraft:iron_ingot\", Count: 1b }\n\tbare: minecraft:stone\n}").unwrap();
        assert_eq!(v["id"], "0F1A");
        assert_eq!(v["count"], 4);
        assert_eq!(v["done"], true);
        assert_eq!(v["x"], -2.5);
        assert_eq!(v["nums"], json!([1, 2]));
        assert_eq!(v["item"]["id"], "minecraft:iron_ingot");
        assert_eq!(v["bare"], "minecraft:stone");
        assert!(parse_snbt(&"[".repeat(100)).is_none(), "глубина ограничена");
        assert!(parse_snbt("{a: ").is_none());
    }

    #[test]
    fn ftb_chapters_quests_titles_and_progress() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        let q = d.join("config/ftbquests/quests");
        write(&q.join("chapters/start.snbt"), r#"{ id: "AAA1", filename: "start", order_index: 0, quests: [
            { id: "Q1", tasks: [{ id: "T1", type: "item", item: { id: "minecraft:iron_ingot", Count: 1b }, count: 4L }] }
            { id: "Q2", title: "&aВторой §lшаг", dependencies: ["Q1"], tasks: [{ id: "T2", type: "advancement", advancement: "minecraft:story/smelt_iron" }, { id: "T3", type: "checkmark" }] }
        ] }"#);
        write(&q.join("lang/en_us.snbt"), r#"{ "chapter.AAA1.title": "Начало", "quest.Q1.title": "Первое железо" }"#);
        let out = quests(d).unwrap();
        assert_eq!(out["source"], "ftbquests");
        let ch = &out["chapters"][0];
        assert_eq!(ch["title"], "Начало");
        assert_eq!(ch["quests"][0]["title"], "Первое железо");
        assert_eq!(ch["quests"][0]["tasks"][0], json!({"kind": "item", "id": "minecraft:iron_ingot", "count": 4}));
        assert_eq!(ch["quests"][1]["title"], "Второй шаг");
        assert_eq!(ch["quests"][1]["deps"], json!(["Q1"]));
        assert_eq!(ch["quests"][1]["tasks"][1], json!({"kind": "checkmark"}));
        // Прогресс последнего мира.
        let world = d.join("saves/Мир");
        write(&world.join("level.dat"), "x");
        write(&world.join("advancements/u1.json"), r#"{"minecraft:story/smelt_iron":{"done":true},"minecraft:recipes/misc/x":{"done":true},"minecraft:story/mine_diamond":{"done":false},"DataVersion":3465}"#);
        write(&world.join("stats/u1.json"), r#"{"stats":{"minecraft:crafted":{"minecraft:iron_ingot":3},"minecraft:picked_up":{"botania:lexicon":1}}}"#);
        write(&world.join("ftbquests/team.snbt"), r#"{ completed: { Q1: 1700000000000L } }"#);
        let p = progress(d);
        assert_eq!(p["advancements"], json!(["minecraft:story/smelt_iron"]));
        assert_eq!(p["items"], json!(["minecraft:iron_ingot", "botania:lexicon"]));
        assert_eq!(p["quests"], json!(["Q1"]));
    }

    #[test]
    fn better_questing_lines_and_tasks() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        write(&d.join("config/betterquesting/DefaultQuests.json"), r#"{
          "questDatabase:9": {
            "0:10": {"questID:3": 0, "properties:10": {"betterquesting:10": {"name:8": "§6Дерево"}},
                     "tasks:9": {"0:10": {"taskID:8": "bq_standard:retrieval", "requiredItems:9": {"0:10": {"id:8": "minecraft:log", "Count:3": 8}}}}},
            "1:10": {"questID:3": 1, "preRequisites:11": [0], "properties:10": {"betterquesting:10": {"name:8": "Верстак"}},
                     "tasks:9": {"0:10": {"taskID:8": "bq_standard:checkbox"}}}
          },
          "questLines:9": {"0:10": {"lineID:3": 0, "properties:10": {"betterquesting:10": {"name:8": "Начало"}}, "quests:9": {"0:10": {"id:3": 0}}}}
        }"#);
        let out = quests(d).unwrap();
        assert_eq!(out["source"], "betterquesting");
        assert_eq!(out["chapters"][0]["title"], "Начало");
        assert_eq!(out["chapters"][0]["quests"][0]["title"], "Дерево");
        assert_eq!(out["chapters"][0]["quests"][0]["tasks"][0], json!({"kind": "item", "id": "minecraft:log", "count": 8}));
        // Квест вне линий — в «Прочее», с зависимостью.
        assert_eq!(out["chapters"][1]["quests"][0]["deps"], json!(["0"]));
    }

    #[test]
    fn save_checks_key_and_size() {
        let tmp = tempfile::tempdir().unwrap();
        let key = "a".repeat(64);
        save(tmp.path(), &key, &json!({"v": 1, "stages": []})).unwrap();
        let written: Value = serde_json::from_slice(&std::fs::read(tmp.path().join(".vorda/guide.json")).unwrap()).unwrap();
        assert_eq!(written["key"], key);
        assert!(save(tmp.path(), "zz", &json!({})).is_err());
        assert!(save(tmp.path(), &key, &json!([1])).is_err());
        assert!(save(tmp.path(), &key, &json!({"x": "a".repeat(700_000)})).is_err());
        // Без книги квестов — None (путеводитель по цепочкам).
        assert!(quests(tmp.path()).is_none());
        assert_eq!(progress(tmp.path())["world"], Value::Null);
    }
}
