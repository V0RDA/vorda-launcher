//! Жизненный цикл «Открыть мир друзьям» в запущенной игре: разбор строк журнала Minecraft,
//! запрос LAN-агенту, подключение к ретранслятору с повторами, и настройки link-prefs.json.

use super::{
    host::{request_world, LanReply, RelaySession},
    LinkAccount,
};
use crate::util::{self, Cancel};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    borrow::Cow,
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU8, Ordering},
        mpsc::{self, Receiver, TryRecvError},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

const JOIN_WORLD: &str = "Зайди в одиночный мир — и VORDA откроет его друзьям.";
const OPEN_MANUALLY: &str = "Открой мир в игре: Esc → «Открыть для сети» → «Открыть мир для сети».";
const ACCOUNT_REQUIRED: &str = "Войди в аккаунт VORDA, чтобы открыть мир друзьям.";
const PREFS_LIMIT: u64 = 256 * 1024;
/// Как часто сообщать хозяину, что друг не поместился в мир.
const FULL_EVERY_MS: u64 = 30_000;
/// Пауза после входа в мир перед просьбой агенту открыть его (мир должен догрузиться).
/// Пауза после входа в мир перед «Открыть для сети» (29.11, краш хозяина пати: сервер пишет «logged in» раньше, чем у
/// клиента появляется игрок, а publishServer сразу обращается к нему). Действует и на нажатие кнопки.
const OPEN_DELAY: Duration = Duration::from_millis(3000);
/// Сколько раз сам повторить, если агент ответил «мир ещё не готов».
const NO_WORLD_RETRIES: u32 = 5;

/// Имя сборки в link-prefs.json — как `SLUG` в Electron (`^[\w.-]{1,80}$`).
fn pref_slug(slug: &str) -> bool {
    (1..=80).contains(&slug.len()) && slug.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}

/// `<профиль>/link-prefs.json`: `{"default": bool, "packs": {slug: bool}}` — формат Electron.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Preferences {
    default: bool,
    packs: BTreeMap<String, bool>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self { default: true, packs: BTreeMap::new() }
    }
}

impl Preferences {
    /// Читает настройки; повреждённые или чужие записи пропускаются по одной, а не обнуляют весь файл.
    pub fn load(path: &Path) -> Self {
        let mut prefs = Self::default();
        if !util::real_file(path) {
            return prefs;
        }
        let Ok(Some(raw)) = util::read_json::<Value>(path, PREFS_LIMIT) else {
            return prefs;
        };
        if let Some(default) = raw.get("default").and_then(Value::as_bool) {
            prefs.default = default;
        }
        if let Some(packs) = raw.get("packs").and_then(Value::as_object) {
            prefs.packs = packs
                .iter()
                .filter(|(slug, _)| pref_slug(slug))
                .filter_map(|(slug, on)| on.as_bool().map(|on| (slug.clone(), on)))
                .collect();
        }
        prefs
    }

    pub fn save(&self, path: &Path) -> util::Res<()> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|_| "Не удалось сохранить настройки VORDA Link.")?;
        util::atomic_write(path, &bytes).map_err(|_| "Не удалось сохранить настройки VORDA Link.".into())
    }

    /// `pack`: (slug, Some(on)) — выбор для сборки, (slug, None) — вернуть к общему; `default` — общий выбор.
    pub fn change(&mut self, pack: Option<(&str, Option<bool>)>, default: Option<bool>) {
        if let Some((slug, on)) = pack.filter(|(slug, _)| pref_slug(slug)) {
            match on {
                Some(on) => {
                    self.packs.insert(slug.into(), on);
                }
                None => {
                    self.packs.remove(slug);
                }
            }
        }
        if let Some(on) = default {
            self.default = on;
        }
    }

    /// Собственный выбор сборки: Some(true/false) или None — следует общему.
    pub fn own(&self, slug: &str) -> Option<bool> {
        self.packs.get(slug).copied()
    }

    pub fn allows(&self, slug: &str) -> bool {
        self.own(slug).unwrap_or(self.default)
    }
}

type Failure = (&'static str, String);
type Result<T> = std::result::Result<T, Failure>;

/// Фоновая задача; Drop отменяет её (поток сам завершится по признаку отмены).
struct Work<T> {
    cancel: Cancel,
    result: Receiver<Result<T>>,
}

impl<T: Send + 'static> Work<T> {
    fn start(task: impl FnOnce(&Cancel) -> Result<T> + Send + 'static) -> Result<Self> {
        let cancel = Cancel::new();
        let flag = cancel.clone();
        let (send, result) = mpsc::channel();
        thread::Builder::new()
            .name("vorda-link-worker".into())
            .spawn(move || {
                // Если задачу уже бросили, результат (например, сессия ретранслятора) закроется здесь же.
                let _ = send.send(task(&flag));
            })
            .map_err(|_| ("offline", "Не удалось запустить VORDA Link.".into()))?;
        Ok(Self { cancel, result })
    }

    fn finished(&self) -> Option<Result<T>> {
        match self.result.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(("offline", "VORDA Link прервался.".into()))),
        }
    }
}

