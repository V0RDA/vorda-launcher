//! Студия → «Перевод» (07.12, docs/handoff/studio-translate.md): сборка на русском без правки JAR модов.
//!
//! 1. **Сводка** (`report`): сколько строк в каждом моде, квестах FTB и книгах Patchouli уже на русском и откуда —
//!    в самом моде, в ресурспаке автора, из словаря игры, из общего кэша VORDA, от VORDA AI, вручную.
//! 2. **Перевод** (`run`): сначала общий кэш сайта (бесплатно, `studio/translate/lookup`), потом VORDA AI пачками
//!    (`studio/translate`, лимит строк в сутки на аккаунт). Коды форматирования проверяются и здесь, и на сайте.
//! 3. **Редактор** (`rows`, `edit`): поиск, фильтры, правка, отметка «проверено». Хранится в
//!    `.vorda/studio-translate/work.json` по id строки с хешем английского текста — изменился текст мода, перевод
//!    считается устаревшим.
//! 4. **В сборку** (`apply`): снимок «Машины времени» → ресурспак-папка `resourcepacks/vorda_studio_ru` (lang и книги),
//!    квесты (`lang/ru_ru.snbt` или строки в главах), `options.txt` (пак включён, язык русский) → отчёт.
//!    **Откат** (`undo`) — точечный: убрать пак, вернуть файлы квестов и прежние строки options.txt. Снимок остаётся в
//!    «Машине времени» как запасной путь.
//! Лицензии: перевод собирается на ПК игрока для его игры. Тексты модов на сайте лежат по хешу английской строки и
//! отдаются только тому, у кого эта строка уже есть (`lookup` по хешам) — списка «все переводы мода» нет.
pub mod commands;
mod fmt;
mod sources;

use crate::account::Accounts;
use crate::packtools;
use crate::runtime::Layout;
use crate::util::{self, Cancel, Res};
use fmt::Kind;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sources::{Quests, RawLine, Source};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

pub use sources::{Scan, PACK_DIR};

/// Вид отката в `packtools::begin/undo` и имя папки состояния.
const KIND: &str = "studio-translate";
const WORK_LIMIT: u64 = 64 * 1024 * 1024;
/// Самая длинная строка, которую переводит сайт (`LANG_MAX_TEXT`).
const MAX_TEXT: usize = 6000;
/// Пачка для VORDA AI: столько строк и символов уходит одним запросом (сайт режет её на вызовы модели сам).
const BATCH_LINES: usize = 120;
const BATCH_CHARS: usize = 9000;
const LOOKUP_BATCH: usize = 900;
/// Запросов к сайту одновременно (на сайте у игрока до 4 мест).
const PARALLEL: usize = 3;
/// Оценка времени: секунд на одну пачку на сайте.
const BATCH_SECONDS: f64 = 28.0;

fn state_dir(dir: &Path) -> PathBuf {
    dir.join(".vorda").join(KIND)
}

// ---------------------------------------------------------------------------------------------
// Работа автора: переводы и отметки
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Item {
    /// хеш английского текста, к которому относится перевод
    pub h: String,
    pub ru: String,
    /// game | same | cache | ai | manual | mod (отметка «проверено» на переводе самого мода)
    pub o: String,
    #[serde(default)]
    pub ok: bool,
    /// когда строка менялась (мс) — для «Студии вдвоём» (`duo_changed_since`); ставит `update_work`
    #[serde(default)]
    pub t: u64,
}

