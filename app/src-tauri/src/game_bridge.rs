//! Мост лаунчер ↔ игра для VORDA Nexus 1.5+ (оверлей «Друзья и чат» по Shift+Tab, VORDA AI, дневник мира,
//! мастерство сборки). Контракт мода — `mod/src/main/java/ru/playvorda/nexus/NexusBridge.java`:
//! - лаунчер пишет `<папка лаунчера>/bridge.json` = `{version: 1, port, secret, pid}` (мод ищет его в
//!   `getGameDir().parent.parent`, то есть рядом с `instances/`; secret — ровно 64 hex);
//! - мод шлёт `POST http://127.0.0.1:<port>/<action>` с JSON-объектом и заголовком `X-Vorda-Bridge: <secret>`;
//! - ответ — JSON-объект с кодом 200; ошибка — `{error: "текст для игрока"}` с любым другим кодом.
//!
//! Ключ входа VORDA в игру не попадает: к сайту ходит ядро (белый список `account::route_allowed`).
//! Защита: слушаем только 127.0.0.1 и только пока идёт игра; новый ключ 256 бит на каждый запуск (сравнение
//! за постоянное время); точный `Host` (DNS rebinding) и никаких `Origin`/`Sec-Fetch-*` (страница браузера не пройдёт);
//! лимиты на заголовки, тело и число соединений; таймауты чтения и записи; лимит частоты каждого действия
//! ([`per_minute`]: мод из сборки игрока не разошлёт друзьям сотни сообщений и приглашений от его имени).
//!
//! Действия как в старом лаунчере (`_reference/.../main.cjs`, startBridge): social, socialInvite, socialAnswer, chat,
//! say, call, beat, kubik, diary, diaryRead, openWorld, replay (+ status). `call` — голосовой (voice.rs, за флагом VORDA_VOICE). Чего пока нет (голосовые
//! звонки без флага, «Принять» приглашение из игры, открыть мир VORDA в окне лаунчера, перемотки) — понятный отказ: мод
//! показывает текст ошибки игроку и ничего не ломает.
use crate::util::{self, Res};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub const FILE: &str = "bridge.json";
/// Заголовки запроса целиком.
const MAX_HEAD: usize = 8 * 1024;
/// Тело обычного действия (у VORDA AI контекст до 60 000 знаков — это до ~180 КБ JSON).
pub const MAX_BODY: usize = 256 * 1024;
/// Больше этого не читаем вовсе (перемотка из мода — до ~24 МБ base64: её дочитываем и отвечаем отказом).
const MAX_DRAIN: usize = 32 * 1024 * 1024;
const MAX_CONNECTIONS: usize = 16;
const IO_TIMEOUT: Duration = Duration::from_secs(10);

/// Сколько раз за минуту мод может звать действие (аудит 24.11, G24-1). Мост от имени игрока пишет друзьям, зовёт
/// их в мир (и в Telegram) и спрашивает VORDA AI: зацикленный или вредный мод из сборки не должен делать это без
/// конца. Обычный мод укладывается с запасом: «Друзья» — раз в 4 с при открытом окне, дневник — раз в 20 с.
pub fn per_minute(action: &str) -> u32 {
    match action {
        "socialInvite" => 10,
        "say" | "socialAnswer" => 20,
        "kubik" => 6,
        "beat" => 4,
        // Голосовой: push-to-talk — два вызова на нажатие (вниз/вверх).
        "call" => 300,
        "diary" | "diaryRead" => 20,
        // «Открыть мир друзьям» из игры: каждый вызов может ждать до 20 с, частить незачем.
        "openToFriends" => 6,
        // «Вдвоём»: блоки мод копит и шлёт пачкой раз в 30 с, босс и танец — редкие события
        "duo" => 20,
        _ => 120,
    }
}

/// Скользящее окно в минуту на каждое действие, общее для всех соединений моста.
#[derive(Default)]
pub struct Rate(std::sync::Mutex<std::collections::HashMap<String, std::collections::VecDeque<u64>>>);

impl Rate {
    /// Засчитать вызов в `now_ms`; `false` — лимит действия за последнюю минуту исчерпан (вызов не засчитан).
    pub fn allow(&self, action: &str, now_ms: u64) -> bool {
        let mut map = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let hits = map.entry(action.to_string()).or_default();
        while hits.front().is_some_and(|t| now_ms.saturating_sub(*t) >= 60_000) {
            hits.pop_front();
        }
        if hits.len() >= per_minute(action) as usize {
            return false;
        }
        hits.push_back(now_ms);
        true
    }
}

pub const TOO_OFTEN: &str = "Слишком часто. Подожди минуту.";

/// Все действия, которые знает мост (остальное — 404).
pub const ACTIONS: &[&str] = &[
    "status", "social", "socialInvite", "socialAnswer", "chat", "say", "call", "beat", "kubik", "diary", "diaryRead", "openWorld", "openToFriends", "replay", "duo",
];

const SIGN_IN: &str = "Войди в аккаунт VORDA в лаунчере.";
const SIGN_IN_SOCIAL: &str = "Войди в аккаунт VORDA в лаунчере — друзья и сообщения появятся здесь.";
const SIGN_IN_AI: &str = "Войди в аккаунт VORDA в лаунчере, и VORDA AI заработает.";
pub const CALLS_OFF: &str = "Звонки из игры пока не работают в новом лаунчере VORDA.";
pub const ACCEPT_OFF: &str = "Принять из игры пока нельзя: выйди из игры и нажми «Присоединиться» у друга в лаунчере («Друзья»).";
pub const WORLD_OFF: &str = "Открой лаунчер → «Миры» и нажми «Играть» у этого мира: у него своя сборка.";
pub const REPLAY_OFF: &str = "Новый лаунчер пока не принимает перемотки.";

/// Отказ: код HTTP и текст для игрока.
#[derive(Debug, PartialEq, Eq)]
pub struct Failure {
    pub status: u16,
    pub error: String,
}

fn fail(status: u16, error: impl Into<String>) -> Failure {
    Failure { status, error: error.into() }
}

/// Где игрок сейчас: сервер, открытый в сеть мир (порт LAN) и адрес VORDA Link, когда мир открыт друзьям.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Place {
    pub server: Option<String>,
    pub lan: Option<u16>,
    pub link: Option<String>,
}

/// Что мосту нужно от ядра. Настоящая реализация — [`Live`]; в тестах — подделка.
pub trait Backend: Send + Sync {
    /// Ник вошедшего пользователя VORDA (`None` — не вошёл).
    fn me(&self) -> Option<String>;
    /// Запрос к сайту от имени игрока через белый список ядра: `(код, данные)`; `Err` — сайт недоступен.
    fn site(&self, method: &str, route: &str, body: Option<Value>) -> Result<(u16, Value), String>;
    fn place(&self) -> Place;
    /// Отпечаток идущей сборки для приглашения (как у пати).
    fn identity(&self) -> Option<Value>;
    /// Идущая сборка: slug и её `vorda-instance.json`.
    fn pack(&self) -> Option<(String, Value)>;
    /// Рецепт идущей сборки (lib.rs → invite_recipe): своя сборка без каталога собирается у друга по нему.
    fn recipe(&self) -> Option<Value> {
        None
    }
    /// «Открыть мир друзьям» (VORDA Link) для идущей сборки — то же, что кнопка лаунчера: ответ ядра
    /// (`{"ok":true,"address":…}` или `{"error":…}`); `Err` — ядро не ответило.
    fn open_to_friends(&self) -> Result<Value, String>;
}

// ---------- действия ----------

