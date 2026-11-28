//! Где что лежит и можно ли туда ставить. Чистая логика без Win32 — покрыта тестами.
//!
//! ```text
//! <корень>\app\vorda-launcher.exe   программа (заменяется целиком при обновлении)
//! <корень>\app\uninstall.exe        деинсталлятор
//! <корень>\data\                    игровые данные: сборки, миры, Java (не трогаются при обновлении)
//! <корень>\install.json             что и как установлено
//! %APPDATA%\ru.playvorda.launcher\game-storage.json   → {"root": "<корень>\\data"} для ядра лаунчера
//! ```

use serde::Serialize;
use std::path::{Path, PathBuf};

pub const PRODUCT: &str = "VORDA";
pub const PUBLISHER: &str = "VORDA";
/// Идентификатор Tauri-приложения (`app/src-tauri/tauri.conf.json`): от него Tauri строит app_config_dir
/// и AppUserModelID.
pub const APP_ID: &str = "ru.playvorda.launcher";
pub const UNINSTALLER: &str = "uninstall.exe";
pub const SHORTCUT: &str = "VORDA.lnk";
pub const STORAGE_FILE: &str = "game-storage.json";
/// Профиль старого лаунчера, общий с ядром (`%APPDATA%\VORDA Launcher Lab`).
pub const SHARED_PROFILE: &str = "VORDA Launcher Lab";
pub const STORAGE_MARKER: &str = ".vorda-storage";
pub const RECORD: &str = "install.json";
/// Свой ключ, не «VORDA»: под `Uninstall\VORDA` уже живёт старый Electron/Squirrel-лаунчер 1.x.
pub const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\ru.playvorda.launcher";
/// Ключ старого Electron-лаунчера (Squirrel) — только читаем, чтобы его не задеть.
pub const LEGACY_UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\VORDA";
pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const RUN_VALUE: &str = "VORDA";
/// Запас сверх размера программы: временные файлы, ярлыки, журнал.
pub const SPACE_MARGIN: u64 = 64 << 20;
/// Одна сборка занимает 2–8 ГБ: при меньшем свободном месте честно предупреждаем.
pub const RECOMMENDED_FREE: u64 = 10 << 30;

/// Все внешние пути в одном месте — в тестах подменяются на временную папку.
#[derive(Clone, Debug)]
pub struct Env {
    pub local_appdata: PathBuf,
    pub appdata: PathBuf,
    pub desktop: PathBuf,
    pub programs: PathBuf,
    pub system_drive: String,
    /// Папки, куда без прав администратора не поставить или ставить нельзя.
    pub forbidden: Vec<PathBuf>,
    pub uninstall_key: String,
    pub run_key: String,
    pub run_value: String,
    /// Папка старого Electron-лаунчера (`%LOCALAPPDATA%\vorda`): Squirrel удаляет её целиком.
    pub legacy_root: Option<PathBuf>,
}

impl Env {
    #[cfg(windows)]
    pub fn system() -> Env {
        use crate::win::{known_folder, Folder};
        let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
        let home = var("USERPROFILE").unwrap_or_else(|| PathBuf::from(r"C:\Users\Default"));
        let local_appdata = known_folder(Folder::LocalAppData).or_else(|| var("LOCALAPPDATA")).unwrap_or_else(|| home.join(r"AppData\Local"));
        let appdata = known_folder(Folder::RoamingAppData).or_else(|| var("APPDATA")).unwrap_or_else(|| home.join(r"AppData\Roaming"));
        let mut forbidden: Vec<PathBuf> = ["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData"]
            .iter()
            .filter_map(|k| var(k))
            .collect();
        forbidden.push(std::env::temp_dir());
        Env {
            desktop: known_folder(Folder::Desktop).unwrap_or_else(|| home.join("Desktop")),
            programs: known_folder(Folder::Programs).unwrap_or_else(|| appdata.join(r"Microsoft\Windows\Start Menu\Programs")),
            local_appdata,
            appdata,
            system_drive: crate::win::system_drive(),
            forbidden,
            uninstall_key: UNINSTALL_KEY.into(),
            run_key: RUN_KEY.into(),
            run_value: RUN_VALUE.into(),
            legacy_root: crate::win::reg_get_str(LEGACY_UNINSTALL_KEY, "UninstallString")
                .filter(|u| u.to_ascii_lowercase().contains("update.exe"))
                .and_then(|_| crate::win::reg_get_str(LEGACY_UNINSTALL_KEY, "InstallLocation"))
                .map(PathBuf::from),
        }
    }

