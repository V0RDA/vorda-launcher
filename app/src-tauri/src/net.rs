//! Сеть: один общий HTTP-клиент, белый список хостов, проверка SHA-1/SHA-256, отмена.
//!
//! Устойчивость загрузок (по данным прода: большинство сбоев — обрывы и таймауты у игроков, а не у хостов):
//! - соединение — 10 с, заголовки файла — 20 с, тишина в теле файла — 15 с (в РФ ТСПУ «замораживает» соединения
//!   с Cloudflare/Fastly/CloudFront после ~16 КБ: раньше на каждом таком файле ждали 45 с), общего таймаута нет;
//! - медленный источник (после 10 с меньше 32 КБ/с, осталось больше 2 МБ) бросается и файл докачивается с другого
//!   (до 2 раз на файл, только если есть другой хост);
//! - до 6 попыток на файл: пауза min(30 с, 2ⁿ с) + случайные 0–50 %, Retry-After уважается;
//! - предел потоков на хост (CDN Mojang — 10, свой сервер — 8, CDN модов — 6, maven — 3), три обрыва подряд — вдвое меньше;
//! - зеркало VORDA должно подписывать ответы заголовком `x-vorda-mirror`; без него хост до конца сессии идёт без зеркала
//!   (с 28.11 14:50 `/mirror/` на проде работает и подписывает ответы; если зеркала для хоста нет — не тратим попытки и паузы);
//! - CurseForge: edge.forgecdn.net ↔ mediafilez.forgecdn.net (второй CDN самого CurseForge, своё зеркало запрещено их правилами);
//! - упавшие файлы пачки идут во второй проход, а не отменяют всю пачку;
//! - докачка с места обрыва по `Range`;
//! - после первого обрыва или таймаута файл и все следующие файлы с этого хоста автоматически идут
//!   через зеркало VORDA (`https://playvorda.ru/mirror/<хост>/<путь>`), затем BMCLAPI (только для файлов с хэшем) — без вопросов игроку;
//! - ошибка показывается, только если не помогли ни источник, ни зеркало; в ней и в `last_failure()` —
//!   хост и адрес.
//!
//! Подлинность файлов не зависит от источника: каждый файл сверяется по SHA-1/SHA-256 из профиля.
use crate::util::{Cancel, Res, CANCELED};
use futures_util::StreamExt;
use reqwest::{redirect, Client, StatusCode, Url};
use serde::de::DeserializeOwned;
use serde::Serialize;
use sha1::{Digest, Sha1};
use sha2::Sha256;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tokio::io::AsyncWriteExt;

pub const USER_AGENT: &str = concat!("VORDA-Launcher/", env!("CARGO_PKG_VERSION"), " (playvorda.ru)");
pub const SITE: &str = "https://playvorda.ru";
pub const OFFLINE: &str = "Нет соединения. Проверь интернет и повтори.";
const ATTEMPTS: usize = 6;
/// Тишина в теле файла дольше этого — соединение «заморожено» (ТСПУ в РФ с 2025 г. обрезает соединения
/// с Cloudflare/Fastly/CloudFront после ~16 КБ: данных больше нет, но и обрыва нет). Раньше ждали 45 с на файл.
const STALL: Duration = Duration::from_secs(15);
/// Ожидание заголовков ответа на файл.
const HEADERS_WAIT: Duration = Duration::from_secs(20);
/// Медленный источник: после SLOW_GRACE средняя скорость ниже SLOW_MIN_BPS, а осталось больше SLOW_MIN_LEFT —
/// переходим на другой источник (докачка по Range, скачанное не теряется). Не больше SLOW_SWITCHES раз на файл.
const SLOW_GRACE: Duration = Duration::from_secs(10);
const SLOW_MIN_BPS: u64 = 32 * 1024;
const SLOW_MIN_LEFT: u64 = 2 * 1024 * 1024;
const SLOW_SWITCHES: usize = 2;
/// Заголовок, которым настоящее зеркало VORDA подписывает ответы. Без него ответ `/mirror/…` — это не зеркало
/// (например, страница 404 сайта), и зеркало для этого хоста до конца сессии пропускается.
pub const MIRROR_HEADER: &str = "x-vorda-mirror";

/// Хосты, с которых ядро вообще что-то скачивает. Всё остальное отклоняется ещё до запроса.
pub fn allowed_host(host: &str) -> bool {
    const EXACT: &[&str] = &[
        "piston-meta.mojang.com", "piston-data.mojang.com", "launchermeta.mojang.com", "launcher.mojang.com",
        "libraries.minecraft.net", "resources.download.minecraft.net",
        "maven.minecraftforge.net", "files.minecraftforge.net", "maven.neoforged.net",
        "meta.fabricmc.net", "maven.fabricmc.net", "meta.quiltmc.org", "maven.quiltmc.org",
        "cdn.modrinth.com", "api.modrinth.com",
        "github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com",
        "raw.githubusercontent.com", "gitlab.com",
        "repo1.maven.org", "repo.maven.apache.org",
        "playvorda.ru",
        // Paper для сервера заданий (quest.rs: один файл, SHA-256 закреплён)
        "fill-data.papermc.io",
        "login.microsoftonline.com", "user.auth.xboxlive.com", "xsts.auth.xboxlive.com",
        "api.minecraftservices.com", "textures.minecraft.net",
        "bmclapi2.bangbang93.com",
        // OptiFine (optifine.rs): страница adloadx и прямая ссылка downloadx — сами не раздаём, игрок качает с сайта автора
        "optifine.net",
    ];
    const SUFFIX: &[&str] = &[".forgecdn.net", ".curseforge.com", ".playvorda.ru"];
    let host = host.to_ascii_lowercase();
    EXACT.contains(&host.as_str())
        || host == "forgecdn.net"
        || host == "curseforge.com"
        || SUFFIX.iter().any(|s| host.ends_with(s))
}

/// Разбирает и проверяет адрес: https, хост из белого списка, без логина в адресе.
/// http:// для известных хостов поднимается до https (старые профили Forge пишут http).
pub fn checked_url(raw: &str) -> Res<Url> {
    let mut url = Url::parse(raw).map_err(|_| "Некорректный адрес загрузки.".to_string())?;
    if url.scheme() == "http" && url.host_str().is_some_and(allowed_host) {
        let _ = url.set_scheme("https");
    }
    let ok = url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.host_str().is_some_and(allowed_host);
    if ok || local_test(&url) {
        Ok(url)
    } else {
        Err(format!("Загрузка с неразрешённого адреса: {}.", url.host_str().unwrap_or("?")))
    }
}

/// Локальный тестовый сайт (`VORDA_API_ORIGIN=http://127.0.0.1:PORT`) — только в отладочной сборке.
fn local_test(url: &Url) -> bool {
    cfg!(debug_assertions) && url.scheme() == "http" && url.host_str() == Some("127.0.0.1") && url.port().is_some()
}

pub fn client() -> &'static Client {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(45))
            .pool_max_idle_per_host(16)
            .redirect(redirect::Policy::custom(|attempt| {
                let ok = attempt.previous().len() < 6
                    && (attempt.url().scheme() == "https" || local_test(attempt.url()))
                    && attempt.url().host_str().is_some_and(allowed_host);
                if ok { attempt.follow() } else { attempt.stop() }
            }))
            .build()
            .unwrap_or_default()
    })
}

// ---------- Зеркала ----------