impl Item {
    fn same(&self, other: &Item) -> bool {
        self.h == other.h && self.ru == other.ru && self.o == other.o && self.ok == other.ok
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Work {
    #[serde(default)]
    v: u32,
    #[serde(default)]
    items: BTreeMap<String, Item>,
    /// убранные строки: id → когда (мс), для «Студии вдвоём»; последние GONE_KEEP
    #[serde(default)]
    gone: BTreeMap<String, u64>,
}

/// Сколько отметок «строку убрали» хранить для `duo_changed_since`.
const GONE_KEEP: usize = 20_000;

/// Миллисекунды, строго растущие в пределах процесса: две правки в одну миллисекунду не сольются для `duo_changed_since`.
fn now_ms() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static LAST: AtomicU64 = AtomicU64::new(0);
    let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    let mut prev = LAST.load(Ordering::Relaxed);
    loop {
        let next = wall.max(prev + 1);
        match LAST.compare_exchange_weak(prev, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return next,
            Err(p) => prev = p,
        }
    }
}

fn read_work(dir: &Path) -> Work {
    util::read_json::<Work>(&state_dir(dir).join("work.json"), WORK_LIMIT).ok().flatten().unwrap_or_default()
}

fn write_work(dir: &Path, work: &Work) -> Res<()> {
    fs::create_dir_all(state_dir(dir)).map_err(|e| format!("Не удалось сохранить перевод ({e})."))?;
    util::atomic_write(&state_dir(dir).join("work.json"), &serde_json::to_vec(work).map_err(|e| e.to_string())?)
}

/// Работа одной сборки — под замком: перевод идёт в фоне, а автор правит строки в редакторе.
fn work_lock(dir: &Path) -> Arc<Mutex<()>> {
    static LOCKS: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = OnceLock::new();
    let mut map = LOCKS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    map.entry(dir.to_path_buf()).or_default().clone()
}

fn update_work<T>(dir: &Path, change: impl FnOnce(&mut Work) -> T) -> Res<T> {
    let lock = work_lock(dir);
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    let mut work = read_work(dir);
    let before = work.items.clone();
    let out = change(&mut work);
    stamp(&before, &mut work, now_ms());
    work.v = 1;
    write_work(dir, &work)?;
    Ok(out)
}

/// Время правки у изменённых строк и отметка «убрана» у исчезнувших — в одном месте, а не у каждого, кто пишет.
fn stamp(before: &BTreeMap<String, Item>, work: &mut Work, now: u64) {
    for (id, item) in work.items.iter_mut() {
        match before.get(id) {
            Some(old) if old.same(item) => item.t = old.t,
            _ => item.t = now,
        }
    }
    for id in before.keys().filter(|id| !work.items.contains_key(*id)) {
        work.gone.insert(id.clone(), now);
    }
    work.gone.retain(|id, _| !work.items.contains_key(id));
    if work.gone.len() > GONE_KEEP {
        let mut by_time: Vec<(u64, String)> = work.gone.iter().map(|(k, t)| (*t, k.clone())).collect();
        by_time.sort();
        for (_, id) in by_time.into_iter().take(work.gone.len() - GONE_KEEP) {
            work.gone.remove(&id);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Скан сборки (с кэшем в памяти, пока состав сборки тот же)
// ---------------------------------------------------------------------------------------------

/// Отпечаток того, что влияет на скан: моды, ресурспаки, квесты, kubejs/assets.
fn fingerprint(dir: &Path) -> String {
    let mut parts = Vec::new();
    for sub in ["mods", "resourcepacks", "kubejs/assets", "config/ftbquests/quests", "config/ftbquests/quests/lang", "config/ftbquests/quests/chapters"] {
        let Ok(rd) = fs::read_dir(dir.join(sub)) else { continue };
        for e in rd.filter_map(Result::ok) {
            let name = e.file_name().to_string_lossy().into_owned();
            if name == PACK_DIR {
                continue;
            }
            let meta = e.metadata().ok();
            let len = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let mtime = meta.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
            parts.push(format!("{sub}/{name}:{len}:{mtime}"));
        }
    }
    let opts = fs::read_to_string(dir.join("options.txt")).unwrap_or_default();
    parts.push(opts.lines().find(|l| l.starts_with("resourcePacks:")).unwrap_or("").to_string());
    parts.sort();
    fmt::hash(&parts.join("\n"))
}

fn scans() -> &'static Mutex<HashMap<PathBuf, (String, Arc<Scan>)>> {
    static SCANS: OnceLock<Mutex<HashMap<PathBuf, (String, Arc<Scan>)>>> = OnceLock::new();
    SCANS.get_or_init(Default::default)
}

fn minecraft_of(dir: &Path) -> Res<String> {
    let manifest = crate::library::read_manifest(dir)?;
    manifest.get("minecraft").and_then(Value::as_str).map(str::to_owned).ok_or_else(|| "В сборке не указана версия Minecraft.".to_string())
}

/// Скан сборки. Повторный вызов с тем же составом — из памяти.
pub fn scan(minecraft_root: &Path, dir: &Path, cancel: &Cancel) -> Res<Arc<Scan>> {
    let print = fingerprint(dir);
    if let Some((p, s)) = scans().lock().unwrap_or_else(|e| e.into_inner()).get(dir) {
        if *p == print {
            return Ok(s.clone());
        }
    }
    let minecraft = minecraft_of(dir)?;
    let fresh = Arc::new(scan_now(minecraft_root, dir, &minecraft, cancel)?);
    scans().lock().unwrap_or_else(|e| e.into_inner()).insert(dir.to_path_buf(), (print, fresh.clone()));
    Ok(fresh)
}

fn scan_now(minecraft_root: &Path, dir: &Path, minecraft: &str, cancel: &Cancel) -> Res<Scan> {
    let legacy = sources::minor_of(minecraft) < 13;
    let mut scan = Scan { minecraft: minecraft.to_string(), legacy, ..Scan::default() };
    // Моды: имя и версия — из того же индекса, что вкладка «Моды».
    let index = crate::content::mods_index(dir).unwrap_or_default();
    for item in index.iter().filter(|i| i.enabled) {
        cancel.check()?;
        let path = dir.join("mods").join(&item.file);
        let Some(mut zip) = sources::open_zip(&path) else { continue };
        let src = scan.sources.len();
        scan.sources.push(Source { id: format!("mod:{}", item.file), title: item.name.clone(), kind: Kind::Lang, version: item.version.clone(), mod_id: item.mod_id.clone(), note: None });
        if sources::read_assets(&mut zip, src, legacy, &mut scan) == 0 {
            scan.sources.pop();
        }
    }
    // Свои предметы KubeJS: kubejs/assets/<ns>/lang
    let kube = dir.join("kubejs");
    if util::real_dir(&kube.join("assets")) {
        let src = scan.sources.len();
        scan.sources.push(Source { id: "kubejs".into(), title: "KubeJS сборки".into(), kind: Kind::Lang, version: None, mod_id: Some("kubejs".into()), note: None });
        let mut files = sources::DirFiles { root: kube.clone() };
        if sources::read_assets(&mut files, src, legacy, &mut scan) == 0 {
            scan.sources.pop();
        }
    }
    scan.script_lines = sources::count_script_lines(dir);
    if scan.script_lines > 0 {
        if let Some(s) = scan.sources.iter_mut().find(|s| s.id == "kubejs") {
            s.note = Some(format!("Подсказки в скриптах ({}) не переводятся автоматически", scan.script_lines));
        }
    }
    // Квесты
    let src = scan.sources.len();
    scan.sources.push(Source { id: "quests".into(), title: "Квесты сборки".into(), kind: Kind::Quest, version: None, mod_id: Some("ftbquests".into()), note: None });
    if sources::read_quests(dir, src, &mut scan) == 0 {
        scan.sources.pop();
    } else if matches!(scan.quests, Quests::Inline { .. }) {
        scan.sources[src].note = Some("Строки прямо в главах — перевод заменит их в файлах (оригинал сохранится)".into());
    }
    // Книги — отдельными источниками по книге: «Книга Ars Nouveau» понятнее, чем строки мода вперемешку.
    split_books(&mut scan);
    // Ресурспаки автора: их ru_ru — уже готовый перевод (кроме нашего).
    let packs = sources::pack_russian(dir, legacy);
    for line in scan.lines.iter_mut().filter(|l| l.kind == Kind::Lang && l.ru.is_none()) {
        if let Some(r) = packs.get(&line.key).filter(|r| !r.trim().is_empty()) {
            line.ru = Some((r.clone(), false));
        }
    }
    scan.game = sources::game_dictionary(minecraft_root, minecraft);
    Ok(scan)
}

fn split_books(scan: &mut Scan) {
    let mut by_book: HashMap<String, usize> = HashMap::new();
    let list = &mut scan.sources;
    for line in scan.lines.iter_mut().filter(|l| l.kind == Kind::Book) {
        let book = line.key.splitn(3, '/').take(2).collect::<Vec<_>>().join("/");
        let (base_title, version, mod_id) = {
            let base = &list[line.src];
            (base.title.clone(), base.version.clone(), base.mod_id.clone())
        };
        let idx = *by_book.entry(book.clone()).or_insert_with(|| {
            let title = format!("Книга {} · {}", base_title, book.split('/').nth(1).unwrap_or(""));
            list.push(Source { id: format!("book:{book}"), title, kind: Kind::Book, version, mod_id, note: None });
            list.len() - 1
        });
        line.src = idx;
    }
    if scan.data_books > 0 {
        if let Some(s) = scan.sources.iter_mut().find(|s| s.kind == Kind::Book) {
            s.note = Some(format!("Ещё {} страниц книг лежат в data/ — их ресурспаком не перевести", scan.data_books));
        }
    }
}

pub fn line_id(scan: &Scan, line: &RawLine) -> String {
    format!("{}\u{1f}{}", scan.sources[line.src].id, line.key)
}

// ---------------------------------------------------------------------------------------------
// Итог по строке: что сейчас видит игрок
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct Effective {
    pub ru: Option<String>,
    /// mod | pack | game | same | cache | ai | manual | none
    pub origin: &'static str,
    pub ok: bool,
    pub problem: Option<String>,
}

fn origin_of(o: &str) -> &'static str {
    match o {
        "game" => "game",
        "same" => "same",
        "cache" => "cache",
        "ai" => "ai",
        "manual" => "manual",
        "mod" => "mod",
        _ => "none",
    }
}

pub fn effective(line: &RawLine, item: Option<&Item>, game: &HashMap<String, String>) -> Effective {
    let h = fmt::hash(&line.en);
    let item = item.filter(|i| i.h == h);
    // Своя правка автора важнее всего, даже поверх перевода мода.
    if let Some(i) = item.filter(|i| i.o != "mod") {
        let problem = fmt::codes_problem(&line.en, &i.ru, line.kind);
        return Effective { ru: Some(i.ru.clone()), origin: origin_of(&i.o), ok: i.ok, problem };
    }
    if let Some((ru, own)) = &line.ru {
        return Effective { ru: Some(ru.clone()), origin: if *own { "mod" } else { "pack" }, ok: item.is_some_and(|i| i.ok), problem: None };
    }
    if line.kind == Kind::Lang {
        if let Some((ru, o)) = sources::auto_russian(&line.en, game) {
            return Effective { ru: Some(ru), origin: o, ok: false, problem: None };
        }
    } else if fmt::untranslatable(&line.en) {
        return Effective { ru: Some(line.en.clone()), origin: "same", ok: false, problem: None };
    }
    let problem = (line.en.chars().count() > MAX_TEXT).then(|| "слишком длинная строка".to_string());
    Effective { ru: None, origin: "none", ok: false, problem }
}

// ---------------------------------------------------------------------------------------------
// Сводка
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    pub total: usize,
    pub r#mod: usize,
    pub pack: usize,
    pub game: usize,
    pub same: usize,
    pub cache: usize,
    pub ai: usize,
    pub manual: usize,
    pub none: usize,
    pub reviewed: usize,
    pub problems: usize,
}

impl Counts {
    fn add(&mut self, e: &Effective) {
        self.total += 1;
        match e.origin {
            "mod" => self.r#mod += 1,
            "pack" => self.pack += 1,
            "game" => self.game += 1,
            "same" => self.same += 1,
            "cache" => self.cache += 1,
            "ai" => self.ai += 1,
            "manual" => self.manual += 1,
            _ => self.none += 1,
        }
        if e.ok {
            self.reviewed += 1;
        }
        if e.problem.is_some() {
            self.problems += 1;
        }
    }
    pub fn russian(&self) -> usize {
        self.total - self.none
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceRow {
    pub id: String,
    pub title: String,
    pub kind: &'static str,
    pub version: Option<String>,
    pub counts: Counts,
    pub note: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Estimate {
    /// строк без перевода, которые может перевести VORDA AI (без слишком длинных)
    pub lines: usize,
    /// из них разных английских текстов (одинаковые переводятся один раз)
    pub unique: usize,
    pub chars: usize,
    pub minutes: u32,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub minecraft: String,
    pub counts: Counts,
    pub sources: Vec<SourceRow>,
    /// none | lang | inline
    pub quests: &'static str,
    pub books: usize,
    pub data_books: usize,
    pub script_lines: usize,
    pub game_terms: usize,
    pub estimate: Estimate,
    pub applied: Option<Applied>,
}

pub fn estimate_minutes(unique: usize) -> u32 {
    let batches = unique.div_ceil(BATCH_LINES) as f64;
    ((batches * BATCH_SECONDS / PARALLEL as f64) / 60.0).ceil() as u32
}

pub fn report(scan: &Scan, dir: &Path) -> Report {
    let work = read_work(dir);
    let mut counts = Counts::default();
    let mut per: Vec<Counts> = vec![Counts::default(); scan.sources.len()];
    let mut unique = HashSet::new();
    let mut est = Estimate::default();
    for line in &scan.lines {
        let e = effective(line, work.items.get(&line_id(scan, line)), &scan.game);
        counts.add(&e);
        per[line.src].add(&e);
        if e.origin == "none" && e.problem.is_none() {
            est.lines += 1;
            if unique.insert(line.en.as_str()) {
                est.chars += line.en.chars().count();
            }
        }
    }
    est.unique = unique.len();
    est.minutes = estimate_minutes(est.unique);
    let mut rows: Vec<SourceRow> = scan
        .sources
        .iter()
        .zip(per)
        .filter(|(_, c)| c.total > 0)
        .map(|(s, c)| SourceRow { id: s.id.clone(), title: s.title.clone(), kind: s.kind.id(), version: s.version.clone(), counts: c, note: s.note.clone() })
        .collect();
    // Сначала то, где больше всего английского.
    rows.sort_by(|a, b| b.counts.none.cmp(&a.counts.none).then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())));
    Report {
        minecraft: scan.minecraft.clone(),
        counts,
        sources: rows,
        quests: match scan.quests {
            Quests::None => "none",
            Quests::Lang { .. } => "lang",
            Quests::Inline { .. } => "inline",
        },
        books: scan.books.len(),
        data_books: scan.data_books,
        script_lines: scan.script_lines,
        game_terms: scan.game.len(),
        estimate: est,
        applied: read_applied(dir),
    }
}

// ---------------------------------------------------------------------------------------------
// Редактор строк
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RowQuery {
    /// источник (`mod:…`, `quests`, `book:…`) или пусто — все
    pub source: Option<String>,
    /// all | none | ai | manual | unreviewed | problems | auto
    pub filter: String,
    pub search: String,
    pub offset: usize,
    pub limit: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: String,
    pub source: String,
    pub kind: &'static str,
    pub key: String,
    pub en: String,
    pub ru: Option<String>,
    pub origin: &'static str,
    pub ok: bool,
    pub problem: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RowPage {
    pub rows: Vec<Row>,
    pub total: usize,
    /// сколько строк в каждом фильтре (с учётом источника и поиска)
    pub filters: BTreeMap<String, usize>,
}

fn matches_filter(filter: &str, e: &Effective) -> bool {
    match filter {
        "none" => e.origin == "none",
        "ai" => e.origin == "ai" || e.origin == "cache",
        "manual" => e.origin == "manual",
        "unreviewed" => !e.ok && e.origin != "none" && e.origin != "same",
        "problems" => e.problem.is_some(),
        "auto" => matches!(e.origin, "game" | "same"),
        _ => true,
    }
}

pub fn rows(scan: &Scan, dir: &Path, q: &RowQuery) -> RowPage {
    let work = read_work(dir);
    let needle = q.search.trim().to_lowercase();
    let limit = q.limit.clamp(1, 500);
    let mut page = RowPage::default();
    for f in ["all", "none", "ai", "manual", "unreviewed", "problems"] {
        page.filters.insert(f.into(), 0);
    }
    for line in &scan.lines {
        let src = &scan.sources[line.src];
        if q.source.as_deref().is_some_and(|s| !s.is_empty() && s != src.id) {
            continue;
        }
        let id = line_id(scan, line);
        let e = effective(line, work.items.get(&id), &scan.game);
        if !needle.is_empty() {
            let hit = line.en.to_lowercase().contains(&needle) || line.key.to_lowercase().contains(&needle) || e.ru.as_deref().is_some_and(|r| r.to_lowercase().contains(&needle));
            if !hit {
                continue;
            }
        }
        for (f, n) in page.filters.iter_mut() {
            if matches_filter(f, &e) {
                *n += 1;
            }
        }
        if !matches_filter(&q.filter, &e) {
            continue;
        }
        page.total += 1;
        if page.total > q.offset && page.rows.len() < limit {
            page.rows.push(Row { id, source: src.id.clone(), kind: line.kind.id(), key: line.key.clone(), en: line.en.clone(), ru: e.ru, origin: e.origin, ok: e.ok, problem: e.problem });
        }
    }
    page
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Edit {
    pub id: String,
    /// новый перевод; None — не менять текст (только отметка), пустая строка — убрать свою правку
    pub ru: Option<String>,
    pub ok: Option<bool>,
}

/// Правки редактора. Возвращает, сколько строк изменено. Коды не блокируют сохранение — редактор покажет «нет {0}».
pub fn edit(scan: &Scan, dir: &Path, edits: &[Edit]) -> Res<usize> {
    let by_id: HashMap<String, &RawLine> = scan.lines.iter().map(|l| (line_id(scan, l), l)).collect();
    update_work(dir, |work| {
        let mut n = 0;
        for ed in edits.iter().take(5000) {
            let Some(line) = by_id.get(&ed.id) else { continue };
            let h = fmt::hash(&line.en);
            let current = work.items.get(&ed.id).filter(|i| i.h == h).cloned();
            match &ed.ru {
                Some(text) if text.trim().is_empty() => {
                    if work.items.remove(&ed.id).is_some() {
                        n += 1;
                    }
                    continue;
                }
                Some(text) => {
                    let text = clean(text);
                    let ok = ed.ok.unwrap_or(false);
                    work.items.insert(ed.id.clone(), Item { h, ru: text, o: "manual".into(), ok, t: 0 });
                    n += 1;
                }
                None => {
                    let ok = ed.ok.unwrap_or(true);
                    let item = match current {
                        Some(mut i) => {
                            i.ok = ok;
                            i
                        }
                        None => {
                            // Отметка на строке без своей правки: на переводе мода/пака/словаря.
                            let e = effective(line, None, &scan.game);
                            let Some(ru) = e.ru else { continue };
                            let o = if matches!(e.origin, "mod" | "pack") { "mod" } else { e.origin };
                            Item { h, ru, o: o.into(), ok, t: 0 }
                        }
                    };
                    work.items.insert(ed.id.clone(), item);
                    n += 1;
                }
            }
        }
        n
    })
}

/// Без управляющих символов, кроме переноса строки; не длиннее разумного.
fn clean(text: &str) -> String {
    text.chars().filter(|c| *c == '\n' || !c.is_control()).take(MAX_TEXT * 2).collect()
}

// ---------------------------------------------------------------------------------------------
// Перевод через сайт: общий кэш → VORDA AI
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RunOptions {
    /// false — только готовое из общего кэша (бесплатно, без лимита)
    pub ai: bool,
    /// только эти строки (редактор: «Перевести выбранные», «Перевести снова»)
    pub ids: Vec<String>,
    /// только эти источники
    pub sources: Vec<String>,
    /// перевести заново, даже если перевод уже есть (кроме правок автора)
    pub fresh: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub running: bool,
    /// lookup | ai | done
    pub phase: String,
    pub done: usize,
    pub total: usize,
    pub cache: usize,
    pub ai: usize,
    pub failed: usize,
    /// почему остановились (лимит, вход, связь) — текстом для игрока
    pub stopped: Option<String>,
    pub error: Option<String>,
    /// остаток лимита строк VORDA AI на сегодня, если сайт сказал
    pub remaining: Option<u64>,
    pub finished_at: Option<String>,
}

struct RunSlot {
    status: Status,
    cancel: Cancel,
}

fn runs() -> &'static Mutex<HashMap<String, RunSlot>> {
    static RUNS: OnceLock<Mutex<HashMap<String, RunSlot>>> = OnceLock::new();
    RUNS.get_or_init(Default::default)
}

pub fn status(slug: &str) -> Status {
    runs().lock().unwrap_or_else(|e| e.into_inner()).get(slug).map(|s| s.status.clone()).unwrap_or_default()
}

pub fn cancel(slug: &str) -> bool {
    match runs().lock().unwrap_or_else(|e| e.into_inner()).get(slug) {
        Some(s) if s.status.running => {
            s.cancel.cancel();
            true
        }
        _ => false,
    }
}

fn set_status(slug: &str, change: impl FnOnce(&mut Status)) {
    if let Some(s) = runs().lock().unwrap_or_else(|e| e.into_inner()).get_mut(slug) {
        change(&mut s.status);
    }
}

/// Занять место перевода для сборки; второй запуск, пока идёт первый, — отказ.
pub fn begin_run(slug: &str) -> Res<Cancel> {
    let mut map = runs().lock().unwrap_or_else(|e| e.into_inner());
    if map.get(slug).is_some_and(|s| s.status.running) {
        return Err("Перевод этой сборки уже идёт.".into());
    }
    let cancel = Cancel::new();
    map.insert(slug.to_string(), RunSlot { status: Status { running: true, phase: "lookup".into(), ..Status::default() }, cancel: cancel.clone() });
    Ok(cancel)
}

/// Строки к переводу: без перевода (или все выбранные при `fresh`), по одной на английский текст.
fn pending(scan: &Scan, work: &Work, opts: &RunOptions) -> Vec<(String, Kind, Vec<String>)> {
    let ids: HashSet<&str> = opts.ids.iter().map(String::as_str).collect();
    let srcs: HashSet<&str> = opts.sources.iter().map(String::as_str).collect();
    let mut by_text: BTreeMap<(u8, String), Vec<String>> = BTreeMap::new();
    let mut kinds: HashMap<String, Kind> = HashMap::new();
    for line in &scan.lines {
        let id = line_id(scan, line);
        if !ids.is_empty() && !ids.contains(id.as_str()) {
            continue;
        }
        if !srcs.is_empty() && !srcs.contains(scan.sources[line.src].id.as_str()) {
            continue;
        }
        let e = effective(line, work.items.get(&id), &scan.game);
        let wanted = match e.origin {
            "none" => e.problem.is_none(),
            "ai" | "cache" => opts.fresh && !ids.is_empty(),
            _ => false,
        };
        if !wanted || line.en.chars().count() > MAX_TEXT {
            continue;
        }
        // Что игрок видит первым — раньше: названия, меню, подсказки; длинные тексты книг — в конце.
        let rank = match line.kind {
            Kind::Lang if line.en.len() <= 300 => 0,
            Kind::Quest => 1,
            _ => 2,
        };
        by_text.entry((rank, line.en.clone())).or_default().push(id);
        kinds.entry(line.en.clone()).or_insert(line.kind);
    }
    by_text.into_iter().map(|((_, en), ids)| (en.clone(), kinds.get(&en).copied().unwrap_or(Kind::Lang), ids)).collect()
}

/// Пачки для сайта: один вид текста в пачке, не больше BATCH_LINES строк и BATCH_CHARS символов.
fn batches(items: &[(String, Kind, Vec<String>)]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    for kind in [Kind::Lang, Kind::Quest, Kind::Book] {
        let mut cur = Vec::new();
        let mut size = 0;
        for (i, (en, k, _)) in items.iter().enumerate() {
            if *k != kind {
                continue;
            }
            let n = en.chars().count();
            if !cur.is_empty() && (cur.len() >= BATCH_LINES || size + n > BATCH_CHARS) {
                out.push(std::mem::take(&mut cur));
                size = 0;
            }
            cur.push(i);
            size += n;
        }
        if !cur.is_empty() {
            out.push(cur);
        }
    }
    out
}

/// Ответ сайта на пачку: перевод принимается, только если коды на месте (сайт проверяет тоже).
fn accept(en: &str, kind: Kind, ru: &str) -> Option<String> {
    let ru = clean(ru);
    (!ru.trim().is_empty() && fmt::same_codes(en, &ru, kind)).then_some(ru)
}

enum Stop {
    /// перевод дальше не пойдёт: текст для игрока
    Final(String),
    /// подождать и повторить
    Later,
}

fn site_error(status: u16, data: &Value) -> Stop {
    let text = data.get("error").and_then(Value::as_str).map(str::to_owned);
    match status {
        401 => Stop::Final("Войди в аккаунт VORDA — после входа перевод продолжится. Уже переведённое сохранено.".into()),
        429 if data.get("retry").and_then(Value::as_bool) == Some(false) || data.get("quota").is_some() => {
            Stop::Final(text.unwrap_or_else(|| "Лимит перевода на сегодня исчерпан — продолжим завтра. Уже переведённое сохранено.".into()))
        }
        429 | 502 | 503 | 504 if data.get("retry").and_then(Value::as_bool) != Some(false) => Stop::Later,
        _ => Stop::Final(text.unwrap_or_else(|| format!("Сайт VORDA не принял перевод (HTTP {status}). Повтори позже."))),
    }
}

/// Перевод сборки. Идёт в фоне: ход — в `status(slug)`, отмена — `cancel(slug)`. Работа сохраняется после каждой
/// пачки, так что прерванный перевод ничего не теряет.
pub async fn run(layout: &Layout, slug: &str, dir: &Path, accounts: &Accounts, opts: RunOptions, cancel: Cancel) -> Res<Status> {
    let result = run_inner(layout, slug, dir, accounts, &opts, &cancel).await;
    let mut out = Status::default();
    set_status(slug, |s| {
        s.running = false;
        s.phase = "done".into();
        s.finished_at = Some(util::iso_now());
        match &result {
            Err(e) if e == util::CANCELED => s.stopped = Some("Остановлено. Уже переведённое сохранено.".into()),
            Err(e) => s.error = Some(e.clone()),
            Ok(()) => {}
        }
        out = s.clone();
    });
    Ok(out)
}

async fn run_inner(layout: &Layout, slug: &str, dir: &Path, accounts: &Accounts, opts: &RunOptions, cancel: &Cancel) -> Res<()> {
    let scan = {
        let (root, d, c) = (layout.minecraft.clone(), dir.to_path_buf(), cancel.clone());
        tokio::task::spawn_blocking(move || scan(&root, &d, &c)).await.map_err(|_| "Скан сборки прервался.".to_string())??
    };
    let items = pending(&scan, &read_work(dir), opts);
    set_status(slug, |s| s.total = items.iter().map(|i| i.2.len()).sum());
    if items.is_empty() {
        return Ok(());
    }
    let hashes: Vec<String> = items.iter().map(|i| fmt::hash(&i.0)).collect();

    // 1. Общий кэш: бесплатно и сразу.
    let mut left: Vec<usize> = Vec::new();
    if !opts.fresh {
        let mut found: HashMap<String, String> = HashMap::new();
        for chunk in hashes.chunks(LOOKUP_BATCH) {
            cancel.check()?;
            let reply = accounts.api("POST", "studio/translate/lookup", Some(json!({ "hashes": chunk }))).await?;
            match reply.status {
                200 => {
                    for it in reply.data.get("items").and_then(Value::as_array).into_iter().flatten() {
                        if let (Some(h), Some(ru)) = (it.get("h").and_then(Value::as_str), it.get("ru").and_then(Value::as_str)) {
                            found.insert(h.to_string(), ru.to_string());
                        }
                    }
                }
                401 => return stop_with(slug, "Войди в аккаунт VORDA, чтобы взять готовый перевод."),
                status => {
                    if let Stop::Final(text) = site_error(status, &reply.data) {
                        return stop_with(slug, &text);
                    }
                }
            }
        }
        let mut accepted = Vec::new();
        for (i, (en, kind, ids)) in items.iter().enumerate() {
            match found.get(&hashes[i]).and_then(|ru| accept(en, *kind, ru)) {
                Some(ru) => accepted.push((en.clone(), ru, ids.clone())),
                None => left.push(i),
            }
        }
        let n = save(dir, &accepted, "cache")?;
        set_status(slug, |s| {
            s.cache += n;
            s.done += n;
        });
    } else {
        left = (0..items.len()).collect();
    }
    if !opts.ai || left.is_empty() {
        return Ok(());
    }

    // 2. VORDA AI: пачками, по PARALLEL запросов сразу.
    set_status(slug, |s| s.phase = "ai".into());
    let todo: Vec<(String, Kind, Vec<String>)> = left.iter().map(|&i| items[i].clone()).collect();
    let queue = Arc::new(Mutex::new(batches(&todo).into_iter().map(|b| (b, 0u32)).collect::<std::collections::VecDeque<_>>()));
    let stop: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let todo = Arc::new(todo);
    let minecraft = scan.minecraft.clone();
    let worker = |_: usize| {
        let (queue, stop, todo, minecraft) = (queue.clone(), stop.clone(), todo.clone(), minecraft.clone());
        let (dir, slug, accounts, cancel) = (dir.to_path_buf(), slug.to_string(), accounts.clone(), cancel.clone());
        let fresh = opts.fresh;
        async move {
            loop {
                if cancel.is_canceled() || stop.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
                    return;
                }
                let Some((batch, tries)) = queue.lock().unwrap_or_else(|e| e.into_inner()).pop_front() else { return };
                let kind = todo[batch[0]].1;
                let lines: Vec<Value> = batch.iter().map(|&i| json!({ "en": todo[i].0 })).collect();
                let body = json!({ "kind": kind.id(), "minecraft": minecraft, "lines": lines, "fresh": fresh });
                let reply = match accounts.api("POST", "studio/translate", Some(body)).await {
                    Ok(r) => r,
                    Err(e) => {
                        *stop.lock().unwrap_or_else(|p| p.into_inner()) = Some(e);
                        return;
                    }
                };
                if reply.status != 200 {
                    match site_error(reply.status, &reply.data) {
                        Stop::Final(text) => {
                            *stop.lock().unwrap_or_else(|p| p.into_inner()) = Some(text);
                            return;
                        }
                        Stop::Later if tries < 4 => {
                            tokio::time::sleep(std::time::Duration::from_secs(4u64 << tries)).await;
                            queue.lock().unwrap_or_else(|p| p.into_inner()).push_back((batch, tries + 1));
                            continue;
                        }
                        Stop::Later => {
                            *stop.lock().unwrap_or_else(|p| p.into_inner()) = Some("VORDA AI сейчас перегружен — продолжи перевод чуть позже. Уже переведённое сохранено.".into());
                            return;
                        }
                    }
                }
                let got: HashMap<String, String> = reply.data.get("items").and_then(Value::as_array).into_iter().flatten()
                    .filter_map(|it| Some((it.get("h")?.as_str()?.to_string(), it.get("ru")?.as_str()?.to_string())))
                    .collect();
                let retry: HashSet<String> = reply.data.get("retry").and_then(Value::as_array).into_iter().flatten().filter_map(|v| v.as_str().map(str::to_owned)).collect();
                let mut accepted = Vec::new();
                let mut again = Vec::new();
                let mut failed = 0;
                for &i in &batch {
                    let (en, k, ids) = &todo[i];
                    let h = fmt::hash(en);
                    match got.get(&h).and_then(|ru| accept(en, *k, ru)) {
                        Some(ru) => accepted.push((en.clone(), ru, ids.clone())),
                        None if retry.contains(&h) => again.push(i),
                        None => failed += ids.len(),
                    }
                }
                let n = save(&dir, &accepted, "ai").unwrap_or(0);
                let remaining = reply.data.get("quota").and_then(|q| q.get("remaining")).and_then(Value::as_u64);
                set_status(&slug, |s| {
                    s.ai += n;
                    s.done += n + failed;
                    s.failed += failed;
                    if remaining.is_some() {
                        s.remaining = remaining;
                    }
                });
                if !again.is_empty() {
                    if tries < 3 {
                        tokio::time::sleep(std::time::Duration::from_secs(3u64 << tries)).await;
                        queue.lock().unwrap_or_else(|p| p.into_inner()).push_back((again, tries + 1));
                    } else {
                        let lost: usize = again.iter().map(|&i| todo[i].2.len()).sum();
                        set_status(&slug, |s| {
                            s.failed += lost;
                            s.done += lost;
                        });
                    }
                }
            }
        }
    };
    futures_util::future::join_all((0..PARALLEL).map(worker)).await;
    cancel.check()?;
    if let Some(text) = stop.lock().unwrap_or_else(|e| e.into_inner()).take() {
        return stop_with(slug, &text);
    }
    Ok(())
}

fn stop_with(slug: &str, text: &str) -> Res<()> {
    set_status(slug, |s| s.stopped = Some(text.to_string()));
    Ok(())
}

/// Переводы в работу автора: всем строкам с этим английским текстом. Правки автора не трогаем.
fn save(dir: &Path, accepted: &[(String, String, Vec<String>)], origin: &str) -> Res<usize> {
    if accepted.is_empty() {
        return Ok(0);
    }
    update_work(dir, |work| {
        let mut n = 0;
        for (en, ru, ids) in accepted {
            let h = fmt::hash(en);
            for id in ids {
                if work.items.get(id).is_some_and(|i| i.h == h && i.o == "manual") {
                    continue;
                }
                work.items.insert(id.clone(), Item { h: h.clone(), ru: ru.clone(), o: origin.into(), ok: false, t: 0 });
                n += 1;
            }
        }
        n
    })
}

// ---------------------------------------------------------------------------------------------
// Студия вдвоём (studio_duo, docs/handoff/studio-duo.md): строки перевода как данные для сверки и пакетов
// ---------------------------------------------------------------------------------------------

/// Своя строка перевода (из work.json). Ключи — настоящие id строк; кодирует их `studio_duo::adapters::line_key`.
/// Строки нет (`None`) — своего перевода нет или его отклонили: у строки перевод мода, словаря игры или английский.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct DuoLine {
    pub ru: String,
    /// «проверено» — принять перевод
    pub ok: bool,
    /// откуда: ai | cache | manual | game | same | mod — чтобы перевод друга от VORDA AI не стал «правкой»
    pub o: String,
}

impl DuoLine {
    fn of(i: &Item) -> Self {
        DuoLine { ru: i.ru.clone(), ok: i.ok, o: i.o.clone() }
    }
}

/// Пакет для друга: строки с отметкой (`None` — строку убрали) и отметка для следующего вызова.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct DuoChanges {
    pub lines: Vec<(String, Option<DuoLine>)>,
    pub mark: u64,
}