impl<T> Drop for Work<T> {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Full {
    friends: u8,
    at: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    server: Option<String>,
    lan: Option<u16>,
    lan_by_hand: bool,
    can_open_world: bool,
    auto_open_world: bool,
    link: Option<String>,
    link_state: &'static str,
    link_error: Option<String>,
    link_reason: Option<&'static str>,
    link_retry_at: Option<u64>,
    link_full: Option<Full>,
    link_pack_on: bool,
    link_own: Option<bool>,
    /// "any" — друзья и без лицензии (в сборке Nexus 1.1.1+); "licensed" — только с лицензией.
    guests: &'static str,
    nexus_offer: bool,
    /// Кроссплей: адрес для друзей с Bedrock («playvorda.ru:19132»), когда мир открыт и для них.
    bedrock: Option<String>,
    /// Кто сейчас в мире хозяина (по строкам сервера «<ник> joined/left the game», 30.11 — обращение №5): пати
    /// показывает «В мире» вместо вечного «Принял, заходит».
    in_world: Vec<String>,
}

impl View {
    pub fn state(&self) -> Value {
        json!({"state":self.link_state,"address":self.link,"port":self.lan,"error":self.link_error,
            "reason":self.link_reason,"retryAt":self.link_retry_at,"full":self.link_full,
            "guests":self.guests,"nexusOffer":self.nexus_offer,"bedrock":self.bedrock,"inWorld":self.in_world})
    }
}

pub struct Host {
    root: PathBuf,
    game: PathBuf,
    account: Arc<dyn LinkAccount>,
    owner: String,
    nickname: String,
    agent: bool,
    eligible: bool,
    /// Мир открыт друзьям только на эту игру (лобби, «Позвать» с подтверждением).
    pub temporary: bool,
    /// Игрок нажал «Открыть друзьям» в этом мире (аудит безопасности п. 2а: без этого мир не уходит друзьям).
    requested: bool,
    /// В сборке Nexus 1.1.1+: можно писать link-host.json (друзья без лицензии). Иначе файла нет.
    pub offline_friends: bool,
    /// Nexus в сборке нет, но она его поддерживает: интерфейс предлагает «Добавить VORDA Nexus».
    pub nexus_offer: bool,
    /// Ник игрового аккаунта хозяина (Microsoft/Ely.by/офлайн): вместе с VORDA-ником никогда не попадает в
    /// link-host.json — иначе гость вошёл бы в мир под ником хозяина (аудит R2-2).
    pub game_nick: String,
    /// Версия ванильного мира, который можно открыть и друзьям с Bedrock (Geyser на шлюзе VORDA, только
    /// `host::BEDROCK_JAVA`). None — обычный мир. Включается само, без галочки: игроку ничего не нужно настраивать.
    pub crossplay: Option<String>,
    server: Option<String>,
    world_since: Option<Instant>,
    lan: Option<u16>,
    lan_by_hand: bool,
    asked: bool,
    opening: Option<Work<LanReply>>,
    connecting: Option<Work<RelaySession>>,
    relay: Option<RelaySession>,
    problem: Option<Failure>,
    retry_at: Option<(Instant, u64)>,
    retries: u32,
    full_signal: Arc<AtomicU8>,
    full: Option<Full>,
    log_thread: Option<GameThread>,
    /// Игроки в мире хозяина (кроме него самого).
    in_world: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GameThread {
    Server,
    Client,
}

impl Host {
    /// `joined` — адрес сервера/мира друга, куда игра входит сразу; `auto_open` — открыть мир на эту игру.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        root: PathBuf,
        game: PathBuf,
        account: Arc<dyn LinkAccount>,
        identity: (String, String),
        eligible: bool,
        agent: bool,
        joined: Option<String>,
        auto_open: bool,
    ) -> Self {
        let (owner, nickname) = identity;
        Self {
            root,
            game,
            account,
            owner,
            nickname,
            agent,
            eligible,
            temporary: auto_open,
            requested: false,
            offline_friends: false,
            nexus_offer: false,
            game_nick: String::new(),
            crossplay: None,
            server: joined,
            world_since: None,
            lan: None,
            lan_by_hand: false,
            asked: false,
            opening: None,
            connecting: None,
            relay: None,
            problem: None,
            in_world: Vec::new(),
            retry_at: None,
            retries: 0,
            full_signal: Arc::new(AtomicU8::new(u8::MAX)),
            full: None,
            log_thread: None,
        }
    }

    pub fn view(&self, allowed: bool, own: Option<bool>) -> View {
        let opened = self.relay.as_ref().filter(|relay| relay.is_open());
        View {
            server: self.server.clone(),
            lan: self.lan,
            lan_by_hand: self.lan_by_hand,
            can_open_world: self.agent,
            auto_open_world: allowed || self.temporary,
            link: opened.map(RelaySession::address),
            link_state: if opened.is_some() {
                "open"
            } else if self.problem.is_some() {
                "error"
            } else if self.connecting.is_some() || self.opening.is_some() {
                "connecting"
            } else {
                "off"
            },
            link_error: self.problem.as_ref().map(|(_, text)| text.clone()),
            link_reason: self.problem.as_ref().map(|(reason, _)| *reason),
            link_retry_at: self.retry_at.map(|(_, at)| at),
            link_full: self.full.clone(),
            link_pack_on: allowed || self.temporary,
            guests: if self.offline_friends { "any" } else { "licensed" },
            nexus_offer: self.nexus_offer,
            link_own: own,
            bedrock: opened.and_then(|relay| relay.bedrock_address().map(str::to_owned)),
            in_world: self.in_world.clone(),
        }
    }

    /// Закрывает доступ друзей: отменяет открытие, рвёт связь с ретранслятором.
    pub fn reset_sharing(&mut self) {
        self.opening = None;
        self.reset_relay();
        self.asked = false;
        clear_link_host(&self.game);
    }

    /// 01.12 («Поиск пати»): гостей стало больше (участник лобби вступил в пати), а мир уже открыт друзьям —
    /// переписать link-host.json (мод VORDA Link перечитывает его раз в секунду). Мир не открыт — список напишет открытие.
    pub fn refresh_friends(&self) {
        let sharing = self.relay.is_some() || self.connecting.is_some() || self.opening.is_some();
        if !self.offline_friends || self.world_since.is_none() || !sharing {
            return;
        }
        let (game, account, nicks) = (self.game.clone(), Arc::clone(&self.account), [self.nickname.clone(), self.game_nick.clone()]);
        let _ = std::thread::Builder::new().name("vorda-link-friends".into()).spawn(move || {
            write_link_host(&game, &account.link_friends(), &[nicks[0].as_str(), nicks[1].as_str()], util::time_ms());
        });
    }

    fn reset_relay(&mut self) {
        self.connecting = None;
        // Мир компании: связь живёт, пока не уйдёт последний пакет и «Кому передать хост?» (link/world).
        if let Some(relay) = self.relay.take() {
            drop(super::world::keep_relay(relay, &self.game));
        }
        self.problem = None;
        self.retry_at = None;
        self.retries = 0;
        self.full_signal = Arc::new(AtomicU8::new(u8::MAX));
        self.full = None;
    }

    fn leave_world(&mut self) {
        self.reset_sharing();
        // Новый мир — новое явное «Открыть друзьям».
        self.requested = false;
        self.world_since = None;
        self.lan = None;
        self.lan_by_hand = false;
        self.server = None;
        self.in_world.clear();
    }

