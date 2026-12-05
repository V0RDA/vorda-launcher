//! Анонимная статистика и воронка новых игроков (docs/handoff/funnel.md, сайт: lib/analytics.mjs, lib/funnel.mjs).
//!
//! Только при включённой «Анонимной статистике» (Настройки → Аккаунт → Приватность). В `usage.json` папки приложения:
//! * случайный номер установки `i_…` (22 знака из системного генератора) — не связан ни с аккаунтом, ни с компьютером;
//! * день первого запуска, источник из установщика (`install-source.json`: tiktok, search, invite…);
//! * дни шагов: вход, первая сборка, «Играть», меню, мир; в какие дни 1–7 после первого лаунчер открывали;
//! * причины неудач по шагам (вылет, ошибка установки, «нет связи», Java…) — накопительно;
//! * счётчики дня, как у лаунчеров 1.x: открытия, установки сборок, запуски и вылеты игры.
//!
//! Отправка — `POST https://playvorda.ru/api/usage` без токена входа (сайт отклоняет отчёт с токеном), не чаще раза в
//! 20 с; не ушло — останется до следующего раза. Ни ников, ни названий сборок, ни путей, ни текста ошибок не уходит.
use crate::util;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

pub const FILE: &str = "usage.json";
/// Метку источника кладёт установщик (installer/src/source.rs) в папку конфигурации.
pub const SOURCE_FILE: &str = "install-source.json";
pub const STEPS: &[&str] = &["signin", "pack", "play", "menu", "world"];
pub const REASONS: &[&str] = &["crash", "install", "offline", "java", "opengl", "mods", "account", "hang", "canceled", "other"];
pub const SOURCES: &[&str] = &["tiktok", "search", "invite", "youtube", "telegram", "vk", "discord", "direct", "other"];
const COUNTERS: &[&str] = &["launcher_open", "pack_install", "game_start", "game_crash"];
/// Номер установки шлём, пока сайт его принимает (120 дней от первого запуска).
const INSTALL_DAYS: i64 = 120;
const SEND_DELAY_MS: u64 = 20_000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct State {
    pub schema: u32,
    pub id: String,
    pub first: String,
    pub src: Option<String>,
    pub steps: BTreeMap<String, String>,
    pub seen: BTreeSet<u8>,
    pub fails: BTreeMap<String, u32>,
    /// День счётчиков `counts` (МСК); прошлый неотправленный день — в `old`.
    pub day: String,
    pub counts: BTreeMap<String, u32>,
    pub old: Option<(String, BTreeMap<String, u32>)>,
    /// День, за который уже ушло «лаунчер был активен».
    pub active_sent: String,
    /// Есть ли что отправить по воронке.
    pub dirty: bool,
    /// Докуда дошёл текущий запуск игры: play → menu → world (вылет записывается на этот шаг).
    #[serde(skip)]
    pub stage: Option<String>,
}

/// День по Москве: «2026-12-05» (так считает сайт).
pub fn msk_day(ms: u64) -> String {
    util::iso_from_ms(ms + 3 * 3_600_000)[..10].to_string()
}

fn day_number(day: &str) -> Option<i64> {
    util::ms_from_iso(&format!("{day}T00:00:00.000Z")).map(|ms| (ms / 86_400_000) as i64)
}

fn new_id(random: &mut dyn FnMut(&mut [u8]) -> bool) -> Option<String> {
    let mut bytes = [0u8; 16];
    if !random(&mut bytes) {
        return None;
    }
    const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    // 22 знака по 6 бит (последний — 2 бита): 128 бит.
    let mut bits = u128::from_le_bytes(bytes);
    let mut out = String::from("i_");
    for _ in 0..22 {
        out.push(ABC[(bits & 63) as usize] as char);
        bits >>= 6;
    }
    Some(out)
}

