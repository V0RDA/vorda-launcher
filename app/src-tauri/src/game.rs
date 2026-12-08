//! Запуск игры (BRIDGE §7): подготовка, память, автонастройка, Nexus, VORDA Link, процесс, журнал,
//! обнаружение краша по коду выхода и логам.
use crate::account::Accounts;
use crate::game_accounts::GameAccounts;
use crate::library;
use crate::link::{self, LinkAccount};
use crate::prefs::Preferences;
use crate::runtime::{self, launch, Layout, Phase};
use crate::util::{self, Cancel, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

impl LinkAccount for Accounts {
    fn link_ticket(&self, user_id: &str, nickname: &str) -> Result<link::RelayTicket, (&'static str, String)> {
        let value = self.link_ticket_blocking(user_id, nickname)?;
        link::RelayTicket::parse(&value).map_err(|e| ("ticket", e))
    }
    fn is_current_player(&self, user_id: &str, nickname: &str) -> bool {
        Accounts::is_current_player(self, user_id, nickname)
    }
    fn link_friends(&self) -> Vec<String> {
        self.link_friends_blocking()
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LaunchOptions {
    pub server: Option<String>,
    pub world: Option<String>,
    pub expected_identity: Option<Value>,
    pub open_world: bool,
    /// Проверка без запуска: всё готовится, процесс не создаётся, в событии — командная строка.
    pub dry_run: bool,
    /// «Запустить всё равно»: не блокировать запуск, если проверка модов нашла fatal.
    pub ignore_issues: bool,
    /// «Новый мир»: без быстрого входа в мир — игра откроет главное меню («Одиночная игра → Создать»).
    pub new_world: bool,
    /// 1.6: id хозяина мира VORDA Link (пользователь VORDA). С ним лаунчер берёт гостевой тикет
    /// (POST link/join) и предъявляет его ретранслятору до входа в игру.
    pub link_host: Option<String>,
    /// «Испытания VORDA»: id испытания. Только из ядра (challenge_start), не из интерфейса: вход аккаунтом VORDA
    /// и билет сайта в конце подготовки.
    #[serde(skip)]
    pub challenge: Option<String>,
    /// «Серверы VORDA» (vorda_servers.rs): id сервера. Только из ядра (vorda_server_play): пропуск сайта в конце
    /// подготовки; без лицензии Microsoft — вход аккаунтом VORDA.
    #[serde(skip)]
    pub vorda_server: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameEvent {
    pub slug: String,
    pub phase: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
    /// L13: байты подготовки (скачивание) — интерфейс показывает МБ/с. Только когда размер известен.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes_total: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crash: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lan: Option<Option<u16>>,
    /// Причина отказа: "opengl" | "download" | "account" | "java" | "mods" | "canceled" (игрок отменил запуск) | "other".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Сбой загрузки: хост и адрес заполнены всегда.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<crate::net::Failure>,
    /// Сухой прогон: командная строка (без токена) и проверка OpenGL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dry_run: Option<Value>,
    /// Часть файлов скачана через зеркало VORDA.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub via_mirror: bool,
    /// Название сборки (для автоотчёта: «какая сборка?»).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// На каком этапе подготовки случился отказ (при failed).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase_failed: Option<String>,
    /// Тихое уведомление для игрока (например, «VORDA Nexus отключён для этой сборки»).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notice: Option<String>,
    /// Проблемы совместимости модов (при reason = "mods").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issues: Option<Value>,
    /// Идентификатор запуска: события и краш относятся строго к нему (и к slug).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub launch_id: Option<String>,
    /// Пульс сборки (при closed без краша): были заметные лаги — `{lagSeconds, top: {id, jar, frame, tick, kind} | null}`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pulse: Option<Value>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryPlan {
    pub mode: String,
    pub heap_mb: u32,
    pub need_mb: u32,
    pub max_heap_mb: u32,
    pub mod_count: usize,
    pub warning: Option<String>,
    pub min_mb: Option<u32>,
    pub source: &'static str,
}

/// Память для игры: ручная или по размеру сборки; никогда не больше «RAM − 2 ГБ».
/// Память из карточки каталога (сессия «Сборки»): минимум и рекомендуемая куча, МБ.
#[derive(Clone, Copy, Debug, Default)]
pub struct CardMemory {
    pub min: Option<u32>,
    pub recommended: Option<u32>,
}

/// Единственное правило памяти (BRIDGE `memory_plan`): то, что показано игроку, = реальный -Xmx.
/// Авто: рекомендуемая из карточки каталога, иначе по числу модов (3/4/6/8/10 ГБ); всегда ≤ «RAM − 2 ГБ».
pub fn memory_plan(prefs: &Preferences, settings: &library::PackSettings, mod_count: usize, ram_mb: u64, card: CardMemory) -> MemoryPlan {
    let max = crate::system::max_heap(ram_mb) as u32;
    let mode = if settings.memory_mode == "inherit" { prefs.memory_mode.clone() } else { settings.memory_mode.clone() };
    let manual = if settings.memory_mode == "manual" { settings.memory_mb } else { prefs.memory_mb };
    let valid = |m: Option<u32>| m.filter(|m| (1024..=65536).contains(m));
    let (min, recommended) = (valid(card.min), valid(card.recommended));
    let by_mods = crate::catalog::need_mb(Some(mod_count as u32).filter(|n| *n > 0), None, None, &[]);
    let need = recommended.unwrap_or(by_mods).max(min.unwrap_or(0));
    let source = if recommended.is_some() || min.is_some() { "catalog" } else { "mods" };
    let wanted = if mode == "manual" { manual } else { need };
    let heap = (wanted.min(max).max(1024) / 256) * 256;
    let warning = if min.is_some_and(|m| u64::from(m) + 3072 > ram_mb) {
        Some(format!(
            "Сборке нужно не меньше {} ГБ памяти, а на этом ПК {} ГБ — будет тяжело. Включи «Для слабых ПК» и закрой лишние программы.",
            min.unwrap_or(need).div_ceil(1024),
            ram_mb.div_ceil(1024)
        ))
    } else if mode == "manual" && min.is_some_and(|m| manual < m) {
        Some(format!("Меньше минимума сборки ({} ГБ) — игра может не запуститься.", min.unwrap_or(need) / 1024))
    } else if need > max {
        Some(format!("На этом ПК мало памяти для сборки: ей нужно около {} ГБ, а игре можно дать {} ГБ. Закрой лишние программы.", need / 1024, max / 1024))
    } else if mode == "manual" && manual < need {
        Some(format!("Сборке может не хватить памяти: рекомендуем {} ГБ.", need / 1024))
    } else if mode == "manual" && manual > max {
        Some(format!("Выставлено больше, чем можно: игре дадим {} ГБ, чтобы Windows не тормозила.", max / 1024))
    } else {
        None
    };
    MemoryPlan { mode, heap_mb: heap, need_mb: need, max_heap_mb: max, mod_count, warning, min_mb: min, source }
}

pub type Emit = Arc<dyn Fn(&GameEvent) + Send + Sync>;

struct Running {
    slug: String,
    name: String,
    since: u64,
    pid: u32,
    #[cfg(windows)]
    handle: isize,
    exited: bool,
    stopped: bool,
    server: Option<String>,
    lan: Option<u16>,
    identity: Option<Value>,
    host: link::Host,
    /// Nexus стоит в этой игре — следим за зависанием до главного меню.
    nexus: bool,
    last_line: u64,
    menu: bool,
    hang_noted: bool,
    dir: PathBuf,
    emit: Emit,
    /// Запущено «всё равно» при fatal проверки модов: если игра дойдёт до меню — проверка ошиблась.
    forced: Option<Value>,
    /// Игровой аккаунт этой игры — для гостевого тикета при входе к другу без перезапуска (join_running).
    link_guest: LinkGuest,
    /// В игре мод VORDA Link 1.0.4+: умеет зайти в мир друга по `.vorda/join.request`.
    link_join: bool,
}

enum Slot {
    Idle,
    Preparing { slug: String, phase: String, done: u64, total: u64, cancel: Cancel },
    Running(Box<Running>),
}

pub struct Deps {
    pub layout: Layout,
    pub profile: PathBuf,
    pub prefs: Preferences,
    pub accounts: Accounts,
    pub players: GameAccounts,
    /// Память из карточки каталога для этой сборки (если она из каталога).
    pub card_memory: CardMemory,
    /// Заполняет launch().
    pub launch_id: String,
    pub emit: Emit,
    /// Свернуть окно и уснуть / развернуть после краша.
    pub on_launch: Arc<dyn Fn() + Send + Sync>,
    pub on_crash: Arc<dyn Fn() + Send + Sync>,
    pub on_exit: Arc<dyn Fn() + Send + Sync>,
}

#[derive(Clone)]
pub struct Game {
    slot: Arc<Mutex<Slot>>,
    link_prefs: Arc<Mutex<link::Preferences>>,
    link_path: PathBuf,
    last_crash: Arc<Mutex<Option<Value>>>,
    /// Проблемы модов, из-за которых запуск остановлен (уходят в событие failed).
    blocked_issues: Arc<Mutex<Option<Value>>>,
}

/// «Костёр»: сыгранное за текущие сутки по Москве (`profile/streak.json`).
#[derive(Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
struct Streak {
    day: String,
    played_ms: u64,
    sent: bool,
}

const STREAK_AFTER_MS: u64 = 15 * 60_000;

/// Сутки по Москве (UTC+3, как mskDay на сайте): «2026-11-20».
fn msk_day(ms: u64) -> String {
    util::iso_from_ms(ms + 3 * 3600 * 1000).chars().take(10).collect()
}

/// Добавляет сыгранное к сегодняшним суткам. `true` — набралось 15 минут и сегодня ещё не отправлено.
fn streak_add(path: &Path, now: u64, add_ms: u64) -> bool {
    let day = msk_day(now);
    let mut streak: Streak = util::read_json(path, 4096).ok().flatten().unwrap_or_default();
    if streak.day != day {
        streak = Streak { day, ..Streak::default() };
    }
    streak.played_ms = streak.played_ms.saturating_add(add_ms);
    let _ = util::write_json(path, &streak);
    streak.played_ms >= STREAK_AFTER_MS && !streak.sent
}

fn streak_sent(path: &Path, now: u64) {
    if let Ok(Some(mut streak)) = util::read_json::<Streak>(path, 4096) {
        if streak.day == msk_day(now) {
            streak.sent = true;
            let _ = util::write_json(path, &streak);
        }
    }
}

fn event(slug: &str, phase: &str) -> GameEvent {
    GameEvent { slug: slug.into(), phase: phase.into(), ..GameEvent::default() }
}

/// Событие подготовки: этап, счётчик файлов и (L13) байты, если runtime::Reporter их знает.
fn progress_event(slug: &str, phase: &str, done: u64, total: u64, bytes: u64, bytes_total: u64) -> GameEvent {
    let mut e = event(slug, phase);
    e.done = Some(done);
    e.total = Some(total);
    if bytes_total > 0 {
        e.bytes = Some(bytes.min(bytes_total));
        e.bytes_total = Some(bytes_total);
    }
    e
}

/// Гость VORDA Link: ник, под которым он войдёт в мир друга, и привязка игрового аккаунта для сайта. Ник сайт кладёт
/// в тикет, ретранслятор сверяет (аудит R2-C7). Без лицензии ник всегда — ник VORDA.
#[derive(Clone, Debug, PartialEq)]
struct LinkGuest {
    binding: Value,
    nick: String,
}

impl LinkGuest {
    fn of(kind: &str, name: &str, uuid: &str, vorda_nick: &str) -> Self {
        let offline = !matches!(kind, "microsoft" | "elyby");
        let binding = if offline { json!({"type": "offline"}) } else { json!({"type": kind, "name": name, "uuid": uuid}) };
        Self { binding, nick: if offline { vorda_nick.to_string() } else { name.to_string() } }
    }
}

/// id хозяина мира (пользователь VORDA) — безопасная строка для тела запроса link/join.
fn valid_link_host(h: &str) -> bool {
    (1..=80).contains(&h.len()) && h.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}

/// Гостевой тикет VORDA Link: привязка игрового аккаунта → тикет сайта (POST link/join) → ретранслятор, который
/// с этого IP пускает в мир друга. Ответ — адрес мира на ретрансляторе. Общий для запуска с входом (`launch`) и
/// входа в уже идущую игру (`join_running`, 03.12).
/// 05.12: вместе с адресом — попытка напрямую (link/direct.rs), которая идёт в фоне, пока мир друга проверяется.
async fn guest_ticket(accounts: &Accounts, guest: &LinkGuest, host_id: &str, cancel: &Cancel) -> Res<(link::JoinTarget, Option<link::direct::Pending>)> {
    // Сначала — привязка игрового аккаунта (account/minecraft), иначе сайт ответит 409 link_nick_mismatch:
    // интерфейс шлёт её после входа без ожидания и мог не успеть.
    let _ = accounts.api("POST", "account/minecraft", Some(guest.binding.clone())).await;
    // Тикет действует только с одного IP (A-15): «уже использован с другого адреса» (сменилась сеть,
    // VPN) — новый тикет и ещё одна попытка.
    let mut attempt = 0;
    loop {
        attempt += 1;
        let reply = accounts.api("POST", "link/join", Some(json!({"hostId": host_id, "nick": guest.nick}))).await?;
        if reply.status != 200 {
            let text = match reply.data["code"].as_str() {
                Some("link_nick_mismatch") => Some("Игровой аккаунт не совпадает с привязкой в профиле VORDA. Выбери аккаунт в меню профиля ещё раз и повтори вход.".to_string()),
                Some("link_nick_taken") => Some("Твой игровой ник совпадает с ником хозяина мира. Выбери другой игровой аккаунт в меню профиля и зайди снова.".to_string()),
                _ => reply.data["error"].as_str().map(|t| util::clean_text(t, 300)).filter(|t| !t.is_empty()),
            };
            return Err(text.unwrap_or_else(|| format!("Сайт VORDA не пустил в мир друга (HTTP {}).", reply.status)));
        }
        let ticket = reply.data["ticket"].as_str().unwrap_or_default().to_string();
        let relay_host = reply.data["host"].as_str().unwrap_or("playvorda.ru").to_string();
        let relay_port = reply.data["port"].as_u64().unwrap_or(25600);
        let c = cancel.clone();
        let kept = ticket.clone();
        match tokio::task::spawn_blocking(move || link::join::present_guest_ticket_direct(&ticket, &relay_host, relay_port, &c))
            .await
            .map_err(|_| "Подключение прервалось.")?
        {
            Err(error) if attempt == 1 && link::join::ticket_used_elsewhere(&error) => continue,
            Ok((target, direct)) => {
                // «Мир компании»: с этим пропуском гость станет участником, если мир — компании (link/world).
                link::world::remember_guest_ticket(target.port(), &kept);
                return Ok((target, direct));
            }
            Err(error) => return Err(error),
        }
    }
}

/// Сколько ждать ответа мода на `.vorda/join.request`: мод читает запрос раз в полсекунды, но игра может подвисать.
const JOIN_RUNNING_WAIT: std::time::Duration = std::time::Duration::from_secs(15);

impl Game {
    pub fn new(profile: &Path) -> Self {
        let link_path = profile.join("link-prefs.json");
        link::world::init(profile);
        Self {
            slot: Arc::new(Mutex::new(Slot::Idle)),
            link_prefs: Arc::new(Mutex::new(link::Preferences::load(&link_path))),
            link_path,
            last_crash: Arc::new(Mutex::new(None)),
            blocked_issues: Arc::new(Mutex::new(None)),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn active(&self) -> bool {
        !matches!(*self.lock(), Slot::Idle)
    }

    /// Время старта идущей игры — чтобы фоновые потоки узнали «свою» игру.
    fn running_since(&self) -> Option<u64> {
        match &*self.lock() {
            Slot::Running(r) => Some(r.since),
            _ => None,
        }
    }

    pub fn running_slug(&self) -> Option<String> {
        match &*self.lock() {
            Slot::Running(r) => Some(r.slug.clone()),
            Slot::Preparing { slug, .. } => Some(slug.clone()),
            Slot::Idle => None,
        }
    }

    pub fn state(&self) -> Value {
        match &*self.lock() {
            Slot::Idle => json!({"running": null, "preparing": null}),
            Slot::Preparing { slug, phase, done, total, .. } => json!({"running": null, "preparing": {"slug": slug, "phase": phase, "done": done, "total": total}}),
            Slot::Running(r) => json!({"running": {"slug": r.slug, "name": r.name, "since": r.since, "pid": r.pid, "server": r.server, "lan": r.lan, "identity": r.identity}, "preparing": null}),
        }
    }

    pub fn cancel(&self) -> bool {
        match &*self.lock() {
            Slot::Preparing { cancel, .. } => {
                cancel.cancel();
                true
            }
            _ => false,
        }
    }

    pub fn stop(&self) -> Res<bool> {
        let mut slot = self.lock();
        let Slot::Running(running) = &mut *slot else { return Ok(false) };
        if running.exited {
            return Ok(false);
        }
        running.stopped = true;
        running.host.reset_sharing();
        // «Стоп» по игре, которая минуту молчит и не дошла до меню, при стоящем Nexus — выключаем его для сборки.
        if running.nexus && !running.menu && util::time_ms().saturating_sub(running.last_line) > 60_000 {
            let _ = link::nexus::switch_off_because(&running.dir, "VORDA Nexus was switched off: the game hung before the main menu and was stopped.");
            log_line(&running.dir, "[VORDA] Nexus: отключён — игра зависла до главного меню и была остановлена");
        }
        #[cfg(windows)]
        {
            use windows_sys::Win32::System::Threading::TerminateProcess;
            // SAFETY: дескриптор принадлежит Child, который живёт до смены состояния под этим же мьютексом.
            if unsafe { TerminateProcess(running.handle as _, 0) } == 0 {
                return Err("Не удалось закрыть Minecraft.".into());
            }
        }
        // Linux: SIGKILL по pid, только пока это ещё наш дочерний процесс (platform::process).
        #[cfg(unix)]
        crate::platform::process::terminate(running.pid)?;
        Ok(true)
    }

    /// 03.12 (пати, B4): у гостя уже идёт эта сборка — войти к другу без перезапуска Minecraft. Гостевой тикет (как при
    /// запуске), мир друга отвечает — и мод VORDA Link 1.0.4+ по `.vorda/join.request` заходит сам, если игрок не в мире.
    /// `Ok(false)` — так нельзя (другая сборка, старый мод, игрок в мире, мод не ответил за 15 с): интерфейс закрывает
    /// игру и запускает её с входом, как раньше. Ошибки тикета и «мир не отвечает» — как при запуске (перезапуск не поможет).
    pub async fn join_running(&self, accounts: &Accounts, root: &Path, slug: &str, server: &str, link_host: Option<&str>) -> Res<bool> {
        let ready = match &*self.lock() {
            Slot::Running(r) if r.slug == slug && !r.exited && !r.stopped && r.link_join => Some((r.dir.clone(), r.link_guest.clone(), r.since)),
            _ => None,
        };
        let Some((dir, guest, since)) = ready else { return Ok(false) };
        let Ok(mut target) = link::JoinTarget::parse(server) else { return Ok(false) };
        let cancel = Cancel::new();
        let mut direct = None;
        if let Some(host_id) = link_host.filter(|h| valid_link_host(h)) {
            (target, direct) = guest_ticket(accounts, &guest, host_id, &cancel).await?;
        }
        let _ = target.save_to_servers(&dir);
        let c = cancel.clone();
        tokio::task::spawn_blocking(move || target.wait_until_ready(&c)).await.map_err(|_| "Подключение прервалось.")??;
        let address = target.address();
        // 05.12: вышло напрямую — мод заходит на прокси лаунчера (127.0.0.1:…), иначе на адрес ретранслятора.
        let local = match direct {
            Some(pending) => tokio::task::spawn_blocking(move || pending.wait()).await.ok().flatten(),
            None => None,
        };
        log_line(&dir, &format!("[VORDA] VORDA Link: {}", link::direct::describe_guest()));
        let mod_address = local.map_or_else(|| address.clone(), |a| a.to_string());
        let (this, root, d, a) = (self.clone(), root.to_path_buf(), dir.clone(), mod_address);
        let joined = tokio::task::spawn_blocking(move || {
            link::host::ask_mod_to_join(&root, &d, &a, JOIN_RUNNING_WAIT, || this.running_since() == Some(since))
        })
        .await
        .map_err(|_| "Подключение прервалось.")?;
        log_line(&dir, &format!("[VORDA] VORDA Link: вход к другу без перезапуска игры — {}", if joined { "мод заходит" } else { "не вышло, игра будет перезапущена" }));
        if joined {
            if let Slot::Running(r) = &mut *self.lock() {
                if r.since == since {
                    r.server = Some(address);
                }
            }
        }
        Ok(joined)
    }

    /// Последний краш — только этой сборки (если указана) и только свежий (30 минут).
    pub fn last_crash(&self, slug: Option<&str>) -> Option<Value> {
        let report = self.last_crash.lock().ok().and_then(|c| c.clone())?;
        let fresh = report["at"].as_str().and_then(util::ms_from_iso).is_some_and(|at| util::time_ms().saturating_sub(at) < 30 * 60 * 1000);
        let mine = slug.is_none_or(|s| report["slug"] == s);
        (fresh && mine).then_some(report)
    }

    fn set_phase(&self, phase: &str, done: u64, total: u64) -> Res<()> {
        let mut slot = self.lock();
        match &mut *slot {
            Slot::Preparing { phase: p, done: d, total: t, cancel, .. } => {
                *p = phase.into();
                *d = done;
                *t = total;
                cancel.check()
            }
            _ => Err(util::CANCELED.into()),
        }
    }

    /// Запуск. Возвращается сразу после старта процесса; закрытие игры придёт событием.
    pub async fn launch(&self, mut deps: Deps, slug: String, options: LaunchOptions) -> Res<()> {
        let cancel = Cancel::new();
        // Каждое событие запуска несёт его id: интерфейс показывает краш только своей сборки и только этого запуска.
        let launch_id = format!("{}-{}", util::slugify(&slug), util::time_ms());
        {
            let (inner, id) = (deps.emit.clone(), launch_id.clone());
            deps.emit = Arc::new(move |e: &GameEvent| {
                let mut e = e.clone();
                e.launch_id = Some(id.clone());
                inner(&e);
            });
        }
        deps.launch_id = launch_id;
        {
            let mut slot = self.lock();
            if !matches!(*slot, Slot::Idle) {
                return Err("Сначала закрой Minecraft или дождись окончания подготовки.".into());
            }
            *slot = Slot::Preparing { slug: slug.clone(), phase: "verify".into(), done: 0, total: 0, cancel: cancel.clone() };
        }
        let emit = deps.emit.clone();
        emit(&event(&slug, "verify"));
        let result = self.prepare_and_spawn(&deps, &slug, &options, &cancel).await;
        if let Err(error) = &result {
            let phase = match &*self.lock() {
                Slot::Preparing { phase, .. } => phase.clone(),
                _ => "launch".into(),
            };
            *self.lock() = Slot::Idle;
            let mut e = event(&slug, "failed");
            e.name = deps.layout.instances().join(&slug).join(library::MANIFEST).is_file().then(|| {
                library::read_manifest(&deps.layout.instances().join(&slug)).ok().and_then(|m| m.get("name").and_then(Value::as_str).map(str::to_owned))
            }).flatten();
            e.phase_failed = Some(phase.clone());
            e.error = Some(if cancel.is_canceled() { "Запуск отменён.".into() } else { error.clone() });
            // L19: «Отменить запуск» — не ошибка и не вылет (раньше уходило как "other": интерфейс показывал
            // «Игра вылетела» и помечал сборку «Может не запуститься»).
            e.reason = Some(if cancel.is_canceled() {
                "canceled".into()
            } else if error.starts_with(MODS_PREFIX) {
                e.issues = self.blocked_issues.lock().ok().and_then(|mut i| i.take());
                "mods".into()
            } else if error.starts_with(JAVA_PREFIX) {
                "java".into()
            } else if error.starts_with(GL_PREFIX) {
                "opengl".into()
            } else if error.contains("[хост:") {
                e.failure = crate::net::last_failure_in(&phase);
                "download".into()
            } else if error.contains("аккаунт") || error.contains("Войди") {
                "account".into()
            } else if error.contains("Java") {
                "java".into()
            } else {
                "other".into()
            });
            if let Some(text) = &mut e.error {
                *text = text.trim_start_matches(GL_PREFIX).trim_start_matches(MODS_PREFIX).trim_start_matches(JAVA_PREFIX).to_string();
            }
            emit(&e);
        }
        result
    }

    async fn prepare_and_spawn(&self, deps: &Deps, slug: &str, options: &LaunchOptions, cancel: &Cancel) -> Res<()> {
        let emit = deps.emit.clone();
        let layout = deps.layout.clone();
        let dir = library::instance_dir(&layout, slug)?;
        // Журнал запуска — с начала подготовки: строки про Nexus, права и образ Мастерской пишутся раньше, чем
        // стартует Java, и раньше уходили в прошлый журнал (.old) мимо разбора вылета (аудит 26.11).
        if !options.dry_run {
            let logs = dir.join("logs");
            let _ = std::fs::create_dir_all(&logs);
            let _ = std::fs::rename(logs.join("vorda-launch.log"), logs.join("vorda-launch.old.log"));
        }
        let mut manifest = library::read_manifest(&dir)?;
        let settings = library::read_settings(&dir);
        let minecraft = manifest.get("minecraft").and_then(Value::as_str).map(str::to_owned).ok_or("В сборке не указана версия Minecraft — переустанови её из каталога.")?;
        let name = manifest.get("name").and_then(Value::as_str).unwrap_or(slug).chars().take(80).collect::<String>();

        // OpenGL — до скачивания гигабайтов: в RDP, на базовом драйвере Microsoft и в ВМ игра не стартует.
        let gl = tokio::task::spawn_blocking(crate::gl_check::info).await.map_err(|_| "Проверка видеокарты прервалась.")?;
        let gl_verdict = gl.verdict(&minecraft);
        // 30.11: VORDA_SOFTWARE_GL=1 — игрок (или поддержка) поставил программный OpenGL сам (Mesa llvmpipe рядом с Java,
        // -Dorg.lwjgl.opengl.libname=…) и знает, что будет медленно. Проверка самого лаунчера видит только системный OpenGL.
        let forced = std::env::var("VORDA_SOFTWARE_GL").is_ok_and(|v| v.trim() == "1");
        if forced && gl_verdict.is_err() {
            log_line(&dir, "[VORDA] OpenGL: проверка пропущена (VORDA_SOFTWARE_GL=1) — игра на программном OpenGL");
        }
        if let (Err(reason), false, false) = (&gl_verdict, options.dry_run, forced) {
            return Err(format!("{GL_PREFIX}{reason}"));
        }

        // Копии бустера от прошлой игры (если её убили) — не часть сборки: убрать до проверки.
        crate::boost::cleanup_placed(&dir);
        // Список друзей хозяина от прошлой игры (если лаунчер упал) — до нового «Открыть друзьям» не действует.
        crate::link::lifecycle::clear_link_host(&dir);
        // Испорченные JSON-конфиги модов (нули, мусор после выключения ПК) — сбросить с копией до запуска, а не ждать
        // вылета «Expected BEGIN_OBJECT but was STRING» (жалоба игрока, 22.11). Строки — в журнал запуска ниже.
        let healed = {
            let d = dir.clone();
            tokio::task::spawn_blocking(move || crate::maintenance::heal_configs(&d)).await.unwrap_or_default()
        };
        // Совместимость модов — до скачивания гигабайт: сборка, которая не стартует, не запускается вовсе.
        let (java_expected, custom_java) = library::effective_java(&dir, &deps.prefs, &minecraft);
        let verified = {
            let d = dir.clone();
            tokio::task::spawn_blocking(move || library::verify_pack(&d, java_expected)).await.map_err(|_| "Проверка модов прервалась.")??
        };
        if verified["verdict"] == "fatal" && !options.ignore_issues {
            let issues = verified["issues"].clone();
            let first = issues.as_array().and_then(|a| a.first()).and_then(|i| i["detail"].as_str()).unwrap_or_default().to_string();
            let count = issues.as_array().map(|a| a.iter().filter(|i| i["severity"] == "fatal").count()).unwrap_or(0);
            if let Ok(mut slot) = self.blocked_issues.lock() {
                *slot = Some(issues);
            }
            let more = if count > 1 { format!(" И ещё проблем: {}.", count - 1) } else { String::new() };
            return Err(format!("{MODS_PREFIX}Сборка не запустится: {first}{more}"));
        }

        // Аккаунты: VORDA (обязателен, как в старом лаунчере) и игровой.
        self.set_phase("account", 0, 0)?;
        emit(&event(slug, "account"));
        let vorda = deps.accounts.cached_user().ok_or("Войди в аккаунт VORDA, чтобы играть.")?;
        let (auth, player, vorda_login) = if options.challenge.is_some() {
            let (a, p) = crate::challenge::vorda_auth(&deps.accounts).await?;
            (a, p, true)
        } else if options.vorda_server.is_some() {
            crate::vorda_servers::launch_auth(&deps.accounts, &deps.players).await?
        } else {
            let (a, p) = deps.players.launch_auth().await?;
            (a, p, false)
        };

        // Загрузчик: если в сборке только «forge» без версии — берём новейшую стабильную и запоминаем.
        let spec = manifest.get("loader").and_then(Value::as_str).map(str::to_owned);
        let loader = match runtime::parse_loader_spec(spec.as_deref())? {
            None => None,
            Some((kind, Some(v))) => Some((kind, v)),
            Some((kind, None)) => {
                let v = runtime::loaders::latest(kind, &minecraft).await?.ok_or_else(|| format!("{} пока не вышел для Minecraft {minecraft}.", kind.title()))?;
                manifest.insert("loader".into(), json!(format!("{}-{v}", kind.id())));
                library::write_manifest(&dir, &manifest)?;
                Some((kind, v))
            }
        };

        // Minecraft, Java, загрузчик, библиотеки, ресурсы.
        let this = self.clone();
        let emit2 = emit.clone();
        let slug2 = slug.to_string();
        let reporter = runtime::Reporter::new(move |phase: Phase, done, total, bytes, bytes_total| {
            let _ = this.set_phase(phase.id(), done, total);
            emit2(&progress_event(&slug2, phase.id(), done, total, bytes, bytes_total));
        });
        let prepared = runtime::prepare(&layout, &dir, &minecraft, loader.clone(), false, cancel, &reporter).await?;
        // OptiFine (optifine.rs): мод — вернуть jar, если его стёрли; «Minecraft + OptiFine» — собрать и запустить его профиль.
        let (prepared, of_note) = crate::optifine::for_launch(&layout, &dir, prepared, cancel).await?;
        if let Some(note) = of_note {
            log_line(&dir, &note);
        }
        cancel.check()?;

        // Моды VORDA, автонастройка, память.
        self.set_phase("mods", 0, 0)?;
        emit(&event(slug, "mods"));
        let loader_spec = loader.as_ref().map(|(k, v)| format!("{}-{v}", k.id()));
        // VORDA Nexus не ломает чужие сборки: в сторонней сборке — только со второго удачного запуска,
        // и никогда — если какой-то мод сборки явно с ним конфликтует.
        let third_party = manifest.get("source").and_then(Value::as_str) != Some("vorda-pack");
        let good_launches = good_launches(&dir);
        let conflict = crate::content::check(&dir).map(|r| r.conflicts.iter().any(|c| is_nexus(&c.a) || is_nexus(&c.b))).unwrap_or(false);
        // «Добавить VORDA Nexus» (выбор игрока для сборки) важнее общего переключателя и правила первого запуска.
        let pack_on = link::nexus::pack_wants(&dir);
        // «Не ставить» для этой сборки (22.11) — сильнее всего: мод уходит из mods/ и не возвращается
        let pack_no = link::nexus::pack_refuses(&dir);
        let wanted = !pack_no && (deps.prefs.vorda_mod || pack_on) && !conflict && !(third_party && good_launches == 0 && !pack_on);
        let nexus_note = if pack_no {
            "выключен для этой сборки (выбор игрока)"
        } else if !deps.prefs.vorda_mod && !pack_on {
            "выключен в настройках"
        } else if conflict {
            "не добавлен: в сборке есть мод, который с ним конфликтует"
        } else if third_party && good_launches == 0 {
            "не добавлен: первый запуск сторонней сборки проходит без него"
        } else {
            ""
        };
        let nexus = {
            let (root, dir, mc, spec, c) = (layout.root.clone(), dir.clone(), minecraft.clone(), loader_spec.clone(), cancel.clone());
            tokio::task::spawn_blocking(move || link::nexus::ensure_for_launch(&root, &dir, &mc, spec.as_deref(), wanted, &c)).await.map_err(|_| "Подготовка мода VORDA прервалась.")?
        };
        let nexus = nexus.unwrap_or_else(|e| {
            log_line(&dir, &format!("[VORDA] Nexus: ошибка подготовки — {e}"));
            None
        });
        // VORDA Link (30.11): обязательный мод во всех сборках с загрузчиком — сам открывает мир приглашённым друзьям
        // (127.0.0.1 + ретранслятор, без портов), пускает только их. Нет сборки под версию — мир откроет LAN-агент.
        let link_mod = {
            let (root, d, mc, spec, c) = (layout.root.clone(), dir.clone(), minecraft.clone(), loader_spec.clone(), cancel.clone());
            tokio::task::spawn_blocking(move || link::linkmod::ensure_for_launch(&root, &d, &mc, spec.as_deref(), &c)).await.map_err(|_| "Подготовка VORDA Link прервалась.")?
        };
        let link_mod = link_mod.unwrap_or_else(|e| {
            log_line(&dir, &format!("[VORDA] VORDA Link: ошибка подготовки — {e}"));
            None
        });
        match &link_mod {
            Some(m) => log_line(&dir, &format!("[VORDA] VORDA Link: мод на месте{} ({})", if m.version.is_empty() { String::new() } else { format!(" {}", m.version) }, m.source)),
            None if loader_spec.is_some() => log_line(&dir, "[VORDA] VORDA Link: для этой версии мода нет — мир откроет агент VORDA (друзья заходят и без лицензии, только по приглашению через ретранслятор)"),
            None => {}
        }
        // VORDA Genesis: есть проекты в сборке — jar Runtime в mods/ (genesis.rs); нет проектов — его там нет.
        // 29.11: Runtime скачивается с сайта и ставится Fabric API; проекты есть, а Runtime нет — запуск не идёт
        // (раньше игра открывалась пустой, и игрок не понимал, почему мода нет).
        let genesis_projects = !crate::genesis::projects(&dir).is_empty();
        let genesis_ready = {
            let (root, d, c) = (layout.root.clone(), dir.clone(), cancel.clone());
            tokio::task::spawn_blocking(move || crate::genesis::prepare_for_launch(&root, &d, &c)).await.map_err(|_| "Подготовка VORDA Genesis прервалась.")?
        };
        if let Err(e) = genesis_ready {
            log_line(&dir, &format!("[VORDA] Genesis: {e}"));
            if genesis_projects {
                return Err(e);
            }
        }
        // Образ из Мастерской — в сборку с Nexus, свежий на каждый запуск. Сначала — права по сайту (аудит R2-6):
        // сохранённый файл можно поправить руками. Нет сети — образ как сохранён в последний раз.
        if nexus.is_some() {
            // Надетое в прошлой игре (мод пишет файл сам) — сначала в сохранённый образ, иначе запись ниже его затрёт.
            if let Err(e) = crate::wardrobe::read_back(&deps.profile, std::slice::from_ref(&dir)) {
                log_line(&dir, &format!("[VORDA] Образ из игры не прочитан: {e}"));
            }
            if let Some((catalog, plan)) = crate::wardrobe_rights(&deps.accounts).await {
                crate::wardrobe::reverify_saved(&deps.profile, &catalog, &plan);
            }
            // Токен прав — моду в сборку (он показывает зрителям только подтверждённое подписью сайта).
            if let Some(token) = crate::rights_token(&deps.accounts, &deps.profile).await {
                if let Err(e) = crate::rights::write(&dir.join(".vorda"), &token) {
                    log_line(&dir, &format!("[VORDA] Токен прав не записан: {e}"));
                }
            }
            if let Err(e) = crate::wardrobe::write_to_pack(&deps.profile, &dir) {
                log_line(&dir, &format!("[VORDA] Образ Мастерской не записан: {e}"));
            }
            // Кинолента: путь к ffmpeg, кодировщик и настройки записи моментов — для мода.
            let (profile, pack) = (deps.profile.clone(), dir.clone());
            if let Ok(Err(e)) = tokio::task::spawn_blocking(move || crate::clips::write_pack_config(&profile, &pack)).await {
                log_line(&dir, &format!("[VORDA] Настройки Киноленты не записаны: {e}"));
            }
        }
        let nexus_line = match (&nexus, nexus_note) {
            (Some(_), _) => "[VORDA] Nexus: добавлен в сборку".to_string(),
            (None, "") => "[VORDA] Nexus: не добавлен (не подходит к версии или отключён для сборки)".to_string(),
            (None, note) => format!("[VORDA] Nexus: {note}"),
        };
        let tuning = if settings.game_tuning == "inherit" { deps.prefs.game_tuning.clone() } else { settings.game_tuning.clone() };
        self.set_phase("tuning", 0, 0)?;
        apply_tuning(&dir, &minecraft, &tuning);
        // Русский язык — перед каждым запуском: моды «настроек по умолчанию» сбрасывали его (жалоба игрока, 22.11).
        if deps.prefs.auto_russian {
            crate::install::set_russian(&dir, &minecraft);
        }

        let mod_count = library::count_mods(&dir);
        let plan = memory_plan(&deps.prefs, &settings, mod_count, crate::system::memory_mb().0, deps.card_memory);

        // Java: своя у сборки → своя в настройках → Java от Mojang.
        let java = if !settings.java_path.is_empty() {
            PathBuf::from(&settings.java_path)
        } else if deps.prefs.java_mode == "custom" && !deps.prefs.java_path.is_empty() {
            PathBuf::from(&deps.prefs.java_path)
        } else {
            prepared.java.clone()
        };
        if !java.is_file() {
            return Err(format!("{JAVA_PREFIX}Указанная Java не найдена. Проверь путь в настройках или выбери «Java от Mojang»."));
        }
        // Своя Java игрока: фактическая версия против нужной профилю (Java 17 для 1.21.1 — игра упадёт сразу).
        let launch_id = deps.launch_id.clone();
        let java_major = if custom_java.is_some() {
            let actual = runtime::java::major_of(&java);
            match actual {
                Some(actual) if !java_fits(actual, prepared.java_major) => {
                    return Err(format!(
                        "{JAVA_PREFIX}Выбранная Java {actual} не подходит: Minecraft {minecraft} нужна Java {}. Выбери «Java от Mojang» в настройках.",
                        prepared.java_major
                    ));
                }
                Some(actual) => actual,
                None => prepared.java_major,
            }
        } else {
            prepared.java_major
        };
        let java = if java.file_name().is_some_and(|n| n.eq_ignore_ascii_case("java.exe")) {
            let w = java.with_file_name("javaw.exe");
            if w.is_file() { w } else { java }
        } else {
            java
        };
        // L12 (скрин 20): на ноутбуке с двумя видеокартами Windows запускает javaw.exe на встроенной. Просим
        // «Высокую производительность» для этого javaw.exe (HKCU\Software\Microsoft\DirectX\UserGpuPreferences, без прав администратора).
        let gpu_line = {
            let (java, on) = (java.clone(), deps.prefs.discrete_gpu);
            let (choice, error) = tokio::task::spawn_blocking(move || crate::platform::sysinfo::prepare_game_gpu(&java, on)).await.unwrap_or_default();
            match (choice.name.is_empty(), error) {
                (_, Some(e)) => format!("[VORDA] Видеокарта: {} — {e}", if choice.name.is_empty() { "?" } else { &choice.name }),
                (true, None) => "[VORDA] Видеокарта: не определена".to_string(),
                (false, None) => format!("[VORDA] Видеокарта: {}{}", choice.name, if choice.forced { " (лаунчер включил «Высокую производительность» для Java)" } else { "" }),
            }
        };
        let natives = {
            let (mc, resolved) = (layout.minecraft.clone(), prepared.resolved.clone());
            tokio::task::spawn_blocking(move || runtime::mojang::extract_natives(&mc, &resolved)).await.map_err(|_| "Распаковка библиотек прервалась.")??
        };

        // Испытание: билет сайта — сейчас, когда всё скачано (он живёт 3 минуты до входа на сервер).
        let challenge_server = match options.challenge.as_deref() {
            Some(id) => Some(crate::challenge::take_ticket(&deps.accounts, id).await?),
            // Сервер VORDA: пропуск тоже сейчас — он живёт 3 минуты до входа.
            None => match options.vorda_server.as_deref() {
                Some(id) => Some(crate::vorda_servers::take_ticket(&deps.accounts, id).await?),
                None => None,
            },
        };
        // Вход к другу / на сервер.
        let server_text = challenge_server.or_else(|| options.server.clone()).or_else(|| Some(settings.server.clone()).filter(|s| !s.is_empty())).or_else(|| {
            manifest.get("server").and_then(|s| s.get("address")).and_then(Value::as_str).map(str::to_owned)
        });
        let mut options_launch = launch::Options { heap_mb: plan.heap_mb, user_jvm: format!("{} {}", deps.prefs.jvm_args, settings.jvm_args).trim().to_string(), ..launch::Options::default() };
        // Полный экран или окно заданного размера: сборка → общие настройки.
        let (fullscreen, width, height) = window_mode(&deps.prefs, &settings);
        options_launch.fullscreen = fullscreen;
        options_launch.window = (!fullscreen).then_some((width, height));
        set_option(&dir, "fullscreen", if fullscreen { "true" } else { "false" });
        let mut joined = None;
        let target = server_text.as_deref().and_then(|s| link::JoinTarget::parse(s).ok());
        let identity = {
            let (root, s, c) = (layout.root.clone(), slug.to_string(), cancel.clone());
            tokio::task::spawn_blocking(move || link::identity::read(&root, &s, &c)).await.map_err(|_| "Проверка сборки прервалась.")?
        };
        if let Some(expected) = &options.expected_identity {
            let ok = identity.as_ref().ok().and_then(|i| i.as_ref()).is_some_and(|actual| link::identity::matches(expected, actual));
            if !ok {
                return Err("Сборка отличается от сборки друга. Установи ту же версию из Библиотеки.".into());
            }
        }
        // Под каким игровым аккаунтом идёт эта игра — для гостевого тикета сейчас и для входа без перезапуска позже.
        let link_guest = LinkGuest::of(&player.kind, &player.name, &player.uuid, &vorda.nickname);
        if let Some(mut target) = target {
            self.set_phase("launch", 0, 0)?;
            // Гостевой тикет: ретранслятор пускает в мир друга только IP, предъявивший подписанный сайтом пропуск.
            let mut direct = None;
            if let Some(host_id) = options.link_host.as_deref().filter(|h| valid_link_host(h)) {
                (target, direct) = guest_ticket(&deps.accounts, &link_guest, host_id, &cancel).await?;
            }
            let _ = target.save_to_servers(&dir);
            let c = cancel.clone();
            tokio::task::spawn_blocking(move || target.wait_until_ready(&c)).await.map_err(|_| "Подключение прервалось.")??;
            // 05.12: попытка напрямую шла, пока проверяли мир; вышло — игра идёт через прокси лаунчера (127.0.0.1).
            let local = match direct {
                Some(pending) => tokio::task::spawn_blocking(move || pending.wait()).await.ok().flatten(),
                None => None,
            };
            log_line(&dir, &format!("[VORDA] VORDA Link: {}", link::direct::describe_guest()));
            // 30.11 (владелец: «нажал войти — ничего не вошло, зашёл сам через «Сетевую игру»»): вход отдавался VORDA Nexus
            // (-Dvorda.linkJoin, 1.20.1), а тот не заходил. Теперь всегда — быстрый вход самой игры, как у всех версий 1.20+.
            let args = target.launch_arguments_via(&minecraft, local)?;
            options_launch.extra_jvm.extend(args.jvm_arguments);
            options_launch.extra_game.extend(args.game_arguments);
            joined = Some(target.address());
        } else if let Some((host, port)) = server_text.as_deref().and_then(library::parse_server) {
            options_launch.server = Some((host.clone(), port));
            joined = Some(format!("{host}:{port}"));
        } else if let Some(world) = options.world.clone().filter(|w| !options.new_world && util::valid_file_name(w) && dir.join("saves").join(w).is_dir()) {
            options_launch.world = Some(world);
        } else if server_text.is_none() && options.world.is_none() && !options.new_world && !options.dry_run && options.challenge.is_none() && options.vorda_server.is_none() {
            // Студия: world — у сборки карта автора («Мир и спавн», studio_world.rs): «Играть» сразу в мир игрока.
            let d = dir.clone();
            if let Ok(Some(world)) = tokio::task::spawn_blocking(move || crate::studio_world::auto_world(&d)).await {
                options_launch.world = Some(world);
            }
        }
        let is_server_pack = matches!(manifest.get("source").and_then(Value::as_str), Some("server" | crate::challenge::SOURCE | crate::vorda_servers::SOURCE));
        let eligible = joined.is_none() && !is_server_pack;
        // LAN-агент — только новый, встроенный и сверенный по sha256 (аудит безопасности X-1): offline лишь при
        // .vorda/link-host.json, а при Nexus 1.1.1+ проверку лицензии не трогает вовсе (решает мод).
        let agent = eligible && {
            let (root, d, c) = (layout.root.clone(), dir.clone(), cancel.clone());
            match tokio::task::spawn_blocking(move || link::agent_argument(&root, &d, &c)).await {
                Ok(Ok(arg)) => {
                    options_launch.extra_jvm.push(arg);
                    true
                }
                _ => false,
            }
        };
        // FPS-бустер: слой модов производительности, только если он не добавляет сборке проблем.
        let boost = {
            let info = crate::content::PackInfo {
                minecraft: minecraft.clone(),
                loader: loader.as_ref().map(|(k, _)| k.id().to_string()).unwrap_or_default(),
                loader_version: loader.as_ref().map(|(_, v)| v.clone()).unwrap_or_default(),
                java_major: java_expected,
            };
            let on = crate::boost::wanted(deps.prefs.boost, &settings.boost) && !options.dry_run;
            let user_jvm = format!("{} {}", deps.prefs.jvm_args, settings.jvm_args);
            crate::boost::prepare(&dir, on, &info, &user_jvm, nexus.is_some(), crate::system::memory_mb().0, plan.heap_mb, cancel).await
        };
        options_launch.extra_jvm.extend(boost.jvm.iter().cloned());
        if let Some(note) = &boost.notice {
            log_line(&dir, &format!("[VORDA] {note}"));
        }
        // Ely.by: вход и скины в игре — через authlib-injector (game_accounts::injector_argument).
        if let Some(arg) = crate::game_accounts::injector_argument(&player, &layout.root, &dir, cancel).await? {
            options_launch.extra_jvm.push(arg);
        }
        // Испытания: вход аккаунтом VORDA через authserver сайта, как на «Эпоху».
        if vorda_login {
            let arg = crate::game_accounts::vorda_injector_argument(&layout.root, &dir, cancel).await?;
            options_launch.extra_jvm.extend(crate::challenge::vorda_jvm(arg));
        }

        let line = launch::build(&layout, &prepared.resolved, &java, &dir, &natives, &auth, &options_launch)?;
        cancel.check()?;
        if options.dry_run {
            *self.lock() = Slot::Idle;
            let mut done = event(slug, "closed");
            done.code = Some(0);
            done.via_mirror = crate::net::mirror_used();
            done.dry_run = Some(json!({
                "command": launch::describe(&line, &auth.token),
                "java": java, "javaMajor": prepared.java_major, "version": prepared.version_id,
                "heapMb": plan.heap_mb, "memory": plan, "opengl": gl, "openglOk": gl_verdict.is_ok(),
                "openglError": gl_verdict.err(),
            }));
            emit(&done);
            return Ok(());
        }
        self.set_phase("launch", 0, 0)?;
        emit(&event(slug, "launch"));

        // Журнал запуска: один файл на запуск, прошлый — .old (краш-доктор читает только этот запуск).
        let logs = dir.join("logs");
        std::fs::create_dir_all(&logs).map_err(|_| "Папка журналов сборки недоступна.")?;
        let log_path = logs.join("vorda-launch.log");
        // Прошлый журнал ушёл в .old в начале подготовки — здесь дописываем к строкам этой подготовки.
        let mut log = std::fs::OpenOptions::new().create(true).append(true).open(&log_path).map_err(|_| "Не удалось создать журнал запуска.")?;
        let _ = writeln!(
            log,
            "[VORDA] {} {name} · Minecraft {minecraft} · {} · Java {} · память {} МБ (режим {}, модов {mod_count}, сборке нужно {} МБ)",
            util::iso_now(),
            loader_spec.as_deref().unwrap_or("vanilla"),
            prepared.java_major,
            plan.heap_mb,
            plan.mode,
            plan.need_mb
        );
        let _ = writeln!(log, "{nexus_line}");
        let _ = writeln!(log, "{gpu_line}");
        for rel in &healed {
            let _ = writeln!(log, "[VORDA] Файл настроек {rel} был испорчен — сброшен, мод создаст его заново (копия рядом: {rel}.vorda-bak)");
        }
        let _ = writeln!(log, "[VORDA] {}", launch::describe(&line, &auth.token));

        // «Мир компании»: этот ПК забирает мир — инвентари под игровой аккаунт этого запуска (link/world/session.rs).
        link::world::before_launch(&dir, options.world.as_deref(), &player.name, &player.uuid);
        let mut command = std::process::Command::new(&line.program);
        command.current_dir(&line.cwd).args(&line.args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
        for key in ["JAVA_TOOL_OPTIONS", "_JAVA_OPTIONS", "JDK_JAVA_OPTIONS", "CLASSPATH"].iter().chain(crate::platform::process::foreign_env()) {
            command.env_remove(key);
        }
        // L18: нативные библиотеки — первыми в PATH (иначе LWJGL 2 не находит OpenAL по пути с кириллицей — нет звука).
        command.envs(line.env.iter().map(|(k, v)| (k, v)));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: никакого окна консоли
        }
        let mut child = command.spawn().map_err(|_| "Java не запустилась. Нажми «Починить» или выбери Java от Mojang.".to_string())?;
        let since = util::time_ms();
        library::mark_played(&dir, 0);

        let host = link::Host::new(
            layout.root.clone(),
            dir.clone(),
            Arc::new(deps.accounts.clone()),
            (vorda.id.clone(), vorda.nickname.clone()),
            eligible,
            agent,
            joined.clone(),
            // 30.11 (владелец: «галочка VORDA Link у кнопки Играть»): включён у сборки — мир сам открывается друзьям при входе
            // 04.12: «VORDA Съёмка» снимают одни с ботами Carpet — мир-сцену открываем только по явной кнопке.
            eligible && (options.open_world || (slug != crate::filming::SLUG && (deps.prefs.auto_open_world || settings.link == "on"))),
        );
        let mut host = host;
        // Друзей без лицензии (link-host.json) пускаем только в сборки с Nexus 1.1.1+: без мода мир слушает все
        // интерфейсы, и сосед по сети вошёл бы под ником друга. Без Nexus — ванилла с проверкой лицензии.
        // 30.11 (владелец: «чтобы на всех версиях работал Link без лицензии»): друзья без лицензии — во всех сборках. Где нет
        // мода VORDA Link, лицензию на время приглашения выключает LAN-агент (.vorda/link-host.json), а ник и IP гостя сверяет
        // ретранслятор по тикету сайта — чужие через VORDA Link не войдут. Как было в 1.x, до аудита 19.11.
        let _ = &link_mod;
        host.offline_friends = true;
        host.game_nick = player.name.clone();
        // Кроссплей Java ↔ Bedrock: ванилла. 26.3 Geyser переводит сам, другие релизы — через ViaProxy на шлюзе VORDA;
        // решает ретранслятор (без ViaProxy мир откроется как обычно, адреса Bedrock не будет).
        host.crossplay = (loader_spec.is_none() && link::host::crossplay_version(&minecraft)).then(|| minecraft.clone());
        // Без Nexus друзья заходят только с лицензией — предложим добавить его, если сборка подходит.
        // 30.11: друзей без лицензии пускает мод VORDA Link (он есть везде, где был Nexus) — «Добавить Nexus» больше не предлагаем.
        host.nexus_offer = false;
        link::world::game_started(link::world::GameInfo {
            slug: slug.to_string(),
            dir: dir.clone(),
            root: layout.root.clone(),
            account: Arc::new(deps.accounts.clone()),
            owner: vorda.id.clone(),
            nickname: vorda.nickname.clone(),
            game_nick: player.name.clone(),
            game_uuid: player.uuid.clone(),
        });
        {
            let mut slot = self.lock();
            if !matches!(&*slot, Slot::Preparing { cancel, .. } if !cancel.is_canceled()) {
                let _ = child.kill();
                return Err(util::CANCELED.into());
            }
            *slot = Slot::Running(Box::new(Running {
                slug: slug.into(),
                name: name.clone(),
                since,
                pid: child.id(),
                #[cfg(windows)]
                handle: {
                    use std::os::windows::io::AsRawHandle;
                    child.as_raw_handle() as isize
                },
                exited: false,
                stopped: false,
                nexus: nexus.is_some(),
                last_line: since,
                menu: false,
                hang_noted: false,
                dir: dir.clone(),
                emit: emit.clone(),
                forced: (verified["verdict"] == "fatal").then(|| verified["issues"].clone()),
                link_guest: link_guest.clone(),
                link_join: link_mod.as_ref().is_some_and(|m| link::linkmod::joins_running(&m.version)),
                server: joined.clone(),
                lan: None,
                identity: identity.ok().flatten(),
                host,
            }));
        }
        let mut running = event(slug, "running");
        running.since = Some(since);
        running.server = Some(joined);
        running.notice = boost.notice.clone();
        emit(&running);
        if deps.prefs.minimize_on_launch {
            (deps.on_launch)();
        }

        // Мост для VORDA Nexus (оверлей «Друзья и чат» по Shift+Tab, VORDA AI, дневник мира): 127.0.0.1, пока
        // идёт эта игра; `<папка лаунчера>/bridge.json` — там, где его ищет мод (game_bridge.rs).
        let bridge = {
            let live = crate::game_bridge::Live { accounts: deps.accounts.clone(), game: self.clone(), root: layout.root.clone(), slug: slug.to_string(), dir: dir.clone() };
            match crate::game_bridge::Bridge::start(&layout.root, Arc::new(live)) {
                Ok(bridge) => Some(bridge),
                Err(e) => {
                    let _ = writeln!(log, "[VORDA] Мост для VORDA Nexus не запущен: {e}");
                    None
                }
            }
        };

        // Чтение вывода игры: журнал + строки для VORDA Link и «где игрок сейчас». Без опроса.
        let log = Arc::new(Mutex::new(log));
        let token = if auth.token.len() >= 8 { Some(auth.token.clone()) } else { None };
        let mut readers = Vec::new();
        for stream in [child.stdout.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>)].into_iter().flatten() {
            let (game, log, token, emit, slug) = (self.clone(), log.clone(), token.clone(), emit.clone(), slug.to_string());
            readers.push(std::thread::spawn(move || {
                let reader = BufReader::with_capacity(64 * 1024, stream);
                for line in reader.split(b'\n').map_while(Result::ok) {
                    let text = String::from_utf8_lossy(&line);
                    let text = text.trim_end_matches('\r');
                    let text = match &token {
                        Some(t) => util::redact(text, &[t]),
                        None => text.to_string(),
                    };
                    if let Ok(mut file) = log.lock() {
                        let _ = writeln!(file, "{text}");
                    }
                    game.observe(&slug, &text, &emit);
                }
            }));
        }
        // Токен прав живёт 24 ч: пока идёт игра в сборке с Nexus — обновлять каждые 12 ч.
        if nexus.is_some() {
            let (game, accounts, profile, pack) = (self.clone(), deps.accounts.clone(), deps.profile.clone(), dir.clone());
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(std::time::Duration::from_secs(12 * 3600)).await;
                    if game.running_since() != Some(since) {
                        return;
                    }
                    if let Some(token) = crate::rights_token(&accounts, &profile).await {
                        let _ = crate::rights::write(&pack.join(".vorda"), &token);
                    }
                }
            });
        }
        // «Костёр» (серия дней): 15 минут игры за сутки по Москве — один раз POST streak/played (раньше — play.cjs).
        // Считает ядро, а не интерфейс: засчитывается и при закрытом окне лаунчера.
        {
            let (game, accounts, path) = (self.clone(), deps.accounts.clone(), deps.profile.join("streak.json"));
            std::thread::spawn(move || {
                let mut last = util::time_ms();
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(30));
                    let alive = game.running_since() == Some(since);
                    let now = util::time_ms();
                    // Сон ПК и подвисания не засчитываем: за шаг — не больше 90 с.
                    let add = now.saturating_sub(last).min(90_000);
                    last = now;
                    if streak_add(&path, now, add) && accounts.post_blocking("streak/played") {
                        streak_sent(&path, now);
                    }
                    if !alive {
                        return;
                    }
                }
            });
        }
        // VORDA Link забирает результаты фоновых задач — раз в 2 с, только пока игра идёт.
        {
            let game = self.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(2));
                if !game.tick_link() {
                    return;
                }
            });
        }
        let game = self.clone();
        let (layout2, dir2, slug2, mc2, loader2) = (layout.clone(), dir.clone(), slug.to_string(), minecraft.clone(), loader_spec.clone());
        let (on_crash, on_exit, heap, max_heap) = (deps.on_crash.clone(), deps.on_exit.clone(), plan.heap_mb, plan.max_heap_mb);
        std::thread::spawn(move || {
            let status = child.wait();
            // Игра закрылась — мост и bridge.json больше не нужны.
            drop(bridge);
            for reader in readers {
                let _ = reader.join();
            }
            let code = status.ok().and_then(|s| s.code()).unwrap_or(-1);
            let (stopped, learned, reached_menu) = {
                let mut slot = game.lock();
                let stopped = matches!(&*slot, Slot::Running(r) if r.stopped);
                let reached_menu = matches!(&*slot, Slot::Running(r) if r.menu);
                let learned = match &*slot {
                    Slot::Running(r) if r.menu => r.forced.clone(),
                    _ => None,
                };
                if let Slot::Running(r) = &mut *slot {
                    r.exited = true;
                    r.host.reset_sharing();
                }
                *slot = Slot::Idle;
                drop(child);
                (stopped, learned, reached_menu)
            };
            link::world::game_exited(&dir2);
            link::direct::game_exited();
            // Самообучение: сборка с fatal дошла до главного меню — снимаем вердикт для этой конфигурации.
            if let Some(issues) = learned {
                library::learn_false_positive(&dir2, &issues, &mc2, loader2.as_deref());
            }
            let ran = util::time_ms().saturating_sub(since);
            let minutes = ran / 60_000;
            library::mark_played(&dir2, minutes);
            let _ = layout2;
            // Бустер: убрать копии, записать замер Nexus, при краше или падении FPS — выключить для сборки.
            // Код 0 до главного меню (сама закрылась) — тоже вылет: crash::crash_exit_code.
            let crash_code = crate::crash::crash_exit_code(code, stopped, reached_menu);
            let crashed = crate::crash::find_crash(&dir2, since, crash_code, stopped).is_some();
            // Зависла на загрузке (до меню не дошла, шла дольше 2 мин) — тоже повод выключить бустер.
            let stuck = !reached_menu && ran >= crate::boost::STUCK_AFTER_MS;
            crate::boost::after_exit_with(&dir2, since, crashed, stuck);
            // Пульс: отчёт Nexus → история сессий; лаги → карточка после игры (docs/features/pulse.md).
            let pulse = crate::pulse::after_exit(&dir2, since);
            let crash = crate::crash::find_crash(&dir2, since, crash_code, stopped).map(|found| {
                let mut report = build_crash_report(&dir2, &slug2, &found, code, since, heap, max_heap, java_major, &mc2, loader2.as_deref());
                report["launchId"] = json!(launch_id);
                if let Ok(mut last) = game.last_crash.lock() {
                    *last = Some(report.clone());
                }
                let _ = util::write_json(&dir2.join(".vorda").join("last-crash.json"), &report);
                report
            });
            let mut closed = event(&slug2, "closed");
            closed.code = Some(code);
            if crash.is_none() {
                closed.pulse = pulse;
            }
            if let Some(report) = &crash {
                closed.crash = Some(json!({"id": report["id"], "slug": slug2, "launchId": report["launchId"], "kind": report["kind"], "code": code, "ranForMs": report["ranForMs"], "title": report["title"]}));
                on_crash();
            } else {
                // Удачный запуск: больше 2 минут без краша — со следующего раза в стороннюю сборку можно ставить Nexus.
                if ran > 120_000 {
                    count_good_launch(&dir2);
                }
                on_exit();
            }
            emit(&closed);
        });
        Ok(())
    }

    fn observe(&self, slug: &str, line: &str, emit: &Emit) {
        let mut changed = None;
        {
            let mut slot = self.lock();
            let Slot::Running(running) = &mut *slot else { return };
            let allowed = self.link_prefs.lock().map(|p| p.allows(slug)).unwrap_or(false);
            running.host.observe(line);
            running.host.tick(allowed, false);
            running.last_line = util::time_ms();
            if !running.menu && (line.contains("Sound engine started") || line.contains("Connecting to ") || line.contains("Started serving on")) {
                running.menu = true;
                crate::usage::mark("menu");
            }
            // Воронка: игрок в мире — одиночный мир принял игрока или пошло подключение к серверу (не из чата).
            if game_message(line).is_some_and(|m| m.starts_with("Connecting to ") || m.contains(" logged in with entity id ")) {
                crate::usage::mark("world");
            }
            // «Connecting to host, port» — игрок заходит на сервер.
            if let Some(rest) = game_message(line).and_then(|m| m.strip_prefix("Connecting to ")) {
                if let Some((host, port)) = rest.split_once(", ") {
                    let port: String = port.chars().take_while(char::is_ascii_digit).collect();
                    if host.len() <= 253 && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') && !port.is_empty() {
                        let server = if port == "25565" { host.to_ascii_lowercase() } else { format!("{}:{port}", host.to_ascii_lowercase()) };
                        running.server = Some(server.clone());
                        running.lan = None;
                        changed = Some((Some(server), None));
                    }
                }
            } else if let Some(port) = lan_port(line) {
                running.lan = Some(port);
                running.server = None;
                changed = Some((None, Some(port)));
            } else if (line.contains("Stopping singleplayer server") || line.contains("Disconnecting from server"))
                && (running.server.is_some() || running.lan.is_some())
            {
                running.server = None;
                running.lan = None;
                changed = Some((None, None));
            }
        }
        if let Some((server, lan)) = changed {
            let mut e = event(slug, "running");
            e.server = Some(server);
            e.lan = Some(lan);
            emit(&e);
        }
    }

    fn tick_link(&self) -> bool {
        let mut slot = self.lock();
        let Slot::Running(running) = &mut *slot else { return false };
        let allowed = self.link_prefs.lock().map(|p| p.allows(&running.slug)).unwrap_or(false);
        running.host.tick(allowed, false);
        link::world::game_tick(&running.dir, running.server.as_deref(), running.lan.is_some());
        // Сторожевой таймер: Nexus стоит, а игра 4 минуты молчит до главного меню — выключаем мод для сборки.
        if running.nexus && !running.menu && !running.hang_noted && util::time_ms().saturating_sub(running.last_line) > NEXUS_HANG_MS {
            running.hang_noted = true;
            let _ = link::nexus::switch_off_because(&running.dir, "VORDA Nexus was switched off: the game was silent for 4 minutes before the main menu.");
            log_line(&running.dir, "[VORDA] Nexus: отключён — игра 4 минуты не отвечала до главного меню");
            let mut e = event(&running.slug, "running");
            e.notice = Some("Игра не отвечает уже 4 минуты. VORDA Nexus отключён для этой сборки — закрой игру и запусти снова.".into());
            (running.emit)(&e);
        }
        true
    }

    // ---------- VORDA Link ----------

    pub fn link_state(&self) -> Value {
        let prefs = self.link_prefs.lock().map(|p| p.clone()).unwrap_or_default();
        let mut value = json!({"defaultOn": serde_json::to_value(&prefs).ok().and_then(|v| v.get("default").cloned()).unwrap_or(json!(true)),
            "packs": serde_json::to_value(&prefs).ok().and_then(|v| v.get("packs").cloned()).unwrap_or(json!({}))});
        match &*self.lock() {
            Slot::Running(r) => {
                value["running"] = json!({"slug": r.slug, "on": prefs.allows(&r.slug) || r.host.temporary, "own": prefs.own(&r.slug)});
                value["state"] = r.host.view(prefs.allows(&r.slug), prefs.own(&r.slug)).state();
            }
            _ => {
                value["running"] = Value::Null;
                value["state"] = json!({"state": "off"});
            }
        }
        value
    }

    /// 01.12: в пати вступил участник лобби, а мир уже открыт — переписать пропуск в мир (link-host.json).
    pub fn refresh_link_friends(&self) {
        if let Slot::Running(r) = &*self.lock() {
            r.host.refresh_friends();
        }
    }

    pub fn link_change(&self, pack: Option<(&str, Option<bool>)>, default: Option<bool>) -> Res<Value> {
        {
            let mut prefs = self.link_prefs.lock().map_err(|_| "Настройки VORDA Link недоступны.")?;
            let mut next = prefs.clone();
            next.change(pack, default);
            next.save(&self.link_path)?;
            *prefs = next;
            let mut slot = self.lock();
            if let Slot::Running(r) = &mut *slot {
                if pack.is_some_and(|(id, on)| id == r.slug && on == Some(false)) {
                    r.host.temporary = false;
                }
                if !prefs.allows(&r.slug) && !r.host.temporary {
                    r.host.reset_sharing();
                }
            }
        }
        Ok(self.link_state())
    }

    pub fn link_auto_open(&self, on: bool) -> bool {
        let prefs = self.link_prefs.lock().map(|p| p.clone()).unwrap_or_default();
        let mut slot = self.lock();
        let Slot::Running(r) = &mut *slot else { return false };
        if on && prefs.own(&r.slug) == Some(false) {
            return false;
        }
        r.host.temporary = on;
        if !on && !prefs.allows(&r.slug) {
            r.host.reset_sharing();
        }
        true
    }

    /// «Открыть мир друзьям». Блокирующий вызов (до 20 с) — из spawn_blocking.
    pub fn link_open(&self, confirm: bool) -> Res<Value> {
        let since = {
            let mut slot = self.lock();
            let Slot::Running(r) = &mut *slot else { return Ok(json!({"error": "Сначала запусти игру и зайди в свой мир."})) };
            if confirm {
                if let Ok(mut prefs) = self.link_prefs.lock() {
                    if !prefs.allows(&r.slug) {
                        let mut next = prefs.clone();
                        next.change(Some((&r.slug, Some(true))), None);
                        next.save(&self.link_path)?;
                        *prefs = next;
                    }
                }
            }
            let allowed = self.link_prefs.lock().map(|p| p.allows(&r.slug)).unwrap_or(false);
            let mut reply = r.host.request(allowed);
            if reply["ask"] == "link" {
                reply["pack"] = json!(r.name);
            }
            if reply["pending"] != true {
                return Ok(reply);
            }
            r.since
        };
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            {
                let mut slot = self.lock();
                let Slot::Running(r) = &mut *slot else { return Ok(json!({"error": "Minecraft уже закрыт."})) };
                let allowed = self.link_prefs.lock().map(|p| p.allows(&r.slug)).unwrap_or(false);
                if r.since != since || r.stopped || !(r.host.temporary || allowed) {
                    return Ok(json!({"error": "Открытие мира отменено."}));
                }
                r.host.tick(allowed, true);
                if let Some(reply) = r.host.progress() {
                    return Ok(reply);
                }
            }
            if std::time::Instant::now() >= deadline {
                return Ok(json!({"error": "VORDA Link отвечает слишком долго. Нажми «Повторить».", "reason": "timeout", "retry": true}));
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    }
}

