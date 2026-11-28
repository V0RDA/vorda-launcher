//! Файл в буфер обмена на Linux («Скопировать» у клипов): `text/uri-list` с адресом `file://…`.
//! Вставляется в Telegram, браузеры, файловые менеджеры. Wayland — `wl-copy` (пакет wl-clipboard),
//! X11 — `xclip`. Адрес идёт через stdin, без оболочки: из имени файла ничего не попадёт в команду.
#![cfg_attr(windows, allow(dead_code))]
use std::path::Path;

/// Содержимое `text/uri-list` для файла (RFC 2483: строки через CRLF).
pub fn uri_list(path: &Path) -> Option<String> {
    let url = url::Url::from_file_path(path).ok()?;
    Some(format!("{url}\r\n"))
}

/// Кем копировать: на Wayland сначала `wl-copy`, на X11 сначала `xclip`.
pub fn tools(wayland: bool) -> [(&'static str, &'static [&'static str]); 2] {
    const WL: (&str, &[&str]) = ("wl-copy", &["--type", "text/uri-list"]);
    const XCLIP: (&str, &[&str]) = ("xclip", &["-selection", "clipboard", "-t", "text/uri-list", "-i"]);
    if wayland { [WL, XCLIP] } else { [XCLIP, WL] }
}

#[cfg(target_os = "linux")]
pub fn copy_file(path: &Path) -> Result<(), String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    let list = uri_list(path).ok_or("Не удалось скопировать ролик.")?;
    for (program, args) in tools(std::env::var_os("WAYLAND_DISPLAY").is_some()) {
        let mut command = Command::new(program);
        command.args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
        for key in super::process::foreign_env() {
            command.env_remove(key);
        }
        let Ok(mut child) = command.spawn() else { continue };
        let written = child.stdin.take().is_some_and(|mut stdin| stdin.write_all(list.as_bytes()).is_ok());
        // wl-copy и xclip уходят в фон и сразу возвращаются; ждём недолго, чтобы увидеть ошибку.
        let deadline = Instant::now() + Duration::from_secs(3);
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
                _ => break None,
            }
        };
        match status {
            Some(status) if written && status.success() => return Ok(()),
            Some(_) => continue,
            // Всё ещё работает (держит буфер сам) — копирование состоялось.
            None if written => {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                return Ok(());
            }
            None => {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
    Err("Не удалось скопировать ролик: установи wl-clipboard (Wayland) или xclip (X11) — или нажми «Открыть папку».".into())
}

/// Буфер CF_HDROP (DROPFILES + путь UTF-16 + два нуля): так Проводник кладёт файл в буфер обмена.
pub fn hdrop_bytes(path: &Path) -> Vec<u8> {
    let mut out = Vec::with_capacity(20 + path.as_os_str().len() * 2 + 4);
    for v in [20u32, 0, 0, 0, 1] {
        // pFiles = 20 (размер заголовка), pt = (0, 0), fNC = 0, fWide = 1 (UTF-16).
        out.extend_from_slice(&v.to_le_bytes());
    }
    for unit in path.to_string_lossy().encode_utf16().chain([0, 0]) {
        out.extend_from_slice(&unit.to_le_bytes());
    }
    out
}

/// Файл в буфер обмена на Windows — напрямую через API буфера (CF_HDROP), без PowerShell.
/// Раньше это делал скрытый `powershell -ExecutionPolicy Bypass Set-Clipboard`: Защитник считает такие запуски
/// признаком вредоноса (Behavior:Win32/DefenseEvasion, 27.11).
#[cfg(windows)]
pub fn copy_file_windows(path: &Path) -> Result<(), String> {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    const CF_HDROP: u32 = 15;
    const FAILED: &str = "Windows не дал скопировать ролик в буфер обмена.";
    let bytes = hdrop_bytes(path);
    // SAFETY: память выделена под bytes.len() и заполняется в пределах этого размера; после SetClipboardData ею
    // владеет система (освобождать нельзя), при неудаче освобождаем сами. Буфер закрывается на всех путях.
    unsafe {
        let mem = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
        if mem.is_null() {
            return Err(FAILED.into());
        }
        let ptr = GlobalLock(mem).cast::<u8>();
        if ptr.is_null() {
            windows_sys::Win32::Foundation::GlobalFree(mem);
            return Err(FAILED.into());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
        GlobalUnlock(mem);
        // Буфер может быть занят другим приложением — несколько попыток.
        let mut opened = false;
        for _ in 0..10 {
            if OpenClipboard(std::ptr::null_mut()) != 0 {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        if !opened {
            windows_sys::Win32::Foundation::GlobalFree(mem);
            return Err(FAILED.into());
        }
        let set = EmptyClipboard() != 0 && !SetClipboardData(CF_HDROP, mem).is_null();
        CloseClipboard();
        if !set {
            windows_sys::Win32::Foundation::GlobalFree(mem);
            return Err(FAILED.into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hdrop_is_wide_and_double_null_terminated() {
        let b = hdrop_bytes(Path::new(r"C:Клипыa.mp4"));
        assert_eq!(&b[..4], &20u32.to_le_bytes());
        assert_eq!(&b[16..20], &1u32.to_le_bytes(), "fWide");
        let units: Vec<u16> = b[20..].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        assert_eq!(&units[units.len() - 2..], &[0, 0]);
        assert_eq!(String::from_utf16(&units[..units.len() - 2]).unwrap(), r"C:Клипыa.mp4");
    }

    #[test]
    fn uri_list_and_tools() {
        let dir = std::env::temp_dir().join("клип 1");
        let list = uri_list(&dir.join("out.mp4")).unwrap();
        assert!(list.starts_with("file:///") && list.ends_with("\r\n"), "{list}");
        assert!(!list.trim_end().contains(' '), "пробелы кодируются: {list}");
        assert!(uri_list(Path::new("relative.mp4")).is_none());
        assert_eq!(tools(true)[0].0, "wl-copy");
        assert_eq!(tools(false)[0].0, "xclip");
    }
}
