//! Установка, обновление поверх и удаление.
//!
//! Обновление атомарно: новая версия распаковывается в `app.new`, затем папки меняются местами
//! (`app` → `app.old`, `app.new` → `app`). Сбой или отмена на любом шаге до обмена оставляют
//! прежнюю версию нетронутой. Папку `data` установщик не трогает никогда.

use crate::layout::{self, human_io, Env, Problem};
use crate::store::{self, GameStorage, Options, Record};
use crate::win;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use vorda_payload::Payload;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// prepare | extract | swap | storage | shortcuts | register | done
    pub phase: &'static str,
    pub label: &'static str,
    pub done: u64,
    pub total: u64,
    pub file: String,
}

fn step(phase: &'static str, label: &'static str, total: u64) -> Report {
    Report { phase, label, done: total, total, file: String::new() }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub exe: PathBuf,
    pub root: PathBuf,
    pub storage: GameStorage,
    pub updated_from: Option<String>,
    /// Некритичные сбои (например, ярлык не создался) — показываем, но установку не валим.
    pub warnings: Vec<String>,
}

pub fn app_running(names: &str) -> Problem {
    Problem::new(
        "app_running",
        "VORDA сейчас открыт",
        format!("Чтобы обновить файлы, лаунчер нужно закрыть. {names}"),
        Some(("closeApp", "Закрыть VORDA и продолжить")),
    )
}

fn payload_problem(error: vorda_payload::Error, root: &Path) -> Problem {
    match error {
        vorda_payload::Error::Cancelled => Problem::new("cancelled", "Установка отменена", "Ничего не изменилось: прежние файлы на месте.", None),
        vorda_payload::Error::Format(_) => Problem::new(
            "bad_payload",
            "Установщик повреждён",
            format!("{error} Файл мог не докачаться."),
            Some(("download", "Скачать установщик заново")),
        ),
        vorda_payload::Error::Io(io) if matches!(io.raw_os_error(), Some(112) | Some(39)) => {
            let free = win::free_space(root).map(|f| f.0).unwrap_or(0);
            Problem::no_space(&root.to_string_lossy()[..2], 0, free)
        }
        vorda_payload::Error::Io(io) if io.kind() == std::io::ErrorKind::PermissionDenied => Problem::no_access(root),
        vorda_payload::Error::Io(io) => Problem::io("Распаковка файлов", &io),
    }
}

/// Аудит безопасности R2-6: уже существующая папка, которую создал другой пользователь ПК, или ссылка (junction) на
/// чужую папку не годится — иначе он подменит vorda-launcher.exe или Java. Новая папка (её ещё нет) — годится.
/// install.json внутри ничего не доказывает: его можно подложить.
pub fn foreign_root(root: &Path) -> Option<Problem> {
    if fs::symlink_metadata(root).is_err() {
        return None;
    }
    let refuse = |why: &str| Some(Problem::new("foreign_folder", "Эта папка не подходит", format!("{why} Выберите другую папку."), Some(("pickFolder", "Выбрать другую папку"))));
    if win::is_reparse_point(root) {
        return refuse("Это ссылка на другую папку, а не обычная папка.");
    }
    match win::folder_security(root) {
        Ok(s) if !s.owner_ok => {
            crate::log(&format!("папка {} принадлежит {} — отказ", root.display(), s.owner));
            refuse("Папку создал другой пользователь этого компьютера — ставить в неё VORDA небезопасно.")
        }
        _ => None,
    }
}

/// Корень вне профиля (C:\VORDA, D:\VORDA, D:\Games\VORDA) закрывается от других пользователей ПК: полный доступ только
/// себе, SYSTEM и администраторам (аудит R2-6). Уже закрытый не трогаем — повторное наследование на большой папке долгое.
fn close_root(env: &Env, root: &Path) -> Result<(), Problem> {
    if layout::inside(root, &env.local_appdata) {
        return Ok(());
    }
    let mine = |me: &str, s: &win::FolderSecurity| s.protected && s.allowed.iter().all(|x| x == me || x == "S-1-5-18" || x == "S-1-5-32-544");
    if let (Ok(me), Ok(s)) = (win::my_sid(), win::folder_security(root)) {
        if mine(&me, &s) {
            return Ok(());
        }
    }
    win::lock_down(root).map_err(|e| Problem::io("Не удалось закрыть папку от других пользователей", &e))
}