    pub fn storage_file(&self) -> PathBuf {
        self.appdata.join(APP_ID).join(STORAGE_FILE)
    }
    /// Указатель в общем профиле старого лаунчера `%APPDATA%\VORDA Launcher Lab` — его читают и ядро
    /// нового лаунчера, и Electron-лаунчер (ядро копирует туда путь из [`Env::storage_file`] при первом
    /// запуске, см. `adopt_installer_storage` в app/src-tauri/src/lib.rs).
    pub fn shared_storage_file(&self) -> PathBuf {
        self.appdata.join(SHARED_PROFILE).join(STORAGE_FILE)
    }
    pub fn desktop_shortcut(&self) -> PathBuf {
        self.desktop.join(SHORTCUT)
    }
    pub fn start_shortcut(&self) -> PathBuf {
        self.programs.join(SHORTCUT)
    }
    /// Папки Tauri-приложения (настройки, кэш WebView) — удаляются только при полном удалении.
    pub fn app_dirs(&self) -> [PathBuf; 2] {
        [self.appdata.join(APP_ID), self.local_appdata.join(APP_ID)]
    }

    /// Корень по умолчанию на системном диске: `%LOCALAPPDATA%\Programs\VORDA` — стандартное место
    /// программ пользователя. Не `%LOCALAPPDATA%\VORDA`: там живёт старый Squirrel-лаунчер, и его
    /// деинсталлятор снёс бы папку вместе с мирами. Если в имени пользователя есть не-ASCII символы
    /// (`C:\Users\Иван`), ставим в `C:\VORDA`: Forge и старые моды падают на путях с кириллицей.
    pub fn default_root(&self) -> PathBuf {
        let local = self.local_appdata.join("Programs").join(PRODUCT);
        if local.to_string_lossy().is_ascii() {
            local
        } else {
            PathBuf::from(&self.system_drive).join(PRODUCT)
        }
    }

    /// Корень для выбранного диска: на системном — по умолчанию, на остальных — `X:\VORDA`.
    pub fn root_for_drive(&self, drive: &str) -> PathBuf {
        if norm(Path::new(drive)) == norm(Path::new(&self.system_drive)) {
            self.default_root()
        } else {
            PathBuf::from(drive).join(PRODUCT)
        }
    }
}

pub fn app_dir(root: &Path) -> PathBuf {
    root.join("app")
}
pub fn data_dir(root: &Path) -> PathBuf {
    root.join("data")
}

/// Нормализованная строка пути для сравнения: `c:\games\vorda` (без хвостового `\`).
pub fn norm(path: &Path) -> String {
    let mut s = path.to_string_lossy().replace('/', "\\").to_lowercase();
    while s.len() > 3 && s.ends_with('\\') {
        s.pop();
    }
    s
}

/// `child` лежит внутри `parent` (или совпадает с ним).
pub fn inside(child: &Path, parent: &Path) -> bool {
    let (c, p) = (norm(child), norm(parent));
    c == p || c.starts_with(&(p.trim_end_matches('\\').to_string() + "\\"))
}

