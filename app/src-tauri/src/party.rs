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
    /// 01.12: ник в игре (лицензия Microsoft/Ely.by), если другой — в мире друга видно «<ник в игре> joined the game»,
    /// и раньше такой участник пати навсегда оставался «не смог зайти», хотя был в мире.
    pub game_nick: Option<String>,
    pub avatar: Value,
    /// host | invited | joined | ready | stuck | declined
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
    /// Когда участник принял приглашение (id → мс): принял, но так и не зашёл за STUCK_MS — «Не смог зайти».
    accepted_at: Vec<(String, u64)>,
    /// 06.12: кого позвали ещё раз после рассылки (id → мс) — ответы на прежнее, сгоревшее приглашение не считаются.
    reinvited: Vec<(String, u64)>,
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
    let party = Party { id: format!("p{:x}", util::time_ms()), target, members: vec![Member { state: "host".into(), ..host }], state: "gathering".into(), sent_at: None, accepted_at: Vec::new(), reinvited: Vec::new() };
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

/// Позвать друзей (только проверенные друзья — их ядро берёт из GET friends). До открытия мира — ждут вместе со всеми.
/// 06.12 (пати, «не могу зайти»): мир уже открыт — новых друзей и тех, кто пропустил приглашение («Не придёт»: оно живёт
/// 30 с), не смог зайти или так и не ответил, зовём сразу: второй элемент — кому слать приглашение сейчас. Раньше после
/// запуска позвать было нельзя совсем, а интерфейс глотал отказ — друг, проспавший приглашение, оставался за бортом.
pub fn invite(party_id: &str, friends: Vec<Member>, now_ms: u64) -> Res<(Value, Vec<String>)> {
    with(party_id, |p| {
        let open = p.sent_at.is_some();
        let mut fresh: Vec<&Member> = Vec::new();
        for f in &friends {
            if !p.members.iter().any(|m| m.id == f.id) && !fresh.iter().any(|m| m.id == f.id) {
                fresh.push(f);
            }
        }
        // Места проверяем до изменений: отказ не должен оставлять пати наполовину дополненным.
        let guests = p.members.iter().filter(|m| m.state != "host").count();
        if guests + fresh.len() > MAX_GUESTS {
            return Err(format!("В пати — до {MAX_GUESTS} друзей."));
        }
        let mut now = Vec::new();
        for f in friends {
            if let Some(m) = p.members.iter_mut().find(|m| m.id == f.id) {
                if open && matches!(m.state.as_str(), "declined" | "stuck" | "invited") && !now.contains(&f.id) {
                    m.state = "invited".into();
                    now.push(f.id.clone());
                }
                continue;
            }
            if open {
                now.push(f.id.clone());
            }
            p.members.push(Member { state: "invited".into(), ..f });
        }
        for id in &now {
            p.accepted_at.retain(|(x, _)| x != id);
            p.reinvited.retain(|(x, _)| x != id);
            p.reinvited.push((id.clone(), now_ms));
        }
        Ok((view(p), now))
    })
}

/// 01.12 («Поиск пати»): участники лобби сайта, вступившие в опубликованное пати, — не обязательно друзья (сайт пускает
/// приглашения «друзьям и участникам одного лобби»). В отличие от `invite` — в любом состоянии пати: до рассылки ждут
/// её вместе со всеми; мир уже открыт — вернёт их id, чтобы позвать сразу. Пати полное — лишних молча не берёт.
pub fn add_members(party_id: &str, members: Vec<Member>) -> Res<(Value, Vec<String>)> {
    with(party_id, |p| {
        let mut now = Vec::new();
        for m in members {
            if p.members.iter().any(|x| x.id == m.id) || p.members.len() > MAX_GUESTS {
                continue;
            }
            if p.sent_at.is_some() {
                now.push(m.id.clone());
            }
            p.members.push(Member { state: "invited".into(), ..m });
        }
        Ok((view(p), now))
    })
}