/// Проверяем, что в папку реально можно писать (ACL, «Защищённые папки» Defender).
fn probe_writable(root: &Path) -> Result<(), Problem> {
    fs::create_dir_all(root).map_err(|e| match e.kind() {
        std::io::ErrorKind::PermissionDenied => Problem::no_access(root),
        _ => Problem::io("Не удалось создать папку", &e),
    })?;
    let probe = root.join(format!(".write-test-{}", std::process::id()));
    fs::write(&probe, b"ok").map_err(|_| Problem::no_access(root))?;
    let _ = fs::remove_file(probe);
    Ok(())
}

/// Замена по файлам (когда папку app не переименовать): каждый старый файл — в `aside` (переименование работает и для
/// занятых файлов), новый — на его место. Сбой посередине — всё, что уже уведено, возвращается обратно.
fn swap_files(staging: &Path, app: &Path, aside: &Path) -> std::io::Result<()> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if entry.file_type()?.is_dir() { walk(base, &path, out)? } else { out.push(path.strip_prefix(base).unwrap_or(&path).to_path_buf()) }
        }
        Ok(())
    }
    let mut old_files = Vec::new();
    walk(app, app, &mut old_files)?;
    let mut moved: Vec<PathBuf> = Vec::new();
    let undo = |moved: &[PathBuf]| for rel in moved.iter().rev() { let _ = fs::rename(aside.join(rel), app.join(rel)); };
    for rel in &old_files {
        let to = aside.join(rel);
        if let Some(parent) = to.parent() { fs::create_dir_all(parent)?; }
        if let Err(e) = fs::rename(app.join(rel), &to) { undo(&moved); return Err(e); }
        moved.push(rel.clone());
    }
    let mut new_files = Vec::new();
    walk(staging, staging, &mut new_files)?;
    for rel in &new_files {
        let to = app.join(rel);
        if let Some(parent) = to.parent() { fs::create_dir_all(parent)?; }
        if let Err(e) = fs::rename(staging.join(rel), &to) {
            for r in &new_files { let _ = fs::remove_file(app.join(r)); }
            undo(&moved);
            return Err(e);
        }
    }
    Ok(())
}