/// Выбранная папка → корень установки. Всегда отдельная папка `VORDA`: при удалении мы не тронем
/// чужие файлы рядом (старый установщик ставил прямо в выбранную папку).
pub fn root_for_folder(chosen: &Path) -> PathBuf {
    let leaf = chosen.file_name().map(|n| n.to_string_lossy().to_lowercase());
    if leaf.as_deref() == Some("vorda") {
        chosen.to_path_buf()
    } else {
        chosen.join(PRODUCT)
    }
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub code: &'static str,
    pub title: String,
    pub message: String,
    /// Кнопка действия: (идентификатор для интерфейса, подпись).
    pub action: Option<(&'static str, String)>,
}

impl Problem {
    pub fn new(code: &'static str, title: impl Into<String>, message: impl Into<String>, action: Option<(&'static str, &str)>) -> Problem {
        Problem { code, title: title.into(), message: message.into(), action: action.map(|(id, label)| (id, label.to_string())) }
    }
    pub fn no_space(drive: &str, need: u64, free: u64) -> Problem {
        Problem::new(
            "no_space",
            "Не хватает места",
            format!("На диске {drive} свободно {}, а для VORDA нужно {}. Освободите место или выберите другой диск.", size(free), size(need)),
            Some(("pickDrive", "Выбрать другой диск")),
        )
    }
    pub fn no_access(path: &Path) -> Problem {
        Problem::new(
            "no_access",
            "Нет доступа к папке",
            format!("Windows не разрешает записывать в «{}». Выберите папку попроще, например D:\\Games.", path.display()),
            Some(("pickFolder", "Выбрать другую папку")),
        )
    }
    pub fn io(what: &str, error: &std::io::Error) -> Problem {
        Problem::new("io", "Не получилось установить", format!("{what}: {}", human_io(error)), Some(("retry", "Попробовать ещё раз")))
    }
}

/// Человеческий текст для частых ошибок ввода-вывода.
pub fn human_io(error: &std::io::Error) -> String {
    match error.raw_os_error() {
        Some(5) => "нет прав на запись".into(),
        Some(32) | Some(33) => "файл занят другой программой — закройте VORDA и попробуйте снова".into(),
        Some(112) | Some(39) => "на диске закончилось место".into(),
        Some(3) | Some(21) => "диск или папка недоступны — подключите диск".into(),
        Some(206) => "слишком длинный путь — выберите папку ближе к корню диска".into(),
        _ => error.to_string(),
    }
}

/// «1,2 ГБ», «48 МБ».
pub fn size(bytes: u64) -> String {
    let gb = bytes as f64 / 1_073_741_824.0;
    let mb = bytes as f64 / 1_048_576.0;
    let text = if gb >= 1.0 {
        format!("{:.1} ГБ", gb)
    } else if mb < 10.0 {
        // «1,3 МБ», а не «1 МБ»: на маленьких размерах округление до целых сбивает с толку.
        format!("{:.1} МБ", mb.max(0.1))
    } else {
        format!("{:.0} МБ", mb)
    };
    text.replace('.', ",")
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub root: PathBuf,
    pub app: PathBuf,
    pub data: PathBuf,
    pub drive: String,
    pub free: Option<u64>,
    pub required: u64,
    pub problem: Option<Problem>,
    pub warnings: Vec<String>,
}