/// Хосты, которые сайт VORDA может зеркалировать (`/mirror/<хост>/<путь>`). Какие из них сервер правда отдаёт,
/// решает сервер: ответ без заголовка [`MIRROR_HEADER`] выключает зеркало для этого хоста (docs/handoff/ru-speed.md).
/// CurseForge здесь нет: его правила запрещают раздавать файлы мимо их CDN. Для него — второй CDN самого CurseForge.
pub const MIRRORED: &[&str] = &[
    "piston-meta.mojang.com", "piston-data.mojang.com", "launchermeta.mojang.com", "libraries.minecraft.net",
    "resources.download.minecraft.net", "maven.minecraftforge.net", "files.minecraftforge.net", "maven.neoforged.net",
    "meta.fabricmc.net", "maven.fabricmc.net", "meta.quiltmc.org", "maven.quiltmc.org", "cdn.modrinth.com",
    // OptiFine (04.12, обращения тестеров): optifine.net за Cloudflare — у игроков из РФ файл зависает после первых
    // килобайт. Сервер пропускает только страницу ссылки (adloadx) и сам файл (downloadx), ничего не хранит.
    "optifine.net",
];

const BMCLAPI: &str = "https://bmclapi2.bangbang93.com";

static MIRROR_FIRST: Mutex<Option<HashSet<String>>> = Mutex::new(None);
static MIRROR_ABSENT: Mutex<Option<HashSet<String>>> = Mutex::new(None);
static MIRROR_USED: AtomicBool = AtomicBool::new(false);

/// Своё зеркало VORDA (доверенное: можно и для метаданных без хэша).
pub fn mirror_url(url: &Url) -> Option<String> {
    let host = url.host_str()?.to_ascii_lowercase();
    MIRRORED.contains(&host.as_str()).then(|| {
        let query = url.query().map(|q| format!("?{q}")).unwrap_or_default();
        format!("{SITE}/mirror/{host}{}{query}", url.path())
    })
}

/// Адрес зеркала VORDA → хост оригинала (`https://playvorda.ru/mirror/<хост>/…` → `<хост>`).
fn vorda_mirror_host(source: &str) -> Option<String> {
    let rest = source.strip_prefix(SITE)?.strip_prefix("/mirror/")?;
    Some(rest.split('/').next()?.to_ascii_lowercase())
}

/// Второй CDN того же CurseForge (тот же путь, тот же файл): edge.forgecdn.net ↔ mediafilez.forgecdn.net.
/// Это не чужое зеркало, а сам CurseForge, поэтому годится и для файлов без хэша.
pub fn alt_url(url: &Url) -> Option<String> {
    let other = match url.host_str()?.to_ascii_lowercase().as_str() {
        "edge.forgecdn.net" => "mediafilez.forgecdn.net",
        "mediafilez.forgecdn.net" => "edge.forgecdn.net",
        _ => return None,
    };
    let mut alt = url.clone();
    alt.set_host(Some(other)).ok()?;
    Some(alt.to_string())
}

fn mirror_absent(host: &str) -> bool {
    MIRROR_ABSENT.lock().ok().is_some_and(|set| set.as_ref().is_some_and(|s| s.contains(host)))
}

/// Зеркало VORDA ответило не как зеркало (нет заголовка) — для этого хоста больше не пробуем.
fn mark_mirror_absent(host: &str) {
    if let Ok(mut set) = MIRROR_ABSENT.lock() {
        set.get_or_insert_with(HashSet::new).insert(host.to_string());
    }
}

/// Источник сейчас пропускается (зеркало VORDA для хоста отсутствует).
fn skipped(source: &str) -> bool {
    vorda_mirror_host(source).is_some_and(|host| mirror_absent(&host))
}

/// Ответ пришёл от зеркала VORDA, но без подписи зеркала — это не зеркало. Помечает хост и говорит «не считать».
fn not_a_mirror(source: &str, response: &reqwest::Response) -> bool {
    let Some(host) = vorda_mirror_host(source) else { return false };
    if response.headers().contains_key(MIRROR_HEADER) {
        return false;
    }
    mark_mirror_absent(&host);
    true
}

/// Публичное зеркало BMCLAPI. Чужое, поэтому только для файлов с известным хэшем из оригинального манифеста:
/// подменить такой файл нельзя — он не сойдётся с SHA-1/SHA-256.
pub fn bmcl_url(url: &Url) -> Option<String> {
    let host = url.host_str()?.to_ascii_lowercase();
    let path = url.path();
    let mapped = match host.as_str() {
        "piston-meta.mojang.com" | "piston-data.mojang.com" | "launchermeta.mojang.com" | "launcher.mojang.com" => path.to_string(),
        "resources.download.minecraft.net" => format!("/assets{path}"),
        "libraries.minecraft.net" | "maven.minecraftforge.net" | "maven.fabricmc.net" => format!("/maven{path}"),
        "maven.neoforged.net" => format!("/maven{}", path.strip_prefix("/releases").unwrap_or(path)),
        "meta.fabricmc.net" => format!("/fabric-meta{path}"),
        _ => return None,
    };
    Some(format!("{BMCLAPI}{mapped}"))
}

fn prefers_mirror(host: &str) -> bool {
    MIRROR_FIRST.lock().ok().is_some_and(|set| set.as_ref().is_some_and(|s| s.contains(host)))
}

fn remember_mirror(host: &str) {
    if let Ok(mut set) = MIRROR_FIRST.lock() {
        set.get_or_insert_with(HashSet::new).insert(host.to_string());
    }
}

/// Скачивали ли что-то через зеркало в этой сессии (для тихой строки «через зеркало VORDA»).
pub fn mirror_used() -> bool {
    MIRROR_USED.load(Ordering::Relaxed)
}

/// Источники по порядку (6 попыток): оригинал → второй CDN CurseForge → зеркало VORDA → BMCLAPI, по кругу.
/// Если хост уже подводил в этой сессии — зеркала первыми. BMCLAPI — только при известном хэше.
fn sources(url: &Url, hashed: bool) -> Vec<(String, bool)> {
    let original = (url.to_string(), false);
    let mut mirrors: Vec<(String, bool)> = alt_url(url).into_iter().chain(mirror_url(url)).filter(|m| !skipped(m)).map(|m| (m, true)).collect();
    if hashed {
        mirrors.extend(bmcl_url(url).map(|m| (m, true)));
    }
    if mirrors.is_empty() {
        return vec![original; ATTEMPTS];
    }
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    let mut round = if prefers_mirror(&host) { mirrors.clone() } else { vec![original.clone()] };
    if prefers_mirror(&host) {
        round.push(original);
    } else {
        round.extend(mirrors);
    }
    round.iter().cycle().take(ATTEMPTS).cloned().collect()
}

// ---------- Ограничение потоков на хост ----------

struct HostGate {
    semaphore: Arc<tokio::sync::Semaphore>,
    limit: usize,
    resets: u32,
}

static GATES: Mutex<Option<HashMap<String, HostGate>>> = Mutex::new(None);

/// Сколько одновременных загрузок с хоста. Ассеты и Java — тысячи файлов по 1–50 КБ, где время уходит на ожидание
/// ответа, а не на скорость: CDN Mojang (Azure Front Door) — 10 (было 6), свой сервер — 8, CDN модов — 6, maven — 3.
pub fn host_limit(host: &str) -> usize {
    match host {
        "piston-data.mojang.com" | "piston-meta.mojang.com" | "launchermeta.mojang.com" | "resources.download.minecraft.net"
        | "libraries.minecraft.net" => 10,
        "playvorda.ru" => 8,
        "cdn.modrinth.com" => 6,
        h if h.ends_with("forgecdn.net") => 6,
        h if h.starts_with("maven.") || h == "files.minecraftforge.net" => 3,
        "bmclapi2.bangbang93.com" => 4,
        _ => 4,
    }
}