fn remove_dir(path: &Path) -> std::io::Result<()> {
    match fs::remove_dir_all(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// Ярлык наш, если ведёт внутрь корня установки (чужой «VORDA.lnk» не трогаем).
fn remove_shortcut_if_ours(lnk: &Path, root: &Path) {
    if let Some(target) = win::shortcut_target(lnk) {
        if layout::inside(&target, root) {
            let _ = fs::remove_file(lnk);
        }
    }
}

pub fn install(env: &Env, payload: &Payload, root: &Path, options: &Options, cancel: &AtomicBool, mut report: impl FnMut(Report)) -> Result<Outcome, Problem> {
    let manifest = &payload.manifest;
    report(step("prepare", "Готовим папку", 0));
    let before = store::existing_at(root).map(|e| e.version);
    let free = win::free_space(root).map(|f| f.0);
    let removable = false;
    let check = layout::check_root(env, root, manifest.total_size, free, removable);
    if let Some(problem) = check.problem {
        return Err(problem);
    }
    if let Some(problem) = foreign_root(root) {
        return Err(problem);
    }
    probe_writable(root)?;
    close_root(env, root)?;
    let app = layout::app_dir(root);
    if app.is_dir() {
        let running = win::processes_in(&app);
        if !running.is_empty() {
            return Err(app_running(""));
        }
    }

    // 1. Распаковка во временную папку рядом (тот же диск — значит, переименование мгновенное).
    let staging = root.join("app.new");
    remove_dir(&staging).map_err(|e| Problem::io("Не удалось очистить временную папку", &e))?;
    fs::create_dir_all(&staging).map_err(|e| Problem::io("Не удалось создать папку", &e))?;
    let label = if before.is_some() { "Обновляем файлы" } else { "Распаковываем файлы" };
    let extracted = payload.extract(&staging, |p| {
        report(Report { phase: "extract", label, done: p.done, total: p.total, file: p.file.to_string() });
        !cancel.load(Ordering::Relaxed)
    });
    if let Err(error) = extracted {
        let _ = remove_dir(&staging);
        return Err(payload_problem(error, root));
    }
    if cancel.load(Ordering::Relaxed) {
        let _ = remove_dir(&staging);
        return Err(payload_problem(vorda_payload::Error::Cancelled, root));
    }

    // 2. Обмен папок. Дальше отмены нет: всё быстрое.
    report(step("swap", "Заменяем старую версию", 1));
    let old = root.join("app.old");
    if remove_dir(&old).is_err() {
        // Остаток прошлого обновления держит антивирус — уводим его в сторону, удалим позже.
        let _ = fs::rename(&old, root.join(format!("app.old-{}", store::now_ms())));
    }
    let had_app = app.is_dir();
    let mut swapped_files = false;
    if had_app {
        if let Err(e) = fs::rename(&app, &old) {
            if !matches!(e.raw_os_error(), Some(5) | Some(32) | Some(33)) {
                let _ = remove_dir(&staging);
                return Err(Problem::io("Не удалось заменить старую версию", &e));
            }
            // 30.11: саму папку держат (чья-то текущая папка, антивирус), но файлы в ней можно переименовать — даже
            // запущенный exe. Старые файлы уводим в app.old-<время>, новые ставим на их место.
            if let Err(e) = swap_files(&staging, &app, &root.join(format!("app.old-{}", store::now_ms()))) {
                let _ = remove_dir(&staging);
                return Err(if matches!(e.raw_os_error(), Some(5) | Some(32) | Some(33)) { app_running("Какой-то файл лаунчера ещё занят.") } else { Problem::io("Не удалось заменить старую версию", &e) });
            }
            let _ = remove_dir(&staging);
            swapped_files = true;
        }
    }
    if swapped_files {
        // новые файлы уже на месте
    } else if let Err(e) = fs::rename(&staging, &app) {
        if had_app {
            let _ = fs::rename(&old, &app);
        }
        let _ = remove_dir(&staging);
        return Err(Problem::io("Не удалось поставить новую версию", &e));
    }
    let _ = remove_dir(&old);
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with("app.old-") {
                let _ = remove_dir(&entry.path());
            }
        }
    }

    // 3. Хранилище игровых данных.
    report(step("storage", "Подключаем папку для сборок и миров", 1));
    let storage = store::ensure_storage(env, root).map_err(|e| Problem::io("Не удалось подготовить папку данных", &e))?;

    // 4. Ярлыки и автозапуск.
    report(step("shortcuts", "Создаём ярлыки", 1));
    let exe = app.join(&manifest.app_exe);
    let mut warnings = Vec::new();
    for (wanted, lnk, place) in [(options.desktop, env.desktop_shortcut(), "на рабочем столе"), (options.start_menu, env.start_shortcut(), "в меню «Пуск»")] {
        if wanted {
            if let Err(e) = win::create_shortcut(&lnk, &exe, "", "Лаунчер Minecraft VORDA", layout::APP_ID) {
                crate::log(&format!("ярлык {}: {e}", lnk.display()));
                warnings.push(format!("Не получилось создать ярлык {place}. Лаунчер можно открыть из папки {}.", app.display()));
            }
        } else {
            remove_shortcut_if_ours(&lnk, root);
        }
    }
    let autostart = if options.autostart {
        win::reg_set_str(&env.run_key, &env.run_value, &format!("\"{}\" --autostart", exe.display()))
    } else {
        win::reg_delete_value(&env.run_key, &env.run_value)
    };
    if let Err(e) = autostart {
        crate::log(&format!("автозапуск: {e}"));
        warnings.push("Не получилось настроить автозапуск — включите его позже в настройках лаунчера.".into());
    }

    // 5. «Программы и компоненты» и запись об установке.
    report(step("register", "Регистрируем в Windows", 1));
    register(env, root, &exe, &manifest.version, manifest.total_size).map_err(|e| Problem::io("Не удалось записать данные в реестр", &e))?;
    let record = Record { schema: 1, version: manifest.version.clone(), app_exe: manifest.app_exe.clone(), options: options.clone(), installed_at: store::now_ms() };
    store::write_json(&root.join(layout::RECORD), &record).map_err(|e| Problem::io("Не удалось сохранить сведения об установке", &e))?;
    win::notify_shell();
    report(step("done", "Готово", 1));
    Ok(Outcome { exe, root: root.to_path_buf(), storage, updated_from: before, warnings })
}

