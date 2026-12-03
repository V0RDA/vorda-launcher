//! Автообновление лаунчера (решение владельца 27.11): тихо в фоне, как в старом лаунчере.
//!
//! 1. Раз в 6 часов (первый раз — через минуту после старта) читается `https://playvorda.ru/download/latest.json`
//!    и подпись `latest.json.sig`: Ed25519 над `"vorda-signed-v1\nlauncher-update\n" + байты` ключом VORDA v2 —
//!    тем же офлайн-ключом владельца, что подписывает каталог для телефона (`android/tools/SignTool.java sign <ключ>
//!    launcher-update latest.json`). Без верной подписи обновление не скачивается: взлом сайта не подсунет игрокам
//!    чужой установщик. Версия не новее текущей — ничего не делаем.
//! 2. Установщик (`file` из манифеста, только `VORDA-Setup*.exe` с playvorda.ru) качается в `cache/update/<версия>/`
//!    с проверкой SHA-256 и размера (докачка после обрыва — `net`).
//! 3. Готово → событие `vorda:update` и кнопка «Перезапустить». Не нажали — обновление ставится само при закрытии
//!    лаунчера. Установщик (`--silent`) ждёт выхода лаунчера, меняет `app` атомарно (`app.new` → `app`) и при любом
//!    сбое оставляет прежнюю версию; с `--launch` сразу запускает новую.
//!
//! Только Windows: на Linux пакеты обновляет система (AppImage/.deb), там `configured: false`.
use crate::net::{self, Expect};
use crate::util::{self, Cancel, Res};
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const MANIFEST_URL: &str = "https://playvorda.ru/download/latest.json";
const DOWNLOAD_BASE: &str = "https://playvorda.ru/download/";
const PURPOSE: &str = "launcher-update";
/// Открытый ключ подписи VORDA v2 (владелец, 21.11.2026; `android/core/.../security/VordaKeys.java`,
/// `site/scripts/check-catalog-sig.mjs`). Не секрет.
const PUBLIC_KEY_HEX: &str = "a3afdff8be38fb51fab0d8ccc6de366ba7e8a6f05c1c0f564a870224c473e74e";
const MAX_INSTALLER: u64 = 600 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub version: String,
    pub file: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub current: String,
    pub latest: Option<String>,
    /// Страница скачивания — запасной путь, если автообновление не смогло
    pub url: Option<String>,
    pub configured: bool,
    /// idle | checking | downloading | ready | unsigned | error
    pub state: &'static str,
    pub ready: bool,
    pub error: Option<String>,
}

struct Inner {
    status: Status,
    installer: Option<PathBuf>,
    checked_at: u64,
}

static STATE: Mutex<Option<Inner>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Inner) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let inner = guard.get_or_insert_with(|| Inner {
        status: Status { current: env!("CARGO_PKG_VERSION").into(), latest: None, url: None, configured: cfg!(windows), state: "idle", ready: false, error: None },
        installer: None,
        checked_at: 0,
    });
    f(inner)
}

pub fn status() -> Status {
    with(|i| i.status.clone())
}

/// «2.0.10» новее «2.0.9»; нечисловые части — как 0. Только числа через точку.
pub fn newer(candidate: &str, current: &str) -> bool {
    let parse = |v: &str| v.split(['.', '-', '+']).take(4).map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    let (a, b) = (parse(candidate), parse(current));
    for k in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(k).copied().unwrap_or(0), b.get(k).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

/// Манифест `latest.json` (формат старого лаунчера): `version`, `file`, `size`, `sha256`. Всё проверяется.
pub fn parse_manifest(bytes: &[u8]) -> Res<Manifest> {
    let v: Value = serde_json::from_slice(util::strip_bom(bytes)).map_err(|_| "Описание обновления повреждено.")?;
    let version = v["version"].as_str().filter(|s| (1..=20).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit() || b == b'.')).ok_or("В описании обновления нет версии.")?;
    let file = v["file"]
        .as_str()
        .filter(|f| f.len() <= 80 && f.starts_with("VORDA-Setup") && f.ends_with(".exe") && util::valid_file_name(f) && f.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)))
        .ok_or("В описании обновления неверное имя файла.")?;
    let size = v["size"].as_u64().filter(|s| (1..=MAX_INSTALLER).contains(s)).ok_or("В описании обновления неверный размер.")?;
    let sha256 = v["sha256"].as_str().map(str::to_ascii_lowercase).filter(|s| util::is_hex(s, 64)).ok_or("В описании обновления нет SHA-256.")?;
    Ok(Manifest { version: version.into(), file: file.into(), size, sha256 })
}