impl State {
    /// Новая установка или прочитанная; источник — из метки установщика, если её ещё нет.
    pub fn open(mut self, today: &str, src: Option<&str>, random: &mut dyn FnMut(&mut [u8]) -> bool) -> Self {
        if self.id.is_empty() || self.first.len() != 10 || day_number(&self.first).is_none() {
            self = State { schema: 1, id: new_id(random).unwrap_or_default(), first: today.to_string(), day: today.to_string(), ..State::default() };
        }
        if self.src.is_none() {
            self.src = src.filter(|s| SOURCES.contains(s)).map(str::to_owned);
        }
        self.roll(today);
        if let (Some(a), Some(b)) = (day_number(&self.first), day_number(today)) {
            if (1..=7).contains(&(b - a)) {
                self.seen.insert((b - a) as u8);
            }
        }
        self.count("launcher_open", today);
        self.dirty = true;
        self
    }

    /// Новый день: прошлые счётчики откладываются для отдельного отчёта.
    fn roll(&mut self, today: &str) {
        if self.day == today {
            return;
        }
        if !self.counts.is_empty() && !self.day.is_empty() {
            self.old = Some((self.day.clone(), std::mem::take(&mut self.counts)));
        }
        self.counts.clear();
        self.day = today.to_string();
    }

    pub fn count(&mut self, metric: &str, today: &str) {
        if !COUNTERS.contains(&metric) {
            return;
        }
        self.roll(today);
        let n = self.counts.entry(metric.to_string()).or_insert(0);
        *n = (*n + 1).min(500);
    }

    /// Шаг пройден (первый раз — запоминаем день).
    pub fn mark(&mut self, step: &str, today: &str) {
        if !STEPS.contains(&step) {
            return;
        }
        if !self.steps.contains_key(step) {
            self.steps.insert(step.to_string(), today.to_string());
            self.dirty = true;
        }
        if matches!(step, "play" | "menu" | "world") {
            self.stage = Some(step.to_string());
        }
    }

    pub fn fail(&mut self, step: &str, reason: &str) {
        if !STEPS.contains(&step) || !REASONS.contains(&reason) {
            return;
        }
        let n = self.fails.entry(format!("{step}:{reason}")).or_insert(0);
        *n = (*n + 1).min(1000);
        self.dirty = true;
    }

    fn install_block(&self, day: &str) -> Option<Value> {
        let (a, b) = (day_number(&self.first)?, day_number(day)?);
        if self.id.is_empty() || !(0..=INSTALL_DAYS).contains(&(b - a)) {
            return None;
        }
        let fails: BTreeMap<_, _> = self.fails.iter().take(20).collect();
        Some(json!({"id": self.id, "first": self.first, "src": self.src, "steps": self.steps, "seen": self.seen, "fails": fails}))
    }

    /// Отчёты к отправке: за прошлый день (только счётчики) и за сегодня (счётчики, «активен», воронка).
    pub fn reports(&self, today: &str, version: &str, os: &str) -> Vec<Value> {
        let mut out = Vec::new();
        if let Some((day, counts)) = &self.old {
            out.push(json!({"day": day, "version": version, "os": os, "counts": counts}));
        }
        let active = self.active_sent != today;
        let install = if self.dirty || active { self.install_block(today) } else { None };
        if active || !self.counts.is_empty() || install.is_some() {
            let mut r = json!({"day": today, "version": version, "os": os, "counts": self.counts});
            if active {
                r["active"] = json!(true);
            }
            if let Some(i) = install {
                r["install"] = i;
            }
            out.push(r);
        }
        out
    }

    /// Ушло: счётчики обнуляются, «активен» за сегодня отмечен.
    pub fn sent(&mut self, today: &str, sent_counts: &BTreeMap<String, u32>) {
        self.old = None;
        for (k, n) in sent_counts {
            if let Some(v) = self.counts.get_mut(k) {
                *v = v.saturating_sub(*n);
            }
        }
        self.counts.retain(|_, v| *v > 0);
        self.active_sent = today.to_string();
        self.dirty = false;
    }
}

