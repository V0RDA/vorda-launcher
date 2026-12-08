//! Студия сборки, модуль «Квесты и достижения» (docs/handoff/studio-quests.md).
//! Книга FTB Quests (`config/ftbquests`): чтение всех версий, запись 1.12, 1.16.5–1.21+ и 26.x без потерь (`studio_quests/`).
//! Свои достижения — датапак `vorda_studio` (KubeJS → `kubejs/data`, иначе — в каждый мир). Черновик главы по рецептам
//! мода — из данных модуля «Рецепты и баланс». Перед первой записью — снимок «Машины времени» и точные копии всего,
//! что перезаписываем: откат одним кликом. Пишем только внутри папки сборки.
mod adv;
mod assets;
mod book;
mod draft;
mod icons;
mod json;
mod legacy;
mod reg;
mod snbt;
mod theme;
#[cfg(test)]
mod tests;

use crate::util::{self, Cancel, Res};
use crate::{content, library, packtools, studio_recipes, Core};
use book::Book;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use snbt::Node;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use tauri::State;

type CoreState<'a> = State<'a, Arc<Core>>;

const KIND: &str = "studio-quests";
const UNDO_DIR: &str = ".vorda/studio-quests-undo";
const ADV_LEDGER: &str = "config/vorda_studio_advancements.json";
/// Папка датапака достижений в мирах (отдельно от датапака «Рецептов» — у каждого модуля свой откат).
const ADV_PACK: &str = "vorda_studio_advancements";
/// Откат копит правки 2 часа, потом начинается новый (как «Откатить всё» в packtools).
const UNDO_CHAIN_MS: u64 = 2 * 3600 * 1000;

// ---------------------------------------------------------------------------------------------
// Мост JSON: serde_json ⇄ узлы ядра
// ---------------------------------------------------------------------------------------------

fn to_node(v: &Value) -> Res<Node> {
    json::parse(&serde_json::to_string(v).map_err(|e| e.to_string())?)
}

fn to_value(n: &Node) -> Res<Value> {
    serde_json::from_str(&json::write(n)).map_err(|e| format!("Внутренняя ошибка ответа ({e})."))
}

fn pack_info(dir: &Path) -> Res<(String, String)> {
    let manifest = library::read_manifest(dir)?;
    let mc = manifest
        .get("minecraft")
        .and_then(Value::as_str)
        .ok_or("В сборке не указана версия Minecraft.")?
        .to_string();
    let loader = crate::runtime::parse_loader_spec(manifest.get("loader").and_then(Value::as_str))?
        .map(|(k, _)| k.id().to_string())
        .unwrap_or_default();
    Ok((mc, loader))
}

// ---------------------------------------------------------------------------------------------
// Моды и пространства имён предметов (для проверки «предмет из мода, которого нет»)
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModInfo {
    pub id: String,
    pub name: String,
}

fn mods(dir: &Path) -> Vec<(ModInfo, PathBuf)> {
    content::mods_index(dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|m| m.enabled)
        .filter_map(|m| {
            let jar = dir.join("mods").join(&m.file);
            m.mod_id.clone().map(|id| {
                (
                    ModInfo {
                        id,
                        name: m.name.clone(),
                    },
                    jar,
                )
            })
        })
        .collect()
}

/// Пространства имён `assets/<ns>/` и `data/<ns>/` внутри JAR (в одном JAR бывает несколько модов). Кэш по размеру и дате.
fn jar_namespaces(jar: &Path) -> Vec<String> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, (u64, u64, Vec<String>)>>> = OnceLock::new();
    let meta = match fs::metadata(jar) {
        Ok(m) => m,
        Err(_) => return Vec::new(),
    };
    let key = (
        meta.len(),
        meta.modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0),
    );
    let cache = CACHE.get_or_init(Default::default);
    if let Some((s, t, v)) = cache.lock().ok().and_then(|c| c.get(jar).cloned()) {
        if (s, t) == key {
            return v;
        }
    }
    let mut out = BTreeSet::new();
    if let Ok(f) = fs::File::open(jar) {
        if let Ok(zip) = zip::ZipArchive::new(std::io::BufReader::new(f)) {
            for name in zip.file_names() {
                let mut parts = name.split('/');
                if let (Some("assets" | "data"), Some(ns), Some(_)) =
                    (parts.next(), parts.next(), parts.next())
                {
                    if !ns.is_empty()
                        && ns.len() <= 64
                        && ns.bytes().all(|b| {
                            b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-.".contains(&b)
                        })
                    {
                        out.insert(ns.to_string());
                    }
                }
            }
        }
    }
    let v: Vec<String> = out.into_iter().collect();
    if let Ok(mut c) = cache.lock() {
        c.insert(jar.to_path_buf(), (key.0, key.1, v.clone()));
    }
    v
}