/// Действие моста → ответ (JSON-объект) или отказ.
pub fn dispatch(b: &dyn Backend, action: &str, body: &Value) -> Result<Value, Failure> {
    // «Проверка VORDA»: мод говорит с лаунчером (только имя действия, только пока идёт проверка).
    crate::selftest::saw_bridge(action);
    match action {
        "status" => Ok(json!({"signedIn": b.me().is_some(), "version": env!("CARGO_PKG_VERSION")})),
        "social" => social(b),
        "chat" => {
            signed(b, SIGN_IN)?;
            let with = field(body, "with", 150).ok_or_else(|| fail(400, "Не выбран друг."))?;
            need(b.site("GET", &format!("messages?with={}", encode(&with)), None))
        }
        "say" => {
            signed(b, SIGN_IN)?;
            let to = field(body, "to", 150).ok_or_else(|| fail(400, "Не выбран друг."))?;
            let text = field(body, "text", 500).ok_or_else(|| fail(400, "Напиши сообщение."))?;
            need(b.site("POST", "messages", Some(json!({"to": to, "text": text}))))
        }
        "socialInvite" => invite(b, body),
        "socialAnswer" => answer(b, body),
        // Голосовой (voice.rs, docs/features/voice.md): команда из игры уходит интерфейсу лаунчера, там живёт WebRTC.
        // В сборке без голоса (VORDA_VOICE) — прежний понятный отказ.
        "call" if !crate::voice::ENABLED => Err(fail(501, CALLS_OFF)),
        "call" => {
            signed(b, SIGN_IN)?;
            crate::voice::from_game(body).map_err(|(status, error)| fail(status, error))
        }
        "beat" => beat(b, body),
        "kubik" => kubik(b, body),
        "diary" => {
            signed(b, SIGN_IN)?;
            let server = field(body, "server", 100).ok_or_else(|| fail(400, "Не указан сервер."))?;
            let events: Vec<Value> = body["events"].as_array().into_iter().flatten().filter(|e| e.is_object()).take(20).cloned().collect();
            need(b.site("POST", &format!("diary/{}", encode(&server)), Some(json!({"events": events}))))
        }
        "diaryRead" => {
            signed(b, SIGN_IN)?;
            let server = field(body, "server", 100).ok_or_else(|| fail(400, "Не указан сервер."))?;
            let since = body["since"]
                .as_str()
                .filter(|s| (10..=30).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit() || b":TZ.-".contains(&c)))
                .map(|s| format!("?since={}", encode(s)))
                .unwrap_or_default();
            need(b.site("GET", &format!("diary/{}{since}", encode(&server)), None))
        }
        "openWorld" => Err(fail(501, WORLD_OFF)),
        // Кнопка «Открыть» в оверлее Nexus: мир открывается и уходит друзьям сам, без экрана «Открыть для сети».
        // Это явное действие игрока (аудит Link п. 2а) — как нажатие в лаунчере.
        "openToFriends" => {
            signed(b, SIGN_IN)?;
            let reply = b.open_to_friends().map_err(|e| fail(502, e))?;
            if let Some(error) = reply["error"].as_str() {
                return Err(fail(409, error));
            }
            Ok(json!({"ok": true, "address": reply["address"], "pending": reply["pending"]}))
        }
        "replay" => Err(fail(501, REPLAY_OFF)),
        // «Вдвоём» (site/lib/duo.mjs, сессия quests-v2): сигналы мода — блоки, босс, парный танец. Засчитывает сайт: только
        // пока пара вместе в одном мире, а босса и танец — если их прислали ОБА. Здесь — только форма и частота.
        "duo" => {
            signed(b, SIGN_IN)?;
            let kind = field(body, "kind", 10).filter(|k| matches!(k.as_str(), "blocks" | "boss" | "dance")).ok_or_else(|| fail(400, "Неизвестное событие."))?;
            let mut out = json!({"kind": kind});
            if kind == "blocks" {
                let n = body["value"].as_u64().filter(|n| (1..=200).contains(n)).ok_or_else(|| fail(400, "Некорректное число блоков."))?;
                out["value"] = json!(n);
            } else {
                let tag = field(body, "tag", 40).filter(|t| t.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')).ok_or_else(|| fail(400, "Нет метки события."))?;
                out["tag"] = json!(tag);
            }
            need(b.site("POST", "duo/signal", Some(out)))
        }
        _ => Err(fail(404, "Нет такого действия.")),
    }
}

fn signed(b: &dyn Backend, message: &str) -> Result<String, Failure> {
    b.me().ok_or_else(|| fail(401, message))
}

/// Строковое поле из запроса мода: без управляющих символов, обрезано, не пустое.
fn field(body: &Value, key: &str, max: usize) -> Option<String> {
    body[key].as_str().map(|s| util::clean_text(s, max)).filter(|s| !s.is_empty())
}

/// Ответ сайта → данные или понятный отказ (401 — «войди», 5xx и сеть — 502).
fn need(reply: Result<(u16, Value), String>) -> Result<Value, Failure> {
    let (status, data) = reply.map_err(|e| fail(502, e))?;
    match status {
        200..=299 => Ok(if data.is_object() { data } else { json!({"ok": true}) }),
        401 => Err(fail(401, SIGN_IN)),
        _ => {
            let text = data["error"].as_str().map(|e| util::clean_text(e, 300)).filter(|e| !e.is_empty()).unwrap_or_else(|| "Сайт VORDA не ответил.".into());
            Err(fail(if (400..500).contains(&status) { status } else { 502 }, text))
        }
    }
}

/// Процентное кодирование для сегмента пути и значения запроса (только латиница, цифры, `-._` как есть).
fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-._".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn text_of<'a>(v: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter().find_map(|k| v[*k].as_str())
}

/// Окно «Друзья» в игре: кто в сети, непрочитанные, приглашения, где игрок, звонок.
fn social(b: &dyn Backend) -> Result<Value, Failure> {
    let me = signed(b, SIGN_IN_SOCIAL)?;
    let (friends, invites, unread) = std::thread::scope(|s| {
        let invites = s.spawn(|| b.site("GET", "invites", None));
        let unread = s.spawn(|| b.site("GET", "messages/unread", None));
        let friends = b.site("GET", "friends", None);
        let lost = || Err(String::new());
        (friends, invites.join().unwrap_or_else(|_| lost()), unread.join().unwrap_or_else(|_| lost()))
    });
    let friends = need(friends)?;
    // Приглашения и непрочитанные — не главное: без них список друзей всё равно показываем.
    let invites = need(invites).unwrap_or_default();
    let unread = need(unread).unwrap_or_default();
    Ok(social_view(&me, &b.place(), &friends, &invites, &unread, util::time_ms()))
}

/// Друг «в сети», если лаунчер обращался к сайту за последние 2,5 минуты (как в старом лаунчере).
const ONLINE_MS: u64 = 150_000;

