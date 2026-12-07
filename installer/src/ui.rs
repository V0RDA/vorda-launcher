//! Окно установщика: tao + wry (WebView2), интерфейс — `ui/index.html`.
//!
//! Окно создаётся скрытым и показывается, когда страница прислала `ready` (первый кадр уже нарисован):
//! никакой белой вспышки. Долгая работа — в отдельных потоках, события идут через `EventLoopProxy`.

use crate::install::{self, Report};
use crate::layout::{self, Env, Problem};
use crate::store::{self, Options};
use crate::{invite, log, win, Cli};
use serde::Deserialize;
use serde_json::{json, Value};
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
use tao::window::WindowBuilder;
use vorda_payload::Payload;
use wry::http::{header::CONTENT_TYPE, Request, Response};
use wry::{WebContext, WebViewBuilder, WebViewBuilderExtWindows};

const INDEX: &[u8] = include_bytes!("../ui/index.html");
const UNBOUNDED: &[u8] = include_bytes!("../ui/fonts/unbounded.woff2");
const ONEST: &[u8] = include_bytes!("../ui/fonts/onest.woff2");
/// Обложки сборок для карусели (превью 640×360 webp из каталога VORDA).
macro_rules! covers {
    ($($name:literal),* $(,)?) => { &[$(($name, include_bytes!(concat!("../ui/covers/", $name, ".webp")))),*] };
}
const COVERS: &[(&str, &[u8])] = covers!(
    "aeronautics", "avaloria", "celestia-2", "edenium", "endforia", "freshcraft", "freshcraft-fantasy",
    "freshcraft-industry", "immortal", "komam", "maledictom", "tlou", "vortex", "wild-blood",
);

/// Диски опрашиваются один раз и в фоне, параллельно с запуском WebView2:
/// GetVolumeInformation на «уснувшем» HDD может занять секунды.
static DRIVES: std::sync::OnceLock<Vec<win::Drive>> = std::sync::OnceLock::new();
fn drives() -> &'static [win::Drive] {
    DRIVES.get_or_init(win::drives)
}
const MUTEX: &str = "Local\\VORDA-Setup-7f3c";
const DOWNLOAD_PAGE: &str = "https://playvorda.ru/download";

enum UserEvent {
    Ipc(String),
    Send(Value),
    /// Фоновая работа закончилась (успешно или нет).
    Idle,
}

/// Команды интерфейса. `rename_all` меняет только имена вариантов — поля (`keepData`)
/// переименовывает `rename_all_fields`; без него удаление молча не запускалось.
#[derive(Deserialize, Debug)]
#[serde(tag = "cmd", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum Command {
    Ready,
    Show,
    Check { root: PathBuf },
    PickFolder,
    Install { root: PathBuf, options: Options },
    Cancel,
    CloseApp { root: PathBuf },
    Launch,
    Uninstall { keep_data: bool },
    DataSize,
    OpenFolder { path: PathBuf },
    OpenDownload,
    Minimize,
    Close { force: bool },
    Drag,
}

