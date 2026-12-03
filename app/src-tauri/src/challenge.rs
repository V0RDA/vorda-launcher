//! «Испытания VORDA» (docs/quests/CHALLENGES.md, challenges/README.md): своя лёгкая сборка (Fabric под версию
//! сервера + VORDA Nexus + FPS-бустер) и запуск сразу на сервер испытаний со входом аккаунтом VORDA через
//! authlib-injector (как на «Эпоху»). Билет сайта живёт 60 с, поэтому его берём в самом конце подготовки — когда
//! Minecraft, загрузчик и моды уже скачаны: сервер гасит открытый билет аккаунта, увидев вход (`redeem {userId}`).
use crate::account::{Accounts, ApiReply};
use crate::game_accounts::GameAccount;
use crate::library;
use crate::runtime::launch::Auth;
use crate::runtime::Layout;
use crate::util::{self, Res};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;

/// Папка сборки испытаний (одна на всех, ставится один раз).
pub const SLUG: &str = "vorda-challenges";
/// Метка в описании сборки: интерфейс может не показывать её в Библиотеке.
pub const SOURCE: &str = "vorda-challenges";
/// Версия сервера испытаний (Paper 1.21.11).
pub const MINECRAFT: &str = "1.21.11";
/// Сервер входа VORDA для authlib-injector — только этот адрес, не из ответа сайта.
pub const AUTH_SERVER: &str = "https://playvorda.ru/authserver/";
/// Адрес по умолчанию (challenges/README.md); сайт присылает свой в `server`.
pub const DEFAULT_SERVER: &str = "mc.playvorda.ru:25564";

/// Попытка, которую ведёт лаунчер. Одна за раз (сайт тоже закрывает старые при новом билете).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Attempt {
    pub challenge_id: String,
    pub attempt_id: Option<String>,
    pub server: Option<String>,
    pub expires_at: Option<String>,
    pub challenge: Value,
    /// preparing | playing | finished | failed
    pub phase: String,
    pub result: Option<Value>,
    pub error: Option<String>,
}

static CURRENT: Mutex<Option<Attempt>> = Mutex::new(None);

fn slot() -> std::sync::MutexGuard<'static, Option<Attempt>> {
    CURRENT.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn current() -> Option<Attempt> {
    slot().clone()
}

/// Вид для интерфейса (событие `vorda:challenge`).
pub fn view(a: &Attempt) -> Value {
    let mut v = json!({"challengeId": a.challenge_id, "attemptId": a.attempt_id, "phase": a.phase, "challenge": a.challenge});
    if let Some(r) = &a.result {
        v["result"] = r.clone();
    }
    if let Some(e) = &a.error {
        v["error"] = json!(e);
    }
    if let Some(s) = &a.expires_at {
        v["expiresAt"] = json!(s);
    }
    v
}

/// id испытания как у плагина: `one-block`, `parkour-1`.
pub fn valid_id(id: &str) -> bool {
    (1..=40).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') && !id.starts_with('-')
}