fn b64(text: &str) -> Option<Vec<u8>> {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let clean: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let body = clean.strip_suffix(b"==").or_else(|| clean.strip_suffix(b"=")).unwrap_or(&clean);
    let (mut out, mut acc, mut bits) = (Vec::with_capacity(body.len() * 3 / 4), 0u32, 0);
    for &c in body {
        let v = T.iter().position(|&t| t == c)? as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// Подпись VORDA: Ed25519 над `"vorda-signed-v1\n" + назначение + "\n" + байты` (формат `SignTool.java`).
pub fn signature_ok(bytes: &[u8], signature_b64: &str, public_key_hex: &str) -> bool {
    use ed25519_dalek::{Signature, Verifier, VerifyingKey};
    let Some(key) = (0..32).map(|i| u8::from_str_radix(public_key_hex.get(i * 2..i * 2 + 2)?, 16).ok()).collect::<Option<Vec<u8>>>() else { return false };
    let Ok(key) = <[u8; 32]>::try_from(key.as_slice()) else { return false };
    let Ok(key) = VerifyingKey::from_bytes(&key) else { return false };
    let Some(sig) = b64(signature_b64).and_then(|s| <[u8; 64]>::try_from(s.as_slice()).ok()) else { return false };
    let mut message = format!("vorda-signed-v1\n{PURPOSE}\n").into_bytes();
    message.extend_from_slice(bytes);
    key.verify(&message, &Signature::from_bytes(&sig)).is_ok()
}

/// Проверить и, если есть новая подписанная версия, скачать установщик. `force` — не смотреть на «проверяли недавно».
pub async fn check(cache: &Path, force: bool) -> Status {
    if !cfg!(windows) {
        return status();
    }
    let now = util::time_ms();
    let busy = with(|i| {
        let recent = now.saturating_sub(i.checked_at) < 10 * 60 * 1000;
        let busy = matches!(i.status.state, "checking" | "downloading") || i.status.ready || (recent && !force);
        if !busy {
            i.checked_at = now;
            i.status.state = "checking";
            i.status.error = None;
        }
        busy
    });
    if busy {
        return status();
    }
    match run(cache).await {
        Ok(()) => {}
        Err(e) => with(|i| {
            i.status.state = "error";
            i.status.error = Some(e);
        }),
    }
    status()
}

async fn run(cache: &Path) -> Res<()> {
    let bytes = net::get_bytes(MANIFEST_URL, 64 * 1024, None).await?;
    let manifest = parse_manifest(&bytes)?;
    let current = env!("CARGO_PKG_VERSION");
    with(|i| {
        i.status.latest = Some(manifest.version.clone());
        i.status.url = Some("https://playvorda.ru/download".into());
    });
    if !newer(&manifest.version, current) {
        with(|i| i.status.state = "idle");
        return Ok(());
    }
    let signature = net::get_bytes(&format!("{MANIFEST_URL}.sig"), 1024, None).await.ok().map(|s| String::from_utf8_lossy(&s).into_owned());
    if !signature.as_deref().is_some_and(|s| signature_ok(&bytes, s, PUBLIC_KEY_HEX)) {
        // Не подписано ключом VORDA — сами не ставим; в настройках остаётся «Скачать» со страницы сайта
        with(|i| i.status.state = "unsigned");
        return Ok(());
    }
    let dir = cache.join("update").join(&manifest.version);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Не удалось создать папку обновления ({e})."))?;
    let dest = dir.join(&manifest.file);
    with(|i| i.status.state = "downloading");
    let url = format!("{DOWNLOAD_BASE}{}", manifest.file);
    net::download(&url, &dest, &Expect { sha256: Some(manifest.sha256.clone()), size: Some(manifest.size), sha1: None }, &Cancel::new(), &|_| {}).await?;
    // Старые скачанные версии не копим
    if let Ok(entries) = std::fs::read_dir(cache.join("update")) {
        for e in entries.filter_map(Result::ok) {
            if e.file_name().to_string_lossy() != manifest.version.as_str() {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
    with(|i| {
        i.installer = Some(dest);
        i.status.state = "ready";
        i.status.ready = true;
    });
    Ok(())
}

/// Запустить скачанный установщик отдельно от лаунчера: `--silent` (ждёт выхода лаунчера, обновляет атомарно),
/// `launch` — после установки открыть новую версию. false — обновления нет.
pub fn start_installer(launch: bool) -> bool {
    let Some(path) = with(|i| i.installer.clone().filter(|p| p.is_file())) else { return false };
    let mut cmd = std::process::Command::new(&path);
    // 30.11 (у владельца «Обновление не установилось: файл лаунчера ещё занят»): процесс наследует текущую папку
    // родителя — а это app (ярлык «Рабочая папка»). Пока установщик «стоит» в app, Windows не даёт её переименовать.
    cmd.current_dir(std::env::temp_dir());
    cmd.arg("--silent");
    // 29.11: точная папка этой копии — установщик обновит её, а не ту, что записана в реестре (две копии у владельца).
    if let Some(root) = install_root() {
        cmd.arg("--root").arg(root);
    }
    if launch {
        cmd.arg("--launch");
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP: живёт после выхода лаунчера, без окна консоли
        cmd.creation_flags(0x0000_0008 | 0x0000_0200);
    }
    let started = cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().is_ok();
    if started {
        // второй раз (выход после «Перезапустить») не запускаем
        with(|i| {
            i.installer = None;
            i.status.ready = false;
            i.status.state = "installing";
        });
    }
    started
}

/// Корень установки этой копии: `<корень>\app\VORDA.exe` → `<корень>` (только если exe лежит в папке `app`).
pub fn install_root() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let app = exe.parent()?;
    app.file_name().is_some_and(|n| n.eq_ignore_ascii_case("app")).then(|| app.parent().map(Path::to_path_buf)).flatten()
}

/// Итог прошлой тихой установки (`<корень>\update-result.json`, пишет установщик): отдаётся один раз и удаляется.
/// Новая версия видит «обновлено до …», старая (установка не вышла) — причину, а не молчание (владелец 29.11).
pub fn take_result() -> Option<Value> {
    let path = install_root()?.join("update-result.json");
    let bytes = std::fs::read(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    let mut v: Value = serde_json::from_slice(util::strip_bom(&bytes)).ok()?;
    let current = env!("CARGO_PKG_VERSION");
    if let Some(o) = v.as_object_mut() {
        o.insert("current".into(), Value::String(current.into()));
    }
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_numerically() {
        assert!(newer("2.0.10", "2.0.9"));
        assert!(newer("2.1", "2.0.99"));
        assert!(!newer("2.0.0", "2.0.0"));
        assert!(!newer("1.2.41", "2.0.0"), "манифест старого лаунчера не «обновляет» новый");
        assert!(!newer("2.0", "2.0.0"));
    }

    #[test]
    fn manifest_is_checked_field_by_field() {
        let ok = br#"{"version":"2.0.1","file":"VORDA-Setup.exe","size":20975104,"sha256":"A5B78F37BB1644AFE4ACAA45DC3B55C5B8D682F3FEB9EC3C2FA00430A1C4E4F4"}"#;
        let m = parse_manifest(ok).unwrap();
        assert_eq!((m.version.as_str(), m.file.as_str(), m.size), ("2.0.1", "VORDA-Setup.exe", 20975104));
        assert_eq!(m.sha256, "a5b78f37bb1644afe4acaa45dc3b55c5b8d682f3feb9ec3c2fa00430a1c4e4f4");
        for bad in [
            r#"{"version":"2.0.1","file":"../evil.exe","size":1,"sha256":"a5b78f37bb1644afe4acaa45dc3b55c5b8d682f3feb9ec3c2fa00430a1c4e4f4"}"#,
            r#"{"version":"2.0.1","file":"calc.exe","size":1,"sha256":"a5b78f37bb1644afe4acaa45dc3b55c5b8d682f3feb9ec3c2fa00430a1c4e4f4"}"#,
            r#"{"version":"2.0.1","file":"VORDA-Setup.exe","size":0,"sha256":"a5b78f37bb1644afe4acaa45dc3b55c5b8d682f3feb9ec3c2fa00430a1c4e4f4"}"#,
            r#"{"version":"2.0.1","file":"VORDA-Setup.exe","size":1,"sha256":"nope"}"#,
            r#"{"version":"2.0.1;rm","file":"VORDA-Setup.exe","size":1,"sha256":"a5b78f37bb1644afe4acaa45dc3b55c5b8d682f3feb9ec3c2fa00430a1c4e4f4"}"#,
        ] {
            assert!(parse_manifest(bad.as_bytes()).is_err(), "{bad}");
        }
    }

    /// Подпись в формате SignTool.java: принимается только верная, только для назначения launcher-update и только
    /// для тех же байт (ключ — тестовый, из RFC 8032, тест 1).
    #[test]
    fn signature_matches_signtool_format() {
        use ed25519_dalek::{Signer, SigningKey};
        let secret: [u8; 32] = std::array::from_fn(|i| u8::from_str_radix(&"9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60"[i * 2..i * 2 + 2], 16).unwrap());
        let key = SigningKey::from_bytes(&secret);
        let public: String = key.verifying_key().to_bytes().iter().map(|b| format!("{b:02x}")).collect();
        let body = br#"{"version":"2.0.1"}"#;
        let sign = |purpose: &str, bytes: &[u8]| {
            let mut m = format!("vorda-signed-v1\n{purpose}\n").into_bytes();
            m.extend_from_slice(bytes);
            let s = key.sign(&m).to_bytes();
            // base64 (стандартный алфавит) — как Base64.getEncoder() в SignTool
            const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
            let mut out = String::new();
            for ch in s.chunks(3) {
                let n = (ch[0] as u32) << 16 | (*ch.get(1).unwrap_or(&0) as u32) << 8 | *ch.get(2).unwrap_or(&0) as u32;
                for k in 0..4 {
                    out.push(if k <= ch.len() { T[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
                }
            }
            out
        };
        assert!(signature_ok(body, &sign("launcher-update", body), &public));
        assert!(!signature_ok(body, &sign("catalog", body), &public), "подпись каталога не годится для обновления");
        assert!(!signature_ok(br#"{"version":"9.9.9"}"#, &sign("launcher-update", body), &public));
        assert!(!signature_ok(body, "мусор", &public));
        assert!(!signature_ok(body, &sign("launcher-update", body), PUBLIC_KEY_HEX), "чужим ключом — нет");
    }
}