const DUO_ORIGINS: &[&str] = &["ai", "cache", "manual", "game", "same", "mod"];
/// Больше строк одним пакетом не принимаем (итог прогона ИИ идёт пакетами по 5000).
const DUO_PUT_MAX: usize = 20_000;

/// «Сейчас» для сверки: id → своя строка или `None`. Строка, переведённая к другому английскому (мод обновился), — `None`
/// не считается: сверка идёт по тому, что лежит в работе.
pub fn duo_get(dir: &Path, ids: &[String]) -> BTreeMap<String, Option<DuoLine>> {
    let work = read_work(dir);
    ids.iter().map(|id| (id.clone(), work.items.get(id).map(DuoLine::of))).collect()
}

/// Все свои строки — документ перевода целиком (для входа гостя в сессию).
pub fn duo_lines(dir: &Path) -> BTreeMap<String, DuoLine> {
    read_work(dir).items.iter().map(|(id, i)| (id.clone(), DuoLine::of(i))).collect()
}

/// Все id строк сборки по скану (настоящие, не ключи дока): studio_duo восстанавливает id по «~sha» для строк,
/// которых ещё нет в work.json. Строки собираются на лету (источник + U+001F + ключ), поэтому `String`, не `&str`.
pub fn duo_ids(scan: &Scan) -> impl Iterator<Item = String> + '_ {
    scan.lines.iter().map(move |l| line_id(scan, l))
}