/// 01.12 («Запустить всем» серое после выхода из игры): пати снова как перед запуском — приглашения уйдут заново, когда
/// мир откроется; отказавшиеся остаются «Не придёт». Только когда пати уже запускали (игру хозяина проверяет lib.rs).
pub fn restart(party_id: &str) -> Res<Value> {
    with(party_id, |p| {
        if p.state == "gathering" {
            return Ok(view(p));
        }
        p.state = "gathering".into();
        p.sent_at = None;
        p.accepted_at.clear();
        p.reinvited.clear();
        for m in p.members.iter_mut().filter(|m| !matches!(m.state.as_str(), "host" | "declined")) {
            m.state = "invited".into();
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
        let since_ms = |id: &str| p.reinvited.iter().find(|(x, _)| x == id).map(|(_, t)| *t).max(p.sent_at).unwrap_or(0);
        let mut changed = false;
        for i in invites["outgoing"].as_array().into_iter().flatten() {
            let to = i["toUser"].as_str().unwrap_or_default();
            // Ответ на приглашение до рассылки или до повторного зова — не про нынешнее приглашение
            let since = util::iso_from_ms(since_ms(to).saturating_sub(5_000));
            if since_ms(to) > 0 && i["createdAt"].as_str().unwrap_or_default() < since.as_str() {
                continue;
            }
            let next = match i["status"].as_str() {
                Some("accepted") => "joined",
                Some("declined" | "expired") => "declined",
                _ => continue,
            };
            if let Some(m) = p.members.iter_mut().find(|m| m.id == to && m.state == "invited") {
                m.state = next.into();
                changed = true;
                if next == "joined" {
                    p.accepted_at.retain(|(id, _)| id != to);
                    p.accepted_at.push((to.to_string(), util::time_ms()));
                }
            }
        }
        if changed { Ok(view(p)) } else { Err(String::new()) }
    })
    .ok()
}

/// 07.12 (обращения про пати): сайт не принял приглашение (не друзья, лимит, старая сборка) — раньше ядро молчало, и
/// у хозяина друг вечно «ждал ответа», а сам друг ничего не получал. Теперь — «Не смог зайти»: видно, что позвать ещё раз.
pub fn send_failed(party_id: &str, member_id: &str) -> Option<Value> {
    with(party_id, |p| match p.members.iter_mut().find(|m| m.id == member_id && m.state == "invited") {
        Some(m) => {
            m.state = "stuck".into();
            Ok(view(p))
        }
        None => Err(String::new()),
    })
    .ok()
}

/// Принял, но не зашёл за это время — «Не смог зайти» (у гостя ошибка: позвать ещё раз или написать ему).
pub const STUCK_MS: u64 = 4 * 60_000;

/// Кто уже в мире хозяина (`inWorld` из состояния VORDA Link): принявший с таким ником — «В игре»; принял, но за
/// STUCK_MS так и не зашёл — «Не смог зайти»; вышел из мира — снова «Принял». Возвращает новое состояние, если изменилось.
pub fn apply_world(party_id: &str, in_world: &[String], now_ms: u64) -> Option<Value> {
    with(party_id, |p| {
        let mut changed = false;
        let accepted = p.accepted_at.clone();
        for m in p.members.iter_mut() {
            let inside = in_world.iter().any(|n| n.eq_ignore_ascii_case(&m.nick) || m.game_nick.as_deref().is_some_and(|g| n.eq_ignore_ascii_case(g)));
            let since = accepted.iter().find(|(id, _)| id == &m.id).map(|(_, t)| *t);
            let next = match (m.state.as_str(), inside) {
                ("joined" | "stuck", true) => "ready",
                ("ready", false) => "joined",
                ("joined", false) if since.is_some_and(|t| now_ms.saturating_sub(t) >= STUCK_MS) => "stuck",
                _ => continue,
            };
            if m.state != next {
                m.state = next.into();
                changed = true;
            }
        }
        if changed { Ok(view(p)) } else { Err(String::new()) }
    })
    .ok()
}

/// Все ответили и все, кто принял, уже в мире или точно не зайдут — следить больше не нужно.
pub fn settled(party_id: &str) -> bool {
    lock().as_ref().filter(|p| p.id == party_id).is_none_or(|p| p.members.iter().all(|m| !matches!(m.state.as_str(), "invited" | "joined")))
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
        Member { id: id.into(), nick: format!("N{id}"), game_nick: None, avatar: Value::Null, state: String::new() }
    }

    /// Пати одно на процесс (static PARTY), а тесты идут параллельно — по очереди.
    static SERIAL: Mutex<()> = Mutex::new(());
    fn serial() -> std::sync::MutexGuard<'static, ()> {
        SERIAL.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn party_restart_after_game_closed_and_lobby_members() {
        let _guard = serial();
        let p = create(&json!({"kind": "pack", "slug": "pack-1", "name": "Сборка"}), member("host")).unwrap();
        let id = p["id"].as_str().unwrap().to_string();
        // До запуска участник лобби — как приглашённый друг; повтор не добавляется, звать сразу некого
        let (p, now) = add_members(&id, vec![member("a"), member("b"), member("a")]).unwrap();
        assert_eq!(p["members"].as_array().unwrap().len(), 3);
        assert!(now.is_empty());
        start(&id).unwrap();
        let t = util::time_ms();
        let (_, ids, _) = take_invites(&id, t).unwrap();
        assert_eq!(ids.len(), 2);
        // Мир уже открыт: новый участник лобби — сразу в список «позвать сейчас»
        let (p, now) = add_members(&id, vec![member("c")]).unwrap();
        assert_eq!(now, vec!["c".to_string()]);
        assert_eq!(p["members"][3]["state"], "invited");
        let fresh = util::iso_from_ms(t + 1_000);
        apply_answers(&id, &json!({"outgoing": [{"toUser": "a", "status": "accepted", "createdAt": fresh}, {"toUser": "b", "status": "declined", "createdAt": fresh}]})).unwrap();
        apply_world(&id, &["Na".into()], util::time_ms()).unwrap();
        // Хозяин вышел из игры и жмёт «Запустить всем снова»: все, кроме хоста и отказавшихся, — снова ждут приглашения
        let p = restart(&id).unwrap();
        assert_eq!(p["state"], "gathering");
        let states: Vec<&str> = p["members"].as_array().unwrap().iter().map(|m| m["state"].as_str().unwrap()).collect();
        assert_eq!(states, vec!["host", "invited", "declined", "invited"]);
        assert!(invite(&id, vec![member("d")], util::time_ms()).is_ok(), "после сброса снова можно звать друзей");
        // Второй круг: приглашения уходят заново (раньше take_invites отвечал «уже разосланы» навсегда)
        start(&id).unwrap();
        let (_, ids, p) = take_invites(&id, util::time_ms()).unwrap();
        assert_eq!(ids, vec!["a".to_string(), "c".to_string(), "d".to_string()]);
        assert_eq!(p["state"], "started");
        // Пати полное (хост + 6) — лишних участников лобби молча не берём
        let (p, _) = add_members(&id, (0..9).map(|k| member(&format!("x{k}"))).collect()).unwrap();
        assert_eq!(p["members"].as_array().unwrap().len(), MAX_GUESTS + 1);
        leave(&id);
        assert!(restart(&id).is_err(), "распущенное пати не перезапустить");
    }

    #[test]
    fn party_flow_from_gathering_to_answers() {
        let _guard = serial();
        // Цель проверяется: чужие поля и плохой slug не проходят.
        assert!(clean_target(&json!({"kind": "pack", "slug": "../x", "name": "A"})).is_err());
        assert!(clean_target(&json!({"kind": "world", "slug": "pack-1", "name": "A", "worldId": "../evil", "worldName": "W"})).is_err());
        let p = create(&json!({"kind": "world", "slug": "pack-1", "name": "Сборка", "worldId": "Мир", "worldName": "Мой мир", "extra": 1}), member("host")).unwrap();
        assert_eq!(p["target"]["extra"], Value::Null);
        assert_eq!(p["members"][0]["state"], "host");
        let id = p["id"].as_str().unwrap().to_string();
        // 01.12: «a» играет с лицензией под другим ником — в мире его видно как Steve_MS
        let a = Member { game_nick: Some("Steve_MS".into()), ..member("a") };
        let (p, now) = invite(&id, vec![a.clone(), member("b"), a], util::time_ms()).unwrap();
        assert!(now.is_empty(), "до запуска приглашения ждут открытия мира");
        assert_eq!(p["members"].as_array().unwrap().len(), 3);
        let (slug, world, fresh, _) = start(&id).unwrap();
        assert_eq!((slug.as_str(), world.as_deref(), fresh), ("pack-1", Some("Мир"), false));
        // Мир ещё открывается: новый друг ждёт вместе со всеми (06.12: раньше — «позвать можно в следующий раз»)
        let (_, now_ids) = invite(&id, vec![member("c")], util::time_ms()).unwrap();
        assert!(now_ids.is_empty());
        let now = util::time_ms();
        let (_, ids, p) = take_invites(&id, now).unwrap();
        assert_eq!(ids, vec!["a".to_string(), "b".to_string(), "c".to_string()]);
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
        let p = apply_answers(&id, &json!({"outgoing": [{"toUser": "b", "status": "expired", "createdAt": fresh_at}, {"toUser": "c", "status": "declined", "createdAt": fresh_at}]})).unwrap();
        assert_eq!(p["members"][2]["state"], "declined");
        assert_eq!(p["members"][3]["state"], "declined");
        // 30.11: принявший зашёл в мир — «В игре»; второй принял, но не зашёл за 4 минуты — «Не смог зайти»
        assert!(!settled(&id));
        let now = util::time_ms();
        let p = apply_world(&id, &["steve_ms".into()], now).expect("в мире под ником лицензии");
        assert_eq!(p["members"][1]["state"], "ready");
        assert!(settled(&id), "все на месте или точно не придут");
        let p = apply_world(&id, &[], now).expect("вышел");
        assert_eq!(p["members"][1]["state"], "joined");
        assert!(apply_world(&id, &[], now + 60_000).is_none(), "минута — ещё ждём");
        let p = apply_world(&id, &[], now + STUCK_MS + 1).expect("не зашёл");
        assert_eq!(p["members"][1]["state"], "stuck");
        assert!(settled(&id));
        leave(&id);
        assert!(current().is_none());
    }

    /// 06.12 (пати, «не могу зайти»): пропустил 30-секундное приглашение — «Не придёт»; хозяин зовёт ещё раз, и
    /// приглашение уходит сразу; старый ответ «expired» на прежнее приглашение не возвращает друга в «Не придёт».
    #[test]
    fn party_reinvite_after_missed_invite() {
        let _guard = serial();
        let p = create(&json!({"kind": "pack", "slug": "pack-1", "name": "Сборка"}), member("host")).unwrap();
        let id = p["id"].as_str().unwrap().to_string();
        invite(&id, vec![member("b")], util::time_ms()).unwrap();
        start(&id).unwrap();
        let t0 = util::time_ms().saturating_sub(120_000);
        take_invites(&id, t0).unwrap();
        let first = util::iso_from_ms(t0 + 1_000);
        let p = apply_answers(&id, &json!({"outgoing": [{"toUser": "b", "status": "expired", "createdAt": first}]})).unwrap();
        assert_eq!(p["members"][1]["state"], "declined");
        assert!(settled(&id));
        // «Позвать ещё раз»: друг снова ждёт, приглашение — сразу
        let t1 = util::time_ms();
        let (p, now) = invite(&id, vec![member("b")], t1).unwrap();
        assert_eq!(now, vec!["b".to_string()]);
        assert_eq!(p["members"][1]["state"], "invited");
        assert!(!settled(&id), "присмотр за ответом нужен снова");
        // Сайт ещё отдаёт старое «expired» — не считается; новое принятое — считается
        assert!(apply_answers(&id, &json!({"outgoing": [{"toUser": "b", "status": "expired", "createdAt": first}]})).is_none());
        let p = apply_answers(&id, &json!({"outgoing": [{"toUser": "b", "status": "accepted", "createdAt": util::iso_from_ms(t1 + 500)}]})).unwrap();
        assert_eq!(p["members"][1]["state"], "joined");
        // Мест нет — отказ ничего не меняет
        let many: Vec<Member> = (0..MAX_GUESTS).map(|k| member(&format!("y{k}"))).collect();
        assert!(invite(&id, many, util::time_ms()).is_err());
        assert_eq!(current().unwrap()["members"].as_array().unwrap().len(), 2, "пати не дополнено наполовину");
        leave(&id);
    }

    /// 07.12: сайт отклонил приглашение — друг не «ждёт ответа» вечно, а «Не смог зайти», и его можно позвать снова.
    #[test]
    fn party_invite_rejected_by_site() {
        let _guard = serial();
        let p = create(&json!({"kind": "pack", "slug": "pack-1", "name": "Сборка"}), member("host")).unwrap();
        let id = p["id"].as_str().unwrap().to_string();
        invite(&id, vec![member("a"), member("b")], util::time_ms()).unwrap();
        start(&id).unwrap();
        take_invites(&id, util::time_ms()).unwrap();
        let p = send_failed(&id, "a").expect("отказ сайта виден хозяину");
        assert_eq!(p["members"][1]["state"], "stuck");
        assert_eq!(p["members"][2]["state"], "invited");
        assert!(send_failed(&id, "a").is_none(), "повтор ничего не меняет");
        assert!(send_failed(&id, "host").is_none());
        let (_, now) = invite(&id, vec![member("a")], util::time_ms()).unwrap();
        assert_eq!(now, vec!["a".to_string()], "позвать ещё раз — сразу");
        leave(&id);
        assert!(send_failed(&id, "b").is_none());
    }
}