fn namespaces(dir: &Path, mods: &[(ModInfo, PathBuf)]) -> Vec<String> {
    let mut ns: BTreeSet<String> = ["minecraft", "c", "forge", "neoforge", "fabric", "ftbquests"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    for (m, jar) in mods {
        ns.insert(m.id.clone());
        ns.extend(jar_namespaces(jar));
    }
    // предметы, созданные скриптами KubeJS, и ресурсы из kubejs/assets
    if dir.join("kubejs").is_dir() {
        ns.insert("kubejs".into());
        for sub in ["kubejs/assets", "kubejs/data"] {
            if let Ok(rd) = fs::read_dir(dir.join(sub)) {
                ns.extend(
                    rd.flatten()
                        .filter(|e| e.path().is_dir())
                        .map(|e| e.file_name().to_string_lossy().into_owned()),
                );
            }
        }
    }
    ns.into_iter().collect()
}

// ---------------------------------------------------------------------------------------------
// Откат: снимок «Машины времени» + точные копии каждого файла до первой правки
// ---------------------------------------------------------------------------------------------

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct UndoState {
    at: String,
    snapshot_id: String,
    entries: Vec<UndoEntry>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct UndoEntry {
    path: String,
    existed: bool,
    copy: String,
}

fn undo_state(dir: &Path) -> Option<UndoState> {
    util::read_json::<UndoState>(&dir.join(UNDO_DIR).join("undo.json"), 4 << 20)
        .ok()
        .flatten()
}

/// Путь внутри сборки без ссылок и выходов наружу.
fn safe_path(dir: &Path, rel: &str) -> Res<PathBuf> {
    if rel.is_empty()
        || rel.contains('\\')
        || rel.contains(':')
        || rel
            .split('/')
            .any(|p| p.is_empty() || p == "." || p == "..")
    {
        return Err(format!("Недопустимый путь {rel}."));
    }
    let p = dir.join(rel);
    let mut cur = dir.to_path_buf();
    for part in rel.split('/') {
        cur.push(part);
        if let Ok(m) = fs::symlink_metadata(&cur) {
            if util::is_link(&m) {
                return Err(format!("{rel}: путь ведёт по ссылке — не трогаю."));
            }
        }
    }
    Ok(p)
}

/// Перед записью: снимок (раз в цепочку правок) и копии файлов, которые ещё не сохраняли. Возвращает id снимка.
fn remember(dir: &Path, rels: &[String], cancel: &Cancel) -> Res<String> {
    let undo_dir = dir.join(UNDO_DIR);
    let mut state = undo_state(dir).filter(|s| {
        util::ms_from_iso(&s.at)
            .is_some_and(|at| util::time_ms().saturating_sub(at) < UNDO_CHAIN_MS)
    });
    if state.is_none() {
        let _ = util::remove_dir_all_retry(&undo_dir);
        let snapshot_id = packtools::begin(
            dir,
            KIND,
            "Студия: квесты и достижения — до изменений",
            cancel,
        )?;
        state = Some(UndoState {
            at: util::iso_now(),
            snapshot_id,
            entries: Vec::new(),
        });
    }
    let mut state = state.unwrap_or_default();
    fs::create_dir_all(undo_dir.join("files"))
        .map_err(|e| format!("Не удалось подготовить откат ({e})."))?;
    for rel in rels {
        if state.entries.iter().any(|e| &e.path == rel) {
            continue;
        }
        let path = safe_path(dir, rel)?;
        let existed = util::real_file(&path);
        let copy = format!("{}.bin", state.entries.len());
        if existed {
            fs::copy(&path, undo_dir.join("files").join(&copy))
                .map_err(|e| format!("Не удалось сохранить копию {rel} ({e})."))?;
        }
        state.entries.push(UndoEntry {
            path: rel.clone(),
            existed,
            copy,
        });
    }
    util::write_json(&undo_dir.join("undo.json"), &state)?;
    Ok(state.snapshot_id)
}

fn prune_empty(dir: &Path, file: &Path) {
    let mut cur = file.parent().map(Path::to_path_buf);
    while let Some(d) = cur {
        if d == dir || !d.starts_with(dir) || fs::remove_dir(&d).is_err() {
            break;
        }
        cur = d.parent().map(Path::to_path_buf);
    }
}

pub fn undo(dir: &Path) -> Res<Vec<String>> {
    let undo_dir = dir.join(UNDO_DIR);
    let state =
        undo_state(dir).ok_or("Откатывать нечего: Студия ещё ничего не меняла в квестах.")?;
    let mut restored = Vec::new();
    for en in &state.entries {
        let path = safe_path(dir, &en.path)?;
        if en.existed {
            let bytes = fs::read(undo_dir.join("files").join(&en.copy)).map_err(|e| {
                format!(
                    "Копия {} потерялась ({e}). Восстанови снимок «Машины времени».",
                    en.path
                )
            })?;
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            util::atomic_write(&path, &bytes)?;
        } else if util::real_file(&path) {
            fs::remove_file(&path)
                .map_err(|e| format!("Не удалось убрать {} ({e}). Закрой игру.", en.path))?;
            prune_empty(dir, &path);
        }
        restored.push(en.path.clone());
    }
    let _ = util::remove_dir_all_retry(&undo_dir);
    Ok(restored)
}

// ---------------------------------------------------------------------------------------------
// Книга квестов
// ---------------------------------------------------------------------------------------------

/// Пустая книга для сборки, где FTB Quests есть, а книги ещё нет.
fn empty_book(mc: &str) -> Vec<(String, String)> {
    let v = adv::ver(mc);
    let base = "config/ftbquests/quests";
    if v >= (26, 0, 0) {
        return vec![
            (
                format!("{base}/data.json5"),
                "{\n  version: 13,\n  default_quest_shape: \"circle\",\n  grid_scale: 0.5,\n}\n"
                    .into(),
            ),
            (
                format!("{base}/chapter_groups.json5"),
                "{\n  chapter_groups: [\n  ],\n}\n".into(),
            ),
            (format!("{base}/lang/en_us/chapter.json5"), "{\n}\n".into()),
        ];
    }
    let mut out = vec![
        (
            format!("{base}/data.snbt"),
            "{\n\tdefault_quest_shape: \"circle\"\n\tgrid_scale: 0.5d\n\tversion: 13\n}\n".into(),
        ),
        (
            format!("{base}/chapter_groups.snbt"),
            "{\n\tchapter_groups: [ ]\n}\n".into(),
        ),
    ];
    if v >= (1, 21, 0) {
        out.push((format!("{base}/lang/en_us/chapter.snbt"), "{ }\n".into()));
    }
    out
}

fn has_ftbquests(mods: &[(ModInfo, PathBuf)]) -> bool {
    mods.iter().any(|(m, _)| m.id == "ftbquests")
}

pub fn load(layout: &crate::runtime::Layout, slug: &str, lang: Option<&str>) -> Res<Value> {
    let dir = library::instance_dir(layout, slug)?;
    let (mc, loader) = pack_info(&dir)?;
    let ms = mods(&dir);
    let ns = namespaces(&dir, &ms);
    // книги нет — null (интерфейс предложит создать); книга есть, но не читается — понятная ошибка
    let mut book_error = String::new();
    let book = if book::locate(&dir).is_none() {
        None
    } else {
        match Book::load(&dir) {
            Ok(b) => {
                let langs = b.languages();
                let pick = lang
                    .filter(|l| !l.is_empty())
                    .map(String::from)
                    .unwrap_or_else(|| {
                        if langs.iter().any(|l| l == "ru_ru") {
                            "ru_ru".into()
                        } else {
                            "en_us".into()
                        }
                    });
                Some(b.model(&pick))
            }
            Err(e) => {
                book_error = e;
                None
            }
        }
    };
    let undo = undo_state(&dir);
    let mut o = json::obj()
        .s("minecraft", &mc)
        .s("loader", &loader)
        .b("ftbInstalled", has_ftbquests(&ms))
        .strs("namespaces", &ns)
        .b("canUndo", undo.is_some())
        .s("undoAt", undo.as_ref().map(|u| u.at.as_str()).unwrap_or(""))
        .s("bookError", &book_error)
        .v("adv", adv_state(&dir, &mc, &ms)?)
        .v("theme", theme_state(&dir));
    o = match book {
        Some(b) => o.v("book", b),
        None => o.null("book"),
    };
    let mut v = to_value(&o.done())?;
    v["mods"] = serde_json::to_value(ms.iter().map(|m| m.0.clone()).collect::<Vec<_>>())
        .unwrap_or_default();
    Ok(v)
}

/// Где лежит своя тема Студии: (в KubeJS?, текст). Нет файла — None.
fn theme_file(dir: &Path) -> Option<(bool, String)> {
    [true, false]
        .into_iter()
        .find_map(|k| fs::read_to_string(dir.join(theme::rel(k))).ok().map(|t| (k, t)))
}

/// Оформление книги для интерфейса: свойства своей темы и куда она пишется.
fn theme_state(dir: &Path) -> Node {
    let file = theme_file(dir);
    let mut values = Node::compound();
    if let Some((_, t)) = &file {
        for (k, v) in theme::read(t) {
            values.set(&k, Node::str(&v));
        }
    }
    let kubejs = file.as_ref().map(|f| f.0).unwrap_or_else(|| dir.join("kubejs").is_dir());
    json::obj()
        .s("place", if kubejs { "kubejs/assets" } else { "resourcepacks/vorda_studio_icons" })
        .v("values", values)
        .done()
}

/// Что записать для темы из `model.theme.values`. Пусто — тема не менялась.
fn theme_writes(dir: &Path, mc: &str, model: &Node) -> Res<Vec<(String, Option<String>)>> {
    let Some(vals) = model.get("theme").and_then(|t| t.get("values")).filter(|v| v.is_compound()) else {
        return Ok(Vec::new());
    };
    let mut want = BTreeMap::new();
    for e in vals.entries() {
        want.insert(e.key.clone(), e.node.as_str().unwrap_or("").trim().to_string());
    }
    let file = theme_file(dir);
    let kubejs = file.as_ref().map(|f| f.0).unwrap_or_else(|| dir.join("kubejs").is_dir());
    let old = file.as_ref().map(|f| f.1.as_str());
    let new = theme::render(old, &want)?;
    if new.as_deref() == old || (new.is_none() && old.is_none()) {
        return Ok(Vec::new());
    }
    let options = fs::read_to_string(dir.join("options.txt")).ok();
    Ok(icons::plan_asset(kubejs, mc, "ftbquests/ftb_quests_theme.txt", new.map(String::into_bytes), options.as_deref())
        .into_iter()
        .map(|(r, b)| (r, b.map(|b| String::from_utf8_lossy(&b).into_owned())))
        .collect())
}

fn write_files(dir: &Path, writes: &[(String, Option<String>)], cancel: &Cancel) -> Res<String> {
    let blobs: Vec<(String, Option<Vec<u8>>)> = writes
        .iter()
        .map(|(r, t)| (r.clone(), t.as_ref().map(|t| t.as_bytes().to_vec())))
        .collect();
    write_blobs(dir, &blobs, cancel)
}

/// Запись любых файлов (текст и картинки) с копией каждого до первой правки.
fn write_blobs(dir: &Path, writes: &[(String, Option<Vec<u8>>)], cancel: &Cancel) -> Res<String> {
    let rels: Vec<String> = writes.iter().map(|w| w.0.clone()).collect();
    for r in &rels {
        safe_path(dir, r)?;
    }
    let snapshot = remember(dir, &rels, cancel)?;
    for (rel, text) in writes {
        cancel.check()?;
        let path = safe_path(dir, rel)?;
        match text {
            Some(t) => {
                if fs::read(&path).is_ok_and(|old| old == *t) {
                    continue;
                }
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|e| format!("Не удалось создать папку для {rel} ({e})."))?;
                }
                util::atomic_write(&path, t)?;
            }
            None => {
                if util::real_file(&path) {
                    fs::remove_file(&path)
                        .map_err(|e| format!("Не удалось удалить {rel} ({e}). Закрой игру."))?;
                    prune_empty(dir, &path);
                }
            }
        }
    }
    packtools::finish(dir, KIND);
    Ok(snapshot)
}