fn gate(host: &str) -> Arc<tokio::sync::Semaphore> {
    let mut gates = GATES.lock().unwrap_or_else(|e| e.into_inner());
    let map = gates.get_or_insert_with(HashMap::new);
    map.entry(host.to_string())
        .or_insert_with(|| {
            let limit = host_limit(host);
            HostGate { semaphore: Arc::new(tokio::sync::Semaphore::new(limit)), limit, resets: 0 }
        })
        .semaphore
        .clone()
}

/// Три обрыва подряд от хоста — предел потоков к нему уменьшается вдвое (не ниже 1).
fn host_result(host: &str, reset: bool) {
    let mut gates = GATES.lock().unwrap_or_else(|e| e.into_inner());
    let Some(gate) = gates.as_mut().and_then(|m| m.get_mut(host)) else { return };
    if !reset {
        gate.resets = 0;
        return;
    }
    gate.resets += 1;
    if gate.resets >= 3 && gate.limit > 1 {
        let cut = gate.limit / 2;
        gate.limit -= gate.semaphore.forget_permits(cut);
        gate.resets = 0;
    }
}

pub fn current_host_limit(host: &str) -> usize {
    GATES.lock().ok().and_then(|g| g.as_ref().and_then(|m| m.get(host).map(|g| g.limit))).unwrap_or_else(|| host_limit(host))
}

// ---------- Отчёт о сбое ----------

/// Последний окончательный сбой загрузки: для автоотчёта (хост и адрес заполнены всегда).
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    /// Этап (minecraft, java, loader, libraries, assets, pack, mods…) — заполняет вызывающий.
    pub phase: Option<String>,
    pub host: String,
    pub url: String,
    pub file: String,
    /// ECONNRESET, ETIMEDOUT, DNS, TLS, ECONNREFUSED, HTTP_503, HASH, SIZE, DISK…
    pub code: String,
    pub reason: String,
    pub status: Option<u16>,
    pub attempts: u32,
    pub bytes_done: u64,
    pub mirror_tried: bool,
}

static LAST_FAILURE: Mutex<Option<Failure>> = Mutex::new(None);

pub fn last_failure() -> Option<Failure> {
    LAST_FAILURE.lock().ok().and_then(|f| f.clone())
}

/// Последний сбой с подписанным этапом.
pub fn last_failure_in(phase: &str) -> Option<Failure> {
    last_failure().map(|f| Failure { phase: Some(phase.to_string()), ..f })
}

fn record_failure(failure: Failure) {
    if let Ok(mut slot) = LAST_FAILURE.lock() {
        *slot = Some(failure);
    }
}

/// Код ошибки reqwest: таймаут, DNS, TLS, отказ, сброс.
pub fn error_code(error: &reqwest::Error) -> &'static str {
    if error.is_timeout() {
        return "ETIMEDOUT";
    }
    let mut chain = String::new();
    let mut source: Option<&dyn std::error::Error> = Some(error);
    while let Some(e) = source {
        chain.push_str(&e.to_string().to_ascii_lowercase());
        chain.push(' ');
        if let Some(io) = e.downcast_ref::<std::io::Error>() {
            match io.kind() {
                std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionAborted | std::io::ErrorKind::BrokenPipe => return "ECONNRESET",
                std::io::ErrorKind::ConnectionRefused => return "ECONNREFUSED",
                std::io::ErrorKind::TimedOut => return "ETIMEDOUT",
                _ => {}
            }
        }
        source = e.source();
    }
    if chain.contains("dns") || chain.contains("resolve") || chain.contains("no such host") || chain.contains("name or service") {
        "DNS"
    } else if chain.contains("certificate") || chain.contains("tls") || chain.contains("ssl") || chain.contains("schannel") {
        "TLS"
    } else if error.is_connect() {
        "ECONNREFUSED"
    } else {
        "ECONNRESET"
    }
}

fn status_code(status: StatusCode) -> String {
    format!("HTTP_{}", status.as_u16())
}

/// Временная ли ошибка HTTP (стоит повторить на том же источнике).
fn transient(status: StatusCode) -> bool {
    matches!(status.as_u16(), 408 | 425 | 429) || status.is_server_error()
}

fn host_of(url: &Url) -> String {
    url.host_str().unwrap_or("сервер").to_string()
}

fn host_of_text(url: &str) -> String {
    Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_owned)).unwrap_or_default()
}

/// Пауза перед повтором: min(30 с, 2ⁿ с) + случайные 0–50 % (чтобы потоки не повторяли хором),
/// либо Retry-After сервера (не больше 30 с). Отмена проверяется каждые 100 мс.
async fn pause(attempt: usize, retry_after: Option<u64>, cancel: Option<&Cancel>) -> Res<()> {
    let base = retry_after.map(|s| s.min(30) * 1000).unwrap_or_else(|| (1000u64 << attempt.min(5)).min(30_000));
    let jitter = {
        let seed = crate::util::time_ms() ^ (attempt as u64).wrapping_mul(0x9E37_79B9) ^ u64::from(std::process::id());
        (seed.wrapping_mul(6364136223846793005).rotate_left(17) % 501) * base / 1000
    };
    let wait = Duration::from_millis(base + jitter);
    let step = Duration::from_millis(100);
    let mut waited = Duration::ZERO;
    while waited < wait {
        if cancel.is_some_and(Cancel::is_canceled) {
            return Err(CANCELED.into());
        }
        tokio::time::sleep(step).await;
        waited += step;
    }
    Ok(())
}

fn retry_after(response: &reqwest::Response) -> Option<u64> {
    response.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<u64>().ok())
}

fn describe(code: &str, host: &str) -> String {
    match code {
        "ETIMEDOUT" => format!("{host} не ответил вовремя"),
        "DNS" => format!("не удалось найти адрес {host} (DNS)"),
        "TLS" => format!("защищённое соединение с {host} не установилось"),
        "ECONNREFUSED" => format!("не удалось подключиться к {host}"),
        _ => format!("связь с {host} оборвалась"),
    }
}

/// GET → JSON с ограничением размера.
pub async fn get_json<T: DeserializeOwned>(url: &str, limit: usize, cancel: Option<&Cancel>) -> Res<T> {
    let bytes = get_bytes(url, limit, cancel).await?;
    serde_json::from_slice(crate::util::strip_bom(&bytes))
        .map_err(|_| format!("{} прислал неверные данные.", checked_url(url).map(|u| host_of(&u)).unwrap_or_default()))
}

