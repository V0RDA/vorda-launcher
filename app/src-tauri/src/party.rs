//! Пати: «создать пати → выбрать сборку или мир → позвать друзей → запуск всем» (WAVE-3 F, формы — интерфейс
//! `app/src/lib/bridge/types.ts`: Party, PartyTarget, PartyMember). Хозяин запускает игру с миром для друзей
//! (VORDA Link); как только мир открыт, ядро шлёт каждому приглашённому приглашение сайта (`POST invites` с адресом
//! и отпечатком сборки — приглашение живёт 30 с, поэтому раньше слать нельзя) и по ответам (`GET invites`)
//! обновляет состояния участников. Событие для интерфейса — `vorda:party` (Party | null).
use crate::util::{self, Res};
use serde_json::{json, Value};
use std::sync::Mutex;

#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    pub id: String,
    pub nick: String,
    pub avatar: Value,
    /// host | invited | joined | ready | declined
    pub state: String,
}

#[derive(Clone, Debug)]
struct Party {
    id: String,
    target: Value,
    members: Vec<Member>,
    /// gathering | starting | started
    state: String,
    /// Когда разосланы приглашения (мс) — ответы раньше этого не учитываются.
    sent_at: Option<u64>,
}

static PARTY: Mutex<Option<Party>> = Mutex::new(None);
/// Сколько друзей можно позвать (VORDA+ — до 6, сайт и ретранслятор держат точный лимит).
const MAX_GUESTS: usize = 6;

fn lock() -> std::sync::MutexGuard<'static, Option<Party>> {
    PARTY.lock().unwrap_or_else(|e| e.into_inner())
}

fn view(p: &Party) -> Value {
    json!({
        "id": p.id,
        "target": p.target,
        "members": p.members.iter().map(|m| json!({"id": m.id, "nick": m.nick, "avatar": m.avatar, "state": m.state})).collect::<Vec<_>>(),
        "state": p.state,
    })
}

/// Цель пати от интерфейса: сборка, мир сборки или новый мир. Только нужные поля, с проверкой.
pub fn clean_target(t: &Value) -> Res<Value> {
    let text = |key: &str, max: usize| -> Res<String> {
        let v = t[key].as_str().map(|s| util::clean_text(s, max)).filter(|s| !s.is_empty());
        v.ok_or_else(|| "Выбери сборку или мир для пати.".to_string())
    };
    let slug = t["slug"].as_str().filter(|s| util::valid_slug(s)).ok_or("Выбери сборку для пати.")?;
    let name = text("name", 80)?;
    match t["kind"].as_str() {
        Some("pack") => Ok(json!({"kind": "pack", "slug": slug, "name": name})),
        Some("world") => {
            let world = t["worldId"].as_str().filter(|w| util::valid_file_name(w)).ok_or("Выбери мир для пати.")?;
            Ok(json!({"kind": "world", "slug": slug, "name": name, "worldId": world, "worldName": text("worldName", 80)?}))
        }
        Some("new_world") => Ok(json!({"kind": "new_world", "slug": slug, "name": name, "worldName": text("worldName", 80)?})),
        _ => Err("Выбери сборку или мир для пати.".into()),
    }
}

pub fn current() -> Option<Value> {
    lock().as_ref().map(view)
}

pub fn create(target: &Value, host: Member) -> Res<Value> {
    let target = clean_target(target)?;
    let party = Party { id: format!("p{:x}", util::time_ms()), target, members: vec![Member { state: "host".into(), ..host }], state: "gathering".into(), sent_at: None };
    let out = view(&party);
    *lock() = Some(party);
    Ok(out)
}

fn with<R>(party_id: &str, f: impl FnOnce(&mut Party) -> Res<R>) -> Res<R> {
    let mut slot = lock();
    match slot.as_mut().filter(|p| p.id == party_id) {
        Some(p) => f(p),
        None => Err("Пати уже распущено.".into()),
    }
}

/// Позвать друзей (только проверенные друзья — их ядро берёт из GET friends). Повторно не добавляет.
pub fn invite(party_id: &str, friends: Vec<Member>) -> Res<Value> {
    with(party_id, |p| {
        if p.state != "gathering" {
            return Err("Игра уже запускается — позвать можно в следующий раз.".into());
        }
        for f in friends {
            if p.members.iter().any(|m| m.id == f.id) {
                continue;
            }
            if p.members.len() > MAX_GUESTS {
                return Err(format!("В пати — до {MAX_GUESTS} друзей."));
            }
            p.members.push(Member { state: "invited".into(), ..f });
        }
        Ok(view(p))
    })
}

/// Запуск: цель пати для game_launch (slug, мир, новый мир).
pub fn start(party_id: &str) -> Res<(String, Option<String>, bool, Value)> {
    with(party_id, |p| {
        p.state = "starting".into();
        let t = &p.target;
        let slug = t["slug"].as_str().unwrap_or_default().to_string();
        let world = (t["kind"] == "world").then(|| t["worldId"].as_str().unwrap_or_default().to_string());
        Ok((slug, world, t["kind"] == "new_world", view(p)))
    })
}

