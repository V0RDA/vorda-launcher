//! VORDA Genesis в ядре (docs/genesis/SPEC.md §3.1, §3.5; docs/handoff/genesis.md).
//!
//! Проект Genesis — ДАННЫЕ (JSON по схеме 2.0), не код. Ядро скачивает пакет только с playvorda.ru (маршрут
//! `genesis/projects/<id>/install` через белый список account.rs), сверяет sha256 канонической записи и подпись сайта
//! (Ed25519 над «vorda-genesis-v1.<sha256>»), кладёт проект в сборку «Genesis»: `<сборка>/genesis/projects/<id>/project.json`.
//! В игре его читает подписанный VORDA Genesis Runtime (mod/genesis), который ещё раз обрезает все значения по пределам.
//! jar Runtime при запуске подкладывается в mods/ из папки лаунчера (`<данные>/genesis/vorda-genesis-runtime.jar`).
//! 29.11 (владелец: «нажал играть — модов нет»): jar скачивается с сайта по манифесту `/download/genesis/manifest.json`
//! (только https playvorda.ru, сверка sha256 и размера), и в сборку ставится Fabric API — без него Runtime не грузится.
use crate::util::{self, Cancel, Res};
use ed25519_dalek::{Signature, VerifyingKey};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

/// Предел одного проекта (канонический JSON с моделями существ).
pub const MAX_PROJECT: usize = 400 * 1024;
/// Проектов в одной сборке (SPEC §3.1: ≤ 8).
pub const MAX_PROJECTS: usize = 8;
pub const RUNTIME_JAR: &str = "vorda-genesis-runtime.jar";
const SIG_PREFIX: &str = "vorda-genesis-v1.";
/// Публичные ключи подписи проектов (Ed25519, 32 байта в base64url). Пусто — подпись пока не требуется: ключ выпускает
/// владелец вместе с выкладкой Genesis; после этого неподписанный пакет не ставится.
pub const SITE_KEYS: &[&str] = &[];

#[derive(Debug, Clone)]
pub struct Package {
    pub slug: String,
    pub name: String,
    pub revision: u64,
    pub text: String,
    pub sha256: String,
    pub signature: Option<String>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn sha256_hex(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}
fn b64u(text: &str) -> Option<Vec<u8>> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return None;
    }
    let val = |b: u8| -> u32 {
        match b {
            b'A'..=b'Z' => (b - b'A') as u32,
            b'a'..=b'z' => (b - b'a') as u32 + 26,
            b'0'..=b'9' => (b - b'0') as u32 + 52,
            b'-' => 62,
            _ => 63,
        }
    };
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    for chunk in bytes.chunks(4) {
        let mut n = 0u32;
        for (i, &b) in chunk.iter().enumerate() {
            n |= val(b) << (18 - 6 * i);
        }
        out.push((n >> 16) as u8);
        if chunk.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(n as u8);
        }
    }
    Some(out)
}
fn valid_slug(s: &str) -> bool {
    (2..=32).contains(&s.len()) && s.as_bytes()[0].is_ascii_lowercase() && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// Проверка пакета с сайта: размер, sha256 ровно полученного текста, подпись (если ключи вшиты), формат проекта.
pub fn verify(text: &str, sha256: &str, signature: Option<&str>, keys: &[&str]) -> Res<Package> {
    if text.is_empty() || text.len() > MAX_PROJECT {
        return Err("Проект Genesis пустой или слишком большой.".into());
    }
    let sum = sha256_hex(text.as_bytes());
    if !sum.eq_ignore_ascii_case(sha256) {
        return Err("Проект Genesis повреждён при загрузке (не сходится контрольная сумма). Попробуй ещё раз.".into());
    }
    if !keys.is_empty() {
        let sig = signature
            .and_then(b64u)
            .and_then(|s| <[u8; 64]>::try_from(s.as_slice()).ok())
            .ok_or("Проект Genesis не подписан сайтом VORDA — такой не ставится.")?;
        let message = format!("{SIG_PREFIX}{sum}");
        let ok = keys.iter().any(|k| {
            b64u(k)
                .and_then(|raw| <[u8; 32]>::try_from(raw.as_slice()).ok())
                .and_then(|raw| VerifyingKey::from_bytes(&raw).ok())
                .is_some_and(|key| key.verify_strict(message.as_bytes(), &Signature::from_bytes(&sig)).is_ok())
        });
        if !ok {
            return Err("Подпись проекта Genesis не сходится — такой не ставится.".into());
        }
    }
    let value: Value = serde_json::from_str(text).map_err(|_| "Проект Genesis не читается.")?;
    let p = value.as_object().ok_or("Проект Genesis не читается.")?;
    let format = p.get("format").and_then(Value::as_str).unwrap_or_default();
    if !matches!(format, "vorda.genesis/1.0" | "vorda.genesis/2.0") {
        return Err("Этот проект Genesis для более новой версии лаунчера. Обнови лаунчер.".into());
    }
    if p.get("minecraft").and_then(Value::as_str) != Some("1.21.1") || p.get("loader").and_then(Value::as_str) != Some("fabric") {
        return Err("Проект Genesis не для Fabric 1.21.1.".into());
    }
    let slug = p.get("id").and_then(Value::as_str).filter(|s| valid_slug(s)).ok_or("У проекта Genesis неверный id.")?.to_string();
    let name = util::clean_text(p.get("name").and_then(Value::as_str).unwrap_or(&slug), 48);
    let revision = p.get("revision").and_then(Value::as_u64).unwrap_or(1);
    Ok(Package { slug, name, revision, text: text.to_string(), sha256: sum, signature: signature.map(str::to_string) })
}

fn projects_dir(game: &Path) -> PathBuf {
    game.join("genesis").join("projects")
}

/// Проекты, лежащие в сборке (id папок с project.json).
pub fn projects(game: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(projects_dir(game)) else { return Vec::new() };
    let mut out: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().join("project.json").is_file())
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .filter(|s| valid_slug(s))
        .collect();
    out.sort();
    out
}

