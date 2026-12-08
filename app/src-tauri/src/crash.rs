//! Краш-доктор: находит файл с причиной вылета, читает его и предлагает действия.
//!
//! Встроенные сигнатуры — в коде; внешние (`ai/playbooks.json`) только дополняют их: та же `id`
//! заменяет заголовок и объяснение, новая `id` срабатывает по подстрокам. Параметры действий
//! (какой мод выключить, сколько памяти дать) всегда вычисляет код.
use crate::content::{compare_versions, is_builtin, ContentItem};
use crate::util;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::time::UNIX_EPOCH;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum FixAction {
    SetMemory { mb: u32 },
    DisableMod { file: String },
    InstallDependency { mod_id: String },
    ReinstallJava,
    Repair,
    OpenLogs,
    Tuning { profile: String },
    /// Сбросить испорченный файл настроек мода (`config/…`): копия остаётся рядом (`<имя>.vorda-bak`), мод создаст
    /// файл заново. Пустой путь — ядро само ищет испорченный файл в папке сборки (жалоба игрока, 22.11).
    ResetConfig {
        #[serde(default, alias = "file")]
        path: String,
    },
    /// Выключить шейдерпак сборки (Oculus/Iris: `enableShaders=false`, OptiFine: `shaderPack=OFF`). Шейдерпак не
    /// удаляется — включить обратно можно в игре. Обращение Natysik53 (03.12): Endforia падала дважды подряд при
    /// включении шейдеров на Intel Iris Plus 640 — раз в JIT-компиляторе Java (glsl_transformer), раз в драйвере.
    DisableShaders,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnosis {
    pub id: String,
    pub title: String,
    pub explain: String,
    pub confidence: f32,
    /// Имена модов, которые участвуют в проблеме.
    pub mods: Vec<String>,
    pub actions: Vec<FixAction>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CrashFile {
    pub path: Option<PathBuf>,
    /// "crash" | "jvm" | "log" | "code"
    pub kind: &'static str,
    pub at_ms: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Context {
    pub heap_mb: u32,
    /// Потолок памяти для игры на этом ПК (0 — неизвестно).
    pub max_heap_mb: u32,
    pub java_major: Option<u32>,
    pub minecraft: Option<String>,
    pub loader: Option<String>,
    pub mods: Vec<ContentItem>,
}

/// Внешняя сигнатура из `ai/playbooks.json`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Signature {
    pub id: String,
    pub title: String,
    pub explain: String,
    /// Подстроки без учёта регистра (хранятся в нижнем регистре).
    pub patterns: Vec<String>,
    /// "set-memory", "disable-mod", "install-dependency", "reinstall-java", "repair", "open-logs", "tuning-weak"…
    pub actions: Vec<String>,
    pub confidence: Option<f32>,
}

// ---------------------------------------------------------------------------------------------
// Поиск файла с причиной (логика crashOf из старого play.cjs, с исправлениями)
// ---------------------------------------------------------------------------------------------

/// Что оставила после себя закрывшаяся игра.
///
/// * Свежий `crash-reports/*.txt` или `hs_err_pid*.log` (mtime ≥ since − 2 с) — при любом коде выхода.
///   Если есть оба, берём отчёт о краше: hs_err в этот момент — обычно последствие, а не причина.
/// * Код 0 и нет файлов — нормальный выход (`None`).
/// * Код ≠ 0: если `latest.log` заканчивается штатным «Stopping!» без признаков краша, это нормальное
///   закрытие (некоторые сборки Forge/старые версии выходят с кодом 1 или −1 после закрытия окна крестиком,
///   когда мод падает уже в процессе выключения). Также нормальными считаем 0xC000013A (закрыли консоль,
///   выход из Windows) и 130/143 (SIGINT/SIGTERM). Иначе — свежий журнал или просто «code».
/// Код выхода для `find_crash`. Игра, которая сама закрылась с кодом 0, не дойдя до главного меню (игрок её не
/// закрывал), — не «нормальный выход»: так 26.x выходит после «No supported graphics backend», а Forge — после
/// экрана ошибки загрузки. Считаем как код 1: найдётся журнал без штатного «Stopping!» — будет карточка вылета
/// (pack-test 07.12: окно игры не открылось, а лаунчер молчал).
pub fn crash_exit_code(code: i32, stopped_by_user: bool, reached_menu: bool) -> i32 {
    if code == 0 && !stopped_by_user && !reached_menu {
        1
    } else {
        code
    }
}

pub fn find_crash(dir: &Path, since_ms: u64, exit_code: i32, stopped_by_user: bool) -> Option<CrashFile> {
    if stopped_by_user {
        return None;
    }
    let since = since_ms.saturating_sub(2000);
    let mut best: Option<CrashFile> = None;
    for (sub, kind) in [("crash-reports", "crash"), (".", "jvm")] {
        let Ok(read) = fs::read_dir(dir.join(sub)) else { continue };
        for entry in read.flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let wanted = match kind {
                "crash" => name.ends_with(".txt"),
                _ => name.starts_with("hs_err_pid") && name.ends_with(".log"),
            };
            let path = entry.path();
            if !wanted || !util::real_file(&path) {
                continue;
            }
            let Some(at) = mtime_ms(&path) else { continue };
            if at < since {
                continue;
            }
            let better = match &best {
                None => true,
                Some(b) => (b.kind == kind && at > b.at_ms) || (b.kind == "jvm" && kind == "crash"),
            };
            if better {
                best = Some(CrashFile { path: Some(path), kind, at_ms: at });
            }
        }
    }
    if best.is_some() {
        return best;
    }
    if exit_code == 0 || normal_exit_code(exit_code) {
        return None;
    }
    for rel in ["latest.log", "vorda-launch.log"] {
        let path = dir.join("logs").join(rel);
        if !util::real_file(&path) {
            continue;
        }
        let Some(at) = mtime_ms(&path) else { continue };
        if at < since {
            continue;
        }
        if rel == "latest.log" && util::read_tail(&path, 64 * 1024).is_some_and(|t| clean_shutdown(&t)) {
            return None;
        }
        return Some(CrashFile { path: Some(path), kind: "log", at_ms: at });
    }
    Some(CrashFile { path: None, kind: "code", at_ms: util::time_ms() })
}

fn normal_exit_code(code: i32) -> bool {
    // 0xC000013A STATUS_CONTROL_C_EXIT: консоль закрыта/Ctrl+C/выход из системы.
    matches!(code, -1073741510 | 130 | 143)
}

fn mtime_ms(path: &Path) -> Option<u64> {
    let modified = fs::metadata(path).ok()?.modified().ok()?;
    Some(modified.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64)
}

/// Хвост журнала показывает штатное выключение клиента и ни одного признака краша.
fn clean_shutdown(tail: &str) -> bool {
    let lower = tail.to_lowercase();
    let stopped = lower.contains("/info]: stopping!") || lower.contains("/info] [net.minecraft.client.minecraft/]: stopping!");
    stopped && !FATAL_MARKERS.iter().any(|m| lower.contains(m))
}

// ---------------------------------------------------------------------------------------------
// Внешние сигнатуры
// ---------------------------------------------------------------------------------------------

static PLAYBOOKS: RwLock<Vec<Signature>> = RwLock::new(Vec::new());

/// Читает `ai/playbooks.json`: `{ "signatures": [ … ] }` (или просто массив). Неизвестные поля и
/// битые записи пропускаются. `None` — файла нет, он повреждён или в нём нет ни одной годной сигнатуры.
pub fn load_playbooks(path: &Path) -> Option<Vec<Signature>> {
    let value: Value = util::read_json(path, 4 * 1024 * 1024).ok().flatten()?;
    let list = match &value {
        Value::Array(a) => a,
        Value::Object(o) => o.get("signatures")?.as_array()?,
        _ => return None,
    };
    let text = |v: Option<&Value>, max: usize| v.and_then(Value::as_str).map(|s| util::clean_text(s, max)).unwrap_or_default();
    let mut out: Vec<Signature> = Vec::new();
    for item in list {
        let id = text(item.get("id"), 64);
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)) {
            continue;
        }
        let patterns: Vec<String> = item
            .get("patterns")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|p| p.trim().to_lowercase())
            .filter(|p| p.chars().count() >= 3 && p.len() <= 400)
            .collect();
        let actions = item
            .get("actions")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|a| a.trim().to_ascii_lowercase())
            .collect();
        let confidence = item.get("confidence").and_then(Value::as_f64).map(|c| c.clamp(0.0, 1.0) as f32);
        let sig = Signature { title: text(item.get("title"), 120), explain: text(item.get("explain"), 2000), id, patterns, actions, confidence };
        if let Some(old) = out.iter_mut().find(|s| s.id == sig.id) {
            *old = sig;
        } else {
            out.push(sig);
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Запоминает внешние сигнатуры для [`analyze`].
pub fn set_playbooks(signatures: Vec<Signature>) {
    if let Ok(mut guard) = PLAYBOOKS.write() {
        *guard = signatures;
    }
}

// ---------------------------------------------------------------------------------------------
// Анализ
// ---------------------------------------------------------------------------------------------

/// Диагнозы по убыванию уверенности, без повторов `id`. Учитывает сигнатуры из [`set_playbooks`].
/// Ошибки загрузки модов из `latest.log` («Failed to create mod instance» с трассой) — их нет в crash-report, а
/// крах в отчёте после них лишь следствие. Лаунчер добавляет их к тексту отчёта перед разбором.
pub fn loading_errors(log: &str) -> Option<String> {
    let lines: Vec<&str> = log.lines().collect();
    let mut out: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if !lines[i].to_lowercase().contains("failed to create mod instance") {
            i += 1;
            continue;
        }
        out.push(lines[i]);
        let mut j = i + 1;
        while j < lines.len() && j <= i + 40 && !lines[j].trim_start().starts_with('[') {
            out.push(lines[j]);
            j += 1;
        }
        i = j;
    }
    (!out.is_empty()).then(|| out.join("\n"))
}

pub fn analyze(text: &str, ctx: &Context) -> Vec<Diagnosis> {
    let extra = PLAYBOOKS.read().map(|g| g.clone()).unwrap_or_default();
    analyze_with(text, ctx, &extra)
}

/// То же, что [`analyze`], но с явным списком внешних сигнатур.
pub fn analyze_with(text: &str, ctx: &Context, extra: &[Signature]) -> Vec<Diagnosis> {
    let clipped = clip(text);
    let scan = Scan::new(&clipped, ctx);
    let mut out = Out::default();
    scan.java(&mut out);
    scan.memory(&mut out);
    scan.dependencies(&mut out);
    scan.duplicates(&mut out);
    scan.conflicts(&mut out);
    scan.wrong_loader(&mut out);
    scan.mixin(&mut out);
    scan.corrupted(&mut out);
    scan.missing_class(&mut out);
    scan.native(&mut out);
    scan.opengl(&mut out);
    scan.port(&mut out);
    scan.watchdog(&mut out);
    scan.config_broken(&mut out);
    scan.optifine(&mut out);
    scan.concurrent(&mut out);
    scan.mod_construction(&mut out);
    scan.mod_error(&mut out);
    scan.shaders(&mut out);

    for sig in extra {
        if let Some(d) = out.list.iter_mut().find(|d| d.id == sig.id) {
            if !sig.title.is_empty() {
                d.title = sig.title.clone();
            }
            if !sig.explain.is_empty() {
                d.explain = sig.explain.clone();
            }
        } else if sig.patterns.iter().any(|p| scan.lower.contains(p.as_str())) {
            let mut actions = Vec::new();
            for a in &sig.actions {
                for action in scan.action_by_name(a) {
                    if !actions.contains(&action) {
                        actions.push(action);
                    }
                }
            }
            let mods = if sig.actions.iter().any(|a| a == "disable-mod") {
                scan.culprits().into_iter().map(|(m, _)| m.name.clone()).collect()
            } else {
                Vec::new()
            };
            out.add(Diagnosis {
                id: sig.id.clone(),
                title: if sig.title.is_empty() { "Игра вылетела".into() } else { sig.title.clone() },
                explain: sig.explain.clone(),
                confidence: sig.confidence.unwrap_or(0.5),
                mods,
                actions,
            });
        }
    }
    let mut list = out.list;
    list.sort_by(|a, b| b.confidence.partial_cmp(&a.confidence).unwrap_or(std::cmp::Ordering::Equal));
    list
}

/// L11 (скрин 15): разбор ничего не нашёл — вместо «Причину определить не удалось» говорим, что известно
/// (код выхода, есть ли отчёт), и даём действие, которое либо чинит, либо добывает недостающее.
pub fn fallback(kind: &str, code: i32, text: &str, ctx: &Context) -> Diagnosis {
    let lower = text.to_lowercase();
    let game_started = lower.contains("[render thread/") || lower.contains("[main/info]") || lower.contains("loading minecraft") || lower.contains("modlauncher");
    let more_memory = (ctx.max_heap_mb > 0 && ctx.heap_mb > 0)
        .then(|| (ctx.heap_mb + 2048).min(ctx.max_heap_mb).min(12288) / 512 * 512)
        .filter(|mb| *mb > ctx.heap_mb);
    let (id, title, explain, actions): (&str, &str, String, Vec<FixAction>) = match (kind, code) {
        (_, -805306369) => (
            "exit-805306369",
            "Игра зависла и закрылась",
            "Код −805306369: Windows закрыла зависшую игру. Чаще всего ей не хватило памяти или она слишком долго грузила моды. Дай сборке больше памяти; если не поможет — «Исправить с VORDA AI» прочитает журнал целиком.".into(),
            more_memory.map(|mb| FixAction::SetMemory { mb }).into_iter().chain([FixAction::Repair]).collect(),
        ),
        (_, 1) if !game_started => (
            "java-start",
            "Java не запустила игру",
            "Игра закрылась ещё до загрузки Minecraft (код 1), журнала игры нет. Обычно это не та Java или неверные аргументы Java в настройках сборки. Поставь Java заново — лаунчер подберёт нужную версию.".into(),
            vec![FixAction::ReinstallJava, FixAction::Repair],
        ),
        // 0xC0000374 (повреждение кучи), 0xC0000005 (доступ к памяти), 0xC0000409 (переполнение буфера) без hs_err:
        // процесс убил нативный код — почти всегда драйвер видеокарты (Natysik53, 03.12: «нет строки с ошибкой»).
        ("log" | "code", -1073740940 | -1073741819 | -1073740791) if game_started => (
            "native-exit",
            "Игра упала в драйвере видеокарты",
            format!(
                "Код выхода {code}: игра упала не в Java, а в нативном коде — чаще всего в драйвере видеокарты. \
                 Обнови драйвер с сайта Intel, AMD или NVIDIA, выключи шейдеры и оверлеи (Discord, MSI Afterburner); \
                 облегчённые настройки снижают нагрузку на драйвер."
            ),
            vec![FixAction::DisableShaders, FixAction::Tuning { profile: "weak".into() }, FixAction::OpenLogs],
        ),
        ("jvm", _) => (
            "jvm-crash",
            "Java аварийно завершилась",
            "Падение внутри самой Java (файл hs_err). Чаще всего это драйвер видеокарты, оверлей (Discord, MSI Afterburner) или повреждённая Java. Обнови драйвер с сайта производителя, выключи оверлеи; облегчённые настройки снижают нагрузку на драйвер.".into(),
            vec![FixAction::Tuning { profile: "weak".into() }, FixAction::ReinstallJava],
        ),
        (_, -1) => (
            "exit-minus-1",
            "Игра упала на коде мода",
            "Код −1: Java остановилась из-за ошибки, но отчёт о краше не записан. Чаще всего виноват испорченный или подменённый файл мода. «Починить сборку» сверит файлы модов и докачает испорченные; не поможет — «Исправить с VORDA AI» разберёт журнал.".into(),
            vec![FixAction::Repair, FixAction::OpenLogs],
        ),
        _ => (
            "no-error-line",
            "Игра закрылась без явной ошибки",
            format!(
                "В журнале нет строки с ошибкой{} — похоже, игра зависла или её закрыли. «Починить сборку» сверит файлы; если вылет повторится, «Исправить с VORDA AI» прочитает журнал целиком и предложит шаги.",
                if code != 0 { format!(" (код выхода {code})") } else { String::new() }
            ),
            vec![FixAction::Repair, FixAction::OpenLogs],
        ),
    };
    diag(id, title, explain, 0.3, Vec::new(), actions)
}