/// Проверка корня без обращения к диску. `free` — свободное место на томе (None — диск недоступен),
/// `removable` — флешка/съёмный диск, `current_root` — уже установленная копия (её можно обновлять на месте).
pub fn check_root(env: &Env, root: &Path, payload_size: u64, free: Option<u64>, removable: bool) -> Check {
    let required = payload_size + SPACE_MARGIN;
    let raw = root.to_string_lossy().to_string();
    let drive = raw.get(..2).unwrap_or("").to_ascii_uppercase();
    let mut check = Check {
        root: root.to_path_buf(),
        app: app_dir(root),
        data: data_dir(root),
        drive: drive.clone(),
        free,
        required,
        problem: None,
        warnings: Vec::new(),
    };
    let bytes = raw.as_bytes();
    let local = bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && (bytes[2] == b'\\' || bytes[2] == b'/');
    if !local || raw.starts_with(r"\\") {
        check.problem = Some(Problem::new(
            "bad_path",
            "Нужна папка на этом компьютере",
            "Сетевые папки не подходят: сборки будут грузиться медленно и могут пропасть. Выберите локальный диск.",
            Some(("pickFolder", "Выбрать другую папку")),
        ));
        return check;
    }
    if raw.len() > 120 {
        check.problem = Some(Problem::new(
            "bad_path",
            "Слишком длинный путь",
            "Внутри сборок много вложенных папок, и Windows не справится с таким длинным путём. Выберите папку ближе к корню диска, например D:\\Games.",
            Some(("pickFolder", "Выбрать другую папку")),
        ));
        return check;
    }
    if env.forbidden.iter().any(|f| inside(root, f) || inside(f, root)) {
        check.problem = Some(Problem::new(
            "bad_path",
            "Эта папка не подходит",
            "В системные папки Windows (Windows, Program Files, ProgramData, временные файлы) ставить нельзя: без прав администратора лаунчер не сможет обновляться. Выберите другую.",
            Some(("pickFolder", "Выбрать другую папку")),
        ));
        return check;
    }
    if env.legacy_root.as_deref().is_some_and(|old| inside(root, old) || inside(old, root)) {
        check.problem = Some(Problem::new(
            "bad_path",
            "Здесь живёт старый VORDA Launcher",
            "Эту папку занимает прежняя версия лаунчера: при её удалении папка исчезнет вместе с мирами. Выберите другое место.",
            Some(("pickFolder", "Выбрать другую папку")),
        ));
        return check;
    }
    match free {
        None => {
            check.problem = Some(Problem::new(
                "no_drive",
                "Диск недоступен",
                format!("Диск {drive} не отвечает. Подключите его или выберите другой."),
                Some(("pickDrive", "Выбрать другой диск")),
            ));
            return check;
        }
        Some(free) if free < required => {
            check.problem = Some(Problem::no_space(&drive, required, free));
            return check;
        }
        Some(free) if free < RECOMMENDED_FREE => check.warnings.push(format!(
            "На диске {drive} свободно {}. Лаунчер поместится, но одна сборка занимает 2–8 ГБ — лучше диск, где свободно от 10 ГБ.",
            size(free)
        )),
        _ => {}
    }
    if !raw.is_ascii() {
        check.warnings.push("В пути есть русские буквы или другие символы не из латиницы. Некоторые моды на старых версиях Minecraft на таких путях не запускаются — лучше папка вроде D:\\VORDA.".into());
    }
    if norm(root).contains("\\onedrive") {
        check.warnings.push("Папка внутри OneDrive: гигабайты сборок начнут синхронизироваться в облако. Лучше выбрать папку вне OneDrive.".into());
    }
    if removable {
        check.warnings.push(format!("Диск {drive} съёмный: если его отключить, сборки и миры станут недоступны."));
    }
    check
}