pub fn save(
    layout: &crate::runtime::Layout,
    slug: &str,
    model: &Value,
    cancel: &Cancel,
) -> Res<Value> {
    let dir = library::instance_dir(layout, slug)?;
    let model = to_node(model)?;
    let mut b = Book::load(&dir)?;
    let mut plan = b.apply(&model)?;
    // те же проверки путей, что и при записи книги
    for (rel, _) in &plan.writes {
        if !rel.starts_with(&b.base) {
            return Err(format!("Недопустимый путь {rel}."));
        }
    }
    let (mc, _) = pack_info(&dir)?;
    let theme = theme_writes(&dir, &mc, &model)?;
    if !theme.is_empty() {
        plan.changes.push("Оформление книги: фон и цвета".into());
        plan.writes.extend(theme);
    }
    if plan.writes.is_empty() {
        let mut r = book::plan_json(&plan);
        r.set("snapshotId", Node::str(""));
        return to_value(&r);
    }
    let snapshot = write_files(&dir, &plan.writes, cancel)?;
    let mut r = book::plan_json(&plan);
    r.set("snapshotId", Node::str(&snapshot));
    to_value(&r)
}

pub fn create_book(layout: &crate::runtime::Layout, slug: &str, cancel: &Cancel) -> Res<()> {
    let dir = library::instance_dir(layout, slug)?;
    if book::locate(&dir).is_some() {
        return Err("Книга квестов в сборке уже есть.".into());
    }
    let (mc, _) = pack_info(&dir)?;
    let writes: Vec<(String, Option<String>)> = empty_book(&mc)
        .into_iter()
        .map(|(r, t)| (r, Some(t)))
        .collect();
    write_files(&dir, &writes, cancel)?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Свои достижения
// ---------------------------------------------------------------------------------------------

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct AdvLedger {
    schema: u32,
    model: Value,
    target: String,
    files: Vec<String>,
    at: String,
}

fn worlds(dir: &Path) -> Vec<String> {
    let mut w: Vec<String> = fs::read_dir(dir.join("saves"))
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().join("level.dat").is_file())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| util::valid_file_name(n))
                .collect()
        })
        .unwrap_or_default();
    w.sort();
    w
}