/// Кладёт проверенный пакет в сборку. Тот же id — новая ревизия поверх старой (мир не трогается).
pub fn install(game: &Path, pkg: &Package) -> Res<PathBuf> {
    let present = projects(game);
    if !present.contains(&pkg.slug) && present.len() >= MAX_PROJECTS {
        return Err(format!("В сборке Genesis уже {MAX_PROJECTS} проектов. Удали лишний, чтобы поставить новый."));
    }
    let dir = projects_dir(game).join(&pkg.slug);
    fs::create_dir_all(&dir).map_err(|_| "Не удалось создать папку проекта Genesis.")?;
    util::atomic_write(&dir.join("project.json"), pkg.text.as_bytes())?;
    util::atomic_write(&dir.join("project.sha256"), pkg.sha256.as_bytes())?;
    match &pkg.signature {
        Some(sig) => util::atomic_write(&dir.join("project.sig"), sig.as_bytes())?,
        None => {
            let _ = fs::remove_file(dir.join("project.sig"));
        }
    }
    Ok(dir)
}

pub fn remove(game: &Path, slug: &str) -> Res<()> {
    if !valid_slug(slug) {
        return Err("Неверный id проекта.".into());
    }
    let dir = projects_dir(game).join(slug);
    if dir.is_dir() {
        fs::remove_dir_all(&dir).map_err(|_| "Не удалось удалить проект Genesis — закрой игру.")?;
    }
    Ok(())
}

/// Перед запуском: есть проекты — в mods/ лежит актуальный jar Runtime (из папки лаунчера); нет проектов — нашего jar нет.
/// Возвращает, стоит ли Runtime.
pub fn ensure_runtime(data_root: &Path, game: &Path) -> Res<bool> {
    let mods = game.join("mods");
    let target = mods.join(RUNTIME_JAR);
    if projects(game).is_empty() {
        if target.is_file() {
            fs::remove_file(&target).map_err(|_| "Не удалось убрать VORDA Genesis Runtime из модов.")?;
        }
        return Ok(false);
    }
    let source = data_root.join("genesis").join(RUNTIME_JAR);
    let Ok(bytes) = fs::read(&source) else { return Ok(target.is_file()) };
    let same = fs::read(&target).map(|old| sha256_hex(&old) == sha256_hex(&bytes)).unwrap_or(false);
    if !same {
        fs::create_dir_all(&mods).map_err(|_| "Папка модов сборки недоступна.")?;
        util::atomic_write(&target, &bytes)?;
    }
    Ok(true)
}

const RUNTIME_MANIFEST: &str = "https://playvorda.ru/download/genesis/manifest.json";
const MAX_RUNTIME: u64 = 32 * 1024 * 1024;
/// Версия Minecraft сборки Genesis (Runtime собран под Fabric 1.21.1).
pub const GENESIS_MINECRAFT: &str = "1.21.1";