/// Пакет друга — одной записью work.json, под тем же замком, что перевод и редактор; без снимка «Машины времени»:
/// в файлы сборки перевод попадает только через «Поставить в сборку». `None` или пустой текст — убрать свою строку
/// (отклонить перевод). Хеш английского — по скану этой сборки: id, которых в ней нет, пропускаются.
/// Сверку «было/сейчас» делает studio_duo до вызова (`duo_get`). Возвращает, сколько строк применено.
pub fn duo_put(scan: &Scan, dir: &Path, changes: &[(String, Option<DuoLine>)]) -> Res<usize> {
    if changes.len() > DUO_PUT_MAX {
        return Err(format!("Слишком большой пакет перевода ({} строк, можно до {DUO_PUT_MAX}).", changes.len()));
    }
    let wanted: HashSet<&str> = changes.iter().map(|(id, _)| id.as_str()).collect();
    let mut en: HashMap<String, &str> = HashMap::new();
    for l in &scan.lines {
        let id = line_id(scan, l);
        if wanted.contains(id.as_str()) {
            en.insert(id, l.en.as_str());
        }
    }
    update_work(dir, |work| {
        let mut n = 0;
        for (id, line) in changes {
            let Some(en) = en.get(id) else { continue };
            match line {
                Some(l) if !l.ru.trim().is_empty() => {
                    let o = if DUO_ORIGINS.contains(&l.o.as_str()) { l.o.clone() } else { "manual".into() };
                    work.items.insert(id.clone(), Item { h: fmt::hash(en), ru: clean(&l.ru), o, ok: l.ok, t: 0 });
                    n += 1;
                }
                _ => {
                    if work.items.remove(id).is_some() {
                        n += 1;
                    }
                }
            }
        }
        n
    })
}