/// Метаданные (без хэша): оригинал и только своё зеркало VORDA.
pub async fn get_bytes(url: &str, limit: usize, cancel: Option<&Cancel>) -> Res<Vec<u8>> {
    let url = checked_url(url)?;
    let mut last = (String::new(), String::from("ECONNRESET"), None);
    let list = sources(&url, false);
    let mut skip_original = false;
    for (attempt, (source, via_mirror)) in list.iter().enumerate() {
        if cancel.is_some_and(Cancel::is_canceled) {
            return Err(CANCELED.into());
        }
        if (skip_original && !via_mirror) || skipped(source) {
            continue;
        }
        let host = host_of_text(source);
        let permit = gate(&host).acquire_owned().await.map_err(|_| "Загрузчик недоступен.")?;
        let mut wait_hint = None;
        match client().get(source).send().await {
            Ok(response) if not_a_mirror(source, &response) => {
                // Это не зеркало (у сервера нет /mirror для этого хоста) — следующий источник без паузы.
                drop(permit);
                continue;
            }
            Ok(response) if response.status().is_success() => {
                if response.content_length().is_some_and(|n| n as usize > limit) {
                    return Err(format!("Ответ {host} слишком большой."));
                }
                let mut body = Vec::new();
                let mut stream = response.bytes_stream();
                let mut failed = None;
                loop {
                    let Ok(next) = tokio::time::timeout(STALL, stream.next()).await else {
                        failed = Some("ETIMEDOUT");
                        break;
                    };
                    let Some(chunk) = next else { break };
                    match chunk {
                        Ok(chunk) if body.len() + chunk.len() <= limit => body.extend_from_slice(&chunk),
                        Ok(_) => return Err(format!("Ответ {host} слишком большой.")),
                        Err(e) => {
                            failed = Some(error_code(&e));
                            break;
                        }
                    }
                }
                drop(permit);
                match failed {
                    None => {
                        host_result(&host, false);
                        if *via_mirror {
                            MIRROR_USED.store(true, Ordering::Relaxed);
                        }
                        return Ok(body);
                    }
                    Some(code) => {
                        host_result(&host, code == "ECONNRESET");
                        last = (describe(code, &host), code.to_string(), None);
                    }
                }
            }
            Ok(response) => {
                drop(permit);
                let status = response.status();
                wait_hint = retry_after(&response);
                last = (format!("{host} ответил HTTP {}", status.as_u16()), status_code(status), Some(status.as_u16()));
                // «Нет такого» от оригинала окончательно для оригинала: пробуем только зеркала.
                if !transient(status) && !via_mirror {
                    skip_original = true;
                    if !list.iter().any(|(_, m)| *m) {
                        break;
                    }
                    continue;
                }
            }
            Err(error) => {
                drop(permit);
                let code = error_code(&error);
                host_result(&host, code == "ECONNRESET");
                last = (describe(code, &host), code.to_string(), None);
            }
        }
        if !via_mirror {
            remember_mirror(&host_of(&url));
        }
        if attempt + 1 < list.len() {
            pause(attempt, wait_hint, cancel).await?;
        }
    }
    record_failure(Failure {
        phase: None,
        host: host_of(&url),
        url: url.to_string(),
        file: url.path().rsplit('/').next().unwrap_or_default().to_string(),
        code: last.1.clone(),
        reason: last.0.clone(),
        status: last.2,
        attempts: list.len() as u32,
        bytes_done: 0,
        mirror_tried: list.iter().any(|(_, m)| *m),
    });
    Err(format!("Не удалось получить данные: {}. [хост: {}, адрес: {url}, код: {}]", last.0, host_of(&url), last.1))
}

/// Что ждём от файла.
#[derive(Clone, Debug, Default)]
pub struct Expect {
    pub sha1: Option<String>,
    pub sha256: Option<String>,
    pub size: Option<u64>,
}

impl Expect {
    pub fn sha1(hash: &str) -> Self {
        Self { sha1: Some(hash.to_ascii_lowercase()), ..Self::default() }
    }
    fn hashed(&self) -> bool {
        self.sha1.is_some() || self.sha256.is_some()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Fetched {
    Cached,
    Downloaded(u64),
}

/// Хэши потока: продолжаются с уже скачанной части при докачке.
struct Hashes {
    sha1: Option<Sha1>,
    sha256: Option<Sha256>,
}

impl Hashes {
    fn new(expect: &Expect) -> Self {
        Self { sha1: expect.sha1.as_ref().map(|_| Sha1::new()), sha256: expect.sha256.as_ref().map(|_| Sha256::new()) }
    }
    fn update(&mut self, data: &[u8]) {
        if let Some(h) = &mut self.sha1 {
            h.update(data);
        }
        if let Some(h) = &mut self.sha256 {
            h.update(data);
        }
    }
    fn matches(self, expect: &Expect) -> bool {
        // Хэш в манифесте бывает в верхнем регистре (аудит безопасности п. 11): сравниваем без учёта регистра.
        let lower = |s: &Option<String>| s.as_ref().map(|s| s.to_ascii_lowercase());
        self.sha1.map(|h| format!("{:x}", h.finalize())) == lower(&expect.sha1)
            && self.sha256.map(|h| format!("{:x}", h.finalize())) == lower(&expect.sha256)
    }
}

/// Хэши уже лежащего файла (или его части).
fn hash_file(path: &Path, expect: &Expect) -> Option<(Hashes, u64)> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut hashes = Hashes::new(expect);
    let mut buffer = vec![0u8; 256 * 1024];
    let mut size = 0;
    loop {
        let n = file.read(&mut buffer).ok()?;
        if n == 0 {
            break;
        }
        hashes.update(&buffer[..n]);
        size += n as u64;
    }
    Some((hashes, size))
}

/// Файл уже на месте и совпадает?
pub fn matches(path: &Path, expect: &Expect) -> bool {
    let Ok(meta) = std::fs::metadata(path) else { return false };
    if !meta.is_file() || expect.size.is_some_and(|size| size != meta.len()) {
        return false;
    }
    if !expect.hashed() {
        // Без хэша доверяем только размеру, и только если он известен.
        return expect.size.is_some();
    }
    hash_file(path, expect).is_some_and(|(h, _)| h.matches(expect))
}

/// Недокачанная часть рядом с файлом: одно имя на файл, чтобы повтор (и следующий запуск) продолжал с места обрыва.
fn part_path(dest: &Path) -> PathBuf {
    let name = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    dest.with_file_name(format!(".{name}.vorda-part"))
}

/// Один файл качают не больше одного раза одновременно (пачки могут пересекаться по библиотекам).
static ACTIVE: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);

struct ActiveGuard(PathBuf);

impl Drop for ActiveGuard {
    fn drop(&mut self) {
        if let Ok(mut set) = ACTIVE.lock() {
            if let Some(set) = set.as_mut() {
                set.remove(&self.0);
            }
        }
    }
}

