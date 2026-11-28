//! Голосовой чат с друзьями и в пати (docs/features/voice.md): ядро — только посредник между интерфейсом и модом.
//!
//! Звук, WebRTC, шумоподавление и «кто говорит» живут в интерфейсе (`app/src/lib/voice/`): WebView2 умеет WebRTC,
//! а ядро не трогает ни звук, ни ключи комнаты. Ядро делает две вещи:
//! * держит снимок состояния для оверлея мода (`voice_overlay` из интерфейса → ответ моста `social.call`);
//! * передаёт интерфейсу команды из игры (мост `call`: ответить, микрофон, push-to-talk, положить трубку) событием
//!   `vorda:voice:control` — интерфейс сам решает, можно ли (звонок от друга, комната открыта).
//!
//! Контракт с модом (VORDA Nexus ≥ 1.5, `NexusSocial.java`): в ответе `social` поле `call` =
//! `{status: idle|calling|ringing|connected, peer, muted, startedAt, deaf, ptt, talking, members: [{nick, speaking, muted}]}`;
//! действие `call` = `{action: start (userId) | accept | decline | mute | hangup | deafen | ptt (down: bool)}`.
//! Старый мод читает только `status/peer/muted/startedAt` — новые поля ему не мешают.
use serde_json::{json, Value};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter};

/// С 2.0.1 голос — в обычной сборке (жалоба игрока 28.11: в старом лаунчере голос был). Главный выключатель — сайт
/// (`VOICE_ENABLED`): пока он выключен, `voice/*` отвечает 404 и интерфейс голос не показывает. Собрать без голоса —
/// `VORDA_VOICE=0` (и `VITE_VORDA_VOICE=0`): тогда мост отвечает прежним отказом, а маршруты `voice/*` закрыты.
pub const ENABLED: bool = match option_env!("VORDA_VOICE") {
    Some(v) => !(v.len() == 1 && v.as_bytes()[0] == b'0'),
    None => true,
};
pub const OFF: &str = "unknown command";
pub const EVENT: &str = "vorda:voice:control";
/// Снимок старше этого — интерфейс пропал (закрыли лаунчер, упал WebView): для игры звонка нет.
const STALE_MS: u64 = 15_000;
const MAX_MEMBERS: usize = 10;
pub const NO_LAUNCHER: &str = "Открой лаунчер VORDA — голосовой работает через него.";

static APP: OnceLock<AppHandle> = OnceLock::new();
static SNAPSHOT: Mutex<Option<(Value, u64)>> = Mutex::new(None);

/// При запуске лаунчера: куда слать команды из игры.
pub fn attach(app: AppHandle) {
    let _ = APP.set(app);
}

fn text(v: &Value, max: usize) -> String {
    crate::util::clean_text(v.as_str().unwrap_or_default(), max)
}

/// Снимок от интерфейса → то, что увидит мод. Всё пересобирается: в игру не уходит ничего, кроме этих полей.
pub fn sanitize(v: &Value) -> Value {
    // только три известных статуса; всё прочее — «idle» (не просто unwrap_or: чужая строка в мод не уходит)
    let status = v["status"].as_str().filter(|s| matches!(*s, "calling" | "ringing" | "connected")).unwrap_or("idle");
    if status == "idle" {
        return json!({"status": "idle"});
    }
    let members: Vec<Value> = v["members"]
        .as_array()
        .map(|a| {
            a.iter()
                .take(MAX_MEMBERS)
                .map(|m| json!({"nick": text(&m["nick"], 32), "speaking": m["speaking"] == true, "muted": m["muted"] == true}))
                .filter(|m| !m["nick"].as_str().unwrap_or_default().is_empty())
                .collect()
        })
        .unwrap_or_default();
    json!({
        "status": status,
        "peer": text(&v["peer"], 64),
        "muted": v["muted"] == true,
        "deaf": v["deaf"] == true,
        "ptt": v["ptt"] == true,
        "talking": v["talking"] == true,
        "startedAt": v["startedAt"].as_u64().filter(|t| *t > 0),
        "members": members,
    })
}

/// Интерфейс прислал состояние (раз в ~1 с, пока идёт игра и есть голосовой или звонок).
pub fn set_snapshot(v: &Value, now_ms: u64) {
    *SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner()) = Some((sanitize(v), now_ms));
}

