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

/// «Приведи друга» (07.12): страница playvorda.ru/r/<код> ставит на «Скачать» `&ref=<код>`. Код — 3–16 знаков
/// A–Z/0–9 (как у сайта, lib/referrals.mjs); берём только с адреса скачивания playvorda.ru.
pub fn referral_from_zone(text: &str) -> Option<String> {
    let url = text.lines().find_map(|l| l.trim().strip_prefix("HostUrl=")).map(str::trim)?;
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let (host, path) = rest.split_once('/')?;
    let host = host.to_ascii_lowercase();
    if host != "playvorda.ru" && !host.ends_with(".playvorda.ru") {
        return None;
    }
    let query = path.split_once('?')?.1.split('#').next().unwrap_or("");
    let code = query.split('&').find_map(|pair| pair.strip_prefix("ref="))?.to_ascii_uppercase();
    ((3..=16).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())).then_some(code)
}

fn zone_text(exe: &Path) -> Option<String> {
    let mut stream = exe.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    let bytes = std::fs::read(PathBuf::from(stream)).ok()?;
    (bytes.len() <= 16 * 1024).then(|| String::from_utf8_lossy(&bytes).into_owned())
}

pub const REF_FILE: &str = "pending-ref.json";

#[derive(Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PendingRef {
    pub schema: u32,
    pub code: String,
    pub created_at: u64,
}

/// Код друга для лаунчера: `%APPDATA%/ru.playvorda.launcher/pending-ref.json`. Лаунчер применит его после входа
/// (один раз, app/src-tauri/src/lib.rs take_pending_ref) — так друг засчитывается, даже если код никто не вводил.
pub fn hand_over_ref(env: &Env) -> Option<PathBuf> {
    let code = referral_from_zone(&zone_text(&std::env::current_exe().ok()?)?)?;
    let path = env.appdata.join(layout::APP_ID).join(REF_FILE);
    store::write_json(&path, &PendingRef { schema: 1, code, created_at: store::now_ms() }).ok()?;
    Some(path)
}

/// Источник этой установки: приглашение по коду — `invite`, иначе метка у файла установщика.
pub fn resolve(exe: Option<&Path>, invited: bool) -> Option<&'static str> {
    if invited {
        return Some("invite");
    }
    from_zone_identifier(&zone_text(exe?)?)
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
    fn referral_code_from_download_link() {
        let zone = "[ZoneTransfer]
ZoneId=3
ReferrerUrl=https://playvorda.ru/r/P2RFL9
HostUrl=https://playvorda.ru/download/VORDA-Setup.exe?src=invite&ref=p2rfl9
";
        assert_eq!(referral_from_zone(zone).as_deref(), Some("P2RFL9"));
        assert_eq!(from_zone_identifier(zone), Some("invite"), "источник воронки не сломан");
        for bad in [
            "HostUrl=https://evil.example/VORDA-Setup.exe?ref=P2RFL9",
            "HostUrl=https://playvorda.ru.evil.example/x?ref=P2RFL9",
            "HostUrl=https://playvorda.ru/download/VORDA-Setup.exe?ref=<b>",
            "HostUrl=https://playvorda.ru/download/VORDA-Setup.exe?ref=AB",
            "HostUrl=https://playvorda.ru/download/VORDA-Setup.exe?ref=ABCDEFGHIJKLMNOPQ",
            "HostUrl=https://playvorda.ru/download/VORDA-Setup.exe",
            "",
        ] {
            assert_eq!(referral_from_zone(bad), None, "{bad}");
        }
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