    /// Мир открыт для сети на `port`. `by_hand` — игрок открыл сам (Esc → «Открыть для сети»),
    /// а не агент по нашей просьбе. Повторная строка о том же порте не делает «агентский» мир ручным.
    fn set_lan(&mut self, port: u16, by_hand: bool) {
        if self.lan == Some(port) {
            self.lan_by_hand &= by_hand;
            return;
        }
        self.reset_relay();
        self.lan = Some(port);
        self.lan_by_hand = by_hand;
    }

    /// Одна строка журнала игры (stdout): обычный формат log4j, формат Forge/NeoForge
    /// с именем логгера, или XML-событие log4j (две строки).
    pub fn observe(&mut self, line: &str) {
        let line = strip_ansi(line);
        let xml = line.trim_start();
        if xml.starts_with("<log4j:Event ") {
            self.log_thread = xml
                .rsplit_once(" level=\"INFO\" thread=\"")
                .and_then(|(_, thread)| thread.strip_suffix("\">"))
                .and_then(game_thread);
            return;
        }
        if let Some(thread) = self.log_thread.take() {
            if let Some(message) = xml
                .strip_prefix("<log4j:Message><![CDATA[")
                .and_then(|message| message.strip_suffix("]]></log4j:Message>"))
            {
                self.observe_message(thread, message);
                return;
            }
        }
        if let Some((thread, message)) = split_log_line(&line) {
            self.observe_message(thread, message);
        }
    }

    fn observe_message(&mut self, thread: GameThread, message: &str) {
        let is_server = thread == GameThread::Server;
        let is_client = thread == GameThread::Client;
        let server_stopped = is_server
            && (message.starts_with("Starting integrated minecraft server")
                || message.starts_with("Stopping singleplayer server")
                || (self.world_since.is_some() && message.starts_with("Stopping server")));
        let client_left = is_client && (message.starts_with("Disconnecting from server") || message == "Stopping!");
        if server_stopped || client_left {
            self.leave_world();
        } else if is_client && message.starts_with("Connecting to ") {
            if let Some(address) = server_address(message) {
                self.leave_world();
                self.server = Some(address);
            }
        } else if self.eligible
            && is_server
            && self.server.is_none()
            && self.is_host_login(message)
        {
            self.world_since.get_or_insert_with(Instant::now);
        } else if is_server && self.world_since.is_some() && joined_or_left(message).is_some() {
            let (nick, joined) = joined_or_left(message).unwrap_or_default();
            if !nick.eq_ignore_ascii_case(&self.nickname) && !nick.eq_ignore_ascii_case(&self.game_nick) {
                self.in_world.retain(|n| !n.eq_ignore_ascii_case(&nick));
                if joined && self.in_world.len() < 24 {
                    self.in_world.push(nick);
                }
            }
        } else if self.world_since.is_some() {
            // 30.11: 26.x пишет «Published LAN server on port N»; строка мода/агента — «[VORDA] Started serving on N»
            // (на 26.x она приходит через log4j как «[STDOUT]: [VORDA] …») — и то и другое тоже мир, открытый для сети.
            let own = message.strip_prefix("[STDOUT]: ").unwrap_or(message);
            let own = own.strip_prefix("[VORDA] ").unwrap_or(own);
            if let Some(port) = own
                .strip_prefix("Started serving on ")
                .or_else(|| own.strip_prefix("Started on "))
                .or_else(|| own.strip_prefix("Published LAN server on port "))
                .and_then(port_number)
            {
                self.set_lan(port, self.opening.is_none());
            }
        }
    }

    /// «Ник[local…] logged in with entity id» от сервера своего мира. 30.11: ник в игре — ник VORDA (без лицензии)
    /// или ник аккаунта Microsoft/Ely.by (game_nick): раньше сверялся только ник VORDA, и у игроков с лицензией
    /// лаунчер не замечал вход в мир — «Позвать друзей» навсегда отвечало «Зайди в мир», мир не открывался.
    fn is_host_login(&self, message: &str) -> bool {
        [self.nickname.as_str(), self.game_nick.as_str()].iter().filter(|n| !n.is_empty()).any(|nick| {
            message.get(..nick.len()).is_some_and(|head| head.eq_ignore_ascii_case(nick))
                && message[nick.len()..].starts_with('[')
                && message.contains("] logged in with entity id ")
        })
    }

    /// «Позвать друзей»: адрес сразу или `{"pending":true}` — дальше смотреть `progress()`.
    pub fn request(&mut self, allowed: bool) -> Value {
        if let Some(server) = &self.server {
            return json!({"ok":true,"address":server});
        }
        if !allowed && !self.temporary {
            return json!({"ask":"link"});
        }
        if !self.eligible || self.world_since.is_none() {
            return json!({"error":JOIN_WORLD});
        }
        if !self.account.is_current_player(&self.owner, &self.nickname) {
            return json!({"error":ACCOUNT_REQUIRED,"reason":"account"});
        }
        // Явное действие игрока: только теперь мир может уйти друзьям (аудит безопасности п. 2а).
        // Список друзей для Nexus 1.1.1 — до publishServer, т. е. до «Открыть для сети».
        if !self.requested {
            self.requested = true;
            // 30.11: список друзей — запрос к сайту (до 10 с); под блокировкой игры он вешал окно лаунчера. Мир ещё не
            // открыт — список пишет задача открытия (tick, до publishServer); уже открыт — отдельный поток.
            if self.offline_friends && self.lan.is_some() {
                let (game, account, nicks) = (self.game.clone(), Arc::clone(&self.account), [self.nickname.clone(), self.game_nick.clone()]);
                let _ = std::thread::Builder::new().name("vorda-link-friends".into()).spawn(move || {
                    write_link_host(&game, &account.link_friends(), &[nicks[0].as_str(), nicks[1].as_str()], util::time_ms());
                });
            }
        }
        if self.lan.is_none() && !self.agent {
            return json!({"error":OPEN_MANUALLY,"retry":true});
        }
        self.problem = None;
        self.retry_at = None;
        self.retries = 0;
        // Запрос агенту уже идёт — дождёмся его ответа, а не запускаем второй.
        if self.opening.is_none() {
            self.asked = false;
        }
        self.tick(allowed, true);
        json!({"pending":true})
    }

