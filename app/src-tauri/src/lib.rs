//! VORDA Launcher — ядро на Rust (Tauri 2). Контракт с интерфейсом — `docs/BRIDGE.md`.
pub mod account;
pub mod boost;
pub mod boost_profile;
pub mod catalog;
pub mod clips;
pub mod cloud_world;
pub mod world_preview;
pub mod compat;
pub mod content;
pub mod content_catalog;
pub mod crash;
pub mod crash_send;
pub mod hotkey;
pub mod fixcheck;
pub mod credential_store;
pub mod game;
pub mod game_accounts;
pub mod game_bridge;
pub mod genesis;
pub mod guide;
pub mod gl_check;
pub mod hosting_world;
pub mod install;
pub mod leftovers;
pub mod library;
pub mod link;
pub mod maintenance;
pub mod migrate;
pub mod modinstall;
pub mod museum;
pub mod museum_schem;
pub mod net;
pub mod optifine;
// «Играть со мной»: шейдеры, ресурспаки и выбор шейдера в ссылке-приглашении (docs/handoff/play-link.md)
pub mod play_link;
pub mod packtools;
pub mod party;
pub mod challenge;
pub mod vorda_servers;
pub mod quest;
pub mod quest_pack;
pub mod trial;
pub mod platform;
pub mod prefs;
pub mod pulse;
pub mod redact;
pub mod selftest;
// 04.12: «VORDA Съёмка» — сборка и мир-сцена для ролика (filming.rs), ссылка vorda://filming.
pub mod filming;
pub mod replicate;
pub mod rights;
pub mod runtime;
pub mod sleep;
pub mod storage;
pub mod system;
pub mod tuning;
pub mod updater;
// Анонимная статистика и воронка новых игроков (docs/handoff/funnel.md).
pub mod usage;
pub mod util;
pub mod wardrobe;
pub mod webperm;
pub mod watch;
pub mod shots;
pub mod voice;
// Студия: publish — «Проверка и выпуск» (studio_publish.rs, docs/handoff/studio-publish.md)
pub mod studio_publish;
// Студия: world — «Мир и спавн» (studio_world.rs, docs/handoff/studio-world.md)
pub mod studio_world;
// Студия: translate — «Перевод» (studio_translate.rs, docs/handoff/studio-translate.md)
pub mod studio_translate;
// Студия: recipes — «Рецепты и баланс» (studio_recipes.rs, docs/handoff/studio-recipes.md)
pub mod studio_recipes;
// Студия: quests — «Квесты и достижения» (studio_quests.rs, docs/handoff/studio-quests.md)
pub mod studio_quests;
// Студия вдвоём — правки сборки вдвоём с другом (studio_duo.rs, docs/handoff/studio-duo.md)
pub mod studio_duo;

use crate::account::Accounts;
use crate::catalog::Catalog;
use crate::game_accounts::GameAccounts;
use crate::runtime::Layout;
use crate::util::{Cancel, Res};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

/// Профили автонастройки: `packs\optimization-profiles.json` (сессия «Сборки»), иначе встроенные.
pub fn load_tuning_profiles() -> Vec<tuning::TuningProfile> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("resources").join("optimization-profiles.json"));
            candidates.push(dir.join("optimization-profiles.json"));
        }
    }
    if cfg!(debug_assertions) {
        candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("packs").join("optimization-profiles.json"));
    }
    let builtin = tuning::builtin_profiles();
    let external = candidates.iter().find_map(|p| tuning::load_profiles(p)).unwrap_or_default();
    builtin.into_iter().map(|b| external.iter().find(|e| e.id == b.id).cloned().unwrap_or(b)).collect()
}

/// Состояние ядра.
pub struct Core {
    /// Профиль старого лаунчера (`%APPDATA%\VORDA Launcher Lab`): указатель на хранилище, link-prefs — общие.
    profile: PathBuf,
    /// Данные нового лаунчера (`%APPDATA%\ru.playvorda.launcher`): настройки, аккаунты.
    data: PathBuf,
    prefs: prefs::Store,
    catalog: Arc<Catalog>,
    accounts: Accounts,
    players: GameAccounts,
    game: game::Game,
    jobs: install::Jobs,
    sleep: sleep::Sleep,
    storage_progress: Arc<Mutex<Option<storage::StorageProgress>>>,
    deep_link: Mutex<Option<Value>>,
    app: OnceLock<AppHandle>,
}

type Core_<'a> = State<'a, Arc<Core>>;

impl Core {
    fn layout(&self) -> Res<Layout> {
        Ok(Layout::new(&storage::resolve(&self.profile)?))
    }

    fn emit<S: serde::Serialize + Clone>(&self, event: &str, payload: S) {
        // Воронка (usage.rs): вход, установка сборки, запуск и закрытие игры — по тем же событиям, что видит интерфейс.
        if matches!(event, "vorda:account" | "vorda:install-done" | "vorda:game") {
            if let Ok(value) = serde_json::to_value(&payload) {
                usage::observe(event, &value);
            }
        }
        if let Some(app) = self.app.get() {
            let _ = app.emit(event, payload);
        }
    }

    fn effect_of(&self) -> impl Fn(&str) -> Option<&'static str> + '_ {
        let entries = self.catalog.entries();
        move |id: &str| entries.iter().find(|e| e.id() == id).map(|e| e.effect())
    }

    fn library(&self) -> Res<library::Snapshot> {
        let layout = self.layout()?;
        let entries = self.catalog.entries();
        library::scan(&layout, &|id| entries.iter().find(|e| e.id() == id).map(|e| e.effect()))
    }

    fn window(&self) -> Option<WebviewWindow> {
        self.app.get().and_then(|a| a.get_webview_window("main"))
    }
}

async fn blocking<T: Send + 'static>(task: impl FnOnce() -> Res<T> + Send + 'static) -> Res<T> {
    tauri::async_runtime::spawn_blocking(task).await.map_err(|_| "Операция прервалась.".to_string())?
}

// ---------- 1. Окно, система, сон ----------

#[tauri::command]
fn window_action(window: WebviewWindow, action: String) -> Res<()> {
    let result = match action.as_str() {
        "minimize" => window.minimize(),
        "maximize" => window.is_maximized().and_then(|m| if m { window.unmaximize() } else { window.maximize() }),
        "close" => window.close(),
        "drag" => window.start_dragging(),
        _ => return Err("Неизвестное действие окна.".into()),
    };
    result.map_err(|_| "Не удалось изменить окно.".into())
}

fn apply_window_size(window: &WebviewWindow, size: &str) -> Res<Value> {
    let (w, h) = size.split_once('x').and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?))).ok_or("Недопустимый размер окна.")?;
    if !prefs::WINDOW_SIZES.contains(&size) {
        return Err("Недопустимый размер окна.".into());
    }
    let error = |_| "Не удалось изменить размер окна.".to_string();
    if window.is_maximized().map_err(error)? {
        window.unmaximize().map_err(error)?;
    }
    let scale = window.scale_factor().map_err(error)?;
    let requested: tauri::PhysicalSize<u32> = tauri::LogicalSize::new(w, h).to_physical(scale);
    if let Some(monitor) = window.current_monitor().map_err(error)? {
        let work = monitor.work_area();
        let fitted = tauri::PhysicalSize::new(requested.width.min(work.size.width), requested.height.min(work.size.height));
        window.set_size(fitted).map_err(error)?;
        let actual = window.outer_size().map_err(error)?;
        let x = work.position.x + (work.size.width.saturating_sub(actual.width) / 2) as i32;
        let y = work.position.y + (work.size.height.saturating_sub(actual.height) / 2) as i32;
        window.set_position(tauri::PhysicalPosition::new(x, y)).map_err(error)?;
    } else {
        window.set_size(requested).map_err(error)?;
    }
    let inner = window.inner_size().map_err(error)?.to_logical::<u32>(scale);
    Ok(json!({"width": inner.width, "height": inner.height}))
}

#[tauri::command]
fn set_window_size(window: WebviewWindow, size: String) -> Res<Value> {
    apply_window_size(&window, &size)
}

// Аудит 27.11: синхронные команды Tauri 2 выполняются в главном потоке — пока они идут, окно не отвечает.
// Сведения о ПК (видеокарты, на Linux — связка ключей по D-Bus), диски (сетевой диск может отвечать секундами)
// и проба OpenGL (скрытое окно и контекст) — в фоновом потоке.
#[tauri::command]
async fn system_info() -> Res<system::SystemInfo> {
    blocking(|| Ok(system::info())).await
}

#[tauri::command]
async fn app_info(core: Core_<'_>) -> Res<Value> {
    let profile = core.profile.clone();
    let info = blocking(move || Ok(storage::info(&profile).ok())).await?;
    Ok(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "dataDir": info.as_ref().map(|i| i.root.display().to_string()).unwrap_or_default(),
        "profileDir": core.profile.display().to_string(),
        "firstRun": info.is_some_and(|i| i.needs_choice),
    }))
}

#[tauri::command]
fn open_external(url: String) -> Res<()> {
    system::open_external(&url)
}

#[tauri::command]
fn sleep_state(core: Core_<'_>) -> sleep::SleepState {
    core.sleep.state()
}

#[tauri::command]
fn set_idle(core: Core_<'_>, idle: bool) -> sleep::SleepState {
    core.sleep.set_idle(idle)
}

#[tauri::command]
fn sleep_now(core: Core_<'_>) {
    core.sleep.sleep_now(sleep::Reason::Manual);
}

// ---------- 2. Настройки ----------

#[tauri::command]
fn read_preferences(core: Core_<'_>) -> prefs::Preferences {
    core.prefs.get()
}

#[tauri::command]
fn save_preferences(core: Core_<'_>, window: WebviewWindow, patch: Value) -> Res<prefs::Preferences> {
    let before = core.prefs.get();
    let next = core.prefs.patch(&patch)?;
    if next.sleep != before.sleep {
        core.sleep.set_enabled(next.sleep);
    }
    if next.window_size != before.window_size {
        let _ = apply_window_size(&window, &next.window_size);
    }
    if next.link_default != before.link_default {
        let _ = core.game.link_change(None, Some(next.link_default));
    }
    if next.usage_stats != before.usage_stats {
        if let Ok(config) = app_dir(window.app_handle(), AppDir::Config) {
            usage::set_enabled(next.usage_stats && !test_mode(), &config);
        }
    }
    Ok(next)
}

#[tauri::command]
fn reset_preferences(core: Core_<'_>) -> Res<prefs::Preferences> {
    core.prefs.reset()
}

// ---------- 3. Хранилище ----------

#[tauri::command]
async fn storage_info(core: Core_<'_>) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || {
        let mut value = serde_json::to_value(storage::info(&core.profile)?).map_err(|e| e.to_string())?;
        if let Some(progress) = core.storage_progress.lock().ok().and_then(|p| p.clone()) {
            value["moving"] = json!(true);
            value["progress"] = serde_json::to_value(progress).map_err(|e| e.to_string())?;
        }
        Ok(value)
    })
    .await
}

#[tauri::command]
async fn storage_choose(core: Core_<'_>, drive: String) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || {
        storage::choose(&core.profile, Path::new(&drive))?;
        serde_json::to_value(storage::info(&core.profile)?).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn storage_move(core: Core_<'_>, drive: String) -> Res<storage::MigrateResult> {
    let core = core.inner().clone();
    if core.game.active() || !core.jobs.list().is_empty() {
        return Err("Закрой игру и дождись окончания загрузок перед переносом библиотеки.".into());
    }
    blocking(move || {
        let drive = PathBuf::from(drive);
        let eligible = storage::info(&core.profile)?.drives.into_iter().any(|d| d.root == drive && d.target.is_some());
        if !eligible {
            return Err("Выбери доступный диск из списка.".into());
        }
        let progress = core.storage_progress.clone();
        let emitter = core.clone();
        let result = storage::migrate(&core.profile, &drive, |event| {
            if let Ok(mut last) = progress.lock() {
                *last = Some(event.clone());
            }
            emitter.emit("vorda:storage-progress", event);
        });
        if let Ok(mut last) = core.storage_progress.lock() {
            *last = None;
        }
        result
    })
    .await
}

// ---------- 4. Каталог ----------

#[tauri::command]
fn catalog_status(core: Core_<'_>) -> catalog::Status {
    core.catalog.status()
}

fn refresh_catalog(core: Arc<Core>) {
    tauri::async_runtime::spawn(async move {
        let _ = core.catalog.refresh().await;
        core.emit("vorda:catalog-updated", core.catalog.status());
    });
}

#[tauri::command]
fn catalog_refresh(core: Core_<'_>) -> catalog::Status {
    refresh_catalog(core.inner().clone());
    let mut status = core.catalog.status();
    status.refreshing = true;
    status
}

fn installed_map(core: &Core) -> std::collections::HashMap<String, String> {
    core.library().map(|s| library::installed_catalog(&s)).unwrap_or_default()
}

#[tauri::command]
async fn catalog_query(core: Core_<'_>, query: catalog::Query) -> Res<catalog::Page> {
    let core = core.inner().clone();
    blocking(move || {
        let installed = installed_map(&core);
        Ok(catalog::query(&core.catalog.entries(), &query, system::machine(), &installed))
    })
    .await
}

#[tauri::command]
async fn catalog_get(core: Core_<'_>, id: String) -> Res<catalog::PackDetail> {
    let core = core.inner().clone();
    blocking(move || {
        let entry = core.catalog.find(&id).ok_or("Этой сборки нет в каталоге.")?;
        let installed = installed_map(&core);
        Ok(entry.detail(system::machine(), installed.get(&id)))
    })
    .await
}

#[tauri::command]
async fn catalog_recommend(core: Core_<'_>, themes: Option<Vec<String>>, limit: Option<usize>) -> Res<Vec<catalog::Card>> {
    let core = core.inner().clone();
    blocking(move || {
        let themes = themes.unwrap_or_else(|| core.prefs.get().favorite_themes);
        let installed = installed_map(&core);
        Ok(catalog::recommend(&core.catalog.entries(), &themes, limit.unwrap_or(3).clamp(1, 12), system::machine(), &installed))
    })
    .await
}

// ---------- 5. Библиотека ----------

#[tauri::command]
async fn library_list(core: Core_<'_>) -> Res<library::Snapshot> {
    let core = core.inner().clone();
    blocking(move || core.library()).await
}

#[tauri::command]
async fn library_get(core: Core_<'_>, slug: String) -> Res<library::Instance> {
    let core = core.inner().clone();
    blocking(move || {
        let dir = library::instance_dir(&core.layout()?, &slug)?;
        Ok(library::to_instance(&slug, &dir, &library::read_manifest(&dir)?, &core.effect_of()))
    })
    .await
}

#[tauri::command]
fn library_settings(core: Core_<'_>, slug: String) -> Res<library::PackSettings> {
    Ok(library::read_settings(&library::instance_dir(&core.layout()?, &slug)?))
}

#[tauri::command]
fn library_save_settings(core: Core_<'_>, slug: String, patch: Value) -> Res<library::PackSettings> {
    let dir = library::instance_dir(&core.layout()?, &slug)?;
    let settings = library::save_settings(&dir, &patch)?;
    if let Some(on) = patch.get("link").and_then(Value::as_str) {
        let value = match on {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        };
        let _ = core.game.link_change(Some((&slug, value)), None);
    }
    core.emit("vorda:library-changed", json!({"slug": slug}));
    Ok(settings)
}

#[tauri::command]
async fn library_rename(core: Core_<'_>, slug: String, name: String) -> Res<library::Instance> {
    let core = core.inner().clone();
    blocking(move || {
        let dir = library::instance_dir(&core.layout()?, &slug)?;
        library::rename(&dir, &name)?;
        core.emit("vorda:library-changed", json!({"slug": slug}));
        Ok(library::to_instance(&slug, &dir, &library::read_manifest(&dir)?, &core.effect_of()))
    })
    .await
}

#[tauri::command]
async fn library_delete(core: Core_<'_>, slug: String) -> Res<()> {
    let core = core.inner().clone();
    if core.game.running_slug().as_deref() == Some(slug.as_str()) {
        return Err("Сначала закрой игру с этой сборкой.".into());
    }
    blocking(move || {
        let dir = library::instance_dir(&core.layout()?, &slug)?;
        library::delete(&dir)?;
        core.emit("vorda:library-changed", json!({"slug": slug}));
        Ok(())
    })
    .await
}

#[tauri::command]
async fn library_create(core: Core_<'_>, name: Option<String>, minecraft: String, loader: String, loader_version: Option<String>) -> Res<library::Instance> {
    let core = core.inner().clone();
    let layout = core.layout()?;
    let manifest = runtime::mojang::manifest(&layout.minecraft, None).await?;
    if !manifest.versions.iter().any(|v| v.id == minecraft) {
        return Err("Такой версии Minecraft нет.".into());
    }
    let kind = match loader.as_str() {
        "vanilla" | "" => None,
        other => Some(runtime::LoaderKind::parse(other).ok_or("Неизвестный загрузчик.")?),
    };
    let mut warning = None;
    let loader = match kind {
        None => None,
        Some(kind) => {
            let version = match loader_version.filter(|v| runtime::version::valid_version_id(v)) {
                Some(v) => {
                    match runtime::loaders::exists_in(&layout.root.join("cache"), kind, &minecraft, &v).await {
                        Ok(true) => {}
                        Ok(false) => return Err(format!("{} {v} не существует для Minecraft {minecraft}. Выбери версию из списка.", kind.title())),
                        Err(_) => warning = Some(format!("Не удалось проверить {} {v} — нет связи. Если версия не подходит к Minecraft {minecraft}, сборка не запустится.", kind.title())),
                    }
                    v
                }
                None => runtime::loaders::latest(kind, &minecraft).await?.ok_or_else(|| format!("{} пока не вышел для Minecraft {minecraft}.", kind.title()))?,
            };
            Some((kind, version))
        }
    };
    let (slug, dir) = library::create(&layout, name.as_deref().unwrap_or_default(), &minecraft, loader)?;
    if core.prefs.get().auto_russian {
        install::set_russian(&dir, &minecraft);
    }
    core.emit("vorda:library-changed", json!({"slug": slug}));
    let manifest = library::read_manifest(&dir)?;
    let mut instance = library::to_instance(&slug, &dir, &manifest, &core.effect_of());
    instance.warning = warning;
    Ok(instance)
}

/// VORDA Genesis: подписанный пакет проекта с сайта → сборка «Genesis» (Fabric 1.21.1; создаётся при первой установке).
/// Проект — данные; jar Runtime подкладывается при запуске (genesis::ensure_runtime).
#[tauri::command]
async fn genesis_install(core: Core_<'_>, id: String, revision: Option<u64>) -> Res<Value> {
    let _ = revision;
    if id.len() != 22 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
        return Err("Неверный проект Genesis.".into());
    }
    let reply = core.accounts.api("POST", &format!("genesis/projects/{id}/install"), Some(json!({}))).await?;
    if reply.status >= 400 {
        return Err(reply.data["error"].as_str().unwrap_or("Сайт VORDA не отдал проект.").to_string());
    }
    let text = reply.data["text"].as_str().ok_or("Сайт VORDA прислал проект без данных.")?;
    let pkg = genesis::verify(text, reply.data["sha256"].as_str().unwrap_or_default(), reply.data["signature"].as_str(), genesis::SITE_KEYS)?;
    let layout = core.layout()?;
    let mut found = None;
    if let Ok(entries) = std::fs::read_dir(layout.instances()) {
        for e in entries.flatten() {
            if library::read_manifest(&e.path()).is_ok_and(|m| genesis::is_genesis(&m)) {
                found = Some((e.file_name().to_string_lossy().to_string(), e.path()));
                break;
            }
        }
    }
    let (slug, dir) = match found {
        Some(x) => x,
        None => {
            let loader = runtime::loaders::latest(runtime::LoaderKind::Fabric, "1.21.1").await?.ok_or("Fabric для Minecraft 1.21.1 не найден.")?;
            let (slug, dir) = library::create(&layout, "Genesis", "1.21.1", Some((runtime::LoaderKind::Fabric, loader)))?;
            library::update_manifest(&dir, |m| {
                m.insert("genesis".into(), json!(true));
            })?;
            (slug, dir)
        }
    };
    genesis::install(&dir, &pkg)?;
    // Сразу докачать Runtime и Fabric API, чтобы «Играть» не ждал; не вышло — повторит запуск (game.rs) и объяснит.
    let (root, game_dir) = (layout.root.clone(), dir.clone());
    if let Err(e) = blocking(move || genesis::prepare_for_launch(&root, &game_dir, &Cancel::new())).await {
        eprintln!("[VORDA] Genesis: {e}");
    }
    core.emit("vorda:library-changed", json!({"slug": slug}));
    Ok(json!({"instance": slug, "name": format!("Genesis · {}", pkg.name), "revision": pkg.revision}))
}

#[tauri::command]
async fn minecraft_versions(core: Core_<'_>, snapshots: Option<bool>) -> Res<Vec<Value>> {
    let layout = core.layout()?;
    let manifest = runtime::mojang::manifest(&layout.minecraft, None).await?;
    let all = snapshots.unwrap_or(false);
    Ok(manifest
        .versions
        .into_iter()
        .filter(|v| v.kind == "release" || (all && matches!(v.kind.as_str(), "snapshot" | "old_beta" | "old_alpha")))
        .map(|v| json!({"id": v.id, "type": v.kind, "releasedAt": v.release_time}))
        .collect())
}

#[tauri::command]
async fn loader_versions(minecraft: String) -> Res<Value> {
    use runtime::LoaderKind::*;
    let (fabric, forge, neoforge, quilt) = tokio::join!(
        runtime::loaders::latest(Fabric, &minecraft),
        runtime::loaders::latest(Forge, &minecraft),
        runtime::loaders::latest(NeoForge, &minecraft),
        runtime::loaders::latest(Quilt, &minecraft)
    );
    Ok(json!({"fabric": fabric.ok().flatten(), "forge": forge.ok().flatten(), "neoforge": neoforge.ok().flatten(), "quilt": quilt.ok().flatten()}))
}

#[tauri::command]
async fn open_folder(core: Core_<'_>, slug: Option<String>, folder: String) -> Res<()> {
    let core = core.inner().clone();
    blocking(move || {
        let path = match slug {
            None => match folder.as_str() {
                "launcher-logs" => core.data.join("logs"),
                _ => core.layout()?.root,
            },
            Some(slug) => {
                let dir = library::instance_dir(&core.layout()?, &slug)?;
                match folder.as_str() {
                    "root" => dir,
                    "mods" | "saves" | "screenshots" | "logs" | "crash-reports" | "resourcepacks" | "shaderpacks" | "config" => dir.join(&folder),
                    _ => return Err("Неизвестная папка.".into()),
                }
            }
        };
        std::fs::create_dir_all(&path).map_err(|_| "Не удалось открыть папку.")?;
        system::open_folder(&path)
    })
    .await
}

#[tauri::command]
async fn worlds_list(core: Core_<'_>, slug: String) -> Res<Vec<library::World>> {
    let core = core.inner().clone();
    blocking(move || Ok(library::worlds(&library::instance_dir(&core.layout()?, &slug)?))).await
}

/// «Сервер 24/7» → «Перенести мир с ПК»: упаковать мир сборки в .zip (hosting_world.rs); дальше интерфейс
/// забирает части и шлёт их на сайт через vorda_api.
#[tauri::command]
async fn hosting_world_pack(core: Core_<'_>, slug: String, world: String, name: String) -> Res<hosting_world::Packed> {
    let core = core.inner().clone();
    blocking(move || hosting_world::pack(&library::instance_dir(&core.layout()?, &slug)?, &world, &name)).await
}