/// Короткий заголовок для окна «Игра вылетела».
pub fn title_for(kind: &str, diagnoses: &[Diagnosis]) -> String {
    if let Some(top) = diagnoses.first() {
        let title = match top.id.as_str() {
            "memory" => "Игре не хватило памяти",
            "native-memory" => "Компьютеру не хватило памяти",
            "heap-reserve" => "Java не смогла выделить память",
            "java-version" => "Не та версия Java",
            "missing-dependency" => "Не хватает мода",
            "wrong-minecraft" => "Мод для другой версии Minecraft",
            "loader-version" => "Нужен другой загрузчик модов",
            "duplicate" => "Мод установлен дважды",
            "conflict" => "Моды несовместимы",
            "wrong-loader" => "Мод для другого загрузчика",
            "mixin" | "mod-error" => "Мод сломал игру",
            "corrupted" | "missing-class" => "Файлы игры повреждены",
            "missing-library" => "Моду чего-то не хватает",
            "driver" | "opengl" => "Проблема с видеодрайвером",
            "native-crash" => "Игра упала вне Java",
            "port" => "Порт уже занят",
            "watchdog" => "Мир завис",
            "optifine" => "OptiFine мешает другим модам",
            "concurrent" => "Моды мешают друг другу",
            "load-race" => "Случайный сбой при загрузке",
            "mod-construction" => "Мод не загрузился",
            "config-broken" => "Повреждён файл настроек мода",
            "shaders" => "Шейдеры уронили игру",
            _ => "",
        };
        if !title.is_empty() {
            return title.into();
        }
        if !top.title.is_empty() {
            return top.title.chars().take(60).collect();
        }
    }
    match kind {
        "jvm" => "Java аварийно завершилась",
        "log" | "code" => "Игра закрылась с ошибкой",
        _ => "Игра вылетела",
    }
    .into()
}

