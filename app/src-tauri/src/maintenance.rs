//! Обслуживание сборки (BRIDGE §9–10): машина времени, копия, исправления краш-доктора с откатом.
use crate::crash::FixAction;
use crate::library;
use crate::net::{self, Expect};
use crate::runtime::Layout;
use crate::util::{self, Cancel, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const SNAPSHOTS: &str = "snapshots";
/// Что не входит в снимок сборки: миры (у них свои снимки), служебное, журналы, скриншоты.
const PACK_SKIP: &[&str] = &["saves", ".vorda", "logs", "crash-reports", "screenshots", "natives"];
const KEEP_AUTO: usize = 5;
const KEEP_TOTAL: usize = 20;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub id: String,
    pub kind: String,
    pub world: Option<String>,
    pub label: String,
    pub created_at: String,
    pub size_bytes: u64,
    pub auto: bool,
}

fn snapshots_dir(dir: &Path) -> PathBuf {
    dir.join(".vorda").join(SNAPSHOTS)
}

fn valid_id(id: &str) -> bool {
    (5..=40).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

pub fn list(dir: &Path) -> Vec<Snapshot> {
    let Ok(entries) = fs::read_dir(snapshots_dir(dir)) else { return Vec::new() };
    let mut out: Vec<Snapshot> = entries
        .filter_map(Result::ok)
        .filter(|e| valid_id(&e.file_name().to_string_lossy()))
        .filter_map(|e| util::read_json::<Snapshot>(&e.path().join("snapshot.json"), 64 * 1024).ok().flatten())
        .collect();
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    out
}

/// Копирует файл: jar/zip модов и паков — жёсткой ссылкой (они не меняются на месте, место не тратится),
/// всё остальное (конфиги, миры) — настоящей копией.
fn copy_smart(from: &Path, to: &Path) -> std::io::Result<u64> {
    let ext = from.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if matches!(ext.as_str(), "jar" | "zip" | "disabled") && fs::hard_link(from, to).is_ok() {
        return Ok(0);
    }
    fs::copy(from, to)
}

fn copy_dir(from: &Path, to: &Path, skip: &[&str], cancel: &Cancel, depth: usize) -> Res<u64> {
    if depth > 48 {
        return Err("Слишком глубокая вложенность папок.".into());
    }
    fs::create_dir_all(to).map_err(|e| format!("Не удалось создать {} ({e}).", to.display()))?;
    let mut total = 0;
    for entry in fs::read_dir(from).map_err(|e| format!("Не удалось прочитать {} ({e}).", from.display()))? {
        cancel.check()?;
        let entry = entry.map_err(|e| format!("Не удалось прочитать {} ({e}).", from.display()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if depth == 0 && skip.iter().any(|s| name.eq_ignore_ascii_case(s)) {
            continue;
        }
        // L11 (скрин 12): файл исчез, пока делали снимок (игра или антивирус убрали временный файл), —
        // пропускаем, а не падаем голым «os error 2».
        let meta = match fs::symlink_metadata(entry.path()) {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("Не удалось прочитать {name} ({e}).")),
        };
        if util::is_link(&meta) {
            continue;
        }
        let target = to.join(&name);
        if meta.is_dir() {
            total += copy_dir(&entry.path(), &target, &[], cancel, depth + 1)?;
        } else if meta.is_file() {
            total += match copy_smart(&entry.path(), &target) {
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound && !entry.path().exists() => continue,
                Err(e) => return Err(format!("Не удалось скопировать {name} ({e}).")),
            };
        }
    }
    Ok(total)
}

/// Снимок: `pack` — моды, конфиги, ресурсы (без миров); `world` — один мир.
pub fn create(dir: &Path, kind: &str, world: Option<&str>, label: Option<&str>, auto: bool, cancel: &Cancel) -> Res<Snapshot> {
    let source = match (kind, world) {
        ("pack", _) => dir.to_path_buf(),
        ("world", Some(w)) if util::valid_file_name(w) && util::real_dir(&dir.join("saves").join(w)) => dir.join("saves").join(w),
        ("world", _) => return Err("Мир не найден.".into()),
        _ => return Err("Неизвестный вид снимка.".into()),
    };
    let id = format!("{}-{}", util::time_ms(), kind);
    let target = snapshots_dir(dir).join(&id);
    let data = target.join("data");
    let skip: &[&str] = if kind == "pack" { PACK_SKIP } else { &[] };
    let result = copy_dir(&source, &data, skip, cancel, 0);
    let size = match result {
        Ok(_) => util::dir_size(&data),
        Err(e) => {
            let _ = fs::remove_dir_all(&target);
            return Err(e);
        }
    };
    let default_label = if kind == "pack" { "Снимок сборки".to_string() } else { format!("Мир «{}»", world.unwrap_or_default()) };
    let snapshot = Snapshot {
        id,
        kind: kind.into(),
        world: world.map(str::to_owned),
        label: label.map(|l| util::clean_text(l, 60)).filter(|l| !l.is_empty()).unwrap_or(default_label),
        created_at: util::iso_now(),
        size_bytes: size,
        auto,
    };
    util::write_json(&target.join("snapshot.json"), &snapshot)?;
    prune(dir);
    Ok(snapshot)
}

/// Не больше 5 автоматических и 20 снимков всего — старые удаляются.
fn prune(dir: &Path) {
    let all = list(dir);
    let autos: Vec<&Snapshot> = all.iter().filter(|s| s.auto).collect();
    for old in autos.iter().skip(KEEP_AUTO) {
        let _ = fs::remove_dir_all(snapshots_dir(dir).join(&old.id));
    }
    for old in list(dir).iter().skip(KEEP_TOTAL) {
        let _ = fs::remove_dir_all(snapshots_dir(dir).join(&old.id));
    }
}

pub fn delete(dir: &Path, id: &str) -> Res<()> {
    if !valid_id(id) {
        return Err("Снимок не найден.".into());
    }
    let path = snapshots_dir(dir).join(id);
    if !util::real_dir(&path) {
        return Err("Снимок не найден.".into());
    }
    fs::remove_dir_all(path).map_err(|e| format!("Не удалось удалить снимок ({e})."))
}

/// Восстановление. Перед ним — автоматический снимок текущего состояния (чтобы можно было вернуться).
pub fn restore(dir: &Path, id: &str, cancel: &Cancel) -> Res<Snapshot> {
    let snapshot = list(dir).into_iter().find(|s| s.id == id).ok_or("Снимок не найден.")?;
    let data = snapshots_dir(dir).join(id).join("data");
    if !util::real_dir(&data) {
        return Err("Снимок повреждён.".into());
    }
    create(dir, &snapshot.kind, snapshot.world.as_deref(), Some("Перед восстановлением"), true, cancel)?;
    match snapshot.kind.as_str() {
        "world" => {
            let world = snapshot.world.clone().filter(|w| util::valid_file_name(w)).ok_or("Снимок повреждён.")?;
            let target = dir.join("saves").join(&world);
            if target.exists() {
                fs::remove_dir_all(&target).map_err(|e| format!("Не удалось заменить мир ({e}). Закрой игру."))?;
            }
            copy_dir(&data, &target, &[], cancel, 0)?;
        }
        _ => {
            // Убираем всё, что входит в снимок сборки, и кладём содержимое снимка.
            for entry in fs::read_dir(dir).map_err(|e| e.to_string())?.filter_map(Result::ok) {
                let name = entry.file_name().to_string_lossy().into_owned();
                if PACK_SKIP.iter().any(|s| name.eq_ignore_ascii_case(s)) {
                    continue;
                }
                let path = entry.path();
                let removed = if util::real_dir(&path) { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
                removed.map_err(|e| format!("Не удалось заменить {name} ({e}). Закрой игру."))?;
            }
            copy_dir(&data, dir, &[], cancel, 0)?;
            crate::runtime::forget(dir);
        }
    }
    Ok(snapshot)
}

/// Копия сборки рядом: новое имя, без снимков и журналов.
pub fn duplicate(layout: &Layout, slug: &str, name: Option<&str>, cancel: &Cancel) -> Res<String> {
    let dir = library::instance_dir(layout, slug)?;
    let manifest = library::read_manifest(&dir)?;
    let title = name
        .map(|n| util::clean_text(n, 60))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| format!("{} (копия)", manifest.get("name").and_then(Value::as_str).unwrap_or(slug)));
    let new_slug = util::free_slug(&layout.instances(), &util::slugify(&title));
    let target = layout.instances().join(&new_slug);
    if let Err(e) = copy_dir(&dir, &target, &["logs", "crash-reports"], cancel, 0) {
        let _ = fs::remove_dir_all(&target);
        return Err(e);
    }
    let _ = fs::remove_dir_all(snapshots_dir(&target));
    library::update_manifest(&target, |m| {
        m.insert("name".into(), json!(title));
        m.insert("slug".into(), json!(new_slug));
        m.insert("installedAt".into(), json!(util::iso_now()));
        m.remove("lastPlayedAt");
        m.remove("playtimeMin");
        m.remove("catalogId");
    })?;
    Ok(new_slug)
}

// ---------- Исправления краш-доктора ----------

#[derive(Clone, Debug)]
enum Undo {
    Settings { dir: PathBuf, previous: Box<library::PackSettings> },
    Enable { dir: PathBuf, file: String },
    Delete { path: PathBuf },
    Tuning { dir: PathBuf },
    /// Сброшенный конфиг: вернуть копию на место (то, что мод успел создать заново, убрать).
    Restore { backup: PathBuf, path: PathBuf },
    /// Правки ключей конфигов (файл, ключ, прежнее значение): вернуть как было.
    Config { dir: PathBuf, edits: Vec<(String, String, Option<String>)> },
}

static UNDO: Mutex<Option<HashMap<String, Undo>>> = Mutex::new(None);

fn remember(undo: Undo) -> String {
    let id = format!("undo-{}", util::time_ms());
    if let Ok(mut map) = UNDO.lock() {
        let map = map.get_or_insert_with(HashMap::new);
        if map.len() > 50 {
            map.clear();
        }
        map.insert(id.clone(), undo);
    }
    id
}

pub fn undo(id: &str) -> Res<()> {
    let action = UNDO.lock().ok().and_then(|mut m| m.as_mut().and_then(|m| m.remove(id))).ok_or("Отменить уже нельзя.")?;
    match action {
        Undo::Settings { dir, previous } => {
            library::save_settings(&dir, &serde_json::to_value(*previous).map_err(|e| e.to_string())?)?;
        }
        Undo::Enable { dir, file } => crate::content::enable(&dir, &file)?,
        Undo::Delete { path } => {
            let _ = fs::remove_file(path);
        }
        Undo::Tuning { dir } => {
            crate::tuning::restore(&dir)?;
        }
        Undo::Restore { backup, path } => {
            if !backup.is_file() {
                return Err("Копии файла настроек уже нет.".into());
            }
            let _ = fs::remove_file(&path);
            fs::rename(&backup, &path).map_err(|e| format!("Не удалось вернуть файл настроек ({e})."))?;
        }
        Undo::Config { dir, edits } => {
            for (file, key, before) in edits {
                shader_key(&dir, &file, &key, before.as_deref().unwrap_or("true"), &|_| true)?;
            }
        }
    }
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FixResult {
    pub ok: bool,
    pub message: String,
    pub undo_id: Option<String>,
    pub job_id: Option<String>,
}

/// Исправления, которые не требуют задачи в фоне. `repair` и `reinstall-java` обрабатывает вызывающий.
pub async fn fix(layout: &Layout, slug: &str, action: &FixAction) -> Res<FixResult> {
    let dir = library::instance_dir(layout, slug)?;
    let ok = |message: &str, undo: Option<String>| FixResult { ok: true, message: message.into(), undo_id: undo, job_id: None };
    match action {
        FixAction::SetMemory { mb } => {
            let previous = library::read_settings(&dir);
            library::save_settings(&dir, &json!({"memoryMode": "manual", "memoryMb": mb}))?;
            Ok(ok(&format!("Для сборки выставлено {} ГБ памяти.", (*mb as f32 / 1024.0 * 10.0).round() / 10.0), Some(remember(Undo::Settings { dir, previous: Box::new(previous) }))))
        }
        FixAction::DisableMod { file } => {
            crate::content::disable(&dir, file)?;
            Ok(ok(&format!("Мод {file} выключен."), Some(remember(Undo::Enable { dir, file: file.clone() }))))
        }
        FixAction::InstallDependency { mod_id } => {
            let path = install_dependency(&dir, mod_id).await?;
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            Ok(ok(&format!("Поставлен {name}."), Some(remember(Undo::Delete { path }))))
        }
        FixAction::Tuning { profile } => {
            let manifest = library::read_manifest(&dir)?;
            let mc = manifest.get("minecraft").and_then(Value::as_str).unwrap_or("1.20.1").to_string();
            let p = crate::load_tuning_profiles().into_iter().find(|p| &p.id == profile).ok_or("Нет такого профиля.")?;
            crate::tuning::apply(&dir, &mc, &p)?;
            let _ = library::save_settings(&dir, &json!({"gameTuning": profile}));
            Ok(ok("Настройки игры облегчены.", Some(remember(Undo::Tuning { dir }))))
        }
        FixAction::OpenLogs => {
            let logs = dir.join("logs");
            fs::create_dir_all(&logs).map_err(|e| e.to_string())?;
            crate::system::open_folder(&logs)?;
            Ok(ok("Папка журналов открыта.", None))
        }
        FixAction::ResetConfig { path } => {
            // Пути нет (в журнале не назван) — ищем испорченный файл сами; нашли несколько — сбрасываем самый свежий.
            let rel = if path.trim().is_empty() || path.starts_with('$') {
                broken_configs(&dir, None).into_iter().next().ok_or("Испорченный файл настроек не найден. Открой папку config и проверь файлы мода из журнала.")?
            } else {
                path.trim().replace('\\', "/")
            };
            let (backup, file) = reset_config(&dir, &rel)?;
            Ok(ok(
                &format!("Файл {rel} сброшен — мод создаст его заново. Копия старого — {rel}.vorda-bak."),
                Some(remember(Undo::Restore { backup, path: file })),
            ))
        }
        FixAction::DisableShaders => {
            let edits = disable_shaders(&dir)?;
            Ok(ok("Шейдеры выключены — игра запустится без них. Включить обратно: в игре «Настройки → Графика → Шейдеры».", Some(remember(Undo::Config { dir, edits }))))
        }
        FixAction::ReinstallJava | FixAction::Repair => Err("Это исправление выполняется задачей.".into()),
    }
}

/// Где сборка помнит включённый шейдерпак: Oculus и Iris — `enableShaders`, OptiFine — `shaderPack`.
const SHADER_SWITCHES: &[(&str, &str, &str)] = &[
    ("config/oculus.properties", "enableShaders", "false"),
    ("config/iris.properties", "enableShaders", "false"),
    ("optionsshaders.txt", "shaderPack", "OFF"),
];

/// Включён ли в сборке шейдерпак: в настройках Oculus/Iris выбран пак и `enableShaders` не false, или в
/// `optionsshaders.txt` OptiFine выбран пак (не OFF).
pub fn shaders_on(dir: &Path) -> bool {
    let value = |text: &str, key: &str| {
        text.lines().find_map(|l| l.split_once('=').filter(|(k, _)| k.trim() == key).map(|(_, v)| v.trim().to_string()))
    };
    for (file, key, off) in SHADER_SWITCHES {
        let Ok(text) = fs::read_to_string(dir.join(file)) else { continue };
        let pack = value(&text, "shaderPack").filter(|v| !v.is_empty() && !v.eq_ignore_ascii_case("OFF") && !v.eq_ignore_ascii_case("(internal)"));
        let switched_off = value(&text, key).is_some_and(|v| v.eq_ignore_ascii_case(off));
        if pack.is_some() && !switched_off {
            return true;
        }
    }
    false
}

/// Выключает шейдеры во всех местах, где они включены. Возвращает правки для отмены; ничего не включено — ошибка.
pub fn disable_shaders(dir: &Path) -> Res<Vec<(String, String, Option<String>)>> {
    let mut edits = Vec::new();
    for (file, key, off) in SHADER_SWITCHES {
        if !dir.join(file).is_file() {
            continue;
        }
        let already = |v: Option<&str>| v.is_some_and(|v| v.trim().eq_ignore_ascii_case(off));
        if let Some(before) = shader_key(dir, file, key, off, &|v| !already(v))? {
            edits.push((file.to_string(), key.to_string(), before));
        }
    }
    if edits.is_empty() {
        return Err("Шейдеры в этой сборке и так выключены.".into());
    }
    Ok(edits)
}

/// Ставит `key=value` в файле переключателя шейдеров. Конфиги модов — через общий редактор (только config/);
/// `optionsshaders.txt` OptiFine лежит в корне сборки — его строку правим здесь же. `Ok(None)` — guard не разрешил.
fn shader_key(dir: &Path, file: &str, key: &str, value: &str, guard: &dyn Fn(Option<&str>) -> bool) -> Res<Option<Option<String>>> {
    if file != "optionsshaders.txt" {
        return Ok(crate::packtools::edit_config_if(dir, file, key, value, guard)?.map(|(before, _)| before));
    }
    let path = dir.join(file);
    let text = fs::read_to_string(&path).map_err(|e| format!("{file}: {e}"))?;
    let mut before = None;
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        match line.split_once('=') {
            Some((k, v)) if before.is_none() && k.trim() == key => {
                before = Some(v.trim().to_string());
                lines.push(format!("{key}={value}"));
            }
            _ => lines.push(line.to_string()),
        }
    }
    if !guard(before.as_deref()) {
        return Ok(None);
    }
    if before.is_none() {
        lines.push(format!("{key}={value}"));
    }
    fs::write(&path, lines.join("\n") + "\n").map_err(|e| format!("{file}: {e}"))?;
    Ok(Some(before))
}

// ---------------------------------------------------------------------------------------------
// Испорченные файлы настроек модов (жалоба игрока, 22.11)
// ---------------------------------------------------------------------------------------------

/// Папки сборки, где лежат файлы настроек модов. Только здесь лаунчер сбрасывает файлы.
const CONFIG_ROOTS: &[&str] = &["config", "defaultconfigs"];
const CONFIG_EXT: &[&str] = &["json", "json5", "toml", "cfg"];

/// JSON-конфиг точно испорчен — по началу файла: пустой, с нулевыми байтами (ПК выключили во время записи)
/// или начинается не с JSON. Тогда Gson пишет «Expected BEGIN_OBJECT but was STRING at line 1 column 1».
/// Комментарии (`//`, `/* */`, `#`) и JSON5 поломкой не считаются: правило осторожное, без ложных сбросов.
pub fn json_looks_broken(bytes: &[u8]) -> bool {
    if bytes.contains(&0) {
        return true;
    }
    let text = String::from_utf8_lossy(util::strip_bom(bytes));
    let mut rest = text.trim_start();
    loop {
        if let Some(after) = rest.strip_prefix("//").or_else(|| rest.strip_prefix('#')) {
            rest = after.split_once('\n').map_or("", |(_, r)| r).trim_start();
        } else if let Some(after) = rest.strip_prefix("/*") {
            let Some((_, r)) = after.split_once("*/") else { return false };
            rest = r.trim_start();
        } else {
            break;
        }
    }
    let Some(first) = rest.chars().next() else { return true };
    if matches!(first, '{' | '[' | '"' | '\'' | '-' | '+' | '.' | '0'..='9') {
        return false;
    }
    !["true", "false", "null", "Infinity", "NaN"].iter().any(|w| rest.starts_with(w))
}

/// Строка, на которой строгий разбор JSON (комментарии вырезаны) спотыкается. Для подсказки «at line N» из журнала.
fn json_error_line(bytes: &[u8]) -> Option<usize> {
    let text = String::from_utf8_lossy(util::strip_bom(bytes));
    let mut clean = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let (mut in_str, mut escaped) = (false, false);
    while let Some(c) = chars.next() {
        if in_str {
            clean.push(c);
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_str = false,
                _ => {}
            }
            continue;
        }
        match (c, chars.peek().copied()) {
            ('"', _) => {
                in_str = true;
                clean.push(c);
            }
            ('/', Some('/')) | ('#', _) => {
                for n in chars.by_ref() {
                    if n == '\n' {
                        clean.push('\n');
                        break;
                    }
                }
            }
            ('/', Some('*')) => {
                chars.next();
                let mut prev = ' ';
                for n in chars.by_ref() {
                    if n == '\n' {
                        clean.push('\n');
                    }
                    if prev == '*' && n == '/' {
                        break;
                    }
                    prev = n;
                }
            }
            _ => clean.push(c),
        }
    }
    serde_json::from_str::<serde::de::IgnoredAny>(&clean).err().map(|e| e.line())
}

/// Файлы настроек сборки (`config/…`, `defaultconfigs/…`): (путь «config/a/b.json», полный путь, время записи).
fn config_files(dir: &Path) -> Vec<(String, PathBuf, std::time::SystemTime)> {
    let mut out = Vec::new();
    let mut stack: Vec<(PathBuf, String, usize)> = CONFIG_ROOTS.iter().map(|r| (dir.join(r), (*r).to_string(), 0)).collect();
    while let Some((folder, rel, depth)) = stack.pop() {
        let Ok(entries) = fs::read_dir(&folder) else { continue };
        for entry in entries.filter_map(Result::ok) {
            if out.len() >= 5000 {
                return out;
            }
            let Ok(kind) = entry.file_type() else { continue };
            let name = entry.file_name().to_string_lossy().into_owned();
            let child = format!("{rel}/{name}");
            if kind.is_dir() && depth < 8 {
                stack.push((entry.path(), child, depth + 1));
            } else if kind.is_file() {
                let ext = Path::new(&name).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
                if CONFIG_EXT.contains(&ext.as_str()) {
                    let at = entry.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                    out.push((child, entry.path(), at));
                }
            }
        }
    }
    out
}

fn read_head(path: &Path, limit: u64) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut data = Vec::new();
    fs::File::open(path).ok()?.take(limit).read_to_end(&mut data).ok()?;
    Some(data)
}