/// Что поменялось после отметки `mark` (0 — всё): свои правки, итог прогона ИИ, правки друга. Убранные строки — `None`
/// (помнятся последние 20 000). Отметку из ответа передавать в следующий вызов.
pub fn duo_changed_since(dir: &Path, mark: u64) -> DuoChanges {
    let work = read_work(dir);
    let mut next = mark;
    let mut lines: Vec<(u64, String, Option<DuoLine>)> = Vec::new();
    for (id, i) in work.items.iter().filter(|(_, i)| i.t > mark) {
        next = next.max(i.t);
        lines.push((i.t, id.clone(), Some(DuoLine::of(i))));
    }
    for (id, t) in work.gone.iter().filter(|(_, t)| **t > mark) {
        next = next.max(*t);
        lines.push((*t, id.clone(), None));
    }
    lines.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    DuoChanges { lines: lines.into_iter().map(|(_, id, l)| (id, l)).collect(), mark: next }
}

// ---------------------------------------------------------------------------------------------
// В сборку и откат
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Applied {
    pub at: String,
    pub snapshot_id: String,
    /// строк в ресурспаке и квестах
    pub lines: usize,
    /// что поменяли (пути от папки сборки)
    pub changed: Vec<String>,
    /// файлы, которых до перевода не было (откат их удаляет)
    #[serde(default)]
    pub created: Vec<String>,
    /// файлы, которые были и сохранены в backup/ (откат их возвращает)
    #[serde(default)]
    pub backed_up: Vec<String>,
    /// options.txt и файлы «настроек по умолчанию»: прежняя строка `lang:` (None — её не было)
    #[serde(default)]
    pub lang_before: BTreeMap<String, Option<String>>,
    /// был ли наш пак в списке resourcePacks до перевода
    #[serde(default)]
    pub pack_was_on: bool,
}

fn read_applied(dir: &Path) -> Option<Applied> {
    util::read_json::<Applied>(&state_dir(dir).join("applied.json"), 1024 * 1024).ok().flatten()
}

/// Файлы «настроек по умолчанию» модов, которые переписывают `lang:` (как в install.rs).
const DEFAULT_OPTIONS: &[&str] = &["config/defaultoptions/options.txt", "config/yosbr/options.txt", "config/defaultsettings/options.txt"];

fn lang_code(minecraft: &str) -> &'static str {
    if sources::minor_of(minecraft) < 11 { "ru_RU" } else { "ru_ru" }
}

fn pack_entry(minecraft: &str) -> String {
    if sources::minor_of(minecraft) < 13 { PACK_DIR.to_string() } else { format!("file/{PACK_DIR}") }
}

/// options.txt: наш пак последним в resourcePacks (поздние побеждают), не в «несовместимых», язык — русский, если
/// стоял английский или не стоял вовсе. Возвращает прежнюю строку `lang:` и был ли пак уже включён.
pub fn options_with_pack(text: &str, minecraft: &str) -> (String, Option<String>, bool) {
    let entry = pack_entry(minecraft);
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let lang_before = lines.iter().find_map(|l| l.strip_prefix("lang:").map(str::to_owned));
    let mut was_on = false;
    let mut have_packs = false;
    for l in lines.iter_mut() {
        if let Some(raw) = l.strip_prefix("resourcePacks:") {
            have_packs = true;
            let mut list: Vec<String> = serde_json::from_str(raw).unwrap_or_default();
            was_on = list.contains(&entry);
            list.retain(|p| *p != entry);
            if sources::minor_of(minecraft) >= 13 && !list.iter().any(|p| p == "vanilla") {
                list.insert(0, "vanilla".into());
            }
            list.push(entry.clone());
            *l = format!("resourcePacks:{}", serde_json::to_string(&list).unwrap_or_default());
        } else if let Some(raw) = l.strip_prefix("incompatibleResourcePacks:") {
            let mut list: Vec<String> = serde_json::from_str(raw).unwrap_or_default();
            list.retain(|p| *p != entry);
            *l = format!("incompatibleResourcePacks:{}", serde_json::to_string(&list).unwrap_or_default());
        }
    }
    if !have_packs {
        let list = if sources::minor_of(minecraft) >= 13 { vec!["vanilla".to_string(), entry.clone()] } else { vec![entry.clone()] };
        lines.push(format!("resourcePacks:{}", serde_json::to_string(&list).unwrap_or_default()));
    }
    let english = lang_before.as_deref().is_none_or(|c| c.trim().to_ascii_lowercase().starts_with("en_"));
    if english {
        // на том же месте: откат вернёт файл ровно как был
        let ours = format!("lang:{}", lang_code(minecraft));
        match lines.iter().position(|l| l.starts_with("lang:")) {
            Some(i) => lines[i] = ours,
            None => lines.push(ours),
        }
    }
    (lines.join("\n") + "\n", lang_before, was_on)
}

/// Откат options.txt: убрать наш пак (если его не было до нас) и вернуть прежний язык, если его с тех пор не меняли.
pub fn options_without_pack(text: &str, minecraft: &str, lang_before: Option<&str>, pack_was_on: bool) -> String {
    let entry = pack_entry(minecraft);
    let ours = format!("lang:{}", lang_code(minecraft));
    let mut out = Vec::new();
    for l in text.lines() {
        if let Some(raw) = l.strip_prefix("resourcePacks:") {
            let mut list: Vec<String> = serde_json::from_str(raw).unwrap_or_default();
            if !pack_was_on {
                list.retain(|p| *p != entry);
            }
            out.push(format!("resourcePacks:{}", serde_json::to_string(&list).unwrap_or_default()));
        } else if l == ours {
            if let Some(before) = lang_before {
                out.push(format!("lang:{before}"));
            }
        } else {
            out.push(l.to_string());
        }
    }
    out.join("\n") + "\n"
}

/// Файл lang-квестов FTB в плоском виде: `quest.X.title: "…"`, описания — списком.
pub fn ftb_lang_text(entries: &BTreeMap<String, (String, bool)>) -> String {
    let mut out = String::from("{\n");
    for (key, (text, list)) in entries {
        let k = if key.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) { key.clone() } else { sources::snbt_quote(key) };
        if *list {
            out.push_str(&format!("\t{k}: [\n"));
            for line in text.split('\n') {
                out.push_str(&format!("\t\t{}\n", sources::snbt_quote(line)));
            }
            out.push_str("\t]\n");
        } else {
            out.push_str(&format!("\t{k}: {}\n", sources::snbt_quote(text)));
        }
    }
    out.push_str("}\n");
    out
}