enum Mode {
    Install { payload: Arc<Payload<'static>> },
    Uninstall { root: PathBuf },
}

pub fn run(cli: Cli) -> i32 {
    let env = Env::system();
    let bytes = win::payload_bytes();
    if cli.uninstall || bytes.is_none() {
        return uninstall_entry(cli, env);
    }
    let payload = match Payload::parse(bytes.unwrap()) {
        Ok(p) => p,
        Err(e) => {
            log(&format!("нагрузка: {e}"));
            if cli.silent {
                win::attach_console();
                eprintln!("{e}");
            } else {
                win::message_box("Установка VORDA", &format!("{e}\n\nСтраница загрузки: {DOWNLOAD_PAGE}"), true);
            }
            return 1;
        }
    };
    log(&format!("нагрузка VORDA {}: {} файлов, {} → {}", payload.manifest.version, payload.manifest.files.len(), layout::size(payload.manifest.total_size), layout::size(payload.compressed_len() as u64)));
    if cli.silent {
        return silent_install(&cli, &env, &payload);
    }
    let Some(_single) = win::SingleInstance::acquire(MUTEX, "Установка VORDA") else { return 0 };
    std::thread::spawn(|| {
        drives();
    });
    if !ensure_webview2(&cli) {
        return 1;
    }
    window(cli, env, Mode::Install { payload: Arc::new(payload) })
}

fn ensure_webview2(cli: &Cli) -> bool {
    if !cli.simulate_no_webview2 {
        if let Some(version) = win::webview2_version() {
            log(&format!("WebView2 {version}"));
            return true;
        }
    }
    log("WebView2 не найден — предлагаем установить");
    win::webview2_dialog() && !cli.simulate_no_webview2
}

/// Куда ставить по умолчанию: поверх существующей копии → рядом с сохранёнными данными → стандартная папка.
fn default_root(env: &Env) -> (PathBuf, Option<store::Existing>) {
    if let Some(existing) = store::find_existing(env) {
        return (existing.root.clone(), Some(existing));
    }
    if let Some(storage) = store::read_storage(env) {
        if storage.root.file_name().is_some_and(|n| n.eq_ignore_ascii_case("data")) {
            if let Some(parent) = storage.root.parent() {
                return (parent.to_path_buf(), None);
            }
        }
    }
    (env.default_root(), None)
}

fn check(env: &Env, root: &Path, size: u64) -> layout::Check {
    let free = win::free_space(root).map(|f| f.0);
    let drive = root.to_string_lossy().get(..2).unwrap_or("").to_ascii_uppercase();
    let removable = drives().iter().any(|d| d.removable && d.root.starts_with(&drive));
    let mut check = layout::check_root(env, root, size, free, removable);
    // Чужую папку показываем сразу, на шаге выбора, а не после «Установить» (аудит R2-6).
    if check.problem.is_none() {
        check.problem = install::foreign_root(root);
    }
    check
}

/// Код приглашения: `--invite` или имя файла установщика (`VORDA-Setup-<код>.exe`).
fn invite_code(cli: &Cli) -> Option<String> {
    invite::resolve(cli.invite.as_deref(), std::env::current_exe().ok().as_deref())
}

/// После установки: `pending-invite.json` для ядра. Сбой записи не валит установку — код всё равно уйдёт аргументом.
fn hand_over_invite(env: &Env, code: Option<&str>) {
    // Воронка: откуда пришёл игрок (source.rs) — лаунчер возьмёт слово, только если «Анонимная статистика» включена.
    if let Some(path) = crate::source::hand_over(env, code.is_some()) {
        log(&format!("источник → {}", path.display()));
    }
    // «Приведи друга»: код из ссылки скачивания (`&ref=`) — лаунчер применит его после входа.
    if let Some(path) = crate::source::hand_over_ref(env) {
        log(&format!("код друга → {}", path.display()));
    }
    let Some(code) = code else { return };
    match invite::write_pending(env, code) {
        Ok(path) => log(&format!("приглашение {code} → {}", path.display())),
        Err(e) => log(&format!("приглашение {code}: не записалось ({e})")),
    }
}

/// Корень установки, которую обновляем (29.11, владелец: «нажимаю перезапустить — лаунчер закрывается и ничего,
/// включаю снова — старая версия»). Раньше тихая установка брала папку из реестра: при двух копиях (`D:\VORDA (2)`)
/// обновлялась другая, а при любой ошибке установщик молча выходил. Теперь по порядку:
///   1) `--root <папка>` от нового лаунчера; 2) папка, в которой лежит сам установщик — лаунчер качает его в
///   `<корень>\…\cache\update\<версия>\` (так работают и уже выпущенные 2.0.0/2.0.1); 3) `--dir`; 4) реестр.
fn update_root(cli: &Cli, env: &Env) -> (PathBuf, Option<store::Existing>) {
    if let Some(r) = cli.root.as_ref().and_then(|r| store::existing_at(r)) {
        return (r.root.clone(), Some(r));
    }
    let own = std::env::current_exe().ok().and_then(|exe| exe.ancestors().skip(1).find_map(store::existing_at));
    if let Some(e) = own {
        return (e.root.clone(), Some(e));
    }
    // Нас запустил сам лаунчер (автообновление старых версий без --root): его папка — та, что надо обновить.
    if cli.silent {
        if let Some(e) = win::parent_exe().and_then(|exe| exe.ancestors().skip(1).find_map(store::existing_at)) {
            return (e.root.clone(), Some(e));
        }
    }
    let (found, existing) = default_root(env);
    match cli.dir.as_deref() {
        Some(dir) => {
            let root = layout::root_for_folder(dir);
            let e = store::existing_at(&root);
            (root, e)
        }
        None => (found, existing),
    }
}

/// Итог тихого обновления для лаунчера: `<корень>\update-result.json` {ok, version, error, at}. Лаунчер читает его
/// при запуске и показывает «Обновлено до …» или понятную причину сбоя.
fn write_update_result(root: &Path, version: &str, error: Option<&str>) {
    let mut map = serde_json::Map::new();
    map.insert("ok".into(), serde_json::Value::Bool(error.is_none()));
    map.insert("version".into(), serde_json::Value::String(version.into()));
    map.insert("error".into(), error.map(|e| serde_json::Value::String(e.into())).unwrap_or(serde_json::Value::Null));
    map.insert("at".into(), serde_json::Value::from(store::now_ms()));
    let _ = std::fs::write(root.join("update-result.json"), serde_json::Value::Object(map).to_string());
}

fn silent_install(cli: &Cli, env: &Env, payload: &Payload) -> i32 {
    win::attach_console();
    // 30.11: лаунчер 2.0.2–2.0.3 запускает нас с текущей папкой app — уходим, иначе сами держим её и не можем обновить.
    let _ = std::env::set_current_dir(std::env::temp_dir());
    let (root, existing) = update_root(cli, env);
    println!("VORDA {} → {}", payload.manifest.version, root.display());
    log(&format!("тихая установка {} → {}", payload.manifest.version, root.display()));
    // Автообновление из лаунчера (27.11): он запускает нас и сразу выходит — ждём, пока его процессы закроются
    // (до 60 с). Не закрылись (зависший лаунчер, его помощники) — просим закрыться и завершаем (29.11: раньше
    // установка падала с «VORDA запущена», и игрок оставался на старой версии без объяснений).
    let app = layout::app_dir(&root);
    for _ in 0..120 {
        if !app.is_dir() || win::processes_in(&app).is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    let left = if app.is_dir() { win::processes_in(&app) } else { Vec::new() };
    if !left.is_empty() {
        log(&format!("процессы лаунчера не закрылись сами ({}), закрываю", left.len()));
        win::close_processes(&left, Duration::from_secs(5));
    }
    let options = match (&existing, cli.options_explicit) {
        (Some(e), false) if e.root == root => e.options.clone(),
        _ => cli.options.clone(),
    };
    let old_exe = store::read_record(&root).map(|r| app.join(r.app_exe));
    let cancel = AtomicBool::new(false);
    let mut last = 0;
    // Файлы заняты (антивирус, индексатор, зависший помощник) — одна повторная попытка через 3 с.
    let mut attempt = 0;
    let result = loop {
        let r = install::install(env, payload, &root, &options, &cancel, |r| {
            let pct = (r.done * 100).checked_div(r.total).unwrap_or(0);
            if r.phase != "extract" || pct >= last + 10 {
                last = pct;
                log(&format!("{} {}%", r.label, pct));
            }
        });
        if attempt == 0 && matches!(&r, Err(p) if p.code == "app_running") {
            attempt += 1;
            log("файлы ещё заняты — повтор через 3 с");
            win::close_processes(&win::processes_in(&app), Duration::from_secs(3));
            std::thread::sleep(Duration::from_secs(3));
            continue;
        }
        break r;
    };
    match result {
        Ok(out) => {
            for w in &out.warnings {
                println!("Предупреждение: {w}");
            }
            println!("Готово: {}", out.exe.display());
            log(&format!("установлено: {}", out.exe.display()));
            write_update_result(&root, &payload.manifest.version, None);
            let code = invite_code(cli);
            hand_over_invite(env, code.as_deref());
            if cli.launch {
                let link = code.as_deref().map(invite::deep_link);
                let _ = win::spawn_detached(&out.exe, &link.iter().map(String::as_str).collect::<Vec<_>>());
            }
            0
        }
        Err(p) => {
            eprintln!("{}: {}", p.title, p.message);
            log(&format!("ошибка {}: {}", p.code, p.message));
            write_update_result(&root, &payload.manifest.version, Some(&format!("{}: {}", p.title, p.message)));
            // Игрок нажал «Перезапустить» — не оставляем его без лаунчера: открываем прежнюю версию, она покажет причину.
            if cli.launch {
                if let Some(exe) = old_exe.filter(|e| e.is_file()) {
                    let _ = win::spawn_detached(&exe, &[]);
                }
            }
            if p.code == "cancelled" { 2 } else { 1 }
        }
    }
}

fn uninstall_entry(cli: Cli, env: Env) -> i32 {
    let exe = std::env::current_exe().unwrap_or_default();
    // Корень: явный → из реестра → из расположения exe (<корень>\app\uninstall.exe).
    let root = cli
        .root
        .clone()
        .or_else(|| win::reg_get_str(&env.uninstall_key, "InstallLocation").map(PathBuf::from))
        .or_else(|| exe.parent().and_then(|app| app.parent()).filter(|r| store::read_record(r).is_some()).map(Path::to_path_buf));
    let Some(root) = root.filter(|r| r.is_dir()) else {
        if cli.silent {
            win::attach_console();
            eprintln!("VORDA не установлен.");
        } else {
            win::message_box("Удаление VORDA", "VORDA на этом компьютере не найден — удалять нечего.", false);
        }
        return 1;
    };
    // Exe внутри удаляемой папки не может удалить сам себя: перезапускаемся из временной копии.
    if !cli.from_temp && layout::inside(&exe, &root) {
        // Своя свежая папка, а не корень %TEMP%: рядом с копией не окажется чужих DLL (аудит безопасности R2-8).
        // create_dir, а не create_dir_all: заранее созданную кем-то папку не используем.
        let dir = std::env::temp_dir().join(format!("VORDA-Uninstall-{}", store::now_ms()));
        let copy = dir.join("uninstall.exe");
        if std::fs::create_dir(&dir).is_ok() && std::fs::copy(&exe, &copy).is_ok() {
            let mut args: Vec<String> = vec!["--uninstall".into(), "--from-temp".into(), "--root".into(), root.to_string_lossy().into()];
            if cli.silent {
                args.push("--silent".into());
            }
            if cli.purge {
                args.push("--purge".into());
            }
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            if win::spawn_detached(&copy, &refs).is_ok() {
                return 0;
            }
        }
        log("не удалось перезапуститься из временной копии — удаляю как есть");
    }
    if cli.silent {
        win::attach_console();
        let app = layout::app_dir(&root);
        win::close_processes(&win::processes_in(&app), Duration::from_secs(5));
        let code = match install::uninstall(&env, &root, !cli.purge, |_| {}) {
            Ok(r) => {
                println!("VORDA удалён.{}", r.kept_data.map(|p| format!(" Миры и сборки остались в {}", p.display())).unwrap_or_default());
                0
            }
            Err(p) => {
                eprintln!("{}: {}", p.title, p.message);
                1
            }
        };
        // Копия деинсталлятора остаётся в %TEMP%: её уберёт следующая установка (leftovers::sweep) или очистка диска.
        // Скрытый cmd с «ping + rd» Защитник считал самоудалением вредоноса (27.11).
        return code;
    }
    let Some(_single) = win::SingleInstance::acquire(MUTEX, "Удаление VORDA") else { return 0 };
    if !ensure_webview2(&cli) {
        return 1;
    }
    window(cli, env, Mode::Uninstall { root })
}


fn serve(request: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let path = request.uri().path();
    if let Some(name) = path.strip_prefix("/covers/").and_then(|n| n.strip_suffix(".webp")) {
        if let Some((_, bytes)) = COVERS.iter().find(|(n, _)| *n == name) {
            return Response::builder().header(CONTENT_TYPE, "image/webp").header("Cache-Control", "max-age=86400").body(Cow::Borrowed(*bytes)).unwrap();
        }
    }
    let (body, mime): (&'static [u8], &str) = match path {
        "/" | "/index.html" => (INDEX, "text/html; charset=utf-8"),
        "/fonts/unbounded.woff2" => (UNBOUNDED, "font/woff2"),
        "/fonts/onest.woff2" => (ONEST, "font/woff2"),
        _ => return Response::builder().status(404).body(Cow::Borrowed(&b""[..])).unwrap(),
    };
    Response::builder()
        .header(CONTENT_TYPE, mime)
        .header("Cache-Control", "no-store")
        .body(Cow::Borrowed(body))
        .unwrap()
}

fn send(proxy: &EventLoopProxy<UserEvent>, value: Value) {
    let _ = proxy.send_event(UserEvent::Send(value));
}

fn problem(p: &Problem) -> Value {
    json!({"kind": "failed", "problem": p})
}

fn window(cli: Cli, env: Env, mode: Mode) -> i32 {
    let installing = matches!(mode, Mode::Install { .. });
    let invite_code = if installing { invite_code(&cli) } else { None };
    if let Some(code) = &invite_code {
        log(&format!("приглашение по ссылке: {code}"));
    }
    let title = if installing { "Установка VORDA" } else { "Удаление VORDA" };
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let window = match WindowBuilder::new()
        .with_title(title)
        .with_inner_size(LogicalSize::new(960.0, 640.0))
        .with_resizable(false)
        .with_decorations(false)
        .with_undecorated_shadow(true)
        .with_background_color((6, 7, 10, 255))
        .with_visible(false)
        .build(&event_loop)
    {
        Ok(w) => w,
        Err(e) => {
            win::message_box(title, &format!("Не удалось открыть окно: {e}"), true);
            return 1;
        }
    };
    if let Some(monitor) = window.current_monitor() {
        let (m, s, p) = (monitor.size(), window.outer_size(), monitor.position());
        window.set_outer_position(PhysicalPosition::new(p.x + (m.width as i32 - s.width as i32) / 2, p.y + (m.height as i32 - s.height as i32) / 2));
    }
    win::round_corners(window.hwnd());
    win::set_window_icon(window.hwnd());
    // Окно появляется сразу (тёмный фон сцены), не дожидаясь холодного старта WebView2 (~0,5–0,8 с);
    // интерфейс затем плавно проявляется.
    window.set_visible(true);
    let window_ms = crate::STARTED.get().map(|s| s.elapsed().as_millis()).unwrap_or(0);
    log(&format!("окно на экране через {window_ms} мс"));

    // Профиль WebView — во временной папке, а не рядом с exe (wry по умолчанию создаёт
    // «VORDA-Setup.exe.WebView2» прямо в «Загрузках»).
    // Свой профиль на каждый запуск: общий профиль держит ещё не закрывшийся WebView2 прошлого
    // запуска, и новый ждёт его секундами (замерено: 6,5 с при удалении сразу после установки).
    let webview_dir = std::env::temp_dir().join(format!("VORDA-Setup-WebView-{}", std::process::id()));
    // Остатки прошлых запусков (профили WebView, копии деинсталлятора); занятые (живые) просто не удалятся.
    // Своя папка и папка своей копии деинсталлятора — не трогаются.
    {
        let mut keep = vec![webview_dir.clone()];
        if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
            keep.push(dir);
        }
        crate::leftovers::sweep(&std::env::temp_dir(), &keep);
    }
    // Свой профиль WebView после выхода уберёт лаунчер при запуске (после удаления VORDA — следующая установка).
    let cleanup_file = env.appdata.join(crate::layout::APP_ID).join(crate::leftovers::FILE);
    let mut context = WebContext::new(Some(webview_dir.clone()));
    let ipc_proxy = proxy.clone();
    let webview = WebViewBuilder::new_with_web_context(&mut context)
        .with_custom_protocol("vorda".into(), |_, request| serve(request))
        // VORDA_SETUP_MOTION=1 — для проверок: движение даже при выключенных анимациях Windows (RDP, ВМ).
        .with_url(if std::env::var_os("VORDA_SETUP_MOTION").is_some() { "vorda://localhost/index.html?motion=1" } else { "vorda://localhost/index.html" })
        .with_background_color((6, 7, 10, 255))
        .with_ipc_handler(move |request: Request<String>| {
            let _ = ipc_proxy.send_event(UserEvent::Ipc(request.into_body()));
        })
        .with_navigation_handler(|url| url.starts_with("http://vorda.localhost/") || url.starts_with("vorda://"))
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_devtools(cfg!(debug_assertions))
        .with_default_context_menus(cfg!(debug_assertions))
        .with_browser_accelerator_keys(false)
        .with_additional_browser_args("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required")
        .build(&window);
    let webview = match webview {
        Ok(w) => w,
        Err(e) => {
            log(&format!("WebView: {e}"));
            win::message_box(title, &format!("Не удалось запустить окно установщика (WebView2): {e}\n\nПерезагрузите компьютер и попробуйте снова или скачайте установщик заново: {DOWNLOAD_PAGE}"), true);
            return 1;
        }
    };
    log("окно и WebView созданы");

    let busy = Arc::new(AtomicBool::new(false));
    let cancel = Arc::new(AtomicBool::new(false));
    let mut launch_exe: Option<PathBuf> = None;
    let mut shown = false;
    let mut exit_code = 0;
    let started: Instant = *crate::STARTED.get().unwrap();
    let uninstall_root = match &mode {
        Mode::Uninstall { root } => Some(root.clone()),
        _ => None,
    };

    // Страховка: если страница по какой-то причине не прислала `show`, окно всё равно появится.
    let fallback = proxy.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(3));
        let _ = fallback.send_event(UserEvent::Ipc(r#"{"cmd":"show"}"#.into()));
    });

    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let reply = |value: Value| {
            let _ = webview.evaluate_script(&format!("window.vorda&&window.vorda.receive({value})"));
        };
        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                if busy.load(Ordering::Relaxed) {
                    reply(json!({"kind": "confirmClose"}));
                } else {
                    *flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(UserEvent::Send(value)) => {
                // Запоминаем, что запускать по «Запустить VORDA», и код выхода.
                match value["kind"].as_str() {
                    Some("installed") => {
                        launch_exe = value["outcome"]["exe"].as_str().map(PathBuf::from);
                        exit_code = 0;
                    }
                    Some("uninstalled") => exit_code = 0,
                    Some("failed") if value["problem"]["code"] != "cancelled" => exit_code = 1,
                    _ => {}
                }
                reply(value);
            }
            Event::UserEvent(UserEvent::Idle) => busy.store(false, Ordering::Relaxed),
            // Свёрнутое окно: лента обложек останавливается полностью (WebView2 сам не всегда это делает).
            Event::WindowEvent { event: WindowEvent::Resized(_), .. } => {
                reply(json!({"kind": "visible", "on": !window.is_minimized()}));
            }
            Event::UserEvent(UserEvent::Ipc(body)) => {
                let command = match serde_json::from_str::<Command>(&body) {
                    Ok(c) => c,
                    Err(e) => {
                        log(&format!("непонятная команда {body}: {e}"));
                        return;
                    }
                };
                match command {
                    Command::Ready => {
                        let mut state = init_state(&env, &mode, cli.dir.as_deref());
                        state["invite"] = json!(invite_code);
                        reply(state)
                    }
                    Command::Show => {
                        if !shown {
                            shown = true;
                            window.set_focus();
                            let ms = started.elapsed().as_millis();
                            log(&format!("интерфейс готов через {ms} мс после запуска"));
                            if cli.timing {
                                let _ = std::fs::write(std::env::temp_dir().join("VORDA-Setup-timing.txt"), format!("window={window_ms} ui={ms}"));
                            }
                        }
                    }
                    Command::Check { root } => {
                        if let Mode::Install { payload } = &mode {
                            reply(json!({"kind": "checked", "check": check(&env, &root, payload.manifest.total_size)}));
                        }
                    }
                    Command::PickFolder => {
                        if let Mode::Install { payload } = &mode {
                            let picked = rfd::FileDialog::new().set_title("Куда установить VORDA").set_parent(&window).pick_folder();
                            if let Some(folder) = picked {
                                let root = layout::root_for_folder(&folder);
                                reply(json!({"kind": "checked", "picked": true, "check": check(&env, &root, payload.manifest.total_size)}));
                            }
                        }
                    }
                    Command::Install { root, options } => {
                        let Mode::Install { payload } = &mode else { return };
                        if busy.swap(true, Ordering::Relaxed) {
                            return;
                        }
                        cancel.store(false, Ordering::Relaxed);
                        let (payload, env, proxy, cancel, code) = (payload.clone(), env.clone(), proxy.clone(), cancel.clone(), invite_code.clone());
                        log(&format!("установка в {} {:?}", root.display(), options));
                        std::thread::spawn(move || {
                            let mut last = Instant::now() - Duration::from_secs(1);
                            let result = install::install(&env, &payload, &root, &options, &cancel, |r: Report| {
                                // Не чаще 30 раз в секунду: интерфейсу хватает, а WebView не захлёбывается.
                                if r.phase != "extract" || r.done == r.total || last.elapsed() >= Duration::from_millis(33) {
                                    last = Instant::now();
                                    send(&proxy, json!({"kind": "progress", "report": r}));
                                }
                            });
                            match result {
                                Ok(out) => {
                                    log(&format!("установлено: {}", out.exe.display()));
                                    hand_over_invite(&env, code.as_deref());
                                    send(&proxy, json!({"kind": "installed", "outcome": out}));
                                }
                                Err(p) => {
                                    log(&format!("ошибка {}: {}", p.code, p.message));
                                    send(&proxy, problem(&p));
                                }
                            }
                            let _ = proxy.send_event(UserEvent::Idle);
                        });
                    }
                    Command::Cancel => cancel.store(true, Ordering::Relaxed),
                    Command::CloseApp { root } => {
                        let proxy = proxy.clone();
                        std::thread::spawn(move || {
                            let app = layout::app_dir(&root);
                            win::close_processes(&win::processes_in(&app), Duration::from_secs(5));
                            send(&proxy, json!({"kind": "appClosed", "stillRunning": !win::processes_in(&app).is_empty()}));
                        });
                    }
                    Command::Launch => {
                        if let Some(exe) = launch_exe.as_ref() {
                            let link = invite_code.as_deref().map(invite::deep_link);
                            if let Err(e) = win::spawn_detached(exe, &link.iter().map(String::as_str).collect::<Vec<_>>()) {
                                reply(problem(&Problem::new("launch", "Не получилось запустить VORDA", format!("{e}. Откройте лаунчер ярлыком на рабочем столе."), None)));
                                return;
                            }
                        }
                        *flow = ControlFlow::Exit;
                    }
                    Command::Uninstall { keep_data } => {
                        let Some(root) = uninstall_root.clone() else { return };
                        if busy.swap(true, Ordering::Relaxed) {
                            return;
                        }
                        let (env, proxy) = (env.clone(), proxy.clone());
                        log(&format!("удаление {} (сохранить данные: {keep_data})", root.display()));
                        std::thread::spawn(move || {
                            match install::uninstall(&env, &root, keep_data, |r| send(&proxy, json!({"kind": "progress", "report": r}))) {
                                Ok(r) => send(&proxy, json!({"kind": "uninstalled", "removed": r})),
                                Err(p) => send(&proxy, problem(&p)),
                            }
                            let _ = proxy.send_event(UserEvent::Idle);
                        });
                    }
                    Command::DataSize => {
                        let (env, proxy, root) = (env.clone(), proxy.clone(), uninstall_root.clone());
                        std::thread::spawn(move || {
                            let path = store::read_storage(&env).map(|s| s.root).or_else(|| root.map(|r| layout::data_dir(&r))).filter(|p| p.is_dir());
                            let bytes = path.as_deref().map(install::dir_size).unwrap_or(0);
                            send(&proxy, json!({"kind": "dataSize", "path": path, "bytes": bytes, "text": layout::size(bytes)}));
                        });
                    }
                    Command::OpenFolder { path } => {
                        if path.is_dir() {
                            win::open_in_explorer(&path);
                        }
                    }
                    Command::OpenDownload => win::open_url(DOWNLOAD_PAGE),
                    Command::Minimize => window.set_minimized(true),
                    Command::Close { force } => {
                        if busy.load(Ordering::Relaxed) && !force {
                            reply(json!({"kind": "confirmClose"}));
                        } else {
                            cancel.store(true, Ordering::Relaxed);
                            *flow = ControlFlow::Exit;
                        }
                    }
                    Command::Drag => {
                        let _ = window.drag_window();
                    }
                }
            }
            Event::LoopDestroyed => {
                // WebView2 держит профиль, пока живёт: после установки его уберёт лаунчер при запуске (cleanup.json),
                // после удаления — следующая установка. Без скрытого cmd (Защитник, 27.11).
                if installing {
                    let _ = crate::leftovers::remember(&cleanup_file, std::slice::from_ref(&webview_dir), &std::env::temp_dir());
                }
                std::process::exit(exit_code);
            }
            _ => {}
        }
    })
}