/// Причина неудачи по событию ядра: сбой сети (DNS, TLS, таймаут, отказ, обрыв, 5xx) — «нет связи».
pub fn net_reason(code: Option<&str>) -> &'static str {
    match code.unwrap_or("") {
        "DNS" | "TLS" | "ETIMEDOUT" | "ECONNREFUSED" | "ECONNRESET" | "ECONNABORTED" | "OFFLINE" => "offline",
        c if c.starts_with("HTTP_5") => "offline",
        _ => "install",
    }
}

/// Что событие интерфейсу значит для воронки: (шаг, причина) или шаг пройден. Чистая функция для тестов.
#[derive(Debug, PartialEq)]
pub enum Effect {
    Mark(&'static str),
    Fail(&'static str, &'static str),
    Count(&'static str),
}

pub fn effects(event: &str, v: &Value, stage: Option<&str>) -> Vec<Effect> {
    use Effect::*;
    match event {
        "vorda:account" if v["user"].is_object() => vec![Mark("signin")],
        "vorda:install-done" => {
            if v["ok"] == true {
                vec![Mark("pack"), Count("pack_install")]
            } else if v["canceled"] == true {
                vec![Fail("pack", "canceled")]
            } else {
                vec![Fail("pack", net_reason(v["failure"]["code"].as_str()))]
            }
        }
        "vorda:game" if v["dryRun"].is_null() => match v["phase"].as_str().unwrap_or("") {
            "verify" => vec![Mark("play"), Count("game_start")],
            "failed" => {
                let reason = match v["reason"].as_str().unwrap_or("other") {
                    "canceled" => "canceled",
                    "mods" => "mods",
                    "java" => "java",
                    "opengl" => "opengl",
                    "account" => "account",
                    "download" => net_reason(v["failure"]["code"].as_str()),
                    _ => "other",
                };
                vec![Fail("play", reason)]
            }
            "closed" => {
                let at = match stage {
                    Some("world") => "world",
                    Some("menu") => "menu",
                    _ => "play",
                };
                if v["crash"].is_object() {
                    vec![Fail(at, "crash"), Count("game_crash")]
                } else if at == "play" {
                    // Закрылась до главного меню без краша: зависла на загрузке или игрок не дождался.
                    vec![Fail("play", "hang")]
                } else {
                    vec![]
                }
            }
            _ => vec![],
        },
        _ => vec![],
    }
}

// ---------- глобальное состояние ----------

struct Usage {
    path: PathBuf,
    state: Mutex<State>,
    enabled: AtomicBool,
    pending: AtomicBool,
    version: String,
}

static USAGE: OnceLock<Usage> = OnceLock::new();

fn today() -> String {
    msk_day(util::time_ms())
}

/// Система одним словом из белого списка сайта: win11, win10, win8, win7, windows, linux.
pub fn os_word(name: &str) -> &'static str {
    let n = name.to_ascii_lowercase();
    if cfg!(target_os = "linux") || n.contains("linux") {
        return "linux";
    }
    for (needle, word) in [("windows 11", "win11"), ("windows 10", "win10"), ("windows 8", "win8"), ("windows 7", "win7")] {
        if n.contains(needle) {
            return word;
        }
    }
    "windows"
}

fn os_name() -> &'static str {
    static OS: OnceLock<&'static str> = OnceLock::new();
    OS.get_or_init(|| os_word(&crate::system::info().os))
}

#[cfg(windows)]
fn fill(buf: &mut [u8]) -> bool {
    crate::game_bridge::fill_random(buf).is_ok()
}
#[cfg(not(windows))]
fn fill(buf: &mut [u8]) -> bool {
    use std::io::Read;
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(buf)).is_ok()
}