const GL_PREFIX: &str = "[opengl] ";

/// Режим окна игры: настройка сборки, иначе общая. (полный экран, ширина, высота)
pub fn window_mode(prefs: &Preferences, settings: &library::PackSettings) -> (bool, u32, u32) {
    let mode = if settings.game_window == "inherit" { prefs.game_window.as_str() } else { settings.game_window.as_str() };
    let (w, h) = if settings.game_width > 0 && settings.game_height > 0 { (settings.game_width, settings.game_height) } else { (prefs.game_width, prefs.game_height) };
    (mode == "fullscreen", w, h)
}

/// Записывает `ключ:значение` в options.txt сборки (остальные строки — как были).
pub fn set_option(dir: &Path, key: &str, value: &str) {
    let path = dir.join("options.txt");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut found = false;
    let mut lines: Vec<String> = text
        .lines()
        .map(|line| {
            if line.split_once(':').is_some_and(|(k, _)| k == key) {
                found = true;
                format!("{key}:{value}")
            } else {
                line.to_string()
            }
        })
        .collect();
    if !found {
        lines.push(format!("{key}:{value}"));
    }
    let _ = std::fs::write(path, lines.join(newline) + newline);
}
const MODS_PREFIX: &str = "[mods] ";
const JAVA_PREFIX: &str = "[java] ";