fn init_state(env: &Env, mode: &Mode, dir: Option<&Path>) -> Value {
    match mode {
        Mode::Install { payload } => {
            let m = &payload.manifest;
            let (mut root, existing) = default_root(env);
            // --dir в оконном режиме: заранее выбранная папка (удобно для проверок и для ссылок «поставить на D:»).
            if let (Some(dir), None) = (dir, &existing) {
                root = layout::root_for_folder(dir);
            }
            let relation = existing.as_ref().map(|e| match store::compare_versions(&m.version, &e.version) {
                std::cmp::Ordering::Greater => "newer",
                std::cmp::Ordering::Equal => "same",
                std::cmp::Ordering::Less => "older",
            });
            let storage = store::read_storage(env).map(|s| json!({"root": s.root, "exists": s.root.is_dir()}));
            json!({
                "kind": "init",
                "mode": "install",
                "version": m.version,
                "size": m.total_size,
                "sizeText": layout::size(m.total_size),
                "existing": existing,
                "relation": relation,
                "legacy": env.legacy_root.as_ref().map(|r| json!({
                    "root": r,
                    "version": win::reg_get_str(layout::LEGACY_UNINSTALL_KEY, "DisplayVersion"),
                })),
                "storage": storage,
                "drives": drives(),
                "systemDrive": env.system_drive,
                "defaultRoot": env.default_root(),
                "check": check(env, &root, m.total_size),
                "rootsForDrives": drives().iter().map(|d| (d.root.clone(), env.root_for_drive(&d.root))).collect::<std::collections::BTreeMap<_, _>>(),
            })
        }
        Mode::Uninstall { root, .. } => {
            let existing = store::existing_at(root);
            json!({
                "kind": "init",
                "mode": "uninstall",
                "root": root,
                "version": existing.map(|e| e.version),
                "data": store::read_storage(env).map(|s| s.root).unwrap_or_else(|| layout::data_dir(root)),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Каждая команда, которую шлёт ui/index.html, должна разбираться — иначе кнопка молча не работает.
    #[test]
    fn every_ui_command_parses() {
        let samples = [
            r#"{"cmd":"ready"}"#,
            r#"{"cmd":"show"}"#,
            r#"{"cmd":"check","root":"D:/VORDA"}"#,
            r#"{"cmd":"pickFolder"}"#,
            r#"{"cmd":"install","root":"D:/VORDA","options":{"desktop":true,"startMenu":false,"autostart":true}}"#,
            r#"{"cmd":"cancel"}"#,
            r#"{"cmd":"closeApp","root":"D:/VORDA"}"#,
            r#"{"cmd":"launch"}"#,
            r#"{"cmd":"uninstall","keepData":false}"#,
            r#"{"cmd":"dataSize"}"#,
            r#"{"cmd":"openFolder","path":"D:/VORDA/data"}"#,
            r#"{"cmd":"openDownload"}"#,
            r#"{"cmd":"minimize"}"#,
            r#"{"cmd":"close","force":true}"#,
            r#"{"cmd":"drag"}"#,
        ];
        let mut names = Vec::new();
        for json in samples {
            let parsed: Command = serde_json::from_str(json).unwrap_or_else(|e| panic!("{json}: {e}"));
            names.push(serde_json::from_str::<Value>(json).unwrap()["cmd"].as_str().unwrap().to_string());
            if let Command::Uninstall { keep_data } = parsed {
                assert!(!keep_data);
            }
            if let Command::Install { options, .. } = parsed {
                assert_eq!(options, Options { desktop: true, start_menu: false, autostart: true });
            }
        }
        // И наоборот: в интерфейсе нет команд, которых не знает Rust.
        let html = std::str::from_utf8(INDEX).unwrap();
        for part in html.split("cmd: '").skip(1) {
            let name = part.split('\'').next().unwrap();
            assert!(names.iter().any(|n| n == name), "интерфейс шлёт неизвестную команду {name}");
        }
    }

    #[test]
    fn covers_are_served() {
        let request = |path: &str| Request::builder().uri(format!("vorda://localhost{path}")).body(Vec::new()).unwrap();
        assert_eq!(serve(request("/covers/tlou.webp")).status(), 200);
        assert_eq!(serve(request("/index.html")).status(), 200);
        assert_eq!(serve(request("/covers/../../secret")).status(), 404);
        assert_eq!(serve(request("/covers/nope.webp")).status(), 404);
        // Все обложки из карусели действительно встроены.
        let html = std::str::from_utf8(INDEX).unwrap();
        for (name, _) in COVERS {
            assert!(html.contains(&format!("['{name}'")), "обложка {name} не используется");
        }
    }
}