/// Кусок журнала вокруг первой причины: ~четверть строк до неё, остальное — после.
/// Если причину не нашли — хвост журнала.
pub fn excerpt(text: &str, max_lines: usize) -> String {
    let max_lines = if max_lines == 0 { 30 } else { max_lines };
    let lines: Vec<&str> = text.lines().collect();
    let found = first_cause(&lines);
    let start = match found {
        Some(i) => i.saturating_sub(max_lines / 4),
        None => lines.len().saturating_sub(max_lines),
    };
    let end = (start + max_lines).min(lines.len());
    lines[start..end]
        .iter()
        .map(|l| {
            let l = l.trim_end();
            if l.chars().count() > 300 { format!("{}…", l.chars().take(300).collect::<String>()) } else { l.to_string() }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn first_cause(lines: &[&str]) -> Option<usize> {
    let lower: Vec<String> = lines.iter().map(|l| l.to_lowercase()).collect();
    let find = |pred: &dyn Fn(&str) -> bool| lower.iter().position(|l| pred(l));
    // Сначала самые ясные места: описание отчёта, проблемный кадр hs_err, списки ошибок загрузчиков.
    let strong = [
        "description:",
        "problematic frame:",
        "there is insufficient memory",
        "incompatible mod set",
        "some of your mods are incompatible",
        "missing or unsupported mandatory dependencies",
        "found duplicate mods",
        "a single server tick took",
        "failed to bind to port",
    ];
    for marker in strong {
        if let Some(i) = find(&|l: &str| l.contains(marker) && !(marker == "description:" && l.contains("description: none"))) {
            return Some(i);
        }
    }
    // Дальше — только строки, относящиеся к ошибкам (не стеки под INFO/WARN).
    let mask = failure_mask(&lower);
    lower.iter().enumerate().position(|(i, l)| {
        mask[i]
            && (l.contains("/fatal]")
                || l.contains("exception in thread")
                || l.trim_start().starts_with("caused by:")
                || l.contains("mixin apply")
                || l.contains("outofmemoryerror")
                || is_exception_header(l))
    })
}

/// Какие строки относятся к ошибке: всё, кроме INFO/WARN/DEBUG-записей и того, что идёт под ними
/// (их стеки — пойманные и неопасные исключения), и кроме необязательных интеграций JEI.
fn failure_mask(lower_lines: &[String]) -> Vec<bool> {
    let mut mask = Vec::with_capacity(lower_lines.len());
    let mut noisy = false;
    for l in lower_lines {
        let header = l.trim_start().starts_with('[');
        if header && (l.contains("/info]") || l.contains("/warn]") || l.contains("/debug]") || l.contains("/trace]")) {
            noisy = true;
            mask.push(false);
            continue;
        }
        if header && (l.contains("/error]") || l.contains("/fatal]")) {
            noisy = false;
        }
        // Необязательные интеграции JEI: ошибка поймана, игра грузится дальше.
        if l.contains("pluginfinder") && l.contains("failed to load") {
            noisy = true;
        }
        mask.push(!noisy);
    }
    mask
}

/// «java.lang.IllegalStateException: …» в начале строки.
fn is_exception_header(lower: &str) -> bool {
    let t = lower.trim_start();
    let head = t.split([':', ' ']).next().unwrap_or("");
    head.contains('.') && (head.ends_with("exception") || head.ends_with("error")) && !head.starts_with("at ")
}

// ---------------------------------------------------------------------------------------------
// Внутренности анализа
// ---------------------------------------------------------------------------------------------

/// Признаки того, что игра действительно упала (а не просто ругнулась в журнал).
const FATAL_MARKERS: &[&str] = &[
    "---- minecraft crash report ----",
    "#@!@# game crashed!",
    "/fatal]",
    "exception in thread \"main\"",
    "exception in thread \"render thread\"",
    "exception in thread \"client thread\"",
    "a fatal error has been detected by the java runtime environment",
    "mod loading has failed",
    "mod loading error has occurred",
    "incompatible mod set",
    "some of your mods are incompatible",
    "exception in server tick loop",
    "encountered an unexpected exception",
    "reported exception thrown",
    "unreported exception thrown",
    "failed to start the minecraft server",
    "could not create the java virtual machine",
    "error occurred during initialization of vm",
    "crash report saved to",
    "missing or unsupported mandatory dependencies",
    "missingmodsexception",
    "modloadingexception",
    "loadingfailedexception",
    "formattedexception",
    "there is insufficient memory for the java runtime",
];

#[derive(Default)]
struct Out {
    list: Vec<Diagnosis>,
}

impl Out {
    fn add(&mut self, d: Diagnosis) {
        if !self.list.iter().any(|x| x.id == d.id) {
            self.list.push(d);
        }
    }
    fn has(&self, id: &str) -> bool {
        self.list.iter().any(|d| d.id == id)
    }
    fn has_any(&self, ids: &[&str]) -> bool {
        ids.iter().any(|id| self.has(id))
    }
}

fn diag(id: &str, title: &str, explain: String, confidence: f32, mods: Vec<String>, actions: Vec<FixAction>) -> Diagnosis {
    Diagnosis { id: id.into(), title: title.into(), explain, confidence, mods, actions }
}

struct Dep {
    requester: Option<String>,
    target: String,
    missing: bool,
    range: String,
}

struct Scan<'a> {
    lines: Vec<&'a str>,
    lower_lines: Vec<String>,
    /// Строки, которые относятся к ошибке (без INFO/WARN/DEBUG-блоков и их стеков).
    failure: Vec<usize>,
    lower: String,
    fatal: bool,
    ctx: &'a Context,
}

impl<'a> Scan<'a> {
    fn new(text: &'a str, ctx: &'a Context) -> Self {
        let lines: Vec<&'a str> = text.lines().collect();
        let lower_lines: Vec<String> = lines.iter().map(|l| l.to_lowercase()).collect();
        let lower = lower_lines.join("\n");
        let fatal = FATAL_MARKERS.iter().any(|m| lower.contains(m));
        let failure = failure_mask(&lower_lines).into_iter().enumerate().filter(|(_, f)| *f).map(|(i, _)| i).collect();
        Scan { lines, lower_lines, failure, lower, fatal, ctx }
    }

    fn failure_lines(&self) -> impl Iterator<Item = (usize, &str)> + '_ {
        self.failure.iter().map(move |&i| (i, self.lower_lines[i].as_str()))
    }

    fn failure_has(&self, needles: &[&str]) -> Option<usize> {
        self.failure_lines().find(|(_, l)| needles.iter().any(|n| l.contains(n))).map(|(i, _)| i)
    }

    fn has(&self, needle: &str) -> bool {
        self.lower.contains(needle)
    }

    // --- поиск модов ---

    fn find_mod(&self, token: &str) -> Option<&'a ContentItem> {
        let token = token.trim().trim_matches(|c: char| "'\"()[]{},;:!".contains(c));
        let token = token.rsplit(['/', '\\']).next().unwrap_or(token);
        if token.len() < 2 {
            return None;
        }
        let norm = |s: &str| s.to_lowercase().replace('-', "_");
        let t = norm(token);
        let pool = || self.ctx.mods.iter().filter(|m| m.enabled).chain(self.ctx.mods.iter().filter(|m| !m.enabled));
        if t.ends_with(".jar") || t.ends_with(".disabled") {
            let t = t.trim_end_matches(".disabled");
            return pool().find(|m| norm(&m.file) == t);
        }
        pool()
            .find(|m| m.mod_id.as_deref().is_some_and(|id| norm(id) == t))
            .or_else(|| pool().find(|m| norm(&m.name) == t))
    }

    /// Возможные виновники по трассе и отчёту, от самых надёжных. (мод, уверенность)
    fn culprits(&self) -> Vec<(&'a ContentItem, f32)> {
        let mut found: Vec<(&ContentItem, f32)> = Vec::new();
        let push = |m: Option<&'a ContentItem>, c: f32, found: &mut Vec<(&'a ContentItem, f32)>| {
            if let Some(m) = m {
                if m.mod_id.as_deref().is_some_and(is_builtin) {
                    return;
                }
                if !found.iter().any(|(x, _)| x.file == m.file) {
                    found.push((m, c));
                }
            }
        };
        // Отчёт Forge/NeoForge: «-- MOD x --», «Mod File: …jar», «Failure message: Name (id) …».
        for (i, l) in self.lower_lines.iter().enumerate() {
            let raw = self.lines[i];
            if let Some(rest) = l.trim().strip_prefix("-- mod ") {
                push(self.find_mod(rest.trim_end_matches(" --").trim()), 0.8, &mut found);
            } else if l.trim_start().starts_with("mod file:") {
                for jar in jar_tokens(raw) {
                    push(self.find_mod(jar), 0.8, &mut found);
                }
            } else if l.trim_start().starts_with("failure message:") {
                for id in paren_ids(raw) {
                    push(self.find_mod(&id), 0.75, &mut found);
                }
            }
        }
        // «Suspected Mod(s):» и строки «Name (id), Version: …» под ним.
        for (i, l) in self.lower_lines.iter().enumerate() {
            if !l.contains("suspected mod") {
                continue;
            }
            for j in i..(i + 6).min(self.lines.len()) {
                if j > i && !self.lines[j].starts_with([' ', '\t']) {
                    break;
                }
                let text = if j == i { self.lines[j].split_once(':').map(|x| x.1).unwrap_or("") } else { self.lines[j] };
                for id in paren_ids(text) {
                    push(self.find_mod(&id), 0.7, &mut found);
                }
            }
        }
        // Кадры стека в блоке ошибки: TRANSFORMER/modid@ver, ~[file.jar:?], пакеты с modId.
        let mut package_hits = Vec::new();
        for (i, l) in self.failure_lines().take(4000) {
            let t = l.trim_start();
            if !t.starts_with("at ") {
                continue;
            }
            let raw = self.lines[i];
            if let Some(pos) = l.find("transformer/") {
                let id: String = l[pos + 12..].chars().take_while(|c| *c != '@' && *c != '/').collect();
                push(self.find_mod(&id), 0.6, &mut found);
            }
            for jar in jar_tokens(raw) {
                push(self.find_mod(jar), 0.6, &mut found);
            }
            let frame = t[3..].split('(').next().unwrap_or("");
            let frame = frame.rsplit('/').next().unwrap_or(frame);
            for seg in frame.split('.').filter(|s| s.len() >= 4 && !GENERIC_SEGMENTS.contains(s)) {
                if let Some(m) = self.ctx.mods.iter().find(|m| m.mod_id.as_deref().is_some_and(|id| id.replace('-', "_") == seg)) {
                    package_hits.push(m);
                }
            }
        }
        for m in package_hits {
            push(Some(m), 0.45, &mut found);
        }
        // Библиотеки и прослойки часто мелькают в трассе транзитом — в конец списка.
        found.sort_by_key(|(m, _)| m.mod_id.as_deref().is_some_and(|id| PASSTHROUGH.contains(&id)));
        found
    }

    fn disable_actions(mods: &[&ContentItem]) -> Vec<FixAction> {
        mods.iter().map(|m| FixAction::DisableMod { file: m.file.clone() }).collect()
    }

    // --- сигнатуры ---

    fn java(&self, out: &mut Out) {
        let mut need: Option<u32> = None;
        let mut have: Option<u32> = self.ctx.java_major;
        if let Some(pos) = self.lower.find("class file version ") {
            need = leading_number(&self.lower[pos + 19..]).filter(|n| *n > 44).map(|n| n - 44);
            if let Some(p2) = self.lower.find("recognizes class file versions up to ") {
                have = leading_number(&self.lower[p2 + 37..]).filter(|n| *n > 44).map(|n| n - 44).or(have);
            }
        }
        for d in self.parse_deps() {
            if d.target == "java" {
                need = need.or_else(|| leading_number_anywhere(&d.range));
            }
        }
        let generic = self.has("unsupportedclassversionerror") || self.has("incompatible java");
        if need.is_none() && !generic {
            return;
        }
        let explain = match (need, have) {
            (Some(n), Some(h)) => format!("Сборке нужна Java {n}, а игра запустилась на Java {h}. Лаунчер переустановит подходящую Java."),
            (Some(n), None) => format!("Сборке нужна Java {n}, а игра запустилась на другой. Лаунчер переустановит подходящую Java."),
            _ => "Игра запустилась не на той версии Java. Для 1.20.5 и новее нужна Java 21, для 1.18–1.20.4 — Java 17, \
                  для 1.16 и старше — Java 8. Лаунчер переустановит подходящую."
                .into(),
        };
        out.add(diag("java-version", "Не та версия Java", explain, 0.95, vec![], vec![FixAction::ReinstallJava]));
    }

    fn memory_actions(&self) -> (Vec<FixAction>, Option<u32>) {
        let ctx = self.ctx;
        let target = ctx.heap_mb.saturating_add(2048);
        let target = if ctx.max_heap_mb > 0 { target.min(ctx.max_heap_mb) } else { target };
        if target > ctx.heap_mb {
            (vec![FixAction::SetMemory { mb: target }], Some(target))
        } else {
            (vec![FixAction::Tuning { profile: "weak".into() }], None)
        }
    }

    fn memory(&self, out: &mut Out) {
        let heap = self.ctx.heap_mb;
        if self.has("could not reserve enough space for") || self.has("invalid maximum heap size") || self.has("initial heap size set to a larger value") {
            let lower = heap.saturating_sub(2048).max(2048);
            let mut actions = Vec::new();
            if heap > 0 && lower < heap {
                actions.push(FixAction::SetMemory { mb: lower });
            }
            actions.push(FixAction::ReinstallJava);
            out.add(diag(
                "heap-reserve",
                "Java не смогла выделить память",
                "Java не смогла забрать столько памяти, сколько ей выделено. Так бывает, если памяти дали больше, \
                 чем свободно, или запущена 32-битная Java. Уменьши память на 1–2 ГБ — или пусть лаунчер поставит 64-битную Java."
                    .into(),
                0.9,
                vec![],
                actions,
            ));
            return;
        }
        let native = [
            "unable to create native thread",
            "unable to create new native thread",
            "outofmemoryerror: direct buffer memory",
            "cannot reserve direct buffer memory",
            "native memory allocation (malloc) failed",
            "native memory allocation (mmap) failed",
            "there is insufficient memory for the java runtime",
            "out of swap space",
        ];
        if native.iter().any(|n| self.has(n)) {
            let mut actions = Vec::new();
            if heap > 4096 {
                actions.push(FixAction::SetMemory { mb: heap.saturating_sub(2048).max(4096) });
            }
            actions.push(FixAction::Tuning { profile: "weak".into() });
            out.add(diag(
                "native-memory",
                "Компьютеру не хватило памяти",
                "Закончилась память самого компьютера, а не та, что выделена игре. Закрой браузер и другие тяжёлые \
                 программы. Если игре выделено слишком много, Windows не хватает на остальное — тогда лучше дать игре чуть меньше."
                    .into(),
                0.85,
                vec![],
                actions,
            ));
            return;
        }
        let heap_oom = self.has("java.lang.outofmemoryerror") || self.has("gc overhead limit exceeded") || self.has("outofmemoryerror: java heap space");
        if !heap_oom {
            return;
        }
        let (actions, target) = self.memory_actions();
        let explain = match target {
            Some(t) if heap > 0 => format!(
                "Игра съела всю выделенную память ({} ГБ) и упала. Дай ей {} ГБ — лаунчер поставит это сам.",
                gb(heap),
                gb(t)
            ),
            Some(t) => format!("Игра съела всю выделенную память и упала. Дай ей {} ГБ — лаунчер поставит это сам.", gb(t)),
            None => format!(
                "Игре уже выделено столько памяти, сколько можно на этом компьютере ({} ГБ), и всё равно мало. \
                 Закрой браузер и другие программы, а лаунчер включит облегчённые настройки «Для слабых ПК».",
                gb(heap)
            ),
        };
        out.add(diag("memory", "Игре не хватило памяти", explain, 0.9, vec![], actions));
    }

    /// Разбор сообщений загрузчиков о зависимостях (Fabric/Quilt, Forge/NeoForge 1.13+, Forge 1.12).
    fn parse_deps(&self) -> Vec<Dep> {
        let mut deps = Vec::new();
        for (i, l) in self.lower_lines.iter().enumerate() {
            let raw = self.lines[i];
            // Fabric: « - Mod 'Sodium Extra' (sodium-extra) 0.5.1 requires any version of fabric-api, which is missing!»
            if l.contains(" requires ") && (l.contains("which is missing") || l.contains("but only the wrong version") || l.contains(", but only")) {
                let requester = paren_ids(raw).into_iter().next().or_else(|| quoted_after(raw, "Mod '"));
                let start = l.find(" requires ").map(|p| p + 10).unwrap_or(0);
                let end = l.find(", which is missing").or_else(|| l.find(", but only")).unwrap_or(l.len());
                if start < end {
                    let what = &raw[start..end];
                    let (range, target) = match what.rfind(" of ") {
                        Some(p) => (&what[..p], &what[p + 4..]),
                        None => ("", what),
                    };
                    let target = paren_ids(target).pop().unwrap_or_else(|| {
                        target.trim().trim_start_matches("mod ").trim_matches(['\'', '"', ' ']).to_lowercase()
                    });
                    if valid_id(&target) {
                        deps.push(Dep { requester, target, missing: l.contains("which is missing"), range: range.to_string() });
                    }
                }
                continue;
            }
            // Fabric: «- Install fabric-api, any version.»
            if let Some(rest) = l.trim_start().strip_prefix("- install ") {
                let target = rest.split([',', ' ']).next().unwrap_or("").trim_matches(['\'', '"']).to_string();
                if valid_id(&target) {
                    deps.push(Dep { requester: None, target, missing: true, range: String::new() });
                }
                continue;
            }
            // Forge/NeoForge: «Mod ID: 'architectury', Requested by: 'rei', Expected range: '[9,)', Actual version: '[MISSING]'»
            if l.contains("mod id: '") && l.contains("requested by: '") {
                let target = quoted_after(raw, "Mod ID: '").unwrap_or_default().to_lowercase();
                let requester = quoted_after(raw, "Requested by: '").map(|s| s.to_lowercase());
                let range = quoted_after(raw, "Expected range: '").unwrap_or_default();
                let actual = quoted_after(raw, "Actual version: '").unwrap_or_default().to_lowercase();
                if valid_id(&target) {
                    let missing = actual.contains("missing") || actual.contains("none") || actual.is_empty();
                    deps.push(Dep { requester, target, missing, range });
                }
                continue;
            }
            // Forge 1.12: «MissingModsException: Mod thermalexpansion (Thermal Expansion) requires [cofhcore@[4.6.3,), …]»
            if l.contains("missingmodsexception") && l.contains(" requires [") {
                let requester = l.split("mod ").nth(1).and_then(|s| s.split_whitespace().next()).map(str::to_string);
                let list = &l[l.find(" requires [").unwrap_or(0) + 11..];
                for target in top_level_ids(list) {
                    deps.push(Dep { requester: requester.clone(), target, missing: true, range: String::new() });
                }
            }
        }
        deps
    }

    fn dependencies(&self, out: &mut Out) {
        let deps = self.parse_deps();
        if deps.is_empty() {
            return;
        }
        let name_of = |id: &Option<String>| -> Option<(String, Option<String>)> {
            let id = id.as_ref()?;
            match self.find_mod(id) {
                Some(m) => Some((m.name.clone(), Some(m.file.clone()))),
                None => Some((id.clone(), None)),
            }
        };
        let mut install: Vec<String> = Vec::new();
        let mut requesters: Vec<(String, Option<String>)> = Vec::new();
        let mut wrong_mc: Vec<(String, Option<String>)> = Vec::new();
        let mut wrong_loader: Vec<(String, Option<String>)> = Vec::new();
        let mut wrong_version = false;
        for d in &deps {
            let who = name_of(&d.requester).filter(|(n, _)| !is_builtin(&n.to_lowercase()));
            match d.target.as_str() {
                "java" => {}
                "minecraft" => wrong_mc.extend(who),
                t if is_builtin(t) => wrong_loader.extend(who),
                t => {
                    if !install.iter().any(|x| x == t) {
                        install.push(t.to_string());
                    }
                    wrong_version |= !d.missing;
                    requesters.extend(who);
                }
            }
        }
        let dedup = |v: &mut Vec<(String, Option<String>)>| {
            let mut seen = std::collections::BTreeSet::new();
            v.retain(|(n, _)| seen.insert(n.clone()));
        };
        dedup(&mut requesters);
        dedup(&mut wrong_mc);
        dedup(&mut wrong_loader);
        let disable = |v: &[(String, Option<String>)]| -> Vec<FixAction> {
            v.iter().filter_map(|(_, f)| f.clone()).map(|file| FixAction::DisableMod { file }).collect()
        };
        if !install.is_empty() {
            let names: Vec<String> = requesters.iter().map(|(n, _)| n.clone()).collect();
            let list = install.join(", ");
            let explain = if names.is_empty() {
                format!("В сборке не хватает {list}. Лаунчер может доустановить недостающее.")
            } else if wrong_version {
                format!("{} нужен {list} подходящей версии. Лаунчер может поставить нужную версию — или выключи мод, которому она нужна.", names.join(", "))
            } else {
                format!("{} не работает без {list}. Лаунчер может доустановить — или выключи мод, которому это нужно.", names.join(", "))
            };
            let mut actions: Vec<FixAction> = install.iter().map(|id| FixAction::InstallDependency { mod_id: id.clone() }).collect();
            actions.extend(disable(&requesters));
            out.add(diag("missing-dependency", "Не хватает мода", explain, 0.9, names, actions));
        }
        if !wrong_mc.is_empty() {
            let names: Vec<String> = wrong_mc.iter().map(|(n, _)| n.clone()).collect();
            let mc = self.ctx.minecraft.as_deref().map(|v| format!(" {v}")).unwrap_or_default();
            out.add(diag(
                "wrong-minecraft",
                "Мод для другой версии Minecraft",
                format!("{} сделан для другой версии игры, чем Minecraft{mc} в этой сборке. Выключи его или поставь версию под свою игру.", names.join(", ")),
                0.85,
                names,
                disable(&wrong_mc),
            ));
        }
        if !wrong_loader.is_empty() {
            let names: Vec<String> = wrong_loader.iter().map(|(n, _)| n.clone()).collect();
            let mut actions = disable(&wrong_loader);
            actions.push(FixAction::OpenLogs);
            out.add(diag(
                "loader-version",
                "Нужен другой загрузчик модов",
                format!("{} ждёт более новую (или другую) версию загрузчика модов, чем стоит в сборке. Выключи мод или обнови загрузчик.", names.join(", ")),
                0.8,
                names,
                actions,
            ));
        }
    }

    fn duplicates(&self, out: &mut Out) {
        let markers = ["found duplicate mods", "duplicate mods found", "duplicatemodsfoundexception", "found in multiple files", "duplicate mod id", "with duplicate id"];
        let Some(at) = self.failure_has(&markers) else { return };
        let mut ids: Vec<String> = Vec::new();
        let mut files: Vec<&ContentItem> = Vec::new();
        for i in at..(at + 15).min(self.lines.len()) {
            let raw = self.lines[i];
            if let Some(id) = quoted_after(raw, "Mod ID: '") {
                ids.push(id.to_lowercase());
            }
            for jar in jar_tokens(raw) {
                if let Some(m) = self.find_mod(jar) {
                    if !files.iter().any(|f| f.file == m.file) {
                        files.push(m);
                    }
                }
            }
        }
        // Группы по modId: из журнала, иначе из самих модов сборки.
        let mut groups: Vec<Vec<&ContentItem>> = Vec::new();
        let enabled: Vec<&ContentItem> = self.ctx.mods.iter().filter(|m| m.enabled).collect();
        let mut keys: Vec<String> = ids.clone();
        keys.extend(files.iter().filter_map(|f| f.mod_id.clone()));
        if keys.is_empty() {
            keys.extend(enabled.iter().filter_map(|m| m.mod_id.clone()));
        }
        keys.sort();
        keys.dedup();
        for key in keys {
            let group: Vec<&ContentItem> = enabled.iter().copied().filter(|m| m.mod_id.as_deref() == Some(key.as_str())).collect();
            if group.len() > 1 {
                groups.push(group);
            }
        }
        let mut names = Vec::new();
        let mut actions = Vec::new();
        for mut group in groups {
            // Оставляем самую новую версию, остальные выключаем.
            group.sort_by(|a, b| compare_versions(b.version.as_deref().unwrap_or("0"), a.version.as_deref().unwrap_or("0")));
            names.push(group[0].name.clone());
            actions.extend(Self::disable_actions(&group[1..]));
        }
        if actions.is_empty() {
            actions.push(FixAction::OpenLogs);
        }
        let explain = if names.is_empty() {
            "В папке mods лежат две копии одного мода. Оставь одну — самую новую.".to_string()
        } else {
            format!("В папке mods лежат две копии: {}. Лаунчер выключит старые и оставит самую новую.", names.join(", "))
        };
        out.add(diag("duplicate", "Мод установлен дважды", explain, 0.85, names, actions));
    }

    fn conflicts(&self, out: &mut Out) {
        if !self.fatal {
            return;
        }
        for (i, l) in self.lower_lines.iter().enumerate() {
            if !(l.contains(" is incompatible with ") || l.contains(" conflicts with ")) || !l.contains("mod") {
                continue;
            }
            let raw = self.lines[i];
            let ids = paren_ids(raw);
            let (a, b) = match ids.as_slice() {
                [a, .., b] => (a.clone(), b.clone()),
                _ => {
                    let split = if l.contains(" is incompatible with ") { " is incompatible with " } else { " conflicts with " };
                    let p = l.find(split).unwrap_or(0);
                    let a = l[..p].split_whitespace().last().unwrap_or("").trim_matches(['\'', '"']).to_string();
                    let b = l[p + split.len()..].split_whitespace().find(|w| !matches!(*w, "mod" | "any" | "version" | "of")).unwrap_or("");
                    (a, b.trim_matches(['\'', '"', '!', ',', '.']).to_string())
                }
            };
            let (ma, mb) = (self.find_mod(&a), self.find_mod(&b));
            let name = |m: Option<&ContentItem>, id: &str| m.map(|m| m.name.clone()).unwrap_or_else(|| id.to_string());
            let (na, nb) = (name(ma, &a), name(mb, &b));
            let mods: Vec<&ContentItem> = [mb, ma].into_iter().flatten().collect();
            let mut actions = Self::disable_actions(&mods);
            if actions.is_empty() {
                actions.push(FixAction::OpenLogs);
            }
            out.add(diag(
                "conflict",
                "Моды несовместимы",
                format!("{na} не работает вместе с {nb}. Выключи один из них — обычно тот, без которого проще обойтись."),
                0.8,
                vec![na, nb],
                actions,
            ));
            return;
        }
    }

    fn wrong_loader(&self, out: &mut Out) {
        if !self.fatal {
            return;
        }
        let markers = [
            "is not a valid mod file",
            "is a fabric mod",
            "is a forge mod",
            "is a neoforge mod",
            "is a quilt mod",
            "fabric mod and cannot be loaded",
            "this mod is for fabric",
            "this mod is for forge",
            "was designed for forge",
            "was designed for fabric",
            "was designed for neoforge",
        ];
        let Some(i) = self.failure_has(&markers) else { return };
        let mods: Vec<&ContentItem> = jar_tokens(self.lines[i]).into_iter().filter_map(|j| self.find_mod(j)).collect();
        let names: Vec<String> = mods.iter().map(|m| m.name.clone()).collect();
        let mut actions = Self::disable_actions(&mods);
        if actions.is_empty() {
            actions.push(FixAction::OpenLogs);
        }
        let who = if names.is_empty() { "Один из модов".to_string() } else { names.join(", ") };
        out.add(diag(
            "wrong-loader",
            "Мод для другого загрузчика",
            format!("{who} сделан для другого загрузчика (например, для Fabric, а сборка на Forge). Выключи его и поставь версию под загрузчик сборки."),
            0.8,
            names,
            actions,
        ));
    }

    fn mixin(&self, out: &mut Out) {
        if !self.fatal {
            return;
        }
        let markers = [
            "mixin apply failed",
            "mixin apply for mod",
            "mixinapplyerror",
            "invalidinjectionexception",
            "injectionerror",
            "mixintransformererror",
            "invalidmixinexception",
            "critical injection failure",
            "mixin prepare failed",
            "mixinprepareerror",
        ];
        let hits: Vec<usize> = self.failure_lines().filter(|(_, l)| markers.iter().any(|m| l.contains(m))).map(|(i, _)| i).collect();
        if hits.is_empty() {
            return;
        }
        let mut mods: Vec<&ContentItem> = Vec::new();
        let mut unknown: Vec<String> = Vec::new();
        for &i in hits.iter().take(20) {
            let l = &self.lower_lines[i];
            let mut cands: Vec<String> = Vec::new();
            for key in ["mixin apply for mod ", "from mod "] {
                let mut rest = l.as_str();
                while let Some(p) = rest.find(key) {
                    rest = &rest[p + key.len()..];
                    cands.push(rest.split([' ', ',', ']', ':']).next().unwrap_or("").to_string());
                }
            }
            for word in l.split(|c: char| c.is_whitespace() || "[](),'\"".contains(c)) {
                let word = word.split(':').next().unwrap_or("");
                if word.ends_with(".json") && word.contains("mixin") {
                    let base = word.trim_end_matches(".json");
                    let parts: Vec<&str> = base.split('.').filter(|p| !matches!(*p, "mixins" | "mixin")).collect();
                    if let Some(first) = parts.first() {
                        cands.push(first.to_string());
                        cands.push(first.split(['-', '_']).next().unwrap_or("").to_string());
                    }
                }
            }
            for c in cands.into_iter().filter(|c| c.len() >= 2) {
                match self.find_mod(&c) {
                    Some(m) if !mods.iter().any(|x| x.file == m.file) => mods.push(m),
                    Some(_) => {}
                    None if valid_id(&c) && !unknown.contains(&c) && !is_builtin(&c) => unknown.push(c),
                    None => {}
                }
            }
        }
        let names: Vec<String> = mods.iter().map(|m| m.name.clone()).collect();
        let first = mods.first().copied();
        let (explain, confidence, actions) = match first {
            Some(m) => (
                format!(
                    "Мод {} не смог встроиться в код игры (ошибка Mixin). Обычно он не подходит к версии игры или конфликтует с другим модом. \
                     Выключи его или обнови.",
                    m.name
                ),
                0.75,
                vec![FixAction::DisableMod { file: m.file.clone() }],
            ),
            None => {
                let hint = unknown.first().map(|u| format!(" Судя по журналу, это {u}.")).unwrap_or_default();
                (
                    format!("Один из модов не смог встроиться в код игры (ошибка Mixin): версии модов и игры не сходятся.{hint}"),
                    0.55,
                    vec![FixAction::OpenLogs],
                )
            }
        };
        out.add(diag("mixin", "Мод сломал игру", explain, confidence, names, actions));
    }

    fn corrupted(&self, out: &mut Out) {
        let markers = [
            "java.util.zip.zipexception",
            "zip end header not found",
            "invalid loc header",
            "invalid cen header",
            "zip file is empty",
            "error in opening zip file",
            "truncated class file",
            "unexpected end of zlib input stream",
            "incompatible magic value",
            "java.util.zip.dataformatexception",
            "could not find or load main class",
            "invalid or corrupt jarfile",
        ];
        let Some(i) = self.failure_has(&markers) else { return };
        let mut mods = Vec::new();
        for j in i.saturating_sub(2)..(i + 4).min(self.lines.len()) {
            for jar in jar_tokens(self.lines[j]) {
                if let Some(m) = self.find_mod(jar) {
                    if !mods.iter().any(|x: &&ContentItem| x.file == m.file) {
                        mods.push(m);
                    }
                }
            }
        }
        let mut actions = vec![FixAction::Repair];
        actions.extend(Self::disable_actions(&mods));
        let names: Vec<String> = mods.iter().map(|m| m.name.clone()).collect();
        let explain = if names.is_empty() {
            "Какой-то файл игры повреждён или скачался не до конца. Лаунчер проверит файлы и перекачает битые.".to_string()
        } else {
            format!("Файл мода {} повреждён или скачался не до конца. Лаунчер проверит файлы сборки и перекачает битые.", names.join(", "))
        };
        out.add(diag("corrupted", "Файлы игры повреждены", explain, 0.8, names, actions));
    }

    fn missing_class(&self, out: &mut Out) {
        if !self.fatal || out.has_any(&["missing-dependency", "wrong-minecraft", "corrupted", "wrong-loader", "java-version"]) {
            return;
        }
        let mut class: Option<String> = None;
        for (_, l) in self.failure_lines() {
            for key in ["classnotfoundexception: ", "noclassdeffounderror: "] {
                if let Some(p) = l.find(key) {
                    let name: String = l[p + key.len()..].chars().take_while(|c| c.is_alphanumeric() || "._/$".contains(*c)).collect();
                    if !name.is_empty() && class.is_none() {
                        class = Some(name.replace('/', "."));
                    }
                }
            }
        }
        let Some(class) = class else { return };
        let core = ["net.minecraft.", "com.mojang.", "net.minecraftforge.", "net.neoforged.", "net.fabricmc.", "cpw.mods.", "org.lwjgl.", "org.quiltmc."];
        let culprits = self.culprits();
        let top: Vec<&ContentItem> = culprits.iter().take(1).map(|(m, _)| *m).collect();
        let names: Vec<String> = top.iter().map(|m| m.name.clone()).collect();
        let short = class.rsplit('.').next().unwrap_or(&class).to_string();
        if core.iter().any(|c| class.starts_with(c)) {
            let mut actions = Self::disable_actions(&top);
            actions.push(FixAction::Repair);
            let explain = match names.first() {
                Some(n) => format!("Игра не нашла свой класс {short}. Скорее всего, мод {n} сделан для другой версии Minecraft — выключи его. Если не поможет, лаунчер проверит файлы игры."),
                None => format!("Игра не нашла свой класс {short}: файлы игры повреждены или какой-то мод сделан для другой версии Minecraft. Лаунчер проверит файлы."),
            };
            out.add(diag("missing-class", "Файлы игры повреждены", explain, 0.55, names, actions));
        } else {
            let mut actions = Self::disable_actions(&top);
            actions.push(FixAction::OpenLogs);
            let explain = match names.first() {
                Some(n) => format!("Мод {n} не нашёл нужный ему код ({short}). Обычно не хватает мода-библиотеки или версии модов не сходятся."),
                None => format!("Какой-то мод не нашёл нужный ему код ({short}). Обычно не хватает мода-библиотеки или версии модов не сходятся."),
            };
            out.add(diag("missing-library", "Моду чего-то не хватает", explain, 0.5, names, actions));
        }
    }

    fn native(&self, out: &mut Out) {
        if !self.has("exception_access_violation") && !self.has("a fatal error has been detected by the java runtime") {
            return;
        }
        if out.has_any(&["native-memory", "memory", "heap-reserve"]) {
            return;
        }
        // Только «Problematic frame» и пара строк после: в hs_err ниже перечислены ВСЕ загруженные DLL,
        // включая драйвер видеокарты, так что искать его по всему файлу — ложная тревога.
        let mut dll = String::new();
        if let Some(i) = self.lower_lines.iter().position(|l| l.contains("problematic frame:")) {
            for l in self.lower_lines.iter().skip(i + 1).take(2) {
                if let Some(p) = l.find('[') {
                    dll = l[p + 1..].split(['+', ']']).next().unwrap_or("").trim().to_string();
                    break;
                }
            }
        }
        let base = dll.trim_end_matches(".dll");
        let vendor = if base.starts_with("atio") || base.starts_with("atig") || base.starts_with("amdx") || base.starts_with("atiu") {
            Some("AMD")
        } else if base.starts_with("nvoglv") || base.starts_with("nvwgf") || base.starts_with("nvd3dum") {
            Some("NVIDIA")
        } else if base.starts_with("ig") && (base.contains("icd") || base.starts_with("igxel") || base.starts_with("igc") || base.starts_with("igd")) {
            Some("Intel")
        } else {
            None
        };
        let overlay = ["rtsshooks", "discordhook", "graphics-hook", "gameoverlayrenderer", "nvspcap", "owclient", "overwolf", "mfplat"]
            .iter()
            .any(|o| base.contains(o));
        if let Some(vendor) = vendor {
            out.add(diag(
                "driver",
                "Проблема с видеодрайвером",
                format!(
                    "Игра упала внутри драйвера видеокарты {vendor} ({dll}). Обнови драйвер с сайта {vendor} и перезагрузи компьютер. \
                     На ноутбуке проверь, что игра запускается на дискретной видеокарте."
                ),
                0.85,
                vec![],
                vec![FixAction::OpenLogs],
            ));
        } else if base.starts_with("lwjgl") || base.contains("opengl") || base.starts_with("glfw") {
            out.add(diag(
                "driver",
                "Проблема с видеодрайвером",
                format!("Игра упала в графической библиотеке ({dll}). Чаще всего это старый или сломанный драйвер видеокарты — обнови его с сайта производителя."),
                0.6,
                vec![],
                vec![FixAction::OpenLogs],
            ));
        } else {
            let explain = if overlay {
                format!("Игра упала в оверлее другой программы ({dll}). Выключи оверлеи Discord, RivaTuner/MSI Afterburner, OBS, GeForce Experience или Steam и попробуй снова.")
            } else {
                "Игра упала не в Java, а на уровне системы. Чаще всего виноваты драйвер видеокарты или оверлеи \
                 (Discord, MSI Afterburner, OBS). Обнови драйвер и выключи оверлеи."
                    .to_string()
            };
            out.add(diag("native-crash", "Игра упала вне Java", explain, if overlay { 0.6 } else { 0.45 }, vec![], vec![FixAction::OpenLogs]));
        }
    }

    fn opengl(&self, out: &mut Out) {
        let markers = [
            "pixel format not accelerated",
            "glfw error 65542",
            "glfw error 65543",
            "]65542",
            "]65543",
            "wgl: the driver does not appear to support opengl",
            "wgl_arb_create_context_profile is unavailable",
            "couldn't set pixel format",
        ];
        if !markers.iter().any(|m| self.has(m)) {
            return;
        }
        out.add(diag(
            "opengl",
            "Проблема с видеодрайвером",
            "Видеокарта не дала игре OpenGL нужной версии — обычно потому, что не установлен драйвер видеокарты \
             (стоит «стандартный» от Windows) или он слишком старый. Скачай драйвер с сайта NVIDIA, AMD или Intel. \
             На ноутбуке запускай игру на дискретной видеокарте."
                .into(),
            0.85,
            vec![],
            vec![FixAction::OpenLogs],
        ));
    }

    fn port(&self, out: &mut Out) {
        let bind = self.has("failed to bind to port") || (self.fatal && self.failure_has(&["bindexception", "address already in use"]).is_some());
        if !bind {
            return;
        }
        out.add(diag(
            "port",
            "Порт уже занят",
            "Сервер не смог открыть порт: его уже занимает другая программа — чаще всего второй запущенный сервер. \
             Закрой его или поменяй server-port в server.properties."
                .into(),
            0.8,
            vec![],
            vec![FixAction::OpenLogs],
        ));
    }

    fn watchdog(&self, out: &mut Out) {
        let hang = self.has("a single server tick took") || self.has("description: watching server") || (self.fatal && self.has("serverhangwatchdog"));
        if !hang {
            return;
        }
        out.add(diag(
            "watchdog",
            "Мир завис",
            "Мир «завис» на одном такте слишком надолго, и игра его остановила. Обычно это огромные фермы, \
             тяжёлые механизмы или мод, который ушёл в бесконечный цикл. Помогают меньшая дальность прорисовки и симуляции."
                .into(),
            0.7,
            vec![],
            vec![FixAction::Tuning { profile: "weak".into() }, FixAction::OpenLogs],
        ));
    }

    /// Испорченный файл настроек мода: Gson «Expected BEGIN_OBJECT but was STRING at line 1 column 1», битый TOML
    /// (NightConfig) и т. п. Жалоба игрока (22.11): старый лаунчер советовал убрать OptiFine — а нужно сбросить файл.
    /// Путь берём из журнала; если его там нет, ядро ищет испорченный файл в папке сборки (`game::build_crash_report`).
    fn config_broken(&self, out: &mut Out) {
        const SIGNS: &[&str] = &[
            "expected begin_object but was",
            "expected begin_array but was",
            "expected name at line",
            "malformedjsonexception",
            "jsonsyntaxexception",
            "jsonioexception",
            "use jsonreader.setlenient",
            "end of input at line 1 column 1",
            "parsingexception: not enough data available",
            "com.electronwill.nightconfig.core.io.parsingexception",
            "failed to load config",
            "failed loading config file",
            "configloadexception",
        ];
        if !self.fatal || out.has_any(&["memory", "native-memory", "heap-reserve", "java-version", "corrupted"]) {
            return;
        }
        if self.failure_has(SIGNS).is_none() {
            return;
        }
        let path = self.config_path();
        let near: Vec<String> = self.culprits().into_iter().take(1).map(|(m, _)| m.name.clone()).collect();
        let explain = match (&path, near.first()) {
            (Some(p), _) => format!("Файл настроек {p} пустой или испорчен — обычно после вылета или выключения ПК во время сохранения. Сбрось его: мод создаст файл заново, копия старого останется в папке сборки."),
            (None, Some(m)) => format!("Мод {m} не смог прочитать свой файл настроек — он пустой или испорчен (обычно после вылета или выключения ПК). Лаунчер найдёт этот файл и сбросит его; копия старого останется в папке сборки."),
            (None, None) => "Какой-то мод не смог прочитать свой файл настроек — он пустой или испорчен (обычно после вылета или выключения ПК). Лаунчер найдёт этот файл и сбросит его; копия старого останется в папке сборки.".into(),
        };
        out.add(diag(
            "config-broken",
            "Повреждён файл настроек мода",
            explain,
            if path.is_some() { 0.85 } else { 0.6 },
            near,
            vec![FixAction::ResetConfig { path: path.unwrap_or_default() }, FixAction::OpenLogs],
        ));
    }

    /// Путь к файлу настроек из журнала: `config/…` или `defaultconfigs/…` (в т. ч. внутри абсолютного пути).
    fn config_path(&self) -> Option<String> {
        let near = self.failure.iter().map(|&i| self.lines[i]);
        near.chain(self.lines.iter().copied()).find_map(config_path_in)
    }

    /// Игра упала, пока включался шейдерпак (Natysik53, 03.12). Два вида одного случая:
    /// * hs_err: JIT-компилятор Java (C2) упал на коде преобразователя шейдеров Iris/Oculus (`glsl_transformer`);
    /// * журнал обрывается на сборке конвейера шейдеров («Creating pipeline…», «Starting custom uniform resolving»,
    ///   компиляция программ) без строки об ошибке — процесс убил драйвер видеокарты (0xC0000005, 0xC0000374).
    /// Тяжёлый шейдерпак на встроенной видеокарте — самая частая причина. Выключаем шейдеры — игра запускается.
    fn shaders(&self, out: &mut Out) {
        if out.has("shaders") || out.has("memory") || out.has("native-memory") || out.has("config-broken") {
            return;
        }
        let jit = self.lower.contains("glsl_transformer")
            && (self.lower.contains("compilerthread") || self.lower.contains("problematic frame") || self.lower.contains("exception_access_violation"));
        // Журнал: последняя содержательная строка — шаг сборки шейдеров Iris/Oculus, а после неё ничего не загрузилось.
        const STEPS: &[&str] = &[
            "creating pipeline for dimension",
            "starting custom uniform resolving",
            "compiling shader",
            "shader compilation",
            "compiling program",
        ];
        let tail: Vec<&String> = self.lower_lines.iter().rev().filter(|l| !l.trim().is_empty()).take(12).collect();
        let shader_mod = self.lower.contains("oculus") || self.lower.contains("iris") || self.lower.contains("optifine");
        let died_in_pipeline = shader_mod
            && tail.iter().take(4).any(|l| STEPS.iter().any(|s| l.contains(s)))
            && !tail.iter().any(|l| l.contains("/error]") && !l.contains("realms"));
        if !jit && !died_in_pipeline {
            return;
        }
        out.add(diag(
            "shaders",
            "Шейдеры уронили игру",
            "Игра упала в тот момент, когда включался шейдерпак. Чаще всего так бывает со встроенной видеокартой \
             (Intel HD/UHD/Iris, AMD Vega): тяжёлые шейдеры роняют драйвер или саму Java. Выключи шейдеры — игра \
             запустится как обычно. Шейдерпак останется в сборке: потом можно включить лёгкий (например, MakeUp \
             Ultra Fast или Complementary с профилем «Potato»)."
                .into(),
            if jit { 0.85 } else { 0.7 },
            Vec::new(),
            vec![FixAction::DisableShaders, FixAction::Tuning { profile: "weak".into() }],
        ));
    }

    fn optifine(&self, out: &mut Out) {
        let installed: Vec<&ContentItem> = self
            .ctx
            .mods
            .iter()
            .filter(|m| m.enabled && (m.file.to_lowercase().contains("optifine") || matches!(m.mod_id.as_deref(), Some("optifine" | "optifabric"))))
            .collect();
        // Испорченный конфиг — причина в файле, а не в OptiFine, даже если его кадры есть в трассе (жалоба игрока, 22.11).
        if installed.is_empty() || !self.fatal || out.has("config-broken") {
            return;
        }
        let in_trace = self.failure_lines().any(|(_, l)| {
            let t = l.trim_start();
            (t.starts_with("at ") && (t.contains("net.optifine") || t.contains("optifine/"))) || (t.starts_with("caused by:") && t.contains("optifine"))
        });
        let rivals = ["sodium", "embeddium", "rubidium", "iris", "oculus", "magnesium"];
        let with_rival = out.has("mixin") && self.ctx.mods.iter().any(|m| m.enabled && m.mod_id.as_deref().is_some_and(|id| rivals.contains(&id)));
        if !in_trace && !with_rival {
            return;
        }
        let names: Vec<String> = installed.iter().map(|m| m.name.clone()).collect();
        out.add(diag(
            "optifine",
            "OptiFine мешает другим модам",
            "OptiFine переписывает много кода игры и часто ломает другие моды (особенно Sodium, Embeddium, Iris и Oculus). \
             Выключи OptiFine — вместо него лучше Sodium/Embeddium с Iris/Oculus."
                .into(),
            if with_rival { 0.75 } else { 0.65 },
            names,
            Self::disable_actions(&installed),
        ));
    }

    fn concurrent(&self, out: &mut Out) {
        if !self.fatal || self.failure_has(&["concurrentmodificationexception"]).is_none() {
            return;
        }
        let culprits = self.culprits();
        let top: Vec<&ContentItem> = culprits.iter().take(1).map(|(m, _)| *m).collect();
        let names: Vec<String> = top.iter().map(|m| m.name.clone()).collect();
        let mut actions = Self::disable_actions(&top);
        actions.push(FixAction::OpenLogs);
        let explain = match names.first() {
            Some(n) => format!("Два мода одновременно меняли одни и те же данные. По трассе похоже на {n} — обнови или выключи его."),
            None => "Два мода одновременно меняли одни и те же данные. Обнови моды, упомянутые в журнале рядом с ошибкой.".into(),
        };
        out.add(diag("concurrent", "Моды мешают друг другу", explain, 0.4, names, actions));
    }

    /// Forge/NeoForge: «Failed to create mod instance. ModID: x» — мод не смог запуститься, а падение в отчёте
    /// (например, FTB Quests без темы: ресурсы модов не загрузились) — только следствие. 08.12, Avaloria: Meadow упал
    /// на гонке в Architectury (две нити разом писали в ArrayList при параллельной загрузке), а лаунчер предложил
    /// выключить FTB Quests. Гонка — случайность, лечится повторным запуском; иначе виноват сам мод.
    fn mod_construction(&self, out: &mut Out) {
        const MARK: &str = "failed to create mod instance. modid: ";
        let mut names: Vec<String> = Vec::new();
        let mut mods: Vec<&ContentItem> = Vec::new();
        let mut race = false;
        let mut via_architectury = false;
        for (i, l) in self.lower_lines.iter().enumerate() {
            let Some(pos) = l.find(MARK) else { continue };
            let id: String = l[pos + MARK.len()..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
            if id.is_empty() {
                continue;
            }
            let block: Vec<&str> =
                self.lower_lines[i + 1..].iter().take(40).map(String::as_str).take_while(|t| !t.trim_start().starts_with('[')).collect();
            let head = block.iter().take(4);
            let this_race = block.iter().any(|t| t.contains("concurrentmodificationexception"))
                || (block.first().is_some_and(|t| t.contains("arrayindexoutofboundsexception"))
                    && head.clone().any(|t| t.contains("java.util.arraylist.") || t.contains("java.util.hashmap.")));
            race |= this_race;
            via_architectury |= this_race && block.iter().any(|t| t.contains("architectury@") || t.contains("dev.architectury."));
            let m = self.find_mod(&id);
            let name = m.map(|m| m.name.clone()).unwrap_or_else(|| id.clone());
            if !names.contains(&name) {
                names.push(name);
                if let Some(m) = m {
                    mods.push(m);
                }
            }
        }
        let Some(first) = names.first().cloned() else { return };
        if race {
            let lib = if via_architectury { "библиотеку Architectury" } else { "общие данные" };
            let upd = if via_architectury { format!("{first} и Architectury") } else { first.clone() };
            out.add(diag(
                "load-race",
                "Случайный сбой при загрузке",
                format!(
                    "Мод {first} не запустился: моды загружаются одновременно, и двое разом записали в {lib}. Это случайность, \
                     сборка не сломана — просто запусти игру ещё раз. Если повторится, обнови {upd}."
                ),
                0.95,
                names,
                vec![FixAction::OpenLogs],
            ));
        } else {
            let mut actions = Self::disable_actions(&mods);
            actions.push(FixAction::OpenLogs);
            out.add(diag(
                "mod-construction",
                "Мод не загрузился",
                format!("Игра не смогла запустить мод {first}, остальные ошибки в отчёте — из-за него. Обнови его или выключи и запусти снова."),
                0.9,
                names,
                actions,
            ));
        }
    }

    fn mod_error(&self, out: &mut Out) {
        let specific = [
            "memory",
            "native-memory",
            "heap-reserve",
            "java-version",
            "missing-dependency",
            "wrong-minecraft",
            "loader-version",
            "duplicate",
            "conflict",
            "wrong-loader",
            "mixin",
            "corrupted",
            "missing-class",
            "missing-library",
            "driver",
            "opengl",
            "native-crash",
            "port",
            "concurrent",
            "config-broken",
            "load-race",
            "mod-construction",
        ];
        if !self.fatal || out.has_any(&specific) {
            return;
        }
        let culprits = self.culprits();
        let Some(&(m, confidence)) = culprits.first() else { return };
        if out.has("optifine") && m.file.to_lowercase().contains("optifine") {
            return;
        }
        out.add(diag(
            "mod-error",
            "Мод сломал игру",
            format!("Судя по отчёту, игра упала в моде {}. Выключи его и запусти снова; если поможет — поищи его новую версию.", m.name),
            confidence,
            vec![m.name.clone()],
            vec![FixAction::DisableMod { file: m.file.clone() }, FixAction::OpenLogs],
        ));
    }

    /// Действие по имени из внешнего плейбука; параметры вычисляет код.
    fn action_by_name(&self, name: &str) -> Vec<FixAction> {
        match name {
            "set-memory" | "memory" => self.memory_actions().0,
            "repair" => vec![FixAction::Repair],
            "reinstall-java" | "java" => vec![FixAction::ReinstallJava],
            "open-logs" | "logs" => vec![FixAction::OpenLogs],
            "tuning" | "tuning-weak" | "weak" => vec![FixAction::Tuning { profile: "weak".into() }],
            "tuning-auto" => vec![FixAction::Tuning { profile: "auto".into() }],
            "reset-config" => vec![FixAction::ResetConfig { path: self.config_path().unwrap_or_default() }],
            "disable-shaders" | "shaders-off" => vec![FixAction::DisableShaders],
            "disable-mod" => self.culprits().into_iter().take(1).map(|(m, _)| FixAction::DisableMod { file: m.file.clone() }).collect(),
            "install-dependency" => {
                let mut ids: Vec<String> = Vec::new();
                for d in self.parse_deps() {
                    if !is_builtin(&d.target) && !ids.contains(&d.target) {
                        ids.push(d.target);
                    }
                }
                ids.into_iter().map(|mod_id| FixAction::InstallDependency { mod_id }).collect()
            }
            _ => Vec::new(),
        }
    }
}