    pub fn progress(&self) -> Option<Value> {
        if let Some(relay) = self.relay.as_ref().filter(|relay| relay.is_open()) {
            return Some(json!({"ok":true,"address":relay.address(),"lan":self.lan}));
        }
        if let Some((reason, error)) = &self.problem {
            return Some(json!({"error":error,"reason":reason,"retry":*reason!="account",
                "retryAt":self.retry_at.map(|(_, at)| at)}));
        }
        if self.world_since.is_none() {
            return Some(json!({"error":JOIN_WORLD}));
        }
        None
    }

    /// Вызывается после чтения журнала. Сам ничего не ждёт: только забирает готовые результаты
    /// фоновых задач и запускает следующие (`_immediate` — раньше «не ждать догрузки мира»; теперь пауза есть всегда).
    pub fn tick(&mut self, allowed: bool, _immediate: bool) {
        // Разрешение VORDA Link для сборки само мир не открывает: нужно «Открыть друзьям» в этом мире
        // или автооткрытие, которое игрок включил сам (temporary).
        // «Мир компании»: этот ПК принял хост — мир открывается друзьям сам, с арендой новой эпохи.
        let company = self.world_since.is_some() && super::world::wants_host(&self.game);
        if !self.eligible || !((allowed && self.requested) || self.temporary || company) || self.world_since.is_none() {
            return;
        }
        if !self.account.is_current_player(&self.owner, &self.nickname) {
            self.reset_sharing();
            self.problem = Some(("account", ACCOUNT_REQUIRED.into()));
            return;
        }
        if let Some(result) = self.opening.as_ref().and_then(Work::finished) {
            self.opening = None;
            if self.lan.is_none() {
                match result {
                    Ok(LanReply::Opened(port)) => self.set_lan(port, false),
                    Ok(LanReply::AlreadyOpen) => {
                        self.problem =
                            Some(("timeout", "Мир открыт, но его порт ещё неизвестен. Нажми «Повторить».".into()))
                    }
                    // Мир ещё догружается (игрока у клиента пока нет) — повторить самим через паузу, а не показывать ошибку.
                    Ok(LanReply::NoWorld) if self.retries < NO_WORLD_RETRIES && self.world_since.is_some() => {
                        self.retries += 1;
                        self.asked = false;
                        self.world_since = Some(Instant::now());
                    }
                    Ok(LanReply::NoWorld) => self.problem = Some(("world", JOIN_WORLD.into())),
                    Err(error) => self.problem = Some(error),
                }
            }
        }
        if let Some(result) = self.connecting.as_ref().and_then(Work::finished) {
            self.connecting = None;
            match result {
                Ok(relay) => {
                    super::world::hosting_started(&self.game, &relay);
                    self.relay = Some(relay);
                    self.retries = 0;
                }
                Err(error) => self.relay_failed(error),
            }
        }
        if self.relay.as_ref().is_some_and(|relay| !relay.is_open()) {
            self.relay = None;
            self.relay_failed(("offline", "Связь с VORDA Link прервалась. Пробуем снова.".into()));
        }
        let full = self.full_signal.swap(u8::MAX, Ordering::AcqRel);
        let now = util::time_ms();
        if full != u8::MAX && self.full.as_ref().is_none_or(|old| now.saturating_sub(old.at) >= FULL_EVERY_MS) {
            self.full = Some(Full { friends: full, at: now });
        }
        if let Some(port) = self.lan {
            if self.relay.is_none()
                && self.connecting.is_none()
                && !self.problem.as_ref().is_some_and(|(reason, _)| *reason == "account")
                && self.retry_at.is_none_or(|(at, _)| at <= Instant::now())
            {
                self.start_relay(port);
            }
        } else if self.agent
            && !self.asked
            && self.opening.is_none()
            && self.world_since.is_some_and(|since| since.elapsed() >= OPEN_DELAY)
        {
            self.asked = true;
            let (root, game) = (self.root.clone(), self.game.clone());
            // Автооткрытие (включил сам игрок) без нажатия: список друзей тоже до publishServer.
            let friends = self.offline_friends.then(|| Arc::clone(&self.account));
            let host_nicks = [self.nickname.clone(), self.game_nick.clone()];
            match Work::start(move |cancel| {
                if let Some(account) = friends {
                    write_link_host(&game, &account.link_friends(), &[host_nicks[0].as_str(), host_nicks[1].as_str()], util::time_ms());
                }
                request_world(&root, &game, cancel).map_err(|text| ("world", text))
            }) {
                Ok(work) => self.opening = Some(work),
                Err(error) => self.problem = Some(error),
            }
        }
    }

    fn start_relay(&mut self, port: u16) {
        let (account, owner, nickname) = (Arc::clone(&self.account), self.owner.clone(), self.nickname.clone());
        let full = Arc::clone(&self.full_signal);
        let crossplay = self.crossplay.clone();
        // Мир компании (маркер в папке мира или принятая аренда) — приветствие с миром и эпохой.
        let company = super::world::host_hello(&self.game);
        self.problem = None;
        self.retry_at = None;
        match Work::start(move |cancel| {
            let relay = account.local_test_relay().map_err(|error| ("offline", error))?;
            let ticket = account.link_ticket(&owner, &nickname)?;
            if cancel.is_canceled() {
                return Err(("offline", "Открытие мира отменено.".into()));
            }
            let on_full = move |friends| full.store(friends, Ordering::Release);
            if let Some(world) = company {
                return RelaySession::connect_company(ticket, port, relay, world, cancel, on_full, Box::new(super::world::relay_message))
                    .map_err(|text| ("offline", text));
            }
            match (crossplay, relay) {
                // Ванильный мир версии Geyser — открываем и для Bedrock; ретранслятор сам решит, можно ли.
                (Some(minecraft), None) => RelaySession::connect_crossplay(ticket, port, &minecraft, cancel, on_full),
                (_, relay) => RelaySession::connect(ticket, port, relay, cancel, on_full),
            }
            .map_err(|text| ("offline", text))
        }) {
            Ok(work) => self.connecting = Some(work),
            Err(error) => self.relay_failed(error),
        }
    }