/// Куда ставить датапак: KubeJS (во все миры сразу) → загрузчик глобальных датапаков → каждый мир.
fn adv_targets(dir: &Path, ms: &[(ModInfo, PathBuf)]) -> (bool, Option<String>, Vec<String>) {
    let has = |id: &str| ms.iter().any(|(m, _)| m.id == id);
    let global = if has("paxi") {
        Some("config/paxi/datapacks".to_string())
    } else if has("openloader") {
        Some("config/openloader/data".to_string())
    } else if has("globaldatapack") || has("global_packs") || has("globalpacks") {
        Some("global_packs/required_data".to_string())
    } else {
        None
    };
    (has("kubejs"), global, worlds(dir))
}

fn adv_state(dir: &Path, mc: &str, ms: &[(ModInfo, PathBuf)]) -> Res<Node> {
    let led: AdvLedger = util::read_json(&dir.join(ADV_LEDGER), 4 << 20)
        .ok()
        .flatten()
        .unwrap_or_default();
    let (kubejs, global, worlds) = adv_targets(dir, ms);
    let model = if led.model.is_null() {
        json::parse(r#"{"tabs":[]}"#)?
    } else {
        to_node(&led.model)?
    };
    Ok(json::obj()
        .v("model", model)
        .s("target", &led.target)
        .s("folder", adv::folder(mc))
        .b("supported", adv::supported(mc).is_ok())
        .b("kubejs", kubejs)
        .so("global", global.as_deref())
        .strs("worlds", &worlds)
        .strs("files", &led.files)
        .done())
}

/// Формат датапака из клиента игры (`version.json`), иначе — по таблице.
fn data_format(layout: &crate::runtime::Layout, mc: &str) -> u32 {
    let jar = layout
        .minecraft
        .join("versions")
        .join(mc)
        .join(format!("{mc}.jar"));
    let read = || -> Option<u32> {
        let f = fs::File::open(&jar).ok()?;
        let mut zip = zip::ZipArchive::new(std::io::BufReader::new(f)).ok()?;
        let mut s = String::new();
        std::io::Read::read_to_string(&mut zip.by_name("version.json").ok()?, &mut s).ok()?;
        let v: Value = serde_json::from_str(&s).ok()?;
        let pv = v.get("pack_version")?;
        pv.get("data")
            .or_else(|| pv.get("data_major"))
            .and_then(Value::as_u64)
            .map(|x| x as u32)
    };
    read().unwrap_or_else(|| adv::pack_format_fallback(mc))
}

pub fn adv_save(
    layout: &crate::runtime::Layout,
    slug: &str,
    model: &Value,
    target: &str,
    cancel: &Cancel,
) -> Res<Value> {
    let dir = library::instance_dir(layout, slug)?;
    let (mc, _) = pack_info(&dir)?;
    let ms = mods(&dir);
    let (kubejs, global, worlds) = adv_targets(&dir, &ms);
    let target = match target {
        "" | "auto" => {
            if kubejs {
                "kubejs"
            } else if global.is_some() {
                "global"
            } else {
                "worlds"
            }
        }
        t @ ("kubejs" | "global" | "worlds") => t,
        _ => return Err("Непонятно, куда записать достижения.".into()),
    };
    let node = to_node(model)?;
    let files = adv::build(&mc, &node, data_format(layout, &mc))?;
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    match target {
        "kubejs" => {
            if !kubejs {
                return Err("KubeJS в сборке нет — выбери «в мирах».".into());
            }
            for (p, t) in &files {
                if p.starts_with("data/") {
                    out.insert(format!("kubejs/{p}"), t.clone());
                }
            }
        }
        "global" => {
            let g =
                global.ok_or("Загрузчика глобальных датапаков в сборке нет — выбери «в мирах».")?;
            for (p, t) in &files {
                out.insert(format!("{g}/{ADV_PACK}/{p}"), t.clone());
            }
        }
        _ => {
            if worlds.is_empty() && !files.is_empty() {
                return Err("В сборке ещё нет миров. Создай мир или поставь KubeJS — датапак кладётся в папку мира.".into());
            }
            for w in &worlds {
                for (p, t) in &files {
                    out.insert(format!("saves/{w}/datapacks/{ADV_PACK}/{p}"), t.clone());
                }
            }
        }
    }
    let old: AdvLedger = util::read_json(&dir.join(ADV_LEDGER), 4 << 20)
        .ok()
        .flatten()
        .unwrap_or_default();
    let mut writes: Vec<(String, Option<String>)> = out
        .iter()
        .map(|(p, t)| (p.clone(), Some(t.clone())))
        .collect();
    for f in old.files.iter().filter(|f| !out.contains_key(*f)) {
        writes.push((f.clone(), None));
    }
    let ledger = AdvLedger {
        schema: 1,
        model: model.clone(),
        target: target.to_string(),
        files: out.keys().cloned().collect(),
        at: util::iso_now(),
    };
    writes.push((
        ADV_LEDGER.to_string(),
        Some(serde_json::to_string_pretty(&ledger).map_err(|e| e.to_string())? + "\n"),
    ));
    let snapshot = write_files(&dir, &writes, cancel)?;
    Ok(serde_json::json!({
        "target": target,
        "written": out.keys().collect::<Vec<_>>(),
        "removed": old.files.iter().filter(|f| !out.contains_key(*f)).collect::<Vec<_>>(),
        "snapshotId": snapshot,
    }))
}

// ---------------------------------------------------------------------------------------------
// Предметы, иконки, черновик главы — из данных модуля «Рецепты и баланс»
// ---------------------------------------------------------------------------------------------

pub fn items(
    layout: &crate::runtime::Layout,
    slug: &str,
    text: &str,
    filter: &str,
    offset: usize,
    limit: usize,
) -> Res<Value> {
    let q = studio_recipes::Query {
        what: "items".into(),
        text: text.into(),
        filter: filter.into(),
        offset,
        limit: limit.clamp(1, 300),
    };
    let page = studio_recipes::query(layout, slug, &q)?;
    serde_json::to_value(page).map_err(|e| e.to_string())
}

/// Названия предметов (русские, иначе английские) — для квестов без своего названия. Не больше 400 за раз.
pub fn names(
    layout: &crate::runtime::Layout,
    slug: &str,
    ids: &[String],
) -> Res<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    for id in ids.iter().take(400) {
        if out.contains_key(id) || !id.contains(':') {
            continue;
        }
        let q = studio_recipes::Query {
            what: "items".into(),
            text: id.clone(),
            filter: String::new(),
            offset: 0,
            limit: 300,
        };
        let page = studio_recipes::query(layout, slug, &q)?;
        for (k, v) in page.names {
            if ids.contains(&k) {
                out.insert(k, v);
            }
        }
    }
    Ok(out)
}