/// Части пакетов, которые ничего не говорят о моде.
const GENERIC_SEGMENTS: &[&str] = &[
    "common", "client", "server", "core", "util", "utils", "impl", "mixin", "mixins", "api", "java", "main", "world", "render",
    "renderer", "network", "minecraft", "forge", "fabric", "neoforge", "lang", "base", "event", "events", "init", "registry",
    "data", "item", "items", "block", "blocks", "entity", "config", "compat", "integration", "gui", "screen", "level", "loader",
];

/// Моды-прослойки: часто видны в трассе транзитом.
const PASSTHROUGH: &[&str] = &["fabric-api", "fabric", "architectury", "kotlinforforge", "fabric-language-kotlin", "connector", "geckolib", "cloth-config", "cloth_config"];

/// `…\instance\config\mod\client.json` → `config/mod/client.json`. Только конфиги, без `..`.
fn config_path_in(line: &str) -> Option<String> {
    let lower = line.to_ascii_lowercase();
    for root in ["defaultconfigs", "config"] {
        let mut from = 0;
        while let Some(p) = lower[from..].find(root).map(|p| p + from) {
            from = p + root.len();
            let before = lower[..p].chars().next_back();
            let sep = lower[from..].chars().next();
            if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') || !matches!(sep, Some('/' | '\\')) {
                continue;
            }
            let rest: String = line[from + 1..].chars().take_while(|c| c.is_ascii_alphanumeric() || "_-./\\".contains(*c)).collect::<String>().replace('\\', "/");
            let low = rest.to_ascii_lowercase();
            // Первое расширение конфига, за которым не идёт буква или цифра (`.json` внутри `.json5` — не конец).
            let end = low.match_indices('.').find_map(|(i, _)| {
                [".json5", ".json", ".toml", ".cfg"].iter().find_map(|e| {
                    let end = i + e.len();
                    (low[i..].starts_with(e) && !low[end..].starts_with(|c: char| c.is_ascii_alphanumeric())).then_some(end)
                })
            });
            let Some(end) = end else { continue };
            let rel = &rest[..end];
            if rel.split('/').any(|s| s.is_empty() || s == "." || s == "..") {
                continue;
            }
            return Some(format!("{root}/{rel}"));
        }
    }
    None
}