/// Испорченные JSON-конфиги сборки, самые свежие первыми (не больше трёх). `line` — номер строки из ошибки Gson
/// («at line 9 column 1»): тогда годится и файл, строгий разбор которого спотыкается рядом с этой строкой.
pub fn broken_configs(dir: &Path, line: Option<usize>) -> Vec<String> {
    let mut found: Vec<(std::time::SystemTime, String)> = Vec::new();
    for (rel, path, at) in config_files(dir) {
        if !rel.to_ascii_lowercase().ends_with(".json") {
            continue;
        }
        let Some(head) = read_head(&path, 4096) else { continue };
        let broken = json_looks_broken(&head)
            || line.is_some_and(|want| {
                let Some(all) = read_head(&path, 1024 * 1024) else { return false };
                json_error_line(&all).is_some_and(|got| got + 1 >= want && got <= want + 1)
            });
        if broken {
            found.push((at, rel));
        }
    }
    found.sort_by_key(|a| std::cmp::Reverse(a.0));
    found.into_iter().take(3).map(|(_, rel)| rel).collect()
}

/// Сбрасывает файл настроек мода: переименовывает его в `<имя>.vorda-bak`. Мод при запуске создаст
/// файл заново с настройками по умолчанию. Только `config/` и `defaultconfigs/`, только файлы конфигов.
pub fn reset_config(dir: &Path, rel: &str) -> Res<(PathBuf, PathBuf)> {
    let relative = util::safe_relative(rel).ok_or("Неверный путь к файлу настроек.")?;
    let root = relative.components().next().map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let ext = relative.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if !CONFIG_ROOTS.contains(&root.as_str()) || !CONFIG_EXT.contains(&ext.as_str()) || relative.components().count() < 2 {
        return Err("Лаунчер сбрасывает только файлы настроек модов в папке config.".into());
    }
    let path = dir.join(&relative);
    match fs::symlink_metadata(&path) {
        Ok(m) if m.is_file() => {}
        Ok(_) => return Err("Это не обычный файл — лаунчер его не трогает.".into()),
        Err(_) => return Err(format!("Файла {rel} уже нет — мод создаст его заново при запуске.")),
    }
    // Копия — рядом, `<имя>.vorda-bak` (контракт `reset-config` в ai/playbooks.json): расширение не .json/.toml,
    // мод её не читает. Прежняя копия того же файла заменяется.
    let backup = PathBuf::from(format!("{}.vorda-bak", path.display()));
    let _ = fs::remove_file(&backup);
    fs::rename(&path, &backup).map_err(|e| format!("Не удалось сбросить {rel} ({e}). Закрой игру и попробуй ещё раз."))?;
    Ok((backup, path))
}