/// Иконки предметов (и свои картинки `vorda_studio:textures/studio/…`) — data URL. Кэш на диске сборки
/// (`.vorda/studio-icons/<отпечаток модов>/`): второе открытие не читает JAR. Пустой файл — «иконки нет».
pub fn icons(
    layout: &crate::runtime::Layout,
    slug: &str,
    ids: &[String],
) -> Res<BTreeMap<String, String>> {
    let dir = library::instance_dir(layout, slug)?;
    let mut out = BTreeMap::new();
    let mut need = Vec::new();
    let mut tex = Vec::new();
    for id in ids.iter().take(400) {
        if id == "list:fonts" {
            let mut src = sources(layout, &dir);
            out.insert(id.clone(), format!("data:application/json;base64,{}", crate::museum::base64(&assets::list_fonts(&mut src))));
            continue;
        }
        if let Some(w) = assets::parse(id) {
            tex.push(w);
            continue;
        }
        if let Some(files) = icons::files_of(id) {
            if let Some(b) = files.iter().find_map(|f| fs::read(dir.join(f)).ok()) {
                out.insert(id.clone(), format!("data:image/png;base64,{}", crate::museum::base64(&b)));
            }
            continue;
        }
        if !out.contains_key(id) && !need.contains(id) {
            need.push(id.clone());
        }
    }
    if !tex.is_empty() {
        out.extend(textures(layout, &dir, &tex));
    }
    if need.is_empty() {
        return Ok(out);
    }
    let cache = icon_cache_dir(layout, &dir);
    let mut miss = Vec::new();
    for id in need {
        let p = cache.join(format!("{}.url", book::fnv(&id)));
        match fs::read_to_string(&p) {
            Ok(u) if u.is_empty() => {}
            Ok(u) => {
                out.insert(id, u);
            }
            Err(_) => miss.push(id),
        }
    }
    for chunk in miss.chunks(120) {
        let got = studio_recipes::icons(layout, slug, chunk)?;
        for id in chunk {
            // тег рецепты отдают под тем же ключом, с решёткой (иконка его предмета)
            let url = got.get(id).or_else(|| got.get(id.trim_start_matches('#'))).cloned().unwrap_or_default();
            let _ = fs::create_dir_all(&cache);
            let _ = fs::write(cache.join(format!("{}.url", book::fnv(id))), &url);
            if !url.is_empty() {
                out.insert(id.clone(), url);
            }
        }
    }
    Ok(out)
}

/// Архив ресурсов (JAR мода или игры, ресурспак .zip) — открывается только при первом запросе.
struct ZipSrc {
    path: PathBuf,
    zip: Option<Option<zip::ZipArchive<std::io::BufReader<fs::File>>>>,
    names: Option<Vec<String>>,
}

impl assets::Source for ZipSrc {
    fn read(&mut self, rel: &str) -> Option<Vec<u8>> {
        use std::io::Read;
        let path = &self.path;
        let zip = self
            .zip
            .get_or_insert_with(|| fs::File::open(path).ok().and_then(|f| zip::ZipArchive::new(std::io::BufReader::new(f)).ok()))
            .as_mut()?;
        let mut e = zip.by_name(rel).ok()?;
        if e.size() > assets::MAX_BYTES {
            return None;
        }
        let mut b = Vec::new();
        e.read_to_end(&mut b).ok()?;
        Some(b)
    }
    fn has_ns(&self, ns: &str) -> bool {
        self.names.as_ref().map_or(true, |n| n.iter().any(|x| x == ns))
    }
    fn list(&mut self, dir: &str) -> Vec<String> {
        let path = &self.path;
        let Some(zip) = self
            .zip
            .get_or_insert_with(|| fs::File::open(path).ok().and_then(|f| zip::ZipArchive::new(std::io::BufReader::new(f)).ok()))
            .as_mut()
        else {
            return Vec::new();
        };
        let mid = format!("/{dir}/");
        zip.file_names()
            .filter(|n| n.starts_with("assets/") && n.contains(&mid) && !n.ends_with('/'))
            .map(String::from)
            .collect()
    }
}

/// Текстуры и файлы ресурсов для холста и предпросмотра (картинки глав, фигуры и тема FTB, шрифт, lang) —
/// data URL. Порядок как у игры, от сильного к слабому: включённые ресурспаки → KubeJS → ресурспак Студии →
/// JAR модов → JAR игры (см. `assets.rs`).
fn textures(layout: &crate::runtime::Layout, dir: &Path, want: &[assets::Want]) -> BTreeMap<String, String> {
    let mut src = sources(layout, dir);
    assets::resolve(&mut src, want)
        .into_iter()
        .map(|(id, (mime, b))| (id, format!("data:{mime};base64,{}", crate::museum::base64(&b))))
        .collect()
}

