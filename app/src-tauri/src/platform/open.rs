//! Открыть папку или ссылку на macOS (`open`) и Linux (`xdg-open`, запасной — `gio open`).
//! Без оболочки: путь/адрес — один аргумент. Адреса уже прошли белый список и сериализацию
//! (`system::external_target`), пути — проверку `util::real_dir`; ни то, ни другое не начинается с `-`.
use std::ffi::OsStr;
use std::process::{Command, Stdio};

fn spawn(program: &str, args: &[&OsStr]) -> std::io::Result<()> {
    let mut command = Command::new(program);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    for key in super::process::foreign_env() {
        command.env_remove(key);
    }
    let mut child = command.spawn()?;
    // Дождаться в фоне, чтобы не оставлять зомби-процесс.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub fn open(target: &OsStr) -> Result<(), String> {
    let text = target.to_string_lossy();
    if text.is_empty() || text.starts_with('-') {
        return Err("Эту ссылку лаунчер не открывает.".into());
    }
    let opened = if cfg!(target_os = "macos") {
        spawn("open", &[target])
    } else {
        spawn("xdg-open", &[target]).or_else(|_| spawn("gio", &[OsStr::new("open"), target]))
    };
    opened.map_err(|_| {
        if cfg!(target_os = "macos") {
            "macOS не удалось открыть ссылку или папку.".to_string()
        } else {
            "Не удалось открыть ссылку или папку: нет xdg-open (пакет xdg-utils).".to_string()
        }
    })
}