fn register(env: &Env, root: &Path, exe: &Path, version: &str, size: u64) -> std::io::Result<()> {
    let key = &env.uninstall_key;
    let uninstaller = layout::app_dir(root).join(layout::UNINSTALLER);
    let date = {
        // YYYYMMDD без зависимостей от chrono.
        let days = (store::now_ms() / 86_400_000) as i64;
        let (y, m, d) = civil_from_days(days);
        format!("{y:04}{m:02}{d:02}")
    };
    win::reg_set_str(key, "DisplayName", layout::PRODUCT)?;
    win::reg_set_str(key, "DisplayVersion", version)?;
    win::reg_set_str(key, "Publisher", layout::PUBLISHER)?;
    win::reg_set_str(key, "DisplayIcon", &format!("{},0", exe.display()))?;
    win::reg_set_str(key, "InstallLocation", &root.to_string_lossy())?;
    win::reg_set_str(key, "UninstallString", &format!("\"{}\" --uninstall", uninstaller.display()))?;
    win::reg_set_str(key, "QuietUninstallString", &format!("\"{}\" --uninstall --silent", uninstaller.display()))?;
    win::reg_set_str(key, "URLInfoAbout", "https://playvorda.ru")?;
    win::reg_set_str(key, "HelpLink", "https://playvorda.ru")?;
    win::reg_set_str(key, "InstallDate", &date)?;
    win::reg_set_dword(key, "EstimatedSize", (size / 1024).min(u32::MAX as u64) as u32)?;
    win::reg_set_dword(key, "NoModify", 1)?;
    win::reg_set_dword(key, "NoRepair", 1)?;
    Ok(())
}

/// Дни от 1970-01-01 → (год, месяц, день). Алгоритм Говарда Хиннанта.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

// ───────────────────────── Удаление ─────────────────────────

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Removed {
    /// Где остались миры и сборки (если пользователь их сохранил).
    pub kept_data: Option<PathBuf>,
}