    /// Ошибка связи: показываем причину и пробуем снова через 3, 6, 12 … 60 с. «account» — не повторяем.
    fn relay_failed(&mut self, error: Failure) {
        if error.0 != "account" {
            let wait = (3 * 2u64.pow(self.retries.min(5))).min(60);
            self.retry_at = Some((Instant::now() + Duration::from_secs(wait), util::time_ms() + wait * 1000));
            self.retries = self.retries.saturating_add(1);
        }
        self.problem = Some(error);
    }
}

const LINK_HOST_FILE: &str = "link-host.json";
/// Ников в файле: до 12 друзей × (ник VORDA + игровой ник) — предел мода Nexus 1.1.1.
const LINK_HOST_NICKS: usize = 24;
const LINK_HOST_FOR_MS: u64 = 12 * 3600 * 1000;

/// `<сборка>/.vorda/link-host.json` для Nexus: `{"version":1,"friends":[…],"until":ISO}` (до 24 ников, до 12 ч).
/// Пустой список — файла нет: мир открыт как в ванилле, с проверкой лицензии.
pub(crate) fn write_link_host(game: &Path, friends: &[String], host_nicks: &[&str], now_ms: u64) {
    // «Мир компании»: пускаем и участников компании (они могут не быть друзьями этого хоста на сайте); лимит гостей
    // идёт с миром — ретранслятор считает его по VORDA+ создателя, мод не урезает его по VORDA+ хоста.
    let company = super::world::company_guests(game);
    let all: Vec<String> = friends.iter().cloned().chain(company.iter().flatten().cloned()).collect();
    let friends: Vec<&String> = all
        .iter()
        .filter(|n| (3..=16).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
        // Ник хозяина — не пропуск для гостя (без учёта регистра).
        .filter(|n| !host_nicks.iter().any(|h| !h.is_empty() && h.eq_ignore_ascii_case(n)))
        .take(LINK_HOST_NICKS)
        .collect();
    if friends.is_empty() {
        clear_link_host(game);
        return;
    }
    let mut body = serde_json::json!({"version": 1, "friends": friends, "until": util::iso_from_ms(now_ms + LINK_HOST_FOR_MS)});
    if company.is_some() {
        body["company"] = serde_json::json!(true);
        body["maxGuests"] = serde_json::json!(6);
    }
    let dir = game.join(".vorda");
    if std::fs::create_dir_all(&dir).is_ok() {
        let _ = util::atomic_write(&dir.join(LINK_HOST_FILE), body.to_string().as_bytes());
    }
}

pub(crate) fn clear_link_host(game: &Path) {
    let _ = std::fs::remove_file(game.join(".vorda").join(LINK_HOST_FILE));
}

impl Drop for Host {
    /// Игра закрылась — хостинг кончился, список друзей больше не действует.
    fn drop(&mut self) {
        if let Some(relay) = self.relay.take() {
            drop(super::world::keep_relay(relay, &self.game));
        }
        clear_link_host(&self.game);
    }
}

/// «Steve joined the game» → (Steve, true), «Steve left the game» → (Steve, false). Только ники Minecraft.
fn joined_or_left(message: &str) -> Option<(String, bool)> {
    let (nick, joined) = message.strip_suffix(" joined the game").map(|n| (n, true)).or_else(|| message.strip_suffix(" left the game").map(|n| (n, false)))?;
    ((3..=16).contains(&nick.len()) && nick.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')).then(|| (nick.to_string(), joined))
}

/// Убирает цветовые escape-последовательности (Forge/NeoForge красят консоль).
fn strip_ansi(line: &str) -> Cow<'_, str> {
    if !line.contains('\u{1b}') {
        return Cow::Borrowed(line);
    }
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    Cow::Owned(out)
}

/// Заголовок строки журнала → (поток, сообщение). Поддерживаются:
/// `[12:00:00] [Server thread/INFO]: msg` (ваниль, Fabric, Quilt),
/// `[12:00:00] [Server thread/INFO] [minecraft/MinecraftServer]: msg` (Forge, NeoForge),
/// `[12:00:00] [Server thread/INFO] (Minecraft) msg` (журнал Fabric/Quilt с именем логгера).
/// Только уровень INFO. Сообщение начинается после заголовка, поэтому текст чата
/// («[CHAT] …») не может выдать себя за строку игры.
fn split_log_line(line: &str) -> Option<(GameThread, &str)> {
    let mut rest = line.trim_start();
    let mut thread = None;
    for _ in 0..4 {
        if let Some(thread) = thread {
            if let Some(message) = rest.strip_prefix(": ") {
                return Some((thread, message));
            }
            let trimmed = rest.trim_start();
            if let Some(after) = trimmed.strip_prefix('(') {
                let (_, message) = after.split_once(") ")?;
                return Some((thread, message));
            }
            let segment = trimmed.strip_prefix('[')?;
            let (_, after) = segment.split_once(']')?;
            rest = after;
            continue;
        }
        let segment = rest.strip_prefix('[')?;
        let (inside, after) = segment.split_once(']')?;
        rest = after.strip_prefix(' ').unwrap_or(after);
        if let Some((name, level)) = inside.rsplit_once('/') {
            if level != "INFO" {
                return None;
            }
            thread = Some(game_thread(name)?);
            rest = after;
        }
    }
    None
}

fn game_thread(thread: &str) -> Option<GameThread> {
    match thread {
        "Server thread" => Some(GameThread::Server),
        "Render thread" | "Client thread" => Some(GameThread::Client),
        _ => None,
    }
}

fn port_number(value: &str) -> Option<u16> {
    let value = value.trim();
    (!value.is_empty() && value.len() <= 5 && value.bytes().all(|b| b.is_ascii_digit()))
        .then(|| value.parse::<u16>().ok())
        .flatten()
        .filter(|port| *port > 0)
}

fn server_address(message: &str) -> Option<String> {
    let (host, port) = message.strip_prefix("Connecting to ")?.rsplit_once(", ")?;
    if host.is_empty() || host.len() > 253 || !host.bytes().all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b)) {
        return None;
    }
    let port = port_number(port)?;
    let host = host.to_ascii_lowercase();
    Some(if port == 25565 { host } else { format!("{host}:{port}") })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::host::RelayTicket;
    use std::{
        io::{BufRead, BufReader, Write},
        net::{SocketAddr, TcpListener},
        sync::atomic::AtomicBool,
    };