/// Подходит ли Java: для Java 8 (≤ 1.16) нужна ровно 8 (Forge 1.12.2 падает на 9+), для новых — не ниже нужной.
pub fn java_fits(actual: u32, required: u32) -> bool {
    if required <= 8 { actual == 8 } else { actual >= required }
}
const NEXUS_HANG_MS: u64 = 4 * 60 * 1000;

pub(crate) fn is_nexus(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("vorda_nexus") || n.contains("vorda nexus") || n.contains("vorda-nexus")
}

fn good_launches(dir: &Path) -> u64 {
    util::read_json::<Value>(&dir.join(".vorda").join("launches.json"), 4096).ok().flatten().and_then(|v| v["good"].as_u64()).unwrap_or(0)
}

fn count_good_launch(dir: &Path) {
    let _ = util::write_json(&dir.join(".vorda").join("launches.json"), &json!({"good": good_launches(dir) + 1, "at": util::iso_now()}));
}

/// Порт мира, открытого для сети: «Started serving on N» (1.13+), «Started on N» (1.7–1.12), агент VORDA.
pub fn lan_port(line: &str) -> Option<u16> {
    let message = game_message(line)?;
    let rest = message.strip_prefix("Started serving on ").or_else(|| message.strip_prefix("Started on "))?;
    let digits: String = rest.trim().chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<u16>().ok().filter(|p| *p > 0)
}