/// Источники ресурсов сборки, от сильного к слабому.
fn sources(layout: &crate::runtime::Layout, dir: &Path) -> Vec<Box<dyn assets::Source>> {
    let options = fs::read_to_string(dir.join("options.txt")).unwrap_or_default();
    let mut packs = assets::enabled_packs(&options);
    if !packs.iter().any(|p| p == icons::PACK) {
        packs.insert(0, icons::PACK.to_string());
    }
    let mut src: Vec<Box<dyn assets::Source>> = Vec::new();
    for name in packs.iter().rev() {
        let p = dir.join("resourcepacks").join(name);
        if p.is_dir() {
            if name == icons::PACK {
                // KubeJS сильнее пака Студии: пак Студии кладётся, только когда KubeJS нет
                continue;
            }
            src.push(Box::new(assets::DirSrc(p)));
        } else if p.is_file() {
            src.push(Box::new(ZipSrc { path: p, zip: None, names: None }));
        }
    }
    src.push(Box::new(assets::DirSrc(dir.join("kubejs"))));
    src.push(Box::new(assets::DirSrc(dir.join("resourcepacks").join(icons::PACK))));
    let mut jars: Vec<PathBuf> = mods(dir).into_iter().map(|(_, j)| j).collect();
    jars.reverse();
    if let Ok((mc, _)) = pack_info(dir) {
        jars.push(layout.minecraft.join("versions").join(&mc).join(format!("{mc}.jar")));
    }
    for jar in jars {
        let names = Some(jar_namespaces(&jar));
        src.push(Box::new(ZipSrc { path: jar, zip: None, names }));
    }
    src
}

/// Отпечаток модов сборки: версия, загрузчик, JAR (имя, размер, дата), KubeJS и пак перевода.
fn pack_fingerprint(dir: &Path) -> String {
    let mut key = String::new();
    if let Ok((mc, loader)) = pack_info(dir) {
        key.push_str(&format!("{mc}|{loader}|"));
    }
    for (m, jar) in mods(dir) {
        let meta = fs::metadata(&jar).ok();
        let t = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        key.push_str(&format!("{}:{}:{t}|", m.id, meta.map(|m| m.len()).unwrap_or(0)));
    }
    for sub in ["kubejs/assets", "kubejs/data", "resourcepacks/vorda_studio_ru"] {
        let t = fs::metadata(dir.join(sub))
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        key.push_str(&format!("{sub}:{t}|"));
    }
    book::fnv(&key)
}

/// Папка кэша иконок под текущий набор модов; старые наборы убираются.
fn icon_cache_dir(_layout: &crate::runtime::Layout, dir: &Path) -> PathBuf {
    let root = dir.join(".vorda/studio-icons");
    // в имени — версия рисования иконок «Рецептов» и своя: иначе кэш навсегда помнит старое «иконки нет»
    // (q2 — теги с решёткой, 08.12)
    let fp = format!("{}-i{}q2", pack_fingerprint(dir), studio_recipes::ICONS_SCHEMA);
    let here = root.join(&fp);
    if !here.is_dir() {
        if let Ok(rd) = fs::read_dir(&root) {
            for e in rd.flatten() {
                if e.file_name() != fp.as_str() && e.path().is_dir() {
                    let _ = util::remove_dir_all_retry(&e.path());
                }
            }
        }
    }
    here
}

// ---------------------------------------------------------------------------------------------
// Справочник сборки по-русски: мобы, достижения, биомы, постройки, измерения, статистика, названия предметов
// ---------------------------------------------------------------------------------------------

const REGISTRY_CACHE: &str = ".vorda/studio-quests-registry.json";

/// `ru_ru` ванили — из ассетов игры (в client.jar только английский).
fn vanilla_ru(layout: &crate::runtime::Layout, mc: &str) -> Option<String> {
    let v: Value = util::read_json(&layout.minecraft.join("versions").join(mc).join(format!("{mc}.json")), 16 << 20).ok()??;
    let idx = v.get("assetIndex")?.get("id")?.as_str()?.to_string();
    if !util::valid_file_name(&idx) {
        return None;
    }
    let index: Value = util::read_json(&layout.minecraft.join("assets/indexes").join(format!("{idx}.json")), 64 << 20).ok()??;
    let hash = index.get("objects")?.get("minecraft/lang/ru_ru.json")?.get("hash")?.as_str()?.to_string();
    if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let bytes = fs::read(layout.minecraft.join("assets/objects").join(&hash[..2]).join(&hash)).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn feed_jar(c: &mut reg::Collector, jar: &Path) {
    use std::io::Read;
    let Ok(f) = fs::File::open(jar) else { return };
    let Ok(mut zip) = zip::ZipArchive::new(std::io::BufReader::new(f)) else { return };
    for i in 0..zip.len().min(200_000) {
        let Ok(mut e) = zip.by_index(i) else { continue };
        let name = e.name().to_string();
        if reg::Collector::marks(&name) {
            c.mark(&name);
            continue;
        }
        if !reg::Collector::wants(&name) || e.size() > 16 << 20 {
            continue;
        }
        let mut buf = Vec::new();
        if e.read_to_end(&mut buf).is_ok() {
            c.add(&name, &String::from_utf8_lossy(&buf));
        }
    }
}

/// Папка с `assets/` и `data/` (kubejs, ресурспак): пути от неё.
fn feed_dir(c: &mut reg::Collector, base: &Path) {
    fn walk(c: &mut reg::Collector, base: &Path, p: &Path, depth: usize, n: &mut usize) {
        if depth > 8 || *n > 50_000 {
            return;
        }
        let Ok(rd) = fs::read_dir(p) else { return };
        for e in rd.flatten() {
            let p = e.path();
            *n += 1;
            if fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_symlink()) {
                continue;
            }
            if p.is_dir() {
                walk(c, base, &p, depth + 1, n);
                continue;
            }
            let rel = p.strip_prefix(base).unwrap_or(&p).to_string_lossy().replace('\\', "/");
            if reg::Collector::marks(&rel) {
                c.mark(&rel);
            } else if reg::Collector::wants(&rel) && fs::metadata(&p).is_ok_and(|m| m.len() <= 16 << 20) {
                if let Ok(b) = fs::read(&p) {
                    c.add(&rel, &String::from_utf8_lossy(&b));
                }
            }
        }
    }
    let mut n = 0;
    walk(c, base, base, 0, &mut n);
}