/// При старте лаунчера. Выключенная статистика — ничего не пишем и не шлём (файла нет — номера нет).
pub fn init(data: &Path, config: &Path, enabled: bool) {
    let path = data.join(FILE);
    let usage = USAGE.get_or_init(|| Usage {
        path: path.clone(),
        state: Mutex::new(State::default()),
        enabled: AtomicBool::new(false),
        pending: AtomicBool::new(false),
        version: env!("CARGO_PKG_VERSION").to_string(),
    });
    set_enabled_inner(usage, enabled, config);
}

fn set_enabled_inner(usage: &'static Usage, enabled: bool, config: &Path) {
    usage.enabled.store(enabled, Ordering::Relaxed);
    if !enabled {
        return;
    }
    let src = util::read_json::<Value>(&config.join(SOURCE_FILE), 4096).ok().flatten();
    let src = src.as_ref().filter(|v| v["schema"] == 1).and_then(|v| v["source"].as_str());
    let stored = util::read_json::<State>(&usage.path, 64 * 1024).ok().flatten().unwrap_or_default();
    let next = stored.open(&today(), src, &mut fill);
    if let Ok(mut s) = usage.state.lock() {
        *s = next;
    }
    save_and_send(usage);
}

/// Игрок переключил «Анонимную статистику». Выключил — файл с номером установки удаляется.
pub fn set_enabled(enabled: bool, config: &Path) {
    let Some(usage) = USAGE.get() else { return };
    if usage.enabled.load(Ordering::Relaxed) == enabled {
        return;
    }
    if !enabled {
        usage.enabled.store(false, Ordering::Relaxed);
        if let Ok(mut s) = usage.state.lock() {
            *s = State::default();
        }
        let _ = std::fs::remove_file(&usage.path);
        return;
    }
    set_enabled_inner(usage, true, config);
}

/// Событие, которое ядро отправляет интерфейсу (Core::emit): вход, установка сборки, запуск и закрытие игры.
pub fn observe(event: &str, payload: &Value) {
    let Some(usage) = USAGE.get() else { return };
    if !usage.enabled.load(Ordering::Relaxed) {
        return;
    }
    // Прогресс подготовки и прочие частые события — мимо, без блокировки и записи файла.
    if event == "vorda:game" && !matches!(payload["phase"].as_str(), Some("verify" | "failed" | "closed")) {
        return;
    }
    let day = today();
    {
        let Ok(mut s) = usage.state.lock() else { return };
        let list = effects(event, payload, s.stage.as_deref());
        if event == "vorda:game" && payload["phase"] == "closed" {
            s.stage = None;
        }
        // Повторный вход (каждый старт с сохранённым аккаунтом) ничего не меняет — нечего и писать.
        if list.iter().all(|e| matches!(e, Effect::Mark(step) if s.steps.contains_key(*step) && !matches!(*step, "play"))) {
            return;
        }
        for effect in list {
            match effect {
                Effect::Mark(step) => s.mark(step, &day),
                Effect::Fail(step, reason) => s.fail(step, reason),
                Effect::Count(metric) => s.count(metric, &day),
            }
        }
    }
    save_and_send(usage);
}

/// Шаг, который ядро видит само (журнал игры: главное меню, мир).
pub fn mark(step: &str) {
    let Some(usage) = USAGE.get() else { return };
    if !usage.enabled.load(Ordering::Relaxed) {
        return;
    }
    let fresh = match usage.state.lock() {
        Ok(mut s) => {
            let fresh = !s.steps.contains_key(step);
            s.mark(step, &today()); // и докуда дошёл этот запуск — для причины вылета
            fresh
        }
        Err(_) => false,
    };
    if fresh {
        save_and_send(usage);
    }
}

/// Неудача, которую видит команда (вход без сети: account_login / account_register).
pub fn fail(step: &str, reason: &str) {
    let Some(usage) = USAGE.get() else { return };
    if !usage.enabled.load(Ordering::Relaxed) {
        return;
    }
    if let Ok(mut s) = usage.state.lock() {
        s.fail(step, reason);
    }
    save_and_send(usage);
}