#[tauri::command]
async fn hosting_world_chunk(token: String, n: u64) -> Res<String> {
    blocking(move || hosting_world::chunk(&token, n)).await
}

#[tauri::command]
fn hosting_world_drop(token: String) {
    hosting_world::drop_packed(&token);
}

// ---------- Облачные миры VORDA+ и миры Витрины (cloud_world.rs, world_preview.rs) ----------
// Только в сборке с VORDA_CLOUD=1; без неё — «нет такой функции». Ход загрузки — событие `vorda:cloud`
// {slug, world, stage, doneBytes, totalBytes}. Автосохранение после игры запускает интерфейс по событию vorda:game.

fn cloud_on() -> Res<()> {
    if cloud_world::ENABLED {
        Ok(())
    } else {
        Err("unknown command".into())
    }
}

/// Миры сборки и их облачное состояние (без сети): включено ли облако для мира, от какой копии начинали, занят ли.
#[tauri::command]
async fn cloud_world_local(core: Core_<'_>, slug: String) -> Res<Vec<Value>> {
    cloud_on()?;
    let core = core.inner().clone();
    blocking(move || {
        let dir = library::instance_dir(&core.layout()?, &slug)?;
        let mut out = Vec::new();
        for e in std::fs::read_dir(dir.join("saves")).into_iter().flatten().filter_map(Result::ok) {
            let folder = e.file_name().to_string_lossy().into_owned();
            if folder.starts_with('.') || !e.path().join("level.dat").is_file() {
                continue;
            }
            let st = cloud_world::state_of(&dir, &folder);
            out.push(json!({"folder": folder, "enabled": st.base.is_some(), "base": st.base, "syncedAt": st.synced_at, "busy": cloud_world::world_busy(&e.path())}));
        }
        Ok(out)
    })
    .await
}

/// Сохранить мир в облако (повтор — докачка). resolve: "mine" — «Оставить эту» в конфликте; kind: "showcase" — копия для Витрины.
#[tauri::command]
async fn cloud_world_sync(core: Core_<'_>, slug: String, world: String, resolve: Option<String>, kind: Option<String>) -> Res<cloud_world::Outcome> {
    cloud_on()?;
    let core = core.inner().clone();
    let layout = core.layout()?;
    let dir = library::instance_dir(&layout, &slug)?;
    let manifest = library::read_manifest(&dir)?;
    let text = |k: &str| manifest.get(k).and_then(Value::as_str).map(str::to_owned);
    // catalog — сборка каталога VORDA: по ней «Скачать мир» с Витрины ставит ту же сборку у другого игрока.
    let pack = json!({"id": slug, "name": text("name"), "mc": text("minecraft"), "loader": text("loader"), "catalog": text("catalogId")});
    let device = cloud_world::device(&layout.root);
    let resolve = resolve.filter(|r| r == "mine");
    let kind = if kind.as_deref() == Some("showcase") { "showcase" } else { "cloud" };
    let (s2, w2, c2) = (slug.clone(), world.clone(), core.clone());
    let on = move |p: cloud_world::Progress| c2.emit("vorda:cloud", json!({"slug": s2, "world": w2, "stage": p.stage, "doneBytes": p.done_bytes, "totalBytes": p.total_bytes}));
    let req = cloud_world::SyncRequest { instance: &dir, folder: &world, key: format!("{slug}/{world}"), name: world.clone(), pack: Some(pack), device: &device, resolve: resolve.as_deref(), kind };
    cloud_world::sync(&cloud_world::Site(core.accounts.clone()), req, &on).await
}

/// Вернуть копию из облака: поверх мира (прежний — в Машину времени) или новым миром as_new.
#[tauri::command]
async fn cloud_world_restore(core: Core_<'_>, slug: String, world: String, version: String, as_new: Option<String>) -> Res<String> {
    cloud_on()?;
    let core = core.inner().clone();
    let dir = library::instance_dir(&core.layout()?, &slug)?;
    let (s2, w2, c2) = (slug.clone(), world.clone(), core.clone());
    let on = move |p: cloud_world::Progress| c2.emit("vorda:cloud", json!({"slug": s2, "world": w2, "stage": p.stage, "doneBytes": p.done_bytes, "totalBytes": p.total_bytes}));
    let name = cloud_world::restore(&cloud_world::Site(core.accounts.clone()), &dir, &world, &version, as_new.as_deref(), &on).await?;
    core.emit("vorda:library-changed", json!({"slug": slug}));
    Ok(name)
}

/// Мир с Витрины Музея → новый мир в сборке (сборку интерфейс ставит заранее по pack из карточки работы).
#[tauri::command]
async fn museum_world_install(core: Core_<'_>, slug: String, media_id: String, name: String) -> Res<String> {
    cloud_on()?;
    let core = core.inner().clone();
    let dir = library::instance_dir(&core.layout()?, &slug)?;
    let (s2, c2) = (slug.clone(), core.clone());
    let on = move |p: cloud_world::Progress| c2.emit("vorda:cloud", json!({"slug": s2, "world": "", "stage": p.stage, "doneBytes": p.done_bytes, "totalBytes": p.total_bytes}));
    let folder = cloud_world::fetch_showcase(&cloud_world::Site(core.accounts.clone()), &dir, &media_id, &name, &on).await?;
    core.emit("vorda:library-changed", json!({"slug": slug}));
    Ok(folder)
}

/// Превью мира для Витрины: VMUW (область вокруг спавна, LOD) в base64 — интерфейс рисует его и снимает OG-обложку.
#[tauri::command]
async fn museum_world_preview(core: Core_<'_>, slug: String, world: String, radius: Option<u32>) -> Res<String> {
    cloud_on()?;
    let core = core.inner().clone();
    blocking(move || {
        let dir = library::instance_dir(&core.layout()?, &slug)?;
        if !util::valid_file_name(&world) {
            return Err("Мир не найден.".into());
        }
        let bytes = world_preview::build(&dir.join("saves").join(&world), radius.unwrap_or(128))?;
        Ok(crate::library::base64(&bytes))
    })
    .await
}

/// 3D-превью мира с Витрины (VMUW, до 6 МБ) в base64: сайт отдаёт подписанную ссылку, а сеть у интерфейса закрыта CSP.
#[tauri::command]
async fn museum_world_view(core: Core_<'_>, media_id: String) -> Res<String> {
    cloud_on()?;
    if media_id.len() != 22 || !media_id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)) {
        return Err("Работа не найдена.".into());
    }
    let core = core.inner().clone();
    let r = core.accounts.api("GET", &format!("museum/media/{media_id}"), None).await?;
    let url = r.data["url"].as_str().unwrap_or_default();
    let prefix = format!("/api/museum/media/{media_id}/file?");
    if r.status != 200 || r.data["type"] != "world" || !url.starts_with(&prefix) || url.len() > 200 {
        return Err(r.data["error"].as_str().unwrap_or("Превью мира сейчас недоступно.").to_owned());
    }
    let bytes = crate::net::get_bytes(&format!("{}{url}", core.accounts.origin()), 6_000_000, None).await?;
    Ok(crate::library::base64(&bytes))
}

// ---------- 6. Установка ----------

fn source_key(source: &install::Source) -> String {
    match source {
        install::Source::Catalog { id } => format!("cat-{}", util::slugify(id)),
        install::Source::Curseforge { project_id, .. } => format!("cf-{project_id}"),
        install::Source::Modrinth { project_id, .. } => format!("mr-{}", util::slugify(project_id)),
        install::Source::File { path } => format!("file-{:x}", md5::compute(path.as_bytes())),
    }
}

#[tauri::command]
async fn install_pack(core: Core_<'_>, source: install::Source) -> Res<String> {
    let core = core.inner().clone();
    let layout = core.layout()?;
    let (title, catalog_id) = match &source {
        install::Source::Catalog { id } => {
            let entry = core.catalog.find(id).ok_or("Этой сборки нет в каталоге. Обнови каталог.")?;
            if let Some(slug) = installed_map(&core).get(id) {
                return Err(format!("Эта сборка уже в Библиотеке ({slug})."));
            }
            (entry.name().to_string(), Some(id.clone()))
        }
        install::Source::File { path } => {
            if !util::local_disk_path(Path::new(path)) {
                return Err("Сборку можно добавить только с диска этого компьютера.".into());
            }
            (Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), None)
        }
        _ => ("Сборка".to_string(), None),
    };
    let job_id = format!("inst-{}", source_key(&source));
    let cancel = core.jobs.start(&job_id, &title, catalog_id.clone())?;
    let returned = job_id.clone();
    let reporter = {
        let (core, jobs) = (core.clone(), core.jobs.clone());
        install::Reporter::new(
            install::Progress { job_id: job_id.clone(), title: title.clone(), catalog_id: catalog_id.clone(), stage: "info".into(), ..Default::default() },
            move |p| {
                jobs.update(p);
                core.emit("vorda:install-progress", p.clone());
            },
        )
    };
    let task_core = core.clone();
    tauri::async_runtime::spawn(async move {
        let core = task_core;
        let ctx = install::Context { layout: layout.clone(), accounts: core.accounts.clone(), catalog: core.catalog.clone(), auto_russian: core.prefs.get().auto_russian };
        let result = install::install(&ctx, source, &cancel, &reporter).await;
        let mut done = install::Done { job_id: job_id.clone(), catalog_id: catalog_id.clone(), ..Default::default() };
        match result {
            Ok(outcome) => {
                done.ok = true;
                done.slug = Some(outcome.slug.clone());
                done.blocked = outcome.blocked.clone();
                done.substituted = outcome.substituted;
                done.verify = outcome.verify.clone();
                core.emit("vorda:library-changed", json!({"slug": outcome.slug}));
                // Сразу докачиваем Minecraft, Java и загрузчик — «Играть» стартует мгновенно. Сбой тут не провал установки.
                reporter.set(|p| p.slug = Some(outcome.slug.clone()), true);
                let loader = runtime::parse_loader_spec(outcome.loader.as_deref()).ok().flatten().and_then(|(k, v)| v.map(|v| (k, v)));
                let r = reporter.clone();
                let runtime_reporter = runtime::Reporter::new(move |phase, d, t, b, bt| {
                    r.set(|p| {
                        p.stage = phase.id().into();
                        p.done = d;
                        p.total = t;
                        p.bytes_done = b;
                        p.bytes_total = bt;
                    }, false);
                });
                if let Err(e) = runtime::prepare(&layout, &outcome.dir, &outcome.minecraft, loader, false, &cancel, &runtime_reporter).await {
                    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(outcome.dir.join(".vorda").join("prepare.log")).ok();
                    if let Some(f) = file.as_mut() {
                        use std::io::Write;
                        let _ = writeln!(f, "{} {e}", util::iso_now());
                    }
                }
                reporter.stage("done", 1, 1);
                core.emit("vorda:library-changed", json!({"slug": outcome.slug}));
            }
            Err(error) => {
                done.canceled = cancel.is_canceled();
                if error.contains("[хост:") {
                    done.failure = net::last_failure_in(&reporter.snapshot().stage);
                }
                done.error = Some(if done.canceled { "Установка отменена.".into() } else { error });
            }
        }
        done.via_mirror = net::mirror_used();
        core.jobs.finish(&job_id);
        core.emit("vorda:install-done", done);
    });
    Ok(returned)
}

#[tauri::command]
fn install_cancel(core: Core_<'_>, job_id: String) -> bool {
    core.jobs.cancel(&job_id)
}

#[tauri::command]
fn installs_list(core: Core_<'_>) -> Vec<install::Progress> {
    core.jobs.list()
}

// ---------- 6а. Переезд из других лаунчеров (migrate/, docs/handoff/migrate.md) ----------

#[tauri::command]
async fn migrate_scan(core: Core_<'_>) -> Res<migrate::Scan> {
    let core = core.inner().clone();
    blocking(move || Ok(migrate::scan(&core.layout()?))).await
}

/// «Указать папку вручную»: формат определяется сам.
#[tauri::command]
async fn migrate_inspect(core: Core_<'_>, path: String) -> Res<Vec<migrate::Launcher>> {
    let core = core.inner().clone();
    blocking(move || migrate::inspect(&core.layout()?, &path)).await
}

#[tauri::command]
async fn migrate_pick_folder(core: Core_<'_>) -> Res<Option<String>> {
    #[cfg(windows)]
    let owner = core.window().and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize).unwrap_or(0);
    #[cfg(not(windows))]
    let owner = {
        let _ = &core;
        0
    };
    blocking(move || Ok(migrate::pick_folder(owner))).await
}

/// Перенос выбранных сборок. Прогресс — `migrate_status` (интерфейс опрашивает, пока идёт перенос).
#[tauri::command]
async fn migrate_start(core: Core_<'_>, request: migrate::Request) -> Res<String> {
    let core = core.inner().clone();
    let layout = core.layout()?;
    let (job, plans) = {
        let layout = layout.clone();
        blocking(move || {
            let free = migrate::free_space(&layout.root);
            let (plans, skipped) = migrate::plan(&layout, &request, free)?;
            let job = migrate::begin(&plans, skipped)?;
            Ok((job, plans))
        })
        .await?
    };
    let id = job.id.clone();
    tauri::async_runtime::spawn(async move {
        let worker = job.clone();
        let copied = tauri::async_runtime::spawn_blocking(move || migrate::execute(&worker, plans, migrate::workers())).await;
        core.emit("vorda:library-changed", json!({"slug": null}));
        if copied.is_err() {
            job.finish(Some("Перенос прервался. Скопированное сохранено — нажми «Продолжить».".into()));
            return;
        }
        // Сразу докачиваем Minecraft, загрузчик и Java — «Играть» стартует без ожидания. Сбой — не провал переноса.
        for done in job.results().into_iter().filter(|o| o.ok && !o.skipped) {
            if job.cancel.is_canceled() {
                break;
            }
            let Some(slug) = done.slug.clone() else { continue };
            job.set_stage("prepare", &done.name);
            if let Err(e) = prepare_migrated(&layout, &slug, job.clone()).await {
                job.warn(&slug, format!("Minecraft и загрузчик скачаются при первом запуске ({e})."));
            }
            job.set_prepare(None);
            core.emit("vorda:library-changed", json!({"slug": slug}));
        }
        job.finish(None);
    });
    Ok(id)
}

async fn prepare_migrated(layout: &Layout, slug: &str, job: Arc<migrate::Job>) -> Res<()> {
    let dir = library::instance_dir(layout, slug)?;
    let manifest = library::read_manifest(&dir)?;
    let minecraft = manifest.get("minecraft").and_then(Value::as_str).ok_or("В сборке не указана версия Minecraft.")?.to_string();
    let spec = manifest.get("loader").and_then(Value::as_str).map(str::to_owned);
    let loader = match runtime::parse_loader_spec(spec.as_deref())? {
        Some((kind, Some(v))) => Some((kind, v)),
        // Лаунчер не записал версию загрузчика — ставим рекомендуемую и запоминаем её в сборке
        Some((kind, None)) => {
            let v = runtime::loaders::latest(kind, &minecraft).await?.ok_or_else(|| format!("{} нет для Minecraft {minecraft}", kind.title()))?;
            library::update_manifest(&dir, |m| {
                m.insert("loader".into(), json!(format!("{}-{v}", kind.id())));
            })?;
            Some((kind, v))
        }
        None => None,
    };
    let progress = job.clone();
    let reporter = runtime::Reporter::new(move |_phase, _done, _total, bytes, bytes_total| progress.set_prepare(Some((bytes, bytes_total))));
    runtime::prepare(layout, &dir, &minecraft, loader, false, &job.cancel, &reporter).await.map(|_| ())
}

#[tauri::command]
fn migrate_status() -> Option<migrate::Status> {
    migrate::status()
}

#[tauri::command]
fn migrate_cancel() -> bool {
    migrate::cancel()
}

/// Удалить незаконченную копию переноса (папку VORDA; источник не трогается).
#[tauri::command]
async fn migrate_discard(core: Core_<'_>, slug: String) -> Res<()> {
    let core = core.inner().clone();
    blocking(move || migrate::discard(&core.layout()?, &slug)).await
}

// ---------- 7. Запуск ----------

/// Память из карточки каталога для сборки (по catalogId в её описании).
fn card_memory(core: &Core, dir: &Path) -> game::CardMemory {
    let id = library::read_manifest(dir).ok().and_then(|m| m.get("catalogId").and_then(Value::as_str).map(str::to_owned));
    id.and_then(|id| core.catalog.find(&id))
        .map(|e| {
            let (min, recommended) = e.memory_hint();
            game::CardMemory { min, recommended }
        })
        .unwrap_or_default()
}

fn game_deps(core: &Arc<Core>) -> Res<game::Deps> {
    let emitter = core.clone();
    let (on_launch, on_crash, on_exit) = (core.clone(), core.clone(), core.clone());
    Ok(game::Deps {
        layout: core.layout()?,
        profile: core.profile.clone(),
        prefs: core.prefs.get(),
        accounts: core.accounts.clone(),
        players: core.players.clone(),
        card_memory: game::CardMemory::default(),
        launch_id: String::new(),
        emit: Arc::new(move |e| emitter.emit("vorda:game", e.clone())),
        on_launch: Arc::new(move || {
            hotkey::arm(true);
            on_launch.sleep.set_game(true);
            on_launch.sleep.sleep_now(sleep::Reason::Game);
        }),
        on_crash: Arc::new(move || {
            hotkey::arm(false);
            on_crash.sleep.set_game(false);
            if let Some(w) = on_crash.window() {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }),
        on_exit: Arc::new(move || {
            hotkey::arm(false);
            on_exit.sleep.set_game(false);
            if let Some(w) = on_exit.window() {
                let _ = w.set_always_on_top(false);
            }
        }),
    })
}

#[tauri::command]
async fn game_launch(core: Core_<'_>, slug: String, options: Option<game::LaunchOptions>) -> Res<()> {
    let core = core.inner().clone();
    let mut deps = game_deps(&core)?;
    if let Ok(dir) = library::instance_dir(&deps.layout, &slug) {
        deps.card_memory = card_memory(&core, &dir);
    }
    let _ = core.prefs.patch(&json!({"lastPlayed": slug}));
    let game = core.game.clone();
    // Ошибки приходят событием `failed`; сам вызов не ждёт подготовки.
    tauri::async_runtime::spawn(async move {
        let _ = game.launch(deps, slug, options.unwrap_or_default()).await;
    });
    Ok(())
}

// 30.11 (владелец: «кликаю «В игре» — лаунчер зависает, пока не выключу Minecraft»): команды, что берут слот игры,
// — не в главном потоке окна. Поток журнала игры держит этот слот на каждой строке; синхронная команда ждала его
// в UI-потоке, и всё окно стояло. Теперь ждёт фоновый поток, окно живое.
#[tauri::command]
async fn game_cancel(core: Core_<'_>) -> Res<bool> {
    let core = core.inner().clone();
    blocking(move || Ok(core.game.cancel())).await
}

#[tauri::command]
async fn game_stop(core: Core_<'_>) -> Res<bool> {
    let core = core.inner().clone();
    blocking(move || core.game.stop()).await
}

/// 03.12 (пати, B4): гость с уже идущей сборкой друга — вход без перезапуска (гостевой тикет + мод VORDA Link 1.0.4+).
/// false — нельзя так (другая сборка, старый мод, игрок в мире, нет ответа): интерфейс закрывает игру и запускает с входом.
#[tauri::command]
async fn game_join_running(core: Core_<'_>, slug: String, server: String, link_host: Option<String>) -> Res<bool> {
    let core = core.inner().clone();
    let root = core.layout()?.root;
    core.game.join_running(&core.accounts, &root, &slug, &server, link_host.as_deref()).await
}

// ---------- «Мир компании» (04.12, link/world) ----------

fn company_account(core: &Core) {
    if let Some(user) = core.accounts.cached_user() {
        link::world::set_account(Arc::new(core.accounts.clone()), &user.id, &user.nickname);
    }
}

/// Миры компании игрока: кто хостит, есть ли копия у VORDA и до когда.
#[tauri::command]
async fn company_list(core: Core_<'_>) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || {
        company_account(&core);
        link::world::list()
    })
    .await
}

/// Что происходит сейчас: хост/участник, кто в мире, кто лучший, «Хост меняется…».
#[tauri::command]
async fn company_state() -> Res<Value> {
    Ok(link::world::state())
}

/// «Сделать миром компании» — мир уже открыт друзьям через VORDA Link.
#[tauri::command]
async fn company_create() -> Res<Value> {
    blocking(link::world::create).await
}

/// Хост выходит из лаунчера: кому передать (ник) или лучшему (None).
#[tauri::command]
async fn company_leave(to: Option<String>) -> Res<()> {
    blocking(move || link::world::leave(to)).await
}

/// «Продолжить»: забрать мир (или войти к тому, кто уже хостит).
#[tauri::command]
async fn company_continue(core: Core_<'_>, id: String) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || {
        company_account(&core);
        let layout = core.layout()?;
        link::world::continue_world(&id, |slug| library::instance_dir(&layout, slug).ok())
    })
    .await
}

#[tauri::command]
async fn game_state(core: Core_<'_>) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || Ok(core.game.state())).await
}

#[tauri::command]
async fn memory_plan(core: Core_<'_>, slug: String) -> Res<game::MemoryPlan> {
    let core = core.inner().clone();
    blocking(move || {
        let dir = library::instance_dir(&core.layout()?, &slug)?;
        Ok(game::memory_plan(&core.prefs.get(), &library::read_settings(&dir), library::count_mods(&dir), system::memory_mb().0, card_memory(&core, &dir)))
    })
    .await
}

#[tauri::command]
fn memory_preview(core: Core_<'_>, mod_count: usize, catalog_id: Option<String>) -> game::MemoryPlan {
    let card = catalog_id
        .and_then(|id| core.catalog.find(&id))
        .map(|e| {
            let (min, recommended) = e.memory_hint();
            game::CardMemory { min, recommended }
        })
        .unwrap_or_default();
    game::memory_plan(&core.prefs.get(), &library::PackSettings::default(), mod_count, system::memory_mb().0, card)
}

/// Проверить обновление сейчас (экран «Обновления»). Фоновая проверка — раз в 6 ч (setup), см. updater.rs.
#[tauri::command]
async fn app_check_update(core: Core_<'_>) -> Res<updater::Status> {
    let cache = core.layout()?.root.join("cache");
    Ok(updater::check(&cache, true).await)
}

/// Итог прошлого автообновления (один раз): {ok, version, error, current} или null.
#[tauri::command]
fn app_update_result() -> Option<serde_json::Value> {
    updater::take_result()
}

/// «Перезапустить»: запустить скачанный установщик (он дождётся выхода лаунчера и откроет новую версию) и выйти.
#[tauri::command]
fn app_update_restart(app: tauri::AppHandle) -> Res<()> {
    if !updater::start_installer(true) {
        return Err("Обновление ещё не скачано — попробуй позже.".into());
    }
    app.exit(0);
    Ok(())
}

#[tauri::command]
async fn loader_version_list(core: Core_<'_>, minecraft: String, loader: String) -> Res<runtime::loaders::VersionList> {
    let kind = runtime::LoaderKind::parse(&loader).ok_or("Неизвестный загрузчик.")?;
    let cache = core.layout()?.root.join("cache");
    runtime::loaders::version_list(&cache, kind, &minecraft).await
}

