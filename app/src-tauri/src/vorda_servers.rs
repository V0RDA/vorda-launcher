//! «Серверы VORDA» : свои серверы за прокси Velocity.
//! «Играть»: лаунчер сам готовит лёгкую сборку под версию сервера (Fabric + VORDA Nexus + FPS-бустер, как у испытаний),
//! в самом конце подготовки берёт у сайта пропуск (`POST servers/<id>/ticket`, живёт 3 минуты, гасится прокси при входе)
//! и запускает игру сразу на сервер. Без лицензии вход — аккаунтом VORDA через authlib-injector (ник = ник VORDA),
//! с лицензией Microsoft — обычной сессией Mojang (скин свой). Адрес сервера — только `playvorda.ru` и поддомены.
use crate::account::{Accounts, ApiReply};
use crate::game_accounts::{GameAccount, GameAccounts};
use crate::library;
use crate::runtime::launch::Auth;
use crate::runtime::Layout;
use crate::util::{self, Res};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Метка в описании сборки: Библиотека может её не показывать.
pub const SOURCE: &str = "vorda-server";

/// id сервера как на сайте: `anarchy`, `last-dawn`.
pub fn valid_id(id: &str) -> bool {
    (2..=32).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') && !id.starts_with('-')
}

/// Папка сборки сервера.
pub fn slug(id: &str) -> String {
    format!("vorda-server-{id}")
}

/// Адрес из ответа сайта — только `playvorda.ru` и его поддомены (как у испытаний).
pub fn clean_address(value: Option<&str>) -> Option<String> {
    crate::challenge::clean_server(Some(value?))
}

/// Версия Minecraft с сайта: `26.3`, `1.21.11`.
fn clean_minecraft(v: &str) -> Option<String> {
    ((3..=16).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_digit() || b == b'.') && !v.starts_with('.')).then(|| v.to_string())
}

/// Сервер из списка сайта (`GET servers/vorda`), который можно запустить: открыт, сборка «lite», версия понятна.
#[derive(Clone, Debug, PartialEq)]
pub struct Playable {
    pub id: String,
    pub name: String,
    pub minecraft: String,
}

pub fn playable_from(list: &Value, id: &str) -> Res<Playable> {
    let s = list["servers"].as_array().and_then(|a| a.iter().find(|s| s["id"] == id)).ok_or("Такого сервера VORDA нет.")?;
    let name = util::clean_text(s["name"].as_str().unwrap_or("Сервер VORDA"), 60);
    match s["state"].as_str() {
        Some("open") => {}
        Some("soon") => return Err(format!("«{name}» скоро откроется.")),
        _ => return Err(format!("«{name}» сейчас закрыт. Загляни позже.")),
    }
    if s["client"] != "lite" {
        return Err(format!("Сборку для «{name}» лаунчер пока не умеет ставить. Обнови лаунчер."));
    }
    let minecraft = s["minecraft"].as_str().and_then(clean_minecraft).ok_or("Сайт прислал неизвестную версию сервера.")?;
    Ok(Playable { id: id.into(), name, minecraft })
}