fn gb(mb: u32) -> String {
    let g = mb as f32 / 1024.0;
    if (g - g.round()).abs() < 0.05 { format!("{}", g.round() as u32) } else { format!("{g:.1}").replace('.', ",") }
}

/// Длинный журнал: первые 1 МБ и последние 7 МБ.
fn clip(text: &str) -> Cow<'_, str> {
    const MAX: usize = 8 * 1024 * 1024;
    if text.len() <= MAX {
        return Cow::Borrowed(text);
    }
    let mut head = 1024 * 1024;
    while !text.is_char_boundary(head) {
        head -= 1;
    }
    let mut tail = text.len() - 7 * 1024 * 1024;
    while !text.is_char_boundary(tail) {
        tail += 1;
    }
    Cow::Owned(format!("{}\n…\n{}", &text[..head], &text[tail..]))
}


fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
}

/// Все «(id)» в строке, похожие на modId.
fn paren_ids(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(p) = rest.find('(') {
        rest = &rest[p + 1..];
        let Some(e) = rest.find(')') else { break };
        let id = rest[..e].trim().to_lowercase();
        if valid_id(&id) && id.chars().any(|c| c.is_ascii_alphabetic()) && !id.contains("..") {
            out.push(id);
        }
        rest = &rest[e..];
    }
    out
}