/// `{schemaVersion:1, version, file, size, sha256, url}` — манифест Runtime на сайте.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RuntimeManifest {
    pub schema_version: u32,
    pub version: String,
    pub file: String,
    pub size: u64,
    pub sha256: String,
    pub url: String,
}

/// Проверка манифеста: только https playvorda.ru, sha256 из 64 hex, разумный размер.
pub fn runtime_url(m: &RuntimeManifest) -> Option<String> {
    let sha = m.sha256.to_ascii_lowercase();
    if m.schema_version != 1 || !util::is_hex(&sha, 64) || m.size == 0 || m.size > MAX_RUNTIME {
        return None;
    }
    let url = if m.url.starts_with('/') && !m.url.starts_with("//") { format!("https://playvorda.ru{}", m.url) } else { m.url.clone() };
    let parsed = url::Url::parse(&url).ok()?;
    (parsed.scheme() == "https" && matches!(parsed.host_str(), Some("playvorda.ru" | "www.playvorda.ru")) && parsed.port().is_none()).then_some(url)
}

/// Свежий Runtime с сайта в `<данные>/genesis/`: уже такой же (sha256 совпал) — без скачивания. Без сети — что есть.
pub fn update_runtime(data_root: &Path, cancel: &Cancel) -> Res<bool> {
    let local = data_root.join("genesis").join(RUNTIME_JAR);
    let http = crate::link::nexus::http_client()?;
    let response = http
        .get(RUNTIME_MANIFEST)
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|_| "Сайт VORDA не отдал VORDA Genesis Runtime — проверь интернет.")?;
    let bytes = crate::link::nexus::read_capped(response, 64 * 1024, cancel)?;
    let manifest: RuntimeManifest = serde_json::from_slice(util::strip_bom(&bytes)).map_err(|_| "Манифест VORDA Genesis Runtime не распознан.")?;
    let url = runtime_url(&manifest).ok_or("Манифест VORDA Genesis Runtime не прошёл проверку.")?;
    let want = manifest.sha256.to_ascii_lowercase();
    if fs::read(&local).is_ok_and(|old| sha256_hex(&old) == want) {
        return Ok(false);
    }
    let response = http
        .get(url.as_str())
        .timeout(std::time::Duration::from_secs(120))
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|_| "Не удалось скачать VORDA Genesis Runtime.")?;
    let jar = crate::link::nexus::read_capped(response, MAX_RUNTIME, cancel)?;
    if jar.len() as u64 != manifest.size || sha256_hex(&jar) != want {
        return Err("Контрольная сумма VORDA Genesis Runtime не совпала — файл не поставлен.".into());
    }
    fs::create_dir_all(local.parent().ok_or("Папка лаунчера недоступна.")?).map_err(|_| "Папка лаунчера недоступна.")?;
    util::atomic_write(&local, &jar)?;
    Ok(true)
}

/// Всё для запуска сборки с проектами Genesis: свежий Runtime с сайта, Fabric API, jar в mods/.
/// Проекты есть, а Runtime так и не появился — ошибка: без него игра запустится пустой, как было у владельца 29.11.
pub fn prepare_for_launch(data_root: &Path, game: &Path, cancel: &Cancel) -> Res<bool> {
    if projects(game).is_empty() {
        return ensure_runtime(data_root, game);
    }
    let fetched = update_runtime(data_root, cancel);
    let api = crate::link::nexus::ensure_fabric_api(&game.join("mods"), GENESIS_MINECRAFT, cancel);
    let ready = ensure_runtime(data_root, game)?;
    if !ready {
        return Err(fetched.err().unwrap_or_else(|| "VORDA Genesis Runtime не найден — проверь интернет и нажми «Играть» ещё раз.".into()));
    }
    api.map_err(|e| format!("Fabric API для VORDA Genesis: {e}"))?;
    Ok(true)
}