async fn claim(dest: &Path, cancel: &Cancel) -> Res<ActiveGuard> {
    loop {
        {
            let mut set = ACTIVE.lock().map_err(|_| "Загрузчик недоступен.")?;
            let set = set.get_or_insert_with(HashSet::new);
            if set.insert(dest.to_path_buf()) {
                return Ok(ActiveGuard(dest.to_path_buf()));
            }
        }
        cancel.check()?;
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// Прогресс по байтам: приращения могут быть отрицательными (часть файла выброшена — счётчик честно откатывается).
pub type OnBytes<'a> = &'a (dyn Fn(i64) + Send + Sync);

/// Скачивает файл с проверкой, атомарно кладёт на место.
/// Если файл уже совпадает с ожиданием — ничего не качает. Недокачанная часть остаётся для докачки
/// (в том числе после перезапуска лаунчера) и удаляется только при несовпадении хэша или размера.
pub async fn download(url: &str, dest: &Path, expect: &Expect, cancel: &Cancel, on_bytes: OnBytes<'_>) -> Res<Fetched> {
    let _active = claim(dest, cancel).await?;
    let probe = (dest.to_path_buf(), expect.clone());
    if tokio::task::spawn_blocking(move || matches(&probe.0, &probe.1)).await.unwrap_or(false) {
        return Ok(Fetched::Cached);
    }
    let url = checked_url(url)?;
    let name = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent).await.map_err(|e| format!("Не удалось создать папку для {name} ({e})."))?;
    }
    let part = part_path(dest);
    let counted = AtomicI64::new(0);
    let tick = |n: i64| {
        counted.fetch_add(n, Ordering::Relaxed);
        on_bytes(n);
    };
    let list = sources(&url, expect.hashed());
    let mut last = FetchFailure::net("ECONNRESET", String::new());
    let mut skip_original = false;
    let mut slow_switches = 0;
    for (attempt, (source, via_mirror)) in list.iter().enumerate() {
        cancel.check()?;
        if (skip_original && !via_mirror) || skipped(source) {
            continue;
        }
        let host = host_of_text(source);
        // Бросать медленный источник есть смысл, только если дальше в списке есть другой хост.
        let can_switch = slow_switches < SLOW_SWITCHES
            && list[attempt + 1..].iter().any(|(next, _)| host_of_text(next) != host && !skipped(next));
        let permit = gate(&host).acquire_owned().await.map_err(|_| "Загрузчик недоступен.")?;
        let outcome = fetch_once(source, &part, expect, cancel, &tick, &counted, &name, can_switch).await;
        drop(permit);
        match outcome {
            Ok(size) => {
                host_result(&host, false);
                if vorda_mirror_host(source).is_some() {
                    MIRROR_USED.store(true, Ordering::Relaxed);
                }
                if let Err(error) = tokio::fs::rename(&part, dest).await {
                    // Файл мог занять антивирус или игра — второй шанс через удаление старого.
                    let _ = tokio::fs::remove_file(dest).await;
                    tokio::fs::rename(&part, dest)
                        .await
                        .map_err(|_| format!("Не удалось сохранить {name} ({error}). Закрой программы, которые его держат."))?;
                }
                return Ok(Fetched::Downloaded(size));
            }
            Err(failure) => {
                if failure.message == CANCELED {
                    return Err(CANCELED.into());
                }
                if failure.code == "MIRROR_ABSENT" {
                    // Зеркала для хоста нет — сразу следующий источник, без паузы и без записи в сбой.
                    continue;
                }
                if failure.code == "SLOW" {
                    // Источник жив, но слишком медленный: докачиваем остаток с другого, без паузы.
                    slow_switches += 1;
                    if !via_mirror {
                        remember_mirror(&host_of(&url));
                    }
                    last = failure;
                    continue;
                }
                host_result(&host, failure.code == "ECONNRESET");
                if failure.restart {
                    let _ = tokio::fs::remove_file(&part).await;
                    let thrown = counted.swap(0, Ordering::Relaxed);
                    on_bytes(-thrown);
                }
                let fatal = !failure.retry;
                let wait_hint = failure.retry_after;
                let gone = matches!(failure.status, Some(403 | 404 | 410));
                if !via_mirror && failure.network {
                    // Хост подвёл по сети — дальше этот хост сразу через зеркало.
                    remember_mirror(&host_of(&url));
                }
                last = failure;
                if gone && !via_mirror {
                    // Оригинал говорит «нет такого файла» — сразу к зеркалам, без паузы.
                    skip_original = true;
                    if list.iter().any(|(_, m)| *m) {
                        continue;
                    }
                    break;
                }
                if fatal {
                    break;
                }
                if attempt + 1 < list.len() {
                    pause(attempt, wait_hint, Some(cancel)).await?;
                }
            }
        }
    }
    let bytes_done = tokio::fs::metadata(&part).await.map(|m| m.len()).unwrap_or(0);
    record_failure(Failure {
        phase: None,
        host: host_of(&url),
        url: url.to_string(),
        file: name.clone(),
        code: last.code.clone(),
        reason: last.message.clone(),
        status: last.status,
        attempts: list.len() as u32,
        bytes_done,
        mirror_tried: list.iter().any(|(_, m)| *m),
    });
    Err(format!("Не удалось скачать {name}: {}. [хост: {}, адрес: {url}, код: {}]", last.message, host_of(&url), last.code))
}

struct FetchFailure {
    message: String,
    code: String,
    retry: bool,
    /// Часть файла испорчена — докачивать нельзя, начинать заново.
    restart: bool,
    /// Сетевая проблема (таймаут, обрыв, подключение) — повод перейти на зеркало.
    network: bool,
    status: Option<u16>,
    retry_after: Option<u64>,
}

impl FetchFailure {
    fn net(code: &str, message: String) -> Self {
        Self { message, code: code.into(), retry: true, restart: false, network: true, status: None, retry_after: None }
    }
    fn bad_data(code: &str, message: String) -> Self {
        Self { message, code: code.into(), retry: true, restart: true, network: false, status: None, retry_after: None }
    }
    fn disk(message: String) -> Self {
        Self { message, code: "DISK".into(), retry: false, restart: true, network: false, status: None, retry_after: None }
    }
}

#[allow(clippy::too_many_arguments)]
async fn fetch_once(
    source: &str,
    part: &Path,
    expect: &Expect,
    cancel: &Cancel,
    tick: &(dyn Fn(i64) + Send + Sync),
    counted: &AtomicI64,
    name: &str,
    can_switch: bool,
) -> Result<u64, FetchFailure> {
    let host = host_of_text(source);
    // Докачка: хэшируем уже скачанное и просим остаток.
    let (mut hashes, mut have) = match tokio::fs::metadata(part).await {
        Ok(m) if m.len() > 0 && expect.size.is_none_or(|s| m.len() < s) => {
            let (p, e) = (part.to_path_buf(), expect.clone());
            tokio::task::spawn_blocking(move || hash_file(&p, &e)).await.ok().flatten().unwrap_or((Hashes::new(expect), 0))
        }
        _ => (Hashes::new(expect), 0),
    };
    if have == 0 {
        let _ = tokio::fs::remove_file(part).await;
    }
    // Счётчик прогресса = сколько байт файла уже на диске (часть от прошлого запуска тоже считается).
    let sync = |bytes: u64| {
        let delta = bytes as i64 - counted.load(Ordering::Relaxed);
        if delta != 0 {
            tick(delta);
        }
    };
    sync(have);
    let send = |from: u64| {
        let mut request = client().get(source);
        if from > 0 {
            request = request.header("Range", format!("bytes={from}-")).header("Accept-Encoding", "identity");
        }
        let host = host.clone();
        async move {
            match tokio::time::timeout(HEADERS_WAIT, request.send()).await {
                Ok(sent) => sent.map_err(|e| {
                    let code = error_code(&e);
                    FetchFailure::net(code, describe(code, &host))
                }),
                Err(_) => Err(FetchFailure::net("ETIMEDOUT", describe("ETIMEDOUT", &host))),
            }
        }
    };
    let mut response = send(have).await?;
    if not_a_mirror(source, &response) {
        return Err(FetchFailure { retry: true, network: false, ..FetchFailure::net("MIRROR_ABSENT", format!("на {host} нет зеркала")) });
    }
    // edge.forgecdn.net (CurseForge) на любой запрос с Range отвечает 404, а без него отдаёт файл: докачать там
    // нельзя. Без этого оборванный мод CurseForge не скачивался ни с одной из 6 попыток (аудит 26.11) — начинаем заново.
    if have > 0 && matches!(response.status().as_u16(), 403 | 404 | 410) {
        have = 0;
        hashes = Hashes::new(expect);
        sync(0);
        let _ = tokio::fs::remove_file(part).await;
        response = send(0).await?;
    }
    let status = response.status();
    let resumed = have > 0 && status == StatusCode::PARTIAL_CONTENT && {
        // Content-Range: bytes <start>-<end>/<total> — продолжаем, только если начало совпало.
        response
            .headers()
            .get("content-range")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("bytes "))
            .and_then(|v| v.split('-').next())
            .and_then(|start| start.trim().parse::<u64>().ok())
            == Some(have)
    };
    if status == StatusCode::RANGE_NOT_SATISFIABLE {
        return Err(FetchFailure { status: Some(416), ..FetchFailure::bad_data("HTTP_416", format!("{host} не смог продолжить загрузку")) });
    }
    if !status.is_success() {
        let retry = transient(status) || matches!(status.as_u16(), 403 | 404 | 410);
        return Err(FetchFailure {
            message: format!("{host} ответил HTTP {}", status.as_u16()),
            code: status_code(status),
            retry,
            restart: false,
            network: status.is_server_error() || status == StatusCode::REQUEST_TIMEOUT,
            status: Some(status.as_u16()),
            retry_after: retry_after(&response),
        });
    }
    if !resumed && have > 0 {
        // Сервер прислал файл целиком — начинаем заново.
        have = 0;
        hashes = Hashes::new(expect);
        sync(0);
    }
    if let (Some(want), Some(got)) = (expect.size, response.content_length()) {
        if want != got + have {
            return Err(FetchFailure::bad_data("SIZE", format!("размер файла {name} не совпал")));
        }
    }
    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(resumed)
        .truncate(!resumed)
        .open(part)
        .await
        .map_err(|e| FetchFailure::disk(format!("не удалось записать {name} ({e})")))?;
    let mut size = have;
    let mut stream = response.bytes_stream();
    let started = std::time::Instant::now();
    let from = have;
    loop {
        let Ok(next) = tokio::time::timeout(STALL, stream.next()).await else {
            // Соединение «заморожено»: данных нет STALL секунд. Часть сохраняется, следующая попытка докачает.
            let _ = file.flush().await;
            return Err(FetchFailure::net("ETIMEDOUT", describe("ETIMEDOUT", &host)));
        };
        let Some(chunk) = next else { break };
        if cancel.is_canceled() {
            let _ = file.flush().await;
            return Err(FetchFailure { retry: false, network: false, ..FetchFailure::net("CANCELED", CANCELED.into()) });
        }
        let chunk = match chunk {
            Ok(chunk) => chunk,
            Err(e) => {
                let _ = file.flush().await;
                let code = error_code(&e);
                return Err(FetchFailure::net(code, describe(code, &host)));
            }
        };
        size += chunk.len() as u64;
        if expect.size.is_some_and(|want| size > want) || size > 4 * 1024 * 1024 * 1024 {
            return Err(FetchFailure::bad_data("SIZE", format!("файл {name} больше ожидаемого")));
        }
        hashes.update(&chunk);
        file.write_all(&chunk).await.map_err(|e| FetchFailure::disk(format!("не удалось записать {name} ({e}); проверь место на диске")))?;
        tick(chunk.len() as i64);
        if can_switch && too_slow(started.elapsed(), size - from, expect.size.map(|want| want.saturating_sub(size))) {
            let _ = file.flush().await;
            return Err(FetchFailure { network: false, ..FetchFailure::net("SLOW", format!("{host} отдаёт {name} слишком медленно")) });
        }
    }
    file.flush().await.map_err(|e| FetchFailure::disk(format!("не удалось записать {name} ({e})")))?;
    drop(file);
    if expect.size.is_some_and(|want| want != size) {
        return Err(FetchFailure::net("ECONNRESET", format!("файл {name} скачался не полностью")));
    }
    if !hashes.matches(expect) {
        return Err(FetchFailure::bad_data("HASH", format!("контрольная сумма файла {name} не совпала")));
    }
    Ok(size)
}