/// Сменить загрузчик или его версию у своей сборки. Сборка из каталога — только с явным «отвязать».
#[tauri::command]
async fn library_set_loader(core: Core_<'_>, slug: String, loader: Option<String>, loader_version: Option<String>, unlink: Option<bool>) -> Res<Value> {
    let core = core.inner().clone();
    if core.game.running_slug().as_deref() == Some(slug.as_str()) {
        return Err("Сначала закрой игру с этой сборкой.".into());
    }
    let layout = core.layout()?;
    let dir = library::instance_dir(&layout, &slug)?;
    let manifest = library::read_manifest(&dir)?;
    let minecraft = manifest.get("minecraft").and_then(Value::as_str).ok_or("В сборке не указана версия Minecraft.")?.to_string();
    let fail = |message: String| json!({"ok": false, "message": message, "instance": null, "issues": []});
    let from_catalog = manifest.get("catalogId").and_then(Value::as_str).is_some()
        || matches!(manifest.get("source").and_then(Value::as_str), Some("vorda-pack" | "curseforge" | "modrinth"));
    // Без loader — тот же загрузчик, другая версия.
    let loader = loader.unwrap_or_else(|| {
        manifest.get("loader").and_then(Value::as_str).and_then(|s| s.split('-').next()).unwrap_or("vanilla").to_string()
    });
    let unlink = unlink.unwrap_or(false);
    if from_catalog && !unlink {
        return Ok(fail("Это сборка из каталога: версия загрузчика взята из её манифеста и проверена вместе с модами. Чтобы сменить её, отвяжи сборку от каталога.".into()));
    }
    let spec = match loader.as_str() {
        "vanilla" | "" => None,
        other => {
            let kind = runtime::LoaderKind::parse(other).ok_or("Неизвестный загрузчик.")?;
            let cache = layout.root.join("cache");
            let version = match loader_version.filter(|v| runtime::version::valid_version_id(v)) {
                Some(v) => {
                    let short = v.strip_prefix(&format!("{minecraft}-")).unwrap_or(&v).to_string();
                    match runtime::loaders::exists_in(&cache, kind, &minecraft, &short).await {
                        Ok(true) => short,
                        Ok(false) => return Ok(fail(format!("{} {short} не существует для Minecraft {minecraft}.", kind.title()))),
                        Err(_) => return Ok(fail("Не удалось проверить версию загрузчика — нет связи и нет сохранённого списка. Повтори с интернетом.".into())),
                    }
                }
                None => {
                    let list = runtime::loaders::version_list(&cache, kind, &minecraft).await?;
                    list.versions.iter().find(|v| v.recommended).or(list.versions.first()).map(|v| v.id.clone())
                        .ok_or_else(|| format!("{} пока не вышел для Minecraft {minecraft}.", kind.title()))?
                }
            };
            Some(format!("{}-{version}", kind.id()))
        }
    };
    let java = library::effective_java(&dir, &core.prefs.get(), &minecraft).0;
    let result = blocking({
        let dir = dir.clone();
        move || {
            let before = library::read_manifest(&dir)?;
            library::update_manifest(&dir, |m| {
                m.insert("loader".into(), json!(spec));
                if unlink {
                    if let Some(id) = m.remove("catalogId") {
                        m.insert("unlinkedFrom".into(), id);
                    }
                    m.remove("releaseId");
                    m.insert("source".into(), json!("custom"));
                }
            })?;
            let verify = library::verify_pack(&dir, java)?;
            if verify["verdict"] == "fatal" {
                // Не применяем: возвращаем прежнее описание целиком.
                library::write_manifest(&dir, &before)?;
                let _ = library::verify_pack(&dir, java);
                return Ok((false, verify["issues"].clone()));
            }
            runtime::forget(&dir);
            Ok((true, verify["issues"].clone()))
        }
    })
    .await?;
    let instance = library::to_instance(&slug, &dir, &library::read_manifest(&dir)?, &core.effect_of());
    core.emit("vorda:library-changed", json!({"slug": slug}));
    Ok(match result {
        (true, issues) => json!({"ok": true, "message": "Загрузчик сменён. Minecraft и загрузчик скачаются при следующем запуске.", "instance": instance, "issues": issues}),
        (false, issues) => json!({"ok": false, "message": "Не сменил: с этой версией загрузчика сборка не запустится.", "instance": instance, "issues": issues}),
    })
}

#[tauri::command]
async fn opengl_check(minecraft: Option<String>) -> Res<Value> {
    let info = blocking(|| Ok(gl_check::info())).await?;
    let verdict = info.verdict(minecraft.as_deref().unwrap_or("1.21.1"));
    Ok(json!({"info": info, "ok": verdict.is_ok(), "error": verdict.err()}))
}

// ---------- 8. Автонастройка ----------

#[tauri::command]
fn tuning_profiles() -> Vec<tuning::TuningProfile> {
    load_tuning_profiles()
}

#[tauri::command]
async fn tuning_apply(core: Core_<'_>, slug: String, profile: String) -> Res<tuning::TuningResult> {
    let core = core.inner().clone();
    blocking(move || {
        let dir = library::instance_dir(&core.layout()?, &slug)?;
        let mc = library::read_manifest(&dir)?.get("minecraft").and_then(Value::as_str).unwrap_or("1.20.1").to_string();
        let p = load_tuning_profiles().into_iter().find(|p| p.id == profile).ok_or("Нет такого профиля.")?;
        tuning::apply(&dir, &mc, &p)
    })
    .await
}

#[tauri::command]
async fn tuning_restore(core: Core_<'_>, slug: String) -> Res<tuning::TuningResult> {
    let core = core.inner().clone();
    blocking(move || tuning::restore(&library::instance_dir(&core.layout()?, &slug)?)).await
}

// ---------- 9. Обслуживание ----------

#[allow(clippy::too_many_arguments)]
fn job_event(core: &Core, job_id: &str, kind: &str, slug: &str, done: u64, total: u64, finished: bool, error: Option<String>, result: Option<Value>) {
    core.emit(
        "vorda:job",
        json!({"jobId": job_id, "kind": kind, "slug": slug, "done": done, "total": total, "finished": finished, "error": error, "result": result}),
    );
}

#[tauri::command]
async fn pack_verify(core: Core_<'_>, slug: String) -> Res<install::VerifyReport> {
    let core = core.inner().clone();
    blocking(move || {
        let layout = core.layout()?;
        let dir = library::instance_dir(&layout, &slug)?;
        let mut report = install::verify(&dir, &Cancel::new())?;
        let manifest = library::read_manifest(&dir)?;
        let mc = manifest.get("minecraft").and_then(Value::as_str).unwrap_or_default();
        let loader = runtime::parse_loader_spec(manifest.get("loader").and_then(Value::as_str)).ok().flatten().and_then(|(k, v)| v.map(|v| (k, v)));
        report.runtime_ok = runtime::is_prepared(&layout, &dir, mc, loader.as_ref());
        Ok(report)
    })
    .await
}

fn start_repair(core: Arc<Core>, slug: String) -> Res<String> {
    if core.game.running_slug().as_deref() == Some(slug.as_str()) {
        return Err("Сначала закрой игру с этой сборкой.".into());
    }
    let layout = core.layout()?;
    let dir = library::instance_dir(&layout, &slug)?;
    let job_id = format!("repair-{slug}");
    let cancel = core.jobs.start(&job_id, "Починка", None)?;
    let returned = job_id.clone();
    tauri::async_runtime::spawn(async move {
        let progress_core = core.clone();
        let (j, s) = (job_id.clone(), slug.clone());
        let result = async {
            let fixed = install::repair_files(&dir, &cancel, Arc::new(move |d, t| job_event(&progress_core, &j, "repair", &s, d as u64, t as u64, false, None, None))).await?;
            let manifest = library::read_manifest(&dir)?;
            let mc = manifest.get("minecraft").and_then(Value::as_str).ok_or("В сборке не указана версия Minecraft.")?.to_string();
            let loader = runtime::parse_loader_spec(manifest.get("loader").and_then(Value::as_str))?.and_then(|(k, v)| v.map(|v| (k, v)));
            runtime::forget(&dir);
            runtime::prepare(&layout, &dir, &mc, loader, true, &cancel, &runtime::Reporter::silent()).await?;
            Ok::<usize, String>(fixed)
        }
        .await;
        core.jobs.finish(&job_id);
        match result {
            Ok(fixed) => job_event(&core, &job_id, "repair", &slug, 1, 1, true, None, Some(json!({"fixed": fixed}))),
            Err(e) => {
                let e = if let Some(f) = net::last_failure().filter(|_| e.contains("[хост:")) { format!("{e} ({}, {})", f.host, f.url) } else { e };
                job_event(&core, &job_id, "repair", &slug, 0, 0, true, Some(e), None)
            }
        }
        core.emit("vorda:library-changed", json!({"slug": slug}));
    });
    Ok(returned)
}

#[tauri::command]
fn pack_repair(core: Core_<'_>, slug: String) -> Res<String> {
    start_repair(core.inner().clone(), slug)
}

#[tauri::command]
async fn pack_duplicate(core: Core_<'_>, slug: String, name: Option<String>) -> Res<library::Instance> {
    let core = core.inner().clone();
    blocking(move || {
        let layout = core.layout()?;
        let new = maintenance::duplicate(&layout, &slug, name.as_deref(), &Cancel::new())?;
        let dir = library::instance_dir(&layout, &new)?;
        core.emit("vorda:library-changed", json!({"slug": new}));
        Ok(library::to_instance(&new, &dir, &library::read_manifest(&dir)?, &core.effect_of()))
    })
    .await
}

#[tauri::command]
async fn snapshots_list(core: Core_<'_>, slug: String) -> Res<Vec<maintenance::Snapshot>> {
    let core = core.inner().clone();
    blocking(move || Ok(maintenance::list(&library::instance_dir(&core.layout()?, &slug)?))).await
}

fn snapshot_job(core: Arc<Core>, slug: String, kind: &'static str, work: impl FnOnce(&Path) -> Res<maintenance::Snapshot> + Send + 'static) -> Res<String> {
    if core.game.running_slug().as_deref() == Some(slug.as_str()) && kind == "restore" {
        return Err("Сначала закрой игру с этой сборкой.".into());
    }
    let dir = library::instance_dir(&core.layout()?, &slug)?;
    let job_id = format!("{kind}-{}", util::time_ms());
    let id = job_id.clone();
    tauri::async_runtime::spawn(async move {
        job_event(&core, &id, kind, &slug, 0, 1, false, None, None);
        let result = blocking(move || work(&dir)).await;
        match result {
            Ok(s) => job_event(&core, &id, kind, &slug, 1, 1, true, None, serde_json::to_value(s).ok()),
            Err(e) => job_event(&core, &id, kind, &slug, 0, 1, true, Some(e), None),
        }
        if kind == "restore" {
            core.emit("vorda:library-changed", json!({"slug": slug}));
        }
    });
    Ok(job_id)
}

#[tauri::command]
fn snapshot_create(core: Core_<'_>, slug: String, kind: String, world: Option<String>, label: Option<String>) -> Res<String> {
    snapshot_job(core.inner().clone(), slug, "snapshot", move |dir| maintenance::create(dir, &kind, world.as_deref(), label.as_deref(), false, &Cancel::new()))
}

#[tauri::command]
fn snapshot_restore(core: Core_<'_>, slug: String, id: String) -> Res<String> {
    snapshot_job(core.inner().clone(), slug, "restore", move |dir| maintenance::restore(dir, &id, &Cancel::new()))
}

#[tauri::command]
async fn snapshot_delete(core: Core_<'_>, slug: String, id: String) -> Res<()> {
    let core = core.inner().clone();
    blocking(move || maintenance::delete(&library::instance_dir(&core.layout()?, &slug)?, &id)).await
}

#[tauri::command]
async fn content_list(core: Core_<'_>, slug: String, kind: content::ContentKind) -> Res<Vec<content::ContentItem>> {
    let core = core.inner().clone();
    blocking(move || content::list(&library::instance_dir(&core.layout()?, &slug)?, kind)).await
}

#[tauri::command]
async fn content_toggle(core: Core_<'_>, slug: String, kind: content::ContentKind, file: String, enabled: bool, force: Option<bool>) -> Res<content::ToggleResult> {
    let core = core.inner().clone();
    blocking(move || content::toggle(&library::instance_dir(&core.layout()?, &slug)?, kind, &file, enabled, force.unwrap_or(false))).await
}

#[tauri::command]
async fn content_check(core: Core_<'_>, slug: String) -> Res<content::ContentReport> {
    let core = core.inner().clone();
    blocking(move || content::check(&library::instance_dir(&core.layout()?, &slug)?)).await
}

#[tauri::command]
async fn content_remove(core: Core_<'_>, slug: String, kind: content::ContentKind, file: String) -> Res<()> {
    let core = core.inner().clone();
    blocking(move || content::remove(&library::instance_dir(&core.layout()?, &slug)?, kind, &file)).await
}

#[tauri::command]
async fn content_add_files(core: Core_<'_>, slug: String, kind: content::ContentKind, paths: Vec<String>) -> Res<Vec<content::ContentItem>> {
    let core = core.inner().clone();
    if paths.len() > 200 {
        return Err("За раз можно добавить до 200 файлов.".into());
    }
    blocking(move || {
        // Только локальный диск: UNC (\\host\share) — отказ (аудит безопасности п. 11).
        let paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).filter(|p| p.is_absolute() && util::local_disk_path(p)).collect();
        let dir = library::instance_dir(&core.layout()?, &slug)?;
        let added = content::add_files(&dir, kind, &paths)?;
        if kind == content::ContentKind::Mods {
            // Мод под чужой загрузчик в сборку не кладём (иначе краш при запуске).
            return modinstall::reject_foreign(&dir, added);
        }
        Ok(added)
    })
    .await
}

fn job_progress(core: Arc<Core>, kind: &'static str, slug: String, job_id: String) -> packtools::Progress {
    Arc::new(move |done, total, step| {
        core.emit("vorda:job", json!({"jobId": job_id, "kind": kind, "slug": slug, "done": done, "total": total, "step": step, "finished": done >= total, "error": null}));
    })
}

#[tauri::command]
async fn pack_optimize(core: Core_<'_>, slug: String, level: String, disable_heavy: Option<bool>) -> Res<packtools::OptimizeReport> {
    let core = core.inner().clone();
    if core.game.running_slug().as_deref() == Some(slug.as_str()) {
        return Err("Сначала закрой игру с этой сборкой.".into());
    }
    let progress = job_progress(core.clone(), "optimize", slug.clone(), format!("optimize-{slug}"));
    let report = packtools::optimize(&core.layout()?, &slug, &level, disable_heavy.unwrap_or(false), &core.accounts, progress).await?;
    core.emit("vorda:library-changed", json!({"slug": slug}));
    Ok(report)
}

#[tauri::command]
async fn pack_optimize_undo(core: Core_<'_>, slug: String) -> Res<String> {
    let core = core.inner().clone();
    let dir = library::instance_dir(&core.layout()?, &slug)?;
    let id = blocking(move || packtools::undo(&dir, "optimize", &Cancel::new())).await?;
    core.emit("vorda:library-changed", json!({"slug": slug}));
    Ok(id)
}

#[tauri::command]
async fn pack_fix_plan_apply(core: Core_<'_>, slug: String, plan: packtools::Plan) -> Res<packtools::FixReport> {
    let core = core.inner().clone();
    if core.game.running_slug().as_deref() == Some(slug.as_str()) {
        return Err("Сначала закрой игру с этой сборкой.".into());
    }
    let progress = job_progress(core.clone(), "fix", slug.clone(), format!("fix-{slug}"));
    let report = packtools::apply_plan(&core.layout()?, &slug, plan, &core.accounts, progress).await?;
    core.emit("vorda:library-changed", json!({"slug": slug}));
    Ok(report)
}

/// L11: сухой прогон плана VORDA AI до показа игроку — какие шаги выполнимы, какие исправлены, какие выброшены и почему.
#[tauri::command]
async fn pack_fix_plan_check(core: Core_<'_>, slug: String, plan: packtools::Plan) -> Res<fixcheck::PlanCheck> {
    let core = core.inner().clone();
    let dir = library::instance_dir(&core.layout()?, &slug)?;
    blocking(move || Ok(fixcheck::check_plan(&dir, &plan))).await
}

#[tauri::command]
async fn pack_fix_undo(core: Core_<'_>, slug: String) -> Res<String> {
    let core = core.inner().clone();
    let dir = library::instance_dir(&core.layout()?, &slug)?;
    let id = blocking(move || packtools::undo(&dir, "fix", &Cancel::new())).await?;
    core.emit("vorda:library-changed", json!({"slug": slug}));
    Ok(id)
}

#[tauri::command]
async fn content_verify(core: Core_<'_>, slug: String) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || {
        let dir = library::instance_dir(&core.layout()?, &slug)?;
        let mc = library::read_manifest(&dir)?.get("minecraft").and_then(Value::as_str).unwrap_or_default().to_string();
        let (java, _) = library::effective_java(&dir, &core.prefs.get(), &mc);
        let result = library::verify_pack(&dir, java)?;
        core.emit("vorda:library-changed", json!({"slug": slug}));
        Ok(result)
    })
    .await
}

#[tauri::command]
async fn content_install(core: Core_<'_>, slug: String, source: modinstall::ModSource) -> Res<modinstall::ModInstallResult> {
    let core = core.inner().clone();
    if core.game.running_slug().as_deref() == Some(slug.as_str()) {
        return Err("Сначала закрой игру с этой сборкой.".into());
    }
    let dir = library::instance_dir(&core.layout()?, &slug)?;
    let result = modinstall::install(&dir, source, &core.accounts, &Cancel::new()).await?;
    if !result.added.is_empty() {
        core.emit("vorda:library-changed", json!({"slug": slug}));
    }
    Ok(result)
}

// ---------- 10. Краш-доктор ----------

#[tauri::command]
async fn crash_last(core: Core_<'_>, slug: Option<String>) -> Res<Option<Value>> {
    let core = core.inner().clone();
    blocking(move || Ok(core.game.last_crash(slug.as_deref()))).await
}

/// Окно лаунчера: полный экран вкл/выкл (F11 и кнопка в интерфейсе).
#[tauri::command]
fn set_fullscreen(window: WebviewWindow, on: Option<bool>) -> Res<bool> {
    let next = on.unwrap_or(!window.is_fullscreen().unwrap_or(false));
    window.set_fullscreen(next).map_err(|_| "Не удалось переключить полный экран.")?;
    Ok(next)
}

/// «Отправить команде» в карточке вылета: тело `support/crash-report` (crash_send.rs); шлёт интерфейс по кнопке игрока.
#[tauri::command]
async fn crash_report_payload(core: Core_<'_>, slug: String) -> Res<Option<Value>> {
    let core = core.inner().clone();
    blocking(move || {
        let dir = library::instance_dir(&core.layout()?, &slug)?;
        Ok(crash_send::payload(&dir, &slug, env!("CARGO_PKG_VERSION")))
    })
    .await
}

#[tauri::command]
async fn crash_analyze(core: Core_<'_>, slug: String) -> Res<Option<Value>> {
    let core = core.inner().clone();
    blocking(move || game::analyze_slug(&core.layout()?, &slug, &core.prefs.get())).await
}

#[tauri::command]
async fn crash_fix(core: Core_<'_>, slug: String, action: crash::FixAction) -> Res<maintenance::FixResult> {
    let core = core.inner().clone();
    let layout = core.layout()?;
    match &action {
        crash::FixAction::Repair => {
            let job = start_repair(core.clone(), slug)?;
            Ok(maintenance::FixResult { ok: true, message: "Проверяю и чиню файлы сборки.".into(), undo_id: None, job_id: Some(job) })
        }
        crash::FixAction::ReinstallJava => {
            let dir = library::instance_dir(&layout, &slug)?;
            let component = util::read_json::<Value>(&runtime::marker_path(&dir), 16 * 1024)?
                .and_then(|m| m["javaComponent"].as_str().map(str::to_owned))
                .ok_or("Java для этой сборки ещё не ставилась — она скачается при запуске.")?;
            if core.game.active() {
                return Err("Сначала закрой игру.".into());
            }
            runtime::java::remove(&layout.root, &component)?;
            runtime::forget(&dir);
            Ok(maintenance::FixResult { ok: true, message: "Java удалена и скачается заново при запуске.".into(), undo_id: None, job_id: None })
        }
        other => maintenance::fix(&layout, &slug, other).await,
    }
}

#[tauri::command]
fn crash_undo(undo_id: String) -> Res<()> {
    maintenance::undo(&undo_id)
}

#[tauri::command]
async fn logs_read(core: Core_<'_>, slug: String, file: String) -> Res<String> {
    let core = core.inner().clone();
    blocking(move || {
        let dir = library::instance_dir(&core.layout()?, &slug)?;
        let path = match file.as_str() {
            "latest" => dir.join("logs").join("latest.log"),
            "launch" => dir.join("logs").join("vorda-launch.log"),
            "crash" => {
                let reports = std::fs::read_dir(dir.join("crash-reports")).map_err(|_| "Отчётов о крашах нет.")?;
                reports
                    .filter_map(Result::ok)
                    .filter(|e| e.file_name().to_string_lossy().ends_with(".txt"))
                    .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
                    .map(|e| e.path())
                    .ok_or("Отчётов о крашах нет.")?
            }
            _ => return Err("Неизвестный журнал.".into()),
        };
        let text = util::read_tail(&path, 200 * 1024).ok_or("Журнал пока пуст.")?;
        // Журнал уходит в обращение и в VORDA AI: токены, сессия 1.7.x, JWT, имя пользователя Windows и IP скрыты
        // (аудит безопасности 19.11, L-M6; правила и тесты — redact.rs).
        Ok(redact::redact_log(&text))
    })
    .await
}

// ---------- 11. Аккаунт VORDA ----------

#[tauri::command]
async fn account_get(core: Core_<'_>, verify: bool) -> Res<Option<account::User>> {
    core.accounts.user(verify).await
}

#[tauri::command]
async fn account_login(core: Core_<'_>, login: String, password: String) -> Res<Value> {
    let reply = core.accounts.login(&login, &password).await;
    if reply.as_ref().is_ok_and(|v| v["code"] == "network") {
        usage::fail("signin", "offline");
    }
    reply
}

#[tauri::command]
async fn account_register(core: Core_<'_>, login: String, email: String, password: String, consent: bool) -> Res<Value> {
    let reply = core.accounts.register(&login, &email, &password, consent).await;
    if reply.as_ref().is_ok_and(|v| v["code"] == "network") {
        usage::fail("signin", "offline");
    }
    reply
}

#[tauri::command]
async fn account_register_confirm(core: Core_<'_>, pending_id: String, code: String) -> Res<Value> {
    core.accounts.confirm(&pending_id, &code).await
}

#[tauri::command]
async fn account_register_resend(core: Core_<'_>, pending_id: String) -> Res<Value> {
    core.accounts.resend(&pending_id).await
}

#[tauri::command]
fn account_pending(core: Core_<'_>) -> Option<account::Pending> {
    core.accounts.pending()
}

#[tauri::command]
async fn account_device_start(core: Core_<'_>) -> Res<Value> {
    core.accounts.device_start().await
}

#[tauri::command]
fn account_device_cancel(core: Core_<'_>) {
    core.accounts.device_cancel();
}