/// Сборка Genesis — та, у которой в описании `"genesis": true`.
pub fn is_genesis(manifest: &Map<String, Value>) -> bool {
    manifest.get("genesis").and_then(Value::as_bool) == Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    const P: &str = r#"{"format":"vorda.genesis/2.0","id":"hollow_whisper","loader":"fabric","minecraft":"1.21.1","name":"Тот, кто шепчет","revision":3}"#;
    fn b64u_enc(bytes: &[u8]) -> String {
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut out = String::new();
        for c in bytes.chunks(3) {
            let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            for i in 0..c.len() + 1 {
                out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
            }
        }
        out
    }

    #[test]
    fn verify_checks_sum_format_and_signature() {
        let sum = sha256_hex(P.as_bytes());
        let pkg = verify(P, &sum, None, &[]).unwrap();
        assert_eq!((pkg.slug.as_str(), pkg.revision, pkg.name.as_str()), ("hollow_whisper", 3, "Тот, кто шепчет"));
        assert!(verify(P, &"0".repeat(64), None, &[]).is_err());
        let other = P.replace("1.21.1", "1.20.1");
        assert!(verify(&other, &sha256_hex(other.as_bytes()), None, &[]).is_err());
        let bad_id = P.replace("hollow_whisper", "../evil");
        assert!(verify(&bad_id, &sha256_hex(bad_id.as_bytes()), None, &[]).is_err());
        // подпись сайта
        let key = SigningKey::from_bytes(&[7u8; 32]);
        let public = b64u_enc(key.verifying_key().as_bytes());
        let sig = b64u_enc(&key.sign(format!("{SIG_PREFIX}{sum}").as_bytes()).to_bytes());
        assert!(verify(P, &sum, Some(&sig), &[public.as_str()]).is_ok());
        assert!(verify(P, &sum, None, &[public.as_str()]).is_err(), "ключ вшит — без подписи нельзя");
        let wrong = b64u_enc(&SigningKey::from_bytes(&[9u8; 32]).sign(format!("{SIG_PREFIX}{sum}").as_bytes()).to_bytes());
        assert!(verify(P, &sum, Some(&wrong), &[public.as_str()]).is_err());
    }

    #[test]
    fn runtime_manifest_only_from_playvorda_https() {
        let ok = |url: &str| RuntimeManifest { schema_version: 1, version: "0.1.0".into(), file: "x.jar".into(), size: 10, sha256: "a".repeat(64), url: url.into() };
        assert_eq!(runtime_url(&ok("/download/genesis/x.jar")).as_deref(), Some("https://playvorda.ru/download/genesis/x.jar"));
        assert!(runtime_url(&ok("https://playvorda.ru/download/genesis/x.jar")).is_some());
        for bad in ["http://playvorda.ru/x.jar", "https://evil.example/x.jar", "//evil.example/x.jar", "https://playvorda.ru:8443/x.jar", "https://playvorda.ru.evil.example/x.jar"] {
            assert!(runtime_url(&ok(bad)).is_none(), "{bad}");
        }
        let mut m = ok("/x.jar");
        m.sha256 = "zz".into();
        assert!(runtime_url(&m).is_none());
        let mut m = ok("/x.jar");
        m.size = MAX_RUNTIME + 1;
        assert!(runtime_url(&m).is_none());
    }

    #[test]
    fn install_limits_and_runtime_follows_projects() {
        let root = tempfile::tempdir().unwrap();
        let game = root.path().join("instances").join("genesis");
        fs::create_dir_all(game.join("mods")).unwrap();
        let pkg = verify(P, &sha256_hex(P.as_bytes()), None, &[]).unwrap();
        install(&game, &pkg).unwrap();
        assert_eq!(projects(&game), vec!["hollow_whisper".to_string()]);
        // Runtime: нет jar в папке лаунчера — не ставится; есть — копируется; проектов нет — убирается
        assert!(!ensure_runtime(root.path(), &game).unwrap());
        fs::create_dir_all(root.path().join("genesis")).unwrap();
        fs::write(root.path().join("genesis").join(RUNTIME_JAR), b"jar").unwrap();
        assert!(ensure_runtime(root.path(), &game).unwrap());
        assert_eq!(fs::read(game.join("mods").join(RUNTIME_JAR)).unwrap(), b"jar");
        remove(&game, "hollow_whisper").unwrap();
        assert!(!ensure_runtime(root.path(), &game).unwrap());
        assert!(!game.join("mods").join(RUNTIME_JAR).exists());
        for i in 0..MAX_PROJECTS {
            let t = P.replace("hollow_whisper", &format!("proj_{i}"));
            install(&game, &verify(&t, &sha256_hex(t.as_bytes()), None, &[]).unwrap()).unwrap();
        }
        let extra = P.replace("hollow_whisper", "one_more");
        assert!(install(&game, &verify(&extra, &sha256_hex(extra.as_bytes()), None, &[]).unwrap()).is_err());
        assert!(remove(&game, "../x").is_err());
    }
}