/// Сборка-клиент сервера: создаётся один раз, версия Minecraft держится равной серверу; Nexus и FPS-бустер включены.
pub fn ensure_pack(layout: &Layout, server: &Playable) -> Res<PathBuf> {
    if !valid_id(&server.id) {
        return Err("Такого сервера VORDA нет.".into());
    }
    let instances = layout.instances();
    if !util::real_dir(&instances) {
        return Err("Папка сборок VORDA недоступна.".into());
    }
    let dir = instances.join(slug(&server.id));
    if std::fs::symlink_metadata(&dir).is_ok_and(|m| !m.is_dir()) {
        return Err("Папка сборки сервера занята файлом.".into());
    }
    std::fs::create_dir_all(dir.join(".vorda")).map_err(|_| "Не удалось создать сборку сервера.")?;
    let mut manifest = library::read_manifest(&dir).unwrap_or_default();
    let fresh = manifest.get("minecraft").and_then(Value::as_str) != Some(server.minecraft.as_str());
    manifest.insert("name".into(), json!(format!("VORDA · {}", server.name)));
    manifest.insert("source".into(), json!(SOURCE));
    manifest.insert("vordaServer".into(), json!(server.id));
    if fresh || !manifest.get("loader").and_then(Value::as_str).is_some_and(|l| l.starts_with("fabric")) {
        manifest.insert("minecraft".into(), json!(server.minecraft));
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

/// Как войти: лицензия Microsoft — своей сессией; иначе — аккаунтом VORDA (`POST game/session`, authlib-injector).
/// Второе значение — true, если вход аккаунтом VORDA (нужен authlib-injector).
pub async fn launch_auth(accounts: &Accounts, players: &GameAccounts) -> Res<(Auth, GameAccount, bool)> {
    if let Ok((auth, player)) = players.launch_auth().await {
        if player.kind == "microsoft" {
            return Ok((auth, player, false));
        }
    }
    let (auth, player) = crate::challenge::vorda_auth(accounts).await?;
    Ok((auth, player, true))
}

/// Ответ `POST servers/<id>/ticket` → адрес сервера или понятная ошибка.
pub fn ticket_from(reply: &ApiReply) -> Res<String> {
    if reply.status != 200 {
        let text = reply.data["error"].as_str().map(|t| util::clean_text(t, 300)).filter(|t| !t.is_empty());
        return Err(text.unwrap_or_else(|| match reply.status {
            423 => "Сервер скоро откроется.".into(),
            503 => "Сервер сейчас закрыт. Загляни позже.".into(),
            429 => "Слишком много запусков подряд. Подожди минуту.".into(),
            401 | 403 => "Войди в аккаунт VORDA, чтобы играть на серверах VORDA.".into(),
            s => format!("Сайт VORDA не выдал пропуск на сервер (HTTP {s})."),
        }));
    }
    clean_address(reply.data["server"]["address"].as_str()).ok_or_else(|| "Сайт прислал неизвестный адрес сервера.".into())
}

/// Пропуск — в самом конце подготовки (он живёт 3 минуты до входа). Игровой ключ уже взят в launch_auth.
pub async fn take_ticket(accounts: &Accounts, id: &str) -> Res<String> {
    if !valid_id(id) {
        return Err("Такого сервера VORDA нет.".into());
    }
    let reply = accounts.api("POST", &format!("servers/{id}/ticket"), Some(json!({"session": false}))).await?;
    ticket_from(&reply)
}

// ------------------------------------------------------------------ пинг (Server List Ping)

fn varint(mut n: u32, out: &mut Vec<u8>) {
    loop {
        let b = (n & 0x7f) as u8;
        n >>= 7;
        if n == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

fn frame(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + 5);
    varint(body.len() as u32, &mut out);
    out.extend_from_slice(body);
    out
}

async fn read_varint<R: AsyncReadExt + Unpin>(r: &mut R) -> Res<u32> {
    let mut n: u32 = 0;
    for i in 0..5 {
        let b = r.read_u8().await.map_err(|_| "Сервер не ответил.")?;
        n |= u32::from(b & 0x7f) << (7 * i);
        if b & 0x80 == 0 {
            return Ok(n);
        }
    }
    Err("Сервер ответил непонятно.".into())
}

/// Что показать на карточке: онлайн, слоты, версия, задержка (мс).
pub fn ping_view(status: &Value, ms: u64) -> Value {
    let num = |v: &Value| v.as_u64().map(|n| n.min(100_000));
    json!({
        "online": num(&status["players"]["online"]),
        "max": num(&status["players"]["max"]),
        "version": status["version"]["name"].as_str().map(|v| util::clean_text(v, 40)),
        "ms": ms,
    })
}

/// Server List Ping (протокол Minecraft, состояние status) к адресу VORDA: онлайн и задержка. Только playvorda.ru.
pub async fn ping(address: &str) -> Res<Value> {
    let clean = clean_address(Some(address)).ok_or("Пинг — только серверов VORDA.")?;
    let (host, port) = library::parse_server(&clean).ok_or("Неверный адрес сервера.")?;
    let work = async {
        let started = Instant::now();
        let mut s = tokio::net::TcpStream::connect((host.as_str(), port)).await.map_err(|_| "Сервер недоступен.")?;
        let connected = started.elapsed().as_millis() as u64;
        let mut hs = vec![0x00];
        varint(769, &mut hs);
        varint(host.len() as u32, &mut hs);
        hs.extend_from_slice(host.as_bytes());
        hs.extend_from_slice(&port.to_be_bytes());
        varint(1, &mut hs);
        s.write_all(&frame(&hs)).await.map_err(|_| "Сервер недоступен.")?;
        s.write_all(&frame(&[0x00])).await.map_err(|_| "Сервер недоступен.")?;
        let len = read_varint(&mut s).await?;
        if !(2..=262_144).contains(&len) {
            return Err("Сервер ответил непонятно.".into());
        }
        let mut body = vec![0u8; len as usize];
        s.read_exact(&mut body).await.map_err(|_| "Сервер не ответил.")?;
        let mut cur = std::io::Cursor::new(body);
        let id = read_varint(&mut cur).await?;
        let text_len = read_varint(&mut cur).await? as usize;
        let start = cur.position() as usize;
        let body = cur.into_inner();
        if id != 0 || start + text_len > body.len() {
            return Err("Сервер ответил непонятно.".into());
        }
        let status: Value = serde_json::from_slice(&body[start..start + text_len]).map_err(|_| "Сервер ответил непонятно.")?;
        Ok::<Value, String>(ping_view(&status, connected.max(1)))
    };
    tokio::time::timeout(Duration::from_secs(5), work).await.map_err(|_| "Сервер не ответил за 5 секунд.".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(status: u16, data: Value) -> ApiReply {
        ApiReply { status, data }
    }

    #[test]
    fn ids_and_addresses() {
        assert!(valid_id("anarchy") && valid_id("last-dawn"));
        assert!(!valid_id("../x") && !valid_id("A") && !valid_id("-x") && !valid_id("x"));
        assert_eq!(slug("anarchy"), "vorda-server-anarchy");
        assert_eq!(clean_address(Some("mc.playvorda.ru:25577")).as_deref(), Some("mc.playvorda.ru:25577"));
        assert!(clean_address(Some("mc.playvorda.ru.evil.com:25577")).is_none());
        assert!(clean_address(Some("evil.example:25565")).is_none());
        assert!(clean_address(None).is_none());
    }

    #[test]
    fn playable_only_open_lite() {
        let list = json!({"servers": [
            {"id": "anarchy", "name": "Анархия", "state": "open", "client": "lite", "minecraft": "26.3"},
            {"id": "deadline", "name": "Мёртвая ветка", "state": "soon", "client": null, "minecraft": null},
            {"id": "x1", "name": "X", "state": "open", "client": "lite", "minecraft": "../26"},
            {"id": "x2", "name": "Y", "state": "closed", "client": "lite", "minecraft": "26.3"}
        ]});
        assert_eq!(playable_from(&list, "anarchy").unwrap(), Playable { id: "anarchy".into(), name: "Анархия".into(), minecraft: "26.3".into() });
        assert!(playable_from(&list, "deadline").unwrap_err().contains("скоро"));
        assert!(playable_from(&list, "x1").is_err());
        assert!(playable_from(&list, "x2").unwrap_err().contains("закрыт"));
        assert!(playable_from(&list, "nope").is_err());
    }

    #[test]
    fn ticket_reply_is_checked() {
        assert_eq!(ticket_from(&reply(200, json!({"server": {"address": "mc.playvorda.ru:25577"}}))).unwrap(), "mc.playvorda.ru:25577");
        assert!(ticket_from(&reply(200, json!({"server": {"address": "evil.example:1"}}))).is_err());
        assert!(ticket_from(&reply(403, json!({"error": "Ты заблокирован"}))).unwrap_err().contains("заблокирован"));
        assert!(ticket_from(&reply(423, json!({}))).unwrap_err().contains("скоро"));
    }

    #[test]
    fn pack_is_created_once_per_server() {
        let root = std::env::temp_dir().join(format!("vorda-servers-{}", util::time_ms()));
        let layout = Layout::new(&root);
        std::fs::create_dir_all(layout.instances()).unwrap();
        let server = Playable { id: "anarchy".into(), name: "Анархия".into(), minecraft: "26.3".into() };
        let dir = ensure_pack(&layout, &server).unwrap();
        assert!(dir.ends_with("vorda-server-anarchy"));
        let m = library::read_manifest(&dir).unwrap();
        assert_eq!((m["minecraft"].as_str(), m["loader"].as_str(), m["source"].as_str()), (Some("26.3"), Some("fabric"), Some(SOURCE)));
        assert!(crate::link::nexus::pack_wants(&dir));
        library::update_manifest(&dir, |m| {
            m.insert("loader".into(), json!("fabric-0.18.1"));
        })
        .unwrap();
        ensure_pack(&layout, &server).unwrap();
        assert_eq!(library::read_manifest(&dir).unwrap()["loader"], "fabric-0.18.1", "выбранный загрузчик не сбрасывается");
        let newer = Playable { minecraft: "26.4".into(), ..server };
        ensure_pack(&layout, &newer).unwrap();
        let m = library::read_manifest(&dir).unwrap();
        assert_eq!((m["minecraft"].as_str(), m["loader"].as_str()), (Some("26.4"), Some("fabric")), "сервер обновился — сборка за ним");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn ping_view_is_clamped() {
        let v = ping_view(&json!({"players": {"online": 7, "max": 200}, "version": {"name": "Velocity 3.4.0-26.3"}}), 41);
        assert_eq!(v, json!({"online": 7, "max": 200, "version": "Velocity 3.4.0-26.3", "ms": 41}));
        assert_eq!(ping_view(&json!({}), 5)["online"], Value::Null);
    }

    #[tokio::test]
    async fn ping_refuses_foreign_hosts() {
        assert!(ping("example.com:25565").await.unwrap_err().contains("VORDA"));
    }
}
