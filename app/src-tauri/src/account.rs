//! Аккаунт VORDA (BRIDGE §11): вход, регистрация с кодом, вход кодом устройства, выход, запросы к API сайта.
//! Ключ входа (`vt_…`) хранится зашифрованным DPAPI; пароль никуда не сохраняется.
pub mod hw;

use crate::credential_store;
use crate::net;
use crate::util::{self, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const NOT_SIGNED_IN: &str = "Сначала войди в аккаунт VORDA.";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    pub nickname: String,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub email_verified: Option<bool>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub offline: bool,
}

#[derive(Clone, Serialize, Deserialize)]
struct Stored {
    origin: String,
    token: String,
    user: User,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pending {
    pub pending_id: String,
    pub email: String,
    pub login: String,
    pub resend_at: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct ApiReply {
    pub status: u16,
    pub data: Value,
}

fn error_reply(status: u16, message: &str) -> ApiReply {
    ApiReply { status, data: json!({ "error": message }) }
}

pub fn valid_nickname(value: &str) -> bool {
    (3..=16).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn valid_token(value: &str) -> bool {
    value.strip_prefix("vt_").is_some_and(|t| (20..=128).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)))
}

fn valid_pending(value: &str) -> bool {
    (8..=64).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn short(value: &str, max: usize) -> bool {
    !value.trim().is_empty() && value.chars().count() <= max
}

fn read_user(value: &Value) -> Option<User> {
    let mut user: User = serde_json::from_value(value.clone()).ok()?;
    if user.id.is_empty() || user.id.len() > 80 || !valid_nickname(&user.nickname) {
        return None;
    }
    user.offline = false;
    user.avatar = user.avatar.filter(|a| a.len() <= 400);
    Some(user)
}

fn error_text(data: &Value, fallback: &str) -> String {
    data.get("error").and_then(Value::as_str).filter(|v| short(v, 400)).unwrap_or(fallback).to_owned()
}

/// Маршруты сайта, доступные интерфейсу (BRIDGE §11). Метод → разрешён ли маршрут.
fn uuid_ok(id: &str) -> bool {
    id.len() == 36 && id.bytes().enumerate().all(|(i, b)| if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() })
}

pub fn route_allowed(method: &str, route: &str) -> bool {
    let (path, query) = route.split_once('?').unwrap_or((route, ""));
    if path.is_empty() || path.len() > 200 || route.len() > 1500 {
        return false;
    }
    let query_ok = query.bytes().all(|b| b.is_ascii_alphanumeric() || b"=&%.,+-_!*'()~".contains(&b));
    let seg_ok = |s: &str, max: usize| (1..=max).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-%@:".contains(&b));
    let parts: Vec<&str> = path.split('/').collect();
    // Сайт раскодирует %xx: «lobbies/%2e%2e/join» превратился бы в «/api/join». Проверяем раскодированный сегмент.
    let decoded_bad = |p: &str| {
        let d = percent_decode(p);
        d.is_none_or(|d| d.is_empty() || d == "." || d == ".." || d.contains(['/', '\\', '?', '#']))
    };
    if !query_ok || parts.iter().any(|p| p.is_empty() || *p == "." || *p == ".." || decoded_bad(p)) {
        return false;
    }
    let read = method == "GET";
    let write = matches!(method, "POST" | "PUT" | "DELETE");
    let any = read || write;
    match parts.as_slice() {
        // 28.11: "wallet" убран — /api/wallet на сайте админский; баланс игрока — hosting/balance
        ["session" | "playtime" | "servers" | "passport" | "catalog" | "referrals"] => any,
        ["friends"] | ["invites"] | ["presence"] | ["messages"] | ["calls"] | ["calls", "ice"] => any,
        ["friends" | "messages" | "profile" | "shares", id] => any && seg_ok(id, 150),
        ["lobbies"] => any,
        // 04.12 (friends-v2): лента друзей и «Попросить приглашение» (site/lib/friends-feed.mjs) — в мир друга только по приглашению
        ["feed"] => read,
        ["feed", "react"] | ["invites", "ask"] => write,
        // 06.12 (friends-v2): профиль друга в лаунчере (site/lib/friend-card.mjs) и стена комментариев (profile-social.mjs)
        ["profile", "card", id] => read && seg_ok(id, 80),
        ["profile", "comments", nick] => (read || method == "POST") && seg_ok(nick, 40),
        ["profile", "comments", nick, id] => method == "DELETE" && seg_ok(nick, 40) && seg_ok(id, 60),
        ["lobbies", id] => any && seg_ok(id, 60),
        ["lobbies", id, "join" | "leave" | "kick" | "beat" | "message"] => write && seg_ok(id, 60),
        ["safety", "blocks" | "reports"] => any,
        ["cosmetics"] | ["cosmetics", "buy" | "equipped"] => any,
        // Battle Pass, наборы «образ целиком», подарки другу (site/lib/battle-pass.mjs, bundles.mjs, gifts.mjs) и
        // возврат через поддержку (site/lib/refunds.mjs) — сессия монетизации 27.11.
        // 07.12 «Приведи друга» и программа контент-мейкеров (site/lib/creators.mjs): заявка, ролики, заявки на выплату.
        // Реквизитов для выплат тут нет и не будет — способ выплаты команда обсуждает с автором лично.
        ["creators"] => any,
        ["creators", "terms"] => read,
        ["creators", "videos" | "payouts"] => method == "POST",
        ["creators", "videos" | "payouts", id] => method == "DELETE" && seg_ok(id, 64),
        ["pass"] | ["bundles"] | ["gifts"] => any,
        ["pass", "claim" | "claim-all"] | ["bundles", "buy"] | ["support", "refund"] | ["perks", "monthly"] => write,
        // «Что даёт VORDA+» и вещь месяца (site/lib/plus-monthly.mjs)
        ["perks"] => read,
        // Подписанный сайтом токен прав (docs/reports/security/rights-token.md).
        ["cosmetics", "rights"] => read,
        ["profile"] | ["quests"] | ["streak"] | ["support"] | ["assistant"] | ["bugs"] | ["shares"] | ["pack-links"] => any,
        ["quests", "claim"] | ["streak", "played" | "wood"] => write,
        // Задания в своём мире (docs/QUESTS-PLAN.md) и испытания на сервере VORDA (docs/quests/CHALLENGES.md).
        ["quests", "start" | "progress"] => write,
        ["challenges"] | ["challenges", "leaderboard"] => read,
        // «Задания» 2.0 (сессия quests-v2): «Вдвоём» (site/lib/duo.mjs) и экран испытаний сезона (site/lib/trials.mjs).
        // Ключ попытки и итог (trials/attempt, trials/finish) — только из ядра (trial.rs), интерфейсу не открыты.
        ["duo"] | ["trials"] => read,
        ["duo", "invite" | "answer" | "cancel" | "looking" | "claim"] => write,
        ["challenges", "ticket"] | ["game", "session"] => write,
        ["challenges", "attempts", id] => read && id.starts_with("ca_") && seg_ok(id, 64),
        ["support", "message" | "crash-report"] => write,
        ["support", "status"] | ["bugs", "mine"] => read,
        ["account", "minecraft"] => any,
        ["pack-links", id] => any && id.len() == 22 && seg_ok(id, 22),
        // «Приглашение по ссылке» (docs/features/invite-link.md) и «Путеводитель» (docs/features/guide.md).
        // Методы строго (аудит R2-11): создать или свои — GET/POST; приглашение — GET/DELETE; принять — POST.
        ["invite-links"] => read || method == "POST",
        // «Играть со мной» (docs/handoff/play-link.md): подхватить приглашение после установки (страница ссылки
        // запомнила его для этого IP) и «Напомнить, когда откроет» — ждать мир друга / не ждать.
        ["invite-links", "handoff"] => method == "POST",
        ["invite-links", code] => (read || method == "DELETE") && valid_invite_code(code),
        ["invite-links", code, "redeem"] => method == "POST" && valid_invite_code(code),
        ["invite-links", code, "wait"] => (method == "POST" || method == "DELETE") && valid_invite_code(code),
        ["presence", id] => read && seg_ok(id, 150),
        ["guide"] => write,
        ["guide", key] => read && key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit()),
        ["guide", key, "next"] => write && key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit()),
        ["link", "join"] => write,
        // «Серверы VORDA» (site/lib/servers.mjs, vorda_servers.rs): список, пропуск, витрина и покупка за ворды.
        ["servers", "vorda"] => read,
        ["servers", id, "ticket"] => method == "POST" && crate::vorda_servers::valid_id(id),
        ["servers", id, "shop"] => read && crate::vorda_servers::valid_id(id),
        ["servers", id, "shop", "buy"] => method == "POST" && crate::vorda_servers::valid_id(id),
        // Дневник мира из игры (мост VORDA Nexus, game_bridge.rs → site/lib/diary.mjs): записать события, прочитать новые.
        ["diary", server] => (read || method == "POST") && seg_ok(server, 150),
        // «Музей построек» (site/lib/museum.mjs): лента, свои, игрок, админ, одна постройка, лайк, жалоба, модерация.
        // Закрыты, пока музей выключен в сборке (crate::museum::ENABLED, сюрприз к 01.12).
        ["museum"] => crate::museum::ENABLED && any,
        ["museum", "mine" | "friends" | "public" | "admin"] => crate::museum::ENABLED && read,
        ["museum", "user", id] => crate::museum::ENABLED && read && seg_ok(id, 150),
        // Зал Музея (site/lib/museum-hall.mjs): лента, неделя, конкурсы, автор, кадры и клипы, проверка командой.
        ["museum", "feed" | "week" | "review"] => crate::museum::ENABLED && read,
        ["museum", "contests"] | ["museum", "picks"] => crate::museum::ENABLED && any,
        ["museum", "contests", id] => crate::museum::ENABLED && read && seg_ok(id, 40),
        ["museum", "contests", id, "enter" | "vote" | "finish"] => crate::museum::ENABLED && write && seg_ok(id, 40),
        ["museum", "author", id] => crate::museum::ENABLED && read && seg_ok(id, 150),
        ["museum", "media"] => crate::museum::ENABLED && method == "POST",
        ["museum", "media", id] => crate::museum::ENABLED && any && id.len() == 22 && seg_ok(id, 22),
        ["museum", "media", id, "like" | "report" | "moderate" | "view"] => crate::museum::ENABLED && write && id.len() == 22 && seg_ok(id, 22),
        // Мир с Витрины: состав копии и ссылки на части (site/lib/museum-worlds.mjs) — только со сборкой VORDA_CLOUD.
        ["museum", "media", id, "world"] => crate::museum::ENABLED && crate::cloud_world::ENABLED && read && id.len() == 22 && seg_ok(id, 22),
        ["museum", "media", id, "world", "urls"] => crate::museum::ENABLED && crate::cloud_world::ENABLED && method == "POST" && id.len() == 22 && seg_ok(id, 22),
        // Облачные миры VORDA+ (site/lib/cloud/worlds.mjs, cloud_world.rs); id копий и миров — UUID.
        ["worlds"] => crate::cloud_world::ENABLED && read,
        ["worlds", "sync"] => crate::cloud_world::ENABLED && method == "POST",
        ["worlds", "versions", id] => crate::cloud_world::ENABLED && matches!(method, "GET" | "PUT" | "DELETE") && uuid_ok(id),
        ["worlds", "versions", id, "urls" | "done" | "commit"] => crate::cloud_world::ENABLED && method == "POST" && uuid_ok(id),
        ["worlds", id] => crate::cloud_world::ENABLED && matches!(method, "GET" | "DELETE") && uuid_ok(id),
        ["museum", id] => crate::museum::ENABLED && any && id.len() == 22 && seg_ok(id, 22),
        ["museum", id, "like" | "report" | "moderate" | "view"] => crate::museum::ENABLED && write && id.len() == 22 && seg_ok(id, 22),
        // «Ателье игроков» (site/lib/atelier.mjs, docs/handoff/atelier.md): лента и отправка, правила, свои, купленные;
        // покупка, лайк, отзыв — по id работы (10 hex). Модерация и журнал продаж — только админка сайта.
        ["atelier"] => read || method == "POST",
        ["atelier", "rules" | "mine" | "owned"] => read,
        ["atelier", id, "buy" | "like" | "withdraw"] => method == "POST" && id.len() == 10 && id.bytes().all(|b| b.is_ascii_hexdigit()),
        ["cf", "search" | "files" | "mods"] => read,
        ["cf", "mod" | "modfiles", id] => read && id.bytes().all(|b| b.is_ascii_digit()) && id.len() <= 12,
        ["mr", "search" | "files"] => read,
        ["mr", "project", id] => read && seg_ok(id, 64),
        ["payments"] | ["payments", "topup" | "plus"] => any,
        ["payments", id] => read && seg_ok(id, 40),
        ["assistant", "fix-plan"] => write,
        ["hosting", "config" | "plan" | "balance" | "servers"] => any,
        ["hosting", "servers", id] => any && seg_ok(id, 60),
        ["hosting", "servers", id, "start" | "stop"] => write && seg_ok(id, 60),
        // Свой сервер 24/7 в лаунчере (site/lib/hosting/console.mjs): консоль, файлы, задания, мир с ПК, кого пускать.
        ["hosting", "servers", id, "console" | "world"] => (read || method == "POST") && seg_ok(id, 60),
        ["hosting", "servers", id, "files"] => method == "POST" && seg_ok(id, 60),
        ["hosting", "servers", id, "access"] => method == "PUT" && seg_ok(id, 60),
        ["hosting", "servers", id, "jobs", job] => read && seg_ok(id, 60) && seg_ok(job, 60),
        ["hosting", "servers", id, "world", up] => matches!(method, "PUT" | "DELETE") && seg_ok(id, 60) && seg_ok(up, 60),
        ["hosting", "servers", id, "world", up, "done"] => method == "POST" && seg_ok(id, 60) && seg_ok(up, 60),
        ["telegram"] | ["telegram", "link"] => any,
        // «Смотреть друга»: согласие и сигналинг WebRTC (site/lib/watch.mjs); видео через сайт не идёт
        ["watch", "prefs" | "friends" | "inbox" | "sessions"] => any,
        ["watch", "sessions", id] => any && seg_ok(id, 60),
        ["watch", "sessions", id, "answer" | "signal" | "poll" | "live"] => write && seg_ok(id, 60),
        // Студия вдвоём (site/lib/studio-duo.mjs): встреча двух лаунчеров и запасной ретранслятор зашифрованных кусков
        ["studio-duo", "inbox"] => read,
        ["studio-duo", "sessions"] => method == "POST",
        ["studio-duo", "sessions", id] => matches!(method, "GET" | "DELETE") && uuid_ok(id),
        ["studio-duo", "sessions", id, "answer" | "poll" | "signal" | "live"] => method == "POST" && uuid_ok(id),
        // Голосовой (site/lib/voice.mjs): комнаты и сигналинг WebRTC; звук через сайт не идёт. Закрыто без VORDA_VOICE.
        // VORDA Genesis (site/lib/genesis.mjs, docs/genesis/SPEC.md): архитектор, проекты, каталог, модерация.
        ["genesis", "quota" | "catalog" | "admin"] => read,
        ["genesis", "chat" | "describe"] => method == "POST",
        ["genesis", "projects"] => read || method == "POST",
        ["genesis", "projects", id] => (read || method == "DELETE") && id.len() == 22 && seg_ok(id, 22),
        ["genesis", "projects", id, "publish" | "install" | "report" | "invite" | "moderate"] => method == "POST" && id.len() == 22 && seg_ok(id, 22),
        ["genesis", "projects", id, "like"] => matches!(method, "POST" | "DELETE") && id.len() == 22 && seg_ok(id, 22),
        ["voice", "state"] => crate::voice::ENABLED && read,
        ["voice", "rooms"] | ["voice", "rooms", "lobby"] => crate::voice::ENABLED && method == "POST",
        ["voice", "rooms", id, "answer" | "invite" | "poll" | "signal" | "leave"] => crate::voice::ENABLED && method == "POST" && seg_ok(id, 60),
        // Студия: translate (site/lib/studio-translate.mjs): готовое из общего кэша по хешам, пачка для VORDA AI, лимит дня
        ["studio", "translate"] | ["studio", "translate", "lookup"] => method == "POST",
        ["studio", "translate", "quota"] => read,
        // 08.12 ИИ-строитель (site/lib/ai-builder.mjs) и ИИ-агент квестов (site/lib/ai-quests.mjs); заголовок «на компьютер» —
        // account/hw.rs. Машина рендера (builder/worker) и файлы по подписанной ссылке (builder/files) лаунчеру не нужны.
        ["builder", "status"] | ["ai-quests", "status"] => read,
        ["builder", "scenes"] => read || method == "POST",
        ["builder", "scenes", id] => matches!(method, "GET" | "DELETE") && seg_ok(id, 64),
        ["builder", "scenes", id, "file"] => read && seg_ok(id, 64),
        ["ai-quests", "generate"] => method == "POST",
        _ => false,
    }
}