/// Текст после `marker` до следующей одинарной кавычки.
fn quoted_after(text: &str, marker: &str) -> Option<String> {
    let lower = text.to_lowercase();
    let p = lower.find(&marker.to_lowercase())? + marker.len();
    let rest = text.get(p..)?;
    let end = rest.find('\'')?;
    Some(rest[..end].to_string())
}

/// Имена `.jar` в строке: «~[sodium-fabric-0.5.3.jar:?]», «Mod File: /…/mods/create.jar».
fn jar_tokens(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let lower = line.to_ascii_lowercase();
    let mut from = 0;
    while let Some(p) = lower[from..].find(".jar") {
        let end = from + p + 4;
        let start = line[..end]
            .rfind(|c: char| c.is_whitespace() || "[(\"'/\\,:".contains(c))
            .map(|s| s + 1)
            .unwrap_or(0);
        if end - start > 4 {
            out.push(&line[start..end]);
        }
        from = end;
    }
    out
}

/// Идентификаторы верхнего уровня списка вида «a@[1,2), b, c@[3,)]».
fn top_level_ids(list: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut current = String::new();
    let mut reading = true;
    for c in list.chars() {
        match c {
            '[' | '(' => {
                depth += 1;
                reading = false;
            }
            ']' | ')' if depth == 0 => break,
            ']' | ')' => depth -= 1,
            ',' if depth == 0 => {
                let id = current.trim().to_string();
                if valid_id(&id) {
                    out.push(id);
                }
                current.clear();
                reading = true;
            }
            '@' => reading = false,
            _ if reading && depth == 0 => current.push(c),
            _ => {}
        }
    }
    let id = current.trim().to_string();
    if valid_id(&id) {
        out.push(id);
    }
    out
}

fn leading_number(text: &str) -> Option<u32> {
    let digits: String = text.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

fn leading_number_anywhere(text: &str) -> Option<u32> {
    let start = text.find(|c: char| c.is_ascii_digit())?;
    leading_number(&text[start..])
}

// ---------------------------------------------------------------------------------------------
// Тесты
// ---------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn item(file: &str, id: &str, name: &str, version: &str) -> ContentItem {
        ContentItem {
            file: file.into(),
            name: name.into(),
            version: Some(version.into()),
            mod_id: Some(id.into()),
            enabled: true,
            size_bytes: 1,
            loaders: vec![],
            depends: vec![],
            icon: None,
        }
    }

    fn ctx() -> Context {
        Context {
            heap_mb: 4096,
            max_heap_mb: 12288,
            java_major: Some(17),
            minecraft: Some("1.20.1".into()),
            loader: Some("forge".into()),
            mods: vec![
                item("sodium-extra-0.5.1.jar", "sodium-extra", "Sodium Extra", "0.5.1"),
                item("roughlyenoughitems-12.0.jar", "roughlyenoughitems", "Roughly Enough Items", "12.0"),
                item("jei-1.20.1-forge-15.2.0.27.jar", "jei", "Just Enough Items", "15.2.0.27"),
                item("jei-1.20.1-forge-15.3.0.4.jar", "jei", "Just Enough Items", "15.3.0.4"),
                item("continuity-3.0.0.jar", "continuity", "Continuity", "3.0.0"),
                item("supplementaries-1.20-2.4.12.jar", "supplementaries", "Supplementaries", "2.4.12"),
                item("OptiFine_1.20.1_HD_U_I6.jar", "optifine", "OptiFine", "HD_U_I6"),
                item("create-1.20.1-0.5.1.f.jar", "create", "Create", "0.5.1.f"),
                item("sodium-fabric-0.5.3.jar", "sodium", "Sodium", "0.5.3"),
            ],
        }
    }

    fn ids(text: &str) -> Vec<String> {
        analyze_with(text, &ctx(), &[]).into_iter().map(|d| d.id).collect()
    }

    fn top(text: &str) -> Diagnosis {
        analyze_with(text, &ctx(), &[]).into_iter().next().expect("нет диагноза")
    }

    const CLEAN_LOG: &str = "\
[12:00:00] [main/INFO]: Loading Minecraft 1.20.1 with Fabric Loader 0.15.3
[12:00:00] [main/INFO]: Loading 87 mods:
	- fabric-api 0.92.2+1.20.1
	- sodium 0.5.3+mc1.20.1
[12:00:01] [main/WARN]: Mod 'xyz' uses the deprecated 'fabric' dependency id
[12:00:02] [main/INFO]: SpongePowered MIXIN Subsystem Version=0.8.5 Source=union:/C:/Users/Player/AppData/Roaming/.vorda/libraries/net/fabricmc/sponge-mixin/0.12.5+mixin.0.8.5/sponge-mixin-0.12.5+mixin.0.8.5.jar Service=Knot/Fabric Env=CLIENT
[12:00:04] [Datafixer Bootstrap/INFO]: 188 Datafixer optimizations took 112 milliseconds
[12:00:07] [Render thread/INFO]: Environment: authHost='https://authserver.mojang.com', accountsHost='https://api.mojang.com', sessionHost='https://sessionserver.mojang.com', servicesHost='https://api.minecraftservices.com', name='PROD'
[12:00:08] [Render thread/INFO]: Setting user: Player
[12:00:09] [Render thread/WARN]: Failed to load integration for modmenu
java.lang.ClassNotFoundException: com.terraformersmc.modmenu.api.ModMenuApi
	at java.base/jdk.internal.loader.BuiltinClassLoader.loadClass(BuiltinClassLoader.java:641) ~[?:?]
	at knot//com.example.Integration.load(Integration.java:20) ~[sodium-extra-0.5.1.jar:?]