pub fn uninstall(env: &Env, root: &Path, keep_data: bool, mut report: impl FnMut(Report)) -> Result<Removed, Problem> {
    let app = layout::app_dir(root);
    report(step("prepare", "Проверяем, что VORDA закрыт", 0));
    if app.is_dir() && !win::processes_in(&app).is_empty() {
        return Err(app_running(""));
    }
    report(step("shortcuts", "Убираем ярлыки", 1));
    remove_shortcut_if_ours(&env.desktop_shortcut(), root);
    remove_shortcut_if_ours(&env.start_shortcut(), root);
    if win::reg_get_str(&env.run_key, &env.run_value).is_some_and(|v| layout::norm(Path::new(&v)).contains(&layout::norm(root))) {
        let _ = win::reg_delete_value(&env.run_key, &env.run_value);
    }

    report(step("files", "Удаляем программу", 1));
    for dir in [app.clone(), root.join("app.new"), root.join("app.old")] {
        remove_dir(&dir).map_err(|e| Problem::new("io", "Не получилось удалить файлы", format!("{}: {}", dir.display(), human_io(&e)), Some(("retry", "Попробовать ещё раз"))))?;
    }
    let _ = fs::remove_file(root.join(layout::RECORD));
    // Итог тихого обновления (ui.rs → write_update_result): после удаления он не нужен, папка остаётся пустой.
    let _ = fs::remove_file(root.join("update-result.json"));

    let storage = store::read_storage(env);
    let mut kept = None;
    if keep_data {
        kept = storage.map(|s| s.root).or_else(|| Some(layout::data_dir(root))).filter(|p| p.is_dir());
    } else {
        report(step("data", "Удаляем сборки и миры", 1));
        // Удаляем только папки с нашим маркером: путь из game-storage.json мог указать куда угодно.
        let mut candidates = vec![layout::data_dir(root)];
        if let Some(s) = storage {
            candidates.push(s.root);
        }
        let mut removed = Vec::new();
        for dir in candidates {
            if store::is_marked_storage(&dir) {
                remove_dir(&dir).map_err(|e| Problem::new("io", "Не получилось удалить данные", format!("{}: {}", dir.display(), human_io(&e)), Some(("retry", "Попробовать ещё раз"))))?;
                removed.push(dir);
            } else if dir.is_dir() {
                crate::log(&format!("папка данных без маркера, не удаляю: {}", dir.display()));
            }
        }
        let _ = fs::remove_file(env.storage_file());
        // Ядро скопировало путь в общий профиль; если он ведёт в стёртую папку — убираем и его,
        // иначе после переустановки лаунчер скажет «папка данных недоступна».
        let shared = env.shared_storage_file();
        let points_to_removed = fs::read(&shared)
            .ok()
            .and_then(|raw| serde_json::from_slice::<serde_json::Value>(&raw).ok())
            .and_then(|v| v["root"].as_str().map(PathBuf::from))
            .is_some_and(|r| removed.iter().any(|d| layout::norm(d) == layout::norm(&r)));
        if points_to_removed {
            let _ = fs::remove_file(&shared);
        }
        for dir in env.app_dirs() {
            let _ = remove_dir(&dir);
        }
    }
    // Корень удаляем, только если он опустел (там могли остаться файлы пользователя).
    let _ = fs::remove_dir(root);
    report(step("register", "Убираем запись из Windows", 1));
    let _ = win::reg_delete_tree(&env.uninstall_key);
    win::notify_shell();
    report(step("done", "Готово", 1));
    Ok(Removed { kept_data: kept })
}