/// Мир открыт друзьям: кому слать приглашения (один раз). `None` — уже разосланы или пати нет.
pub fn take_invites(party_id: &str, now_ms: u64) -> Option<(String, Vec<String>, Value)> {
    with(party_id, |p| {
        if p.sent_at.is_some() {
            return Err(String::new());
        }
        p.sent_at = Some(now_ms);
        p.state = "started".into();
        let ids = p.members.iter().filter(|m| m.state == "invited").map(|m| m.id.clone()).collect();
        Ok((p.target["slug"].as_str().unwrap_or_default().to_string(), ids, view(p)))
    })
    .ok()
}

/// Ответы на приглашения (`GET invites` → outgoing): accepted → joined, declined/expired → declined.
/// Возвращает новое состояние пати, если что-то изменилось.
pub fn apply_answers(party_id: &str, invites: &Value) -> Option<Value> {
    with(party_id, |p| {
        let since = p.sent_at.map(|t| util::iso_from_ms(t.saturating_sub(5_000))).unwrap_or_default();
        let mut changed = false;
        for i in invites["outgoing"].as_array().into_iter().flatten() {
            if i["createdAt"].as_str().unwrap_or_default() < since.as_str() {
                continue;
            }
            let to = i["toUser"].as_str().unwrap_or_default();
            let next = match i["status"].as_str() {
                Some("accepted") => "joined",
                Some("declined" | "expired") => "declined",
                _ => continue,
            };
            if let Some(m) = p.members.iter_mut().find(|m| m.id == to && m.state == "invited") {
                m.state = next.into();
                changed = true;
            }
        }
        if changed { Ok(view(p)) } else { Err(String::new()) }
    })
    .ok()
}

/// Все ответили (или ждать нечего) — следить больше не нужно.
pub fn settled(party_id: &str) -> bool {
    lock().as_ref().filter(|p| p.id == party_id).is_none_or(|p| p.members.iter().all(|m| m.state != "invited"))
}

pub fn leave(party_id: &str) {
    let mut slot = lock();
    if slot.as_ref().is_some_and(|p| p.id == party_id) {
        *slot = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(id: &str) -> Member {
        Member { id: id.into(), nick: format!("N{id}"), avatar: Value::Null, state: String::new() }
    }

    #[test]
    fn party_flow_from_gathering_to_answers() {
        // Цель проверяется: чужие поля и плохой slug не проходят.
        assert!(clean_target(&json!({"kind": "pack", "slug": "../x", "name": "A"})).is_err());
        assert!(clean_target(&json!({"kind": "world", "slug": "pack-1", "name": "A", "worldId": "../evil", "worldName": "W"})).is_err());
        let p = create(&json!({"kind": "world", "slug": "pack-1", "name": "Сборка", "worldId": "Мир", "worldName": "Мой мир", "extra": 1}), member("host")).unwrap();
        assert_eq!(p["target"]["extra"], Value::Null);
        assert_eq!(p["members"][0]["state"], "host");
        let id = p["id"].as_str().unwrap().to_string();
        let p = invite(&id, vec![member("a"), member("b"), member("a")]).unwrap();
        assert_eq!(p["members"].as_array().unwrap().len(), 3);
        let (slug, world, fresh, _) = start(&id).unwrap();
        assert_eq!((slug.as_str(), world.as_deref(), fresh), ("pack-1", Some("Мир"), false));
        assert!(invite(&id, vec![member("c")]).is_err(), "после запуска не зовём");
        let now = util::time_ms();
        let (_, ids, p) = take_invites(&id, now).unwrap();
        assert_eq!(ids, vec!["a".to_string(), "b".to_string()]);
        assert_eq!(p["state"], "started");
        assert!(take_invites(&id, now).is_none(), "приглашения — один раз");
        // Ответы: старое приглашение не считается, принятое — joined, истёкшее — declined.
        let old = util::iso_from_ms(now - 60_000);
        let fresh_at = util::iso_from_ms(now + 1_000);
        let answers = json!({"outgoing": [
            {"toUser": "a", "status": "accepted", "createdAt": old},
            {"toUser": "a", "status": "accepted", "createdAt": fresh_at},
            {"toUser": "b", "status": "pending", "createdAt": fresh_at}
        ]});
        let p = apply_answers(&id, &answers).unwrap();
        assert_eq!(p["members"][1]["state"], "joined");
        assert_eq!(p["members"][2]["state"], "invited");
        assert!(!settled(&id));
        let p = apply_answers(&id, &json!({"outgoing": [{"toUser": "b", "status": "expired", "createdAt": fresh_at}]})).unwrap();
        assert_eq!(p["members"][2]["state"], "declined");
        assert!(settled(&id));
        leave(&id);
        assert!(current().is_none());
    }
}