#[tauri::command]
async fn account_logout(core: Core_<'_>) -> Res<()> {
    core.accounts.logout().await
}

#[tauri::command]
async fn vorda_api(core: Core_<'_>, method: String, route: String, body: Option<Value>) -> Res<account::ApiReply> {
    let mut body = body;
    if !core.prefs.get().share_activity && route.split('?').next() == Some("presence") {
        if let Some(b) = body.as_mut() {
            strip_activity(b);
        }
    }
    let reply = core.accounts.api(&method, &route, body).await?;
    // Баланс вордов изменился (покупка, оплата прошла, сервер) — интерфейсу событие с новым балансом.
    if balance_changed(&method, &route, &reply) {
        let core = core.inner().clone();
        tauri::async_runtime::spawn(async move { refresh_wallet(&core).await });
    }
    Ok(reply)
}

/// Запрос, после которого баланс мог измениться: удачная покупка, пополнение, VORDA+, действие с сервером,
/// и опрос платежа, который вернул «оплачено».
fn balance_changed(method: &str, route: &str, reply: &account::ApiReply) -> bool {
    if !(200..300).contains(&reply.status) {
        return false;
    }
    let path = route.split('?').next().unwrap_or_default();
    let parts: Vec<&str> = path.split('/').collect();
    match (method, parts.as_slice()) {
        ("GET", ["payments", _]) => matches!(reply.data["status"].as_str(), Some("paid" | "succeeded" | "success" | "completed")),
        ("POST" | "PUT" | "DELETE", ["cosmetics", "buy"] | ["atelier", _, "buy"] | ["payments", ..] | ["hosting", ..] | ["streak", "wood"] | ["quests", "claim"] | ["referrals"]) => true,
        _ => false,
    }
}

/// «Друзья видят, во что я играю» выключено: в присутствии остаются только статус и время,
/// без названия сборки, мира, сервера и прочих подробностей.
pub fn strip_activity(body: &mut Value) {
    if let Some(map) = body.as_object_mut() {
        // linkGuests («друзья и без лицензии» / «только с лицензией») — не подробность игры, а условие входа гостя.
        map.retain(|k, _| matches!(k.as_str(), "status" | "online" | "away" | "state" | "at" | "since" | "linkGuests"));
        map.insert("hidden".into(), json!(true));
    }
}

// ---------- 12. Игровые аккаунты ----------

#[tauri::command]
fn game_accounts(core: Core_<'_>) -> game_accounts::View {
    core.players.view()
}

#[tauri::command]
fn game_account_add_offline(core: Core_<'_>, name: String) -> Res<game_accounts::View> {
    core.players.add_offline(&name)
}

#[tauri::command]
async fn game_account_microsoft_start(app: AppHandle, core: Core_<'_>, mode: Option<String>) -> Res<game_accounts::View> {
    // Без своего client id ядро открывает окно входа login.live.com (L20), для него нужен AppHandle;
    // `mode: "code"` — вход кодом устройства (microsoft.com/link) тем же клиентом, когда окно не справилось.
    core.players.microsoft_start(&app, mode.as_deref() == Some("code")).await
}

#[tauri::command]
async fn game_account_elyby_login(core: Core_<'_>, login: String, password: String, totp: Option<String>) -> Res<Value> {
    Ok(core.players.elyby_login(&login, &password, totp.as_deref()).await)
}

#[tauri::command]
fn game_account_microsoft_cancel(core: Core_<'_>) -> game_accounts::View {
    core.players.microsoft_cancel()
}

#[tauri::command]
fn game_account_select(core: Core_<'_>, id: String) -> Res<game_accounts::View> {
    core.players.select(&id)
}

#[tauri::command]
fn game_account_remove(core: Core_<'_>, id: String) -> Res<game_accounts::View> {
    core.players.remove(&id)
}

// ---------- 13. VORDA Link, Nexus, ссылки ----------

#[tauri::command]
async fn link_state(core: Core_<'_>) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || Ok(core.game.link_state())).await
}

#[tauri::command]
async fn link_open_world(core: Core_<'_>, confirm: bool) -> Res<Value> {
    let core = core.inner().clone();
    let reply = blocking({
        let game = core.game.clone();
        move || game.link_open(confirm)
    })
    .await?;
    core.emit("vorda:link", core.game.link_state());
    Ok(reply)
}

#[tauri::command]
async fn link_set_default(core: Core_<'_>, on: bool) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || {
        let state = core.game.link_change(None, Some(on))?;
        core.emit("vorda:link", state.clone());
        Ok(state)
    })
    .await
}

#[tauri::command]
async fn link_set_pack(core: Core_<'_>, slug: String, on: Option<bool>) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || {
        library::instance_dir(&core.layout()?, &slug)?;
        let state = core.game.link_change(Some((&slug, on)), None)?;
        core.emit("vorda:link", state.clone());
        Ok(state)
    })
    .await
}

#[tauri::command]
async fn link_auto_open(core: Core_<'_>, on: bool) -> Res<bool> {
    let core = core.inner().clone();
    blocking(move || Ok(core.game.link_auto_open(on))).await
}

#[tauri::command]
async fn pack_identity(core: Core_<'_>, slug: String) -> Res<Option<Value>> {
    let core = core.inner().clone();
    blocking(move || link::identity::read(&core.layout()?.root, &slug, &Cancel::new())).await
}

/// Приглашение пришло, а окно VORDA скрыто (игра идёт или лаунчер в трее; 30.11, обращение №5: раньше в это время
/// приглашения не проверялись вовсе). Мигаем в панели задач; если идёт игра — мод VORDA Link пишет приглашение в чат
/// (`.vorda/notice.json`, LinkClient). Текст — только наш, ник друга очищен.
#[tauri::command]
async fn invite_notify(core: Core_<'_>, nick: String, pack: Option<String>) -> Res<()> {
    let clean = |s: &str, max: usize| s.chars().filter(|c| !c.is_control() && *c != '§').take(max).collect::<String>();
    let nick = clean(&nick, 24);
    let pack = pack.map(|p| clean(&p, 60)).filter(|p| !p.trim().is_empty());
    if let Some(w) = core.window() {
        let _ = w.request_user_attention(Some(tauri::UserAttentionType::Critical));
    }
    if let (Some(slug), Ok(layout)) = (core.game.running_slug(), core.layout()) {
        if let Ok(dir) = library::instance_dir(&layout, &slug) {
            let text = match pack {
                Some(p) => format!("{nick} зовёт тебя в свой мир «{p}». Нажми Alt+V — откроется VORDA, там «Принять»."),
                None => format!("{nick} зовёт тебя в свой мир. Нажми Alt+V — откроется VORDA, там «Принять»."),
            };
            let _ = std::fs::create_dir_all(dir.join(".vorda"));
            let _ = util::atomic_write(&dir.join(".vorda").join("notice.json"), json!({"id": util::time_ms().to_string(), "text": text}).to_string().as_bytes());
        }
    }
    Ok(())
}

/// Паспорт сборки без отпечатка файлов (identity.rs → reference): быстро, для окна «Новый сервер 24/7».
#[tauri::command]
async fn pack_ref(core: Core_<'_>, slug: String) -> Res<Option<Value>> {
    let core = core.inner().clone();
    blocking(move || link::identity::reference(&core.layout()?.root, &slug)).await
}

#[tauri::command]
async fn nexus_status(core: Core_<'_>, slug: String) -> Res<link::NexusStatus> {
    let core = core.inner().clone();
    blocking(move || {
        let dir = library::instance_dir(&core.layout()?, &slug)?;
        let manifest = library::read_manifest(&dir)?;
        let mc = manifest.get("minecraft").and_then(Value::as_str).unwrap_or_default().to_string();
        Ok(link::nexus::status(&dir, &mc, manifest.get("loader").and_then(Value::as_str)))
    })
    .await
}

/// «Добавить VORDA Nexus» одной кнопкой (решение владельца: друзья без лицензии — только в сборках с Nexus).
/// Сборка не запущена — мод ставится сразу; запущена — при следующем запуске (`restart: true`).
#[tauri::command]
async fn nexus_enable(core: Core_<'_>, slug: String) -> Res<Value> {
    let core = core.inner().clone();
    let running = core.game.running_slug().as_deref() == Some(slug.as_str());
    blocking(move || {
        let layout = core.layout()?;
        let dir = library::instance_dir(&layout, &slug)?;
        let manifest = library::read_manifest(&dir)?;
        let mc = manifest.get("minecraft").and_then(Value::as_str).unwrap_or_default().to_string();
        let spec = manifest.get("loader").and_then(Value::as_str).map(str::to_owned);
        if !link::nexus::status(&dir, &mc, spec.as_deref()).supported {
            return Err("Для этой версии Minecraft и загрузчика VORDA Nexus нет.".into());
        }
        let conflict = content::check(&dir).map(|r| r.conflicts.iter().any(|c| game::is_nexus(&c.a) || game::is_nexus(&c.b))).unwrap_or(false);
        if conflict {
            return Err("В сборке есть мод, который не работает вместе с VORDA Nexus.".into());
        }
        link::nexus::want_for_pack(&dir)?;
        if running {
            return Ok(json!({"ok": true, "installed": false, "restart": true,
                "message": "VORDA Nexus добавится при следующем запуске. Перезапусти игру — и друзья без лицензии смогут зайти."}));
        }
        let installed = link::nexus::ensure_for_launch(&layout.root, &dir, &mc, spec.as_deref(), true, &util::Cancel::new())?.is_some();
        Ok(json!({"ok": installed, "installed": installed, "restart": false,
            "message": if installed { "VORDA Nexus добавлен в сборку." } else { "VORDA Nexus не добавился. Проверь интернет и попробуй ещё раз." }}))
    })
    .await
}

/// VORDA Nexus в сборке (22.11): без `mode` — текущий выбор и нужно ли спросить перед запуском; с `mode`
/// (`ask` | `on` | `off`) — записать выбор. `ask: true` — мод подходит сборке, включён в настройках, выбора ещё нет
/// и в сборке нет конфликтующего мода: интерфейс показывает окно «Ставить VORDA Nexus?» до запуска.
#[tauri::command]
async fn nexus_choice(core: Core_<'_>, slug: String, mode: Option<String>) -> Res<Value> {
    let core = core.inner().clone();
    let global = core.prefs.get().vorda_mod;
    blocking(move || {
        let layout = core.layout()?;
        let dir = library::instance_dir(&layout, &slug)?;
        if let Some(m) = mode.as_deref() {
            link::nexus::set_choice(&dir, m)?;
        }
        let manifest = library::read_manifest(&dir)?;
        let mc = manifest.get("minecraft").and_then(Value::as_str).unwrap_or_default().to_string();
        let spec = manifest.get("loader").and_then(Value::as_str).map(str::to_owned);
        let st = link::nexus::status(&dir, &mc, spec.as_deref());
        let chosen = link::nexus::choice(&dir);
        let conflict = || content::check(&dir).map(|r| r.conflicts.iter().any(|c| game::is_nexus(&c.a) || game::is_nexus(&c.b))).unwrap_or(false);
        let ask = st.supported && global && chosen == "ask" && !st.disabled && !conflict();
        Ok(json!({"mode": chosen, "fits": st.supported, "installed": st.installed, "ask": ask}))
    })
    .await
}

/// «Смотреть друга»: `config/vorda-watch.json` для VORDA Nexus (viewers = 0 — файл удаляется).
#[tauri::command]
async fn watch_overlay(core: Core_<'_>, overlay: watch::Overlay) -> Res<()> {
    let core = core.inner().clone();
    blocking(move || watch::write_overlay(&library::instance_dir(&core.layout()?, &overlay.slug)?, &overlay)).await
}

/// «Смотреть друга»: FPS игры, который Nexus пишет во время показа; `None` — нет мода или файл устарел.
#[tauri::command]
async fn watch_game_fps(core: Core_<'_>, slug: String) -> Res<Option<f64>> {
    let core = core.inner().clone();
    blocking(move || Ok(watch::read_fps(&library::instance_dir(&core.layout()?, &slug)?))).await
}

/// «Смотреть друга»: пока показ разрешён и игра идёт — свёрнутый лаунчер только дремлет, а не приостанавливается.
#[tauri::command]
fn watch_keep_awake(core: Core_<'_>, on: bool) -> sleep::SleepState {
    core.sleep.set_keep_awake(on);
    core.sleep.state()
}

/// «Смотреть друга»: слабый ли ПК (показ только по запросу и одному зрителю).
#[tauri::command]
async fn watch_device() -> Res<watch::Device> {
    blocking(|| Ok(watch::device())).await
}

/// FPS-бустер: переключатель, состояние слоя и «было / стало» (BRIDGE 1.7).
#[tauri::command]
async fn boost_status(core: Core_<'_>, slug: String) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || {
        let dir = library::instance_dir(&core.layout()?, &slug)?;
        let plan = pack_memory_plan(&core, &dir);
        Ok(boost::status_with(&dir, core.prefs.get().boost, &library::read_settings(&dir).boost, Some((plan.heap_mb, plan.need_mb))))
    })
    .await
}

/// Откат в один клик: бустер для сборки выключен, понижённые настройки возвращены. Ответ: `{status, restored: ["…"]}`.
#[tauri::command]
async fn boost_undo(core: Core_<'_>, slug: String) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || {
        if core.game.running_slug().as_deref() == Some(slug.as_str()) {
            return Err("Сначала закрой игру — пока она идёт, моды бустера заняты.".into());
        }
        let dir = library::instance_dir(&core.layout()?, &slug)?;
        library::save_settings(&dir, &json!({"boost": "off"}))?;
        let restored = boost::undo(&dir);
        let plan = pack_memory_plan(&core, &dir);
        Ok(json!({"status": boost::status_with(&dir, core.prefs.get().boost, "off", Some((plan.heap_mb, plan.need_mb))), "restored": restored}))
    })
    .await
}

/// Честный замер: подготовить два запуска в мир `world` (нет — последний мир сборки). Ответ: `{id, world, phase}`;
/// дальше интерфейс запускает игру в этот мир, после выхода — второй раз (`boost_status` → bench.phase = "after").
#[tauri::command]
async fn boost_bench(core: Core_<'_>, slug: String, world: Option<String>) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || {
        if core.game.running_slug().is_some() {
            return Err("Сначала закрой игру.".into());
        }
        let dir = library::instance_dir(&core.layout()?, &slug)?;
        let enabled = boost::wanted(core.prefs.get().boost, &library::read_settings(&dir).boost);
        boost::bench_start(&dir, enabled, world.as_deref())
    })
    .await
}

/// Отменить честный замер: вернуть лимит кадров и VSync.
#[tauri::command]
async fn boost_bench_cancel(core: Core_<'_>, slug: String) -> Res<()> {
    let core = core.inner().clone();
    blocking(move || {
        boost::bench_cancel(&library::instance_dir(&core.layout()?, &slug)?);
        Ok(())
    })
    .await
}

/// Без `slug` — общий переключатель (`on`: true/false); со `slug` — сборка: true «вкл», false «выкл», null «как в общих».
#[tauri::command]
async fn boost_set(core: Core_<'_>, slug: Option<String>, on: Option<bool>) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || {
        let Some(slug) = slug else {
            let on = on.ok_or("Укажи, включить или выключить FPS-бустер.")?;
            core.prefs.patch(&json!({"boost": on}))?;
            return Ok(json!({"global": on}));
        };
        let dir = library::instance_dir(&core.layout()?, &slug)?;
        let value = match on {
            Some(true) => "on",
            Some(false) => "off",
            None => "inherit",
        };
        library::save_settings(&dir, &json!({"boost": value}))?;
        let global = core.prefs.get().boost;
        if boost::wanted(global, value) {
            boost::clear_disabled(&dir);
        } else if core.game.running_slug().as_deref() != Some(slug.as_str()) {
            boost::switch_off(&dir);
        }
        Ok(boost::status(&dir, global, value))
    })
    .await
}

/// План памяти сборки — тот же, что видит игрок (`memory_plan`).
fn pack_memory_plan(core: &Core, dir: &Path) -> game::MemoryPlan {
    game::memory_plan(&core.prefs.get(), &library::read_settings(dir), library::count_mods(dir), system::memory_mb().0, card_memory(core, dir))
}

/// Внутренние флаги для интерфейса: `{pulse}` — Пульс сборки (выключен по умолчанию, см. `pulse::init`).
#[tauri::command]
fn labs_get() -> Value {
    json!({"pulse": pulse::enabled()})
}

/// Пульс сборки (docs/features/pulse.md): совет по последнему отчёту Nexus, история сессий, карточка, откат.
#[tauri::command]
async fn pulse_status(core: Core_<'_>, slug: String) -> Res<Value> {
    pulse::ensure_enabled()?;
    let core = core.inner().clone();
    blocking(move || {
        let dir = library::instance_dir(&core.layout()?, &slug)?;
        Ok(pulse::status(&dir, core.prefs.get().boost, &pack_memory_plan(&core, &dir)))
    })
    .await
}

/// Применить совет Пульса: `action` — id из `advice.actions` ("disable" | "replace" | "boost" | "memory"); снимок и откат — `pulse_undo`.
#[tauri::command]
async fn pulse_apply(core: Core_<'_>, slug: String, action: String) -> Res<Value> {
    pulse::ensure_enabled()?;
    let core = core.inner().clone();
    if core.game.running_slug().as_deref() == Some(slug.as_str()) {
        return Err("Сначала закрой игру с этой сборкой.".into());
    }
    let dir = library::instance_dir(&core.layout()?, &slug)?;
    let plan = {
        let (c, d) = (core.clone(), dir.clone());
        blocking(move || Ok(pack_memory_plan(&c, &d))).await?
    };
    let progress = job_progress(core.clone(), "pulse", slug.clone(), format!("pulse-{slug}"));
    let result = pulse::apply(&core.layout()?, &slug, &action, core.prefs.get().boost, &plan, &core.accounts, progress).await?;
    core.emit("vorda:library-changed", json!({"slug": slug}));
    Ok(result)
}

#[tauri::command]
async fn pulse_undo(core: Core_<'_>, slug: String) -> Res<String> {
    pulse::ensure_enabled()?;
    let core = core.inner().clone();
    if core.game.running_slug().as_deref() == Some(slug.as_str()) {
        return Err("Сначала закрой игру с этой сборкой.".into());
    }
    let dir = library::instance_dir(&core.layout()?, &slug)?;
    let id = blocking(move || pulse::undo(&dir)).await?;
    core.emit("vorda:library-changed", json!({"slug": slug}));
    Ok(id)
}

/// «Скрыть» карточку Пульса после игры.
#[tauri::command]
async fn pulse_dismiss(core: Core_<'_>, slug: String) -> Res<()> {
    pulse::ensure_enabled()?;
    let core = core.inner().clone();
    blocking(move || {
        pulse::dismiss(&library::instance_dir(&core.layout()?, &slug)?);
        Ok(())
    })
    .await
}

/// «Было / стало» по замерам Nexus: `{before: {avgFps, low1, runs} | null, after: … | null}`.
#[tauri::command]
async fn boost_report(core: Core_<'_>, slug: String) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || {
        let dir = library::instance_dir(&core.layout()?, &slug)?;
        Ok(boost::status(&dir, core.prefs.get().boost, &library::read_settings(&dir).boost)["report"].clone())
    })
    .await
}

// ---------- Испытания VORDA (docs/quests/CHALLENGES.md) ----------

/// «Начать» испытание: сборка «VORDA Испытания» (ставится один раз), игра со входом VORDA, билет в конце
/// подготовки, сразу на сервер испытаний. Ход и результат — событием `vorda:challenge`.
#[tauri::command]
async fn challenge_start(core: Core_<'_>, id: String) -> Res<Value> {
    if core.accounts.cached_user().is_none() {
        return Err("Войди в аккаунт VORDA, чтобы начать испытание.".into());
    }
    if core.game.running_slug().is_some() {
        return Err("Сначала закрой Minecraft.".into());
    }
    let attempt = challenge::begin(&id)?;
    let core = core.inner().clone();
    let c = core.clone();
    if let Err(e) = blocking(move || challenge::ensure_pack(&c.layout()?)).await {
        challenge::fail(&id, &e);
        return Err(e);
    }
    let deps = game_deps(&core)?;
    let options = game::LaunchOptions { challenge: Some(id.clone()), ..game::LaunchOptions::default() };
    let view = challenge::view(&attempt);
    core.emit("vorda:challenge", view.clone());
    tauri::async_runtime::spawn(challenge_follow(core, deps, id, options));
    Ok(view)
}

#[tauri::command]
fn challenge_current() -> Option<Value> {
    challenge::current().map(|a| challenge::view(&a))
}

/// «Серверы VORDA» (vorda_servers.rs): «Играть» — сборка под версию сервера, пропуск сайта в конце подготовки, запуск
/// сразу на сервер. Версию и открыт ли сервер берёт у сайта, не у интерфейса. Ход — событием `vorda:server-play`.
#[tauri::command]
async fn vorda_server_play(core: Core_<'_>, id: String) -> Res<Value> {
    if !vorda_servers::valid_id(&id) {
        return Err("Такого сервера VORDA нет.".into());
    }
    if core.accounts.cached_user().is_none() {
        return Err("Войди в аккаунт VORDA, чтобы играть на серверах VORDA.".into());
    }
    if core.game.running_slug().is_some() {
        return Err("Сначала закрой Minecraft.".into());
    }
    let reply = core.accounts.api("GET", "servers/vorda", None).await?;
    if reply.status != 200 {
        return Err("Сайт VORDA не ответил. Попробуй ещё раз.".into());
    }
    let server = vorda_servers::playable_from(&reply.data, &id)?;
    let core = core.inner().clone();
    let (c, s) = (core.clone(), server.clone());
    blocking(move || vorda_servers::ensure_pack(&c.layout()?, &s).map(|_| ())).await?;
    let deps = game_deps(&core)?;
    let options = game::LaunchOptions { vorda_server: Some(id.clone()), ..game::LaunchOptions::default() };
    let view = json!({"id": id, "name": server.name, "phase": "preparing"});
    core.emit("vorda:server-play", view.clone());
    tauri::async_runtime::spawn(async move {
        let slug = vorda_servers::slug(&id);
        let done = match core.game.launch(deps, slug, options).await {
            Ok(_) => json!({"id": id, "phase": "playing"}),
            Err(e) => json!({"id": id, "phase": "failed", "error": e}),
        };
        core.emit("vorda:server-play", done);
    });
    Ok(view)
}

/// Пинг сервера VORDA (Server List Ping): онлайн, слоты, задержка. Только адреса playvorda.ru.
#[tauri::command]
async fn vorda_server_ping(address: String) -> Res<Value> {
    vorda_servers::ping(&address).await
}