/// Окружение для тестов: все папки во временном каталоге, реестр — в тестовой ветке.
#[cfg(test)]
pub fn test_env(base: &Path) -> Env {
    Env {
        local_appdata: base.join("Local"),
        appdata: base.join("Roaming"),
        desktop: base.join("Desktop"),
        programs: base.join("Programs"),
        system_drive: "C:\\".into(),
        forbidden: vec![PathBuf::from(r"C:\Windows"), PathBuf::from(r"C:\Program Files"), PathBuf::from(r"C:\ProgramData")],
        uninstall_key: r"Software\VORDA-Setup-Test\Uninstall\VORDA".into(),
        run_key: r"Software\VORDA-Setup-Test\Run".into(),
        run_value: "VORDA".into(),
        legacy_root: Some(base.join("Local").join("vorda")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn folder_always_gets_its_own_vorda_dir() {
        assert_eq!(root_for_folder(Path::new(r"D:\Games")), PathBuf::from(r"D:\Games\VORDA"));
        assert_eq!(root_for_folder(Path::new(r"D:\")), PathBuf::from(r"D:\VORDA"));
        assert_eq!(root_for_folder(Path::new(r"D:\Games\vorda")), PathBuf::from(r"D:\Games\vorda"));
    }

    #[test]
    fn default_root_avoids_cyrillic_profile() {
        let e = test_env(Path::new(r"C:\Users\Ivan\AppData"));
        assert_eq!(e.default_root(), PathBuf::from(r"C:\Users\Ivan\AppData\Local\Programs\VORDA"));
        let e = test_env(Path::new(r"C:\Users\Иван\AppData"));
        assert_eq!(e.default_root(), PathBuf::from(r"C:\VORDA"));
        assert_eq!(e.root_for_drive("c:\\"), PathBuf::from(r"C:\VORDA"));
        assert_eq!(e.root_for_drive("D:\\"), PathBuf::from(r"D:\VORDA"));
    }

    #[test]
    fn inside_is_component_aware() {
        assert!(inside(Path::new(r"C:\Program Files\X"), Path::new(r"c:\program files")));
        assert!(!inside(Path::new(r"C:\Program Files Games\X"), Path::new(r"C:\Program Files")));
        assert!(inside(Path::new(r"D:\VORDA"), Path::new(r"D:\")));
        assert!(inside(Path::new(r"D:/VORDA/app/"), Path::new(r"d:\vorda")));
    }

    #[test]
    fn space_is_checked_with_margin() {
        let e = test_env(Path::new(r"C:\Users\Ivan\AppData"));
        let ok = check_root(&e, Path::new(r"D:\VORDA"), 30 << 20, Some(50 << 30), false);
        assert!(ok.problem.is_none() && ok.warnings.is_empty());
        let tight = check_root(&e, Path::new(r"D:\VORDA"), 30 << 20, Some(60 << 20), false);
        let p = tight.problem.unwrap();
        assert_eq!(p.code, "no_space");
        assert_eq!(p.action.unwrap().0, "pickDrive");
        assert!(p.message.contains("D:"));
        let small = check_root(&e, Path::new(r"D:\VORDA"), 30 << 20, Some(2 << 30), false);
        assert!(small.problem.is_none() && small.warnings.len() == 1);
    }

    #[test]
    fn bad_places_are_rejected() {
        let e = test_env(Path::new(r"C:\Users\Ivan\AppData"));
        for root in [r"\\server\share\VORDA", r"C:\Windows\VORDA", r"C:\Program Files\VORDA", "relative\\VORDA", r"C:\ProgramData\VORDA"] {
            let c = check_root(&e, Path::new(root), 1, Some(100 << 30), false);
            assert_eq!(c.problem.map(|p| p.code), Some("bad_path"), "{root}");
        }
        let long = format!(r"D:\{}\VORDA", "x".repeat(130));
        assert!(check_root(&e, Path::new(&long), 1, Some(100 << 30), false).problem.is_some());
        // Папка старого Squirrel-лаунчера (регистр букв не важен) и всё внутри неё.
        for root in [r"C:\Users\Ivan\AppData\Local\VORDA", r"C:\Users\Ivan\AppData\Local\vorda\new"] {
            let c = check_root(&e, Path::new(root), 1, Some(100 << 30), false);
            assert!(c.problem.unwrap().title.contains("старый"), "{root}");
        }
        assert!(check_root(&e, &e.default_root(), 1, Some(100 << 30), false).problem.is_none());
        let missing = check_root(&e, Path::new(r"Q:\VORDA"), 1, None, false);
        assert_eq!(missing.problem.unwrap().code, "no_drive");
    }

    #[test]
    fn warnings_explain_risky_choices() {
        let e = test_env(Path::new(r"C:\Users\Ivan\AppData"));
        let c = check_root(&e, Path::new(r"C:\Users\Ivan\OneDrive\Игры\VORDA"), 1, Some(100 << 30), true);
        assert!(c.problem.is_none());
        assert_eq!(c.warnings.len(), 3);
    }

    #[test]
    fn sizes_read_like_russian() {
        assert_eq!(size(48 << 20), "48 МБ");
        assert_eq!(size(1288490188), "1,2 ГБ");
        assert_eq!(size(10), "0,1 МБ");
        assert_eq!(size(1_363_148), "1,3 МБ");
    }
}