/// Размер папки — для экрана удаления («Ваши миры и сборки: 12,4 ГБ»).
pub fn dir_size(path: &Path) -> u64 {
    let mut total = 0;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            match entry.file_type() {
                Ok(t) if t.is_dir() => stack.push(entry.path()),
                Ok(t) if t.is_file() => total += entry.metadata().map(|m| m.len()).unwrap_or(0),
                _ => {} // ссылки и точки соединения не обходим
            }
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    // Тесты пишут в одну тестовую ветку реестра — по очереди.
    static REG: Mutex<()> = Mutex::new(());

    fn payload(dir: &Path, version: &str, body: &[u8]) -> Vec<u8> {
        let exe = dir.join(format!("exe-{version}"));
        fs::write(&exe, body).unwrap();
        let res = dir.join(format!("res-{version}"));
        fs::write(&res, format!("resource {version}")).unwrap();
        let files = vec![("vorda-launcher.exe".to_string(), exe), (format!("resources/v{version}.txt"), res)];
        vorda_payload::write::build(&files, "VORDA", version, "vorda-launcher.exe", 1).unwrap()
    }

    #[test]
    fn install_update_uninstall_roundtrip() {
        let _lock = REG.lock().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let env = layout::test_env(tmp.path());
        let _ = win::reg_delete_tree(r"Software\VORDA-Setup-Test");
        let root = tmp.path().join("Games").join("VORDA");
        let no = AtomicBool::new(false);

        // Первая установка.
        let v1 = payload(tmp.path(), "2.0.0", b"MZ v1");
        let p1 = Payload::parse(&v1).unwrap();
        let mut phases = Vec::new();
        let out = install(&env, &p1, &root, &Options { desktop: true, start_menu: true, autostart: true }, &no, |r| phases.push(r.phase)).unwrap();
        assert!(phases.contains(&"extract") && phases.last() == Some(&"done"));
        assert_eq!(fs::read(&out.exe).unwrap(), b"MZ v1");
        assert!(out.updated_from.is_none());
        assert_eq!(win::shortcut_target(&env.desktop_shortcut()).map(|p| layout::norm(&p)), Some(layout::norm(&out.exe)));
        assert!(env.start_shortcut().is_file());
        assert!(win::reg_get_str(&env.run_key, "VORDA").unwrap().contains("--autostart"));
        assert_eq!(win::reg_get_str(&env.uninstall_key, "DisplayVersion").as_deref(), Some("2.0.0"));
        assert_eq!(out.storage.root, root.join("data"));

        // Игрок наигрался: в данных появились миры.
        let world = root.join("data").join("instances").join("pack").join("saves").join("world");
        fs::create_dir_all(&world).unwrap();
        fs::write(world.join("level.dat"), b"precious").unwrap();

        // Обновление поверх, ярлык на рабочем столе убрали, автозапуск выключили.
        let v2 = payload(tmp.path(), "2.1.0", b"MZ v2");
        let out2 = install(&env, &Payload::parse(&v2).unwrap(), &root, &Options { desktop: false, start_menu: true, autostart: false }, &no, |_| {}).unwrap();
        assert_eq!(out2.updated_from.as_deref(), Some("2.0.0"));
        assert_eq!(fs::read(&out2.exe).unwrap(), b"MZ v2");
        assert!(!root.join("app").join("resources").join("v2.0.0.txt").exists(), "старые файлы должны уйти");
        assert!(root.join("app").join("resources").join("v2.1.0.txt").exists());
        assert!(!root.join("app.new").exists() && !root.join("app.old").exists());
        assert_eq!(fs::read(world.join("level.dat")).unwrap(), b"precious");
        assert!(!env.desktop_shortcut().exists());
        assert!(win::reg_get_str(&env.run_key, "VORDA").is_none());
        assert_eq!(win::reg_get_str(&env.uninstall_key, "DisplayVersion").as_deref(), Some("2.1.0"));

        // Удаление с сохранением миров.
        let removed = uninstall(&env, &root, true, |_| {}).unwrap();
        assert_eq!(removed.kept_data, Some(root.join("data")));
        assert!(!root.join("app").exists() && !env.start_shortcut().exists());
        assert_eq!(fs::read(world.join("level.dat")).unwrap(), b"precious");
        assert!(win::reg_get_str(&env.uninstall_key, "DisplayName").is_none());
        assert!(env.storage_file().is_file(), "выбор хранилища остаётся для переустановки");

        // Переустановка находит те же данные.
        let out3 = install(&env, &Payload::parse(&v2).unwrap(), &root, &Options::default(), &no, |_| {}).unwrap();
        assert_eq!(out3.storage.root, root.join("data"));

        // Полное удаление: данные с маркером уходят, корень исчезает.
        fs::create_dir_all(env.app_dirs()[0].join("EBWebView")).unwrap();
        // Ядро при первом запуске скопировало путь в общий профиль (каноничный, с \\?\ уже срезанным).
        store::write_json(&env.shared_storage_file(), &serde_json::json!({"root": root.join("data")})).unwrap();
        uninstall(&env, &root, false, |_| {}).unwrap();
        assert!(!root.exists());
        assert!(!env.storage_file().exists() && !env.app_dirs()[0].exists());
        assert!(!env.shared_storage_file().exists(), "указатель на стёртую папку должен уйти");
        let _ = win::reg_delete_tree(r"Software\VORDA-Setup-Test");
    }

    #[test]
    fn foreign_data_folder_is_never_deleted() {
        let _lock = REG.lock().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let env = layout::test_env(tmp.path());
        let root = tmp.path().join("VORDA");
        // game-storage.json указывает на чужую папку без маркера (например, D:\ целиком).
        let foreign = tmp.path().join("MyStuff");
        fs::create_dir_all(&foreign).unwrap();
        fs::write(foreign.join("diploma.docx"), b"!").unwrap();
        store::write_json(&env.storage_file(), &serde_json::json!({"schema":1,"root": foreign})).unwrap();
        let v = payload(tmp.path(), "2.0.0", b"MZ");
        install(&env, &Payload::parse(&v).unwrap(), &root, &Options { desktop: false, start_menu: false, autostart: false }, &AtomicBool::new(false), |_| {}).unwrap();
        // Общий указатель старого лаунчера ведёт на чужую папку — его не трогаем.
        store::write_json(&env.shared_storage_file(), &serde_json::json!({"root": foreign})).unwrap();
        uninstall(&env, &root, false, |_| {}).unwrap();
        assert!(foreign.join("diploma.docx").is_file());
        assert!(env.shared_storage_file().is_file());
        let _ = win::reg_delete_tree(r"Software\VORDA-Setup-Test");
    }

    #[test]
    fn cancel_and_corruption_keep_previous_version() {
        let _lock = REG.lock().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let env = layout::test_env(tmp.path());
        let root = tmp.path().join("VORDA");
        let opts = Options { desktop: false, start_menu: false, autostart: false };
        let v1 = payload(tmp.path(), "2.0.0", b"MZ v1");
        install(&env, &Payload::parse(&v1).unwrap(), &root, &opts, &AtomicBool::new(false), |_| {}).unwrap();

        let v2 = payload(tmp.path(), "2.1.0", &vec![7u8; 6 << 20]);
        let err = install(&env, &Payload::parse(&v2).unwrap(), &root, &opts, &AtomicBool::new(true), |_| {}).unwrap_err();
        assert_eq!(err.code, "cancelled");
        assert_eq!(fs::read(root.join("app").join("vorda-launcher.exe")).unwrap(), b"MZ v1");
        assert!(!root.join("app.new").exists());

        let mut broken = v2.clone();
        let n = broken.len() - 30;
        broken[n] ^= 0xff;
        let err = install(&env, &Payload::parse(&broken).unwrap(), &root, &opts, &AtomicBool::new(false), |_| {}).unwrap_err();
        assert_eq!(err.code, "bad_payload");
        assert_eq!(fs::read(root.join("app").join("vorda-launcher.exe")).unwrap(), b"MZ v1");
        let _ = win::reg_delete_tree(r"Software\VORDA-Setup-Test");
    }

    #[test]
    fn locked_file_reports_running_app() {
        let _lock = REG.lock().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let env = layout::test_env(tmp.path());
        let root = tmp.path().join("VORDA");
        let opts = Options { desktop: false, start_menu: false, autostart: false };
        let v1 = payload(tmp.path(), "2.0.0", b"MZ v1");
        install(&env, &Payload::parse(&v1).unwrap(), &root, &opts, &AtomicBool::new(false), |_| {}).unwrap();
        // Открытый без FILE_SHARE_DELETE файл не даёт переименовать папку — как запущенный exe.
        use std::os::windows::fs::OpenOptionsExt;
        let held = fs::OpenOptions::new().read(true).share_mode(1).open(root.join("app").join("vorda-launcher.exe")).unwrap();
        let err = install(&env, &Payload::parse(&v1).unwrap(), &root, &opts, &AtomicBool::new(false), |_| {}).unwrap_err();
        assert_eq!(err.code, "app_running");
        assert_eq!(err.action.unwrap().0, "closeApp");
        drop(held);
        assert!(root.join("app").join("vorda-launcher.exe").is_file());
        let _ = win::reg_delete_tree(r"Software\VORDA-Setup-Test");
    }

    /// Аудит R2-6: новый корень вне профиля закрыт от других пользователей; junction на чужую папку — отказ.
    #[test]
    fn root_is_closed_and_links_are_refused() {
        let _lock = REG.lock().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let env = layout::test_env(tmp.path());
        let opts = Options { desktop: false, start_menu: false, autostart: false };
        let v = payload(tmp.path(), "2.0.0", b"MZ");
        // Корень диска, как C:\: «Прошедшие проверку» и «Все» — наследуемое «Изменение» (аудит R2-C13).
        let disk = tmp.path().join("Disk");
        fs::create_dir(&disk).unwrap();
        let me = win::my_sid().unwrap();
        win::set_dacl(&disk, &format!("D:P(A;OICI;FA;;;{me})(A;OICI;0x1301bf;;;AU)(A;OICI;0x1301bf;;;WD)")).unwrap();
        let root = disk.join("VORDA");
        install(&env, &Payload::parse(&v).unwrap(), &root, &opts, &AtomicBool::new(false), |_| {}).unwrap();
        let s = win::folder_security(&root.join("app").join("vorda-launcher.exe")).unwrap();
        assert!(!s.allowed.iter().any(|x| x == "S-1-5-11" || x == "S-1-5-32-545" || x == "S-1-1-0"), "прошедшие проверку, пользователи и все не пишут в exe: {:?}", s.allowed);
        assert!(win::folder_security(&root).unwrap().protected);
        // Уже существующая установка со старыми правами (обновление) тоже закрывается.
        let old = disk.join("Old").join("VORDA");
        install(&env, &Payload::parse(&v).unwrap(), &old, &opts, &AtomicBool::new(false), |_| {}).unwrap();
        win::set_dacl(&old, "D:AI").unwrap(); // снова наследует от «диска»
        assert!(win::folder_security(&old.join("app")).unwrap().allowed.iter().any(|x| x == "S-1-5-11"), "до обновления права открыты");
        install(&env, &Payload::parse(&v).unwrap(), &old, &opts, &AtomicBool::new(false), |_| {}).unwrap();
        assert!(!win::folder_security(&old.join("app").join("vorda-launcher.exe")).unwrap().allowed.iter().any(|x| x == "S-1-5-11"), "после обновления закрыто");
        // Обновление в ту же папку проходит.
        install(&env, &Payload::parse(&v).unwrap(), &root, &opts, &AtomicBool::new(false), |_| {}).unwrap();

        let target = tmp.path().join("Someone");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("install.json"), b"{}").unwrap();
        let link = tmp.path().join("Linked").join("VORDA");
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        let made = std::process::Command::new("cmd").args(["/d", "/c", "mklink", "/J"]).arg(&link).arg(&target).output().unwrap();
        assert!(made.status.success(), "mklink /J: {}", String::from_utf8_lossy(&made.stderr));
        let err = install(&env, &Payload::parse(&v).unwrap(), &link, &opts, &AtomicBool::new(false), |_| {}).unwrap_err();
        assert_eq!(err.code, "foreign_folder");
        assert!(!target.join("app").exists(), "в чужую папку ничего не распаковано");
        assert!(foreign_root(&tmp.path().join("Nope")).is_none(), "новой папки ещё нет — подходит");
        assert!(foreign_root(Path::new(r"C:\Windows\System32")).is_some(), "чужой владелец (TrustedInstaller)");
    }

    #[test]
    fn dates_are_civil() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_775), (2026, 11, 18));
    }

    /// 30.11: папку app держит чужая «текущая папка» (как помощники WebView2 и сам установщик у владельца) —
    /// переименовать папку нельзя, а замена по файлам проходит.
    #[test]
    fn swap_by_files_when_folder_is_held() {
        let tmp = tempfile::tempdir().unwrap();
        let (app, staging) = (tmp.path().join("app"), tmp.path().join("app.new"));
        fs::create_dir_all(app.join("resources")).unwrap();
        fs::create_dir_all(staging.join("resources")).unwrap();
        fs::write(app.join("vorda.exe"), b"old").unwrap();
        fs::write(app.join("resources/a.txt"), b"old").unwrap();
        fs::write(staging.join("vorda.exe"), b"new").unwrap();
        fs::write(staging.join("resources/a.txt"), b"new").unwrap();
        fs::write(staging.join("resources/b.txt"), b"new").unwrap();
        let mut holder = std::process::Command::new("cmd").args(["/c", "ping -n 6 127.0.0.1 >nul"]).current_dir(&app).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(400));
        assert!(fs::rename(&app, tmp.path().join("app.old")).is_err(), "папку держит процесс — переименовать нельзя");
        swap_files(&staging, &app, &tmp.path().join("app.old-1")).unwrap();
        assert_eq!(fs::read(app.join("vorda.exe")).unwrap(), b"new");
        assert_eq!(fs::read(app.join("resources/b.txt")).unwrap(), b"new");
        assert_eq!(fs::read(tmp.path().join("app.old-1/vorda.exe")).unwrap(), b"old");
        let _ = holder.kill();
        let _ = holder.wait();
    }
}