/// The message of a game log line: the text after the logger header (`[…/INFO]: ` or `[…] [logger/]: `), unless it is
/// chat. Another player could otherwise type «Connecting to evil.host, 1» or «Started serving on 1» in chat and
/// change the server or port the launcher shows and shares (security audit 19.11; link/lifecycle.rs does the same).
fn game_message(line: &str) -> Option<&str> {
    let (_, message) = line.split_once("]: ")?;
    (!message.starts_with("[CHAT]") && !message.starts_with("[System] [CHAT]")).then_some(message)
}

pub(crate) fn log_line(dir: &Path, text: &str) {
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("logs").join("vorda-launch.log")) {
        let _ = writeln!(file, "{text}");
    }
}

/// Автонастройка перед запуском: auto/weak — применить профиль; off — вернуть значения игрока, если бэкап есть.
fn apply_tuning(dir: &Path, minecraft: &str, mode: &str) {
    let result = match mode {
        "auto" | "weak" => crate::load_tuning_profiles().into_iter().find(|p| p.id == mode).map(|p| crate::tuning::apply(dir, minecraft, &p).map(|_| ())),
        _ => crate::tuning::current(dir).map(|_| crate::tuning::restore(dir).map(|_| ())),
    };
    if let Some(Err(e)) = result {
        log_line(dir, &format!("[VORDA] автонастройка: {e}"));
    }
}

