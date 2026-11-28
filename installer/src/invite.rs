//! «Приглашение по ссылке» (docs/features/invite-link.md §5): друг скачивает со страницы `playvorda.ru/i/<код>`
//! файл `VORDA-Setup-<код>.exe`. Код берётся из имени своего файла (браузер может дописать « (1)») или из
//! `--invite <код>`. Кривой код молча игнорируется: установка идёт как обычно. Сети установщику не нужно.
//!
//! После установки код уходит лаунчеру двумя путями сразу:
//! * `%APPDATA%\ru.playvorda.launcher\pending-invite.json` — если игрок закроет установщик и откроет VORDA ярлыком;
//! * аргумент `vorda://invite/<код>` у «Запустить VORDA» — ядро разбирает его при старте.

use crate::layout::{self, Env};
use crate::store;
use serde::Serialize;
use std::path::{Path, PathBuf};

pub const PENDING_FILE: &str = "pending-invite.json";
const PREFIX: &str = "vorda-setup-";

/// `^[2-9A-HJ-NP-Za-km-np-z]{10}$` — 56 знаков без похожих (0/O, 1/I/l, o).
pub fn valid_code(code: &str) -> bool {
    code.len() == 10 && code.bytes().all(|b| matches!(b, b'2'..=b'9' | b'A'..=b'H' | b'J'..=b'N' | b'P'..=b'Z' | b'a'..=b'k' | b'm'..=b'n' | b'p'..=b'z'))
}

/// `VORDA-Setup-Kx7Pq2mWa9.exe`, `vorda-setup-Kx7Pq2mWa9 (1).EXE` → `Kx7Pq2mWa9`. Префикс и расширение — без учёта
/// регистра, сам код — с учётом (в нём есть и строчные, и заглавные).
pub fn code_from_file_name(name: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    let stem = if lower.ends_with(".exe") { &name[..name.len() - 4] } else { name };
    // Браузер дописывает « (1)», « (2)» к повторной загрузке.
    let stem = match stem.rfind(" (") {
        Some(i) if stem.ends_with(')') && stem[i + 2..stem.len() - 1].bytes().all(|b| b.is_ascii_digit()) && stem.len() > i + 3 => &stem[..i],
        _ => stem,
    };
    if stem.len() != PREFIX.len() + 10 || !stem.is_char_boundary(PREFIX.len()) || !stem[..PREFIX.len()].eq_ignore_ascii_case(PREFIX) {
        return None;
    }
    let code = &stem[PREFIX.len()..];
    valid_code(code).then(|| code.to_string())
}

/// Код из `--invite` (если он есть и правильный), иначе из имени файла установщика.
pub fn resolve(cli_code: Option<&str>, exe: Option<&Path>) -> Option<String> {
    if let Some(code) = cli_code.filter(|c| valid_code(c)) {
        return Some(code.to_string());
    }
    exe.and_then(|p| p.file_name()).and_then(|n| n.to_str()).and_then(code_from_file_name)
}

#[derive(Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Pending<'a> {
    pub schema: u32,
    pub code: &'a str,
    pub source: &'static str,
    pub created_at: u64,
}

pub fn pending_file(env: &Env) -> PathBuf {
    env.appdata.join(layout::APP_ID).join(PENDING_FILE)
}

/// Атомарно: ядро не увидит полузаписанный файл. Ядро удаляет его после чтения (приглашение одноразовое).
pub fn write_pending(env: &Env, code: &str) -> std::io::Result<PathBuf> {
    if !valid_code(code) {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "неверный код приглашения"));
    }
    let path = pending_file(env);
    store::write_json(&path, &Pending { schema: 1, code, source: "installer", created_at: store::now_ms() })?;
    Ok(path)
}