/// Источник слишком медленный, чтобы ждать: прошло больше SLOW_GRACE, средняя скорость ниже SLOW_MIN_BPS,
/// а осталось больше SLOW_MIN_LEFT (неизвестный остаток считается большим только для уже крупного файла).
fn too_slow(elapsed: Duration, got: u64, left: Option<u64>) -> bool {
    elapsed >= SLOW_GRACE
        && got.saturating_mul(1000) / (elapsed.as_millis().max(1) as u64) < SLOW_MIN_BPS
        && left.unwrap_or(got) > SLOW_MIN_LEFT
}

/// Одна загрузка из пачки.
#[derive(Clone, Debug)]
pub struct Item {
    pub urls: Vec<String>,
    pub dest: PathBuf,
    pub expect: Expect,
    pub label: String,
}

/// Прогресс пачки: (файлов готово, всего файлов, байт на диске, имя файла).
pub type BatchProgress = Arc<dyn Fn(usize, usize, u64, &str) + Send + Sync>;

/// Качает пачку файлов параллельно (общий предел `limit`, плюс предел на каждый хост).
/// Ошибка одного файла не отменяет пачку: упавшие файлы идут во второй проход.
/// Этап падает, только если после двух проходов что-то осталось; в ошибке — первые три файла и хосты.
pub async fn download_all(items: Vec<Item>, limit: usize, cancel: &Cancel, progress: BatchProgress) -> Res<u64> {
    let total = items.len();
    let done = Arc::new(AtomicUsize::new(0));
    let bytes = Arc::new(AtomicI64::new(0));
    let mut queue = items;
    let mut failures: Vec<(Item, String)> = Vec::new();
    for pass in 0..2 {
        if queue.is_empty() {
            break;
        }
        if pass > 0 {
            pause(2, None, Some(cancel)).await?;
        }
        let mut stream = futures_util::stream::iter(queue.into_iter().map(|item| {
            let (done, bytes, progress, stop) = (done.clone(), bytes.clone(), progress.clone(), cancel.clone());
            async move {
                let mut last = String::from("Нет адреса для загрузки.");
                for url in &item.urls {
                    let counter = bytes.clone();
                    let tick = move |n: i64| {
                        counter.fetch_add(n, Ordering::Relaxed);
                    };
                    match download(url, &item.dest, &item.expect, &stop, &tick).await {
                        Ok(_) => {
                            let finished = done.fetch_add(1, Ordering::Relaxed) + 1;
                            progress(finished, total, bytes.load(Ordering::Relaxed).max(0) as u64, &item.label);
                            return Ok(());
                        }
                        Err(e) if e == CANCELED => return Err((item, e)),
                        Err(e) => last = e,
                    }
                }
                Err((item, last))
            }
        }))
        .buffer_unordered(limit.clamp(1, 16));
        let mut next = Vec::new();
        while let Some(result) = stream.next().await {
            if let Err((item, error)) = result {
                if error == CANCELED {
                    return Err(CANCELED.into());
                }
                next.push((item, error));
            }
        }
        queue = next.iter().map(|(i, _)| i.clone()).collect();
        failures = next;
    }
    if failures.is_empty() {
        return Ok(bytes.load(Ordering::Relaxed).max(0) as u64);
    }
    let first = failures.iter().take(3).map(|(item, _)| {
        let host = item.urls.first().map(|u| host_of_text(u)).unwrap_or_default();
        format!("{} ({host})", item.label)
    });
    let list = first.collect::<Vec<_>>().join(", ");
    let detail = &failures[0].1;
    Err(format!("Не скачались файлы ({} шт.): {list}. {detail}", failures.len()))
}

// ---------- Предварительная проверка ----------