/// Перед запуском: явно испорченные JSON-конфиги (пустые, из нулевых байтов, не JSON) сбрасываются сами,
/// с копией. Возвращает сброшенные пути — для строки в журнале запуска.
pub fn heal_configs(dir: &Path) -> Vec<String> {
    let mut healed = Vec::new();
    for (rel, path, _) in config_files(dir) {
        if !rel.to_ascii_lowercase().ends_with(".json") || healed.len() >= 20 {
            continue;
        }
        // Пустой файл сам не сбрасываем: некоторые моды так и хранят пустой список и создали бы его снова на каждом
        // запуске. Его сбросит кнопка в разборе вылета. Нули и мусор мод не пишет никогда — их сбрасываем сразу.
        let fix = read_head(&path, 4096).is_some_and(|head| !head.iter().all(u8::is_ascii_whitespace) && json_looks_broken(&head));
        if fix && reset_config(dir, &rel).is_ok() {
            healed.push(rel);
        }
    }
    healed
}

/// Ставит недостающий мод с Modrinth: проект по modId, версия под Minecraft и загрузчик сборки.
async fn install_dependency(dir: &Path, mod_id: &str) -> Res<PathBuf> {
    if !(2..=64).contains(&mod_id.len()) || !mod_id.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b)) {
        return Err("Неверный идентификатор мода.".into());
    }
    // Аудит AI, A1: из чата — только недостающая зависимость сборки, не любой проект Modrinth.
    let want = mod_id.to_ascii_lowercase().replace('-', "_");
    // Зависимость «не той версии» тоже годится (доктор крашей), но только та, что нужна модам сборки.
    // L11: зависимость модов сборки (в т. ч. «не той версии») или библиотека, которую прямо требует журнал игры.
    if !crate::packtools::required_dependency_ids(dir).contains(&want) && !crate::packtools::required_dependency_ids(dir).contains(&crate::fixcheck::canon_id(mod_id)) {
        crate::fixcheck::dependency_allowed(dir, mod_id)?;
    }
    let manifest = library::read_manifest(dir)?;
    let mc = manifest.get("minecraft").and_then(Value::as_str).ok_or("В сборке не указана версия Minecraft.")?.to_string();
    let loader = crate::runtime::parse_loader_spec(manifest.get("loader").and_then(Value::as_str))?.map(|(k, _)| k.id()).ok_or("Для ванильной сборки моды не ставятся.")?;
    // У большинства модов slug на Modrinth совпадает с modId (с дефисами вместо подчёркиваний); у остальных
    // (kotlinforforge → kotlin-for-forge, shouldersurfing → shoulder-surfing-reloaded) — поиск Modrinth по modId.
    let mut slugs: Vec<String> = Vec::new();
    for slug in [crate::fixcheck::modrinth_slug(mod_id, loader), mod_id.to_string(), mod_id.replace('_', "-")] {
        if !slugs.contains(&slug) {
            slugs.push(slug);
        }
    }
    let version_of = |slug: String| {
        let (mc, loader) = (mc.clone(), loader);
        async move {
            let url = format!("https://api.modrinth.com/v2/project/{slug}/version?game_versions=%5B%22{mc}%22%5D&loaders=%5B%22{loader}%22%5D");
            let list = net::get_json::<Vec<Value>>(&url, 8 * 1024 * 1024, None).await.ok()?;
            list.iter().find(|v| v["version_type"] == "release").or(list.first()).cloned()
        }
    };
    let mut tried = 0;
    let mut searched = false;
    let mut wrong = false;
    let mut index = 0;
    while tried < 4 {
        if index >= slugs.len() {
            if searched {
                break;
            }
            searched = true;
            let facets = format!("%5B%5B%22project_type:mod%22%5D,%5B%22categories:{loader}%22%5D,%5B%22versions:{mc}%22%5D%5D");
            let url = format!("https://api.modrinth.com/v2/search?query={want}&facets={facets}&limit=3");
            if let Ok(found) = net::get_json::<Value>(&url, 2 * 1024 * 1024, None).await {
                for hit in found["hits"].as_array().into_iter().flatten() {
                    if let Some(s) = hit["slug"].as_str().filter(|s| s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))) {
                        if !slugs.iter().any(|x| x == s) {
                            slugs.push(s.to_string());
                        }
                    }
                }
            }
            continue;
        }
        let slug = slugs[index].clone();
        index += 1;
        let Some(version) = version_of(slug).await else { continue };
        let Some(file) = version["files"].as_array().into_iter().flatten().find(|f| f["primary"] == true).or_else(|| version["files"].get(0)) else { continue };
        let Some(name) = file["filename"].as_str().filter(|n| util::valid_file_name(n) && n.ends_with(".jar")) else { continue };
        let (Some(sha1), Some(url)) = (file["hashes"]["sha1"].as_str().filter(|s| util::is_hex(s, 40)), file["url"].as_str()) else { continue };
        let dest = dir.join("mods").join(name);
        if dest.exists() {
            continue;
        }
        tried += 1;
        net::download(url, &dest, &Expect::sha1(sha1), &Cancel::new(), &|_| {}).await?;
        // Под этим slug мог оказаться другой мод: jar обязан объявить нужный modId.
        let declared = crate::content::mods_index(dir).unwrap_or_default().into_iter().any(|i| i.file == name && i.mod_id.is_some_and(|m| m.to_ascii_lowercase().replace('-', "_") == want || crate::fixcheck::canon_id(&m) == crate::fixcheck::canon_id(mod_id)));
        if declared {
            return Ok(dest);
        }
        let _ = std::fs::remove_file(&dest);
        wrong = true;
    }
    Err(if wrong { format!("Под именем {mod_id} на Modrinth другой мод — не ставлю.") } else { format!("Мод {mod_id} для Minecraft {mc} ({loader}) на Modrinth не найден. Поищи его на CurseForge.") })
}