/// Аргумент для запуска лаунчера.
pub fn deep_link(code: &str) -> String {
    format!("vorda://invite/{code}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes() {
        assert!(valid_code("Kx7Pq2mWa9"));
        for bad in ["Kx7Pq2mWa", "Kx7Pq2mWa90", "Kx7Pq2mWaO", "Kx7Pq2mWa1", "Kx7Pq2mWal", "Kx7Pq2mWaI", "Kx7Pq2mWa0", "Kx7Pq2mWao", "Kx7Pq2mW-9", "Kx7Pq2mWа9", ""] {
            assert!(!valid_code(bad), "{bad}");
        }
    }

    #[test]
    fn file_names() {
        let ok = |n: &str| code_from_file_name(n);
        assert_eq!(ok("VORDA-Setup-Kx7Pq2mWa9.exe").as_deref(), Some("Kx7Pq2mWa9"));
        assert_eq!(ok("VORDA-Setup-Kx7Pq2mWa9 (1).exe").as_deref(), Some("Kx7Pq2mWa9"));
        assert_eq!(ok("VORDA-Setup-Kx7Pq2mWa9 (12).exe").as_deref(), Some("Kx7Pq2mWa9"));
        assert_eq!(ok("vorda-setup-Kx7Pq2mWa9.EXE").as_deref(), Some("Kx7Pq2mWa9"), "регистр префикса и расширения не важен");
        assert_eq!(ok("VORDA-Setup-Kx7Pq2mWa9").as_deref(), Some("Kx7Pq2mWa9"));
        assert_eq!(ok("VORDA-Setup-kX7pQ2MwA9.exe").as_deref(), Some("kX7pQ2MwA9"), "регистр кода сохраняется");
        for bad in [
            "VORDA-Setup.exe",
            "VORDA-Setup (1).exe",
            "VORDA-Setup-Kx7Pq2mWa.exe",
            "VORDA-Setup-Kx7Pq2mWa99.exe",
            "VORDA-Setup-Kx7Pq2mWa0.exe",
            "VORDA-Setup-Kx7Pq2mWa9 (x).exe",
            "VORDA-Setup-Kx7Pq2mWa9 ().exe",
            "VORDA-Setup-Kx7Pq2mWa9(1).exe",
            "VORDA-Setup-Kx7Pq2mWa9.exe.exe",
            "Other-Setup-Kx7Pq2mWa9.exe",
            "VORDA-Setup-Kx7Pq2mWа9.exe",
            "ВОРДА-Setup-Kx7Pq2mWa9.exe",
            "VORDA-Setup-../../evil.exe",
            "uninstall.exe",
        ] {
            assert_eq!(ok(bad), None, "{bad}");
        }
    }

    #[test]
    fn resolve_prefers_valid_flag() {
        let exe = Path::new(r"C:\Users\u\Downloads\VORDA-Setup-Kx7Pq2mWa9 (1).exe");
        assert_eq!(resolve(None, Some(exe)).as_deref(), Some("Kx7Pq2mWa9"));
        assert_eq!(resolve(Some("ABCDEFGHJK"), Some(exe)).as_deref(), Some("ABCDEFGHJK"));
        assert_eq!(resolve(Some("bad"), Some(exe)).as_deref(), Some("Kx7Pq2mWa9"), "кривой --invite молча игнорируется");
        assert_eq!(resolve(Some("bad"), Some(Path::new("VORDA-Setup.exe"))), None);
        assert_eq!(resolve(None, None), None);
        assert_eq!(deep_link("Kx7Pq2mWa9"), "vorda://invite/Kx7Pq2mWa9");
    }

    #[test]
    fn pending_json() {
        let dir = tempfile::tempdir().unwrap();
        let env = layout::test_env(dir.path());
        assert!(write_pending(&env, "bad").is_err());
        let path = write_pending(&env, "Kx7Pq2mWa9").unwrap();
        assert_eq!(path, dir.path().join("Roaming").join(layout::APP_ID).join(PENDING_FILE));
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(v["schema"], 1);
        assert_eq!(v["code"], "Kx7Pq2mWa9");
        assert_eq!(v["source"], "installer");
        assert!(v["createdAt"].as_u64().unwrap() > 1_700_000_000_000);
        assert!(std::fs::read(&path).unwrap().len() < 4096, "ядро читает файл до 4 КБ");
        // Повторная установка перезаписывает файл, а не дописывает.
        write_pending(&env, "ABCDEFGHJK").unwrap();
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(v["code"], "ABCDEFGHJK");
    }
}