fn save_and_send(usage: &'static Usage) {
    if let Ok(s) = usage.state.lock() {
        let _ = util::write_json(&usage.path, &*s);
    }
    if usage.pending.swap(true, Ordering::AcqRel) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(SEND_DELAY_MS)).await;
        usage.pending.store(false, Ordering::Release);
        if usage.enabled.load(Ordering::Relaxed) {
            send(usage).await;
        }
    });
}

async fn send(usage: &Usage) {
    let day = today();
    let os = os_name();
    let (reports, counts) = match usage.state.lock() {
        Ok(mut s) => {
            s.roll(&day);
            (s.reports(&day, &usage.version, os), s.counts.clone())
        }
        Err(_) => return,
    };
    let url = format!("{}/api/usage", crate::net::SITE);
    for report in &reports {
        // Без токена и куки: сайт такой отчёт и не примет.
        let ok = crate::net::client().post(&url).json(report).timeout(std::time::Duration::from_secs(20)).send().await.map(|r| r.status().as_u16() == 202).unwrap_or(false);
        if !ok {
            return;
        }
    }
    if let Ok(mut s) = usage.state.lock() {
        s.sent(&day, &counts);
        let _ = util::write_json(&usage.path, &*s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seq() -> impl FnMut(&mut [u8]) -> bool {
        let mut k = 0u8;
        move |b: &mut [u8]| {
            for x in b.iter_mut() {
                k = k.wrapping_add(37);
                *x = k;
            }
            true
        }
    }

    #[test]
    fn new_install_gets_random_id_and_source() {
        let s = State::default().open("2026-12-05", Some("tiktok"), &mut seq());
        assert!(s.id.starts_with("i_") && s.id.len() == 24, "{}", s.id);
        assert!(s.id[2..].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
        assert_eq!(s.first, "2026-12-05");
        assert_eq!(s.src.as_deref(), Some("tiktok"));
        assert_eq!(s.counts.get("launcher_open"), Some(&1));
        let bad = State::default().open("2026-12-05", Some("<script>"), &mut seq());
        assert_eq!(bad.src, None);
        // Второй день: номер тот же, день 1 отмечен, вчерашние счётчики — отдельным отчётом.
        let s2 = s.clone().open("2026-12-06", Some("search"), &mut seq());
        assert_eq!(s2.id, s.id);
        assert_eq!(s2.src.as_deref(), Some("tiktok"), "источник первой установки не меняется");
        assert!(s2.seen.contains(&1));
        assert_eq!(s2.old.as_ref().map(|(d, c)| (d.as_str(), c.get("launcher_open").copied())), Some(("2026-12-05", Some(1))));
    }

    #[test]
    fn events_become_steps_and_reasons() {
        let mut s = State::default().open("2026-12-05", None, &mut seq());
        let apply = |s: &mut State, event: &str, v: Value| {
            for e in effects(event, &v, s.stage.as_deref()) {
                match e {
                    Effect::Mark(st) => s.mark(st, "2026-12-05"),
                    Effect::Fail(st, r) => s.fail(st, r),
                    Effect::Count(m) => s.count(m, "2026-12-05"),
                }
            }
            if event == "vorda:game" && v["phase"] == "closed" {
                s.stage = None;
            }
        };
        apply(&mut s, "vorda:account", json!({"user": null, "error": "Сессия завершена"}));
        assert!(!s.steps.contains_key("signin"));
        apply(&mut s, "vorda:account", json!({"user": {"id": "u1", "nickname": "Steve"}, "error": null}));
        apply(&mut s, "vorda:install-done", json!({"ok": false, "failure": {"code": "DNS"}}));
        apply(&mut s, "vorda:install-done", json!({"ok": false, "failure": {"code": "HASH"}}));
        apply(&mut s, "vorda:install-done", json!({"ok": true, "slug": "x"}));
        apply(&mut s, "vorda:game", json!({"phase": "verify", "slug": "x"}));
        apply(&mut s, "vorda:game", json!({"phase": "failed", "reason": "download", "failure": {"code": "ETIMEDOUT"}}));
        apply(&mut s, "vorda:game", json!({"phase": "verify", "slug": "x"}));
        apply(&mut s, "vorda:game", json!({"phase": "closed", "crash": {"kind": "game"}}));
        apply(&mut s, "vorda:game", json!({"phase": "verify", "slug": "x"}));
        s.mark("menu", "2026-12-05");
        s.mark("world", "2026-12-05");
        apply(&mut s, "vorda:game", json!({"phase": "closed", "crash": {"kind": "game"}}));
        apply(&mut s, "vorda:game", json!({"phase": "verify", "dryRun": {"x": 1}}));
        assert_eq!(s.steps.keys().map(String::as_str).collect::<Vec<_>>(), ["menu", "pack", "play", "signin", "world"]);
        let fails: Vec<(&str, u32)> = s.fails.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        assert_eq!(fails, [("pack:install", 1), ("pack:offline", 1), ("play:crash", 1), ("play:offline", 1), ("world:crash", 1)]);
        assert_eq!(s.counts.get("game_start"), Some(&3), "пробный запуск самопроверки не считается");
        assert_eq!(s.counts.get("game_crash"), Some(&2));
        // Закрыл до меню без краша — «зависла на загрузке».
        apply(&mut s, "vorda:game", json!({"phase": "verify"}));
        apply(&mut s, "vorda:game", json!({"phase": "closed"}));
        assert_eq!(s.fails.get("play:hang"), Some(&1));
    }

    #[test]
    fn reports_carry_no_personal_data_and_are_sent_once() {
        let mut s = State::default().open("2026-12-05", Some("invite"), &mut seq());
        s.mark("signin", "2026-12-05");
        s.fail("play", "offline");
        let r = s.reports("2026-12-05", "2.0.23", "win11");
        assert_eq!(r.len(), 1);
        let text = r[0].to_string();
        assert_eq!(r[0]["active"], true);
        assert_eq!(r[0]["install"]["src"], "invite");
        assert_eq!(r[0]["install"]["steps"]["signin"], "2026-12-05");
        assert_eq!(r[0]["install"]["fails"]["play:offline"], 1);
        for word in ["nickname", "user", "token", "slug", "path"] {
            assert!(!text.contains(word), "{word} в отчёте: {text}");
        }
        assert!(text.len() < 1500, "{}", text.len());
        let counts = s.counts.clone();
        s.sent("2026-12-05", &counts);
        assert!(s.reports("2026-12-05", "2.0.23", "win11").is_empty(), "всё ушло — слать нечего");
        s.count("game_start", "2026-12-05");
        let again = s.reports("2026-12-05", "2.0.23", "win11");
        assert_eq!(again.len(), 1);
        assert!(again[0].get("active").is_none() && again[0].get("install").is_none());
        // Через 121 день номер установки больше не шлём.
        let mut late = s.clone();
        late.dirty = true;
        assert!(late.reports("2027-04-05", "2.0.23", "win11").iter().all(|r| r.get("install").is_none()));
    }

    #[test]
    fn network_codes() {
        assert_eq!(net_reason(Some("DNS")), "offline");
        assert_eq!(net_reason(Some("HTTP_503")), "offline");
        assert_eq!(net_reason(Some("HASH")), "install");
        assert_eq!(net_reason(None), "install");
        if !cfg!(target_os = "linux") {
            assert_eq!(os_word("Windows 10 Pro 22H2"), "win10");
            assert_eq!(os_word("Windows 11 Home 24H2"), "win11");
            assert_eq!(os_word("Что-то"), "windows");
        }
        assert_eq!(msk_day(util::ms_from_iso("2026-12-05T21:30:00.000Z").unwrap()), "2026-12-06");
    }
}