pub fn registry(layout: &crate::runtime::Layout, slug: &str) -> Res<Value> {
    let dir = library::instance_dir(layout, slug)?;
    let (mc, _) = pack_info(&dir)?;
    let fp = format!("{}:{}", reg::VERSION, pack_fingerprint(&dir));
    let cache = dir.join(REGISTRY_CACHE);
    if let Ok(Some(v)) = util::read_json::<Value>(&cache, 64 << 20) {
        if v.get("key").and_then(Value::as_str) == Some(fp.as_str()) {
            if let Some(d) = v.get("data") {
                return Ok(d.clone());
            }
        }
    }
    let mut c = reg::Collector::new();
    c.mods.insert("minecraft".into(), "Minecraft".into());
    // от слабого к сильному: ваниль → моды → KubeJS → перевод Студии
    let client = layout.minecraft.join("versions").join(&mc).join(format!("{mc}.jar"));
    if util::real_file(&client) {
        feed_jar(&mut c, &client);
    }
    if let Some(ru) = vanilla_ru(layout, &mc) {
        c.lang(&ru, true);
    }
    for (m, jar) in mods(&dir) {
        for ns in jar_namespaces(&jar) {
            c.mods.entry(ns).or_insert_with(|| m.name.clone());
        }
        feed_jar(&mut c, &jar);
    }
    feed_dir(&mut c, &dir.join("kubejs"));
    feed_dir(&mut c, &dir.join("resourcepacks/vorda_studio_ru"));
    let data = to_value(&c.finish())?;
    let wrapped = serde_json::json!({ "key": fp, "data": data });
    if let Ok(text) = serde_json::to_vec(&wrapped) {
        let _ = util::atomic_write(&cache, &text);
    }
    Ok(data)
}

/// Своя картинка (PNG) → текстура `vorda_studio:textures/studio/<имя>.png` в KubeJS или ресурспаке сборки.
/// `kind`: icon — квадрат 16–512 (иконка), image — картинка на холсте главы (любая форма), tile — плитка фона.
pub fn icon_put(layout: &crate::runtime::Layout, slug: &str, title: &str, png: &[u8], kind: &str, cancel: &Cancel) -> Res<Value> {
    let dir = library::instance_dir(layout, slug)?;
    let (mc, _) = pack_info(&dir)?;
    let kubejs = dir.join("kubejs").is_dir();
    if kind == "font" {
        // свой шрифт для текста квестов (байты — TTF/OTF, не PNG)
        let ext = icons::check_font(png)?;
        let options = fs::read_to_string(dir.join("options.txt")).ok();
        let (font, writes) = icons::font_plan(kubejs, &mc, title, png, ext, options.as_deref());
        write_blobs(&dir, &writes, cancel)?;
        return Ok(serde_json::json!({ "font": font, "place": if kubejs { "kubejs/assets" } else { "resourcepacks/vorda_studio_icons" } }));
    }
    let kind = if matches!(kind, "image" | "tile") { kind } else { "icon" };
    icons::check_kind(png, kind)?;
    let file = icons::file_name(title, png);
    let options = fs::read_to_string(dir.join("options.txt")).ok();
    let writes = icons::plan(kubejs, &mc, &file, png, options.as_deref());
    write_blobs(&dir, &writes, cancel)?;
    Ok(serde_json::json!({
        "texture": icons::texture(&file),
        "place": if kubejs { "kubejs/assets" } else { "resourcepacks/vorda_studio_icons" },
    }))
}