/// Поле `call` ответа `social` для мода.
pub fn for_game(now_ms: u64) -> Value {
    if !ENABLED {
        return json!({"status": "idle"});
    }
    match &*SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner()) {
        Some((v, at)) if now_ms.saturating_sub(*at) <= STALE_MS => v.clone(),
        _ => json!({"status": "idle"}),
    }
}

/// Команда из игры → событие для интерфейса (без отправки). Ошибка — код и текст для игрока.
pub fn command(body: &Value) -> Result<Value, (u16, String)> {
    let action = body["action"].as_str().unwrap_or_default();
    match action {
        "accept" | "decline" | "mute" | "hangup" | "deafen" => Ok(json!({"action": action})),
        "ptt" => Ok(json!({"action": "ptt", "down": body["down"] == true})),
        "start" => {
            let user = body["userId"].as_str().filter(|u| !u.is_empty() && u.len() <= 80 && u.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b)));
            let user = user.ok_or((400, "Не выбран друг.".to_string()))?;
            Ok(json!({"action": "start", "userId": user}))
        }
        _ => Err((400, "Неизвестное действие звонка.".into())),
    }
}

/// Мост `call`: проверить и передать интерфейсу.
pub fn from_game(body: &Value) -> Result<Value, (u16, String)> {
    let event = command(body)?;
    let app = APP.get().ok_or((503, NO_LAUNCHER.to_string()))?;
    app.emit(EVENT, event).map_err(|_| (503, NO_LAUNCHER.to_string()))?;
    Ok(json!({"ok": true}))
}

#[tauri::command]
pub fn voice_overlay(state: Value) -> crate::util::Res<()> {
    if !ENABLED {
        return Err(OFF.into());
    }
    set_snapshot(&state, crate::util::time_ms());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_is_rebuilt_not_passed_through() {
        let raw = json!({"status": "connected", "peer": "Boris\u{0007}", "muted": true, "startedAt": 5, "secret": "token",
            "members": [{"nick": "Alya", "speaking": true, "ip": "1.2.3.4"}, {"nick": ""}]});
        let s = sanitize(&raw);
        assert_eq!(s["status"], "connected");
        assert!(s.get("secret").is_none());
        assert_eq!(s["members"].as_array().unwrap().len(), 1);
        assert!(s["members"][0].get("ip").is_none());
        assert_eq!(s["members"][0]["speaking"], true);
        assert!(!s["peer"].as_str().unwrap().contains('\u{0007}'));
        assert_eq!(sanitize(&json!({"status": "hacked"})), json!({"status": "idle"}));
    }

    #[test]
    fn stale_snapshot_means_idle() {
        set_snapshot(&json!({"status": "connected", "peer": "B"}), 1_000);
        let fresh = for_game(1_000 + STALE_MS);
        let old = for_game(2_000 + STALE_MS);
        if ENABLED {
            assert_eq!(fresh["status"], "connected");
        }
        assert_eq!(old["status"], "idle");
    }

    #[test]
    fn site_routes_follow_the_flag() {
        use crate::account::route_allowed as ok;
        assert_eq!(ok("GET", "voice/state"), ENABLED);
        assert_eq!(ok("POST", "voice/rooms"), ENABLED);
        assert_eq!(ok("POST", "voice/rooms/lobby"), ENABLED);
        assert_eq!(ok("POST", "voice/rooms/3f2a-1/signal"), ENABLED);
        assert!(!ok("GET", "voice/rooms") && !ok("DELETE", "voice/rooms/x/leave") && !ok("POST", "voice/rooms/x/kick") && !ok("POST", "voice/rooms/%2e%2e/poll"));
    }

    #[test]
    fn game_commands_are_checked() {
        assert_eq!(command(&json!({"action": "ptt", "down": true})).unwrap(), json!({"action": "ptt", "down": true}));
        assert_eq!(command(&json!({"action": "start", "userId": "u_1-a"})).unwrap()["userId"], "u_1-a");
        assert_eq!(command(&json!({"action": "start", "userId": "../x"})).unwrap_err().0, 400);
        assert_eq!(command(&json!({"action": "rm -rf"})).unwrap_err().0, 400);
        // Без окна лаунчера — понятный отказ, а не паника.
        if APP.get().is_none() {
            assert_eq!(from_game(&json!({"action": "mute"})).unwrap_err().0, 503);
        }
    }
}