/// Строки главы старого формата заменены переводом. Места ищутся заново по текущему тексту: файл могли поменять
/// после скана — заменяем только то, что совпало и по номеру, и по английскому тексту.
pub fn replace_spans(text: &str, ru: &HashMap<usize, (String, String)>) -> (String, usize) {
    let spans: Vec<sources::Span> = sources::snbt_spans(text).into_iter().filter(|s| !s.value.trim().is_empty() && !s.value.trim_start().starts_with('{')).collect();
    let mut out = text.to_string();
    let mut n = 0;
    for (i, s) in spans.iter().enumerate().rev() {
        if let Some((en, r)) = ru.get(&i) {
            if *en == s.value {
                out.replace_range(s.start..s.end, &sources::snbt_quote(r));
                n += 1;
            }
        }
    }
    (out, n)
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyReport {
    pub snapshot_id: String,
    pub lines: usize,
    pub changed: Vec<String>,
    pub pack: String,
}

fn rel(dir: &Path, path: &Path) -> String {
    path.strip_prefix(dir).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default()
}

/// Перед первой правкой файла: копия в backup/ (или пометка «файла не было»). Повторное применение копию не
/// перезаписывает — откат возвращает состояние до самого первого перевода.
fn remember(dir: &Path, applied: &mut Applied, path: &Path) -> Res<()> {
    let r = rel(dir, path);
    if r.is_empty() || applied.backed_up.contains(&r) || applied.created.contains(&r) {
        return Ok(());
    }
    if path.is_file() {
        let to = state_dir(dir).join("backup").join(&r);
        if let Some(p) = to.parent() {
            fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        fs::copy(path, &to).map_err(|e| format!("Не удалось сохранить копию {r} ({e})."))?;
        applied.backed_up.push(r);
    } else {
        applied.created.push(r);
    }
    Ok(())
}

pub fn apply(minecraft_root: &Path, dir: &Path, cancel: &Cancel) -> Res<ApplyReport> {
    let scan = scan(minecraft_root, dir, cancel)?;
    let work = read_work(dir);
    let minecraft = scan.minecraft.clone();
    // Что пишем: всё, что не в самом моде и не в паке автора (там уже есть), плюс правки автора поверх них.
    let mut lang: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut book_ru: HashMap<String, String> = HashMap::new();
    let mut quest_ru: HashMap<String, (String, String)> = HashMap::new();
    let mut count = 0;
    for line in &scan.lines {
        let e = effective(line, work.items.get(&line_id(&scan, line)), &scan.game);
        let Some(ru) = e.ru else { continue };
        if matches!(e.origin, "mod" | "pack" | "none" | "same") {
            continue;
        }
        if e.problem.is_some() && e.origin != "manual" {
            continue;
        }
        count += 1;
        match line.kind {
            Kind::Lang => {
                lang.entry(line.ns.clone()).or_default().insert(line.key.clone(), ru);
            }
            Kind::Book => {
                book_ru.insert(line.key.clone(), ru);
            }
            Kind::Quest => {
                quest_ru.insert(line.key.clone(), (line.en.clone(), ru));
            }
        }
    }
    if count == 0 {
        return Err("Ставить нечего: новых переводов нет. Сначала переведи строки.".into());
    }
    let snapshot_id = packtools::begin(dir, KIND, "Перед переводом сборки", cancel)?;
    let mut applied = read_applied(dir).unwrap_or_default();
    let first = applied.at.is_empty();
    applied.snapshot_id = if first { snapshot_id.clone() } else { applied.snapshot_id.clone() };
    let mut changed = Vec::new();

    // 1. Ресурспак-папка: пишем заново целиком.
    let pack = dir.join("resourcepacks").join(PACK_DIR);
    if !applied.created.contains(&rel(dir, &pack)) {
        // наш пак всегда «созданный»: откат его удаляет
        applied.created.push(rel(dir, &pack));
    }
    if pack.exists() {
        util::remove_dir_all_retry(&pack).map_err(|e| format!("Не удалось обновить ресурспак перевода ({e}). Закрой игру."))?;
    }
    let format = sources::pack_format(minecraft_root, &minecraft);
    let mut meta = json!({"pack": {"pack_format": format, "description": "Русский от VORDA Студии — для этой сборки"}});
    if format >= 65 {
        meta["pack"]["min_format"] = json!(format);
        meta["pack"]["max_format"] = json!(format);
    }
    write_file(&pack.join("pack.mcmeta"), serde_json::to_string_pretty(&meta).unwrap_or_default().as_bytes())?;
    let mods: Vec<Value> = scan.sources.iter().filter(|s| s.id.starts_with("mod:")).map(|s| json!({"id": s.mod_id, "name": s.title, "version": s.version})).collect();
    let notice = json!({
        "generator": "VORDA Студия · Перевод",
        "license": "personal-use",
        "note": "Перевод текстов модов для личной игры. Тексты принадлежат авторам модов: не публикуй этот пак отдельно и не включай его в выпуск сборки без их разрешения. Квесты — тексты автора сборки.",
        "minecraft": minecraft,
        "mods": mods,
        "at": util::iso_now(),
    });
    write_file(&pack.join("vorda-studio.json"), serde_json::to_string_pretty(&notice).unwrap_or_default().as_bytes())?;
    let legacy = scan.legacy;
    let lang_file = if sources::minor_of(&minecraft) < 11 { "ru_RU.lang" } else if legacy { "ru_ru.lang" } else { "ru_ru.json" };
    for (ns, words) in &lang {
        cancel.check()?;
        let path = pack.join("assets").join(ns).join("lang").join(lang_file);
        let bytes = if legacy {
            words.iter().map(|(k, v)| format!("{k}={}\n", v.replace('\n', "\\n"))).collect::<String>().into_bytes()
        } else {
            serde_json::to_vec_pretty(words).map_err(|e| e.to_string())?
        };
        write_file(&path, &bytes)?;
    }
    for doc in &scan.books {
        let prefix = format!("{}/{}/{}#", doc.ns, doc.book, doc.rel);
        let mut out = doc.ru.clone().unwrap_or_else(|| doc.en.clone());
        let mut any = false;
        let mut fields = Vec::new();
        sources::book_fields(&doc.en, "", &mut fields, 0);
        for (path, _) in fields {
            if let Some(ru) = book_ru.get(&format!("{prefix}{path}")) {
                any |= sources::set_at(&mut out, &path, ru);
            }
        }
        if any {
            let path = pack.join("assets").join(&doc.ns).join("patchouli_books").join(&doc.book).join("ru_ru").join(util::safe_relative(&doc.rel).ok_or("Неверный путь книги.")?);
            write_file(&path, &serde_json::to_vec_pretty(&out).map_err(|e| e.to_string())?)?;
        }
    }
    changed.push(format!("resourcepacks/{PACK_DIR}"));

    // 2. Квесты.
    let qbase = sources::quests_dir(dir);
    match &scan.quests {
        Quests::Lang { lists } if !quest_ru.is_empty() => {
            let path = qbase.join("lang").join("ru_ru.snbt");
            remember(dir, &mut applied, &path)?;
            let mut entries: BTreeMap<String, (String, bool)> = BTreeMap::new();
            if let Some(v) = fs::read_to_string(&path).ok().and_then(|t| crate::guide::parse_snbt(&t)) {
                let mut flat = Vec::new();
                sources::flatten_ftb(&v, "", &mut flat, 0);
                for (k, t, list) in flat {
                    entries.insert(k, (t, list));
                }
            }
            for (key, (_, ru)) in &quest_ru {
                entries.insert(key.clone(), (ru.clone(), lists.get(key).copied().unwrap_or(false)));
            }
            write_file(&path, ftb_lang_text(&entries).as_bytes())?;
            changed.push(rel(dir, &path));
        }
        Quests::Inline { files } if !quest_ru.is_empty() => {
            for f in files {
                let mut wanted: HashMap<usize, (String, String)> = HashMap::new();
                for (i, _) in f.spans.iter().enumerate() {
                    if let Some(pair) = quest_ru.get(&format!("{}#{i}", f.rel)) {
                        wanted.insert(i, pair.clone());
                    }
                }
                if wanted.is_empty() {
                    continue;
                }
                let path = qbase.join(util::safe_relative(&f.rel).ok_or("Неверный путь квеста.")?);
                let Ok(text) = fs::read_to_string(&path) else { continue };
                let (next, n) = replace_spans(&text, &wanted);
                if n > 0 {
                    remember(dir, &mut applied, &path)?;
                    util::atomic_write(&path, next.as_bytes())?;
                    changed.push(rel(dir, &path));
                }
            }
        }
        _ => {}
    }

    // 3. options.txt и файлы «настроек по умолчанию»: пак включён, язык русский.
    let options = dir.join("options.txt");
    let text = fs::read_to_string(&options).unwrap_or_default();
    let (next, lang_before, was_on) = options_with_pack(&text, &minecraft);
    if first {
        applied.lang_before.insert("options.txt".into(), lang_before);
        applied.pack_was_on = was_on;
    }
    if next != text {
        util::atomic_write(&options, next.as_bytes())?;
        changed.push("options.txt".into());
    }
    for r in DEFAULT_OPTIONS {
        let path = dir.join(r);
        let Ok(text) = fs::read_to_string(&path) else { continue };
        let before = text.lines().find_map(|l| l.strip_prefix("lang:").map(str::to_owned));
        if before.as_deref().is_some_and(|c| c.to_ascii_lowercase().starts_with("en_")) {
            let next: String = text.lines().map(|l| if l.starts_with("lang:") { format!("lang:{}\n", lang_code(&minecraft)) } else { format!("{l}\n") }).collect();
            if !applied.lang_before.contains_key(*r) {
                applied.lang_before.insert((*r).to_string(), before);
            }
            util::atomic_write(&path, next.as_bytes())?;
            changed.push((*r).to_string());
        }
    }

    applied.at = util::iso_now();
    applied.lines = count;
    for c in &changed {
        if !applied.changed.contains(c) {
            applied.changed.push(c.clone());
        }
    }
    util::write_json(&state_dir(dir).join("applied.json"), &applied)?;
    packtools::finish(dir, KIND);
    scans().lock().unwrap_or_else(|e| e.into_inner()).remove(dir);
    Ok(ApplyReport { snapshot_id: applied.snapshot_id.clone(), lines: count, changed, pack: format!("resourcepacks/{PACK_DIR}") })
}

fn write_file(path: &Path, bytes: &[u8]) -> Res<()> {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).map_err(|e| format!("Не удалось создать папку {} ({e}).", p.display()))?;
    }
    util::atomic_write(path, bytes)
}

