//! Заглушка лаунчера VORDA: нужна, пока настоящий лаунчер не собран.
//! Записывает, с какими аргументами и откуда её запустили, и что лежит в game-storage.json,
//! в `%TEMP%\vorda-dummy-launch.json`. Без `VORDA_DUMMY_QUIET=1` показывает окно с теми же данными.
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
    let storage_file = std::env::var_os("APPDATA")
        .map(|a| std::path::PathBuf::from(a).join("ru.playvorda.launcher").join("game-storage.json"));
    let storage = storage_file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_else(|| "нет файла".into());
    let report = format!(
        "{{\"exe\":{:?},\"args\":{:?},\"storage\":{:?}}}",
        exe, args, storage
    );
    if let Some(temp) = std::env::var_os("TEMP") {
        let _ = std::fs::write(std::path::PathBuf::from(temp).join("vorda-dummy-launch.json"), &report);
    }
    if std::env::var_os("VORDA_DUMMY_QUIET").is_none() {
        let text = format!("Это заглушка лаунчера VORDA — установщик отработал.\n\nexe: {exe}\nаргументы: {args:?}\ngame-storage.json: {storage}");
        message(&text);
    }
}

#[cfg(windows)]
fn message(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION};
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (t, c) = (wide(text), wide("VORDA (заглушка)"));
    unsafe { MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), MB_ICONINFORMATION) };
}

#[cfg(not(windows))]
fn message(text: &str) {
    println!("{text}");
}