pub fn social_view(me: &str, place: &Place, friends: &Value, invites: &Value, unread: &Value, now: u64) -> Value {
    let unread_of = |id: &str| -> u64 {
        unread["items"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|x| text_of(x, &["userId", "user_id"]) == Some(id))
            .and_then(|x| x["count"].as_u64())
            .unwrap_or(0)
    };
    let mut list: Vec<(u64, bool, String, Value)> = friends["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| f["status"] == "accepted")
        .filter_map(|f| {
            let id = f["id"].as_str().filter(|id| !id.is_empty() && id.len() <= 150)?;
            let nickname = util::clean_text(f["nickname"].as_str().unwrap_or("Игрок"), 40);
            let seen = text_of(f, &["lastSeen", "last_seen"]).and_then(util::ms_from_iso);
            let online = seen.is_some_and(|t| now.saturating_sub(t) < ONLINE_MS);
            let playing = online && f["activity"] == "playing";
            let count = unread_of(id);
            let view = json!({"id": id, "nickname": nickname, "avatar": f["avatar"].as_str().unwrap_or("traveler"), "online": online, "playing": playing, "unread": count});
            Some((count, online, nickname.to_lowercase(), view))
        })
        .take(200)
        .collect();
    list.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
    let fresh_after = now.saturating_sub(15 * 60_000);
    let invites: Vec<Value> = invites["incoming"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|i| i["status"] == "pending")
        .filter(|i| text_of(i, &["createdAt", "created_at"]).and_then(util::ms_from_iso).is_some_and(|t| t >= fresh_after))
        .filter_map(|i| {
            let id = i["id"].as_str().filter(|id| !id.is_empty() && id.len() <= 80)?;
            Some(json!({
                "id": id,
                "from": util::clean_text(text_of(i, &["fromName", "from_name"]).unwrap_or("Друг"), 40),
                "where": invite_place(i),
                "message": util::clean_text(i["message"].as_str().unwrap_or_default(), 200),
                "cover": text_of(i, &["packCover", "pack_cover"]),
            }))
        })
        .collect();
    json!({
        "me": me,
        "where": {"server": place.server, "lan": place.lan, "link": place.link, "world": Value::Null},
        "friends": list.into_iter().map(|f| f.3).collect::<Vec<_>>(),
        "invites": invites,
        "call": crate::voice::for_game(util::time_ms()),
    })
}

/// Куда зовёт приглашение — для карточки в игре.
fn invite_place(i: &Value) -> String {
    let address = i["address"].as_str().unwrap_or_default();
    let from = util::clean_text(text_of(i, &["fromName", "from_name"]).unwrap_or("друга"), 40);
    let link = address.to_ascii_lowercase().strip_prefix("playvorda.ru:").is_some_and(|port| port.len() == 5 && (port.starts_with("256") || port.starts_with("257")) && port.bytes().all(|c| c.is_ascii_digit()));
    if link {
        return format!("мир {from}");
    }
    if let Some(pack) = text_of(i, &["packName", "pack_name"]).map(|p| util::clean_text(p, 120)).filter(|p| !p.is_empty()) {
        return format!("сборка «{pack}»");
    }
    if let Some(world) = text_of(i, &["worldId", "world_id"]).filter(|w| !w.is_empty()) {
        let name = match world {
            "adventure" => "Атака титанов",
            "naruto" => "Naruto Classic",
            "naruto-modern" => "Naruto Modern",
            _ => "Сервер",
        };
        return format!("{name} · VORDA");
    }
    util::clean_text(address.trim_end_matches(":25565"), 120)
}

/// «Позвать в этот мир»: туда, где игрок сейчас — мир, открытый друзьям (VORDA Link), или сервер.
fn invite(b: &dyn Backend, body: &Value) -> Result<Value, Failure> {
    signed(b, SIGN_IN)?;
    let user = field(body, "userId", 150).ok_or_else(|| fail(400, "Не выбран друг."))?;
    let place = b.place();
    let address = match (place.link, place.server, place.lan) {
        (Some(link), _, _) => link,
        (None, Some(server), _) => server,
        (None, None, Some(_)) => return Err(fail(409, "Мир ещё открывается друзьям — попробуй через пару секунд.")),
        _ => return Err(fail(409, "Позвать можно на сервере или из мира, открытого друзьям (Esc → «Открыть для сети»).")),
    };
    let mut request = json!({"userId": user, "address": address});
    if let Some(identity) = b.identity() {
        request["packIdentity"] = identity;
        // 29.11: приглашение из игры тоже несёт рецепт — иначе друг без этой сборки видел «Этой сборки нет в каталоге».
        // Сайт принимает рецепт только вместе с отпечатком сборки.
        if let Some(recipe) = b.recipe() {
            request["recipe"] = recipe;
        }
    }
    need(b.site("POST", "invites", Some(request)))?;
    Ok(json!({"ok": true}))
}

/// Ответ на приглашение: «Не сейчас» — на сайт; «Принять» из игры пока не умеем (нужно закрыть игру и запустить
/// сборку друга — это делает окно лаунчера).
fn answer(b: &dyn Backend, body: &Value) -> Result<Value, Failure> {
    signed(b, SIGN_IN)?;
    let id = field(body, "id", 80).ok_or_else(|| fail(400, "Приглашение не найдено."))?;
    match body["action"].as_str() {
        Some("decline") => {
            need(b.site("PUT", "invites", Some(json!({"id": id, "action": "decline"}))))?;
            Ok(json!({"ok": true}))
        }
        Some("accept") => Err(fail(501, ACCEPT_OFF)),
        _ => Err(fail(400, "Неизвестный ответ на приглашение.")),
    }
}

/// Мастерство сборки: мод раз в минуту сообщает о живой игре, сайт считает её для идущей сборки.
fn beat(b: &dyn Backend, body: &Value) -> Result<Value, Failure> {
    let (Some(_), Some((slug, manifest))) = (b.me(), b.pack()) else { return Ok(json!({"ok": false})) };
    let Some(pack) = playtime_pack(&slug, &manifest) else { return Ok(json!({"ok": false})) };
    let name = manifest["name"].as_str().map(|n| util::clean_text(n, 120)).filter(|n| !n.is_empty()).unwrap_or_else(|| slug.clone());
    need(b.site("POST", "playtime", Some(json!({"pack": pack, "name": name, "active": body["active"] == true}))))
}

/// Id сборки для мастерства (как в старом лаунчере): `mr:<проект>` / `cf:<проект>` для каталога, иначе `inst:<slug>`.
pub fn playtime_pack(slug: &str, manifest: &Value) -> Option<String> {
    let project = match &manifest["projectId"] {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    };
    let id = match (manifest["source"].as_str(), project) {
        (Some("modrinth"), Some(p)) if !p.is_empty() => format!("mr:{p}"),
        (Some("curseforge"), Some(p)) if !p.is_empty() => format!("cf:{p}"),
        _ => format!("inst:{slug}"),
    }
    .to_lowercase();
    ((2..=80).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b":._-".contains(&c))).then_some(id)
}

/// VORDA AI в игре (`/vorda …`): вопрос, контекст игры и короткая история — на сайт в режиме ingame.
fn kubik(b: &dyn Backend, body: &Value) -> Result<Value, Failure> {
    signed(b, SIGN_IN_AI)?;
    let question = field(body, "question", 1000).ok_or_else(|| fail(400, "Задай вопрос."))?;
    let context = body["context"].as_str().map(|c| util::clean_text(c, 60_000)).unwrap_or_default();
    let turns = body["history"].as_array().map(Vec::as_slice).unwrap_or_default();
    let history: Vec<Value> = turns[turns.len().saturating_sub(6)..]
        .iter()
        .filter_map(|t| {
            let role = t["role"].as_str().filter(|r| matches!(*r, "user" | "assistant"))?;
            Some(json!({"role": role, "text": util::clean_text(t["text"].as_str()?, 2000)}))
        })
        .collect();
    // Гид VORDA (мод 1.6.2+): свободный вопрос о сборке приходит с фактами, которые мод собрал из её данных (рецепты,
    // генерация, квесты). Сайт отвечает только по ним и считает отдельный лимит гида (10 в день).
    let facts = body["facts"].as_str().map(|f| util::clean_text(f, 8000)).filter(|f| !f.is_empty());
    let request = match &facts {
        Some(facts) => json!({"mode": "guide", "question": question, "facts": facts}),
        None => json!({"mode": "ingame", "question": question, "context": context, "history": history}),
    };
    let data = need(b.site("POST", "assistant", Some(request)))?;
    let mut reply = json!({"text": data["text"].as_str().unwrap_or_default()});
    if facts.is_some() {
        if let Some(left) = data["quota"]["remaining"].as_u64() {
            reply["left"] = json!(left);
            reply["daily"] = json!(data["quota"]["daily"].as_u64().unwrap_or(10));
        }
    }
    Ok(reply)
}

// ---------- HTTP на 127.0.0.1 ----------

/// Заголовки запроса: метод, путь, поля (имена — строчными).
#[derive(Debug, Default)]
pub struct Head {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
}