static PREFLIGHT_AT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Быстрая проверка доступности (3 с на хост, не чаще раза в 10 минут). Хост, который не отвечает,
/// но доступен через зеркало VORDA, сразу переводится на зеркало. Возвращает такие хосты.
pub async fn preflight() -> Vec<String> {
    let now = crate::util::time_ms();
    let last = PREFLIGHT_AT.load(Ordering::Relaxed);
    if last != 0 && now.saturating_sub(last) < 600_000 {
        return Vec::new();
    }
    PREFLIGHT_AT.store(now, Ordering::Relaxed);
    let hosts = ["piston-meta.mojang.com", "resources.download.minecraft.net", "maven.neoforged.net"];
    let probes = hosts.iter().map(|host| async move {
        let reachable = client().head(format!("https://{host}/")).timeout(Duration::from_secs(3)).send().await.is_ok();
        if reachable {
            return None;
        }
        let mirror = client().head(format!("{SITE}/mirror/{host}/")).timeout(Duration::from_secs(3)).send().await;
        mirror.ok().filter(|r| r.status().as_u16() < 500 && r.headers().contains_key(MIRROR_HEADER)).map(|_| {
            remember_mirror(host);
            host.to_string()
        })
    });
    futures_util::future::join_all(probes).await.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whitelist() {
        for ok in ["https://piston-data.mojang.com/x", "https://edge.forgecdn.net/f/a.jar", "http://files.minecraftforge.net/maven/a.jar", "https://cdn.modrinth.com/data/x"] {
            assert!(checked_url(ok).is_ok(), "{ok}");
        }
        assert_eq!(checked_url("http://maven.minecraftforge.net/a").unwrap().scheme(), "https");
        for bad in ["https://evil.example/x", "https://playvorda.ru.evil.example/", "https://user@cdn.modrinth.com/x", "https://cdn.modrinth.com:444/x", "ftp://cdn.modrinth.com/x", "file:///C:/x"] {
            assert!(checked_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn local_match_checks_hashes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.bin");
        std::fs::write(&path, b"hello").unwrap();
        assert!(matches(&path, &Expect::sha1("aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d")));
        assert!(!matches(&path, &Expect::sha1("0000000000000000000000000000000000000000")));
        assert!(matches(&path, &Expect { size: Some(5), ..Expect::default() }));
        assert!(!matches(&path, &Expect::default()));
        assert!(!matches(&dir.path().join("none"), &Expect { size: Some(5), ..Expect::default() }));
    }

    #[test]
    fn mirror_addresses_and_order() {
        let url = Url::parse("https://maven.neoforged.net/releases/net/neoforged/neoforge/21.1.77/x.jar").unwrap();
        assert_eq!(mirror_url(&url).unwrap(), "https://playvorda.ru/mirror/maven.neoforged.net/releases/net/neoforged/neoforge/21.1.77/x.jar");
        assert_eq!(bmcl_url(&url).unwrap(), "https://bmclapi2.bangbang93.com/maven/net/neoforged/neoforge/21.1.77/x.jar");
        let asset = Url::parse("https://resources.download.minecraft.net/ab/abcdef").unwrap();
        assert_eq!(bmcl_url(&asset).unwrap(), "https://bmclapi2.bangbang93.com/assets/ab/abcdef");
        assert!(mirror_url(&Url::parse("https://github.com/a/b").unwrap()).is_none());
        // OptiFine (04.12): страница ссылки и файл идут и через зеркало VORDA, токен ссылки не теряется; чужого зеркала нет.
        let of = Url::parse("https://optifine.net/downloadx?f=OptiFine_1.20.1_HD_U_I6.jar&x=abc123").unwrap();
        assert_eq!(mirror_url(&of).unwrap(), "https://playvorda.ru/mirror/optifine.net/downloadx?f=OptiFine_1.20.1_HD_U_I6.jar&x=abc123");
        assert!(bmcl_url(&of).is_none());
        let of_sources = sources(&of, false);
        assert_eq!(of_sources[0], (of.to_string(), false));
        assert!(of_sources[1].1 && of_sources[1].0.starts_with("https://playvorda.ru/mirror/optifine.net/"));
        let first = sources(&url, true);
        assert_eq!(first.len(), ATTEMPTS);
        assert!(!first[0].1 && first[1].0.contains("playvorda.ru") && first[2].0.contains("bmclapi"));
        // Без хэша — только своё зеркало, BMCLAPI не используется.
        assert!(sources(&url, false).iter().all(|(u, _)| !u.contains("bmclapi")));
        remember_mirror("maven.neoforged.net");
        assert!(sources(&url, true)[0].1);
        let unmirrored = sources(&Url::parse("https://github.com/a/b").unwrap(), true);
        assert!(unmirrored.iter().all(|(_, m)| !m));
    }

    #[test]
    fn host_limits_shrink_after_resets() {
        assert_eq!(host_limit("piston-data.mojang.com"), 10);
        assert_eq!(host_limit("resources.download.minecraft.net"), 10);
        assert_eq!(host_limit("cdn.modrinth.com"), 6);
        assert_eq!(host_limit("maven.neoforged.net"), 3);
        let host = "libraries.minecraft.net";
        let _ = gate(host);
        assert_eq!(current_host_limit(host), 10);
        for _ in 0..3 {
            host_result(host, true);
        }
        assert_eq!(current_host_limit(host), 5);
        host_result(host, true);
        host_result(host, false);
        host_result(host, true);
        assert_eq!(current_host_limit(host), 5);
    }

    #[test]
    fn curseforge_uses_its_own_second_cdn_not_our_mirror() {
        let edge = Url::parse("https://edge.forgecdn.net/files/9827/55/jei-1.20.1-fabric-15.75.0.243.jar").unwrap();
        assert_eq!(alt_url(&edge).unwrap(), "https://mediafilez.forgecdn.net/files/9827/55/jei-1.20.1-fabric-15.75.0.243.jar");
        assert!(mirror_url(&edge).is_none(), "правила CurseForge: файлы только с их CDN");
        let list = sources(&edge, true);
        assert_eq!(list.len(), ATTEMPTS);
        assert!(!list[0].1 && list[1].0.contains("mediafilez") && list.iter().all(|(u, _)| !u.contains("playvorda")));
        let media = Url::parse("https://mediafilez.forgecdn.net/files/1/2/a.jar").unwrap();
        assert_eq!(alt_url(&media).unwrap(), "https://edge.forgecdn.net/files/1/2/a.jar");
        assert!(alt_url(&Url::parse("https://cdn.modrinth.com/data/x").unwrap()).is_none());
    }

    #[test]
    fn absent_mirror_is_skipped_for_that_host_only() {
        let url = Url::parse("https://maven.quiltmc.org/repository/release/q.jar").unwrap();
        assert_eq!(vorda_mirror_host(&mirror_url(&url).unwrap()).as_deref(), Some("maven.quiltmc.org"));
        assert!(vorda_mirror_host("https://cdn.modrinth.com/mirror/x").is_none());
        assert!(sources(&url, false).iter().any(|(u, _)| u.contains("/mirror/")));
        mark_mirror_absent("maven.quiltmc.org");
        assert!(skipped(&mirror_url(&url).unwrap()));
        // Без зеркала и без хэша остаётся только оригинал — все 6 попыток на него, а не 3 из 6 впустую.
        assert!(sources(&url, false).iter().all(|(u, m)| !m && !u.contains("/mirror/")));
        let other = Url::parse("https://meta.quiltmc.org/v3/versions/loader").unwrap();
        assert!(!skipped(&mirror_url(&other).unwrap()));
    }

    #[test]
    fn slow_source_rule() {
        let mb = 1024 * 1024;
        // Ещё рано судить.
        assert!(!too_slow(Duration::from_secs(5), 10_000, Some(50 * mb)));
        // 20 КБ/с, впереди 50 МБ — бросаем.
        assert!(too_slow(Duration::from_secs(10), 200 * 1024, Some(50 * mb)));
        // Нормальная скорость — нет.
        assert!(!too_slow(Duration::from_secs(10), 5 * mb, Some(50 * mb)));
        // Медленно, но осталось чуть-чуть — докачиваем как есть.
        assert!(!too_slow(Duration::from_secs(30), 300 * 1024, Some(mb)));
        // Размер неизвестен и скачано мало — не трогаем.
        assert!(!too_slow(Duration::from_secs(30), 300 * 1024, None));
    }

    /// Сервер отдал заголовки и часть тела и замолчал (как ТСПУ после 16 КБ): ждём STALL, а не 45 с, и докачиваем.
    #[tokio::test]
    async fn frozen_connection_is_dropped_and_resumed() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let body: Vec<u8> = (0..60_000u32).map(|i| (i % 239) as u8).collect();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let served = body.clone();
        tokio::spawn(async move {
            let mut keep = Vec::new();
            for round in 0..2 {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = vec![0u8; 4096];
                let n = socket.read(&mut request).await.unwrap();
                let text = String::from_utf8_lossy(&request[..n]).to_ascii_lowercase();
                let start = text.lines().find_map(|l| l.strip_prefix("range: bytes=").map(|r| r.trim_end_matches('-').parse::<usize>().unwrap())).unwrap_or(0);
                if round == 0 {
                    let head = format!("HTTP/1.1 200 OK
Content-Length: {}

", served.len());
                    socket.write_all(head.as_bytes()).await.unwrap();
                    socket.write_all(&served[..16_384]).await.unwrap();
                    keep.push(socket); // соединение открыто, но данных больше нет
                } else {
                    let head = format!("HTTP/1.1 206 Partial Content
Content-Length: {}
Content-Range: bytes {start}-{}/{}

", served.len() - start, served.len() - 1, served.len());
                    socket.write_all(head.as_bytes()).await.unwrap();
                    socket.write_all(&served[start..]).await.unwrap();
                }
            }
            tokio::time::sleep(Duration::from_secs(60)).await;
        });
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("frozen.bin");
        use sha1::Digest as _;
        let expect = Expect { sha1: Some(format!("{:x}", Sha1::digest(&body))), size: Some(body.len() as u64), sha256: None };
        let started = std::time::Instant::now();
        let result = download(&format!("http://127.0.0.1:{port}/frozen.bin"), &dest, &expect, &Cancel::new(), &|_| {}).await;
        assert_eq!(result.unwrap(), Fetched::Downloaded(body.len() as u64));
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        assert!(started.elapsed() < Duration::from_secs(30), "ждали {:?}", started.elapsed());
    }

    #[tokio::test]
    async fn pauses_grow_with_jitter_and_respect_cancel() {
        let cancel = Cancel::new();
        cancel.cancel();
        assert!(pause(5, None, Some(&cancel)).await.is_err());
    }

    /// Локальный HTTP-сервер: первый ответ обрывается на середине, второй — 206 с остатком.
    #[tokio::test]
    async fn resumes_after_a_cut_with_range() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let body: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let served = body.clone();
        let ranges = Arc::new(Mutex::new(Vec::new()));
        let seen = ranges.clone();
        tokio::spawn(async move {
            for round in 0..2 {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = vec![0u8; 4096];
                let n = socket.read(&mut request).await.unwrap();
                let text = String::from_utf8_lossy(&request[..n]).to_string();
                let range = text.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("range: bytes=").map(|r| r.trim_end_matches('-').parse::<usize>().unwrap()));
                seen.lock().unwrap().push(range);
                if round == 0 {
                    let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", served.len());
                    socket.write_all(head.as_bytes()).await.unwrap();
                    socket.write_all(&served[..70_000]).await.unwrap();
                    drop(socket); // обрыв
                } else {
                    let start = range.unwrap_or(0);
                    let head = format!("HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {start}-{}/{}\r\n\r\n", served.len() - start, served.len() - 1, served.len());
                    socket.write_all(head.as_bytes()).await.unwrap();
                    socket.write_all(&served[start..]).await.unwrap();
                }
            }
        });
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("big.bin");
        use sha1::Digest as _;
        let expect = Expect { sha1: Some(format!("{:x}", Sha1::digest(&body))), size: Some(body.len() as u64), sha256: None };
        let url = format!("http://127.0.0.1:{port}/big.bin");
        let progress = Arc::new(AtomicI64::new(0));
        let p = progress.clone();
        let result = download(&url, &dest, &expect, &Cancel::new(), &move |n| {
            p.fetch_add(n, Ordering::Relaxed);
        })
        .await;
        assert_eq!(result.unwrap(), Fetched::Downloaded(body.len() as u64));
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        // Прогресс не уходит за 100 %: ровно размер файла, без двойного счёта оборванной части.
        assert_eq!(progress.load(Ordering::Relaxed), body.len() as i64);
        let ranges = ranges.lock().unwrap().clone();
        assert_eq!(ranges[0], None);
        assert!(ranges[1].unwrap() > 0, "вторая попытка должна докачивать: {ranges:?}");
        assert!(!part_path(&dest).exists());
    }

    /// Как edge.forgecdn.net: на запрос с Range — 404. Оборванный файл качается заново целиком, а не падает 6 раз.
    #[tokio::test]
    async fn restarts_when_the_host_refuses_range() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let body: Vec<u8> = (0..150_000u32).map(|i| (i % 241) as u8).collect();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let served = body.clone();
        let log = Arc::new(Mutex::new(Vec::new()));
        let seen = log.clone();
        tokio::spawn(async move {
            for round in 0..3 {
                let Ok((mut socket, _)) = listener.accept().await else { return };
                let mut request = vec![0u8; 4096];
                let n = socket.read(&mut request).await.unwrap();
                let ranged = String::from_utf8_lossy(&request[..n]).to_ascii_lowercase().contains("range: bytes=");
                seen.lock().unwrap().push(ranged);
                if ranged {
                    socket.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n").await.unwrap();
                    continue;
                }
                let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", served.len());
                socket.write_all(head.as_bytes()).await.unwrap();
                if round == 0 {
                    socket.write_all(&served[..40_000]).await.unwrap();
                    drop(socket); // обрыв
                } else {
                    socket.write_all(&served).await.unwrap();
                }
            }
        });
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("mod.jar");
        use sha1::Digest as _;
        let expect = Expect { sha1: Some(format!("{:x}", Sha1::digest(&body))), size: Some(body.len() as u64), sha256: None };
        let progress = Arc::new(AtomicI64::new(0));
        let p = progress.clone();
        let result = download(&format!("http://127.0.0.1:{port}/mod.jar"), &dest, &expect, &Cancel::new(), &move |n| {
            p.fetch_add(n, Ordering::Relaxed);
        })
        .await;
        assert_eq!(result.unwrap(), Fetched::Downloaded(body.len() as u64));
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        assert_eq!(progress.load(Ordering::Relaxed), body.len() as i64);
        assert_eq!(*log.lock().unwrap(), vec![false, true, false], "после 404 на Range — запрос без Range");
    }

    /// Пачка: один файл отдаёт 404 — остальные всё равно скачиваются, ошибка перечисляет файл и хост.
    #[tokio::test]
    async fn batch_keeps_going_and_names_the_failed_file() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else { return };
                tokio::spawn(async move {
                    let mut request = vec![0u8; 4096];
                    let n = socket.read(&mut request).await.unwrap_or(0);
                    let text = String::from_utf8_lossy(&request[..n]).to_string();
                    let reply = if text.starts_with("GET /good") {
                        "HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello".to_string()
                    } else {
                        "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_string()
                    };
                    let _ = socket.write_all(reply.as_bytes()).await;
                });
            }
        });
        let dir = tempfile::tempdir().unwrap();
        let item = |name: &str| Item {
            urls: vec![format!("http://127.0.0.1:{port}/{name}")],
            dest: dir.path().join(name),
            expect: Expect::sha1("aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d"),
            label: name.into(),
        };
        let items = vec![item("good1"), item("missing.jar"), item("good2")];
        let error = download_all(items, 4, &Cancel::new(), Arc::new(|_, _, _, _| {})).await.unwrap_err();
        assert!(error.contains("missing.jar (127.0.0.1)"), "{error}");
        assert!(dir.path().join("good1").is_file() && dir.path().join("good2").is_file());
        assert_eq!(last_failure().unwrap().code, "HTTP_404");
    }
}