/// Код приглашения по ссылке: 10 знаков без похожих (0/O, 1/I/l) — как у установщика и сайта.
pub fn valid_invite_code(code: &str) -> bool {
    code.len() == 10 && code.bytes().all(|b| matches!(b, b'2'..=b'9' | b'A'..=b'H' | b'J'..=b'N' | b'P'..=b'Z' | b'a'..=b'k' | b'm'..=b'n' | b'p'..=b'z'))
}

/// %xx → байты UTF-8; `None` — битая последовательность.
fn percent_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Из ответа GET friends: до 12 принятых друзей (свежие — первыми), у каждого ник VORDA и игровой ник
/// (`mc_name`, если сайт его отдаёт) — то, под чем друг войдёт в мир. Только ники, годные для Minecraft.
pub fn link_friend_nicks(data: &Value) -> Vec<String> {
    let valid = |n: &str| (3..=16).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    let mut items: Vec<(Vec<&str>, &str)> = data["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| f["status"] == "accepted")
        .filter_map(|f| {
            let nicks: Vec<&str> = [&f["nickname"], &f["mc_name"], &f["mcName"]].into_iter().filter_map(Value::as_str).filter(|n| valid(n)).collect();
            (!nicks.is_empty()).then(|| (nicks, f["last_seen"].as_str().or(f["lastSeen"].as_str()).unwrap_or("")))
        })
        .collect();
    items.sort_by(|a, b| b.1.cmp(a.1));
    let mut out: Vec<String> = Vec::new();
    for (nicks, _) in items.into_iter().take(12) {
        for nick in nicks {
            if !out.iter().any(|n| n.eq_ignore_ascii_case(nick)) {
                out.push(nick.to_string());
            }
        }
    }
    out
}

/// Ники участников лобби «Поиска пати» (`GET lobbies/<id>` → `{lobby:{members:[{id,nickname,mc_name?}]}}`), кроме себя.
pub fn link_lobby_nicks(data: &Value, me: &str) -> Vec<String> {
    let valid = |n: &&str| (3..=16).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    let mut out: Vec<String> = Vec::new();
    for m in data["lobby"]["members"].as_array().into_iter().flatten().filter(|m| m["id"].as_str() != Some(me)).take(8) {
        for nick in [&m["nickname"], &m["mc_name"], &m["mcName"]].into_iter().filter_map(Value::as_str).filter(valid) {
            if !out.iter().any(|n| n.eq_ignore_ascii_case(nick)) {
                out.push(nick.to_string());
            }
        }
    }
    out
}

fn body_limit(route: &str) -> usize {
    match route.split('?').next().unwrap_or_default() {
        "assistant" => 200 * 1024,
        "assistant/fix-plan" => 400 * 1024,
        "profile/avatar" => 320 * 1024,
        // Баннер профиля 4:1 (site/lib/banners.mjs): PNG до 800 КБ — в base64 ~1,07 МБ.
        "profile/banner" => 1100 * 1024,
        // рецепт своей сборки — до 400 модов (путь, SHA-1, проект, отпечаток) + шейдеры и ресурспаки: до ~90 КБ
        "invite-links" => 96 * 1024,
        "guide" => 600 * 1024,
        // Студия: translate — пачка до 120 строк / 9000 символов (в JSON с экранированием ~40 КБ), хеши — до 900 × 23 Б
        "studio/translate" | "studio/translate/lookup" => 96 * 1024,
        r if r.starts_with("guide/") && r.ends_with("/next") => 200 * 1024,
        "museum" => 410 * 1024,
        // Состав мира для облака: до 8000 файлов с хешами частей (site/lib/cloud/worlds.mjs, MAX_FILES).
        "worlds/sync" => 2560 * 1024,
        // Genesis: правка присылает проект целиком (до 300 КБ данных; модели существ строит сайт)
        "genesis/chat" | "genesis/describe" => 400 * 1024,
        "genesis/projects" => 700 * 1024,
        // Кадр (JPEG до 1,6 МБ) или клип (MP4 до 8 МБ) + постер, в base64 (site/lib/museum-media.mjs).
        "museum/media" => 11_200 * 1024,
        "support/crash-report" => 512 * 1024,
        "invites" | "messages" => 96 * 1024,
        // Часть мира с ПК — 256 КБ в base64; файл настроек сервера — до 64 КБ текста.
        r if r.starts_with("hosting/servers/") && r.split('/').nth(3) == Some("world") && r.split('/').count() == 5 => 400 * 1024,
        r if r.starts_with("hosting/servers/") && r.ends_with("/files") => 96 * 1024,
        // Студия вдвоём: зашифрованный кусок ретранслятора — до 256 КБ base64url; приглашение — рецепт сборки до 64 КБ
        r if r.starts_with("studio-duo/sessions/") && r.ends_with("/signal") => 290 * 1024,
        "studio-duo/sessions" => 96 * 1024,
        // ИИ-строитель: описание + палитра сборки (палитра до 560 000 Б, сайт принимает до 600 000);
        // агент квестов: скелет глав по рецептам (сайт принимает до 200 000).
        "builder/scenes" => 580 * 1024,
        "ai-quests/generate" => 190 * 1024,
        _ => 24 * 1024,
    }
}

/// «Сайт недоступен» с причиной и советом: игрок присылает скриншот в поддержку, и по нему видно, что чинить
/// (04.12, обращение №6: «нет связи», хотя интернет есть — без причины не понять, DNS, антивирус или блокировка).
fn offline_text(error: &reqwest::Error) -> String {
    let code = net::error_code(error);
    let why = match code {
        "DNS" => "не находится адрес playvorda.ru. Перезагрузи роутер или поставь DNS 1.1.1.1 / 8.8.8.8 в настройках сети",
        "TLS" => "защищённое соединение не установилось. Проверь дату и время на ПК; если антивирус проверяет HTTPS (Kaspersky, ESET, Avast, Dr.Web) — добавь VORDA в исключения",
        "ETIMEDOUT" => "сайт не ответил вовремя. Проверь интернет; если включены VPN или прокси — попробуй без них",
        "ECONNREFUSED" => "подключение не прошло. Разреши VORDA в брандмауэре Windows и антивирусе; если не поможет — попробуй через VPN",
        _ => "связь оборвалась. Повтори; если снова — разреши VORDA в антивирусе или отключи VPN/прокси",
    };
    format!("Лаунчер не достучался до playvorda.ru: {why}. Код ошибки: {code}.")
}

fn timeout_for(route: &str) -> Duration {
    match route.split('?').next().unwrap_or_default() {
        "assistant" | "assistant/fix-plan" | "support/crash-report" | "museum/media" | "worlds/sync" => Duration::from_secs(120),
        // ИИ-агент квестов Студии: главы пишутся параллельно, сайт укладывается в 115 с
        "ai-quests/generate" => Duration::from_secs(150),
        _ => Duration::from_secs(20),
    }
}

/// Событие для интерфейса (`vorda:account`).
pub type Notify = Arc<dyn Fn(Option<User>, Option<String>) + Send + Sync>;

struct Shared {
    origin: String,
    file: PathBuf,
    pending_file: PathBuf,
    session: Mutex<Option<Option<Stored>>>,
    client: reqwest::Client,
    device: AtomicU64,
    notify: Mutex<Option<Notify>>,
}

#[derive(Clone)]
pub struct Accounts(Arc<Shared>);

impl Accounts {
    /// `dir` — папка данных нового лаунчера; `origin` — адрес сайта (тест: VORDA_API_ORIGIN=http://127.0.0.1:PORT в отладке).
    pub fn new(dir: PathBuf) -> Self {
        let origin = std::env::var("VORDA_API_ORIGIN")
            .ok()
            .filter(|o| cfg!(debug_assertions) && o.starts_with("http://127.0.0.1:") && !o.ends_with('/'))
            .unwrap_or_else(|| net::SITE.to_string());
        let local = origin != net::SITE;
        let client = reqwest::Client::builder()
            .user_agent(net::USER_AGENT)
            .connect_timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap_or_default();
        Self(Arc::new(Shared {
            file: dir.join(if local { "account-local.bin" } else { "account.bin" }),
            pending_file: dir.join("pending-registration.json"),
            origin,
            session: Mutex::new(None),
            client,
            device: AtomicU64::new(0),
            notify: Mutex::new(None),
        }))
    }

    pub fn set_notify(&self, notify: Notify) {
        if let Ok(mut slot) = self.0.notify.lock() {
            *slot = Some(notify);
        }
    }

    fn emit(&self, user: Option<User>, error: Option<String>) {
        let notify = self.0.notify.lock().ok().and_then(|n| n.clone());
        if let Some(notify) = notify {
            notify(user, error);
        }
    }

    pub fn origin(&self) -> &str {
        &self.0.origin
    }

    fn stored(&self) -> Option<Stored> {
        let mut slot = self.0.session.lock().unwrap_or_else(|e| e.into_inner());
        if slot.is_none() {
            let loaded = credential_store::load(&self.0.file).ok().flatten().and_then(|mut bytes| {
                let stored = serde_json::from_slice::<Stored>(&bytes).ok();
                bytes.fill(0);
                stored.filter(|s| s.origin == self.0.origin && valid_token(&s.token) && valid_nickname(&s.user.nickname))
            });
            *slot = Some(loaded);
        }
        slot.clone().flatten()
    }

    fn store(&self, stored: Option<Stored>) -> Res<()> {
        let mut slot = self.0.session.lock().unwrap_or_else(|e| e.into_inner());
        match &stored {
            Some(s) => credential_store::save(&self.0.file, serde_json::to_vec(s).map_err(|_| "Не удалось подготовить сессию.")?)?,
            None => credential_store::clear(&self.0.file)?,
        }
        *slot = Some(stored);
        Ok(())
    }

    fn clear_if(&self, token: &str) {
        if self.stored().is_some_and(|s| s.token == token) {
            let _ = self.store(None);
            self.emit(None, Some("Сессия VORDA завершена. Войди снова.".into()));
        }
    }

    pub fn token(&self) -> Option<String> {
        self.stored().map(|s| s.token)
    }

    pub fn cached_user(&self) -> Option<User> {
        self.stored().map(|s| s.user)
    }

    /// Запрос к `/api/<route>`. Сеть недоступна → Err; любой HTTP-ответ → Ok с кодом.
    pub async fn request(&self, method: &str, route: &str, body: Option<&Value>, token: Option<&str>) -> Res<(ApiReply, Option<u64>)> {
        let url = format!("{}/api/{route}", self.0.origin);
        let method = reqwest::Method::from_bytes(method.as_bytes()).map_err(|_| "Неверный метод запроса.")?;
        let is_get = method == reqwest::Method::GET;
        let mut request = self.0.client.request(method, url).timeout(timeout_for(route)).header("Accept", "application/json");
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        // Лимиты ИИ «на компьютер» (ИИ-строитель, ИИ-агент квестов): хеши железа, как у старого лаунчера (hw.rs).
        // Не прочиталось — заголовка нет, лимит идёт по сети. На остальные маршруты не ставим — решение владельца.
        if hw::wants(route) {
            if let Some(value) = hw::header(self.0.file.parent()).await {
                request = request.header("X-Vorda-Hw", value);
            }
        }
        // Сайт принимает любой не-GET только с телом JSON (service.mjs: 415 «Требуется JSON.»). Вызов без тела —
        // `{}`: так 05.12 «Зайти» в «Поиске пати» (POST lobbies/:id/join без тела) упиралось в эту ошибку.
        match body {
            Some(body) => request = request.json(body),
            None if !is_get => request = request.json(&json!({})),
            None => {}
        }
        let response = request.send().await.map_err(|e| offline_text(&e))?;
        let status = response.status().as_u16();
        let retry_after = response.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<u64>().ok());
        let bytes = response.bytes().await.map_err(|_| "Ответ сайта VORDA оборвался.".to_string())?;
        if bytes.len() > 8 * 1024 * 1024 {
            return Err("Ответ сайта VORDA слишком большой.".into());
        }
        let data = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({"error": "Сайт VORDA вернул непонятный ответ."}));
        Ok((ApiReply { status, data }, retry_after))
    }

    /// Текущий пользователь. `verify` — сверить с сайтом (без сети — кэш с пометкой offline).
    pub async fn user(&self, verify: bool) -> Res<Option<User>> {
        let Some(known) = self.stored() else { return Ok(None) };
        if !verify {
            return Ok(Some(known.user));
        }
        match self.request("GET", "session", None, Some(&known.token)).await {
            Ok((reply, _)) if reply.status == 401 || (reply.status == 200 && reply.data["authenticated"] == false) => {
                self.clear_if(&known.token);
                Ok(None)
            }
            Ok((reply, _)) if reply.status == 200 => {
                let user = read_user(&reply.data["user"]).filter(|u| u.id == known.user.id).ok_or("Сайт VORDA вернул некорректный профиль.")?;
                if user != known.user && self.stored().is_some_and(|s| s.token == known.token) {
                    self.store(Some(Stored { user: user.clone(), ..known }))?;
                }
                Ok(Some(user))
            }
            _ => Ok(Some(User { offline: true, ..known.user })),
        }
    }

    pub fn pending(&self) -> Option<Pending> {
        util::read_json::<Pending>(&self.0.pending_file, 4096).ok().flatten().filter(|p| valid_pending(&p.pending_id))
    }

    fn auth_error(status: u16, data: &Value, retry_after: Option<u64>) -> Value {
        let (code, action) = match status {
            429 => ("rate-limit", None),
            409 => ("taken", None),
            410 => ("gone", Some("login")),
            426 => ("old-launcher", None),
            502 | 503 => ("mail", Some("resend")),
            s if s >= 500 => ("server", None),
            _ => ("invalid", None),
        };
        let fallback = match code {
            "rate-limit" => "Слишком много попыток. Подожди немного и повтори.",
            "gone" => "Код устарел. Если ты уже подтвердил почту по ссылке из письма — просто войди.",
            "mail" => "Не получилось отправить письмо. Попробуй отправить код ещё раз через минуту.",
            "server" => "Сайт VORDA временно недоступен. Повтори через минуту.",
            _ => "Не получилось войти. Проверь данные.",
        };
        let retry = retry_after.or_else(|| data["retryAfter"].as_u64());
        let mut out = json!({"error": error_text(data, fallback), "code": code});
        if let Some(a) = action {
            out["action"] = json!(a);
        }
        if let Some(r) = retry {
            out["retryAfter"] = json!(r);
        }
        if code == "invalid" && data["error"].as_str().is_some_and(|e| e.contains("арол")) {
            out["action"] = json!("reset-password");
        }
        out
    }

    async fn finish_login(&self, data: &Value) -> Res<Value> {
        let token = data["token"].as_str().filter(|t| valid_token(t)).ok_or("Сайт VORDA не выдал ключ входа.")?;
        let user = read_user(&data["user"]).ok_or("Сайт VORDA не вернул профиль.")?;
        self.store(Some(Stored { origin: self.0.origin.clone(), token: token.into(), user: user.clone() }))?;
        let _ = std::fs::remove_file(&self.0.pending_file);
        self.0.device.fetch_add(1, Ordering::Relaxed);
        self.emit(Some(user.clone()), None);
        Ok(json!({"ok": true, "user": user}))
    }

    pub async fn login(&self, login: &str, password: &str) -> Res<Value> {
        if !short(login, 254) || !short(password, 128) {
            return Ok(json!({"error": "Введи логин и пароль.", "code": "invalid"}));
        }
        let body = json!({"client": "launcher", "login": login.trim(), "password": password});
        match self.request("POST", "auth/login", Some(&body), None).await {
            Err(e) => Ok(json!({"error": e, "code": "network"})),
            Ok((reply, retry)) if reply.status >= 300 => Ok(Self::auth_error(reply.status, &reply.data, retry)),
            Ok((reply, _)) => self.finish_login(&reply.data).await,
        }
    }

    pub async fn register(&self, login: &str, email: &str, password: &str, consent: bool) -> Res<Value> {
        if !consent {
            return Ok(json!({"error": "Нужно согласие на обработку персональных данных (152-ФЗ).", "code": "invalid"}));
        }
        if !valid_nickname(login) {
            return Ok(json!({"error": "Ник: 3–16 латинских букв, цифр или _.", "code": "invalid"}));
        }
        if !short(email, 254) || !email.contains('@') || password.chars().count() < 6 || password.chars().count() > 128 {
            return Ok(json!({"error": "Проверь почту и пароль (не короче 6 символов).", "code": "invalid"}));
        }
        let body = json!({"client": "launcher", "codeFlow": true, "login": login, "email": email.trim(), "password": password, "consent": true});
        match self.request("POST", "auth/register", Some(&body), None).await {
            Err(e) => Ok(json!({"error": e, "code": "network"})),
            Ok((reply, retry)) if reply.status >= 300 => Ok(Self::auth_error(reply.status, &reply.data, retry)),
            Ok((reply, _)) if reply.status == 202 && reply.data["pending"] == true => {
                let id = reply.data["pendingId"].as_str().filter(|v| valid_pending(v)).ok_or("Сайт VORDA вернул неверный код регистрации.")?;
                let resend = reply.data["resendIn"].as_u64().unwrap_or(60).min(3600);
                let mail = reply.data["email"].as_str().filter(|v| short(v, 254)).unwrap_or(email).to_string();
                // Незаконченная регистрация переживает перезапуск (старый лаунчер держал её только в памяти).
                let pending = Pending { pending_id: id.into(), email: mail.clone(), login: login.into(), resend_at: util::time_ms() + resend * 1000 };
                let _ = util::write_json(&self.0.pending_file, &pending);
                Ok(json!({"pending": true, "pendingId": id, "email": mail, "resendIn": resend}))
            }
            Ok((reply, _)) => self.finish_login(&reply.data).await,
        }
    }

    pub async fn confirm(&self, pending_id: &str, code: &str) -> Res<Value> {
        let code = code.trim();
        if !valid_pending(pending_id) || !short(code, 12) {
            return Ok(json!({"error": "Введи код из письма.", "code": "invalid"}));
        }
        let body = json!({"client": "launcher", "pendingId": pending_id, "code": code});
        match self.request("POST", "auth/register-confirm", Some(&body), None).await {
            Err(e) => Ok(json!({"error": e, "code": "network"})),
            Ok((reply, retry)) if reply.status >= 300 => {
                if reply.status == 410 {
                    let _ = std::fs::remove_file(&self.0.pending_file);
                }
                Ok(Self::auth_error(reply.status, &reply.data, retry))
            }
            Ok((reply, _)) => self.finish_login(&reply.data).await,
        }
    }

    pub async fn resend(&self, pending_id: &str) -> Res<Value> {
        if !valid_pending(pending_id) {
            return Ok(json!({"error": "Начни регистрацию заново.", "code": "gone"}));
        }
        let body = json!({"client": "launcher", "pendingId": pending_id});
        match self.request("POST", "auth/register-resend", Some(&body), None).await {
            Err(e) => Ok(json!({"error": e, "code": "network"})),
            Ok((reply, retry)) if reply.status >= 300 => Ok(Self::auth_error(reply.status, &reply.data, retry)),
            Ok((reply, _)) => {
                let resend = reply.data["resendIn"].as_u64().unwrap_or(60).min(3600);
                if let Some(mut p) = self.pending().filter(|p| p.pending_id == pending_id) {
                    p.resend_at = util::time_ms() + resend * 1000;
                    let _ = util::write_json(&self.0.pending_file, &p);
                }
                Ok(json!({"ok": true, "resendIn": resend}))
            }
        }
    }

    /// «Войти через сайт»: код устройства. Опрос — раз в ≥ 5 с, при 429 — пауза по Retry-After (не меньше 15 с).
    pub async fn device_start(&self) -> Res<Value> {
        let (reply, _) = self.request("POST", "device/start", Some(&json!({})), None).await?;
        if reply.status != 201 && reply.status != 200 {
            return Err(error_text(&reply.data, "Сайт VORDA не выдал код входа. Повтори позже."));
        }
        let code = reply.data["code"].as_str().filter(|c| c.len() <= 16 && c.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')).ok_or("Сайт VORDA выдал неверный код.")?.to_string();
        let device = reply.data["device"].as_str().filter(|d| d.len() <= 120).ok_or("Сайт VORDA выдал неверный код.")?.to_string();
        let expires = reply.data["expiresAt"].as_str().and_then(util::ms_from_iso).unwrap_or(util::time_ms() + 600_000);
        let interval = reply.data["interval"].as_u64().unwrap_or(5).clamp(5, 60);
        // 04.12: /designs/night.html убрали с сайта 29.11 — страница входа по коду теперь /link (хеш не уходит на сервер и в логи).
        let url = format!("{}/link#{code}", self.0.origin);
        let generation = self.0.device.fetch_add(1, Ordering::Relaxed) + 1;
        let this = self.clone();
        tauri::async_runtime::spawn(async move {
            let mut wait = interval;
            while util::time_ms() < expires {
                tokio::time::sleep(Duration::from_secs(wait)).await;
                if this.0.device.load(Ordering::Relaxed) != generation {
                    return;
                }
                match this.request("POST", "device/poll", Some(&json!({"device": device})), None).await {
                    Ok((reply, _)) if reply.data["status"] == "approved" => {
                        if this.0.device.load(Ordering::Relaxed) == generation {
                            if let Err(e) = this.finish_login(&reply.data).await {
                                this.emit(None, Some(e));
                            }
                        }
                        return;
                    }
                    Ok((reply, retry)) if reply.status == 429 => wait = retry.unwrap_or(30).clamp(15, 300),
                    Ok((reply, _)) if reply.status >= 400 => {
                        this.emit(None, Some(error_text(&reply.data, "Код устарел. Начни вход заново.")));
                        return;
                    }
                    Ok(_) => wait = interval,
                    Err(_) => wait = (wait * 2).min(60), // сеть пропала — опрашиваем реже
                }
            }
            if this.0.device.load(Ordering::Relaxed) == generation {
                this.emit(None, Some("Код устарел. Начни вход заново.".into()));
            }
        });
        let _ = crate::system::open_external(&url);
        Ok(json!({"code": code, "url": url, "expiresAt": util::iso_from_ms(expires), "interval": interval}))
    }

    pub fn device_cancel(&self) {
        self.0.device.fetch_add(1, Ordering::Relaxed);
    }

    pub async fn logout(&self) -> Res<()> {
        self.device_cancel();
        let token = self.token();
        self.store(None)?;
        if let Some(token) = token {
            let _ = self.request("POST", "device/logout", Some(&json!({})), Some(&token)).await;
        }
        self.emit(None, None);
        Ok(())
    }

    /// Запрос интерфейса (белый список маршрутов).
    pub async fn api(&self, method: &str, route: &str, body: Option<Value>) -> Res<ApiReply> {
        if !matches!(method, "GET" | "POST" | "PUT" | "DELETE") || !route_allowed(method, route) {
            return Ok(error_reply(403, "Эта функция недоступна из лаунчера."));
        }
        if body.as_ref().is_some_and(|b| !b.is_object() || b.to_string().len() > body_limit(route)) {
            return Ok(error_reply(400, "Проверь размер и формат сообщения."));
        }
        if route == "support/status" {
            return Ok(self.request(method, route, None, None).await.map(|r| r.0).unwrap_or_else(|e| error_reply(503, &e)));
        }
        let Some(known) = self.stored() else {
            return Ok(if route == "session" { ApiReply { status: 200, data: json!({"authenticated": false}) } } else { error_reply(401, NOT_SIGNED_IN) });
        };
        let reply = match self.request(method, route, body.as_ref(), Some(&known.token)).await {
            Ok((reply, _)) => reply,
            Err(e) => return Ok(error_reply(503, &e)),
        };
        if reply.status == 401 {
            self.clear_if(&known.token);
        }
        Ok(reply)
    }

    /// GET к прокси сайта (CurseForge) от имени игрока; ошибка — человеческим текстом.
    pub async fn site_get(&self, route: &str) -> Res<Value> {
        let token = self.token().ok_or("Войди в аккаунт VORDA, чтобы скачивать сборки CurseForge.")?;
        for attempt in 0..3u64 {
            let (reply, retry) = self.request("GET", route, None, Some(&token)).await?;
            match reply.status {
                200 => return Ok(reply.data),
                401 => {
                    self.clear_if(&token);
                    return Err(NOT_SIGNED_IN.into());
                }
                429 | 502 | 503 if attempt < 2 => {
                    tokio::time::sleep(Duration::from_secs(retry.unwrap_or(3 * (attempt + 1)).min(20))).await;
                }
                status => return Err(error_text(&reply.data, &format!("Сайт VORDA не ответил на запрос каталога (HTTP {status})."))),
            }
        }
        Err("Сайт VORDA перегружен. Повтори через минуту.".into())
    }

    /// Для VORDA Link (вызывается из обычного потока, не из async): POST link/ticket.
    pub fn link_ticket_blocking(&self, user_id: &str, nickname: &str) -> Result<Value, (&'static str, String)> {
        let account = || ("account", NOT_SIGNED_IN.to_string());
        let known = self.stored().filter(|s| s.user.id == user_id && s.user.nickname == nickname).ok_or_else(account)?;
        let client = reqwest::blocking::Client::builder()
            .user_agent(net::USER_AGENT)
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| ("ticket", net::OFFLINE.to_string()))?;
        let response = client
            .post(format!("{}/api/link/ticket", self.0.origin))
            .bearer_auth(&known.token)
            .json(&json!({}))
            .send()
            .map_err(|_| ("ticket", "Сайт VORDA недоступен.".to_string()))?;
        let status = response.status().as_u16();
        let data: Value = response.json().unwrap_or_default();
        if status == 401 {
            self.clear_if(&known.token);
            return Err(account());
        }
        if status != 200 {
            return Err(("ticket", error_text(&data, "Сайт VORDA не выдал пропуск для VORDA Link.")));
        }
        Ok(data)
    }

    /// Ники принятых друзей для VORDA Link (вызывается из обычного потока): недавно бывшие в сети — первыми, до 12.
    pub fn link_friends_blocking(&self) -> Vec<String> {
        let Some(known) = self.stored() else { return Vec::new() };
        let Ok(client) = reqwest::blocking::Client::builder()
            .user_agent(net::USER_AGENT)
            .timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .build()
        else {
            return Vec::new();
        };
        let get = |route: &str| -> Option<Value> {
            let response = client.get(format!("{}/api/{route}", self.0.origin)).bearer_auth(&known.token).send().ok()?;
            (response.status().as_u16() == 200).then(|| response.json::<Value>().ok()).flatten()
        };
        let friends = get("friends").map(|data| link_friend_nicks(&data)).unwrap_or_default();
        // 01.12 («Поиск пати»): и участники моего лобби — они не обязательно друзья, а без пропуска мод выкидывал их
        // с «Этот мир открыт только для приглашённых друзей». Лобби — первыми (в файле до 24 ников).
        let valid_id = |id: &&str| (1..=60).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b));
        let lobby = get("lobbies")
            .and_then(|data| data["mine"].as_str().filter(valid_id).map(str::to_string))
            .and_then(|id| get(&format!("lobbies/{id}")))
            .map(|data| link_lobby_nicks(&data, &known.user.id))
            .unwrap_or_default();
        let mut out = lobby;
        for nick in friends {
            if !out.iter().any(|n| n.eq_ignore_ascii_case(&nick)) {
                out.push(nick);
            }
        }
        out
    }

    /// POST от имени вошедшего игрока из обычного потока (не из async), тело `{}`. `true` — сайт принял (2xx).
    /// Только маршруты белого списка. Нет входа или сети — `false`, вызывающий повторит позже.
    pub fn post_blocking(&self, route: &str) -> bool {
        if !route_allowed("POST", route) {
            return false;
        }
        let Some(known) = self.stored() else { return false };
        let Ok(client) = reqwest::blocking::Client::builder()
            .user_agent(net::USER_AGENT)
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .build()
        else {
            return false;
        };
        let Ok(response) = client.post(format!("{}/api/{route}", self.0.origin)).bearer_auth(&known.token).json(&json!({})).send() else {
            return false;
        };
        let status = response.status().as_u16();
        if status == 401 {
            self.clear_if(&known.token);
        }
        (200..300).contains(&status)
    }

    pub fn is_current_player(&self, user_id: &str, nickname: &str) -> bool {
        self.stored().is_some_and(|s| s.user.id == user_id && s.user.nickname == nickname)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whitelist_covers_friends_and_blocks_the_rest() {
        for (m, r) in [
            ("GET", "friends"), ("POST", "presence"), ("GET", "messages/u_123"), ("POST", "lobbies/abc-1/join"),
            ("GET", "calls/ice"), ("POST", "safety/reports"), ("POST", "cosmetics/buy"), ("GET", "profile/Steve"),
            ("POST", "quests/claim"), ("GET", "streak"), ("POST", "support/crash-report"), ("POST", "assistant"),
            ("GET", "bugs/mine"), ("GET", "cf/mod/285109"), ("GET", "mr/project/AANobbMI"), ("GET", "cf/search?q=create&kind=modpack"),
            ("POST", "quests/start"), ("POST", "quests/progress"), ("GET", "challenges"), ("POST", "challenges/ticket"),
            ("GET", "challenges/leaderboard?id=one-block"), ("GET", "challenges/attempts/ca_0123456789abcdefghijkl"), ("POST", "game/session"),
            ("GET", "pass"), ("POST", "pass/claim"), ("POST", "pass/claim-all"), ("GET", "bundles"), ("POST", "bundles/buy"),
            ("GET", "gifts"), ("POST", "gifts"), ("POST", "support/refund"), ("GET", "perks"), ("POST", "perks/monthly"),
            ("GET", "duo"), ("POST", "duo/invite"), ("POST", "duo/answer"), ("POST", "duo/claim"), ("GET", "trials"),
            ("GET", "creators"), ("POST", "creators"), ("GET", "creators/terms"), ("POST", "creators/videos"), ("DELETE", "creators/videos/v_abc123"),
            ("POST", "creators/payouts"), ("DELETE", "creators/payouts/p_abc123"),
            ("GET", "builder/status"), ("GET", "builder/scenes"), ("POST", "builder/scenes"), ("GET", "builder/scenes/bs_Xk3abc"),
            ("DELETE", "builder/scenes/bs_Xk3abc"), ("GET", "builder/scenes/bs_Xk3abc/file"), ("GET", "ai-quests/status"), ("POST", "ai-quests/generate"),
        ] {
            assert!(route_allowed(m, r), "{m} {r}");
        }
        for (m, r) in [
            ("GET", "admin/support"), ("POST", "auth/login"), ("GET", "../admin"), ("GET", "friends/../admin"),
            ("POST", "cf/search"), ("GET", "cf/mod/abc"), ("GET", "lobbies/x/join"), ("PATCH", "friends"),
            ("GET", "device/poll"), ("GET", "session?x=<script>"), ("GET", "link/ticket"),
            // Аудит безопасности п. 11: %-кодированный обход пути.
            ("POST", "lobbies/%2e%2e/join"), ("GET", "profile/a%2Fb"), ("GET", "profile/%5c"), ("GET", "profile/%zz"),
            ("POST", "payments/abc"), ("GET", "assistant/fix-plan"), ("GET", "pass/claim"), ("GET", "support/refund"), ("POST", "gifts/x"), ("POST", "perks"),
            ("POST", "trials/attempt"), ("POST", "trials/finish"), ("POST", "duo/signal"), ("POST", "trials/settle"), ("GET", "duo/invite"),
            ("PUT", "growth/creators/u1"), ("GET", "growth/creators"), ("POST", "creators/terms"), ("GET", "creators/videos"), ("PUT", "creators/payouts/p1"),
            ("GET", "builder/worker/claim"), ("POST", "builder/worker/finish"), ("GET", "builder/files/x"), ("GET", "builder/admin"),
            ("POST", "builder/status"), ("POST", "builder/scenes/x/file"), ("GET", "ai-quests/generate"), ("POST", "ai-quests/status"),
        ] {
            assert!(!route_allowed(m, r), "{m} {r}");
        }
        for (m, r) in [("GET", "payments/9b2f6c1e-1d2a-4c55-9a0e-0d6f1f8b2a11"), ("POST", "assistant/fix-plan"), ("PUT", "profile/avatar"), ("GET", "profile/%D0%A1%D1%82%D0%B8%D0%B2")] {
            assert!(route_allowed(m, r), "{m} {r}");
        }
        assert_eq!(body_limit("assistant/fix-plan"), 400 * 1024);
        assert_eq!(body_limit("profile/avatar"), 320 * 1024);
        assert_eq!(body_limit("profile/banner"), 1100 * 1024);
        assert!(route_allowed("PUT", "profile/banner") && route_allowed("DELETE", "profile/banner"));
        assert!(route_allowed("POST", "invite-links") && route_allowed("GET", "invite-links/Kx7Pq2mWa9") && route_allowed("POST", "invite-links/Kx7Pq2mWa9/redeem"));
        assert!(!route_allowed("GET", "invite-links/Kx7Pq2mWa0") && !route_allowed("GET", "invite-links/short") && !route_allowed("GET", "invite-links/Kx7Pq2mWa9/redeem"));
        assert!(route_allowed("DELETE", "invite-links/Kx7Pq2mWa9") && !route_allowed("PUT", "invite-links/Kx7Pq2mWa9") && !route_allowed("DELETE", "invite-links"));
        assert!(!route_allowed("GET", "invite-links/..%2Ffriends"));
        assert!(route_allowed("GET", "presence/u_123") && !route_allowed("POST", "presence/u_123"));
        assert!(route_allowed("GET", "cosmetics/rights") && !route_allowed("POST", "cosmetics/rights"));
        assert_eq!(body_limit("invite-links"), 96 * 1024);
        assert!(route_allowed("POST", "invite-links/handoff") && !route_allowed("GET", "invite-links/handoff") && !route_allowed("DELETE", "invite-links/handoff"));
        assert!(route_allowed("POST", "invite-links/Kx7Pq2mWa9/wait") && route_allowed("DELETE", "invite-links/Kx7Pq2mWa9/wait"));
        assert!(!route_allowed("GET", "invite-links/Kx7Pq2mWa9/wait") && !route_allowed("POST", "invite-links/short/wait") && !route_allowed("POST", "invite-links/handoff/wait"));
        let key = "a".repeat(64);
        assert!(route_allowed("POST", "guide") && route_allowed("GET", &format!("guide/{key}")) && route_allowed("POST", &format!("guide/{key}/next")));
        assert!(!route_allowed("GET", "guide") && !route_allowed("GET", "guide/xyz"));
        assert_eq!(body_limit("guide"), 600 * 1024);
        assert_eq!(body_limit(&format!("guide/{key}/next")), 200 * 1024);
        // Студия: translate
        assert!(route_allowed("POST", "studio/translate") && route_allowed("POST", "studio/translate/lookup") && route_allowed("GET", "studio/translate/quota"));
        assert!(!route_allowed("GET", "studio/translate") && !route_allowed("POST", "studio/translate/quota") && !route_allowed("POST", "studio/translate/all"));
        assert_eq!(body_limit("studio/translate"), 96 * 1024);
        // Студия вдвоём
        let duo = "9b2f6c1e-1d2a-4c55-9a0e-0d6f1f8b2a11";
        assert!(route_allowed("GET", "studio-duo/inbox") && route_allowed("POST", "studio-duo/sessions"));
        assert!(route_allowed("GET", &format!("studio-duo/sessions/{duo}")) && route_allowed("DELETE", &format!("studio-duo/sessions/{duo}")));
        assert!(route_allowed("POST", &format!("studio-duo/sessions/{duo}/signal")) && route_allowed("POST", &format!("studio-duo/sessions/{duo}/poll")));
        assert!(!route_allowed("POST", "studio-duo/inbox") && !route_allowed("GET", "studio-duo/sessions") && !route_allowed("POST", "studio-duo/sessions/short/poll"));
        assert!(!route_allowed("GET", &format!("studio-duo/sessions/{duo}/poll")) && !route_allowed("POST", &format!("studio-duo/sessions/{duo}/other")));
        assert_eq!(body_limit(&format!("studio-duo/sessions/{duo}/signal")), 290 * 1024);
        assert_eq!(body_limit(&format!("studio-duo/sessions/{duo}/poll")), 24 * 1024);
        assert!(route_allowed("POST", "link/join") && !route_allowed("GET", "link/join"));
        assert!(route_allowed("GET", "feed?kind=clip&limit=20&before=2026-12-04T10%3A00%3A00.000Z") && route_allowed("POST", "feed/react"));
        assert!(route_allowed("POST", "invites/ask") && route_allowed("DELETE", "invites/ask") && !route_allowed("GET", "invites/ask"));
        assert!(!route_allowed("POST", "feed") && !route_allowed("GET", "feed/react") && !route_allowed("GET", "feed/x"));
        assert!(route_allowed("GET", "friends/cards") && route_allowed("GET", "profile/card/u_123") && !route_allowed("POST", "profile/card/u_123"));
        assert!(route_allowed("GET", "profile/comments/Lisa_fox?before=2026-12-06T10%3A00%3A00.000Z") && route_allowed("POST", "profile/comments/Lisa_fox"));
        assert!(route_allowed("DELETE", "profile/comments/Lisa_fox/9b2f6c1e-1d2a") && !route_allowed("GET", "profile/comments/Lisa_fox/9b2f6c1e-1d2a"));
        // Ателье: игроку — лента, отправка, свои, покупка; модерация и журнал продаж — нет
        assert!(route_allowed("GET", "atelier?sort=week&kind=cape&offset=24") && route_allowed("POST", "atelier") && route_allowed("GET", "atelier/owned"));
        assert!(route_allowed("POST", "atelier/a1b2c3d4e5/buy") && route_allowed("POST", "atelier/a1b2c3d4e5/like"));
        assert!(!route_allowed("POST", "atelier/a1b2c3d4e5/moderate") && !route_allowed("GET", "atelier/admin") && !route_allowed("GET", "atelier/admin/sales"));
        assert!(!route_allowed("POST", "atelier/zz/buy") && !route_allowed("GET", "atelier/a1b2c3d4e5/buy") && !route_allowed("DELETE", "atelier"));
        let friends = serde_json::json!({"items": [
            {"nickname": "Old_one", "status": "accepted", "last_seen": "2026-11-01T00:00:00Z"},
            {"nickname": "Fresh", "mc_name": "FreshMC", "status": "accepted", "last_seen": "2026-11-19T00:00:00Z"},
            {"nickname": "Waiting", "status": "pending", "last_seen": "2026-11-19T00:00:00Z"},
            {"nickname": "Кирилл", "status": "accepted"}, {"nickname": "ab", "status": "accepted"}
        ]});
        assert_eq!(link_friend_nicks(&friends), vec!["Fresh".to_string(), "FreshMC".to_string(), "Old_one".to_string()]);
    }

    #[test]
    fn party_lobby_members_get_link_pass() {
        // 01.12: участники лобби «Поиска пати» — в пропуск VORDA Link (кроме самого хозяина и плохих ников)
        let lobby = serde_json::json!({"lobby": {"members": [
            {"id": "me", "nickname": "HostNick"},
            {"id": "u1", "nickname": "Stranger_1", "mc_name": "StrangerMC"},
            {"id": "u2", "nickname": "Кирилл"},
            {"id": "u3", "nickname": "stranger_1"}
        ]}});
        assert_eq!(link_lobby_nicks(&lobby, "me"), vec!["Stranger_1".to_string(), "StrangerMC".to_string()]);
        assert!(link_lobby_nicks(&serde_json::json!({"error": "Лобби уже закрыто."}), "me").is_empty());
        assert!(route_allowed("GET", "lobbies/AbC-12_x") && route_allowed("POST", "lobbies/AbC-12_x/beat"));
    }

    #[test]
    fn genesis_routes() {
        let id = "AbCdEfGhIjKlMnOpQrStUv";
        for (m, r) in [
            ("GET", "genesis/quota".to_string()), ("POST", "genesis/chat".into()), ("POST", "genesis/describe".into()), ("GET", "genesis/projects".into()),
            ("POST", "genesis/projects".into()), ("GET", format!("genesis/projects/{id}")), ("DELETE", format!("genesis/projects/{id}")),
            ("POST", format!("genesis/projects/{id}/publish")), ("POST", format!("genesis/projects/{id}/install")), ("DELETE", format!("genesis/projects/{id}/like")),
            ("GET", "genesis/catalog?sort=top&genre=horror&q=%D0%B4".into()), ("GET", format!("genesis/projects/{id}?invite=ABCD1234")),
        ] {
            assert!(route_allowed(m, &r), "{m} {r}");
        }
        for (m, r) in [
            ("GET", "genesis/chat".to_string()), ("PUT", "genesis/projects".into()), ("GET", "genesis/projects/short".into()), ("POST", format!("genesis/projects/{id}")),
            ("GET", format!("genesis/projects/{id}/install")), ("POST", format!("genesis/projects/{id}/secret")), ("GET", "genesis/projects/..%2Fadmin".into()),
        ] {
            assert!(!route_allowed(m, &r), "{m} {r}");
        }
        assert_eq!(body_limit("genesis/chat"), 400 * 1024);
        assert_eq!(body_limit("genesis/projects"), 700 * 1024);
    }

    #[test]
    fn tokens_and_users() {
        assert!(valid_token(&format!("vt_{}", "a".repeat(43))));
        assert!(!valid_token("vt_short"));
        assert!(!valid_token(&format!("xx_{}", "a".repeat(43))));
        assert!(read_user(&json!({"id": "u1", "nickname": "Steve"})).is_some());
        assert!(read_user(&json!({"id": "u1", "nickname": "S"})).is_none());
    }

    #[test]
    fn offline_error_names_the_reason() {
        // Закрытый порт на этом ПК — отказ в подключении, как у игрока с брандмауэром.
        let error = reqwest::blocking::Client::new().get("http://127.0.0.1:9/").timeout(Duration::from_secs(5)).send().unwrap_err();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let async_error = rt.block_on(async { reqwest::Client::new().get("http://127.0.0.1:9/").timeout(Duration::from_secs(5)).send().await.unwrap_err() });
        for e in [error, async_error] {
            let text = offline_text(&e);
            assert!(text.starts_with("Лаунчер не достучался до playvorda.ru: "), "{text}");
            assert!(text.contains("Код ошибки: ECONNREFUSED") || text.contains("Код ошибки: ETIMEDOUT"), "{text}");
        }
    }

    #[test]
    fn auth_errors_explain_what_to_do() {
        let gone = Accounts::auth_error(410, &json!({}), None);
        assert_eq!(gone["code"], "gone");
        assert_eq!(gone["action"], "login");
        let rate = Accounts::auth_error(429, &json!({"error": "Подожди"}), Some(900));
        assert_eq!(rate["retryAfter"], 900);
        assert_eq!(Accounts::auth_error(426, &json!({}), None)["code"], "old-launcher");
    }

    #[test]
    fn pending_registration_survives_restart() {
        let dir = tempfile::tempdir().unwrap();
        let accounts = Accounts::new(dir.path().to_path_buf());
        assert!(accounts.pending().is_none());
        let p = Pending { pending_id: "0123456789abcdef".into(), email: "a@b.c".into(), login: "Steve".into(), resend_at: 1 };
        util::write_json(&dir.path().join("pending-registration.json"), &p).unwrap();
        assert_eq!(Accounts::new(dir.path().to_path_buf()).pending().unwrap().login, "Steve");
        assert!(accounts.cached_user().is_none());
    }
}