/// Ведёт попытку: запуск → «в игре» → опрос результата каждые 10 с и после выхода из игры.
async fn challenge_follow(core: Arc<Core>, deps: game::Deps, id: String, options: game::LaunchOptions) {
    let emit = |a: Option<challenge::Attempt>| {
        if let Some(a) = a {
            core.emit("vorda:challenge", challenge::view(&a));
        }
    };
    if let Err(e) = core.game.launch(deps, challenge::SLUG.into(), options).await {
        emit(challenge::fail(&id, &e));
        return;
    }
    emit(challenge::playing(&id));
    let Some(attempt_id) = challenge::current().and_then(|a| a.attempt_id) else { return };
    let route = format!("challenges/attempts/{attempt_id}");
    let until = util::time_ms() + 4 * 3_600_000;
    let mut exited_at: Option<u64> = None;
    while util::time_ms() < until {
        tokio::time::sleep(std::time::Duration::from_secs(10)).await;
        if challenge::current().is_none_or(|a| a.attempt_id.as_deref() != Some(attempt_id.as_str()) || a.phase != "playing") {
            return;
        }
        let running = core.game.running_slug().as_deref() == Some(challenge::SLUG);
        if !running && exited_at.is_none() {
            exited_at = Some(util::time_ms());
        }
        match core.accounts.api("GET", &route, None).await {
            Ok(reply) if reply.status == 200 => {
                if let Some(result) = challenge::finished_result(&reply.data) {
                    emit(challenge::finish(&id, Some(result)));
                    refresh_wallet(&core).await;
                    return;
                }
                if reply.data["state"] == "expired" {
                    emit(challenge::fail(&id, "Билет на испытание истёк до входа на сервер. Нажми «Начать» ещё раз."));
                    return;
                }
            }
            // Сайт ещё без маршрута попытки: после выхода из игры — без результата, его покажет GET challenges.
            Ok(reply) if reply.status == 404 && !running => {
                emit(challenge::finish(&id, None));
                refresh_wallet(&core).await;
                return;
            }
            _ => {}
        }
        // Игра закрыта, а результата всё нет (сервер ещё отправляет) — ждём минуту и закрываем без результата.
        if exited_at.is_some_and(|t| util::time_ms() > t + 60_000) {
            emit(challenge::finish(&id, None));
            return;
        }
    }
}

// ---------- «Испытания» сезона (trial.rs, site/lib/trials.mjs; сессия quests-v2) ----------

/// «Начать попытку»: ключ попытки у сайта → сборка испытания → свой мир с сидом испытания (читы выкл., «Выживание»)
/// → игра сразу в этот мир. Мод пишет отрезки; после выхода из игры итог уходит сайту. Ход — событием `vorda:trial`.
#[tauri::command]
async fn trial_start(core: Core_<'_>, id: String) -> Res<Value> {
    if core.accounts.cached_user().is_none() {
        return Err("Войди в аккаунт VORDA, чтобы начать испытание.".into());
    }
    if core.game.running_slug().is_some() {
        return Err("Сначала закрой Minecraft.".into());
    }
    if trial::busy() || quest::busy() || challenge::current().is_some_and(|a| a.phase == "preparing" || a.phase == "playing") {
        return Err("Задание или испытание уже идёт.".into());
    }
    if id.is_empty() || id.len() > 40 || !id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
        return Err("Такого испытания нет.".into());
    }
    let reply = core.accounts.api("POST", "trials/attempt", Some(json!({"trialId": id}))).await?;
    if reply.status != 200 {
        return Err(reply.data["error"].as_str().map(|t| util::clean_text(t, 300)).filter(|t| !t.is_empty()).unwrap_or_else(|| format!("Сайт VORDA не выдал попытку (HTTP {}).", reply.status)));
    }
    let attempt = trial::set(trial::parse_attempt(&reply.data)?);
    let core = core.inner().clone();
    core.emit("vorda:trial", trial::view(&attempt));
    let c = core.clone();
    let prepared = blocking(move || {
        let layout = c.layout()?;
        let a = trial::current().ok_or("Попытка сброшена.")?;
        let dir = trial::ensure_pack(&layout, &a)?;
        let world = trial::create_world(&dir, &a, util::time_ms())?;
        let a = trial::update(|x| x.world = world.clone()).ok_or("Попытка сброшена.")?;
        trial::write_config(&dir, &a)?;
        Ok((dir, a))
    })
    .await;
    let (dir, attempt) = match prepared {
        Ok(v) => v,
        Err(e) => {
            if let Some(a) = trial::fail(&e) {
                core.emit("vorda:trial", trial::view(&a));
            }
            return Err(e);
        }
    };
    let deps = game_deps(&core)?;
    let options = game::LaunchOptions { world: Some(attempt.world.clone()), ..game::LaunchOptions::default() };
    tauri::async_runtime::spawn(trial_follow(core, deps, dir, options));
    Ok(trial::view(&attempt))
}

#[tauri::command]
fn trial_current() -> Option<Value> {
    trial::current().map(|a| trial::view(&a))
}

/// Ведёт попытку: запуск → «в игре» → после выхода из игры итог мода → сайт → результат (место, статус).
async fn trial_follow(core: Arc<Core>, deps: game::Deps, dir: std::path::PathBuf, options: game::LaunchOptions) {
    let emit = |a: Option<trial::Attempt>| {
        if let Some(a) = a {
            core.emit("vorda:trial", trial::view(&a));
        }
    };
    let Some(attempt) = trial::current() else { return };
    let slug = trial::slug(&attempt);
    if let Err(e) = core.game.launch(deps, slug.clone(), options).await {
        emit(trial::fail(&e));
        return;
    }
    emit(trial::update(|a| a.phase = "playing".into()));
    let until = util::time_ms() + attempt.limit_ms.max(600_000) + 6 * 3_600_000;
    while util::time_ms() < until && core.game.running_slug().as_deref() == Some(slug.as_str()) {
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    }
    emit(trial::update(|a| a.phase = "checking".into()));
    let Some(body) = trial::read_result(&dir, &attempt) else {
        trial::cleanup(&dir);
        emit(trial::fail("Мод VORDA Nexus не записал итог попытки. Проверь, что мод включён в сборке испытания, и попробуй ещё раз."));
        return;
    };
    let reply = core.accounts.api("POST", "trials/finish", Some(body)).await;
    trial::cleanup(&dir);
    match reply.map_err(|e| e.to_string()).and_then(|r| trial::result_view(r.status, &r.data)) {
        Ok(result) => emit(trial::update(|a| {
            a.phase = "finished".into();
            a.result = Some(result);
        })),
        Err(e) => emit(trial::fail(&e)),
    }
}

// ---------- Задания недели в своём мире (docs/QUESTS-PLAN.md) ----------

/// «Играть задание»: мир от сайта → сервер заданий на 127.0.0.1 (Paper + Grim + плагин) → игра сразу на него.
/// `fresh` — создать мир заново (мир на паузе); `eula` — игрок только что принял EULA Minecraft.
/// Ход — событием `vorda:quest`.
#[tauri::command]
async fn quest_start(core: Core_<'_>, slot: u32, fresh: Option<bool>, eula: Option<bool>) -> Res<Value> {
    if core.accounts.cached_user().is_none() {
        return Err("Войди в аккаунт VORDA, чтобы играть задание.".into());
    }
    if core.game.running_slug().is_some() {
        return Err("Сначала закрой Minecraft.".into());
    }
    if quest::busy() || trial::busy() || challenge::current().is_some_and(|a| a.phase == "preparing" || a.phase == "playing") {
        return Err("Задание или испытание уже идёт.".into());
    }
    let core = core.inner().clone();
    let layout = core.layout()?;
    let dir = quest::server_dir(&layout.root);
    if eula == Some(true) {
        let d = dir.clone();
        blocking(move || quest::accept_eula(&d)).await?;
    }
    let run = quest::begin(slot);
    if !quest::eula_accepted(&dir) {
        let r = quest::update(|r| {
            r.phase = "failed".into();
            r.need_eula = true;
            r.error = Some("Мир задания работает на маленьком сервере Minecraft на твоём ПК. Для этого нужно принять EULA Minecraft.".into());
        });
        let v = quest::view(&r.unwrap_or(run));
        core.emit("vorda:quest", v.clone());
        return Ok(v);
    }
    core.emit("vorda:quest", quest::view(&run));
    let reply = core.accounts.api("POST", "quests/start", Some(json!({"slot": slot, "fresh": fresh.unwrap_or(false)}))).await?;
    let file = if reply.status == 200 { quest::parse_file(&reply.data["questFile"]) } else {
        Err(reply.data["error"].as_str().map(|t| util::clean_text(t, 300)).filter(|t| !t.is_empty()).unwrap_or_else(|| format!("Сайт VORDA не выдал мир задания (HTTP {}).", reply.status)))
    };
    let file = match file {
        Ok(f) => f,
        Err(e) => {
            let v = quest::fail(&e).map(|r| quest::view(&r)).unwrap_or(Value::Null);
            core.emit("vorda:quest", v);
            return Err(e);
        }
    };
    let Some(player) = core.players.selected().map(|p| p.name).filter(|n| game_accounts::valid_name(n)) else {
        let e = "Выбери игровой аккаунт (ник) в лаунчере — мир задания пустит только его.";
        core.emit("vorda:quest", quest::fail(e).map(|r| quest::view(&r)).unwrap_or(Value::Null));
        return Err(e.into());
    };
    let r = quest::update(|r| {
        r.title = file.title.clone();
        r.mode = file.mode.clone();
    });
    let v = r.map(|r| quest::view(&r)).unwrap_or(Value::Null);
    core.emit("vorda:quest", v.clone());
    let deps = game_deps(&core)?;
    tauri::async_runtime::spawn(quest_follow(core, deps, layout, file, player));
    Ok(v)
}

#[tauri::command]
fn quest_current() -> Option<Value> {
    quest::current().map(|r| quest::view(&r))
}

/// Ведёт задание: закреплённая сборка задания, сервер мира, игра, отчёты, остановка сервера.
async fn quest_follow(core: Arc<Core>, deps: game::Deps, layout: Layout, file: quest::QuestFile, player: String) {
    let emit = |r: Option<quest::Run>| {
        if let Some(r) = r {
            core.emit("vorda:quest", quest::view(&r));
        }
    };
    let step = |phase: &str, text: &str| quest::update(|r| {
        r.phase = phase.into();
        r.step = text.into();
    });
    let fail = |e: &str| core.emit("vorda:quest", quest::fail(e).map(|r| quest::view(&r)).unwrap_or(Value::Null));
    let Some(build) = file.build.clone() else {
        return fail("Сайт не прислал сборку задания. Обнови лаунчер — задания идут только на своей сборке.");
    };
    let instance = match quest_instance(&layout, &build, &emit, &step).await {
        Ok(dir) => dir,
        Err(e) => return fail(&e),
    };
    // экземпляр задания мог появиться только что — интерфейс перечитает библиотеку (имя на экране игры)
    core.emit("vorda:library-changed", json!({"slug": quest_pack::instance_slug(&build)}));
    match quest_server(&core, &layout, &file, &build, &player, &emit, &step).await {
        Err(e) => fail(&e),
        Ok(mut server) => {
            let result = quest_play(&core, deps, &file, &build, &instance, &player, &server, &emit, &step).await;
            emit(step("finished", "Останавливаем сервер мира и сохраняем…"));
            quest_stop(&mut server).await;
            // последний отчёт — после остановки: сервер сохранил статистику на диск
            let fp = quest_fingerprint(&instance).await;
            let last = quest_report(&core, &file, &player, &server.dir, server.started.elapsed().as_secs(), fp.as_deref()).await;
            match result {
                Err(e) => fail(&e),
                Ok(()) => emit(quest::update(|r| {
                    r.phase = "finished".into();
                    r.step = "Мир сохранён. Прогресс засчитан сайтом.".into();
                    if let Some(p) = last {
                        r.progress = Some(p);
                    }
                })),
            }
        }
    }
}

/// Отпечаток служебного экземпляра по файлам на диске (считается в фоне: это SHA-1 всех модов).
async fn quest_fingerprint(instance: &std::path::Path) -> Option<String> {
    let dir = instance.to_path_buf();
    blocking(move || Ok(quest_pack::disk_fingerprint(&dir))).await.ok().flatten()
}

/// Качает файлы сборки, которых нет или которые не совпали по хешу.
async fn quest_download(files: Vec<quest_pack::BuildFile>, dir: &std::path::Path, label: &str, emit: &impl Fn(Option<quest::Run>), step: &impl Fn(&str, &str) -> Option<quest::Run>) -> Res<()> {
    if files.is_empty() {
        return Ok(());
    }
    let total: u64 = files.iter().map(|f| f.size).sum();
    emit(step("preparing", &format!("{label}: скачиваем {} файл(ов), {:.0} МБ…", files.len(), total as f64 / 1_048_576.0)));
    let items = files
        .into_iter()
        .map(|f| net::Item { urls: vec![f.url.clone()], dest: dir.join(&f.path), expect: net::Expect { sha1: Some(f.sha1.clone()), size: Some(f.size), sha256: None }, label: f.path.clone() })
        .collect();
    net::download_all(items, 6, &Cancel::new(), Arc::new(|_, _, _, _| {})).await.map(|_| ())
}

/// Служебный экземпляр `quest-<сборка>`: описание, лишнее — прочь, недостающее и изменённое — заново, отпечаток = эталон.
/// Активная сборка игрока в задании не участвует; свой мод или чит в этот экземпляр не попадёт.
async fn quest_instance(layout: &Layout, build: &quest_pack::Build, emit: &impl Fn(Option<quest::Run>), step: &impl Fn(&str, &str) -> Option<quest::Run>) -> Res<std::path::PathBuf> {
    let instances = layout.instances();
    if !util::real_dir(&instances) {
        return Err("Папка сборок VORDA недоступна.".into());
    }
    let dir = instances.join(quest_pack::instance_slug(build));
    if std::fs::symlink_metadata(&dir).is_ok_and(|m| !m.is_dir() || util::is_link(&m)) {
        return Err("Папка сборки задания занята. Удали её в «Библиотеке» и запусти задание снова.".into());
    }
    emit(step("preparing", &format!("Проверяем сборку задания «{}»…", build.name)));
    let need = {
        let (d, b) = (dir.clone(), build.clone());
        blocking(move || {
            quest_pack::write_instance(&d, &b)?;
            quest_pack::remove_extras(&d, &quest_pack::side_files(&b, false));
            Ok(quest_pack::missing(&d, &b, false))
        })
        .await?
    };
    quest_download(need, &dir, &format!("Сборка «{}»", build.name), emit, step).await?;
    emit(step("preparing", "Сверяем каждый файл сборки с эталоном…"));
    let (d, b) = (dir.clone(), build.clone());
    let fp = blocking(move || {
        quest_pack::remove_extras(&d, &quest_pack::side_files(&b, false));
        Ok(quest_pack::disk_fingerprint(&d))
    })
    .await?;
    if fp.as_deref() != Some(build.fingerprint.as_str()) {
        return Err("Файлы сборки задания не совпали с эталоном даже после перекачки. Проверь место на диске и антивирус, потом запусти ещё раз.".into());
    }
    Ok(dir)
}

struct QuestServer {
    child: tokio::process::Child,
    stdin: Arc<tokio::sync::Mutex<Option<tokio::process::ChildStdin>>>,
    dir: std::path::PathBuf,
    started: std::time::Instant,
}

/// Сервер мира: Paper + Grim + плагин для ванильной сборки или сервер той же модовой сборки (Forge/NeoForge/Fabric).
async fn quest_server(
    core: &Arc<Core>,
    layout: &Layout,
    file: &quest::QuestFile,
    build: &quest_pack::Build,
    player: &str,
    emit: &impl Fn(Option<quest::Run>),
    step: &impl Fn(&str, &str) -> Option<quest::Run>,
) -> Res<QuestServer> {
    let cancel = Cancel::new();
    let none = |_: i64| {};
    let root = quest::server_dir(&layout.root);
    let port = quest::free_port()?;
    let (dir, java, args) = if build.server == "paper" {
        let (Some(plugin_url), Some(plugin_sha)) = (file.plugin_url.clone(), file.plugin_sha256.clone()) else {
            return Err("Миры заданий скоро откроются: VORDA готовит сервер заданий. Пока можно пройти испытания на сервере VORDA.".into());
        };
        emit(step("preparing", "Скачиваем сервер заданий (один раз, ~70 МБ)…"));
        let paper = root.join("cache").join("paper-1.21.11-132.jar");
        let grim = root.join("plugins").join("grimac.jar");
        let ours = root.join("plugins").join("vorda-challenges.jar");
        net::download(quest::PAPER_URL, &paper, &net::Expect { sha256: Some(quest::PAPER_SHA256.into()), ..Default::default() }, &cancel, &none).await?;
        net::download(quest::GRIM_URL, &grim, &net::Expect { sha1: Some(quest::GRIM_SHA1.into()), size: Some(quest::GRIM_SIZE), ..Default::default() }, &cancel, &none).await?;
        net::download(&plugin_url, &ours, &net::Expect { sha256: Some(plugin_sha), ..Default::default() }, &cancel, &none).await?;
        emit(step("preparing", "Проверяем Java…"));
        runtime::java::ensure(&layout.root, quest::JAVA, false, &cancel, &runtime::Reporter::silent()).await?;
        let (d, f, p) = (root.clone(), file.clone(), player.to_string());
        blocking(move || {
            quest::prune_worlds(&d, &f.world_key);
            quest::write_files(&d, &f, &p, port)
        })
        .await?;
        let args: Vec<String> = ["-Xms512M", "-Xmx2G", "-XX:+UseG1GC", "-Dfile.encoding=UTF-8", "-jar"].iter().map(|s| s.to_string())
            .chain([paper.to_string_lossy().into_owned(), "--nogui".into(), "--world-container".into(), "worlds".into()])
            .collect();
        (root, runtime::java::java_console(&layout.root, quest::JAVA), args)
    } else {
        let dir = quest_pack::server_dir(&layout.root, build);
        std::fs::create_dir_all(dir.join("worlds")).map_err(|_| "Не удалось создать папку сервера мира.")?;
        // согласие с EULA игрок дал один раз — для всех серверов заданий
        if quest::eula_accepted(&root) && !quest::eula_accepted(&dir) {
            let d = dir.clone();
            blocking(move || quest::accept_eula(&d)).await?;
        }
        let component = quest_pack::java_component(&build.minecraft);
        emit(step("preparing", "Проверяем Java…"));
        runtime::java::ensure(&layout.root, component, false, &cancel, &runtime::Reporter::silent()).await?;
        let java = runtime::java::java_console(&layout.root, component);
        if !quest_pack::server_installed(&dir, build) {
            let art = build.server_art.clone().ok_or("Сборка задания без сервера мира.")?;
            let expect = net::Expect { sha1: art.sha1.clone(), sha256: art.sha256.clone(), size: None };
            if build.server == "fabric" {
                emit(step("preparing", "Скачиваем сервер Fabric…"));
                net::download(&art.url, &dir.join("fabric-server.jar"), &expect, &cancel, &none).await?;
            } else {
                emit(step("preparing", &format!("Ставим сервер {} {} (один раз, до 5 минут)…", if build.server == "forge" { "Forge" } else { "NeoForge" }, build.loader_version)));
                let installer = root.join("cache").join(format!("{}-installer.jar", quest_pack::loader_spec(build)));
                net::download(&art.url, &installer, &expect, &cancel, &none).await?;
                let mut command = tokio::process::Command::new(&java);
                command.current_dir(&dir).arg("-jar").arg(&installer).args(["--installServer", "."]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).kill_on_drop(true);
                #[cfg(windows)]
                command.creation_flags(0x0800_0000);
                let status = tokio::time::timeout(std::time::Duration::from_secs(900), command.status())
                    .await
                    .map_err(|_| "Установка сервера мира заняла больше 15 минут. Проверь интернет и запусти ещё раз.")?
                    .map_err(|e| format!("Не удалось запустить установщик сервера ({e})."))?;
                if !status.success() {
                    return Err("Установщик сервера мира завершился с ошибкой. Запусти задание ещё раз.".into());
                }
                std::fs::write(dir.join(".vorda-installed"), quest_pack::loader_spec(build)).map_err(|_| "Не удалось сохранить сервер мира.")?;
            }
            if !quest_pack::server_installed(&dir, build) {
                return Err("Сервер мира установился не полностью. Запусти задание ещё раз.".into());
            }
        }
        // моды сервера — тоже строго по манифесту: лишнее прочь, недостающее и изменённое — заново
        let need = {
            let (d, b) = (dir.clone(), build.clone());
            blocking(move || {
                quest_pack::remove_extras(&d, &quest_pack::side_files(&b, true));
                Ok(quest_pack::missing(&d, &b, true))
            })
            .await?
        };
        quest_download(need, &dir, "Сервер мира", emit, step).await?;
        let (d, f, p) = (dir.clone(), file.clone(), player.to_string());
        blocking(move || {
            quest::prune_worlds(&d, &f.world_key);
            std::fs::write(d.join("server.properties"), quest::server_properties(&f, port)).map_err(|_| "Не удалось подготовить сервер мира.")?;
            util::write_json(&d.join("whitelist.json"), &quest::whitelist(&p))?;
            util::write_json(&d.join("ops.json"), &json!([]))
        })
        .await?;
        let mut args: Vec<String> = vec!["-Xms1G".into(), "-Xmx4G".into(), "-XX:+UseG1GC".into(), "-Dfile.encoding=UTF-8".into()];
        args.extend(quest_pack::server_args(build));
        (dir, java, args)
    };
    if !quest::eula_accepted(&dir) {
        return Err("Сначала прими EULA Minecraft — без неё сервер мира не запустится.".into());
    }
    emit(step("server", "Создаём мир и запускаем сервер мира…"));
    quest_spawn(core, java, dir, args, file, player, emit, step).await
}

/// Запуск сервера мира и ожидание «Done». Дальше журнал читается в фоне: при первом входе игрока в новый мир
/// консоль выдаёт стартовый набор задания (один раз на мир — метка в папке мира).
#[allow(clippy::too_many_arguments)]
async fn quest_spawn(
    core: &Arc<Core>,
    java: std::path::PathBuf,
    dir: std::path::PathBuf,
    args: Vec<String>,
    file: &quest::QuestFile,
    player: &str,
    emit: &impl Fn(Option<quest::Run>),
    step: &impl Fn(&str, &str) -> Option<quest::Run>,
) -> Res<QuestServer> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
    let mut command = tokio::process::Command::new(&java);
    command
        .current_dir(&dir)
        .args(&args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut child = command.spawn().map_err(|e| format!("Не удалось запустить сервер мира ({e})."))?;
    let stdout = child.stdout.take().ok_or("Сервер мира не отвечает.")?;
    let stdin = Arc::new(tokio::sync::Mutex::new(child.stdin.take()));
    let mut lines = tokio::io::BufReader::new(stdout).lines();
    let mut tail: std::collections::VecDeque<String> = std::collections::VecDeque::new();
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(420);
    loop {
        let next = tokio::time::timeout_at(deadline, lines.next_line()).await;
        match next {
            Ok(Ok(Some(line))) => {
                if quest::ready_line(&line) {
                    break;
                }
                if line.contains("Preparing spawn area") || line.contains("Preparing level") {
                    emit(step("server", "Генерируем мир по сиду недели…"));
                }
                tail.push_back(util::clean_text(&line, 200));
                if tail.len() > 6 {
                    tail.pop_front();
                }
            }
            Ok(_) => {
                let last: Vec<String> = tail.into_iter().collect();
                return Err(format!("Сервер мира остановился при запуске. Последнее в журнале: {}", last.join(" / ")));
            }
            Err(_) => {
                let _ = child.kill().await;
                return Err("Сервер мира не запустился за 7 минут. Закрой лишние программы и попробуй ещё раз.".into());
            }
        }
    }
    // журнал дальше читаем в фоне (иначе сервер встанет на полном буфере) и ждём первого входа игрока
    let mark = dir.join("worlds").join(&file.world_key).join("vorda-starter.done");
    let commands = quest_pack::starter_commands(&file.starter, player);
    let (name, pipe) = (player.to_string(), stdin.clone());
    tauri::async_runtime::spawn(async move {
        let mut given = commands.is_empty() || mark.exists();
        while let Ok(Some(line)) = lines.next_line().await {
            if !given && quest_pack::joined_line(&line, &name) {
                given = true;
                if let Some(input) = pipe.lock().await.as_mut() {
                    for c in &commands {
                        let _ = input.write_all(format!("{c}\n").as_bytes()).await;
                    }
                    let _ = input.flush().await;
                }
                let _ = std::fs::write(&mark, util::iso_now());
            }
        }
    });
    let _ = core;
    Ok(QuestServer { child, stdin, dir, started: std::time::Instant::now() })
}