impl Head {
    fn get(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
}

/// Разбор заголовков (до пустой строки). `None` — не HTTP/1.x.
pub fn parse_head(raw: &[u8]) -> Option<Head> {
    let text = std::str::from_utf8(raw).ok()?;
    let mut lines = text.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let (method, path, version) = (first.next()?, first.next()?, first.next()?);
    if first.next().is_some() || !version.starts_with("HTTP/1.") || method.is_empty() || !path.starts_with('/') {
        return None;
    }
    let mut headers = Vec::new();
    for line in lines.filter(|l| !l.is_empty()) {
        let (name, value) = line.split_once(':')?;
        if name.is_empty() || name.contains(' ') {
            return None;
        }
        headers.push((name.to_ascii_lowercase(), value.trim().to_string()));
    }
    Some(Head { method: method.into(), path: path.into(), headers })
}

/// Сравнение ключа за постоянное время (по длине ключа).
fn same_secret(given: &str, expected: &str) -> bool {
    let (a, b) = (given.as_bytes(), expected.as_bytes());
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Кто спрашивает и что: только игра на этом ПК с ключом из bridge.json. Ответ — имя действия.
pub fn check(head: &Head, peer: &SocketAddr, port: u16, secret: &str) -> Result<String, Failure> {
    const NOT_GAME: &str = "Запрос не из игры.";
    if !peer.ip().is_loopback() {
        return Err(fail(403, NOT_GAME));
    }
    // Точный Host — защита от DNS rebinding; Origin и Sec-Fetch-* шлют только браузеры.
    let host_ok = head.get("host") == Some(format!("127.0.0.1:{port}").as_str()) && head.headers.iter().filter(|(k, _)| k == "host").count() == 1;
    if !host_ok || head.get("origin").is_some() || head.headers.iter().any(|(k, _)| k.starts_with("sec-fetch-")) {
        return Err(fail(403, NOT_GAME));
    }
    if !same_secret(head.get("x-vorda-bridge").unwrap_or_default(), secret) {
        return Err(fail(403, "Неверный ключ моста."));
    }
    if head.method != "POST" {
        return Err(fail(405, "Нет такого действия."));
    }
    let action = head.path.strip_prefix('/').unwrap_or_default();
    if !ACTIONS.contains(&action) {
        return Err(fail(404, "Нет такого действия."));
    }
    Ok(action.to_string())
}

fn reason(status: u16) -> &'static str {
    match status {
        100 => "Continue",
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        411 => "Length Required",
        413 => "Payload Too Large",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        501 => "Not Implemented",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "Error",
    }
}

fn respond(stream: &mut impl Write, status: u16, body: &Value) {
    let text = body.to_string();
    let head = format!(
        "HTTP/1.1 {status} {}\r\nContent-Type: application/json; charset=utf-8\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        reason(status),
        text.len()
    );
    let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(text.as_bytes())).and_then(|()| stream.flush());
}

/// Дочитать и выбросить `left` байт тела (иначе Windows сбрасывает соединение, и мод не увидит ответ).
fn drain(stream: &mut impl Read, mut left: usize) -> bool {
    let mut buf = [0u8; 64 * 1024];
    while left > 0 {
        match stream.read(&mut buf[..left.min(64 * 1024)]) {
            Ok(0) | Err(_) => return false,
            Ok(n) => left -= n,
        }
    }
    true
}

/// Один запрос: заголовки → проверки → тело → действие. Ответ всегда JSON.
fn serve<S: Read + Write>(stream: &mut S, peer: &SocketAddr, port: u16, secret: &str, backend: &dyn Backend, rate: &Rate) -> (u16, Value) {
    let error = |f: Failure| (f.status, json!({"error": f.error}));
    // Заголовки — до пустой строки, не больше MAX_HEAD.
    let mut raw = Vec::with_capacity(1024);
    let mut buf = [0u8; 2048];
    let split = loop {
        let found = raw.windows(4).position(|w| w == b"\r\n\r\n");
        if found.unwrap_or(raw.len()) > MAX_HEAD {
            return error(fail(431, "Слишком большой запрос."));
        }
        if let Some(at) = found {
            break at;
        }
        if raw.len() > MAX_HEAD + 4 {
            return error(fail(431, "Слишком большой запрос."));
        }
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => return error(fail(400, "Запрос оборвался.")),
            Ok(n) => raw.extend_from_slice(&buf[..n]),
        }
    };
    let Some(head) = parse_head(&raw[..split]) else { return error(fail(400, "Некорректный запрос.")) };
    let mut body = raw[split + 4..].to_vec();
    let action = match check(&head, peer, port, secret) {
        Ok(a) => a,
        Err(f) => return error(f),
    };
    if head.get("transfer-encoding").is_some() {
        return error(fail(411, "Нужна длина запроса."));
    }
    let length = match head.get("content-length").map(str::parse::<usize>) {
        None => 0,
        Some(Ok(n)) => n,
        Some(Err(_)) => return error(fail(400, "Некорректный запрос.")),
    };
    if head.get("expect").is_some_and(|e| e.eq_ignore_ascii_case("100-continue")) {
        let _ = stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
    }
    // Перемотка (до ~24 МБ) новому лаунчеру не нужна: дочитываем и отвечаем отказом, не держа её в памяти.
    let limit = if action == "replay" { MAX_DRAIN } else { MAX_BODY };
    if length > limit || action == "replay" {
        if length <= MAX_DRAIN && body.len() <= length {
            drain(stream, length - body.len());
        }
        return if length > limit { error(fail(413, "Слишком большой запрос.")) } else { error(fail(501, REPLAY_OFF)) };
    }
    if body.len() > length {
        return error(fail(400, "Некорректный запрос."));
    }
    while body.len() < length {
        let want = (length - body.len()).min(buf.len());
        match stream.read(&mut buf[..want]) {
            Ok(0) | Err(_) => return error(fail(400, "Запрос оборвался.")),
            Ok(n) => body.extend_from_slice(&buf[..n]),
        }
    }
    let value: Value = if body.iter().all(u8::is_ascii_whitespace) {
        json!({})
    } else {
        match serde_json::from_slice(&body) {
            Ok(v) => v,
            Err(_) => return error(fail(400, "Некорректный JSON.")),
        }
    };
    if !value.is_object() {
        return error(fail(400, "Некорректные данные."));
    }
    if !rate.allow(&action, util::time_ms()) {
        return error(fail(429, TOO_OFTEN));
    }
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| dispatch(backend, &action, &value))) {
        Ok(Ok(reply)) => (200, reply),
        Ok(Err(f)) => error(f),
        Err(_) => error(fail(500, "Ошибка лаунчера.")),
    }
}