/// 01.12 (владелец: «Сайт прислал неверный билет на испытание»): сайт делает id в base64url (`ca_24lTvTDMjd-M21BMT3qJdg`) —
/// с «-» и «_»; раньше «-» отвергался, и примерно каждая третья попытка падала с «неверным билетом».
fn valid_attempt(id: &str) -> bool {
    id.starts_with("ca_") && (4..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Адрес сервера испытаний из ответа сайта — только `playvorda.ru` и его поддомены.
pub fn clean_server(value: Option<&str>) -> Option<String> {
    let (host, port) = library::parse_server(value.unwrap_or(DEFAULT_SERVER))?;
    let host = host.to_ascii_lowercase();
    (host == "playvorda.ru" || host.ends_with(".playvorda.ru")).then(|| format!("{host}:{port}"))
}

/// Начать: новая попытка в фазе подготовки. Прежняя (если была) забывается.
pub fn begin(challenge_id: &str) -> Res<Attempt> {
    if !valid_id(challenge_id) {
        return Err("Такого испытания нет.".into());
    }
    let a = Attempt { challenge_id: challenge_id.into(), phase: "preparing".into(), challenge: Value::Null, ..Attempt::default() };
    *slot() = Some(a.clone());
    Ok(a)
}

fn update(challenge_id: &str, change: impl FnOnce(&mut Attempt)) -> Option<Attempt> {
    let mut slot = slot();
    let a = slot.as_mut().filter(|a| a.challenge_id == challenge_id)?;
    change(a);
    Some(a.clone())
}

pub fn fail(challenge_id: &str, error: &str) -> Option<Attempt> {
    update(challenge_id, |a| {
        if a.phase != "finished" {
            a.phase = "failed".into();
            a.error = Some(util::clean_text(error, 300));
        }
    })
}

pub fn playing(challenge_id: &str) -> Option<Attempt> {
    update(challenge_id, |a| {
        if a.phase == "preparing" {
            a.phase = "playing".into();
        }
    })
}

/// Ответ `POST challenges/ticket` → попытка (attemptId, сервер) или понятная ошибка.
pub fn ticket_from(challenge_id: &str, reply: &ApiReply) -> Res<Attempt> {
    if reply.status != 200 {
        let text = reply.data["error"].as_str().map(|t| util::clean_text(t, 300)).filter(|t| !t.is_empty());
        return Err(text.unwrap_or_else(|| match reply.status {
            503 => "Испытания пока закрыты. Загляни позже.".into(),
            429 => "Слишком много попыток за час. Передохни и попробуй позже.".into(),
            401 | 403 => "Войди в аккаунт VORDA, чтобы начать испытание.".into(),
            s => format!("Сайт VORDA не выдал билет на испытание (HTTP {s})."),
        }));
    }
    let attempt_id = reply.data["attemptId"].as_str().filter(|a| valid_attempt(a)).ok_or("Сайт прислал неверный билет на испытание.")?;
    let server = clean_server(reply.data["server"].as_str()).ok_or("Сайт прислал неизвестный адрес сервера испытаний.")?;
    let expires_at = reply.data["expiresAt"].as_str().map(|s| util::clean_text(s, 40));
    let challenge = reply.data["challenge"].clone();
    update(challenge_id, |a| {
        a.attempt_id = Some(attempt_id.into());
        a.server = Some(server.clone());
        a.expires_at = expires_at.clone();
        a.challenge = challenge.clone();
    })
    .ok_or_else(|| "Испытание отменено.".into())
}

/// Взять билет (в конце подготовки игры) → адрес сервера для входа.
pub async fn take_ticket(accounts: &Accounts, challenge_id: &str) -> Res<String> {
    let reply = accounts.api("POST", "challenges/ticket", Some(json!({"challengeId": challenge_id}))).await?;
    let a = ticket_from(challenge_id, &reply)?;
    a.server.ok_or_else(|| "Сервер испытаний не назначен.".into())
}

/// Ответ `GET challenges/attempts/<id>`: `{state, result?}` → завершённый результат, если он уже есть.
pub fn finished_result(reply: &Value) -> Option<Value> {
    let r = reply.get("result").filter(|r| r.is_object())?;
    let num = |k: &str| r.get(k).and_then(Value::as_f64).map(|n| json!(n));
    let mut out = json!({"completed": r["completed"].as_bool().unwrap_or(false)});
    for key in ["timeMs", "score", "reward", "place"] {
        if let Some(n) = num(key) {
            out[key] = n;
        }
    }
    if let Some(s) = r["status"].as_str() {
        out["status"] = json!(util::clean_text(s, 40));
    }
    Some(out)
}

pub fn finish(challenge_id: &str, result: Option<Value>) -> Option<Attempt> {
    update(challenge_id, |a| {
        a.phase = "finished".into();
        a.result = result;
        a.error = None;
    })
}

/// Вход аккаунтом VORDA: `POST game/session` → `{authServer, profile:{id,name}, accessToken}`.
pub fn session_from(data: &Value) -> Res<(Auth, GameAccount)> {
    let name = data["profile"]["name"].as_str().unwrap_or_default();
    let id = data["profile"]["id"].as_str().unwrap_or_default();
    let token = data["accessToken"].as_str().unwrap_or_default();
    let hex = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    let name_ok = (3..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if data["authServer"] != AUTH_SERVER || !name_ok || !hex(id, 32) || !hex(token, 64) {
        return Err("Сайт VORDA не выдал вход в игру. Войди в лаунчер заново.".into());
    }
    let auth = Auth { name: name.into(), uuid: id.into(), token: token.into(), user_type: "mojang".into(), xuid: String::new() };
    let player = GameAccount {
        id: format!("vorda-{id}"),
        kind: "vorda".into(),
        name: name.into(),
        uuid: id.into(),
        skin: None,
        slim: false,
        cape: None,
        added_at: String::new(),
    };
    Ok((auth, player))
}

pub async fn vorda_auth(accounts: &Accounts) -> Res<(Auth, GameAccount)> {
    let reply = accounts.api("POST", "game/session", Some(json!({}))).await?;
    if reply.status != 200 {
        let text = reply.data["error"].as_str().map(|t| util::clean_text(t, 300)).filter(|t| !t.is_empty());
        return Err(text.unwrap_or_else(|| "Сайт VORDA не выдал вход в игру. Войди в лаунчер заново.".into()));
    }
    session_from(&reply.data)
}

/// Аргументы Java для входа VORDA (authlib-injector + без пространства Mojang и ключей профиля, как у «Эпохи»).
pub fn vorda_jvm(injector: String) -> Vec<String> {
    vec![injector, "-Dauthlibinjector.mojangNamespace=disabled".into(), "-Dauthlibinjector.profileKey=disabled".into()]
}

/// Сборка испытаний: создаётся один раз; версия Minecraft держится равной серверу. Nexus и FPS-бустер — включены.
pub fn ensure_pack(layout: &Layout) -> Res<PathBuf> {
    let instances = layout.instances();
    if !util::real_dir(&instances) {
        return Err("Папка сборок VORDA недоступна.".into());
    }
    let dir = instances.join(SLUG);
    if std::fs::symlink_metadata(&dir).is_ok_and(|m| !m.is_dir()) {
        return Err("Папка сборки испытаний занята файлом.".into());
    }
    std::fs::create_dir_all(dir.join(".vorda")).map_err(|_| "Не удалось создать сборку испытаний.")?;
    let mut manifest = library::read_manifest(&dir).unwrap_or_default();
    let fresh = manifest.get("minecraft").and_then(Value::as_str) != Some(MINECRAFT);
    manifest.insert("name".into(), json!("VORDA Испытания"));
    manifest.insert("source".into(), json!(SOURCE));
    if fresh || !manifest.get("loader").and_then(Value::as_str).is_some_and(|l| l.starts_with("fabric")) {
        manifest.insert("minecraft".into(), json!(MINECRAFT));
        manifest.insert("loader".into(), json!("fabric"));
    }
    manifest.entry("createdAt").or_insert_with(|| json!(util::iso_now()));
    library::write_manifest(&dir, &manifest)?;
    crate::link::nexus::want_for_pack(&dir)?;
    if library::read_settings(&dir).boost != "on" {
        library::save_settings(&dir, &json!({"boost": "on"}))?;
    }
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(status: u16, data: Value) -> ApiReply {
        ApiReply { status, data }
    }

    #[test]
    fn ticket_and_result_flow() {
        assert!(begin("../x").is_err());
        begin("one-block").unwrap();
        // настоящие id сайта (base64url, 01.12) — с «-» и «_»
        assert!(valid_attempt("ca_24lTvTDMjd-M21BMT3qJdg") && valid_attempt("ca_ESEsdnuXgqfcw_wiVgoGIw"));
        assert!(!valid_attempt("ca_a/b") && !valid_attempt("ca_a b") && !valid_attempt("xx_abc"));
        let bad = ticket_from("one-block", &reply(200, json!({"attemptId": "ca_abc", "server": "evil.example:25564"})));
        assert!(bad.is_err());
        assert!(ticket_from("one-block", &reply(503, json!({}))).unwrap_err().contains("закрыты"));
        let a = ticket_from(
            "one-block",
            &reply(200, json!({"ticket": "vct_x", "attemptId": "ca_0123456789abcdef", "server": "mc.playvorda.ru:25564", "expiresAt": "2026-11-21T10:00:00.000Z", "challenge": {"id": "one-block"}})),
        )
        .unwrap();
        assert_eq!(a.server.as_deref(), Some("mc.playvorda.ru:25564"));
        assert_eq!(playing("one-block").unwrap().phase, "playing");
        assert!(playing("parkour-1").is_none());
        let result = finished_result(&json!({"state": "done", "result": {"completed": true, "timeMs": 252000, "status": "paid", "reward": 15, "place": 3, "extra": "x"}})).unwrap();
        assert_eq!(result, json!({"completed": true, "timeMs": 252000.0, "status": "paid", "reward": 15.0, "place": 3.0}));
        assert!(finished_result(&json!({"state": "redeemed"})).is_none());
        let done = finish("one-block", Some(result)).unwrap();
        assert_eq!(view(&done)["phase"], "finished");
        // Поздняя ошибка запуска не перекрывает результат.
        assert_eq!(fail("one-block", "x").unwrap().phase, "finished");
        assert_eq!(clean_server(None).as_deref(), Some(DEFAULT_SERVER));
        assert!(clean_server(Some("playvorda.ru.evil.com:25564")).is_none());
    }

    #[test]
    fn vorda_session_is_checked() {
        let good = json!({"authServer": AUTH_SERVER, "profile": {"id": "0123456789abcdef0123456789abcdef", "name": "Steve_1"}, "accessToken": "a".repeat(64)});
        let (auth, player) = session_from(&good).unwrap();
        assert_eq!((auth.user_type.as_str(), player.kind.as_str()), ("mojang", "vorda"));
        let mut other = good.clone();
        other["authServer"] = json!("https://evil.example/authserver/");
        assert!(session_from(&other).is_err());
        let mut short = good;
        short["accessToken"] = json!("abc");
        assert!(session_from(&short).is_err());
    }

    #[test]
    fn challenge_pack_is_created_once() {
        let root = std::env::temp_dir().join(format!("vorda-challenge-{}", util::time_ms()));
        let layout = Layout::new(&root);
        std::fs::create_dir_all(layout.instances()).unwrap();
        let dir = ensure_pack(&layout).unwrap();
        let manifest = library::read_manifest(&dir).unwrap();
        assert_eq!((manifest["minecraft"].as_str(), manifest["loader"].as_str(), manifest["source"].as_str()), (Some(MINECRAFT), Some("fabric"), Some(SOURCE)));
        assert!(crate::link::nexus::pack_wants(&dir));
        assert_eq!(library::read_settings(&dir).boost, "on");
        // Загрузчик, выбранный при первом запуске, не сбрасывается.
        library::update_manifest(&dir, |m| {
            m.insert("loader".into(), json!("fabric-0.17.3"));
        })
        .unwrap();
        ensure_pack(&layout).unwrap();
        assert_eq!(library::read_manifest(&dir).unwrap()["loader"], "fabric-0.17.3");
        let _ = std::fs::remove_dir_all(root);
    }
}