/// Игра на сервер мира из служебного экземпляра сборки задания и отчёты раз в 2 минуты, пока игра открыта.
#[allow(clippy::too_many_arguments)]
async fn quest_play(
    core: &Arc<Core>,
    deps: game::Deps,
    file: &quest::QuestFile,
    build: &quest_pack::Build,
    instance: &std::path::Path,
    player: &str,
    server: &QuestServer,
    emit: &impl Fn(Option<quest::Run>),
    step: &impl Fn(&str, &str) -> Option<quest::Run>,
) -> Res<()> {
    emit(step("server", "Запускаем Minecraft…"));
    let dir = &server.dir;
    let port = std::fs::read_to_string(dir.join("server.properties"))
        .ok()
        .and_then(|t| t.lines().find_map(|l| l.strip_prefix("server-port=").and_then(|p| p.trim().parse::<u16>().ok())))
        .ok_or("Сервер мира без порта.")?;
    let slug = quest_pack::instance_slug(build);
    let options = game::LaunchOptions { server: Some(format!("127.0.0.1:{port}")), ..game::LaunchOptions::default() };
    core.game.launch(deps, slug.clone(), options).await?;
    let started = std::time::Instant::now();
    emit(step("playing", "Ты в мире задания. Прогресс считается сам."));
    let mut last = std::time::Instant::now();
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        if core.game.running_slug().as_deref() != Some(slug.as_str()) {
            return Ok(());
        }
        if last.elapsed().as_secs() >= quest::REPORT_EVERY_S {
            last = std::time::Instant::now();
            // отпечаток — каждый раз заново по файлам на диске: подложенный посреди игры мод сайт увидит
            let fp = quest_fingerprint(instance).await;
            if let Some(p) = quest_report(core, file, player, dir, started.elapsed().as_secs(), fp.as_deref()).await {
                emit(quest::update(|r| r.progress = Some(p)));
            }
        }
    }
}

/// Отчёт мира сайту; ответ — кратко для интерфейса.
async fn quest_report(core: &Arc<Core>, file: &quest::QuestFile, player: &str, dir: &std::path::Path, game_seconds: u64, fp: Option<&str>) -> Option<Value> {
    let body = quest::read_report(dir, file, player, game_seconds, fp).ok()?;
    let reply = core.accounts.api("POST", "quests/progress", Some(body)).await.ok()?;
    (reply.status == 200).then(|| quest::progress_view(&reply.data))
}

/// «stop» в консоль сервера (он сохранит мир), не дольше минуты — потом принудительно.
async fn quest_stop(server: &mut QuestServer) {
    use tokio::io::AsyncWriteExt;
    if let Some(mut stdin) = server.stdin.lock().await.take() {
        let _ = stdin.write_all(b"save-all flush\nstop\n").await;
        let _ = stdin.flush().await;
    }
    if tokio::time::timeout(std::time::Duration::from_secs(60), server.child.wait()).await.is_err() {
        let _ = server.child.kill().await;
    }
}

/// Баланс мог измениться (награда за испытание) — событие для шапки.
async fn refresh_wallet(core: &Arc<Core>) {
    let reply = core.accounts.api("GET", "hosting/balance", None).await.ok();
    core.emit("vorda:wallet", wallet_event(reply.as_ref().map(|r| (r.status, &r.data))));
}

/// Событие `vorda:wallet`: баланс **в вордах**, как у `wallet_get` (сайт отдаёт копейки, 1 ворд = 100).
/// Раньше уходили копейки: после «Оплатить» (POST payments/topup) шапка показывала баланс ×100 ещё до оплаты,
/// а при повторном открытии «Пополнить» он «откатывался» к настоящему (баг владельца 27.11, п. 8).
/// Нет ответа — `balance: null`: интерфейс перечитает баланс сам.
fn wallet_event(reply: Option<(u16, &Value)>) -> Value {
    let balance = reply.filter(|(status, _)| *status == 200).and_then(|(_, data)| data["balance"]["total"].as_f64()).filter(|k| k.is_finite() && *k >= 0.0).map(|k| (k / 100.0).floor() as u64);
    json!({ "balance": balance })
}

// ---------- Пати (WAVE-3 F) ----------

/// 05.12: VORDA Link «напрямую» — путь и пинг (гость: direct|relay; хост: гости напрямую). link/direct.rs.
#[tauri::command]
fn link_direct_status() -> Value {
    link::direct::status()
}

#[tauri::command]
fn party_current() -> Option<Value> {
    party::current()
}

#[tauri::command]
async fn party_create(core: Core_<'_>, target: Value) -> Res<Value> {
    let user = core.accounts.cached_user().ok_or("Войди в аккаунт VORDA, чтобы собрать пати.")?;
    let host = party::Member { id: user.id, nick: user.nickname, game_nick: None, avatar: json!(user.avatar), state: "host".into() };
    let view = party::create(&target, host)?;
    core.emit("vorda:party", view.clone());
    Ok(view)
}

/// Позвать друзей: только принятые друзья из GET friends (ник и аватар — оттуда же).
#[tauri::command]
async fn party_invite(core: Core_<'_>, party_id: String, friend_ids: Vec<String>) -> Res<Value> {
    let friends = core.accounts.site_get("friends").await?;
    let members: Vec<party::Member> = friends["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| f["status"] == "accepted")
        .filter_map(|f| {
            let id = f["id"].as_str()?;
            friend_ids.iter().any(|x| x == id).then(|| party::Member {
                id: id.to_string(),
                nick: f["nickname"].as_str().unwrap_or_default().to_string(),
                game_nick: f["mc_name"].as_str().or(f["mcName"].as_str()).filter(|n| !n.is_empty()).map(str::to_string),
                avatar: f["avatar"].clone(),
                state: "invited".into(),
            })
        })
        .collect();
    let was_settled = party::settled(&party_id);
    let (view, now) = party::invite(&party_id, members, util::time_ms())?;
    core.emit("vorda:party", view.clone());
    // 06.12: мир уже открыт — новым и пропустившим приглашение («Не придёт», «Не смог зайти») зовём сразу
    invite_now(core.inner(), &party_id, &view, now, was_settled);
    Ok(view)
}

/// Приглашения в уже открытый мир: пропуск в мир (link-host.json, мод перечитывает его сам), приглашение каждому и,
/// если прежний присмотр закончился, новый — за их ответами.
fn invite_now(core: &Arc<Core>, party_id: &str, view: &Value, now: Vec<String>, was_settled: bool) {
    if now.is_empty() {
        return;
    }
    let core = core.clone();
    let party_id = party_id.to_string();
    let slug = view["target"]["slug"].as_str().unwrap_or_default().to_string();
    tauri::async_runtime::spawn(async move {
        let link = core.game.link_state();
        let Some(address) = link["state"]["address"].as_str().filter(|_| link["state"]["state"] == "open").map(str::to_string) else { return };
        {
            let c = core.clone();
            let _ = blocking(move || {
                c.game.refresh_link_friends();
                Ok(())
            })
            .await;
        }
        party_send_invites(&core, &party_id, &slug, &address, now).await;
        if was_settled {
            party_follow(core, party_id, slug, true).await;
        }
    });
}

/// Участник лобби «Поиска пати» от интерфейса (state/party.svelte.ts, из ответа пульса лобби): только безопасные поля.
fn lobby_member(m: &Value) -> Option<party::Member> {
    let id = m["id"].as_str().filter(|s| (1..=150).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b)))?;
    let nick = util::clean_text(m["nick"].as_str().unwrap_or_default(), 40);
    let valid_nick = |n: &&str| (3..=16).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    let avatar = m["avatar"].as_str().filter(|a| a.len() <= 20 && a.bytes().all(|b| b.is_ascii_lowercase())).map_or(Value::Null, |a| json!(a));
    Some(party::Member { id: id.into(), nick: if nick.is_empty() { "Игрок".into() } else { nick }, game_nick: m["gameNick"].as_str().filter(valid_nick).map(str::to_string), avatar, state: "invited".into() })
}

/// 01.12 («Поиск пати»): участники опубликованного лобби — в пати. До запуска — ждут его вместе со всеми; мир уже открыт —
/// пропуск в мир (link-host.json, мод перечитывает его сам) и приглашение сразу, дальше их ответы видит `party_follow`.
#[tauri::command]
async fn party_add_members(core: Core_<'_>, party_id: String, members: Vec<Value>) -> Res<Value> {
    let members: Vec<party::Member> = members.iter().take(8).filter_map(lobby_member).filter(|m| core.accounts.cached_user().is_none_or(|u| u.id != m.id)).collect();
    let was_settled = party::settled(&party_id);
    let (view, now) = party::add_members(&party_id, members)?;
    core.emit("vorda:party", view.clone());
    // Прежний присмотр уже закончился (все ответили) — новый, только за ответами новых участников
    invite_now(core.inner(), &party_id, &view, now, was_settled);
    Ok(view)
}

/// Запуск всем: игра хозяина с миром для друзей; когда мир открыт — приглашения каждому и ответы.
/// 01.12: пати уже запускали, а игра хозяина закрыта — «Запустить всем снова» (party::restart) и тот же путь.
#[tauri::command]
async fn party_start(core: Core_<'_>, party_id: String) -> Res<()> {
    let launched = party::current().filter(|p| p["id"] == party_id.as_str()).is_some_and(|p| p["state"] != "gathering");
    if launched {
        let game = core.game.clone();
        if blocking(move || Ok(game.active())).await? {
            return Err("Игра уже запущена — друзья получат приглашение, когда мир откроется.".into());
        }
        party::restart(&party_id)?;
    }
    let (slug, world, new_world, view) = party::start(&party_id)?;
    core.emit("vorda:party", view);
    let core = core.inner().clone();
    let mut deps = game_deps(&core)?;
    if let Ok(dir) = library::instance_dir(&deps.layout, &slug) {
        deps.card_memory = card_memory(&core, &dir);
    }
    let options = game::LaunchOptions { world, new_world, open_world: true, ..game::LaunchOptions::default() };
    let game = core.game.clone();
    let launch_slug = slug.clone();
    tauri::async_runtime::spawn(async move {
        let _ = game.launch(deps, launch_slug, options).await;
    });
    tauri::async_runtime::spawn(party_follow(core, party_id, slug, false));
    Ok(())
}

/// Приглашения пати в открытый мир: адрес, «паспорт» и рецепт сборки (друг без неё соберёт такую же).
async fn party_send_invites(core: &Arc<Core>, party_id: &str, slug: &str, address: &str, ids: Vec<String>) {
    let identity = {
        let (c, s) = (core.clone(), slug.to_string());
        blocking(move || link::identity::read(&c.layout()?.root, &s, &Cancel::new())).await.ok().flatten()
    };
    // 29.11: и рецепт сборки — друг без неё соберёт её по рецепту и зайдёт («Этой сборки нет в каталоге» больше нет).
    let recipe = match (identity.is_some(), core.layout().ok().and_then(|l| library::instance_dir(&l, slug).ok())) {
        (true, Some(dir)) => tokio::time::timeout(std::time::Duration::from_secs(25), invite_recipe(dir)).await.ok().and_then(Result::ok).flatten(),
        _ => None,
    };
    for id in ids {
        let mut body = json!({"userId": id, "address": address});
        if let Some(identity) = &identity {
            body["packIdentity"] = identity.clone();
            if let Some(recipe) = &recipe {
                body["recipe"] = recipe.clone();
            }
        }
        let sent = core.accounts.api("POST", "invites", Some(body)).await.is_ok_and(|r| (200..300).contains(&r.status));
        if !sent {
            if let Some(view) = party::send_failed(party_id, &id) {
                core.emit("vorda:party", view);
            }
        }
    }
}

/// Следит за пати: мир открыт → приглашения; дальше ответы друзей. До 15 минут. `sent` — приглашения уже ушли
/// (присмотр за ответами участников лобби, позванных в открытый мир).
async fn party_follow(core: Arc<Core>, party_id: String, slug: String, sent: bool) {
    let until = util::time_ms() + 15 * 60_000;
    let mut sent = sent;
    while util::time_ms() < until && party::current().is_some_and(|p| p["id"] == party_id.as_str()) {
        tokio::time::sleep(std::time::Duration::from_secs(if sent { 5 } else { 3 })).await;
        let link = core.game.link_state();
        let address = link["state"]["address"].as_str().filter(|_| link["state"]["state"] == "open").map(str::to_string);
        if !sent {
            let Some(address) = address else { continue };
            let Some((_, ids, view)) = party::take_invites(&party_id, util::time_ms()) else { return };
            sent = true;
            core.emit("vorda:party", view);
            party_send_invites(&core, &party_id, &slug, &address, ids).await;
            continue;
        }
        if let Ok(reply) = core.accounts.api("GET", "invites", None).await {
            if let Some(view) = party::apply_answers(&party_id, &reply.data) {
                core.emit("vorda:party", view);
            }
        }
        // 30.11 (обращение №5): кто реально в мире — «В игре»; принял, но не зашёл за 4 мин — «Не смог зайти»
        let in_world: Vec<String> = link["state"]["inWorld"].as_array().into_iter().flatten().filter_map(|n| n.as_str().map(str::to_string)).collect();
        if let Some(view) = party::apply_world(&party_id, &in_world, util::time_ms()) {
            core.emit("vorda:party", view);
        }
        if party::settled(&party_id) {
            return;
        }
    }
}

#[tauri::command]
fn party_leave(core: Core_<'_>, party_id: String) {
    party::leave(&party_id);
    core.emit("vorda:party", Value::Null);
}

/// Сборка с CurseForge или Modrinth целиком (не из каталога VORDA): друг ставит ту же сборку тем же файлом.
/// 29.11: раньше «Поделиться» давало /discover/cf-<id> — такой страницы на сайте нет, и в лаунчере по ней ничего не находилось.
pub fn share_catalog(manifest: &serde_json::Map<String, Value>) -> Option<Value> {
    let source = manifest.get("source").and_then(Value::as_str)?;
    let scalar = |v: Option<&Value>| v.and_then(|v| v.as_str().map(str::to_owned).or_else(|| v.as_u64().map(|n| n.to_string())));
    let name: String = manifest.get("name").and_then(Value::as_str).unwrap_or("Сборка").chars().take(60).collect();
    let project = scalar(manifest.get("projectId"))?;
    let file = scalar(manifest.get("fileId")).or_else(|| scalar(manifest.get("versionId")));
    match source {
        "curseforge" => {
            let pid = project.parse::<u64>().ok().filter(|n| (1..100_000_000).contains(n))?;
            let fid = file.and_then(|f| f.parse::<u64>().ok()).filter(|n| (1..2_000_000_000).contains(n));
            Some(json!({"kind": "catalog", "name": name, "source": "curseforge", "projectId": pid, "fileId": fid}))
        }
        "modrinth" => {
            let ok = |s: &str| (6..=12).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric());
            let fid = file.filter(|f| ok(f));
            ok(&project).then(|| json!({"kind": "catalog", "name": name, "source": "modrinth", "projectId": project, "fileId": fid}))
        }
        _ => None,
    }
}

/// Вид файла для сайта (site/lib/service.mjs cleanSharedPack): mod | resourcepack | shader. 29.11: ядро слало
/// «shaderpack», сайт отвечал «Проверь список модов» — своей сборкой с шейдером поделиться было нельзя.
pub fn share_kind(kind: content::ContentKind) -> &'static str {
    match kind {
        content::ContentKind::Resourcepacks => "resourcepack",
        content::ContentKind::Shaderpacks => "shader",
        _ => "mod",
    }
}

/// «Поделиться» сборкой: рецепт для POST pack-links. Сборка CurseForge/Modrinth целиком — `kind: catalog` (тот же файл).
/// Своя — `kind: custom`: моды, ресурспаки и шейдеры, найденные на Modrinth по SHA-1, — в `items`; остальное (свои
/// файлы, CurseForge) — в `manual` по имени файла.
#[tauri::command]
async fn pack_share_recipe(core: Core_<'_>, slug: String) -> Res<Value> {
    let core = core.inner().clone();
    let layout = core.layout()?;
    let s = slug.clone();
    let manifest = blocking(move || library::read_manifest(&library::instance_dir(&layout, &s)?)).await?;
    if let Some(pack) = share_catalog(&manifest) {
        return Ok(json!({"pack": pack, "manual": []}));
    }
    let loader = runtime::parse_loader_spec(manifest.get("loader").and_then(Value::as_str)).ok().flatten().map(|(k, _)| k.id().to_string()).unwrap_or_else(|| "vanilla".into());
    let files = blocking(move || {
        let dir = library::instance_dir(&core.layout()?, &slug)?;
        let mut files = Vec::new();
        for kind in [content::ContentKind::Mods, content::ContentKind::Resourcepacks, content::ContentKind::Shaderpacks] {
            for item in content::list(&dir, kind).unwrap_or_default().into_iter().filter(|i| i.enabled) {
                let path = dir.join(kind.folder()).join(&item.file);
                if let Some(sha1) = util::sha1_file(&path) {
                    files.push((share_kind(kind), item.name, item.file, sha1));
                }
            }
        }
        Ok(files)
    })
    .await?;
    let mut found: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let hashes: Vec<&String> = files.iter().map(|f| &f.3).collect();
    for chunk in hashes.chunks(100) {
        let request = net::client().post("https://api.modrinth.com/v2/version_files").json(&json!({"hashes": chunk, "algorithm": "sha1"})).timeout(std::time::Duration::from_secs(40));
        let Ok(response) = request.send().await else { break };
        if !response.status().is_success() {
            continue;
        }
        let data: Value = response.json().await.unwrap_or_default();
        for (hash, version) in data.as_object().into_iter().flatten() {
            if let Some(project) = version["project_id"].as_str().filter(|p| p.len() <= 16 && p.bytes().all(|b| b.is_ascii_alphanumeric())) {
                found.insert(hash.clone(), project.to_string());
            }
        }
    }
    let mut items = Vec::new();
    let mut manual = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (kind, name, file, sha1) in &files {
        match found.get(sha1) {
            // один проект — одна строка (две версии одного мода в папке друг не поставит дважды)
            Some(project) if seen.insert(project.clone()) => items.push(json!({"projectId": project, "source": "modrinth", "kind": kind, "name": name})),
            Some(_) => {}
            None => manual.push(file.clone()),
        }
    }
    if items.is_empty() {
        let why = if !files.is_empty() {
            "Не нашли моды сборки на Modrinth (нет связи с Modrinth или моды добавлены файлами). Проверь интернет и попробуй ещё раз."
        } else if loader == "vanilla" {
            "Это чистый Minecraft — другу хватит выбрать ту же версию в «Собрать свою»."
        } else {
            "В сборке пока нет модов — делиться нечем."
        };
        return Err(why.into());
    }
    Ok(json!({
        "pack": {
            "kind": "custom",
            "name": manifest.get("name").and_then(Value::as_str).unwrap_or("Сборка").chars().take(60).collect::<String>(),
            "minecraft": manifest.get("minecraft").and_then(Value::as_str).unwrap_or_default(),
            "loader": loader,
            "items": items,
        },
        "manual": manual,
    }))
}

/// Рецепт сборки для приглашения в мир (29.11, владелец: «любая созданная человеком сборка должна работать, даже если
/// её нет в каталоге — люди не могут зайти друг к другу»). Формат — `cleanPackRecipe` сайта (public/shared/pack-identity.mjs):
/// сборка CurseForge/Modrinth — `catalog` (тот же файл); своя — точные моды `files` (путь, SHA-1, проект Modrinth, если
/// нашёлся). Друг без сборки собирает её по рецепту и сразу заходит. Сборка из каталога VORDA — `null` (её ставят по id).
/// SHA-1 модов сборки (без служебных jar) — сверка «это та же сборка, что у друга» по файлам, а не по названию (30.11).
#[tauri::command]
async fn pack_mods(core: Core_<'_>, slug: String) -> Res<Vec<String>> {
    let dir = library::instance_dir(&core.inner().layout()?, &slug)?;
    blocking(move || Ok(replicate::mods_sha1(&dir))).await
}

#[tauri::command]
async fn pack_invite_recipe(core: Core_<'_>, slug: String) -> Res<Option<Value>> {
    let dir = library::instance_dir(&core.inner().layout()?, &slug)?;
    invite_recipe(dir).await
}

/// Рецепт сборки из её папки — для окна лаунчера и для приглашения из игры (Alt+V, game_bridge.rs).
pub async fn invite_recipe(dir: std::path::PathBuf) -> Res<Option<Value>> {
    let d = dir.clone();
    let manifest = blocking(move || library::read_manifest(&d)).await?;
    let minecraft = manifest.get("minecraft").and_then(Value::as_str).unwrap_or_default().to_string();
    let loader = manifest.get("loader").and_then(Value::as_str).filter(|l| !l.is_empty()).unwrap_or("vanilla").to_string();
    let name: String = manifest.get("name").and_then(Value::as_str).unwrap_or("Сборка").chars().take(60).collect();
    if let Some(cat) = share_catalog(&manifest) {
        return Ok(Some(json!({"name": name, "minecraft": minecraft, "loader": loader,
            "catalog": {"source": cat["source"], "projectId": cat["projectId"], "fileId": cat["fileId"]}})));
    }
    if manifest.get("catalogId").and_then(Value::as_str).is_some_and(|c| !c.is_empty() && !c.starts_with("local-")) {
        return Ok(None);
    }
    let files = blocking(move || {
        let ok_name = |f: &str| f.to_ascii_lowercase().ends_with(".jar") && f.len() <= 144 && !f.chars().any(|c| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'));
        let mut files = Vec::new();
        for item in content::list(&dir, content::ContentKind::Mods).unwrap_or_default().into_iter().filter(|i| i.enabled) {
            // свои служебные моды лаунчер ставит гостю сам (Nexus, VORDA Link, бустер)
            let lower = item.file.to_ascii_lowercase();
            if crate::replicate::ours(&lower) || !ok_name(&item.file) {
                continue;
            }
            // 30.11 (как в 1.x): и отпечаток CurseForge — гость найдёт по нему моды, которых нет на Modrinth (FTB и т. п.)
            if let Ok(bytes) = std::fs::read(dir.join("mods").join(&item.file)) {
                use sha1::Digest;
                let sha1: String = sha1::Sha1::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
                files.push((item.file, sha1, crate::replicate::cf_fingerprint(&bytes)));
            }
            if files.len() >= 400 {
                break;
            }
        }
        Ok(files)
    })
    .await?;
    // 30.11: сборка без модов (только версия и загрузчик) — тоже рецепт: гость создаст такую же пустую и зайдёт
    if files.is_empty() {
        return Ok(Some(json!({"name": name, "minecraft": minecraft, "loader": loader, "files": []})));
    }
    let mut found: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let hashes: Vec<&String> = files.iter().map(|f| &f.1).collect();
    for chunk in hashes.chunks(100) {
        let request = net::client().post("https://api.modrinth.com/v2/version_files").json(&json!({"hashes": chunk, "algorithm": "sha1"})).timeout(std::time::Duration::from_secs(40));
        let Ok(response) = request.send().await else { break };
        if !response.status().is_success() {
            continue;
        }
        let data: Value = response.json().await.unwrap_or_default();
        for (hash, version) in data.as_object().into_iter().flatten() {
            if let Some(project) = version["project_id"].as_str().filter(|p| (6..=12).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric())) {
                found.insert(hash.clone(), project.to_string());
            }
        }
    }
    let files: Vec<Value> = files
        .iter()
        .map(|(file, sha1, cfp)| match found.get(sha1) {
            Some(project) => json!({"path": format!("mods/{file}"), "sha1": sha1, "projectId": project}),
            None => json!({"path": format!("mods/{file}"), "sha1": sha1, "cfp": cfp}),
        })
        .collect();
    Ok(Some(json!({"name": name, "minecraft": minecraft, "loader": loader, "files": files})))
}