/// После установки сборки: обязательные зависимости, которых в ней нет, — с Modrinth по modId (до трёх кругов:
/// поставленная библиотека может требовать свою). Жалоба игрока (22.11): DeceasedCraft упал с «Missing or
/// unsupported mandatory dependencies» — не хватало десяти библиотек из закрытых файлов CurseForge.
/// Возвращает (поставлено, не нашлось). Отказ одного мода не мешает остальным.
pub async fn fill_dependencies(dir: &Path, cancel: &Cancel) -> (Vec<String>, Vec<String>) {
    let mut added = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    for _ in 0..3 {
        let missing: Vec<String> = crate::content::check(dir)
            .map(|r| r.missing.into_iter().map(|m| m.mod_id).collect::<Vec<String>>())
            .unwrap_or_default()
            .into_iter()
            .filter(|id: &String| !failed.contains(id))
            .take(40)
            .collect();
        if missing.is_empty() || cancel.is_canceled() {
            break;
        }
        for id in missing {
            if cancel.is_canceled() {
                break;
            }
            match install_dependency(dir, &id).await {
                Ok(path) => added.push(path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(id)),
                Err(_) => failed.push(id),
            }
        }
    }
    (added, failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broken_json_is_recognised_carefully() {
        for bad in [&b""[..], b"   \n", b"\0\0\0\0", b"\xef\xbb\xbfgarbage{", b"key=value\n", b"<html>"] {
            assert!(json_looks_broken(bad), "{:?}", String::from_utf8_lossy(bad));
        }
        for good in [&b"{\"a\":1}"[..], b"\xef\xbb\xbf [1,2]", b"// comment\n{ a: 1, }", b"/* c */ {}", b"# c\n{}", b"\"text\"", b"42", b"null"] {
            assert!(!json_looks_broken(good), "{:?}", String::from_utf8_lossy(good));
        }
        assert_eq!(json_error_line(b"{\n  \"a\": 1,\n  // ok\n  \"b\": oops\n}"), Some(4));
        assert_eq!(json_error_line(b"{\"url\": \"http://x/#y\" /* c */}"), None);
    }

    /// жалоба игрока (22.11): испорченный конфиг сбрасывается с копией `<имя>.vorda-bak`, отмена возвращает его;
    /// без пути — ядро само находит файл; за пределы config/ и не-конфиги — отказ.
    #[test]
    fn reset_config_with_backup_and_undo() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        fs::create_dir_all(dir.join("config").join("ftb")).unwrap();
        fs::write(dir.join("config/ftb/client.json"), b"\0\0\0\0").unwrap();
        fs::write(dir.join("config/ok.json"), b"{\"a\": 1}").unwrap();
        fs::write(dir.join("config/list.json"), b"").unwrap();
        fs::write(dir.join("options.txt"), b"lang:ru_ru").unwrap();
        // Свежий файл — первым; пустой тоже испорчен, но для автолечения не годится.
        let found = broken_configs(dir, None);
        assert!(found.contains(&"config/ftb/client.json".to_string()) && found.contains(&"config/list.json".to_string()));
        assert!(!found.contains(&"config/ok.json".to_string()));
        let (backup, path) = reset_config(dir, "config/ftb/client.json").unwrap();
        assert!(!path.exists());
        assert_eq!(fs::read(&backup).unwrap(), b"\0\0\0\0");
        assert!(backup.ends_with("client.json.vorda-bak"));
        let id = remember(Undo::Restore { backup: backup.clone(), path: path.clone() });
        fs::write(&path, b"{}").unwrap(); // мод создал файл заново
        undo(&id).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"\0\0\0\0");
        assert!(reset_config(dir, "options.txt").is_err());
        assert!(reset_config(dir, "config/../options.txt").is_err());
        assert!(reset_config(dir, "mods/a.jar").is_err());
        assert!(reset_config(dir, "config/none.json").unwrap_err().contains("уже нет"));
        // Перед запуском сбрасываются только нули и мусор; пустой файл и нормальный JSON остаются.
        let healed = heal_configs(dir);
        assert_eq!(healed, vec!["config/ftb/client.json".to_string()]);
        assert!(dir.join("config/list.json").is_file() && dir.join("config/ok.json").is_file());
        assert!(heal_configs(dir).is_empty(), "копия .vorda-bak не считается конфигом");
    }

    /// «at line 9 column 1»: файл начинается правильно, но строгий разбор спотыкается на 9-й строке.
    #[test]
    fn gson_line_hint_finds_a_file_that_starts_well() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        fs::create_dir_all(dir.join("config")).unwrap();
        let text = "{\n\"a\": 1,\n\"b\": 2,\n\"c\": 3,\n\"d\": 4,\n\"e\": 5,\n\"f\": 6,\n\"g\": 7\n}garbage\n";
        fs::write(dir.join("config/late.json"), text).unwrap();
        fs::write(dir.join("config/fine.json"), "{\n// json5\n\"a\": 1,\n}\n").unwrap();
        assert!(broken_configs(dir, None).is_empty());
        assert_eq!(broken_configs(dir, Some(9)), vec!["config/late.json".to_string()]);
    }

    #[test]
    fn chat_install_dependency_requires_a_dependency_of_the_pack() {
        // Аудит AI, A1: кнопка чата не ставит произвольный проект Modrinth — отказ ещё до сети.
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("mods")).unwrap();
        crate::util::write_json(&tmp.path().join(library::MANIFEST), &serde_json::json!({"name": "P", "minecraft": "1.20.1", "loader": "fabric-0.16.10"})).unwrap();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let err = rt.block_on(install_dependency(tmp.path(), "x-miner")).unwrap_err();
        assert!(err.contains("не нужен"), "{err}");
    }

    #[test]
    fn snapshot_restore_and_prune() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        fs::create_dir_all(dir.join("mods")).unwrap();
        fs::create_dir_all(dir.join("config")).unwrap();
        fs::create_dir_all(dir.join("saves").join("w")).unwrap();
        fs::write(dir.join("mods").join("a.jar"), b"jar").unwrap();
        fs::write(dir.join("config").join("c.toml"), b"v=1").unwrap();
        fs::write(dir.join("saves").join("w").join("level.dat"), b"world1").unwrap();
        let cancel = Cancel::new();
        let pack = create(dir, "pack", None, None, false, &cancel).unwrap();
        let world = create(dir, "world", Some("w"), Some("до босса"), false, &cancel).unwrap();
        assert!(!snapshots_dir(dir).join(&pack.id).join("data").join("saves").exists());
        fs::write(dir.join("config").join("c.toml"), b"v=2").unwrap();
        fs::write(dir.join("mods").join("b.jar"), b"new").unwrap();
        fs::write(dir.join("saves").join("w").join("level.dat"), b"world2").unwrap();
        restore(dir, &pack.id, &cancel).unwrap();
        assert_eq!(fs::read(dir.join("config").join("c.toml")).unwrap(), b"v=1");
        assert!(!dir.join("mods").join("b.jar").exists());
        assert_eq!(fs::read(dir.join("saves").join("w").join("level.dat")).unwrap(), b"world2");
        restore(dir, &world.id, &cancel).unwrap();
        assert_eq!(fs::read(dir.join("saves").join("w").join("level.dat")).unwrap(), b"world1");
        // Два восстановления — два автоматических снимка «перед восстановлением».
        assert_eq!(list(dir).iter().filter(|s| s.auto).count(), 2);
        assert!(create(dir, "world", Some("../x"), None, false, &cancel).is_err());
        assert!(delete(dir, "../x").is_err());
        delete(dir, &pack.id).unwrap();
        for _ in 0..7 {
            create(dir, "pack", None, None, true, &cancel).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(list(dir).iter().filter(|s| s.auto).count() <= KEEP_AUTO);
    }

    #[test]
    fn duplicate_pack() {
        let tmp = tempfile::tempdir().unwrap();
        let layout = Layout::new(tmp.path());
        let (slug, dir) = library::create(&layout, "Мир", "1.20.1", None).unwrap();
        fs::write(dir.join("mods").join("a.jar"), b"jar").unwrap();
        let copy = duplicate(&layout, &slug, None, &Cancel::new()).unwrap();
        let copied = layout.instances().join(&copy);
        assert_eq!(fs::read(copied.join("mods").join("a.jar")).unwrap(), b"jar");
        assert_eq!(library::read_manifest(&copied).unwrap()["name"], "Мир (копия)");
    }

    #[test]
    fn undo_settings() {
        let tmp = tempfile::tempdir().unwrap();
        let layout = Layout::new(tmp.path());
        let (slug, dir) = library::create(&layout, "Мир", "1.20.1", None).unwrap();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let result = rt.block_on(fix(&layout, &slug, &FixAction::SetMemory { mb: 6144 })).unwrap();
        assert_eq!(library::read_settings(&dir).memory_mb, 6144);
        undo(result.undo_id.as_deref().unwrap()).unwrap();
        assert_eq!(library::read_settings(&dir).memory_mode, "inherit");
        assert!(undo("undo-0").is_err());
    }

    /// «Выключить шейдеры» (Natysik53, 03.12): Oculus/Iris — enableShaders=false, OptiFine — shaderPack=OFF; отмена
    /// возвращает как было; без включённых шейдеров — честная ошибка.
    #[test]
    fn shaders_switch_off_and_back() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        fs::create_dir_all(dir.join("config")).unwrap();
        assert!(!shaders_on(dir));
        assert!(disable_shaders(dir).is_err());

        fs::write(dir.join("config/oculus.properties"), "#Oculus
shaderPack=ComplementaryReimagined_r5.zip
enableShaders=true
").unwrap();
        fs::write(dir.join("optionsshaders.txt"), "clouds=OFF
shaderPack=BSL.zip
").unwrap();
        assert!(shaders_on(dir));
        let edits = disable_shaders(dir).unwrap();
        assert_eq!(edits.len(), 2);
        assert!(!shaders_on(dir));
        assert!(fs::read_to_string(dir.join("config/oculus.properties")).unwrap().contains("enableShaders=false"));
        assert!(fs::read_to_string(dir.join("optionsshaders.txt")).unwrap().contains("shaderPack=OFF"));
        assert!(disable_shaders(dir).is_err());

        let id = remember(Undo::Config { dir: dir.to_path_buf(), edits });
        undo(&id).unwrap();
        assert!(shaders_on(dir));
        assert!(fs::read_to_string(dir.join("optionsshaders.txt")).unwrap().contains("shaderPack=BSL.zip"));

        // Ключа enableShaders нет (Iris считает это «включено») — допишем false.
        fs::write(dir.join("config/oculus.properties"), "shaderPack=MakeUp.zip
").unwrap();
        fs::remove_file(dir.join("optionsshaders.txt")).unwrap();
        assert!(shaders_on(dir));
        disable_shaders(dir).unwrap();
        assert!(!shaders_on(dir));
    }
}