pub fn chapter_draft(
    layout: &crate::runtime::Layout,
    slug: &str,
    ns: &str,
    title: &str,
    size: usize,
    rewards: u8,
    russian: bool,
) -> Res<Value> {
    if ns.is_empty()
        || !ns
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-.".contains(&b))
    {
        return Err("Выбери мод.".into());
    }
    let mut recipes = Vec::new();
    let mut names: HashMap<String, String> = HashMap::new();
    let mut offset = 0;
    loop {
        let q = studio_recipes::Query {
            what: "recipes".into(),
            text: format!("{ns}:"),
            filter: String::new(),
            offset,
            limit: 300,
        };
        let page = studio_recipes::query(layout, slug, &q)?;
        for row in &page.rows {
            let outputs: Vec<(String, u32)> = row["outputs"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter(|o| !o["fluid"].as_bool().unwrap_or(false))
                        .filter_map(|o| {
                            Some((
                                o["item"].as_str()?.to_string(),
                                o["count"].as_u64().unwrap_or(1) as u32,
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let inputs: Vec<Vec<String>> = row["inputs"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter(|i| !i["fluid"].as_bool().unwrap_or(false))
                        .map(|i| {
                            i["options"]
                                .as_array()
                                .map(|o| {
                                    o.iter()
                                        .filter_map(|x| x.as_str().map(String::from))
                                        .collect()
                                })
                                .unwrap_or_default()
                        })
                        .collect()
                })
                .unwrap_or_default();
            let in_count: u32 = row["inputs"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter(|i| !i["fluid"].as_bool().unwrap_or(false))
                        .map(|i| i["count"].as_u64().unwrap_or(1).max(1) as u32)
                        .sum()
                })
                .unwrap_or(0);
            if !outputs.is_empty() {
                recipes.push(draft::Recipe {
                    id: row["id"].as_str().unwrap_or("").into(),
                    kind: row["type"].as_str().unwrap_or("").into(),
                    outputs,
                    inputs,
                    in_count,
                    station: row["station"].as_str().map(String::from),
                });
            }
        }
        names.extend(page.names.into_iter());
        offset += page.rows.len();
        if page.rows.is_empty() || offset >= page.total || offset >= 30_000 {
            break;
        }
    }
    // названия — из справочника Студии (предмет раньше блока: «Пшеница», а не «Ростки пшеницы»), по-русски или по-английски
    if let Ok(reg) = registry(layout, slug) {
        for it in reg["items"].as_array().into_iter().flatten() {
            let (Some(id), ru, en) = (it[0].as_str(), it[1].as_str().unwrap_or(""), it[2].as_str().unwrap_or("")) else {
                continue;
            };
            let name = if russian && !ru.is_empty() { ru } else { en };
            if !name.is_empty() {
                names.insert(id.to_string(), name.to_string());
            }
        }
    }
    let o = draft::Opts {
        ns: ns.into(),
        title: if title.trim().is_empty() {
            ns.into()
        } else {
            title.trim().into()
        },
        size,
        rewards,
        russian,
    };
    to_value(&draft::build(&recipes, &names, &o)?)
}

// ---------------------------------------------------------------------------------------------
// Команды
// ---------------------------------------------------------------------------------------------

fn not_running(core: &Core, slug: &str) -> Res<()> {
    if core.game.running_slug().as_deref() == Some(slug) {
        return Err(
            "Сначала закрой игру с этой сборкой: FTB Quests в игре перезапишет книгу.".into(),
        );
    }
    Ok(())
}

#[tauri::command]
pub async fn studio_quests_load(
    core: CoreState<'_>,
    slug: String,
    lang: Option<String>,
) -> Res<Value> {
    let core = core.inner().clone();
    crate::blocking(move || load(&core.layout()?, &slug, lang.as_deref())).await
}

#[tauri::command]
pub async fn studio_quests_save(core: CoreState<'_>, slug: String, model: Value) -> Res<Value> {
    let core = core.inner().clone();
    not_running(&core, &slug)?;
    crate::blocking(move || save(&core.layout()?, &slug, &model, &Cancel::new())).await
}

#[tauri::command]
pub async fn studio_quests_create(core: CoreState<'_>, slug: String) -> Res<()> {
    let core = core.inner().clone();
    not_running(&core, &slug)?;
    crate::blocking(move || create_book(&core.layout()?, &slug, &Cancel::new())).await
}

#[tauri::command]
pub async fn studio_quests_undo(core: CoreState<'_>, slug: String) -> Res<Vec<String>> {
    let core = core.inner().clone();
    not_running(&core, &slug)?;
    crate::blocking(move || undo(&library::instance_dir(&core.layout()?, &slug)?)).await
}

#[tauri::command]
pub async fn studio_quests_items(
    core: CoreState<'_>,
    slug: String,
    text: String,
    filter: Option<String>,
    offset: Option<usize>,
    limit: Option<usize>,
) -> Res<Value> {
    let core = core.inner().clone();
    crate::blocking(move || {
        items(
            &core.layout()?,
            &slug,
            &text,
            filter.as_deref().unwrap_or(""),
            offset.unwrap_or(0),
            limit.unwrap_or(60),
        )
    })
    .await
}

#[tauri::command]
pub async fn studio_quests_names(
    core: CoreState<'_>,
    slug: String,
    ids: Vec<String>,
) -> Res<BTreeMap<String, String>> {
    let core = core.inner().clone();
    crate::blocking(move || names(&core.layout()?, &slug, &ids)).await
}

#[tauri::command]
pub async fn studio_quests_icons(
    core: CoreState<'_>,
    slug: String,
    ids: Vec<String>,
) -> Res<BTreeMap<String, String>> {
    let core = core.inner().clone();
    crate::blocking(move || icons(&core.layout()?, &slug, &ids)).await
}

#[tauri::command]
pub async fn studio_quests_draft(
    core: CoreState<'_>,
    slug: String,
    namespace: String,
    title: String,
    size: usize,
    rewards: u8,
    russian: bool,
) -> Res<Value> {
    let core = core.inner().clone();
    crate::blocking(move || {
        chapter_draft(
            &core.layout()?,
            &slug,
            &namespace,
            &title,
            size,
            rewards,
            russian,
        )
    })
    .await
}

#[tauri::command]
pub async fn studio_quests_adv_save(
    core: CoreState<'_>,
    slug: String,
    model: Value,
    target: String,
) -> Res<Value> {
    let core = core.inner().clone();
    not_running(&core, &slug)?;
    crate::blocking(move || adv_save(&core.layout()?, &slug, &model, &target, &Cancel::new())).await
}

#[tauri::command]
pub async fn studio_quests_registry(core: CoreState<'_>, slug: String) -> Res<Value> {
    let core = core.inner().clone();
    crate::blocking(move || registry(&core.layout()?, &slug)).await
}

#[tauri::command]
pub async fn studio_quests_icon_put(
    core: CoreState<'_>,
    slug: String,
    title: String,
    png: Vec<u8>,
    kind: Option<String>,
) -> Res<Value> {
    let core = core.inner().clone();
    not_running(&core, &slug)?;
    crate::blocking(move || icon_put(&core.layout()?, &slug, &title, &png, kind.as_deref().unwrap_or("icon"), &Cancel::new())).await
}

#[cfg(test)]
mod glue {
    //! Запись в настоящую папку: откат копит копии и возвращает всё как было.
    use super::*;

    #[test]
    fn undo_restores_and_removes() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        fs::create_dir_all(dir.join("config/ftbquests/quests")).unwrap();
        fs::write(dir.join("config/ftbquests/quests/data.snbt"), "{ }\n").unwrap();
        // без снимка: состояние отката пишем сами, как будто begin уже был
        let state = UndoState {
            at: util::iso_now(),
            snapshot_id: "s".into(),
            entries: Vec::new(),
        };
        fs::create_dir_all(dir.join(UNDO_DIR)).unwrap();
        util::write_json(&dir.join(UNDO_DIR).join("undo.json"), &state).unwrap();
        let writes = vec![
            (
                "config/ftbquests/quests/data.snbt".to_string(),
                Some("{ x: 1 }\n".to_string()),
            ),
            (
                "config/ftbquests/quests/chapters/a.snbt".to_string(),
                Some("{ }\n".to_string()),
            ),
        ];
        write_files(dir, &writes, &Cancel::new()).unwrap();
        // вторая правка того же файла копию не перезаписывает
        write_files(
            dir,
            &[(
                "config/ftbquests/quests/data.snbt".to_string(),
                Some("{ x: 2 }\n".to_string()),
            )],
            &Cancel::new(),
        )
        .unwrap();
        undo(dir).unwrap();
        assert_eq!(
            fs::read_to_string(dir.join("config/ftbquests/quests/data.snbt")).unwrap(),
            "{ }\n"
        );
        assert!(!dir.join("config/ftbquests/quests/chapters").exists());
        assert!(safe_path(dir, "../x").is_err());
        assert_eq!(empty_book("1.21.1").len(), 3);
        assert!(empty_book("26.1")[0].0.ends_with("data.json5"));
    }
}