    struct FakeAccount {
        signed_in: AtomicBool,
        relay: Option<SocketAddr>,
        ticket: bool,
    }

    impl FakeAccount {
        fn new(relay: Option<SocketAddr>, ticket: bool) -> Arc<Self> {
            Arc::new(Self { signed_in: AtomicBool::new(true), relay, ticket })
        }
    }

    impl LinkAccount for FakeAccount {
        fn link_ticket(&self, _: &str, _: &str) -> std::result::Result<RelayTicket, (&'static str, String)> {
            if !self.ticket {
                return Err(("ticket", "Сайт не выдал пропуск.".into()));
            }
            let expires = util::time_ms() + 60_000;
            RelayTicket::parse(&json!({"host":"playvorda.ru","port":25600,
                "ticket":format!("qa.{expires}.{}", "0".repeat(64))}))
            .map_err(|error| ("ticket", error))
        }
        fn is_current_player(&self, user_id: &str, nickname: &str) -> bool {
            self.signed_in.load(Ordering::Relaxed) && user_id == "qa" && nickname == "NativeQA"
        }
        fn local_test_relay(&self) -> std::result::Result<Option<SocketAddr>, String> {
            Ok(self.relay)
        }
    }

    fn host(root: &Path, account: Arc<dyn LinkAccount>, agent: bool) -> Host {
        Host::new(
            root.to_path_buf(),
            root.join("instances").join("test"),
            account,
            ("qa".into(), "NativeQA".into()),
            true,
            agent,
            None,
            false,
        )
    }

