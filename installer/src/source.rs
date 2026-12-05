//! Откуда пришёл игрок — для воронки новых игроков (docs/handoff/funnel.md). Страница сайта ставит на ссылку
//! «Скачать» одно слово: `/download/VORDA-Setup.exe?src=tiktok`. Браузер, сохраняя файл, записывает адрес
//! скачивания в метку Windows `Zone.Identifier` (строка `HostUrl=`) — её установщик и читает у своего же файла.
//! Сети не нужно, имя файла не меняется. Приглашение друга (код в имени файла) — всегда `invite`.
//!
//! После установки слово уходит лаунчеру файлом `%APPDATA%\ru.playvorda.launcher\install-source.json`; лаунчер
//! берёт его в отчёт «Анонимной статистики», только если она включена (app/src-tauri/src/usage.rs).

use crate::layout::{self, Env};
use crate::store;
use serde::Serialize;
use std::path::{Path, PathBuf};

pub const SOURCE_FILE: &str = "install-source.json";
/// Тот же список, что у сайта (public/shared/funnel-source.mjs) и ядра (usage.rs).
pub const SOURCES: &[&str] = &["tiktok", "search", "invite", "youtube", "telegram", "vk", "discord", "direct", "other"];

/// Слово из `src=` в адресе скачивания с playvorda.ru, если оно из списка.
fn from_url(url: &str) -> Option<&'static str> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.to_ascii_lowercase();
    if host != "playvorda.ru" && !host.ends_with(".playvorda.ru") {
        return None;
    }
    let (_, query) = path.split_once('?')?;
    let query = query.split('#').next().unwrap_or("");
    let value = query.split('&').find_map(|pair| pair.strip_prefix("src="))?;
    SOURCES.iter().copied().find(|s| *s == value)
}

/// Разбор метки `Zone.Identifier` (ini, обычно CRLF): сначала `HostUrl`, потом `ReferrerUrl`.
pub fn from_zone_identifier(text: &str) -> Option<&'static str> {
    let field = |name: &str| text.lines().find_map(|l| l.trim().strip_prefix(name)).map(str::trim);
    if let Some(src) = field("HostUrl=").and_then(from_url) {
        return Some(src);
    }
    // Скачал со страницы приглашения без метки на ссылке: страница /i/<код> — это приглашение друга.
    let referrer = field("ReferrerUrl=")?;
    let rest = referrer.strip_prefix("https://")?;
    let (host, path) = rest.split_once('/')?;
    (host.eq_ignore_ascii_case("playvorda.ru") && (path.starts_with("i/") || path.starts_with("r/") || path.starts_with("ref/"))).then_some("invite")
}

/// Источник этой установки: приглашение по коду — `invite`, иначе метка у файла установщика.
pub fn resolve(exe: Option<&Path>, invited: bool) -> Option<&'static str> {
    if invited {
        return Some("invite");
    }
    let exe = exe?;
    let mut stream = exe.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    let bytes = std::fs::read(PathBuf::from(stream)).ok()?;
    if bytes.len() > 16 * 1024 {
        return None;
    }
    from_zone_identifier(&String::from_utf8_lossy(&bytes))
}

#[derive(Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Source<'a> {
    pub schema: u32,
    pub source: &'a str,
    pub created_at: u64,
}

pub fn source_file(env: &Env) -> PathBuf {
    env.appdata.join(layout::APP_ID).join(SOURCE_FILE)
}

/// Записать слово для лаунчера. Уже лежит файл (переустановка, обновление) — не трогаем: важна первая установка.
pub fn hand_over(env: &Env, invited: bool) -> Option<PathBuf> {
    let path = source_file(env);
    if path.exists() {
        return None;
    }
    let source = resolve(std::env::current_exe().ok().as_deref(), invited)?;
    store::write_json(&path, &Source { schema: 1, source, created_at: store::now_ms() }).ok()?;
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_url_with_source_word() {
        let zone = "[ZoneTransfer]\r\nZoneId=3\r\nReferrerUrl=https://playvorda.ru/download\r\nHostUrl=https://playvorda.ru/download/VORDA-Setup.exe?src=tiktok\r\n";
        assert_eq!(from_zone_identifier(zone), Some("tiktok"));
        assert_eq!(from_zone_identifier("[ZoneTransfer]\nHostUrl=https://www.playvorda.ru/download/VORDA-Setup.exe?x=1&src=search#a\n"), Some("search"));
    }

    #[test]
    fn foreign_hosts_and_unknown_words_are_ignored() {
        assert_eq!(from_zone_identifier("HostUrl=https://evil.example/VORDA-Setup.exe?src=tiktok"), None);
        assert_eq!(from_zone_identifier("HostUrl=https://playvorda.ru.evil.example/x?src=tiktok"), None);
        assert_eq!(from_zone_identifier("HostUrl=https://playvorda.ru/download/VORDA-Setup.exe?src=<script>"), None);
        assert_eq!(from_zone_identifier("HostUrl=https://playvorda.ru/download/VORDA-Setup.exe"), None);
        assert_eq!(from_zone_identifier("[ZoneTransfer]\nZoneId=3\nHostUrl=about:internet\n"), None, "режим инкогнито");
        assert_eq!(from_zone_identifier(""), None);
    }

    #[test]
    fn invite_page_referrer() {
        assert_eq!(from_zone_identifier("ReferrerUrl=https://playvorda.ru/i/Kx7Pq2mWa9\nHostUrl=https://playvorda.ru/download/VORDA-Setup.exe"), Some("invite"));
        assert_eq!(resolve(None, true), Some("invite"));
        assert_eq!(resolve(None, false), None);
    }

    #[cfg(windows)]
    #[test]
    fn reads_own_mark_of_the_web() {
        let dir = tempfile_dir();
        let exe = dir.join("VORDA-Setup.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        let mut stream = exe.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        if std::fs::write(PathBuf::from(&stream), "[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=https://playvorda.ru/download/VORDA-Setup.exe?src=youtube\r\n").is_ok() {
            assert_eq!(resolve(Some(&exe), false), Some("youtube"));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    fn tempfile_dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!("vorda-source-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
}