#[allow(clippy::too_many_arguments)]
fn build_crash_report(
    dir: &Path,
    slug: &str,
    found: &crate::crash::CrashFile,
    code: i32,
    since: u64,
    heap_mb: u32,
    max_heap_mb: u32,
    java_major: u32,
    minecraft: &str,
    loader: Option<&str>,
) -> Value {
    let text = found.path.as_deref().and_then(|p| util::read_tail(p, 512 * 1024)).unwrap_or_default();
    // Если упал не по crash-report, добавим хвост latest.log — там обычно причина.
    let text = if found.kind == "crash" {
        // Мод не загрузился — в отчёте лишь следствие (08.12, Avaloria: Meadow → «FTB Quests theme file is missing»).
        // Причина есть только в latest.log, добавляем её к отчёту.
        match util::read_tail(&dir.join("logs").join("latest.log"), 2 * 1024 * 1024).as_deref().and_then(crate::crash::loading_errors) {
            Some(errors) => format!("{errors}\n{text}"),
            None => text,
        }
    } else {
        let latest = util::read_tail(&dir.join("logs").join("latest.log"), 256 * 1024).unwrap_or_default();
        format!("{text}\n{latest}")
    };
    let ctx = crate::crash::Context {
        heap_mb,
        max_heap_mb,
        java_major: Some(java_major),
        minecraft: Some(minecraft.into()),
        loader: loader.map(str::to_owned),
        mods: crate::content::mods_index(dir).unwrap_or_default(),
    };
    let mut diagnoses = crate::crash::analyze(&text, &ctx);
    changed_mod_first(dir, &mut diagnoses);
    resolve_broken_config(dir, &text, &mut diagnoses);
    // «Выключить шейдеры» — только если они в сборке включены, иначе кнопка ничего не сделает.
    if !crate::maintenance::shaders_on(dir) {
        for d in diagnoses.iter_mut() {
            d.actions.retain(|a| *a != crate::crash::FixAction::DisableShaders);
        }
    }
    // L11: без «Причину определить не удалось» — что известно по коду выхода и действие, которое поможет.
    if diagnoses.is_empty() {
        let mut d = crate::crash::fallback(found.kind, code, &text, &ctx);
        if !crate::maintenance::shaders_on(dir) {
            d.actions.retain(|a| *a != crate::crash::FixAction::DisableShaders);
        }
        diagnoses.push(d);
    }
    let name = library::read_manifest(dir).ok().and_then(|m| m.get("name").and_then(Value::as_str).map(str::to_owned));
    // Хвост журнала запуска (для кода ≠ 0 без отчёта о краше причина часто только там).
    let launch_tail = util::read_tail(&dir.join("logs").join("vorda-launch.log"), 64 * 1024).unwrap_or_default();
    let log_tail = launch_tail.lines().rev().take(60).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("
");
    json!({
        "name": name,
        "logTail": crate::redact::redact_log(&log_tail),
        "id": format!("{slug}-{}", util::time_ms()),
        "slug": slug,
        "kind": found.kind,
        "code": code,
        "ranForMs": util::time_ms().saturating_sub(since),
        "title": crate::crash::title_for(found.kind, &diagnoses),
        "at": util::iso_now(),
        "minecraft": minecraft,
        "loader": loader,
        "diagnoses": diagnoses,
        "excerpt": crate::redact::redact_log(&crate::crash::excerpt(&text, 40)),
    })
}

/// Разбор последнего лога сборки по запросу (вкладка «Краш»).
pub fn analyze_slug(layout: &Layout, slug: &str, prefs: &Preferences) -> Res<Option<Value>> {
    let dir = library::instance_dir(layout, slug)?;
    if let Some(saved) = util::read_json::<Value>(&dir.join(".vorda").join("last-crash.json"), 2 * 1024 * 1024)? {
        return Ok(Some(saved));
    }
    let Some(found) = crate::crash::find_crash(&dir, 0, 1, false).filter(|f| f.path.is_some()) else { return Ok(None) };
    let manifest = library::read_manifest(&dir)?;
    let mc = manifest.get("minecraft").and_then(Value::as_str).unwrap_or_default().to_string();
    let loader = manifest.get("loader").and_then(Value::as_str).map(str::to_owned);
    let plan = memory_plan(prefs, &library::read_settings(&dir), library::count_mods(&dir), crate::system::memory_mb().0, CardMemory::default());
    Ok(Some(build_crash_report(&dir, slug, &found, 1, found.at_ms, plan.heap_mb, plan.max_heap_mb, 0, &mc, loader.as_deref())))
}

/// «Повреждён файл настроек мода»: путь из журнала сверяем с диском, а если его нет — ищем испорченный файл сами
/// (номер строки из ошибки Gson помогает найти файл, который начинается правильно). Нашли — кнопка «Сбросить» на
/// каждый файл и уверенность выше; не нашли — честно говорим об этом. Жалоба игрока (22.11).
pub fn resolve_broken_config(dir: &Path, text: &str, diagnoses: &mut [crate::crash::Diagnosis]) {
    use crate::crash::FixAction;
    let Some(d) = diagnoses.iter_mut().find(|d| d.id == "config-broken") else { return };
    let named = d.actions.iter().find_map(|a| match a {
        FixAction::ResetConfig { path } if !path.is_empty() && util::safe_relative(path).is_some_and(|p| dir.join(p).is_file()) => Some(path.clone()),
        _ => None,
    });
    let files = match &named {
        Some(p) => vec![p.clone()],
        None => crate::maintenance::broken_configs(dir, gson_error_line(text)),
    };
    if files.is_empty() {
        d.actions.retain(|a| !matches!(a, FixAction::ResetConfig { .. }));
        if !d.actions.contains(&FixAction::OpenLogs) {
            d.actions.push(FixAction::OpenLogs);
        }
        d.confidence = d.confidence.min(0.45);
        d.explain = "Какой-то мод не смог прочитать свой файл настроек, но испорченный файл в папке config лаунчер не нашёл. \
                     «Исправить с VORDA AI» прочитает журнал целиком и подскажет, какой файл сбросить."
            .into();
    } else {
        if named.is_none() {
            d.explain = format!(
                "Испорчен файл настроек {} — обычно после вылета или выключения ПК во время сохранения. Сбрось его: мод создаст файл заново, копия старого останется в папке сборки.",
                files.join(", ")
            );
        }
        d.actions = files.into_iter().map(|path| FixAction::ResetConfig { path }).chain([FixAction::OpenLogs]).collect();
        d.confidence = d.confidence.max(0.9);
    }
    diagnoses.sort_by(|a, b| b.confidence.partial_cmp(&a.confidence).unwrap_or(std::cmp::Ordering::Equal));
}

/// «Expected BEGIN_OBJECT but was STRING at line 9 column 1» → 9.
fn gson_error_line(text: &str) -> Option<usize> {
    let lower = text.to_ascii_lowercase();
    let at = lower.find("but was ")?;
    // 120 байт после «but was», но не посреди буквы (в журнале бывает кириллица — срез по байтам упал бы)
    let end = (at + 120..=lower.len()).find(|&i| lower.is_char_boundary(i)).unwrap_or(lower.len());
    let rest = &lower[at..end];
    let p = rest.find(" at line ")? + " at line ".len();
    rest[p..].split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

/// Если в диагнозе назван мод, а его файл отличается от установленного (или пропал) — первым пунктом
/// «Восстановить файл»: часто это не конфликт, а испорченный или подменённый jar.
pub fn changed_mod_first(dir: &Path, diagnoses: &mut Vec<crate::crash::Diagnosis>) {
    let expected = crate::install::expected_files(dir);
    if expected.is_empty() {
        return;
    }
    let mut broken = Vec::new();
    for diagnosis in diagnoses.iter() {
        for action in &diagnosis.actions {
            let crate::crash::FixAction::DisableMod { file } = action else { continue };
            let rel = format!("mods/{file}");
            let Some(entry) = expected.iter().find(|e| e.path.eq_ignore_ascii_case(&rel)) else { continue };
            let Some(sha) = &entry.sha1 else { continue };
            let path = dir.join("mods").join(file);
            if util::sha1_file(&path).as_deref() != Some(sha.as_str()) && !broken.contains(file) {
                broken.push(file.clone());
            }
        }
    }
    if broken.is_empty() {
        return;
    }
    diagnoses.insert(
        0,
        crate::crash::Diagnosis {
            id: "mod-changed".into(),
            title: "Файл мода изменён или повреждён".into(),
            explain: format!(
                "{} отличается от того, что поставил лаунчер. Восстанови файл — это быстрее, чем выключать мод.",
                broken.join(", ")
            ),
            confidence: 0.95,
            mods: broken,
            actions: vec![crate::crash::FixAction::Repair],
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// жалоба игрока (22.11): путь в журнале не назван — разбор вылета сам находит испорченный файл и даёт кнопку на него;
    /// не нашёл — честно понижает уверенность вместо кнопки, которая ничего не сделает.
    #[test]
    fn broken_config_diagnosis_finds_the_file() {
        use crate::crash::{Diagnosis, FixAction};
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        std::fs::create_dir_all(dir.join("config").join("xaero")).unwrap();
        std::fs::write(dir.join("config/xaero/minimap.json"), b"\0\0\0").unwrap();
        let diag = || Diagnosis { id: "config-broken".into(), title: String::new(), explain: String::new(), confidence: 0.6, mods: vec![], actions: vec![FixAction::ResetConfig { path: String::new() }, FixAction::OpenLogs] };
        let other = Diagnosis { id: "missing-library".into(), title: String::new(), explain: String::new(), confidence: 0.7, mods: vec![], actions: vec![] };
        let log = "java.lang.IllegalStateException: Expected BEGIN_OBJECT but was STRING at line 1 column 1 path $";
        let mut list = vec![other.clone(), diag()];
        resolve_broken_config(dir, log, &mut list);
        assert_eq!(list[0].id, "config-broken");
        assert_eq!(list[0].actions, vec![FixAction::ResetConfig { path: "config/xaero/minimap.json".into() }, FixAction::OpenLogs]);
        assert!(list[0].explain.contains("config/xaero/minimap.json"));
        std::fs::remove_file(dir.join("config/xaero/minimap.json")).unwrap();
        let mut list = vec![other, diag()];
        resolve_broken_config(dir, log, &mut list);
        let d = list.iter().find(|d| d.id == "config-broken").unwrap();
        assert_eq!(d.actions, vec![FixAction::OpenLogs]);
        assert!(d.confidence < 0.5);
        assert_eq!(gson_error_line("Expected BEGIN_OBJECT but was STRING at line 9 column 1 path $"), Some(9));
    }

    #[test]
    fn memory_never_exceeds_ram_minus_two() {
        let prefs = Preferences::default();
        let settings = library::PackSettings::default();
        let plan = memory_plan(&prefs, &settings, 251, 32768, CardMemory::default());
        assert_eq!(plan.heap_mb, 10240);
        let plan = memory_plan(&prefs, &settings, 251, 8192, CardMemory::default());
        assert_eq!(plan.heap_mb, 6144);
        assert!(plan.warning.is_some());
        let manual = Preferences { memory_mode: "manual".into(), memory_mb: 24576, ..Preferences::default() };
        let plan = memory_plan(&manual, &settings, 50, 8192, CardMemory::default());
        assert_eq!(plan.heap_mb, 6144);
        let own = library::PackSettings { memory_mode: "manual".into(), memory_mb: 3072, ..library::PackSettings::default() };
        assert_eq!(memory_plan(&prefs, &own, 10, 16384, CardMemory::default()).heap_mb, 3072);
        // ПК на 2 ГБ: не больше 1 ГБ (старый лаунчер давал 2 ГБ — больше, чем «RAM − 2»).
        assert_eq!(memory_plan(&prefs, &settings, 0, 2048, CardMemory::default()).heap_mb, 1024);
    }

    #[test]
    fn nexus_names_and_launch_counter() {
        assert!(is_nexus("VORDA Nexus") && is_nexus("vorda_nexus") && !is_nexus("Nexus Core"));
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(good_launches(dir.path()), 0);
        count_good_launch(dir.path());
        count_good_launch(dir.path());
        assert_eq!(good_launches(dir.path()), 2);
        // Код выхода Windows 4294967295 приходит из ExitStatus::code() как −1 (i32), а не беззнаковым числом.
        assert_eq!(0xFFFF_FFFFu32 as i32, -1);
        assert_eq!(3_489_660_927u32 as i32, -805_306_369);
    }

    #[test]
    fn changed_mod_comes_first_with_repair() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("mods")).unwrap();
        std::fs::write(dir.path().join("mods").join("create.jar"), b"tampered").unwrap();
        util::write_json(&dir.path().join(".vorda").join("files.json"), &json!({"files": [{"path": "mods/create.jar", "sha1": "aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d"}]})).unwrap();
        let mut diagnoses = vec![crate::crash::Diagnosis {
            id: "mixin".into(), title: "t".into(), explain: "e".into(), confidence: 0.8,
            mods: vec!["Create".into()], actions: vec![crate::crash::FixAction::DisableMod { file: "create.jar".into() }],
        }];
        changed_mod_first(dir.path(), &mut diagnoses);
        assert_eq!(diagnoses[0].id, "mod-changed");
        assert_eq!(diagnoses[0].actions, vec![crate::crash::FixAction::Repair]);
    }

    #[test]
    fn card_memory_wins_and_heap_reaches_xmx() {
        let prefs = Preferences::default();
        let settings = library::PackSettings::default();
        let card = CardMemory { min: Some(5120), recommended: Some(7168) };
        let plan = memory_plan(&prefs, &settings, 40, 16384, card);
        assert_eq!((plan.heap_mb, plan.need_mb, plan.source), (7168, 7168, "catalog"));
        assert!(plan.warning.is_none());
        let tight = memory_plan(&prefs, &settings, 40, 7168, card);
        assert!(tight.warning.as_deref().is_some_and(|w| w.contains("будет тяжело")), "{tight:?}");
        // Показанное число = реальный -Xmx командной строки.
        let dir = tempfile::tempdir().unwrap();
        let layout = runtime::Layout::new(dir.path());
        let version: runtime::version::VersionJson = serde_json::from_value(json!({
            "id": "1.20.1", "mainClass": "net.minecraft.client.main.Main",
            "downloads": {"client": {"url": "https://piston-data.mojang.com/c.jar", "sha1": "b", "size": 3}},
            "arguments": {"game": [], "jvm": ["-cp", "${classpath}"]}
        })).unwrap();
        let resolved = runtime::version::merge(vec![version]);
        let jar = layout.minecraft.join("versions").join("1.20.1").join("1.20.1.jar");
        std::fs::create_dir_all(jar.parent().unwrap()).unwrap();
        std::fs::write(&jar, b"x").unwrap();
        let auth = launch::Auth { name: "Steve".into(), uuid: "0".repeat(32), token: "0".into(), user_type: "legacy".into(), xuid: String::new() };
        let options = launch::Options { heap_mb: plan.heap_mb, window: Some((1600, 900)), ..launch::Options::default() };
        let line = launch::build(&layout, &resolved, Path::new("javaw.exe"), dir.path(), dir.path(), &auth, &options).unwrap();
        assert!(line.args.contains(&format!("-Xmx{}M", plan.heap_mb)), "{:?}", line.args);
        let joined = line.args.join(" ");
        assert!(joined.contains("--width 1600 --height 900"), "{joined}");
        let full = launch::Options { heap_mb: 2048, fullscreen: true, ..launch::Options::default() };
        let line = launch::build(&layout, &resolved, Path::new("javaw.exe"), dir.path(), dir.path(), &auth, &full).unwrap();
        assert!(line.args.iter().any(|a| a == "--fullscreen"));
    }

    #[test]
    fn window_mode_and_options() {
        let prefs = Preferences { game_window: "window".into(), game_width: 1600, game_height: 900, ..Preferences::default() };
        let mut settings = library::PackSettings::default();
        assert_eq!(window_mode(&prefs, &settings), (false, 1600, 900));
        settings.game_window = "fullscreen".into();
        assert!(window_mode(&prefs, &settings).0);
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("options.txt"), "version:3465\r\nfullscreen:false\r\nkey_key.attack:key.mouse.left\r\n").unwrap();
        set_option(dir.path(), "fullscreen", "true");
        let text = std::fs::read_to_string(dir.path().join("options.txt")).unwrap();
        assert_eq!(text, "version:3465\r\nfullscreen:true\r\nkey_key.attack:key.mouse.left\r\n");
    }

    #[test]
    fn streak_is_sent_once_after_15_minutes_of_a_moscow_day() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("streak.json");
        // 20:59 UTC = 23:59 МСК — ещё 19-е по Москве.
        let evening = util::ms_from_iso("2026-11-19T20:59:00Z").unwrap();
        assert_eq!(msk_day(evening), "2026-11-19");
        assert_eq!(msk_day(evening + 60_000), "2026-11-20"); // 00:00 МСК — новые сутки
        assert!(!streak_add(&path, evening, 10 * 60_000));
        // Полночь по Москве: сутки сменились, 10 минут вчерашних не считаются.
        let morning = evening + 3_600_000;
        assert!(!streak_add(&path, morning, 10 * 60_000));
        assert!(streak_add(&path, morning, 5 * 60_000)); // 15 минут — пора
        // Нет сети — повторяем, пока не отправится; потом за эти сутки больше нет.
        assert!(streak_add(&path, morning, 30_000));
        streak_sent(&path, morning);
        assert!(!streak_add(&path, morning, 30_000));
        // Следующие сутки — снова с нуля.
        assert!(!streak_add(&path, morning + 24 * 3_600_000, 60_000));
    }

    /// L13: событие подготовки несёт байты (экран запуска показывает МБ/с), без размера — только счётчик.
    #[test]
    fn progress_event_carries_bytes() {
        let v = serde_json::to_value(progress_event("p", "assets", 3, 10, 5_000, 20_000)).unwrap();
        assert_eq!((v["done"].as_u64(), v["total"].as_u64(), v["bytes"].as_u64(), v["bytesTotal"].as_u64()), (Some(3), Some(10), Some(5_000), Some(20_000)));
        let v = serde_json::to_value(progress_event("p", "java", 1, 2, 7, 0)).unwrap();
        assert!(v.get("bytes").is_none() && v.get("bytesTotal").is_none());
        assert_eq!(v["done"], 1);
    }

    #[test]
    fn java_versions() {
        assert!(java_fits(21, 21) && java_fits(21, 17) && java_fits(8, 8));
        assert!(!java_fits(17, 21) && !java_fits(17, 8) && !java_fits(11, 17));
    }

    #[test]
    fn lan_lines() {
        assert_eq!(lan_port("[12:00:00] [Server thread/INFO]: Started serving on 51234"), Some(51234));
        assert_eq!(lan_port("[12:00:00] [Server thread/INFO]: Started on 25565"), Some(25565));
        assert_eq!(lan_port("Starting integrated minecraft server"), None);
        assert_eq!(lan_port("[18Nov2026 12:00:00.000] [Render thread/INFO] [net.minecraft.client.server.IntegratedServer/]: Started serving on 51234"), Some(51234));
        // Security audit 19.11: chat cannot fake the port or the server address.
        assert_eq!(lan_port("[12:00:00] [Render thread/INFO]: [CHAT] <Evil> Started serving on 1"), None);
        assert_eq!(lan_port("[12:00:00] [Render thread/INFO] [minecraft/ChatComponent]: [CHAT] Started serving on 1"), None);
        assert_eq!(game_message("[12:00:00] [Render thread/INFO]: [CHAT] <Evil> Connecting to evil.host, 25565"), None);
        assert_eq!(
            game_message("[12:00:00] [Server Connector #1/INFO]: Connecting to mc.playvorda.ru, 25565").and_then(|m| m.strip_prefix("Connecting to ")),
            Some("mc.playvorda.ru, 25565")
        );
    }
}