    /// 30.11 (владелец: «не открывается даже мир по кнопке»): вход под ником лицензии и строки 26.x — на настоящем логе.
    #[test]
    fn licensed_nick_and_26x_lines_are_seen() {
        let folder = tempfile::tempdir().unwrap();
        let mut h1 = host(folder.path(), FakeAccount::new(None, true), true);
        h1.game_nick = "Steve_MS".into();
        h1.observe(r#"  <log4j:Event logger="net.minecraft.server.MinecraftServer" timestamp="1" level="INFO" thread="Server thread">"#);
        h1.observe("    <log4j:Message><![CDATA[Steve_MS[local:E:ca72e476] logged in with entity id 24 at (6.5, 97.0, -6.5)]]></log4j:Message>");
        assert!(h1.world_since.is_some(), "вход под ником лицензии — тоже свой мир");
        h1.observe(r#"  <log4j:Event logger="net.minecraft.client.server.IntegratedServer" timestamp="2" level="INFO" thread="Render thread">"#);
        h1.observe("    <log4j:Message><![CDATA[Published LAN server on port 60652]]></log4j:Message>");
        assert_eq!(h1.lan, Some(60652));
        let mut host2 = host_with(folder.path(), "[12:00:00] [Server thread/INFO]: NativeQA[local:E:1] logged in with entity id 1");
        host2.observe(r#"  <log4j:Event logger="net.minecraft.server.LoggedPrintStream" timestamp="3" level="INFO" thread="Render thread">"#);
        host2.observe("    <log4j:Message><![CDATA[[STDOUT]: [VORDA] Started serving on 60653]]></log4j:Message>");
        assert_eq!(host2.lan, Some(60653));
        // гость с IP — не хозяин, даже с похожим ником
        let mut h3 = host(folder.path(), FakeAccount::new(None, true), true);
        h3.observe("[12:00:00] [Server thread/INFO]: NativeQAx[/1.2.3.4:5] logged in with entity id 1");
        assert!(h3.world_since.is_none());
    }

    fn host_with(root: &Path, line: &str) -> Host {
        let mut h = host(root, FakeAccount::new(None, true), true);
        h.observe(line);
        assert!(h.world_since.is_some());
        h
    }

    #[test]
    fn only_the_local_players_world_can_be_shared() {
        let folder = tempfile::tempdir().unwrap();
        let mut host = host(folder.path(), FakeAccount::new(None, true), true);
        host.observe("[12:00:00] [Render thread/INFO]: [CHAT] NativeQA[local:E:123] logged in with entity id 1");
        host.observe("[12:00:00] [Server thread/INFO]: Friend[local:E:123] logged in with entity id 1");
        host.observe("[12:00:00] [Render thread/INFO]: Started serving on 50001");
        assert_eq!(host.lan, None);
        host.observe("[12:00:00] [Server thread/INFO]: NativeQA[local:E:123] logged in with entity id 1");
        host.observe("[12:00:00] [Render thread/INFO]: [CHAT] Started serving on 50001");
        host.observe("[12:00:00] [Render thread/WARN]: Started serving on 50001");
        assert_eq!(host.lan, None);
        host.observe("[12:00:00] [Render thread/INFO]: Started serving on 50002");
        assert_eq!(host.lan, Some(50002));
        assert!(host.lan_by_hand);
        host.observe("[12:00:00] [Server thread/INFO]: Stopping singleplayer server as player logged out");
        assert_eq!(host.lan, None);
        assert!(host.world_since.is_none());
        host.observe("[12:00:00] [Render thread/INFO]: Connecting to example.org, 25565");
        assert_eq!(host.server.as_deref(), Some("example.org"));
        host.observe("[12:00:00] [Server thread/INFO]: NativeQA[local:E:123] logged in with entity id 1");
        assert!(host.world_since.is_none());
        host.observe(r#"<log4j:Event logger="x" timestamp="1" level="INFO" thread="Server thread">"#);
        host.observe(
            "    <log4j:Message><![CDATA[Starting integrated minecraft server version 1.21.1]]></log4j:Message>",
        );
        assert!(host.server.is_none());
        host.observe(r#"<log4j:Event logger="x" timestamp="2" level="INFO" thread="Server thread">"#);
        host.observe("    <log4j:Message><![CDATA[NativeQA[local:E:123] logged in with entity id 1]]></log4j:Message>");
        assert!(host.world_since.is_some());
    }

    #[test]
    fn forge_neoforge_and_colored_logs_are_understood() {
        let folder = tempfile::tempdir().unwrap();
        let mut host = host(folder.path(), FakeAccount::new(None, true), true);
        host.observe("[12:00:00] [Server thread/INFO] [minecraft/MinecraftServer]: NativeQA[local:E:1] logged in with entity id 7 at (0.5, 64.0, 0.5)");
        assert!(host.world_since.is_some());
        host.observe("\u{1b}[32m[18Nov2026 12:00:00.000] [Render thread/INFO] [net.minecraft.client.server.IntegratedServer/]: Started serving on 51234\u{1b}[m");
        assert_eq!(host.lan, Some(51234));
        host.observe("[12:00:00] [Server thread/INFO] (Minecraft) Stopping singleplayer server as player logged out");
        assert_eq!(host.lan, None);
        // Сообщение чата Forge не выдаёт себя за строку сервера.
        host.observe("[12:00:00] [Render thread/INFO] [minecraft/ChatComponent]: [CHAT] [Server thread/INFO]: NativeQA[x] logged in with entity id 1");
        assert!(host.world_since.is_none());
        // 1.12 и старше: «Started on N».
        host.observe(
            "[12:00:00] [Server thread/INFO]: NativeQA[/127.0.0.1:1] logged in with entity id 1 at (0, 64, 0)",
        );
        host.observe("[12:00:00] [Client thread/INFO]: Started on 40000");
        assert_eq!(host.lan, Some(40000));
    }

    #[test]
    fn log_header_parser_is_strict() {
        assert_eq!(split_log_line("[1] [Server thread/INFO]: hi"), Some((GameThread::Server, "hi")));
        assert_eq!(split_log_line("[1] [Render thread/INFO] [a/b]: hi"), Some((GameThread::Client, "hi")));
        assert_eq!(split_log_line("[1] [Render thread/INFO] (Minecraft) hi"), Some((GameThread::Client, "hi")));
        for bad in [
            "",
            "hi",
            "[1] [Worker-Main-1/INFO]: hi",
            "[1] [Server thread/ERROR]: hi",
            "[1] [Server thread/INFO]",
            "[CHAT] x",
        ] {
            assert_eq!(split_log_line(bad), None, "{bad}");
        }
    }

    #[test]
    fn agent_opened_world_stays_agent_opened_when_the_log_line_comes_later() {
        let folder = tempfile::tempdir().unwrap();
        let mut host = host(folder.path(), FakeAccount::new(None, true), true);
        host.observe("[1] [Server thread/INFO]: NativeQA[local] logged in with entity id 1");
        host.set_lan(50100, false); // ответ агента пришёл первым
        host.observe("[1] [Render thread/INFO]: Started serving on 50100");
        assert!(!host.lan_by_hand);
        // Мод LAN сменил порт сам — побеждает строка игры.
        host.observe("[1] [Render thread/INFO]: Started serving on 50200");
        assert_eq!(host.lan, Some(50200));
        assert!(host.lan_by_hand);
    }

    #[test]
    fn asks_before_sharing_and_requires_the_signed_in_player() {
        let folder = tempfile::tempdir().unwrap();
        let account = FakeAccount::new(None, true);
        let mut host = host(folder.path(), account.clone(), false);
        assert_eq!(host.request(false), json!({"ask":"link"}));
        assert_eq!(host.request(true)["error"], JOIN_WORLD);
        host.observe("[1] [Server thread/INFO]: NativeQA[local] logged in with entity id 1");
        assert_eq!(host.request(true)["retry"], true); // без агента — открыть вручную
        account.signed_in.store(false, Ordering::Relaxed);
        assert_eq!(host.request(true)["reason"], "account");
        host.tick(true, false);
        assert_eq!(host.view(true, None).link_reason, Some("account"));
        assert_eq!(host.progress().unwrap()["retry"], false);
        let mut joined = Host::new(
            folder.path().into(),
            folder.path().into(),
            account,
            ("qa".into(), "NativeQA".into()),
            false,
            false,
            Some("playvorda.ru:25601".into()),
            false,
        );
        assert_eq!(joined.request(false), json!({"ok":true,"address":"playvorda.ru:25601"}));
    }

    fn tick_until(host: &mut Host, limit: Duration, done: impl Fn(&Host) -> bool) -> bool {
        let until = Instant::now() + limit;
        while Instant::now() < until {
            host.tick(true, false);
            if done(host) {
                return true;
            }
            thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[test]
    fn ticket_failure_is_retried_with_backoff() {
        let folder = tempfile::tempdir().unwrap();
        let mut host = host(folder.path(), FakeAccount::new(None, false), true);
        host.observe("[1] [Server thread/INFO]: NativeQA[local] logged in with entity id 1");
        host.requested = true; // игрок нажал «Открыть друзьям»
        host.observe("[1] [Render thread/INFO]: Started serving on 50300");
        assert!(tick_until(&mut host, Duration::from_secs(3), |host| host.problem.is_some()));
        let view = host.view(true, None);
        assert_eq!(view.link_state, "error");
        assert_eq!(view.link_reason, Some("ticket"));
        let retry = view.link_retry_at.unwrap();
        assert!(retry >= util::time_ms() + 2_000);
        // До срока повтора новых попыток нет.
        host.tick(true, false);
        assert!(host.connecting.is_none());
        assert_eq!(host.progress().unwrap()["retry"], true);
    }

    #[test]
    fn world_is_not_shared_without_an_explicit_open() {
        // Аудит безопасности п. 2а: разрешение Link для сборки само мир не открывает.
        let folder = tempfile::tempdir().unwrap();
        let mut host = host(folder.path(), FakeAccount::new(None, true), false);
        host.observe("[1] [Server thread/INFO]: NativeQA[local] logged in with entity id 1");
        host.observe("[1] [Render thread/INFO]: Started serving on 50500");
        for _ in 0..5 {
            host.tick(true, true);
        }
        assert!(host.connecting.is_none() && host.relay.is_none() && host.opening.is_none());
        // «Открыть друзьям» — и только теперь идёт связь с ретранслятором.
        assert_eq!(host.request(true), json!({"pending":true}));
        assert!(host.requested);
        assert!(host.connecting.is_some() || host.problem.is_some());
        // Без Nexus 1.1.1+ — только друзья с лицензией; интерфейс предлагает добавить Nexus.
        assert_eq!(host.view(true, None).state()["guests"], "licensed");
        host.offline_friends = true;
        assert_eq!(host.view(true, None).state()["guests"], "any");
        host.nexus_offer = true;
        assert_eq!(host.view(true, None).state()["nexusOffer"], true);
        // Другой мир — снова нужно явное действие.
        host.observe("[1] [Server thread/INFO]: Stopping singleplayer server as player logged out");
        assert!(!host.requested);
    }

    #[test]
    fn link_host_file_never_lists_the_host_nick() {
        let dir = tempfile::tempdir().unwrap();
        let friends: Vec<String> = ["Friendo", "steve", "STEVE_MC"].iter().map(|s| s.to_string()).collect();
        write_link_host(dir.path(), &friends, &["Steve", "Steve_mc"], 0);
        let body: Value = serde_json::from_slice(&std::fs::read(dir.path().join(".vorda").join(LINK_HOST_FILE)).unwrap()).unwrap();
        assert_eq!(body["friends"], serde_json::json!(["Friendo"]));
        // Остались только ники хозяина — файла нет совсем.
        write_link_host(dir.path(), &["steve".to_string()], &["Steve", ""], 0);
        assert!(!dir.path().join(".vorda").join(LINK_HOST_FILE).exists());
    }

    #[test]
    fn link_host_file_lists_friends_and_goes_away() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".vorda").join(LINK_HOST_FILE);
        let friends: Vec<String> = ["Steve", "bad nick", "Alex_2", "x"].iter().map(|s| s.to_string()).chain((0..20).map(|i| format!("Friend{i}"))).collect();
        write_link_host(dir.path(), &friends, &[], 1_763_560_800_000);
        let body: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(body["version"], 1);
        assert_eq!(body["friends"].as_array().unwrap().len(), 22); // 2 годных + 20, кривые ники отброшены
        assert_eq!(body["friends"][0], "Steve");
        assert_eq!(body["friends"][1], "Alex_2");
        let until = util::ms_from_iso(body["until"].as_str().unwrap()).unwrap();
        assert_eq!(until, 1_763_560_800_000 + LINK_HOST_FOR_MS);
        clear_link_host(dir.path());
        assert!(!path.exists());
        // Без друзей файла нет — мир как в ванилле, с проверкой лицензии.
        write_link_host(dir.path(), &[], &[], 0);
        assert!(!path.exists());
    }

    #[test]
    fn opens_the_world_through_a_local_relay_and_closes_it_on_reset() {
        let folder = tempfile::tempdir().unwrap();
        let relay = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = relay.local_addr().unwrap();
        let (closed, wait_closed) = mpsc::channel();
        let server = thread::spawn(move || {
            let (mut control, _) = relay.accept().unwrap();
            control.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut lines = BufReader::new(control.try_clone().unwrap());
            let mut first = String::new();
            lines.read_line(&mut first).unwrap();
            assert!(first.contains("\"t\":\"host\""));
            control.write_all(b"{\"t\":\"ready\",\"port\":25700}\n{\"t\":\"full\",\"friends\":2}\n").unwrap();
            let mut rest = String::new();
            let _ = lines.read_line(&mut rest);
            closed.send(()).unwrap();
        });
        let mut host = host(folder.path(), FakeAccount::new(Some(address), true), true);
        host.observe("[1] [Server thread/INFO]: NativeQA[local] logged in with entity id 1");
        host.requested = true; // игрок нажал «Открыть друзьям»
        host.observe("[1] [Render thread/INFO]: Started serving on 50400");
        assert!(tick_until(&mut host, Duration::from_secs(5), |host| host.progress().is_some_and(|p| p["ok"] == true)));
        assert_eq!(host.progress().unwrap()["address"], "playvorda.ru:25700");
        assert!(tick_until(&mut host, Duration::from_secs(3), |host| host.full.is_some()));
        let view = host.view(true, Some(true));
        assert_eq!(view.state()["state"], "open");
        assert_eq!(view.state()["full"]["friends"], 2);
        host.reset_sharing();
        assert_eq!(host.view(true, None).link_state, "off");
        wait_closed.recv_timeout(Duration::from_secs(5)).unwrap();
        server.join().unwrap();
    }

    #[test]
    fn preferences_keep_the_electron_format_and_survive_bad_entries() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("profile").join("link-prefs.json");
        assert_eq!(Preferences::load(&path), Preferences::default());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            r#"{"default":false,"packs":{"good-pack":true,"bad slug":true,"num":1,"off.pack":false}}"#,
        )
        .unwrap();
        let mut prefs = Preferences::load(&path);
        assert!(!prefs.allows("unknown"));
        assert_eq!(prefs.own("good-pack"), Some(true));
        assert_eq!(prefs.own("off.pack"), Some(false));
        assert_eq!(prefs.own("bad slug"), None);
        prefs.change(Some(("good-pack", None)), Some(true));
        prefs.change(Some(("../evil", Some(true))), None);
        prefs.change(Some(("new_pack", Some(false))), None);
        prefs.save(&path).unwrap();
        let saved: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved, json!({"default":true,"packs":{"new_pack":false,"off.pack":false}}));
        assert_eq!(Preferences::load(&path), prefs);
        std::fs::write(&path, b"{broken").unwrap();
        assert_eq!(Preferences::load(&path), Preferences::default());
        assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn players_joining_and_leaving_the_world_are_read_strictly() {
        assert_eq!(joined_or_left("Roman4ik joined the game"), Some(("Roman4ik".into(), true)));
        assert_eq!(joined_or_left("H0NEZ left the game"), Some(("H0NEZ".into(), false)));
        assert_eq!(joined_or_left("<Bob> I joined the game"), None, "сообщение чата не считается");
        assert_eq!(joined_or_left("ab joined the game"), None);
    }

    #[test]
    fn port_and_address_parsing() {
        assert_eq!(port_number("25565"), Some(25565));
        for bad in ["0", "65536", "+1", "", " ", "1 2"] {
            assert_eq!(port_number(bad), None, "{bad}");
        }
        assert_eq!(server_address("Connecting to Play.Example.org, 25570").as_deref(), Some("play.example.org:25570"));
        assert_eq!(server_address("Connecting to bad host, 25565"), None);
        assert_eq!(strip_ansi("\u{1b}[1;32mok\u{1b}[0m"), "ok");
    }
}