/// «Вернуть как было»: точечно, без отката всей сборки к снимку. Работа автора (переводы) остаётся — её можно
/// поставить снова.
pub fn undo(dir: &Path) -> Res<String> {
    let applied = read_applied(dir).ok_or("Перевод в сборку не ставился — откатывать нечего.")?;
    let minecraft = minecraft_of(dir)?;
    for r in &applied.created {
        let Some(relp) = util::safe_relative(r) else { continue };
        let path = dir.join(relp);
        if util::real_dir(&path) {
            util::remove_dir_all_retry(&path).map_err(|e| format!("Не удалось убрать {r} ({e}). Закрой игру."))?;
        } else if path.is_file() {
            fs::remove_file(&path).map_err(|e| format!("Не удалось убрать {r} ({e}). Закрой игру."))?;
        }
    }
    for r in &applied.backed_up {
        let Some(relp) = util::safe_relative(r) else { continue };
        let from = state_dir(dir).join("backup").join(&relp);
        if from.is_file() {
            fs::copy(&from, dir.join(&relp)).map_err(|e| format!("Не удалось вернуть {r} ({e}). Закрой игру."))?;
        }
    }
    let options = dir.join("options.txt");
    if let Ok(text) = fs::read_to_string(&options) {
        let before = applied.lang_before.get("options.txt").cloned().flatten();
        let next = options_without_pack(&text, &minecraft, before.as_deref(), applied.pack_was_on);
        if next != text {
            util::atomic_write(&options, next.as_bytes())?;
        }
    }
    for r in DEFAULT_OPTIONS {
        let Some(Some(before)) = applied.lang_before.get(*r) else { continue };
        let path = dir.join(r);
        let Ok(text) = fs::read_to_string(&path) else { continue };
        let ours = format!("lang:{}", lang_code(&minecraft));
        let next: String = text.lines().map(|l| if l == ours { format!("lang:{before}\n") } else { format!("{l}\n") }).collect();
        util::atomic_write(&path, next.as_bytes())?;
    }
    let _ = util::remove_dir_all_retry(&state_dir(dir).join("backup"));
    let _ = fs::remove_file(state_dir(dir).join("applied.json"));
    scans().lock().unwrap_or_else(|e| e.into_inner()).remove(dir);
    Ok(applied.snapshot_id)
}

/// Короткая сводка для кнопки игрока в карточке: сколько строк на английском (без книг и квестов — их тоже
/// переведём, но кнопку показываем по названиям и подсказкам).
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub total: usize,
    pub english: usize,
    pub percent_english: u32,
    pub applied: bool,
    pub minutes: u32,
}