/// Случайный ключ моста: 32 байта из системного генератора → 64 hex.
fn random_secret() -> Res<String> {
    let mut bytes = [0u8; 32];
    fill_random(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(windows)]
pub(crate) fn fill_random(buf: &mut [u8]) -> Res<()> {
    use windows_sys::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
    // SAFETY: буфер живой и изменяемый, длина — его размер; без дескриптора алгоритма — системный генератор.
    let status = unsafe { BCryptGenRandom(std::ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    if status >= 0 {
        Ok(())
    } else {
        Err("Не удалось создать ключ моста.".into())
    }
}

#[cfg(unix)]
pub(crate) fn fill_random(buf: &mut [u8]) -> Res<()> {
    getrandom::fill(buf).map_err(|_| "Не удалось создать ключ моста.".to_string())
}

/// Уменьшает счётчик соединений, даже если обработчик упал.
struct Slot(Arc<AtomicUsize>);

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Запущенный мост: живёт, пока идёт игра. Drop — остановить и убрать bridge.json (если он ещё наш).
pub struct Bridge {
    stop: Arc<AtomicBool>,
    file: PathBuf,
    secret: String,
    port: u16,
}

impl Bridge {
    /// Слушать 127.0.0.1 на свободном порту и записать `<root>/bridge.json`.
    pub fn start(root: &Path, backend: Arc<dyn Backend>) -> Res<Bridge> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|_| "Не удалось открыть порт моста для игры.")?;
        let port = listener.local_addr().map_err(|_| "Не удалось открыть порт моста для игры.")?.port();
        listener.set_nonblocking(true).map_err(|_| "Не удалось открыть порт моста для игры.")?;
        let secret = random_secret()?;
        let file = root.join(FILE);
        let info = json!({"version": 1, "port": port, "secret": secret, "pid": std::process::id()});
        util::atomic_write(&file, info.to_string().as_bytes())?;
        let stop = Arc::new(AtomicBool::new(false));
        let (flag, key) = (stop.clone(), secret.clone());
        let spawned = std::thread::Builder::new().name("vorda-game-bridge".into()).spawn(move || accept_loop(listener, port, key, backend, flag));
        if spawned.is_err() {
            let _ = std::fs::remove_file(&file);
            return Err("Не удалось запустить мост для игры.".into());
        }
        Ok(Bridge { stop, file, secret, port })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    /// Остановить (повторно — ничего не делает). Файл удаляется, только если в нём наш ключ.
    pub fn stop(&self) {
        if self.stop.swap(true, Ordering::SeqCst) {
            return;
        }
        let ours = util::read_limited(&self.file, 4096)
            .ok()
            .flatten()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .is_some_and(|v| v["secret"] == self.secret.as_str());
        if ours {
            let _ = std::fs::remove_file(&self.file);
        }
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.stop();
    }
}

fn accept_loop(listener: TcpListener, port: u16, secret: String, backend: Arc<dyn Backend>, stop: Arc<AtomicBool>) {
    let active = Arc::new(AtomicUsize::new(0));
    let rate = Arc::new(Rate::default());
    let secret: Arc<str> = secret.into();
    while !stop.load(Ordering::SeqCst) {
        let (mut stream, peer) = match listener.accept() {
            Ok(pair) => pair,
            Err(_) => {
                // Неблокирующий accept: проверяем флаг остановки 10 раз в секунду.
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
        };
        if !peer.ip().is_loopback() {
            continue;
        }
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
        let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
        if active.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
            active.fetch_sub(1, Ordering::SeqCst);
            respond(&mut stream, 503, &json!({"error": "Лаунчер занят. Попробуй через секунду."}));
            continue;
        }
        let guard = Slot(active.clone());
        let (backend, secret, rate) = (backend.clone(), secret.clone(), rate.clone());
        let _ = std::thread::Builder::new().name("vorda-game-bridge-request".into()).spawn(move || {
            let _guard = guard;
            handle(&mut stream, &peer, port, &secret, backend.as_ref(), &rate);
        });
    }
}

fn handle(stream: &mut TcpStream, peer: &SocketAddr, port: u16, secret: &str, backend: &dyn Backend, rate: &Rate) {
    let (status, reply) = serve(stream, peer, port, secret, backend, rate);
    respond(stream, status, &reply);
    let _ = stream.shutdown(std::net::Shutdown::Write);
    // Недочитанный хвост запроса (отказ до тела) — дочитать коротко: иначе Windows шлёт RST и ответ теряется.
    let _ = stream.set_read_timeout(Some(Duration::from_millis(300)));
    let mut buf = [0u8; 16 * 1024];
    let mut left: usize = 1024 * 1024;
    while left > 0 {
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => left = left.saturating_sub(n),
        }
    }
}

// ---------- настоящая реализация ----------

/// Мост идущей игры: аккаунт VORDA, состояние игры и VORDA Link, папка сборки.
pub struct Live {
    pub accounts: crate::account::Accounts,
    pub game: crate::game::Game,
    pub root: PathBuf,
    pub slug: String,
    pub dir: PathBuf,
}

impl Backend for Live {
    fn me(&self) -> Option<String> {
        self.accounts.cached_user().map(|u| u.nickname)
    }

    fn site(&self, method: &str, route: &str, body: Option<Value>) -> Result<(u16, Value), String> {
        // Поток запроса моста — обычный поток, не из async: ждём ответ сайта здесь.
        let reply = tauri::async_runtime::block_on(self.accounts.api(method, route, body))?;
        Ok((reply.status, reply.data))
    }

    fn place(&self) -> Place {
        let state = self.game.state();
        let running = &state["running"];
        if running["slug"] != self.slug.as_str() {
            return Place::default();
        }
        let link = self.game.link_state();
        Place {
            server: running["server"].as_str().filter(|s| !s.is_empty()).map(str::to_owned),
            lan: running["lan"].as_u64().and_then(|p| u16::try_from(p).ok()),
            link: link["state"]["address"].as_str().filter(|a| !a.is_empty() && link["state"]["state"] == "open").map(str::to_owned),
        }
    }

    fn identity(&self) -> Option<Value> {
        crate::link::identity::read(&self.root, &self.slug, &util::Cancel::new()).ok().flatten()
    }

    fn pack(&self) -> Option<(String, Value)> {
        crate::library::read_manifest(&self.dir).ok().map(|m| (self.slug.clone(), Value::Object(m)))
    }

    fn recipe(&self) -> Option<Value> {
        // Поиск модов в Modrinth может занять время: в игре ждём не дольше 12 с, потом зовём без рецепта.
        let dir = self.dir.clone();
        tauri::async_runtime::block_on(async move {
            tokio::time::timeout(Duration::from_secs(12), crate::invite_recipe(dir)).await.ok().and_then(Result::ok).flatten()
        })
    }

    fn open_to_friends(&self) -> Result<Value, String> {
        // Только для той сборки, у которой открыт этот мост (как place()).
        if self.game.state()["running"]["slug"] != self.slug.as_str() {
            return Ok(json!({"error": "Сначала зайди в свой мир в этой сборке."}));
        }
        self.game.link_open(true).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Подделка ядра: записывает запросы к сайту и отвечает по маршруту.
    #[derive(Default)]
    struct Fake {
        me: Option<String>,
        place: Place,
        identity: Option<Value>,
        recipe: Option<Value>,
        pack: Option<(String, Value)>,
        world: Option<Value>,
        replies: Vec<(&'static str, u16, Value)>,
        calls: Mutex<Vec<(String, String, Option<Value>)>>,
    }

    impl Fake {
        fn signed() -> Self {
            Fake { me: Some("Steve".into()), ..Fake::default() }
        }
        fn calls(&self) -> Vec<(String, String, Option<Value>)> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl Backend for Fake {
        fn me(&self) -> Option<String> {
            self.me.clone()
        }
        fn site(&self, method: &str, route: &str, body: Option<Value>) -> Result<(u16, Value), String> {
            self.calls.lock().unwrap().push((method.into(), route.into(), body));
            let path = route.split('?').next().unwrap_or_default();
            Ok(self.replies.iter().find(|(r, _, _)| *r == path).map(|(_, s, d)| (*s, d.clone())).unwrap_or((200, json!({"ok": true}))))
        }
        fn place(&self) -> Place {
            self.place.clone()
        }
        fn identity(&self) -> Option<Value> {
            self.identity.clone()
        }

        fn recipe(&self) -> Option<Value> {
            self.recipe.clone()
        }
        fn pack(&self) -> Option<(String, Value)> {
            self.pack.clone()
        }
        fn open_to_friends(&self) -> Result<Value, String> {
            self.world.clone().ok_or_else(|| "ядро не ответило".to_string())
        }
    }

    const SECRET: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn local() -> SocketAddr {
        "127.0.0.1:50000".parse().unwrap()
    }

    fn head(port: u16, secret: &str) -> Head {
        Head {
            method: "POST".into(),
            path: "/social".into(),
            headers: vec![("host".into(), format!("127.0.0.1:{port}")), ("x-vorda-bridge".into(), secret.into()), ("content-type".into(), "application/json".into())],
        }
    }

    #[test]
    fn only_the_game_with_the_key_gets_through() {
        assert_eq!(check(&head(4000, SECRET), &local(), 4000, SECRET), Ok("social".into()));
        // Чужой ПК в сети, неверный или пустой ключ, ключ другой длины.
        assert_eq!(check(&head(4000, SECRET), &"192.168.1.5:5000".parse().unwrap(), 4000, SECRET).unwrap_err().status, 403);
        assert_eq!(check(&head(4000, &SECRET.replace('0', "1")), &local(), 4000, SECRET).unwrap_err().error, "Неверный ключ моста.");
        assert_eq!(check(&head(4000, ""), &local(), 4000, SECRET).unwrap_err().status, 403);
        assert_eq!(check(&head(4000, &SECRET[..63]), &local(), 4000, SECRET).unwrap_err().status, 403);
        // DNS rebinding (чужой Host), страница браузера (Origin, Sec-Fetch-*), два Host.
        let mut h = head(4000, SECRET);
        h.headers[0].1 = "evil.example:4000".into();
        assert_eq!(check(&h, &local(), 4000, SECRET).unwrap_err().error, "Запрос не из игры.");
        let mut h = head(4000, SECRET);
        h.headers[0].1 = "localhost:4000".into();
        assert!(check(&h, &local(), 4000, SECRET).is_err());
        let mut h = head(4000, SECRET);
        h.headers.push(("origin".into(), "https://evil.example".into()));
        assert!(check(&h, &local(), 4000, SECRET).is_err());
        let mut h = head(4000, SECRET);
        h.headers.push(("sec-fetch-site".into(), "cross-site".into()));
        assert!(check(&h, &local(), 4000, SECRET).is_err());
        let mut h = head(4000, SECRET);
        h.headers.push(("host".into(), "127.0.0.1:4000".into()));
        assert!(check(&h, &local(), 4000, SECRET).is_err());
        // Только POST и только известные действия.
        let mut h = head(4000, SECRET);
        h.method = "GET".into();
        assert_eq!(check(&h, &local(), 4000, SECRET).unwrap_err().status, 405);
        for path in ["/nope", "/", "/social/x", "/../social", "/socialReport"] {
            let mut h = head(4000, SECRET);
            h.path = path.into();
            assert_eq!(check(&h, &local(), 4000, SECRET).unwrap_err().status, 404, "{path}");
        }
    }

    #[test]
    fn heads_are_parsed_strictly() {
        let h = parse_head(b"POST /say HTTP/1.1\r\nHost: 127.0.0.1:1\r\nX-Vorda-Bridge: k\r\nContent-Length: 2").unwrap();
        assert_eq!((h.method.as_str(), h.path.as_str()), ("POST", "/say"));
        assert_eq!(h.get("x-vorda-bridge"), Some("k"));
        assert_eq!(h.get("content-length"), Some("2"));
        assert!(parse_head(b"POST /say HTTP/2\r\n").is_none());
        assert!(parse_head(b"POST say HTTP/1.1\r\n").is_none());
        assert!(parse_head(b"POST /say HTTP/1.1\r\nBroken header").is_none());
        assert!(parse_head(b"POST /say HTTP/1.1 extra\r\n").is_none());
        assert!(parse_head(&[0xff, 0xfe]).is_none());
    }

    #[test]
    fn actions_go_to_the_right_site_routes() {
        let fake = Fake::signed();
        dispatch(&fake, "chat", &json!({"with": "u 1/2"})).unwrap();
        dispatch(&fake, "say", &json!({"to": "u1", "text": "привет\u{0007}"})).unwrap();
        dispatch(&fake, "socialAnswer", &json!({"id": "i1", "action": "decline"})).unwrap();
        dispatch(&fake, "diary", &json!({"server": "mc.example.com:25565", "events": [{"kind": "death"}, 5]})).unwrap();
        dispatch(&fake, "diaryRead", &json!({"server": "mc.example.com", "since": "2026-11-24T10:00:00Z"})).unwrap();
        dispatch(&fake, "diaryRead", &json!({"server": "mc.example.com", "since": "x&admin=1"})).unwrap();
        let calls = fake.calls();
        assert_eq!((calls[0].0.as_str(), calls[0].1.as_str()), ("GET", "messages?with=u%201%2F2"));
        assert_eq!(calls[1].2, Some(json!({"to": "u1", "text": "привет"})));
        assert_eq!((calls[2].0.as_str(), calls[2].1.as_str()), ("PUT", "invites"));
        assert_eq!(calls[2].2, Some(json!({"id": "i1", "action": "decline"})));
        assert_eq!(calls[3].1, "diary/mc.example.com%3A25565");
        assert_eq!(calls[3].2, Some(json!({"events": [{"kind": "death"}]})));
        assert_eq!(calls[4].1, "diary/mc.example.com?since=2026-11-24T10%3A00%3A00Z");
        assert_eq!(calls[5].1, "diary/mc.example.com", "плохой since не уходит на сайт");
        // Маршруты моста проходят белый список ядра.
        for (m, r, _) in &calls {
            assert!(crate::account::route_allowed(m, r), "{m} {r}");
        }
    }

    #[test]
    fn not_signed_in_and_missing_fields_are_refused() {
        let fake = Fake::default();
        for action in ["social", "chat", "say", "socialInvite", "socialAnswer", "kubik", "diary", "diaryRead"] {
            assert_eq!(dispatch(&fake, action, &json!({})).unwrap_err().status, 401, "{action}");
        }
        assert_eq!(dispatch(&fake, "beat", &json!({"active": true})).unwrap(), json!({"ok": false}));
        assert_eq!(dispatch(&fake, "status", &json!({})).unwrap()["signedIn"], false);
        let fake = Fake::signed();
        assert_eq!(dispatch(&fake, "say", &json!({"to": "u1", "text": "   "})).unwrap_err().status, 400);
        assert_eq!(dispatch(&fake, "chat", &json!({"with": 5})).unwrap_err().status, 400);
        assert_eq!(dispatch(&fake, "socialAnswer", &json!({"id": "i1", "action": "maybe"})).unwrap_err().status, 400);
        assert_eq!(dispatch(&fake, "kubik", &json!({"question": ""})).unwrap_err().status, 400);
        assert_eq!(dispatch(&fake, "nope", &json!({})).unwrap_err().status, 404);
        assert!(fake.calls().is_empty(), "без нужных полей сайт не трогаем");
    }

    #[test]
    fn open_to_friends_uses_the_launchers_link_and_passes_its_answer() {
        let mut fake = Fake::signed();
        fake.world = Some(json!({"ok": true, "address": "steve.link.playvorda.ru"}));
        assert_eq!(dispatch(&fake, "openToFriends", &json!({})).unwrap()["address"], "steve.link.playvorda.ru");
        fake.world = Some(json!({"error": "Сначала запусти игру и зайди в свой мир."}));
        assert_eq!(dispatch(&fake, "openToFriends", &json!({})).unwrap_err(), fail(409, "Сначала запусти игру и зайди в свой мир."));
        fake.world = None;
        assert_eq!(dispatch(&fake, "openToFriends", &json!({})).unwrap_err(), fail(502, "ядро не ответило"));
        let guest = Fake { world: Some(json!({"ok": true})), ..Fake::default() };
        assert_eq!(dispatch(&guest, "openToFriends", &json!({})).unwrap_err(), fail(401, SIGN_IN), "без входа VORDA мир не открывается");
        assert!(ACTIONS.contains(&"openToFriends") && per_minute("openToFriends") == 6);
        assert!(fake.calls().is_empty(), "к сайту мост сам не ходит");
    }

    #[test]
    fn duo_signals_are_shaped_before_the_site() {
        let fake = Fake::signed();
        dispatch(&fake, "duo", &json!({"kind": "blocks", "value": 37, "extra": "x"})).unwrap();
        dispatch(&fake, "duo", &json!({"kind": "boss", "tag": "wither"})).unwrap();
        let calls = fake.calls();
        assert_eq!(calls[0], ("POST".into(), "duo/signal".into(), Some(json!({"kind": "blocks", "value": 37}))));
        assert_eq!(calls[1].2, Some(json!({"kind": "boss", "tag": "wither"})));
        for bad in [json!({"kind": "blocks", "value": 0}), json!({"kind": "blocks", "value": 500}), json!({"kind": "gift"}), json!({"kind": "dance", "tag": "../x"}), json!({"kind": "boss"})] {
            assert_eq!(dispatch(&fake, "duo", &bad).unwrap_err().status, 400, "{bad}");
        }
        assert_eq!(dispatch(&Fake::default(), "duo", &json!({"kind": "boss", "tag": "wither"})).unwrap_err(), fail(401, SIGN_IN));
        assert!(ACTIONS.contains(&"duo") && per_minute("duo") == 20);
    }

    #[test]
    fn missing_features_answer_clearly() {
        let fake = Fake::signed();
        if !crate::voice::ENABLED {
            assert_eq!(dispatch(&fake, "call", &json!({"action": "start", "userId": "u1"})).unwrap_err(), fail(501, CALLS_OFF));
        }
        assert_eq!(dispatch(&fake, "socialAnswer", &json!({"id": "i1", "action": "accept", "fromGame": true})).unwrap_err(), fail(501, ACCEPT_OFF));
        assert_eq!(dispatch(&fake, "openWorld", &json!({"world": "naruto"})).unwrap_err(), fail(501, WORLD_OFF));
        assert_eq!(dispatch(&fake, "replay", &json!({"data": "AAAA"})).unwrap_err(), fail(501, REPLAY_OFF));
        assert!(fake.calls().is_empty());
    }

    #[test]
    fn site_errors_become_player_text() {
        let mut fake = Fake::signed();
        fake.replies = vec![
            ("messages", 403, json!({"error": "Писать можно только друзьям."})),
            ("assistant", 500, json!({})),
            ("invites", 401, json!({"error": "x"})),
        ];
        assert_eq!(dispatch(&fake, "say", &json!({"to": "u1", "text": "hi"})).unwrap_err(), fail(403, "Писать можно только друзьям."));
        assert_eq!(dispatch(&fake, "kubik", &json!({"question": "почему лагает?"})).unwrap_err(), fail(502, "Сайт VORDA не ответил."));
        assert_eq!(dispatch(&fake, "socialAnswer", &json!({"id": "i1", "action": "decline"})).unwrap_err().status, 401);
        assert_eq!(need(Err("Сайт VORDA недоступен.".into())).unwrap_err(), fail(502, "Сайт VORDA недоступен."));
    }

    #[test]
    fn invites_go_where_the_player_is() {
        let mut fake = Fake::signed();
        assert_eq!(dispatch(&fake, "socialInvite", &json!({"userId": "u1"})).unwrap_err().status, 409, "одиночная игра — звать некуда");
        fake.place.lan = Some(51000);
        assert!(dispatch(&fake, "socialInvite", &json!({"userId": "u1"})).unwrap_err().error.contains("открывается"));
        fake.place = Place { server: Some("mc.example.com:25565".into()), lan: None, link: None };
        dispatch(&fake, "socialInvite", &json!({"userId": "u1"})).unwrap();
        fake.place = Place { server: None, lan: Some(51000), link: Some("playvorda.ru:25612".into()) };
        fake.identity = Some(json!({"name": "Сборка", "hash": "abc"}));
        assert_eq!(dispatch(&fake, "socialInvite", &json!({"userId": "u2"})).unwrap(), json!({"ok": true}));
        let calls = fake.calls();
        assert_eq!(calls[0].2, Some(json!({"userId": "u1", "address": "mc.example.com:25565"})));
        assert_eq!(calls[1].2, Some(json!({"userId": "u2", "address": "playvorda.ru:25612", "packIdentity": {"name": "Сборка", "hash": "abc"}})));
        assert_eq!(dispatch(&fake, "socialInvite", &json!({})).unwrap_err().status, 400);
        // Своя сборка без каталога: приглашение из игры несёт рецепт — друг соберёт её и зайдёт.
        fake.recipe = Some(json!({"name": "Сборка", "minecraft": "1.20.1", "loader": "forge-47.4.0", "files": []}));
        dispatch(&fake, "socialInvite", &json!({"userId": "u3"})).unwrap();
        assert_eq!(fake.calls().last().unwrap().2.as_ref().unwrap()["recipe"]["minecraft"], "1.20.1");
    }

    #[test]
    fn beat_and_kubik() {
        assert_eq!(playtime_pack("my-pack", &json!({"source": "modrinth", "projectId": "AANobbMI"})).as_deref(), Some("mr:aanobbmi"));
        assert_eq!(playtime_pack("my-pack", &json!({"source": "curseforge", "projectId": 285109})).as_deref(), Some("cf:285109"));
        assert_eq!(playtime_pack("My_Pack", &json!({"source": "vorda-pack"})).as_deref(), Some("inst:my_pack"));
        assert_eq!(playtime_pack("x", &json!({"source": "modrinth", "projectId": "bad id!"})), None);
        let mut fake = Fake::signed();
        assert_eq!(dispatch(&fake, "beat", &json!({"active": true})).unwrap(), json!({"ok": false}), "без сборки не считаем");
        fake.pack = Some(("my-pack".into(), json!({"name": "Моя сборка", "source": "file"})));
        fake.replies = vec![("assistant", 200, json!({"text": "Поставь Sodium.", "usage": 1}))];
        dispatch(&fake, "beat", &json!({"active": true})).unwrap();
        let history: Vec<Value> = (0..9).map(|i| json!({"role": if i % 2 == 0 { "user" } else { "assistant" }, "text": format!("t{i}")})).chain([json!({"role": "system", "text": "x"})]).collect();
        let reply = dispatch(&fake, "kubik", &json!({"question": "почему лагает?", "context": "fps 20", "history": history})).unwrap();
        assert_eq!(reply, json!({"text": "Поставь Sodium."}));
        let calls = fake.calls();
        assert_eq!(calls[0].1, "playtime");
        assert_eq!(calls[0].2, Some(json!({"pack": "inst:my-pack", "name": "Моя сборка", "active": true})));
        let sent = calls[1].2.clone().unwrap();
        assert_eq!(sent["mode"], "ingame");
        let roles: Vec<&str> = sent["history"].as_array().unwrap().iter().map(|t| t["text"].as_str().unwrap()).collect();
        assert_eq!(roles, vec!["t4", "t5", "t6", "t7", "t8"], "последние 6 ходов, без чужих ролей");
    }

    #[test]
    fn kubik_guide_sends_only_facts() {
        let mut fake = Fake::signed();
        fake.replies = vec![("assistant", 200, json!({"text": "Плавь в печи.", "quota": {"remaining": 7, "daily": 10}}))];
        let reply = dispatch(&fake, "kubik", &json!({"question": "как сделать сталь?", "facts": "Сборка: 1.20.1\u{7}\nРецепт: …", "context": "журнал", "history": [{"role": "user", "text": "x"}]})).unwrap();
        assert_eq!(reply, json!({"text": "Плавь в печи.", "left": 7, "daily": 10}));
        let sent = fake.calls()[0].2.clone().unwrap();
        assert_eq!(sent, json!({"mode": "guide", "question": "как сделать сталь?", "facts": "Сборка: 1.20.1\nРецепт: …"}), "без журнала и истории, управляющие символы вычищены");
        // пустые факты — обычный вопрос VORDA AI
        dispatch(&fake, "kubik", &json!({"question": "почему лагает?", "facts": "  "})).unwrap();
        assert_eq!(fake.calls()[1].2.as_ref().unwrap()["mode"], "ingame");
    }

    #[test]
    fn social_view_matches_the_mod() {
        let now = util::ms_from_iso("2026-11-24T12:00:00Z").unwrap();
        let friends = json!({"items": [
            {"id": "a", "nickname": "Alex", "status": "accepted", "lastSeen": "2026-11-24T11:59:30Z", "activity": "playing"},
            {"id": "b", "nickname": "bob", "status": "accepted", "last_seen": "2026-11-24T10:00:00Z"},
            {"id": "c", "nickname": "Cat", "status": "accepted", "lastSeen": "2026-11-24T11:58:00Z"},
            {"id": "d", "nickname": "Dan", "status": "pending", "lastSeen": "2026-11-24T11:59:59Z"}
        ]});
        let unread = json!({"items": [{"userId": "b", "count": 3}]});
        let invites = json!({"incoming": [
            {"id": "i1", "fromName": "Alex", "status": "pending", "createdAt": "2026-11-24T11:59:50Z", "address": "playvorda.ru:25612"},
            {"id": "i2", "fromName": "Cat", "status": "pending", "createdAt": "2026-11-24T11:59:50Z", "packName": "Create", "address": "1.2.3.4:25565"},
            {"id": "i3", "fromName": "Old", "status": "pending", "createdAt": "2026-11-24T11:00:00Z", "address": "1.2.3.4"},
            {"id": "i4", "fromName": "Srv", "status": "pending", "createdAt": "2026-11-24T11:59:00Z", "address": "mc.example.com:25565"}
        ]});
        let place = Place { server: None, lan: Some(51000), link: Some("playvorda.ru:25612".into()) };
        let v = social_view("Steve", &place, &friends, &invites, &unread, now);
        assert_eq!(v["me"], "Steve");
        assert_eq!(v["where"], json!({"server": null, "lan": 51000, "link": "playvorda.ru:25612", "world": null}));
        assert_eq!(v["call"]["status"], "idle");
        let ids: Vec<&str> = v["friends"].as_array().unwrap().iter().map(|f| f["id"].as_str().unwrap()).collect();
        assert_eq!(ids, vec!["b", "a", "c"], "непрочитанные, потом в сети, потом по нику; заявки не показываем");
        assert_eq!(v["friends"][0]["unread"], 3);
        assert_eq!(v["friends"][1]["playing"], true);
        assert_eq!(v["friends"][2]["online"], true);
        assert_eq!(v["friends"][2]["playing"], false);
        assert_eq!(v["friends"][0]["online"], false);
        let places: Vec<&str> = v["invites"].as_array().unwrap().iter().map(|i| i["where"].as_str().unwrap()).collect();
        assert_eq!(places, vec!["мир Alex", "сборка «Create»", "mc.example.com"], "старше 15 минут — не показываем");
        // Пустые ответы сайта — пустые списки, а не ошибка.
        let empty = social_view("Steve", &Place::default(), &json!({}), &Value::Null, &Value::Null, now);
        assert_eq!(empty["friends"], json!([]));
        assert_eq!(empty["invites"], json!([]));
    }

    #[test]
    fn social_needs_friends_but_survives_without_invites() {
        let mut fake = Fake::signed();
        fake.replies = vec![("friends", 200, json!({"items": []})), ("invites", 503, json!({})), ("messages/unread", 500, json!({}))];
        let v = dispatch(&fake, "social", &json!({})).unwrap();
        assert_eq!(v["invites"], json!([]));
        let mut routes: Vec<String> = fake.calls().into_iter().map(|c| c.1).collect();
        routes.sort();
        assert_eq!(routes, vec!["friends", "invites", "messages/unread"]);
        fake.replies = vec![("friends", 502, json!({"error": "Сайт VORDA недоступен."}))];
        assert_eq!(dispatch(&fake, "social", &json!({})).unwrap_err().status, 502);
    }

    #[test]
    fn secrets_are_random_hex() {
        let (a, b) = (random_secret().unwrap(), random_secret().unwrap());
        assert!(util::is_hex(&a, 64) && util::is_hex(&b, 64));
        assert_ne!(a, b);
    }

    // ---------- настоящий HTTP на 127.0.0.1 ----------

    fn send(port: u16, raw: &[u8]) -> (u16, Value) {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        s.write_all(raw).unwrap();
        let mut out = Vec::new();
        let _ = s.read_to_end(&mut out);
        let text = String::from_utf8_lossy(&out).to_string();
        let status = text.split(' ').nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
        let body = text.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or_default();
        (status, serde_json::from_str(body).unwrap_or(Value::Null))
    }

    fn request(port: u16, secret: &str, action: &str, body: &str) -> Vec<u8> {
        format!("POST /{action} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Vorda-Bridge: {secret}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
    }

    #[test]
    fn bridge_serves_the_game_and_cleans_up() {
        let dir = tempfile::tempdir().unwrap();
        let mut fake = Fake::signed();
        fake.replies = vec![("friends", 200, json!({"items": [{"id": "a", "nickname": "Alex", "status": "accepted"}]}))];
        let bridge = Bridge::start(dir.path(), Arc::new(fake)).unwrap();
        // bridge.json — в формате, который проверяет мод.
        let info: Value = serde_json::from_slice(&std::fs::read(dir.path().join(FILE)).unwrap()).unwrap();
        let (port, secret) = (info["port"].as_u64().unwrap() as u16, info["secret"].as_str().unwrap().to_string());
        assert_eq!(port, bridge.port());
        assert!(util::is_hex(&secret, 64));
        assert_eq!(info["version"], 1);

        let (status, body) = send(port, &request(port, &secret, "social", "{}"));
        assert_eq!(status, 200);
        assert_eq!(body["friends"][0]["nickname"], "Alex");
        // Пустое тело — как {}.
        assert_eq!(send(port, &request(port, &secret, "status", "")).0, 200);
        // Чужой ключ, чужой Host, браузер, нет действия, не POST.
        assert_eq!(send(port, &request(port, &"f".repeat(64), "social", "{}")), (403, json!({"error": "Неверный ключ моста."})));
        assert_eq!(send(port, &request(port + 1, &secret, "social", "{}")).0, 403);
        let browser = format!("POST /social HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: https://evil.example\r\nX-Vorda-Bridge: {secret}\r\nContent-Length: 2\r\n\r\n{{}}");
        assert_eq!(send(port, browser.as_bytes()).0, 403);
        assert_eq!(send(port, &request(port, &secret, "nope", "{}")).0, 404);
        let get = format!("GET /social HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Vorda-Bridge: {secret}\r\n\r\n");
        assert_eq!(send(port, get.as_bytes()).0, 405);
        // Плохой JSON, не объект, chunked, огромные заголовки, слишком большое тело.
        assert_eq!(send(port, &request(port, &secret, "say", "{oops")), (400, json!({"error": "Некорректный JSON."})));
        assert_eq!(send(port, &request(port, &secret, "say", "[1]")).0, 400);
        let chunked = format!("POST /say HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Vorda-Bridge: {secret}\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n");
        assert_eq!(send(port, chunked.as_bytes()).0, 411);
        let huge_head = format!("POST /say HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Pad: {}\r\n\r\n", "a".repeat(MAX_HEAD + 10));
        assert_eq!(send(port, huge_head.as_bytes()).0, 431);
        let big = format!("{{\"text\":\"{}\"}}", "a".repeat(MAX_BODY));
        assert_eq!(send(port, &request(port, &secret, "say", &big)), (413, json!({"error": "Слишком большой запрос."})));
        // Перемотка: тело дочитано, ответ — понятный отказ, а не обрыв.
        let replay = format!("{{\"data\":\"{}\"}}", "A".repeat(MAX_BODY * 3));
        assert_eq!(send(port, &request(port, &secret, "replay", &replay)), (501, json!({"error": REPLAY_OFF})));

        // Стучаться в порт после остановки тест не будет: Windows быстро отдаёт его другим тестам (ретранслятор Link).
        let stop = bridge.stop.clone();
        drop(bridge);
        assert!(stop.load(Ordering::SeqCst));
        assert!(!dir.path().join(FILE).exists(), "после игры bridge.json убран");
    }

    #[test]
    fn rate_limits_each_action_per_minute() {
        // Аудит 24.11 (G24-1): мод-спамер не рассылает приглашения и сообщения от имени игрока без конца.
        let rate = Rate::default();
        let t0 = 1_000_000;
        for i in 0..10 {
            assert!(rate.allow("socialInvite", t0 + i), "приглашение {i}");
        }
        assert!(!rate.allow("socialInvite", t0 + 30_000), "11-е приглашение за минуту");
        assert!(rate.allow("say", t0 + 30_000), "у каждого действия свой счётчик");
        assert!(rate.allow("socialInvite", t0 + 60_000), "через минуту — снова можно");
        // Одно сообщение уже ушло выше: ещё 19 — и лимит 20 в минуту исчерпан.
        for i in 0..19 {
            assert!(rate.allow("say", t0 + 30_001 + i));
        }
        assert!(!rate.allow("say", t0 + 40_000));
        assert_eq!(per_minute("kubik"), 6);
        // Обычный мод укладывается: «Друзья» раз в 4 с (15 в минуту), дневник раз в 20 с.
        assert!(per_minute("social") >= 30 && per_minute("diary") >= 6);
    }

    #[test]
    fn bridge_refuses_a_flood_of_invites() {
        let dir = tempfile::tempdir().unwrap();
        let bridge = Bridge::start(dir.path(), Arc::new(Fake::signed())).unwrap();
        let info: Value = serde_json::from_slice(&std::fs::read(dir.path().join(FILE)).unwrap()).unwrap();
        let (port, secret) = (bridge.port(), info["secret"].as_str().unwrap().to_string());
        for _ in 0..per_minute("socialInvite") {
            // Звать некуда (одиночная игра) — но вызов засчитан.
            assert_eq!(send(port, &request(port, &secret, "socialInvite", r#"{"userId":"u1"}"#)).0, 409);
        }
        assert_eq!(send(port, &request(port, &secret, "socialInvite", r#"{"userId":"u1"}"#)), (429, json!({"error": TOO_OFTEN})));
        assert_eq!(send(port, &request(port, &secret, "status", "{}")).0, 200, "другие действия работают");
    }

    #[test]
    fn foreign_bridge_file_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let bridge = Bridge::start(dir.path(), Arc::new(Fake::default())).unwrap();
        // Другой лаунчер успел записать свой файл — наш стоп его не трогает.
        std::fs::write(dir.path().join(FILE), json!({"version": 1, "port": 1, "secret": "0".repeat(64)}).to_string()).unwrap();
        bridge.stop();
        assert!(dir.path().join(FILE).exists());
    }
}