/// «Путеводитель»: книга квестов сборки (FTB Quests / BetterQuesting) или `null` — тогда сайт строит по цепочкам.
#[tauri::command]
async fn guide_quests(core: Core_<'_>, slug: String) -> Res<Option<Value>> {
    let core = core.inner().clone();
    blocking(move || Ok(guide::quests(&library::instance_dir(&core.layout()?, &slug)?))).await
}

/// «Путеводитель»: прогресс из мира, в котором играли последним (локально, мир на сайт не уходит).
#[tauri::command]
async fn guide_progress(core: Core_<'_>, slug: String) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || Ok(guide::progress(&library::instance_dir(&core.layout()?, &slug)?))).await
}

/// «Путеводитель»: положить в сборку (`.vorda/guide.json`) для «Что дальше?» в игре без сети.
#[tauri::command]
async fn guide_save(core: Core_<'_>, slug: String, key: String, guide: Value) -> Res<()> {
    let core = core.inner().clone();
    blocking(move || guide::save(&library::instance_dir(&core.layout()?, &slug)?, &key, &guide)).await
}

/// «Смотреть друга»: игрок нажал «Начать показ» (`screen`, разрешение на один захват в течение 30 с) или
/// включил/выключил «Голосовой» (`mic`). Без этого WebView2 откажет в захвате окна и микрофоне.
#[tauri::command]
fn watch_arm(kind: String, on: bool) -> Res<()> {
    webperm::arm(&kind, on)
}

/// Мастерская: «Надеть»/покупка → образ во все сборки с VORDA Nexus (и при каждом их запуске).
#[tauri::command]
async fn wardrobe_sync(core: Core_<'_>, wardrobe: Value, owned: Value, skin_plus: Option<Value>) -> Res<Value> {
    let core = core.inner().clone();
    let (wardrobe, owned) = if rights::RIGHTS_KEYS.is_empty() {
        // Пока владелец не дал публичный ключ r1 — сверка с сайтом (аудит R2-6): что не куплено, в игру не попадёт.
        let (catalog, plan) = wardrobe_rights(&core.accounts).await.ok_or("Нет связи с сайтом VORDA — образ сохранится, когда появится интернет.")?;
        wardrobe::apply_rights(&wardrobe, &owned, &catalog, &plan)
    } else {
        // Токен прав: образ только из подтверждённого подписью сайта (R2-C4). Нет сети — последний сохранённый токен.
        let token = rights_token(&core.accounts, &core.profile).await;
        let uuid = core.players.selected().map(|a| a.uuid).unwrap_or_default();
        let verified = token.as_deref().and_then(|t| rights::verify(t, &uuid, util::time_ms() as i64, rights::RIGHTS_KEYS));
        match verified {
            Some(verified) => rights::apply(&wardrobe, &owned, Some(&verified),&free_items(&core.accounts).await),
            // Токена нет или он не прошёл (503 у cosmetics/rights) — запасная сверка с сайтом, как до токена.
            None => match wardrobe_rights(&core.accounts).await {
                Some((catalog, plan)) => wardrobe::apply_rights(&wardrobe, &owned, &catalog, &plan),
                None => rights::apply(&wardrobe, &owned, None, &free_items(&core.accounts).await),
            },
        }
    };
    blocking(move || {
        let written = wardrobe::sync(&core.layout()?, &core.profile, &wardrobe, &owned, skin_plus.as_ref())?;
        Ok(json!({"written": written}))
    })
    .await
}

/// Мастерская: образ, надетый в игре (мод сам пишет `config/vorda-wardrobe.json`), если он новее выбора в лаунчере —
/// `{wardrobe, at}` в формате файла мода, иначе `null`. Зовётся при выходе из игры и при открытии лаунчера.
#[tauri::command]
async fn wardrobe_from_game(core: Core_<'_>) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || {
        wardrobe::read_back(&core.profile, &wardrobe::nexus_packs(&core.layout()?))?;
        Ok(wardrobe::from_game(&core.profile))
    })
    .await
}

/// Токен прав: свежий с сайта (сохраняется в профиль) или последний сохранённый. Нет ни того ни другого — `None`.
pub(crate) async fn rights_token(accounts: &account::Accounts, profile: &Path) -> Option<String> {
    let fresh = tokio::time::timeout(std::time::Duration::from_secs(8), accounts.site_get("cosmetics/rights")).await;
    if let Ok(Ok(reply)) = fresh {
        if let Some(token) = reply["token"].as_str() {
            if rights::write(profile, token).is_ok() {
                return Some(token.to_string());
            }
        }
    }
    rights::read(profile)
}

/// Бесплатные вещи каталога (для них токен не нужен). Нет сети — пусто.
async fn free_items(accounts: &account::Accounts) -> Vec<String> {
    match tokio::time::timeout(std::time::Duration::from_secs(8), accounts.site_get("cosmetics")).await {
        Ok(Ok(catalog)) => catalog["items"].as_array().into_iter().flatten().filter(|i| i["source"] == "free").filter_map(|i| i["id"].as_str().map(str::to_string)).collect(),
        _ => Vec::new(),
    }
}

/// Каталог Мастерской с отметками «куплено» и статус VORDA+ — от сайта, за 8 с. Нет входа или сети — `None`.
pub(crate) async fn wardrobe_rights(accounts: &account::Accounts) -> Option<(Value, Value)> {
    let fetch = async { (accounts.site_get("cosmetics").await, accounts.site_get("hosting/plan").await) };
    match tokio::time::timeout(std::time::Duration::from_secs(8), fetch).await {
        Ok((Ok(catalog), Ok(plan))) if catalog["items"].is_array() => Some((catalog, plan)),
        _ => None,
    }
}

// ---------- Кинолента (docs/features/clips.md) ----------

impl Core {
    fn clips(&self) -> Res<clips::store::Store> {
        if !clips::ENABLED {
            return Err(clips::OFF.into());
        }
        Ok(clips::store::Store::new(self.layout()?.root.join("moments")))
    }
}

#[tauri::command]
async fn clips_status(core: Core_<'_>) -> Res<clips::Status> {
    let core = core.inner().clone();
    blocking(move || Ok(clips::status(&core.profile, &core.clips()?))).await
}

/// Галерея: переносит новые моменты из сборок, держит лимит места, отдаёт карточки (новые сверху).
#[tauri::command]
async fn clips_list(core: Core_<'_>) -> Res<Vec<clips::store::Item>> {
    let core = core.inner().clone();
    blocking(move || {
        let store = core.clips()?;
        store.import(&core.layout()?.instances());
        let limit = clips::Settings::load(&core.profile).limit_mb as u64 * 1024 * 1024;
        store.enforce(limit, util::time_ms());
        Ok(store.list())
    })
    .await
}

#[tauri::command]
async fn clips_settings(core: Core_<'_>, patch: Option<Value>) -> Res<clips::Settings> {
    if !clips::ENABLED {
        return Err(clips::OFF.into());
    }
    let core = core.inner().clone();
    blocking(move || match patch {
        Some(p) => clips::Settings::patch(&core.profile, &p),
        None => Ok(clips::Settings::load(&core.profile)),
    })
    .await
}

/// Сборка ролика; прогресс — событие `vorda:clips:progress` `{id, progress}`.
#[tauri::command]
async fn clips_render(core: Core_<'_>, id: String, options: Option<clips::RenderRequest>) -> Res<clips::store::Item> {
    let core = core.inner().clone();
    blocking(move || {
        let store = core.clips()?;
        let emit = |p: f32| core.emit("vorda:clips:progress", json!({"id": id, "progress": p}));
        clips::render(&core.profile, &store, &id, &options.unwrap_or_default(), &emit)
    })
    .await
}

#[tauri::command]
fn clips_cancel(id: String) -> bool {
    clips::ENABLED && clips::cancel_render(&id)
}

/// Превью (`thumb`) или готовый ролик (`video`) — байтами, интерфейс показывает их через Blob.
#[tauri::command]
async fn clips_media(core: Core_<'_>, id: String, kind: String) -> Res<tauri::ipc::Response> {
    let core = core.inner().clone();
    blocking(move || Ok(tauri::ipc::Response::new(clips::media(&core.clips()?, &id, &kind)?))).await
}

#[tauri::command]
async fn clips_export(core: Core_<'_>, id: String) -> Res<String> {
    let core = core.inner().clone();
    blocking(move || Ok(clips::export(&core.clips()?, &id, None)?.display().to_string())).await
}

#[tauri::command]
async fn clips_reveal(core: Core_<'_>, id: String) -> Res<()> {
    let core = core.inner().clone();
    blocking(move || clips::reveal(&core.clips()?, &id)).await
}

/// Музей: собранный ролик «Киноленты» → сайт (`POST museum/media`, site/lib/museum-hall.mjs). Файл читает ядро —
/// до 8 МБ не гоняем через интерфейс; постер (JPEG до 250 КБ) рисует интерфейс из кадра ролика.
#[tauri::command]
async fn clips_publish(core: Core_<'_>, id: String, title: String, visibility: String, poster: String, pack: Option<String>) -> Res<account::ApiReply> {
    if !museum::ENABLED {
        return Err("unknown command".into());
    }
    if !matches!(visibility.as_str(), "friends" | "all") || poster.len() > 350_000 {
        return Err("Проверь, кому показывать ролик.".into());
    }
    let c = core.inner().clone();
    let data = blocking(move || {
        let bytes = clips::media(&c.clips()?, &id, "video").map_err(|_| "Сначала собери ролик.".to_string())?;
        if bytes.len() > 8_000_000 {
            return Err("Ролик больше 8 МБ — собери его покороче или в 720p.".to_string());
        }
        Ok(museum::base64(&bytes))
    })
    .await?;
    let body = json!({"kind": "clip", "data": data, "poster": poster, "title": title, "visibility": visibility, "pack": pack});
    core.accounts.api("POST", "museum/media", Some(body)).await
}

#[tauri::command]
async fn clips_copy(core: Core_<'_>, id: String) -> Res<()> {
    let core = core.inner().clone();
    blocking(move || clips::copy_to_clipboard(&core.clips()?, &id)).await
}

#[tauri::command]
async fn clips_delete(core: Core_<'_>, id: String) -> Res<()> {
    let core = core.inner().clone();
    blocking(move || core.clips()?.delete(&id)).await
}

#[tauri::command]
async fn clips_pin(core: Core_<'_>, id: String, pinned: bool) -> Res<()> {
    let core = core.inner().clone();
    blocking(move || core.clips()?.pin(&id, pinned)).await
}

#[tauri::command]
fn deep_link_pending(core: Core_<'_>) -> Option<Value> {
    core.deep_link.lock().ok().and_then(|mut d| d.take())
}

/// «Приведи друга» (07.12): код друга из ссылки скачивания, который оставил установщик (installer/src/source.rs).
/// Интерфейс спрашивает после входа и применяет его сам (POST referrals, via: install).
#[tauri::command]
fn referral_pending(app: tauri::AppHandle) -> Option<String> {
    take_pending_ref(&app_dir(&app, AppDir::Config).ok()?, util::time_ms())
}

#[tauri::command]
fn download_status() -> Value {
    json!({"viaMirror": net::mirror_used(), "lastFailure": net::last_failure()})
}

/// `vorda://pack/<id>`, `vorda://invite/<code>`, `vorda://join/<host:port>`, `vorda://link/<code>`.
pub fn parse_deep_link(raw: &str) -> Option<Value> {
    if raw.len() > 512 || raw.contains("..") || raw.contains('%') {
        return None;
    }
    let url = url::Url::parse(raw).ok()?;
    if url.scheme() != "vorda" {
        return None;
    }
    let kind = url.host_str()?.to_ascii_lowercase();
    let value = url.path().trim_matches('/').to_string();
    let token = |max: usize| (1..=max).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
    match kind.as_str() {
        "pack" if token(120) => Some(json!({"kind": "pack", "id": value})),
        "invite" if token(64) => Some(json!({"kind": "invite", "code": value})),
        "link" if token(64) => Some(json!({"kind": "link", "code": value})),
        // 1.6: ссылка на сборку друга (playvorda.ru/p/<код> открывает лаунчер так) — ровно 22 знака [A-Za-z0-9_-].
        "share" if value.len() == 22 && value.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)) => Some(json!({"kind": "share", "code": value})),
        // 07.12 Витрина: playvorda.ru/m/<id> → «Открыть в лаунчере» — работа Музея (id 22 знака, как у share).
        "museum" if value.len() == 22 && value.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)) => Some(json!({"kind": "museum", "id": value})),
        "join" => library::parse_server(&value).map(|(h, p)| json!({"kind": "join", "server": format!("{h}:{p}")})),
        // 04.12: «Проверка VORDA» (selftest.rs) — файл VORDA-Проверка.cmd открывает её этой ссылкой; /guest — второй ПК.
        "selftest" if value.is_empty() || value == "guest" => Some(json!({"kind": "selftest", "guest": value == "guest"})),
        // 04.12: «VORDA Съёмка» (filming.rs) — файл VORDA-Съёмка.cmd; /friend — второй ПК (VORDA-Съёмка-друг.cmd).
        "filming" if value.is_empty() || value == "friend" => Some(json!({"kind": "filming", "friend": value == "friend"})),
        // 07.12 «Приведи друга»: playvorda.ru/r/<код> → «Уже есть VORDA — открыть»; код как у сайта — 3–16 знаков A–Z/0–9.
        "ref" if (3..=16).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_alphanumeric()) => Some(json!({"kind": "ref", "code": value.to_ascii_uppercase()})),
        // Панель «Подарок» (друзья) и вкладка «Контент-мейкер» — со страницы playvorda.ru/creators.
        "gift" if value.is_empty() || value == "creators" => Some(json!({"kind": "gift", "tab": if value.is_empty() { "friends" } else { "creators" }})),
        _ => None,
    }
}

fn handle_links(core: &Arc<Core>, urls: impl IntoIterator<Item = String>) {
    for url in urls {
        if let Some(link) = parse_deep_link(&url) {
            if let Ok(mut slot) = core.deep_link.lock() {
                *slot = Some(link.clone());
            }
            core.emit("vorda:deep-link", link);
            if let Some(window) = core.window() {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }
    }
}

/// «Приглашение по ссылке»: установщик кладёт `pending-invite.json` (`{schema:1, code, createdAt}`), если игрок закрыл его
/// и открыл VORDA ярлыком. Файл удаляется в любом случае (приглашение одноразовое); принимается, только если он
/// не больше 4 КБ, schema = 1, код верный и не старше 48 ч. Ссылка из аргументов с тем же кодом важнее.
fn take_pending_invite(config: &Path, from_args: Option<&str>, now_ms: u64) -> Option<Value> {
    let path = config.join("pending-invite.json");
    let value = util::read_json::<Value>(&path, 4096).ok().flatten();
    let _ = std::fs::remove_file(&path);
    let value = value?;
    if value["schema"] != 1 {
        return None;
    }
    let code = value["code"].as_str().filter(|c| account::valid_invite_code(c))?;
    let created = value["createdAt"].as_u64()?;
    let fresh = created <= now_ms + 5 * 60_000 && now_ms.saturating_sub(created) <= 48 * 3600 * 1000;
    (fresh && from_args != Some(code)).then(|| json!({"kind": "invite", "code": code}))
}

/// Код друга от установщика: `pending-ref.json` (`{schema:1, code, createdAt}`). Одноразовый — файл удаляется всегда;
/// принимается, если он не больше 4 КБ, код верный и файл не старше 14 дней (столько сайт ждёт код после регистрации).
fn take_pending_ref(config: &Path, now_ms: u64) -> Option<String> {
    let path = config.join("pending-ref.json");
    let value = util::read_json::<Value>(&path, 4096).ok().flatten();
    let _ = std::fs::remove_file(&path);
    let value = value?;
    if value["schema"] != 1 {
        return None;
    }
    let code = value["code"].as_str().filter(|c| (3..=16).contains(&c.len()) && c.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()))?;
    let created = value["createdAt"].as_u64()?;
    (created <= now_ms + 5 * 60_000 && now_ms.saturating_sub(created) <= 14 * 86_400_000).then(|| code.to_string())
}

/// Установщик пишет выбранный диск в `%APPDATA%\ru.playvorda.launcher\game-storage.json` (`{"root": …}`).
/// Принимаем его, только если у игрока ещё нет данных старого лаунчера и выбранного пути.
fn adopt_installer_storage(profile: &Path, config: &Path) {
    let Ok(Some(value)) = util::read_json::<Value>(&config.join("game-storage.json"), 16 * 1024) else { return };
    let Some(root) = value["root"].as_str().map(PathBuf::from).filter(|r| r.is_absolute()) else { return };
    let Ok(info) = storage::info(profile) else { return };
    if !info.needs_choice {
        return;
    }
    if std::fs::create_dir_all(&root).is_err() || std::fs::create_dir_all(profile).is_err() {
        return;
    }
    if let Ok(canonical) = std::fs::canonicalize(&root) {
        let text = canonical.to_string_lossy().trim_start_matches(r"\\?\").to_string();
        let _ = util::write_json(&profile.join("game-storage.json"), &json!({"root": text}));
    }
}

/// Папки данных нового лаунчера. Только через этот помощник: в отладке с `VORDA_TEST_HOME` они внутри тестовой папки.
#[derive(Clone, Copy)]
enum AppDir {
    Data,
    Local,
    Config,
}

fn app_dir<R: tauri::Runtime, M: Manager<R>>(app: &M, d: AppDir) -> tauri::Result<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(home) = test_home() {
        return Ok(home.join(match d {
            AppDir::Data => "data",
            AppDir::Local => "local",
            AppDir::Config => "config",
        }));
    }
    let p = app.path();
    match d {
        AppDir::Data => p.app_data_dir(),
        AppDir::Local => p.app_local_data_dir(),
        AppDir::Config => p.app_config_dir(),
    }
}