[12:00:10] [Render thread/INFO]: Backend library: LWJGL version 3.3.1 SNAPSHOT
[12:00:12] [Render thread/ERROR]: Failed to load sound: minecraft:sounds/ambient/cave/cave14.ogg
[12:00:15] [Render thread/INFO]: Sound engine started
[12:00:16] [Render thread/WARN]: Ambiguity between arguments [teleport, location] and [teleport, destination] with inputs: [0.1 -0.5 .9, 0 0 0]
[12:30:00] [Server thread/WARN]: Can't keep up! Is the server overloaded? Running 2045ms or 40 ticks behind
[12:30:05] [Server thread/INFO]: Saving chunks for level 'ServerLevel[New World]'/minecraft:overworld
[12:31:00] [Render thread/INFO]: Stopping!
";

    #[test]
    fn clean_log_gives_nothing() {
        assert!(analyze_with(CLEAN_LOG, &ctx(), &[]).is_empty(), "{:?}", ids(CLEAN_LOG));
        assert!(clean_shutdown(CLEAN_LOG));
        assert_eq!(title_for("log", &[]), "Игра закрылась с ошибкой");
    }

    #[test]
    fn heap_memory() {
        let log = "---- Minecraft Crash Report ----\n// Who set us up the TNT?\n\nTime: 2024-03-02 18:22:11\nDescription: Unexpected error\n\njava.lang.OutOfMemoryError: Java heap space\n\tat java.base/java.util.Arrays.copyOf(Arrays.java:3537)\n\tat net.minecraft.client.renderer.chunk.ChunkRenderDispatcher$RenderChunk.compile(ChunkRenderDispatcher.java:450)\n";
        let d = top(log);
        assert_eq!(d.id, "memory");
        assert_eq!(d.actions, vec![FixAction::SetMemory { mb: 6144 }]);
        assert_eq!(title_for("crash", &[d]), "Игре не хватило памяти");
        // На потолке — облегчённые настройки.
        let mut c = ctx();
        c.heap_mb = 8192;
        c.max_heap_mb = 8192;
        let d = analyze_with(log, &c, &[]).remove(0);
        assert_eq!(d.actions, vec![FixAction::Tuning { profile: "weak".into() }]);
        assert!(d.explain.contains("8 ГБ"));
    }

    #[test]
    fn native_memory_is_not_heap() {
        let hs = "#\n# There is insufficient memory for the Java Runtime Environment to continue.\n# Native memory allocation (malloc) failed to allocate 1048576 bytes for AllocateHeap\n# An error report file with more information is saved as:\n# C:\\Games\\pack\\hs_err_pid1234.log\n";
        assert_eq!(ids(hs), vec!["native-memory"]);
        let vm = "Error occurred during initialization of VM\nCould not reserve enough space for 4194304KB object heap\n";
        let d = top(vm);
        assert_eq!(d.id, "heap-reserve");
        assert_eq!(d.actions, vec![FixAction::SetMemory { mb: 2048 }, FixAction::ReinstallJava]);
    }

    #[test]
    fn java_version_from_class_file() {
        let log = "Exception in thread \"main\" java.lang.UnsupportedClassVersionError: net/minecraft/client/main/Main has been compiled by a more recent version of the Java Runtime (class file version 65.0), this version of the Java Runtime only recognizes class file versions up to 61.0\n\tat java.base/java.lang.ClassLoader.defineClass1(Native Method)\n";
        let d = top(log);
        assert_eq!(d.id, "java-version");
        assert!(d.explain.contains("Java 21") && d.explain.contains("Java 17"), "{}", d.explain);
        assert_eq!(d.actions, vec![FixAction::ReinstallJava]);
        // Fabric: «requires version 21 or later of java».
        let fabric = "[main/ERROR]: Incompatible mods found!\nnet.fabricmc.loader.impl.FormattedException: Some of your mods are incompatible with the game or each other!\n\t - Mod 'Minecraft' (minecraft) 1.20.5 requires version 21 or later of java, but only the wrong version is present: 17!\n";
        assert!(top(fabric).explain.contains("Java 21"));
    }

    #[test]
    fn fabric_missing_dependency() {
        let log = "\
[12:01:33] [main/ERROR]: Incompatible mods found!
net.fabricmc.loader.impl.FormattedException: Some of your mods are incompatible with the game or each other!
A potential solution has been determined, this may resolve your problem:
	 - Install fabric-api, any version.
More details:
	 - Mod 'Sodium Extra' (sodium-extra) 0.5.1+mc1.20.1 requires any version of fabric-api, which is missing!
	 - Mod 'Sodium Extra' (sodium-extra) 0.5.1+mc1.20.1 requires version 0.5.0 or later of mod 'Sodium' (sodium), but only the wrong version is present: 0.4.10!
	at net.fabricmc.loader.impl.FormattedException.ofLocalized(FormattedException.java:51) ~[fabric-loader-0.15.3.jar:?]
";
        let d = top(log);
        assert_eq!(d.id, "missing-dependency");
        assert_eq!(d.mods, vec!["Sodium Extra"]);
        assert_eq!(
            d.actions,
            vec![
                FixAction::InstallDependency { mod_id: "fabric-api".into() },
                FixAction::InstallDependency { mod_id: "sodium".into() },
                FixAction::DisableMod { file: "sodium-extra-0.5.1.jar".into() },
            ]
        );
        assert_eq!(title_for("crash", &[d]), "Не хватает мода");
    }

    #[test]
    fn forge_missing_and_wrong_minecraft() {
        let log = "\
[18Nov2026 12:00:01.234] [main/ERROR] [net.minecraftforge.fml.loading.ModSorter/LOADING]: Missing or unsupported mandatory dependencies:
	Mod ID: 'architectury', Requested by: 'roughlyenoughitems', Expected range: '[9.1.12,)', Actual version: '[MISSING]'
	Mod ID: 'minecraft', Requested by: 'create', Expected range: '[1.20.4,1.21)', Actual version: '1.20.1'
";
        let all = analyze_with(log, &ctx(), &[]);
        let ids: Vec<&str> = all.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(ids, vec!["missing-dependency", "wrong-minecraft"]);
        assert_eq!(all[0].actions[0], FixAction::InstallDependency { mod_id: "architectury".into() });
        assert_eq!(all[1].actions, vec![FixAction::DisableMod { file: "create-1.20.1-0.5.1.f.jar".into() }]);
        // Forge 1.12.
        let old = "net.minecraftforge.fml.common.MissingModsException: Mod thermalexpansion (Thermal Expansion) requires [cofhcore@[4.6.3,4.7.0), thermalfoundation@[2.6.3,2.7.0)]\n";
        let d = top(old);
        assert_eq!(
            d.actions[..2],
            [FixAction::InstallDependency { mod_id: "cofhcore".into() }, FixAction::InstallDependency { mod_id: "thermalfoundation".into() }]
        );
    }

    #[test]
    fn forge_duplicates_keep_newest() {
        let log = "\
[18Nov2026 12:00:01.234] [main/ERROR] [net.minecraftforge.fml.loading.ModSorter/LOADING]: Found duplicate mods:
	Mod ID: 'jei' from mod files: jei-1.20.1-forge-15.2.0.27.jar, jei-1.20.1-forge-15.3.0.4.jar
";
        let d = top(log);
        assert_eq!(d.id, "duplicate");
        assert_eq!(d.actions, vec![FixAction::DisableMod { file: "jei-1.20.1-forge-15.2.0.27.jar".into() }]);
    }

    #[test]
    fn fabric_mixin_failure_points_to_mod() {
        let log = "\
[12:00:10] [main/ERROR]: Mixin apply for mod continuity failed continuity.client.mixins.json:BakedModelManagerMixin -> net.minecraft.class_1092: org.spongepowered.asm.mixin.injection.throwables.InvalidInjectionException Critical injection failure: @Inject annotation on onAfterLoad could not find any targets matching 'method_18177' in net.minecraft.class_1092. Using refmap continuity-refmap.json [PREINJECT Applicator Phase -> continuity.client.mixins.json:BakedModelManagerMixin from mod continuity -> Prepare Injections -> handler$zzh000$onAfterLoad -> Parse]
[12:00:10] [main/ERROR]: Minecraft has crashed!
---- Minecraft Crash Report ----
Description: Initializing game

java.lang.RuntimeException: Mixin transformation of net.minecraft.class_1092 failed
Caused by: org.spongepowered.asm.mixin.transformer.throwables.MixinTransformerError: An unexpected critical error was encountered
Caused by: org.spongepowered.asm.mixin.throwables.MixinApplyError: Mixin [continuity.client.mixins.json:BakedModelManagerMixin] from phase [DEFAULT] in config [continuity.client.mixins.json] FAILED during APPLY
";
        let d = top(log);
        assert_eq!(d.id, "mixin");
        assert_eq!(d.actions, vec![FixAction::DisableMod { file: "continuity-3.0.0.jar".into() }]);
        assert_eq!(d.mods, vec!["Continuity"]);
    }

    #[test]
    fn forge_mod_file_in_crash_report() {
        let log = "\
---- Minecraft Crash Report ----
// Oops.

Time: 2024-05-11 21:03:44
Description: Mod loading error has occurred

java.lang.Exception: Mod Loading has failed
	at net.minecraftforge.logging.CrashReportExtender.dumpModLoadingCrashReport(CrashReportExtender.java:60) ~[forge-1.20.1-47.2.0-universal.jar%23229!/:?] {re:classloading}

-- MOD supplementaries --
Details:
	Mod File: /C:/Users/Player/AppData/Roaming/.vorda/instances/pack/mods/supplementaries-1.20-2.4.12.jar
	Failure message: Supplementaries (supplementaries) encountered an error during the common_setup event phase
		java.lang.NullPointerException: Cannot invoke \"net.minecraft.world.level.block.Block.defaultBlockState()\" because \"block\" is null
	Mod Version: 1.20-2.4.12
	Mod Issue URL: https://github.com/MehVahdJukaar/Supplementaries/issues
	Exception message: java.lang.NullPointerException: Cannot invoke \"net.minecraft.world.level.block.Block.defaultBlockState()\" because \"block\" is null
Stacktrace:
	at TRANSFORMER/supplementaries@1.20-2.4.12/net.mehvahdjukaar.supplementaries.common.block.ModBlocks.init(ModBlocks.java:120) ~[supplementaries-1.20-2.4.12.jar%23192!/:1.20-2.4.12] {re:classloading}
";
        let d = top(log);
        assert_eq!(d.id, "mod-error");
        assert!(d.confidence >= 0.8);
        assert_eq!(d.actions[0], FixAction::DisableMod { file: "supplementaries-1.20-2.4.12.jar".into() });
        assert_eq!(title_for("crash", &[d]), "Мод сломал игру");
    }

    #[test]
    fn driver_only_from_problematic_frame() {
        let amd = "#\n# A fatal error has been detected by the Java Runtime Environment:\n#\n#  EXCEPTION_ACCESS_VIOLATION (0xc0000005) at pc=0x00007ffb1c2d6d4d, pid=12345, tid=6789\n#\n# JRE version: OpenJDK Runtime Environment Microsoft-7626293 (17.0.8.1+1) (build 17.0.8.1+1-LTS)\n# Java VM: OpenJDK 64-Bit Server VM Microsoft-7626293 (17.0.8.1+1-LTS, mixed mode, tiered, compressed oops, compressed class ptrs, g1 gc, windows-amd64)\n# Problematic frame:\n# C  [atio6axx.dll+0x1b6d4d]\n#\n";
        let d = top(amd);
        assert_eq!(d.id, "driver");
        assert!(d.explain.contains("AMD"));
        assert_eq!(d.actions, vec![FixAction::OpenLogs]);
        // Падение в jvm.dll у владельца NVIDIA: драйвер есть в списке DLL, но виноват не он.
        let jvm = "# A fatal error has been detected by the Java Runtime Environment:\n#  EXCEPTION_ACCESS_VIOLATION (0xc0000005) at pc=0x00007ffb1c2d6d4d, pid=1, tid=2\n# Problematic frame:\n# V  [jvm.dll+0x3a1b2c]\n\nDynamic libraries:\n0x00007ffb10000000 - 0x00007ffb12000000 \tC:\\WINDOWS\\System32\\DriverStore\\FileRepository\\nv_dispi.inf_amd64\\nvoglv64.dll\n";
        assert_eq!(ids(jvm), vec!["native-crash"]);
        let overlay = "# A fatal error has been detected by the Java Runtime Environment:\n#  EXCEPTION_ACCESS_VIOLATION (0xc0000005)\n# Problematic frame:\n# C  [RTSSHooks64.dll+0x1f2a0]\n";
        assert!(top(overlay).explain.contains("RivaTuner"));
    }

    #[test]
    fn opengl_errors() {
        let modern = "[12:00:01] [Render thread/ERROR]: GLFW error 65542: WGL: The driver does not appear to support OpenGL\n[12:00:01] [Render thread/FATAL]: Unreported exception thrown!\n";
        assert_eq!(top(modern).id, "opengl");
        let legacy = "org.lwjgl.LWJGLException: Pixel format not accelerated\n\tat org.lwjgl.opengl.WindowsPeerInfo.nChoosePixelFormat(Native Method)\n";
        assert_eq!(top(legacy).id, "opengl");
        assert_eq!(title_for("crash", &[top(legacy)]), "Проблема с видеодрайвером");
    }

    #[test]
    fn port_and_watchdog() {
        let port = "[12:00:00] [Server thread/WARN]: **** FAILED TO BIND TO PORT!\n[12:00:00] [Server thread/WARN]: The exception was: java.net.BindException: Address already in use: bind\n[12:00:00] [Server thread/WARN]: Perhaps a server is already running on that port?\n";
        assert_eq!(ids(port), vec!["port"]);
        // Голосовой чат не смог открыть порт в одиночной игре — это не вылет.
        let voice = "[12:00:00] [VoiceChatServerThread/WARN]: Failed to start voice chat server\njava.net.BindException: Address already in use: bind\n";
        assert!(ids(voice).is_empty());
        let wd = "[12:10:00] [Server Watchdog/FATAL]: A single server tick took 60.00 seconds (should be max 0.05)\n[12:10:00] [Server Watchdog/FATAL]: Considering it to be crashed, server will forcibly shutdown.\n";
        let d = top(wd);
        assert_eq!(d.id, "watchdog");
        assert!(d.actions.contains(&FixAction::Tuning { profile: "weak".into() }));
    }

    #[test]
    fn optifine_only_when_in_trace() {
        let log = "---- Minecraft Crash Report ----\nDescription: Unexpected error\n\njava.lang.NullPointerException: Cannot read field \"shaderPack\"\n\tat net.optifine.shaders.Shaders.beginRender(Shaders.java:4512) ~[OptiFine_1.20.1_HD_U_I6.jar:HD_U_I6]\n\tat net.minecraft.client.renderer.GameRenderer.renderLevel(GameRenderer.java:1100)\n";
        let all = ids(log);
        assert_eq!(all[0], "optifine");
        // OptiFine установлен, но вылет не про него.
        let other = "---- Minecraft Crash Report ----\nDescription: Unexpected error\n\njava.lang.IllegalStateException: bad\n\tat net.minecraft.client.Minecraft.run(Minecraft.java:100)\n";
        assert!(!ids(other).contains(&"optifine".to_string()));
    }

    #[test]
    fn corrupted_and_missing_class() {
        let zip = "[main/ERROR] [cpw.mods.modlauncher.Launcher/MODLAUNCHER]: Failed to scan mods\njava.util.zip.ZipException: zip END header not found\n\tat java.base/java.util.zip.ZipFile$Source.zerror(ZipFile.java:1607)\n";
        let d = top(zip);
        assert_eq!((d.id.as_str(), d.actions[0].clone()), ("corrupted", FixAction::Repair));
        let cnf = "---- Minecraft Crash Report ----\nDescription: Initializing game\n\njava.lang.NoClassDefFoundError: net/minecraft/client/gui/screens/TitleScreen\n\tat TRANSFORMER/create@0.5.1.f/com.simibubi.create.Create.init(Create.java:10)\nCaused by: java.lang.ClassNotFoundException: net.minecraft.client.gui.screens.TitleScreen\n";
        let d = top(cnf);
        assert_eq!(d.id, "missing-class");
        assert_eq!(d.actions, vec![FixAction::DisableMod { file: "create-1.20.1-0.5.1.f.jar".into() }, FixAction::Repair]);
    }

    #[test]
    fn declared_conflict_and_wrong_loader() {
        let log = "\
[12:01:33] [main/ERROR]: Incompatible mods found!
net.fabricmc.loader.impl.FormattedException: Some of your mods are incompatible with the game or each other!
A potential solution has been determined, this may resolve your problem:
	 - Remove mod 'OptiFine' (optifine) HD_U_I6.
More details:
	 - Mod 'Sodium' (sodium) 0.5.3+mc1.20.1 is incompatible with any version of mod 'OptiFine' (optifine), but a matching version is present: HD_U_I6!
";
        let d = top(log);
        assert_eq!(d.id, "conflict");
        assert_eq!(d.mods, vec!["Sodium", "OptiFine"]);
        assert_eq!(d.actions[0], FixAction::DisableMod { file: "OptiFine_1.20.1_HD_U_I6.jar".into() });
        let forge = "[main/ERROR] [net.minecraftforge.fml.loading.moddiscovery.ModDiscoverer/SCAN]: File sodium-fabric-0.5.3.jar is a Fabric mod and cannot be loaded\n[main/FATAL] [net.minecraftforge.fml.loading.FMLLoader/]: Mod loading has failed\n";
        let d = top(forge);
        assert_eq!(d.id, "wrong-loader");
        assert_eq!(d.actions, vec![FixAction::DisableMod { file: "sodium-fabric-0.5.3.jar".into() }]);
    }

    #[test]
    fn concurrent_modification() {
        let log = "---- Minecraft Crash Report ----\nDescription: Ticking entity\n\njava.util.ConcurrentModificationException\n\tat java.base/java.util.HashMap$HashIterator.nextNode(HashMap.java:1597)\n\tat knot//com.simibubi.create.content.trains.GlobalRailwayManager.tick(GlobalRailwayManager.java:200) ~[create-1.20.1-0.5.1.f.jar:?]\n";
        let d = top(log);
        assert_eq!(d.id, "concurrent");
        assert_eq!(d.actions[0], FixAction::DisableMod { file: "create-1.20.1-0.5.1.f.jar".into() });
    }

    /// 08.12, Avaloria (NeoForge 1.21.1): Meadow упал на гонке в Architectury, FTB Quests остался без темы и уронил
    /// игру. Раньше лаунчер предлагал выключить FTB Quests.
    const AVALORIA_LATEST: &str = "\
[08дек.2026 22:28:56.595] [modloading-worker-0/ERROR] [net.neoforged.fml.javafmlmod.FMLModContainer/LOADING]: Failed to create mod instance. ModID: meadow, class net.satisfy.meadow.neoforge.MeadowNeoForge
java.lang.ArrayIndexOutOfBoundsException: Index 1 out of bounds for length 0
\tat java.base/java.util.ArrayList.add(ArrayList.java:484) ~[?:?]
\tat java.base/java.util.ArrayList.add(ArrayList.java:496) ~[?:?]
\tat TRANSFORMER/architectury@13.0.11/dev.architectury.registry.level.entity.forge.SpawnPlacementsRegistryImpl.register(SpawnPlacementsRegistryImpl.java:57) ~[architectury-13.0.11-neoforge.jar%23474!/:?]
\tat TRANSFORMER/meadow@1.4.8/net.satisfy.meadow.neoforge.MeadowNeoForge.<init>(MeadowNeoForge.java:39) ~[letsdo-meadow-neoforge-1.4.8.jar%23610!/:?]
[08дек.2026 22:28:56.644] [modloading-worker-0/INFO] [clavis/]: ok
[08дек.2026 22:29:12.871] [Render thread/FATAL] [net.neoforged.fml.ModLoader/LOADING]: Failed to wait for future Mod Construction, 1 errors found
";
    const AVALORIA_CRASH: &str = "---- Minecraft Crash Report ----\nDescription: Rendering overlay\n\njava.util.NoSuchElementException: null\n\tat java.base/java.util.LinkedHashMap$LinkedHashIterator.nextNode(LinkedHashMap.java:1025) ~[?:?] {}\n\tat TRANSFORMER/ftbquests@2101.1.34/dev.ftb.mods.ftbquests.quest.QuestShape.reload(QuestShape.java:46) ~[ftb-quests-neoforge-2101.1.34.jar%23566!/:2101.1.34] {re:classloading}\n";

    fn avaloria_ctx() -> Context {
        let mut c = ctx();
        c.mods = vec![
            item("ftb-quests-neoforge-2101.1.34.jar", "ftbquests", "FTB Quests", "2101.1.34"),
            item("letsdo-meadow-neoforge-1.4.8.jar", "meadow", "Meadow", "1.4.8"),
            item("architectury-13.0.11-neoforge.jar", "architectury", "Architectury", "13.0.11"),
        ];
        c
    }

    #[test]
    fn mod_construction_race_is_root_cause() {
        let errors = loading_errors(AVALORIA_LATEST).expect("ошибки загрузки не найдены");
        assert!(errors.contains("ModID: meadow") && errors.contains("SpawnPlacementsRegistryImpl"));
        assert!(!errors.contains("clavis"), "блок не должен захватывать следующие записи");
        let d = analyze_with(&format!("{errors}\n{AVALORIA_CRASH}"), &avaloria_ctx(), &[]).remove(0);
        assert_eq!(d.id, "load-race");
        assert_eq!(d.mods, vec!["Meadow".to_string()]);
        assert!(d.explain.contains("Architectury") && d.explain.contains("ещё раз"), "{}", d.explain);
        assert!(!d.actions.iter().any(|a| matches!(a, FixAction::DisableMod { .. })), "при гонке ничего не выключаем");
        assert_eq!(title_for("crash", &[d]), "Случайный сбой при загрузке");
        // Без latest.log разбор по-прежнему видит только FTB Quests — поэтому лаунчер и добавляет журнал.
        assert!(loading_errors(AVALORIA_CRASH).is_none());
    }

    #[test]
    fn mod_construction_error_blames_that_mod() {
        let log = AVALORIA_LATEST.replace(
            "java.lang.ArrayIndexOutOfBoundsException: Index 1 out of bounds for length 0\n\tat java.base/java.util.ArrayList.add(ArrayList.java:484) ~[?:?]\n\tat java.base/java.util.ArrayList.add(ArrayList.java:496) ~[?:?]",
            "java.lang.NullPointerException: Cannot invoke \"Object.toString()\" because \"cfg\" is null",
        );
        let errors = loading_errors(&log).unwrap();
        let all = analyze_with(&format!("{errors}\n{AVALORIA_CRASH}"), &avaloria_ctx(), &[]);
        let d = &all[0];
        assert_eq!(d.id, "mod-construction");
        assert_eq!(d.actions[0], FixAction::DisableMod { file: "letsdo-meadow-neoforge-1.4.8.jar".into() });
        assert!(!all.iter().any(|d| d.mods.iter().any(|m| m == "FTB Quests")), "FTB Quests — следствие, не виновник: {all:?}");
    }

    #[test]
    fn external_playbooks() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("playbooks.json");
        fs::write(
            &path,
            r#"{"version":3,"signatures":[
                {"id":"memory","title":"Мало памяти","explain":"Свой текст","patterns":["java.lang.OutOfMemoryError"],"actions":["set-memory"],"confidence":0.9,"extra":1},
                {"id":"sodium-iris","title":"Sodium и Iris","explain":"Обнови Iris","patterns":["IrisRenderingPipeline"],"actions":["disable-mod","open-logs","unknown"],"confidence":0.7},
                {"title":"без id"},
                {"id":"bad","patterns":["ab"]}
            ]}"#,
        )
        .unwrap();
        let sigs = load_playbooks(&path).unwrap();
        assert_eq!(sigs.len(), 3);
        let oom = "java.lang.OutOfMemoryError: Java heap space\n";
        let d = analyze_with(oom, &ctx(), &sigs).remove(0);
        assert_eq!((d.title.as_str(), d.explain.as_str()), ("Мало памяти", "Свой текст"));
        assert_eq!(d.actions, vec![FixAction::SetMemory { mb: 6144 }]);
        let iris = "---- Minecraft Crash Report ----\njava.lang.NullPointerException\n\tat net.irisshaders.iris.pipeline.IrisRenderingPipeline.<init>(IrisRenderingPipeline.java:1) ~[sodium-fabric-0.5.3.jar:?]\n";
        let all = analyze_with(iris, &ctx(), &sigs);
        let d = all.iter().find(|d| d.id == "sodium-iris").unwrap();
        assert_eq!(d.actions, vec![FixAction::DisableMod { file: "sodium-fabric-0.5.3.jar".into() }, FixAction::OpenLogs]);
        assert!(load_playbooks(&dir.path().join("none.json")).is_none());
        set_playbooks(Vec::new());
    }

    #[test]
    fn fix_action_json_shape() {
        let json = serde_json::to_string(&FixAction::InstallDependency { mod_id: "fabric-api".into() }).unwrap();
        assert_eq!(json, r#"{"type":"install-dependency","modId":"fabric-api"}"#);
        assert_eq!(serde_json::to_string(&FixAction::ReinstallJava).unwrap(), r#"{"type":"reinstall-java"}"#);
        // Кнопка чата и плана VORDA AI шлёт reset-config с path (или file) — ядро раньше отвечало «unknown variant».
        let a: FixAction = serde_json::from_str(r#"{"type":"reset-config","path":"config/a.json"}"#).unwrap();
        assert_eq!(a, FixAction::ResetConfig { path: "config/a.json".into() });
        let a: FixAction = serde_json::from_str(r#"{"type":"reset-config","file":"config/b.toml"}"#).unwrap();
        assert_eq!(a, FixAction::ResetConfig { path: "config/b.toml".into() });
        let a: FixAction = serde_json::from_str(r#"{"type":"reset-config"}"#).unwrap();
        assert_eq!(a, FixAction::ResetConfig { path: String::new() });
    }

    /// жалоба игрока (22.11): «Expected BEGIN_OBJECT but was STRING at line 1 column 1» — испорченный конфиг. В сборке есть
    /// OptiFine и его кадры в трассе, но совет «убрать OptiFine» ложный: первым — «Сбросить файл настроек».
    #[test]
    fn broken_config_is_not_optifine() {
        let log = "\
---- Minecraft Crash Report ----
Description: Initializing game

java.lang.RuntimeException: Failed to load config file C:\\Users\\Игрок\\AppData\\Roaming\\VORDA\\instances\\pack\\config\\entityculling.json
\tat net.optifine.reflect.ReflectorMethod.call(ReflectorMethod.java:52) ~[OptiFine_1.20.1_HD_U_I6.jar:HD_U_I6]
\tat net.minecraft.client.Minecraft.<init>(Minecraft.java:410)
Caused by: com.google.gson.JsonSyntaxException: java.lang.IllegalStateException: Expected BEGIN_OBJECT but was STRING at line 1 column 1 path $
\tat com.google.gson.Gson.fromJson(Gson.java:1229)
Caused by: java.lang.IllegalStateException: Expected BEGIN_OBJECT but was STRING at line 1 column 1 path $
\tat com.google.gson.stream.JsonReader.beginObject(JsonReader.java:393)
";
        let all = analyze_with(log, &ctx(), &[]);
        assert_eq!(all[0].id, "config-broken", "{:?}", all.iter().map(|d| &d.id).collect::<Vec<_>>());
        assert!(all.iter().all(|d| d.id != "optifine" && d.id != "mod-error"));
        assert_eq!(all[0].actions[0], FixAction::ResetConfig { path: "config/entityculling.json".into() });
        assert_eq!(title_for("crash", &all), "Повреждён файл настроек мода");
        // Пути в журнале нет — действие без пути (файл найдёт ядро по папке сборки).
        let bare = "---- Minecraft Crash Report ----\nDescription: Initializing game\n\njava.lang.IllegalStateException: Expected BEGIN_OBJECT but was STRING at line 1 column 1 path $\n\tat com.google.gson.stream.JsonReader.beginObject(JsonReader.java:393)\n";
        let d = top(bare);
        assert_eq!(d.id, "config-broken");
        assert_eq!(d.actions[0], FixAction::ResetConfig { path: String::new() });
        // Внешний плейбук с действием reset-config тоже даёт настоящее действие ядра, а не пустой список.
        let sig = Signature { id: "cfg".into(), title: "Конфиг".into(), explain: String::new(), patterns: vec!["nightconfig boom".into()], actions: vec!["reset-config".into()], confidence: Some(0.7) };
        let d = analyze_with("nightconfig boom in config/create-client.toml", &ctx(), &[sig]).into_iter().find(|d| d.id == "cfg").unwrap();
        assert_eq!(d.actions, vec![FixAction::ResetConfig { path: "config/create-client.toml".into() }]);
    }

    #[test]
    fn config_paths_from_log_lines() {
        assert_eq!(config_path_in("Failed loading config file config/sodium-options.json5, using defaults").as_deref(), Some("config/sodium-options.json5"));
        assert_eq!(config_path_in(r"C:\Games\pack\config\ftb\client.json: Expected BEGIN_OBJECT").as_deref(), Some("config/ftb/client.json"));
        assert_eq!(config_path_in("defaultconfigs/create-server.toml is not correct").as_deref(), Some("defaultconfigs/create-server.toml"));
        assert_eq!(config_path_in("myconfig/x.json"), None);
        assert_eq!(config_path_in("config/../../evil.json"), None);
        assert_eq!(config_path_in("config/readme.txt"), None);
    }

    #[test]
    fn excerpt_around_cause() {
        let mut log = String::new();
        for i in 0..200 {
            log.push_str(&format!("[12:00:00] [main/INFO]: line {i}\n"));
        }
        log.push_str("[12:00:01] [main/ERROR]: boom\njava.lang.IllegalStateException: Broken\n\tat a.b.C.d(C.java:1)\n");
        for i in 0..100 {
            log.push_str(&format!("[12:00:02] [main/INFO]: tail {i}\n"));
        }
        let ex = excerpt(&log, 30);
        assert_eq!(ex.lines().count(), 30);
        assert!(ex.contains("IllegalStateException: Broken"));
        assert!(ex.lines().position(|l| l.contains("IllegalStateException")).unwrap() < 10);
        // Без причины — хвост.
        assert!(excerpt(CLEAN_LOG, 3).ends_with("Stopping!"));
    }

    #[test]
    fn find_crash_rules() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let since = util::time_ms();
        assert_eq!(find_crash(d, since, 0, false), None);
        assert_eq!(find_crash(d, since, 1, false).unwrap().kind, "code");
        assert_eq!(find_crash(d, since, -1073741510, false), None);
        fs::create_dir_all(d.join("logs")).unwrap();
        fs::write(d.join("logs/latest.log"), "[main/INFO]: x\n[Render thread/ERROR]: Something\n").unwrap();
        assert_eq!(find_crash(d, since, 1, false).unwrap().kind, "log");
        // Штатное «Stopping!» с кодом 1 — не вылет.
        fs::write(d.join("logs/latest.log"), CLEAN_LOG).unwrap();
        assert_eq!(find_crash(d, since, 1, false), None);
        fs::write(d.join("hs_err_pid42.log"), "# EXCEPTION_ACCESS_VIOLATION").unwrap();
        assert_eq!(find_crash(d, since, 0, false).unwrap().kind, "jvm");
        fs::create_dir_all(d.join("crash-reports")).unwrap();
        fs::write(d.join("crash-reports/crash-2026-11-18_12.00.00-client.txt"), "---- Minecraft Crash Report ----").unwrap();
        let found = find_crash(d, since, -1, false).unwrap();
        assert_eq!(found.kind, "crash");
        assert!(found.path.unwrap().ends_with("crash-2026-11-18_12.00.00-client.txt"));
        assert_eq!(find_crash(d, since, -1, true), None);
        // Старые файлы (до запуска) не считаются.
        assert_eq!(find_crash(d, since + 60_000, 0, false), None);
    }

    #[test]
    fn exit_zero_before_menu_is_a_crash() {
        // pack-test 07.12: 26.3 без OpenGL пишет «Failed to create window» и выходит с кодом 0 — карточки не было.
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let since = util::time_ms();
        fs::create_dir_all(d.join("logs")).unwrap();
        fs::write(d.join("logs/latest.log"), "[Render thread/WARN]: Failed to create window: \ncom.mojang.blaze3d.platform.Window$WindowInitFailed: No supported graphics backend was found.\n").unwrap();
        assert_eq!(find_crash(d, since, crash_exit_code(0, false, false), false).unwrap().kind, "log");
        // Дошла до меню, или закрыл игрок — код 0 остаётся нормальным выходом.
        assert_eq!(crash_exit_code(0, false, true), 0);
        assert_eq!(crash_exit_code(0, true, false), 0);
        assert_eq!(crash_exit_code(-1, false, true), -1);
        // Закрыли крестиком на экране загрузки — штатное «Stopping!», не вылет.
        fs::write(d.join("logs/latest.log"), CLEAN_LOG).unwrap();
        assert_eq!(find_crash(d, since, crash_exit_code(0, false, false), false), None);
    }

    /// L11 (скрин 15): разбор пуст — карточка всё равно говорит, что известно, и даёт действие.
    #[test]
    fn empty_analysis_gets_an_honest_fallback() {
        let ctx = Context { heap_mb: 4096, max_heap_mb: 8192, ..Context::default() };
        let d = fallback("code", 1, "", &ctx);
        assert_eq!(d.id, "java-start");
        assert!(d.actions.contains(&FixAction::ReinstallJava));
        let d = fallback("log", -805306369, "[Render thread/INFO]: loading", &ctx);
        assert_eq!(d.actions[0], FixAction::SetMemory { mb: 6144 });
        let d = fallback("log", -1, "[main/INFO]: x", &ctx);
        assert_eq!((d.id.as_str(), d.actions[0].clone()), ("exit-minus-1", FixAction::Repair));
        let d = fallback("log", 1, "[Render thread/INFO]: Stopping", &ctx);
        assert_eq!(d.id, "no-error-line");
        for d in [fallback("jvm", -1073741819, "", &ctx), fallback("crash", 0, "", &ctx)] {
            assert!(!d.explain.contains("не удалось") && !d.actions.is_empty(), "{d:?}");
            assert!(!title_for("log", &[d]).is_empty());
        }
    }

    /// Natysik53 (03.12): Endforia на Intel Iris Plus 640 — раз упал JIT-компилятор на коде шейдеров Oculus (hs_err),
    /// раз журнал оборвался на сборке конвейера шейдеров (код 0xC0000374). Оба раза — «Шейдеры уронили игру».
    #[test]
    fn shader_pipeline_crash_points_at_shaders() {
        let hs = "# A fatal error has been detected by the Java Runtime Environment:
#  EXCEPTION_ACCESS_VIOLATION (0xc0000005)
# Problematic frame:
# V  [jvm.dll+0x6b7553]

Current thread (0x1):  JavaThread \"C2 CompilerThread0\" daemon

Current CompileTask:
C2:169809 36909       4       io.github.douira.glsl_transformer.ast.transform.ASTBuilder::visitTypeSpecifier (145 bytes)
";
        let list = analyze(hs, &ctx());
        assert_eq!(list[0].id, "shaders", "{list:?}");
        assert_eq!(list[0].actions[0], FixAction::DisableShaders);
        assert_eq!(title_for("jvm", &list), "Шейдеры уронили игру");

        let log = "[23:44:23] [Render thread/INFO]: Xaero's Minimap: Iris found!
[23:44:35] [Render thread/INFO]: [FANCYMENU] Minecraft resource reload: FINISHED
[23:44:35] [Render thread/INFO]: Creating pipeline for dimension NamespacedId{namespace='minecraft', name='overworld'}
[23:44:35] [Realms Notification Availability checker #1/INFO]: Could not authorize you against Realms server
[23:44:37] [Render thread/INFO]: Starting custom uniform resolving
";
        let list = analyze(log, &ctx());
        assert_eq!(list.first().map(|d| d.id.as_str()), Some("shaders"), "{list:?}");

        // Тот же шаг, но игра пошла дальше — шейдеры ни при чём.
        let fine = format!("{log}[23:44:40] [Render thread/INFO]: Loaded 1234 advancements
[23:44:41] [Server thread/INFO]: Preparing start region for dimension minecraft:overworld
[23:44:42] [Render thread/INFO]: Rendering 12 chunks
[23:44:43] [Render thread/INFO]: Joined world
[23:44:44] [Render thread/INFO]: Saving
");
        assert!(!analyze(&fine, &ctx()).iter().any(|d| d.id == "shaders"));
    }

    #[test]
    fn native_exit_codes_without_report_blame_the_driver() {
        let log = "[12:00:00] [Render thread/INFO]: Backend library: LWJGL version 3.3.1
[12:00:05] [Render thread/INFO]: Reloading ResourceManager
";
        let d = fallback("log", -1073740940, log, &ctx());
        assert_eq!(d.id, "native-exit");
        assert!(d.explain.contains("-1073740940"));
        assert!(d.actions.contains(&FixAction::DisableShaders));
        let a: FixAction = serde_json::from_str(r#"{"type":"disable-shaders"}"#).unwrap();
        assert_eq!(a, FixAction::DisableShaders);
    }
}