pub fn summary(report: &Report) -> Summary {
    let total = report.counts.total;
    let english = report.counts.none;
    Summary {
        total,
        english,
        percent_english: if total == 0 { 0 } else { ((english * 100) as f64 / total as f64).round() as u32 },
        applied: report.applied.is_some(),
        minutes: report.estimate.minutes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(src: usize, kind: Kind, key: &str, en: &str, ru: Option<(&str, bool)>) -> RawLine {
        RawLine { src, kind, key: key.into(), ns: "x".into(), en: en.into(), ru: ru.map(|(r, o)| (r.into(), o)) }
    }

    fn sample() -> Scan {
        let mut s = Scan { minecraft: "1.21.1".into(), ..Scan::default() };
        s.sources.push(Source { id: "mod:x.jar".into(), title: "X".into(), kind: Kind::Lang, version: Some("1.0".into()), mod_id: Some("x".into()), note: None });
        s.sources.push(Source { id: "quests".into(), title: "Квесты".into(), kind: Kind::Quest, version: None, mod_id: None, note: None });
        s.lines.push(line(0, Kind::Lang, "block.x.gear", "Copper Gear", None));
        s.lines.push(line(0, Kind::Lang, "block.x.gear2", "Copper Gear", None));
        s.lines.push(line(0, Kind::Lang, "item.x.ingot", "Iron Ingot", None));
        s.lines.push(line(0, Kind::Lang, "item.x.own", "Mana Jar", Some(("Банка маны", true))));
        s.lines.push(line(0, Kind::Lang, "item.x.num", "100", None));
        s.lines.push(line(1, Kind::Quest, "quest.A.title", "Get &airon", None));
        s.game.insert("Iron Ingot".into(), "Железный слиток".into());
        s
    }

    #[test]
    fn duo_put_get_and_changes_since_mark() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let s = sample();
        let ids: Vec<String> = duo_ids(&s).collect();
        assert_eq!(ids.len(), s.lines.len());
        assert_eq!(ids[0], line_id(&s, &s.lines[0]));
        let gear = line_id(&s, &s.lines[0]);
        let quest = line_id(&s, &s.lines[5]);
        assert!(gear.contains('\u{1f}'));
        // своя правка редактором → видна в пакете с нуля
        edit(&s, dir, &[Edit { id: gear.clone(), ru: Some("Медная шестерня".into()), ok: Some(false) }]).unwrap();
        let first = duo_changed_since(dir, 0);
        assert_eq!(first.lines, vec![(gear.clone(), Some(DuoLine { ru: "Медная шестерня".into(), ok: false, o: "manual".into() }))]);
        assert!(first.mark > 0);
        assert!(duo_changed_since(dir, first.mark).lines.is_empty(), "после отметки — пусто");

        // пакет друга: перевод VORDA AI в квест (origin сохраняется), чужой id пропускается, пустой текст не пишется
        let ai = DuoLine { ru: "Добудь &aжелезо".into(), ok: false, o: "ai".into() };
        let n = duo_put(&s, dir, &[(quest.clone(), Some(ai.clone())), ("mod:nope.jar\u{1f}k".into(), Some(ai.clone())), (gear.clone(), Some(DuoLine { ru: "  ".into(), ok: true, o: "evil".into() }))]).unwrap();
        assert_eq!(n, 2, "квест записан, шестерня убрана пустым текстом");
        let now = duo_get(dir, &[quest.clone(), gear.clone()]);
        assert_eq!(now[&quest], Some(ai.clone()));
        assert_eq!(now[&gear], None);
        let since = duo_changed_since(dir, first.mark);
        assert_eq!(since.lines.len(), 2);
        assert!(since.lines.contains(&(gear.clone(), None)), "убранная строка — None");
        assert!(since.lines.contains(&(quest.clone(), Some(ai.clone()))));

        // принять перевод: тот же текст, ok=true — меняется только отметка и время
        duo_put(&s, dir, &[(quest.clone(), Some(DuoLine { ok: true, ..ai.clone() }))]).unwrap();
        let after = duo_changed_since(dir, since.mark);
        assert_eq!(after.lines, vec![(quest.clone(), Some(DuoLine { ok: true, ..ai.clone() }))]);
        // неизвестное происхождение — «manual»; строка вернулась — отметка «убрана» снята
        duo_put(&s, dir, &[(gear.clone(), Some(DuoLine { ru: "Шестерня".into(), ok: false, o: "evil".into() }))]).unwrap();
        assert_eq!(duo_get(dir, &[gear.clone()])[&gear].as_ref().unwrap().o, "manual");
        assert!(!read_work(dir).gone.contains_key(&gear));
        // видно в rows как своя правка
        let page = rows(&s, dir, &RowQuery { filter: "all".into(), limit: 50, ..RowQuery::default() });
        assert!(page.rows.iter().any(|r| r.id == quest && r.origin == "ai" && r.ok));
        assert_eq!(duo_lines(dir).len(), 2);
    }

    #[test]
    fn stamp_keeps_time_of_untouched_lines_and_bounds_tombstones() {
        let item = |ru: &str| Item { h: "h".into(), ru: ru.into(), o: "ai".into(), ok: false, t: 5 };
        let before: BTreeMap<String, Item> = [("a".to_string(), item("А")), ("b".to_string(), item("Б"))].into();
        let mut work = Work { items: [("a".to_string(), item("А")), ("c".to_string(), item("В"))].into(), ..Work::default() };
        stamp(&before, &mut work, 9);
        assert_eq!(work.items["a"].t, 5, "не менялась — время прежнее");
        assert_eq!(work.items["c"].t, 9);
        assert_eq!(work.gone.get("b"), Some(&9));
        let mut many = Work::default();
        let old: BTreeMap<String, Item> = (0..GONE_KEEP + 10).map(|i| (format!("k{i}"), item("x"))).collect();
        stamp(&old, &mut many, 1);
        assert_eq!(many.gone.len(), GONE_KEEP);
        assert!(now_ms() < now_ms(), "время строго растёт");
    }

    #[test]
    fn effective_origins_and_stale_translations() {
        let s = sample();
        let g = &s.game;
        assert_eq!(effective(&s.lines[3], None, g).origin, "mod");
        assert_eq!(effective(&s.lines[2], None, g).origin, "game");
        assert_eq!(effective(&s.lines[4], None, g).origin, "same");
        assert_eq!(effective(&s.lines[0], None, g).origin, "none");
        let fresh = Item { h: fmt::hash("Copper Gear"), ru: "Медная шестерня".into(), o: "ai".into(), ok: false, t: 0 };
        assert_eq!(effective(&s.lines[0], Some(&fresh), g).origin, "ai");
        let stale = Item { h: fmt::hash("Old text"), ..fresh.clone() };
        assert_eq!(effective(&s.lines[0], Some(&stale), g).origin, "none", "текст мода изменился — перевод устарел");
        let manual = Item { h: fmt::hash("Mana Jar"), ru: "Сосуд маны".into(), o: "manual".into(), ok: true, t: 0 };
        let e = effective(&s.lines[3], Some(&manual), g);
        assert_eq!((e.origin, e.ru.as_deref(), e.ok), ("manual", Some("Сосуд маны"), true), "правка автора поверх перевода мода");
        let bad = Item { h: fmt::hash("Get &airon"), ru: "Добудь железо".into(), o: "manual".into(), ok: false, t: 0 };
        assert_eq!(effective(&s.lines[5], Some(&bad), g).problem.as_deref(), Some("нет &a"));
    }

    #[test]
    fn pending_dedupes_texts_and_batches_by_kind() {
        let s = sample();
        let p = pending(&s, &Work::default(), &RunOptions::default());
        let texts: Vec<&str> = p.iter().map(|x| x.0.as_str()).collect();
        assert_eq!(texts, vec!["Copper Gear", "Get &airon"], "одинаковый текст — один раз; словарь и числа — без ИИ");
        assert_eq!(p[0].2.len(), 2);
        let b = batches(&p);
        assert_eq!(b, vec![vec![0], vec![1]], "квесты — отдельной пачкой");
        let many: Vec<(String, Kind, Vec<String>)> = (0..250).map(|i| (format!("Line {i}"), Kind::Lang, vec![i.to_string()])).collect();
        assert_eq!(batches(&many).iter().map(Vec::len).collect::<Vec<_>>(), vec![120, 120, 10]);
        assert_eq!(estimate_minutes(0), 0);
        assert!(estimate_minutes(12_000) >= 10);
    }

    #[test]
    fn accept_requires_the_same_codes() {
        assert_eq!(accept("Energy: %s FE", Kind::Lang, "Энергия: %s FE").as_deref(), Some("Энергия: %s FE"));
        assert!(accept("Energy: %s FE", Kind::Lang, "Энергия").is_none());
        assert!(accept("Text", Kind::Lang, "  ").is_none());
    }

    #[test]
    fn options_get_our_pack_and_russian_and_lose_them_on_undo() {
        let before = "version:3955\nlang:en_us\nresourcePacks:[\"vanilla\",\"file/Author.zip\"]\nincompatibleResourcePacks:[\"file/vorda_studio_ru\"]\nfov:0.0\n";
        let (next, lang, was_on) = options_with_pack(before, "1.21.1");
        assert_eq!(lang.as_deref(), Some("en_us"));
        assert!(!was_on);
        assert!(next.contains("resourcePacks:[\"vanilla\",\"file/Author.zip\",\"file/vorda_studio_ru\"]"));
        assert!(next.contains("incompatibleResourcePacks:[]"));
        assert!(next.contains("lang:ru_ru") && !next.contains("lang:en_us"));
        let back = options_without_pack(&next, "1.21.1", lang.as_deref(), was_on);
        assert!(back.contains("resourcePacks:[\"vanilla\",\"file/Author.zip\"]"));
        assert!(back.contains("lang:en_us") && back.contains("fov:0.0"));
        // игрок выбрал немецкий — не трогаем
        let (de, _, _) = options_with_pack("lang:de_de\n", "1.21.1");
        assert!(de.contains("lang:de_de") && de.contains("file/vorda_studio_ru"));
        // 1.12.2: без file/ и без vanilla
        let (old, _, _) = options_with_pack("", "1.12.2");
        assert!(old.contains("resourcePacks:[\"vorda_studio_ru\"]") && old.contains("lang:ru_ru"));
        assert_eq!(lang_code("1.7.10"), "ru_RU");
    }

    #[test]
    fn quest_files_written_and_replaced_in_place() {
        let mut e = BTreeMap::new();
        e.insert("quest.1B.quest_desc".to_string(), ("Строка А\nСтрока Б".to_string(), true));
        e.insert("chapter.0A.title".to_string(), ("Начало \"игры\"".to_string(), false));
        let text = ftb_lang_text(&e);
        assert_eq!(text, "{\n\tchapter.0A.title: \"Начало \\\"игры\\\"\"\n\tquest.1B.quest_desc: [\n\t\t\"Строка А\"\n\t\t\"Строка Б\"\n\t]\n}\n");
        let parsed = crate::guide::parse_snbt(&text).expect("наш файл читается тем же SNBT");
        assert_eq!(parsed["chapter.0A.title"], "Начало \"игры\"");

        let chapter = "{\n\ttitle: \"Start\"\n\tquests: [{ description: [\"Craft it\", \"{@pagebreak}\"], subtitle: \"Easy\" }]\n}";
        let mut ru = HashMap::new();
        ru.insert(0, ("Start".to_string(), "Начало".to_string()));
        ru.insert(2, ("Easy".to_string(), "Легко".to_string()));
        ru.insert(1, ("Changed by author".to_string(), "Сделай".to_string()));
        let (out, n) = replace_spans(chapter, &ru);
        assert_eq!(n, 2, "строку, которую автор уже поменял, не трогаем");
        assert_eq!(out, "{\n\ttitle: \"Начало\"\n\tquests: [{ description: [\"Craft it\", \"{@pagebreak}\"], subtitle: \"Легко\" }]\n}");
    }

    #[test]
    fn apply_writes_pack_and_undo_brings_files_back() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("pack");
        let root = tmp.path().join("mc");
        fs::create_dir_all(dir.join("mods")).unwrap();
        fs::create_dir_all(dir.join("config/ftbquests/quests/lang")).unwrap();
        fs::write(dir.join(crate::library::MANIFEST), r#"{"minecraft":"1.21.1","loader":"neoforge"}"#).unwrap();
        fs::write(dir.join("config/ftbquests/quests/lang/en_us.snbt"), "{\n\tquest.A.title: \"Iron age\"\n}\n").unwrap();
        fs::write(dir.join("options.txt"), "lang:en_us\nresourcePacks:[\"vanilla\"]\n").unwrap();
        // kubejs/assets — источник lang без JAR
        fs::create_dir_all(dir.join("kubejs/assets/kubejs/lang")).unwrap();
        fs::write(dir.join("kubejs/assets/kubejs/lang/en_us.json"), r#"{"item.kubejs.dust":"Star Dust","item.kubejs.n":"42"}"#).unwrap();
        let s = scan(&root, &dir, &Cancel::new()).unwrap();
        let rep = report(&s, &dir);
        assert_eq!(rep.counts.total, 3);
        assert_eq!(rep.counts.none, 2, "Star Dust и квест");
        assert_eq!(rep.quests, "lang");
        let ids: Vec<String> = s.lines.iter().filter(|l| l.en != "42").map(|l| line_id(&s, l)).collect();
        let edits: Vec<Edit> = ids.iter().map(|id| Edit { id: id.clone(), ru: Some(if id.contains("quest") { "Железный век".into() } else { "Звёздная пыль".into() }), ok: Some(true) }).collect();
        assert_eq!(edit(&s, &dir, &edits).unwrap(), 2);
        let page = rows(&s, &dir, &RowQuery { filter: "manual".into(), limit: 50, ..RowQuery::default() });
        assert_eq!(page.total, 2);
        assert_eq!(page.filters["none"], 0);

        let out = apply(&root, &dir, &Cancel::new()).unwrap();
        assert_eq!(out.lines, 2);
        let lang: Value = serde_json::from_slice(&fs::read(dir.join("resourcepacks/vorda_studio_ru/assets/kubejs/lang/ru_ru.json")).unwrap()).unwrap();
        assert_eq!(lang["item.kubejs.dust"], "Звёздная пыль");
        assert!(lang.get("item.kubejs.n").is_none(), "число без перевода в пак не идёт");
        let quests = fs::read_to_string(dir.join("config/ftbquests/quests/lang/ru_ru.snbt")).unwrap();
        assert!(quests.contains("quest.A.title: \"Железный век\""));
        let opts = fs::read_to_string(dir.join("options.txt")).unwrap();
        assert!(opts.contains("file/vorda_studio_ru") && opts.contains("lang:ru_ru"));
        assert!(dir.join("resourcepacks/vorda_studio_ru/vorda-studio.json").is_file());

        undo(&dir).unwrap();
        assert!(!dir.join("resourcepacks/vorda_studio_ru").exists());
        assert!(!dir.join("config/ftbquests/quests/lang/ru_ru.snbt").exists(), "файла не было — откат его убрал");
        let opts = fs::read_to_string(dir.join("options.txt")).unwrap();
        assert_eq!(opts, "lang:en_us\nresourcePacks:[\"vanilla\"]\n");
        // работа автора осталась
        assert_eq!(rows(&s, &dir, &RowQuery { filter: "manual".into(), limit: 5, ..RowQuery::default() }).total, 2);
    }
}