/// Отладка «Студии вдвоём» на одном ПК (08.12): `VORDA_TEST_HOME=<папка>` — ещё одна копия лаунчера со своими данными
/// (data, local, config, профиль игры, WebView2), без single-instance, реестра vorda://, автообновления и статистики.
/// В release этого кода нет. Папка внутри настоящих %APPDATA% / %LOCALAPPDATA% — паника: писали бы в данные владельца.
#[cfg(debug_assertions)]
fn test_home() -> Option<PathBuf> {
    static HOME: OnceLock<Option<PathBuf>> = OnceLock::new();
    HOME.get_or_init(|| {
        let home = PathBuf::from(std::env::var_os("VORDA_TEST_HOME").filter(|v| !v.is_empty())?);
        assert!(home.is_absolute(), "VORDA_TEST_HOME: нужен полный путь, а не «{}»", home.display());
        std::fs::create_dir_all(&home).unwrap_or_else(|e| panic!("VORDA_TEST_HOME: не создать {}: {e}", home.display()));
        let real = |p: &Path| std::fs::canonicalize(p).ok().map(|c| PathBuf::from(c.to_string_lossy().trim_start_matches(r"\\?\").to_string()));
        let home = real(&home).expect("VORDA_TEST_HOME: папка недоступна");
        for var in ["APPDATA", "LOCALAPPDATA"] {
            if let Some(owner) = std::env::var_os(var).map(PathBuf::from).and_then(|p| real(&p)) {
                let inside = home.to_string_lossy().to_lowercase().starts_with(&owner.to_string_lossy().to_lowercase());
                assert!(!inside, "VORDA_TEST_HOME ({}) внутри %{var}% владельца ({}): тестовая копия писала бы в его настоящие данные. Возьми папку вне AppData.", home.display(), owner.display());
            }
        }
        Some(home)
    })
    .clone()
}

fn test_mode() -> bool {
    #[cfg(debug_assertions)]
    return test_home().is_some();
    #[cfg(not(debug_assertions))]
    false
}

pub fn run() {
    // VORDA_TEST_HOME (только отладка): проверить папку до всего остального; профиль игры и Known Folders дочерних
    // процессов — туда же (platform::paths::profile читает APPDATA)
    #[cfg(debug_assertions)]
    if let Some(home) = test_home() {
        std::env::set_var("APPDATA", home.join("appdata"));
        std::env::set_var("LOCALAPPDATA", home.join("localappdata"));
        std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", home.join("webview"));
        eprintln!("VORDA_TEST_HOME: {}", home.display());
    }
    // 30.11: текущая папка — не app (ярлык ставит её рабочей): иначе её наследуют помощники WebView2 и установщик,
    // и автообновление не может заменить папку («файл лаунчера ещё занят»). Корень установки или временная папка.
    let _ = std::env::set_current_dir(updater::install_root().unwrap_or_else(std::env::temp_dir));
    let autostart = std::env::args().any(|a| a == "--autostart");
    let builder = tauri::Builder::default();
    // вторая копия для теста (VORDA_TEST_HOME) не должна отдавать фокус первой и закрываться
    let builder = if test_mode() { builder } else { builder.plugin(tauri_plugin_single_instance::init(|app, argv, _| {
            if let Some(core) = app.try_state::<Arc<Core>>() {
                handle_links(core.inner(), argv.into_iter().filter(|a| a.starts_with("vorda://")));
                if let Some(window) = core.window() {
                    let _ = window.unminimize();
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        })) };
    builder
        .plugin(tauri_plugin_deep_link::init())
        .setup(move |app| {
            use tauri_plugin_deep_link::DeepLinkExt;
            // Windows: %APPDATA%\VORDA Launcher Lab (общий со старым лаунчером); Linux: $XDG_DATA_HOME/VORDA Launcher Lab.
            let profile = platform::paths::profile()?;
            let data = app_dir(app.handle(), AppDir::Data)?;
            let local = app_dir(app.handle(), AppDir::Local)?;
            std::fs::create_dir_all(&data)?;
            // Временные папки установщика (профиль WebView2): он сам их не удаляет — без скрытых команд (Защитник, 27.11).
            {
                let file = data.join(leftovers::FILE);
                std::thread::spawn(move || leftovers::clean(&file, &std::env::temp_dir()));
            }
            let config = app_dir(app.handle(), AppDir::Config)?;
            adopt_installer_storage(&profile, &config);
            let prefs = prefs::Store::new(data.join("preferences.json"));
            let current = prefs.get();
            let catalog = Arc::new(Catalog::new(local.join("catalog")));
            if let Some(p) = [data.join("playbooks.json")].into_iter().chain(cfg!(debug_assertions).then(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("ai").join("playbooks.json"))).find(|p| p.is_file()) {
                if let Some(sigs) = crash::load_playbooks(&p) {
                    crash::set_playbooks(sigs);
                }
            }
            pulse::init(&data);
            // Анонимная статистика: номер установки, источник из установщика, открытие лаунчера (usage.rs).
            usage::init(&data, &config, current.usage_stats && !test_mode());
            let core = Arc::new(Core {
                accounts: Accounts::new(data.clone()),
                players: GameAccounts::new(data.clone(), Some(profile.clone())),
                game: game::Game::new(&profile),
                jobs: install::Jobs::default(),
                sleep: sleep::Sleep::new(current.sleep),
                storage_progress: Arc::new(Mutex::new(None)),
                deep_link: Mutex::new(None),
                app: OnceLock::new(),
                catalog,
                prefs,
                profile,
                data,
            });
            let _ = core.app.set(app.handle().clone());
            {
                let c = core.clone();
                core.accounts.set_notify(Arc::new(move |user, error| {
                    // Игровые аккаунты привязаны к аккаунту VORDA: выход или другой пользователь стирает привязки на ПК.
                    c.players.bind_owner(user.as_ref().map(|u| u.id.as_str()));
                    c.emit("vorda:account", json!({"user": user, "error": error}))
                }));
                if let Some(user) = core.accounts.cached_user() {
                    core.players.bind_owner(Some(&user.id));
                }
                let c = core.clone();
                core.players.set_notify(Arc::new(move |view, error| {
                    let mut value = serde_json::to_value(view).unwrap_or_default();
                    value["error"] = json!(error);
                    c.emit("vorda:game-accounts", value);
                }));
            }
            app.manage(core.clone());
            // Alt+V поверх игры (hotkey.rs): поднять окно VORDA поверх Minecraft или вернуть игру.
            {
                let c = core.clone();
                hotkey::start(Arc::new(move || {
                    let Some(w) = c.window() else { return };
                    let front = w.is_focused().unwrap_or(false) && w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(true);
                    if front {
                        let _ = w.set_always_on_top(false);
                        let _ = w.minimize();
                        c.emit("vorda:overlay", json!({"open": false}));
                    } else {
                        let _ = w.unminimize();
                        let _ = w.show();
                        let _ = w.set_always_on_top(true);
                        let _ = w.set_focus();
                        c.emit("vorda:overlay", json!({"open": true}));
                    }
                }));
            }

            // Каталог: кэш сразу, свежий — в фоне, если устарел.
            {
                let c = core.clone();
                tauri::async_runtime::spawn(async move {
                    let cat = c.catalog.clone();
                    let _ = tauri::async_runtime::spawn_blocking(move || cat.load_cache()).await;
                    c.emit("vorda:catalog-updated", c.catalog.status());
                    if c.catalog.stale() {
                        refresh_catalog(c);
                    }
                });
            }

            // Автообновление (владелец 27.11): через минуту после старта и раз в 6 ч; готово — vorda:update.
            {
                let c = core.clone();
                tauri::async_runtime::spawn(async move {
                    if test_mode() {
                        return;
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(20)).await;
                    loop {
                        if let Ok(layout) = c.layout() {
                            let st = updater::check(&layout.root.join("cache"), false).await;
                            if st.ready {
                                c.emit("vorda:update", st);
                                break;
                            }
                        }
                        // 29.11: раз в час (было 6 ч) — выпуск доходит до игроков в тот же день
                        tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
                    }
                });
            }

            // Окно.
            let (w, h) = current.window_size.split_once('x').and_then(|(w, h)| Some((w.parse::<f64>().ok()?, h.parse::<f64>().ok()?))).unwrap_or((1390.0, 930.0));
            let mut builder = tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::default())
                .title("VORDA")
                .decorations(false)
                .inner_size(w, h)
                .min_inner_size(1100.0, 680.0)
                .background_color(tauri::window::Color(6, 7, 10, 255))
                .center()
                .visible(!autostart);
            #[cfg(debug_assertions)]
            if let Some(home) = test_home() {
                builder = builder.data_directory(home.join("webview"));
            }
            if let Ok(Some(monitor)) = app.primary_monitor() {
                let work = monitor.work_area().size.to_logical::<f64>(monitor.scale_factor());
                if w > work.width || h > work.height {
                    builder = builder.inner_size(w.min(work.width), h.min(work.height)).min_inner_size(1100f64.min(work.width), 680f64.min(work.height));
                }
            }
            let window = builder
                .on_navigation(|url| {
                    let packaged = matches!((url.scheme(), url.host_str()), ("http", Some("tauri.localhost")) | ("tauri", Some("localhost")));
                    let dev = cfg!(debug_assertions) && url.scheme() == "http" && url.host_str() == Some("127.0.0.1") && url.port() == Some(1420);
                    packaged || dev
                })
                .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
                .build()?;
            if autostart {
                let _ = window.minimize();
                let _ = window.show();
            }
            // Захват экрана и микрофон — только по нажатию игрока и только для своей страницы («Смотреть друга»).
            webperm::attach(&window);
            // Голосовой: команды из игры (мост call) → интерфейсу (voice.rs).
            voice::attach(app.handle().clone());
            core.sleep.attach(window.clone());
            let events = core.clone();
            let watched = window.clone();
            window.on_window_event(move |event| match event {
                tauri::WindowEvent::Focused(focused) => {
                    events.sleep.on_focus(*focused);
                    let _ = watched.emit("vorda:window", json!({"focused": focused, "minimized": watched.is_minimized().unwrap_or(false), "maximized": watched.is_maximized().unwrap_or(false)}));
                }
                tauri::WindowEvent::Resized(_) => {
                    let minimized = watched.is_minimized().unwrap_or(false);
                    events.sleep.on_minimized(minimized);
                    let _ = watched.emit("vorda:window", json!({"focused": watched.is_focused().unwrap_or(false), "minimized": minimized, "maximized": watched.is_maximized().unwrap_or(false)}));
                }
                _ => {}
            });

            // Ссылки vorda:// — при первом запуске и пока лаунчер открыт.
            #[cfg(any(windows, target_os = "linux"))]
            if !test_mode() {
                let _ = app.deep_link().register_all();
            }
            if let Ok(Some(urls)) = app.deep_link().get_current() {
                handle_links(&core, urls.into_iter().map(|u| u.to_string()));
            }
            handle_links(&core, std::env::args().filter(|a| a.starts_with("vorda://")));
            // Проверка VORDA: служебные сборки, оставшиеся от сбоя лаунчера во время проверки (selftest.rs).
            if let Ok(layout) = core.layout() {
                std::thread::spawn(move || selftest::cleanup(&layout.instances()));
            }
            // Приглашение от установщика (если ссылки в аргументах не было).
            if let Ok(config) = app_dir(app.handle(), AppDir::Config) {
                let from_args = core.deep_link.lock().ok().and_then(|d| d.as_ref().filter(|l| l["kind"] == "invite").and_then(|l| l["code"].as_str().map(str::to_string)));
                if let Some(link) = take_pending_invite(&config, from_args.as_deref(), util::time_ms()) {
                    if let Ok(mut slot) = core.deep_link.lock() {
                        slot.get_or_insert(link);
                    }
                }
            }
            let c = core.clone();
            app.deep_link().on_open_url(move |event| handle_links(&c, event.urls().into_iter().map(|u| u.to_string())));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            window_action, set_window_size, set_fullscreen, system_info, app_info, open_external, sleep_state, set_idle, sleep_now,
            read_preferences, save_preferences, reset_preferences,
            storage_info, storage_choose, storage_move,
            catalog_status, catalog_refresh, catalog_query, catalog_get, catalog_recommend,
            invite_notify, library_list, library_get, library_settings, library_save_settings, library_rename, library_delete, library_create,
            minecraft_versions, loader_versions, open_folder, worlds_list, hosting_world_pack, hosting_world_chunk, hosting_world_drop, cloud_world_local, cloud_world_sync, cloud_world_restore, museum_world_install, museum_world_preview, museum_world_view,
            install_pack, install_cancel, installs_list,
            migrate_scan, migrate_inspect, migrate_pick_folder, migrate_start, migrate_status, migrate_cancel, migrate_discard,
            game_launch, game_cancel, game_stop, game_join_running, game_state, company_list, company_state, company_create, company_leave, company_continue, memory_plan, memory_preview, opengl_check, app_check_update, app_update_restart, loader_version_list, library_set_loader,
            tuning_profiles, tuning_apply, tuning_restore,
            pack_verify, pack_repair, pack_duplicate, snapshots_list, snapshot_create, snapshot_restore, snapshot_delete,
            content_list, content_toggle, content_check, content_remove, content_add_files, content_install, content_verify, pack_optimize, pack_optimize_undo, pack_fix_plan_apply, pack_fix_plan_check, pack_fix_undo,
            crash_last, crash_analyze, crash_report_payload, crash_fix, crash_undo, logs_read,
            account_get, account_login, account_register, account_register_confirm, account_register_resend, account_pending,
            account_device_start, account_device_cancel, account_logout, vorda_api, genesis_install, app_update_result,
            game_accounts, game_account_add_offline, game_account_microsoft_start, game_account_microsoft_cancel, game_account_elyby_login, game_account_select, game_account_remove,
            link_state, link_open_world, link_set_default, link_set_pack, link_auto_open, pack_identity, nexus_status, nexus_enable, nexus_choice, wardrobe_sync, wardrobe_from_game, watch_arm, link_direct_status, party_current, party_create, party_invite, party_add_members, party_start, party_leave, pack_share_recipe, pack_invite_recipe, pack_ref, challenge_start, challenge_current, trial_start, trial_current, vorda_server_play, vorda_server_ping, quest_start, quest_current, guide_quests, guide_progress, guide_save, boost_status, boost_set, boost_report, boost_undo, boost_bench, boost_bench_cancel, watch_overlay, watch_game_fps, watch_device, watch_keep_awake, labs_get, pulse_status, pulse_apply, pulse_undo, pulse_dismiss, deep_link_pending, referral_pending,
            selftest::selftest_status, selftest::selftest_start, selftest::selftest_cancel, selftest::selftest_skip, selftest::selftest_voice, selftest::selftest_guest, selftest::selftest_report, selftest::selftest_open_report, selftest::selftest_send, selftest::selftest_clear,
            filming::filming_start, filming::filming_status, filming::filming_cancel, filming::filming_dress, filming::filming_dressed,
            clips_status, clips_list, clips_settings, clips_render, clips_cancel, clips_media, clips_export, clips_reveal, clips_copy, clips_delete, clips_pin,
            download_status,
            content_catalog::catalog_search, content_catalog::catalog_project, content_catalog::catalog_sets, content_catalog::catalog_target,
            optifine::optifine_versions, optifine::optifine_info, optifine::optifine_set, play_link::pack_extras, play_link::pack_extras_apply,
            content_catalog::catalog_plan, content_catalog::catalog_build, content_catalog::pack_replicate, pack_mods, content_catalog::catalog_build_cancel, content_catalog::server_cores_list, content_catalog::catalog_addons, content_catalog::catalog_featured,
            museum::museum_local_list, museum::museum_local_read, museum::museum_local_rename, museum::museum_local_delete, museum::museum_textures,
            museum_schem::museum_export_schem, shots::shots_list, shots::shots_read, shots::shots_reveal, clips_publish, voice::voice_overlay,
            // Студия: publish
            studio_publish::commands::studio_publish_overview, studio_publish::commands::studio_publish_save, studio_publish::commands::studio_publish_diagnose, studio_publish::commands::studio_publish_trial_finish, studio_publish::commands::studio_publish_menu_file, studio_publish::commands::studio_publish_release, studio_publish::commands::studio_publish_rollback, studio_publish::commands::studio_publish_compare, studio_publish::commands::studio_publish_export_plan, studio_publish::commands::studio_publish_export, studio_publish::commands::studio_publish_submission, studio_publish::commands::studio_publish_page, studio_publish::commands::studio_publish_open_out, studio_publish::commands::studio_publish_stats, studio_publish::commands::studio_publish_first_run_preview,
            // Студия: world
            studio_world::studio_world_get, studio_world::studio_world_pick, studio_world::studio_world_preview, studio_world::studio_world_save, studio_world::studio_world_play, studio_world::studio_world_undo, studio_world::studio_world_remove,
            // Студия: translate
            studio_translate::commands::studio_translate_scan, studio_translate::commands::studio_translate_summary, studio_translate::commands::studio_translate_rows, studio_translate::commands::studio_translate_edit, studio_translate::commands::studio_translate_run, studio_translate::commands::studio_translate_status, studio_translate::commands::studio_translate_cancel, studio_translate::commands::studio_translate_apply, studio_translate::commands::studio_translate_undo,
            // Студия: recipes
            studio_recipes::studio_recipes_overview, studio_recipes::studio_recipes_query, studio_recipes::studio_recipes_icons, studio_recipes::studio_recipes_draft, studio_recipes::studio_recipes_apply, studio_recipes::studio_recipes_undo,
            // Студия: quests
            studio_quests::studio_quests_load, studio_quests::studio_quests_save, studio_quests::studio_quests_create, studio_quests::studio_quests_undo, studio_quests::studio_quests_items, studio_quests::studio_quests_icons, studio_quests::studio_quests_names, studio_quests::studio_quests_draft, studio_quests::studio_quests_adv_save, studio_quests::studio_quests_registry, studio_quests::studio_quests_icon_put,
            // Студия вдвоём
            studio_duo::commands::studio_duo_begin, studio_duo::commands::studio_duo_snapshot, studio_duo::commands::studio_duo_adopt, studio_duo::commands::studio_duo_local, studio_duo::commands::studio_duo_host_receive, studio_duo::commands::studio_duo_guest_receive, studio_duo::commands::studio_duo_resolve, studio_duo::commands::studio_duo_journal, studio_duo::commands::studio_duo_undo_op, studio_duo::commands::studio_duo_file_put, studio_duo::commands::studio_duo_file_get,
        ])
        .build(tauri::generate_context!())
        .expect("Не удалось запустить VORDA Launcher")
        .run(|_, event| {
            // Обновление скачано, а «Перезапустить» не нажали — ставится при закрытии лаунчера (без запуска).
            if let tauri::RunEvent::Exit = event {
                updater::start_installer(false);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wallet_event_is_in_vords_not_kopecks() {
        // Баг владельца 27.11 (п. 8): после «Оплатить» шапка показывала копейки (×100), потом «откатывалась».
        let data = json!({"balance": {"total": 25_050, "paid": 20_000, "bonus": 5_050}});
        assert_eq!(wallet_event(Some((200, &data))), json!({"balance": 250}));
        assert_eq!(wallet_event(Some((500, &data))), json!({"balance": null}), "ошибка сайта — интерфейс перечитает сам");
        assert_eq!(wallet_event(None), json!({"balance": null}));
        assert_eq!(wallet_event(Some((200, &json!({"balance": {"total": -5}})))), json!({"balance": null}));
    }

    #[test]
    fn pending_ref_is_taken_once_and_checked() {
        let dir = tempfile::tempdir().unwrap();
        let now = 1_800_000_000_000u64;
        let put = |v: Value| std::fs::write(dir.path().join("pending-ref.json"), v.to_string()).unwrap();
        put(json!({"schema": 1, "code": "P2RFL9", "createdAt": now - 86_400_000}));
        assert_eq!(take_pending_ref(dir.path(), now).as_deref(), Some("P2RFL9"));
        assert!(!dir.path().join("pending-ref.json").exists(), "одноразовый — файл удалён");
        assert_eq!(take_pending_ref(dir.path(), now), None);
        for bad in [
            json!({"schema": 1, "code": "P2RFL9", "createdAt": now - 15 * 86_400_000}),
            json!({"schema": 1, "code": "p2rfl9", "createdAt": now}),
            json!({"schema": 1, "code": "../x", "createdAt": now}),
            json!({"schema": 2, "code": "P2RFL9", "createdAt": now}),
            json!({"schema": 1, "code": "P2RFL9", "createdAt": now + 3_600_000}),
        ] {
            put(bad.clone());
            assert_eq!(take_pending_ref(dir.path(), now), None, "{bad}");
            assert!(!dir.path().join("pending-ref.json").exists());
        }
    }

    #[test]
    fn pending_invite_is_taken_once_and_checked() {
        let dir = tempfile::tempdir().unwrap();
        let now = 1_763_600_000_000u64;
        let put = |v: Value| std::fs::write(dir.path().join("pending-invite.json"), v.to_string()).unwrap();
        put(json!({"schema": 1, "code": "Kx7Pq2mWa9", "source": "installer", "createdAt": now - 3_600_000}));
        assert_eq!(take_pending_invite(dir.path(), None, now), Some(json!({"kind": "invite", "code": "Kx7Pq2mWa9"})));
        assert!(!dir.path().join("pending-invite.json").exists(), "одноразовое — файл удалён");
        // Тот же код уже пришёл ссылкой — файл просто убираем.
        put(json!({"schema": 1, "code": "Kx7Pq2mWa9", "createdAt": now}));
        assert_eq!(take_pending_invite(dir.path(), Some("Kx7Pq2mWa9"), now), None);
        assert!(!dir.path().join("pending-invite.json").exists());
        for bad in [
            json!({"schema": 2, "code": "Kx7Pq2mWa9", "createdAt": now}),
            json!({"schema": 1, "code": "Kx7Pq2mWa0", "createdAt": now}),
            json!({"schema": 1, "code": "Kx7Pq2mWa9", "createdAt": now - 49 * 3_600_000}),
        ] {
            put(bad.clone());
            assert_eq!(take_pending_invite(dir.path(), None, now), None, "{bad}");
            assert!(!dir.path().join("pending-invite.json").exists());
        }
    }

    #[test]
    fn presence_hides_activity_when_sharing_is_off() {
        let mut body = json!({"status": "playing", "pack": "Aeronautics", "world": "Мой мир", "server": "mc.example.com", "slug": "x", "linkGuests": "licensed"});
        strip_activity(&mut body);
        assert_eq!(body, json!({"status": "playing", "hidden": true, "linkGuests": "licensed"}));
    }

    #[test]
    fn preferences_round_trip_every_field() {
        let dir = tempfile::tempdir().unwrap();
        let store = prefs::Store::new(dir.path().join("p.json"));
        let all = prefs::Preferences {
            memory_mode: "manual".into(), memory_mb: 6144, java_mode: "custom".into(),
            java_path: (if cfg!(windows) { r"C:\Java\bin\javaw.exe" } else { "/usr/lib/jvm/java-21/bin/java" }).into(),
            jvm_args: "-XX:+UseZGC".into(), game_tuning: "weak".into(), minimize_on_launch: false, vorda_mod: false, auto_russian: false,
            auto_open_world: true, link_default: false, accent: "frost".into(), graphics: "lite".into(), motion: "reduced".into(),
            window_size: "1920x1080".into(), key_hints: false, clock: false, card_effects: false, sounds: false, sound_volume: 12,
            music: false, music_volume: 34, do_not_disturb: true, sleep: false, share_activity: false, usage_stats: true,
            beta_channel: true, onboarding_done: true, favorite_themes: vec!["rpg".into(), "cozy".into()], last_played: "pack-1".into(),
            game_window: "fullscreen".into(), game_width: 1920, game_height: 1080, boost: true, discrete_gpu: false,
        };
        let saved = store.patch(&serde_json::to_value(&all).unwrap()).unwrap();
        assert_eq!(saved, all);
        assert_eq!(prefs::Store::new(dir.path().join("p.json")).get(), all);
    }

    #[test]
    fn deep_links() {
        assert_eq!(parse_deep_link("vorda://pack/aeronautics").unwrap()["id"], "aeronautics");
        assert_eq!(parse_deep_link("vorda://join/playvorda.ru:25601").unwrap()["server"], "playvorda.ru:25601");
        assert_eq!(parse_deep_link("vorda://invite/AbC-12").unwrap()["kind"], "invite");
        assert_eq!(parse_deep_link("vorda://share/AbCdEfGhIjKlMnOpQr_-12").unwrap()["code"], "AbCdEfGhIjKlMnOpQr_-12");
        // 29.11: сборка CurseForge/Modrinth уходит другу целиком; вид шейдера — как ждёт сайт
        let m = |v: Value| v.as_object().cloned().unwrap();
        assert_eq!(share_catalog(&m(json!({"name":"All the Mods","source":"curseforge","projectId":"925200","fileId":5961034}))).unwrap(), json!({"kind":"catalog","name":"All the Mods","source":"curseforge","projectId":925200,"fileId":5961034}));
        assert_eq!(share_catalog(&m(json!({"name":"Fabulously Optimized","source":"modrinth","projectId":"1KVo5zza","versionId":"xYz12345"}))).unwrap()["fileId"], "xYz12345");
        assert!(share_catalog(&m(json!({"name":"Своя","source":"vorda-custom"}))).is_none());
        assert!(share_catalog(&m(json!({"source":"curseforge","projectId":"x"}))).is_none());
        assert!(share_catalog(&m(json!({"source":"modrinth","projectId":"../evil"}))).is_none());
        assert_eq!((share_kind(content::ContentKind::Shaderpacks), share_kind(content::ContentKind::Resourcepacks), share_kind(content::ContentKind::Mods)), ("shader", "resourcepack", "mod"));
        assert_eq!(parse_deep_link("vorda://ref/p2rfl9").unwrap(), json!({"kind": "ref", "code": "P2RFL9"}));
        assert_eq!(parse_deep_link("vorda://gift/creators").unwrap(), json!({"kind": "gift", "tab": "creators"}));
        assert_eq!(parse_deep_link("vorda://gift").unwrap()["tab"], "friends");
        assert_eq!(parse_deep_link("vorda://museum/AbCdEfGhIjKlMnOpQr_-12").unwrap(), json!({"kind": "museum", "id": "AbCdEfGhIjKlMnOpQr_-12"}));
        assert!(parse_deep_link("vorda://museum/short").is_none() && parse_deep_link("vorda://museum/AbCdEfGhIjKlMnOpQr.-12").is_none());
        for bad in ["vorda://ref/AB", "vorda://ref/ABCDEFGHIJKLMNOPQ", "vorda://ref/AB-12", "vorda://gift/evil"] {
            assert!(parse_deep_link(bad).is_none(), "{bad}");
        }
        for bad in ["https://pack/x", "vorda://pack/../x", "vorda://evil/x", "vorda://join/bad host", "vorda://pack/", "vorda://share/short", "vorda://share/AbCdEfGhIjKlMnOpQr.-12"] {
            assert!(parse_deep_link(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn installer_storage_is_adopted_only_on_a_fresh_profile() {
        let tmp = tempfile::tempdir().unwrap();
        let profile = tmp.path().join("profile");
        let config = tmp.path().join("config");
        std::fs::create_dir_all(&config).unwrap();
        let root = tmp.path().join("D").join("VORDA").join("data");
        std::fs::write(config.join("game-storage.json"), serde_json::to_vec(&json!({"schema": 1, "root": root, "source": "installer"})).unwrap()).unwrap();
        adopt_installer_storage(&profile, &config);
        let resolved = storage::resolve(&profile).unwrap();
        assert!(resolved.ends_with("data"), "{resolved:?}");
        // Старые данные в профиле важнее: выбор установщика не прячет их.
        let old = tmp.path().join("old");
        std::fs::create_dir_all(old.join("instances")).unwrap();
        adopt_installer_storage(&old, &config);
        assert_eq!(storage::resolve(&old).unwrap(), old);
    }
}
