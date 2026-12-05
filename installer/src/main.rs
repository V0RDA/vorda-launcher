//! VORDA-Setup — установщик, обновлятор и деинсталлятор лаунчера VORDA.
//!
//! Один exe, три роли:
//! * с полезной нагрузкой (ресурс `VORDAPAYLOAD`) — установка/обновление;
//! * без нагрузки или с `--uninstall` — удаление (так работает `<корень>\app\uninstall.exe`);
//! * `--silent` — то же без окна (для автотестов и будущего автообновления из лаунчера).
#![cfg_attr(windows, windows_subsystem = "windows")]

mod install;
mod invite;
mod layout;
mod leftovers;
// Источник для воронки: слово из метки Zone.Identifier своего файла (docs/handoff/funnel.md).
#[cfg_attr(not(windows), allow(dead_code))]
mod source;
mod store;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod win;

use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Instant;

pub static STARTED: OnceLock<Instant> = OnceLock::new();

/// Журнал `%TEMP%\VORDA-Setup.log` — его просят прислать в поддержку.
pub fn log(message: &str) {
    static FILE: OnceLock<std::sync::Mutex<Option<std::fs::File>>> = OnceLock::new();
    let file = FILE.get_or_init(|| std::sync::Mutex::new(std::fs::File::create(std::env::temp_dir().join("VORDA-Setup.log")).ok()));
    let ms = STARTED.get().map(|s| s.elapsed().as_millis()).unwrap_or(0);
    if let Ok(mut guard) = file.lock() {
        if let Some(f) = guard.as_mut() {
            let _ = writeln!(f, "[{ms:>6} мс] {message}");
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct Cli {
    pub uninstall: bool,
    pub silent: bool,
    pub dir: Option<PathBuf>,
    pub options: store::Options,
    /// Флаги ярлыков/автозапуска заданы явно; иначе тихое обновление сохраняет выбор игрока из прошлой установки
    pub options_explicit: bool,
    pub launch: bool,
    pub purge: bool,
    /// Корень установки для деинсталлятора, запущенного из временной копии.
    pub root: Option<PathBuf>,
    pub from_temp: bool,
    pub simulate_no_webview2: bool,
    pub timing: bool,
    /// `--invite <код>`; без него код берётся из имени файла `VORDA-Setup-<код>.exe` (invite.rs).
    pub invite: Option<String>,
}

pub const HELP: &str = "VORDA-Setup — установка лаунчера VORDA

  без аргументов           окно установки (или удаления, если это uninstall.exe)
  --silent                 без окна; код выхода 0 — успех
  --dir <папка>            куда ставить (внутри создаётся папка VORDA)
  --no-desktop             не создавать ярлык на рабочем столе
  --no-start-menu          не создавать ярлык в «Пуске»
  --autostart              запускать VORDA вместе с Windows
  --launch                 запустить VORDA после установки
  --uninstall              удалить VORDA (миры и сборки сохраняются)
  --purge                  вместе с --uninstall: удалить и миры со сборками
  --timing                 записать время открытия окна в журнал
  --invite <код>           после установки открыть приглашение друга
Журнал: %TEMP%\\VORDA-Setup.log";

pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Cli, String> {
    let mut cli = Cli::default();
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--uninstall" => cli.uninstall = true,
            "--silent" | "/S" => cli.silent = true,
            "--dir" => cli.dir = Some(PathBuf::from(it.next().ok_or("после --dir нужна папка")?)),
            "--no-desktop" => (cli.options.desktop, cli.options_explicit) = (false, true),
            "--no-start-menu" => (cli.options.start_menu, cli.options_explicit) = (false, true),
            "--autostart" => (cli.options.autostart, cli.options_explicit) = (true, true),
            "--launch" => cli.launch = true,
            "--purge" => cli.purge = true,
            "--root" => cli.root = Some(PathBuf::from(it.next().ok_or("после --root нужна папка")?)),
            "--from-temp" => cli.from_temp = true,
            "--simulate-no-webview2" => cli.simulate_no_webview2 = true,
            "--timing" => cli.timing = true,
            // Кривой код не ошибка: установка идёт как обычно (invite::resolve его отбросит).
            "--invite" => cli.invite = Some(it.next().ok_or("после --invite нужен код")?),
            "--help" | "-h" | "/?" => return Err(HELP.into()),
            other => return Err(format!("Неизвестный аргумент «{other}».\n\n{HELP}")),
        }
    }
    Ok(cli)
}

#[cfg(windows)]
fn main() {
    // Аудит безопасности R2-3: DLL — только из System32, а не из папки установщика («Загрузки»). Первой строкой:
    // отложенно загружаемые DLL (build.rs), rfd/COM и WebView2 грузятся уже по этому правилу.
    // WebView2 грузит EmbeddedBrowserWebView.dll по полному пути — правило ему не мешает.
    unsafe {
        use windows_sys::Win32::System::LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32};
        SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    }
    STARTED.get_or_init(Instant::now);
    let cli = match parse(std::env::args().skip(1)) {
        Ok(cli) => cli,
        Err(text) => {
            win::attach_console();
            println!("{text}");
            if !text.starts_with("VORDA-Setup") {
                win::message_box("Установка VORDA", &text, true);
            }
            std::process::exit(3);
        }
    };
    log(&format!("VORDA-Setup {} {:?}", env!("CARGO_PKG_VERSION"), std::env::args().skip(1).collect::<Vec<_>>()));
    let code = ui::run(cli);
    log(&format!("выход с кодом {code}"));
    std::process::exit(code);
}

#[cfg(not(windows))]
fn main() {
    eprintln!("VORDA-Setup работает только в Windows.");
    std::process::exit(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Result<Cli, String> {
        parse(list.iter().map(|s| s.to_string()))
    }

    #[test]
    fn cli_flags() {
        let cli = args(&["--silent", "--dir", r"D:\Games", "--no-desktop", "--autostart", "--launch"]).unwrap();
        assert!(cli.silent && cli.launch && !cli.uninstall);
        assert_eq!(cli.dir, Some(PathBuf::from(r"D:\Games")));
        assert_eq!(cli.options, store::Options { desktop: false, start_menu: true, autostart: true });
        assert!(cli.options_explicit);
        // автообновление из лаунчера: без флагов — сохранить выбор игрока из прошлой установки
        let update = args(&["--silent", "--launch"]).unwrap();
        assert!(update.silent && update.launch && !update.options_explicit);
        let cli = args(&["--uninstall", "--purge", "--root", r"D:\VORDA", "--from-temp"]).unwrap();
        assert!(cli.uninstall && cli.purge && cli.from_temp);
        assert!(args(&["--dir"]).is_err());
        assert!(args(&["--frobnicate"]).unwrap_err().contains("Неизвестный"));
        assert!(args(&["--help"]).unwrap_err().starts_with("VORDA-Setup"));
        assert_eq!(args(&["--invite", "Kx7Pq2mWa9"]).unwrap().invite.as_deref(), Some("Kx7Pq2mWa9"));
        assert!(args(&["--invite"]).is_err());
    }
}
