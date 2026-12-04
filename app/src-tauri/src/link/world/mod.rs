//! «Мир компании» (04.12.2026): общий мир группы друзей без постоянного хоста, на базе VORDA Link.
//!
//! Мир живёт на ПК участников. Хост (держатель аренды на ретрансляторе, deploy/link-company.cjs) раз в 15 с просит
//! мод сохранить мир и шлёт пакет изменений (pack.rs) — он уходит преемнику (участнику с лучшим ПК и интернетом,
//! score.rs) и в копию на 48 ч. Хост вышел — «Кому передать хост?» (мод) или лучшему; вылетел — то же само.
//! Преемник доигрывает пакеты, раскладывает инвентари (players.rs), открывает мир у себя и становится хостом новой
//! эпохи на том же адресе; мод VORDA Link у гостей показывает «Хост меняется…» и переподключает их сам.
//!
//! Связь с модом — файлы в `<сборка>/.vorda/` (как lan.request/join.request):
//!   world.current  ← мод: «<путь мира>\n<название>» пока открыт одиночный мир (нет — мир закрыт)
//!   world.save → world.saved      сохранить мир перед пакетом («<id>» → «<id>\nok»)
//!   world.open → world.opened     открыть мир компании у нового хоста («<id>\n<папка>» → «<id>\nok|busy|bad»)
//!   world.quit                    выйти из мира (хост нажал «Выйти» в лаунчере)
//!   world.leave    ← мод: выбор в «Кому передать хост?» («<ник>» или пусто — лучшему)
//!   company.json   → мод: {"state":"host"|"changing"|"idle"|"", "nick", "players":[{nick,best}], "until"}

pub mod client;
pub mod nbt;
pub mod pack;
pub mod players;
pub mod region;
pub mod score;
mod session;

use super::{host::RelaySession, LinkAccount};
use crate::util::{self, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs,
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError},
    time::{Duration, Instant},
};

pub use session::{before_launch, continue_world, create, leave};

/// Мир компании на этом ПК.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct LocalWorld {
    pub id: String,
    pub name: String,
    /// Сборка, в которой лежит копия, и папка в её `saves`.
    pub slug: String,
    pub folder: String,
    pub port: u16,
    pub mc: String,
    pub epoch: u64,
    /// Копия здесь = журнал по этот номер (если `clean`).
    pub seq: u64,
    pub clean: bool,
    pub last_host: String,
    pub seen: u64,
    /// Игровые ники участников — их мод VORDA Link пускает в мир, когда хостит этот ПК (link-host.json).
    #[serde(default)]
    pub players: Vec<String>,
}

#[derive(Default, Serialize, Deserialize)]
struct Registry {
    worlds: Vec<LocalWorld>,
    /// Когда хостинг здесь обрывался (мс) — для оценки стабильности.
    drops: Vec<u64>,
    /// Последняя измеренная отдача, кбит/с.
    upload_kbps: u32,
}

/// Кто играет и как получить пропуск — из game.rs при запуске игры.
#[derive(Clone)]
pub(crate) struct GameInfo {
    pub slug: String,
    pub dir: PathBuf,
    pub root: PathBuf,
    pub account: Arc<dyn LinkAccount>,
    pub owner: String,
    pub nickname: String,
    pub game_nick: String,
    pub game_uuid: String,
}

/// Новый хост поднимает мир: аренда (эпоха) и подписи копии на момент передачи.
pub(crate) struct Pending {
    pub id: String,
    pub epoch: u64,
    pub folder: PathBuf,
    pub seq: u64,
    pub sigs: Option<pack::Signatures>,
}

#[derive(Default)]
pub(crate) struct Hub {
    profile: Option<PathBuf>,
    reg: Registry,
    pub game: Option<GameInfo>,
    /// Вошедший игрок VORDA: пропуск, id, ник (и без запущенной игры — для списка и «Продолжить»).
    account: Option<(Arc<dyn LinkAccount>, String, String)>,
    /// Пропуска сайта в мир друга по порту — чтобы стать участником, если мир — компании.
    tickets: HashMap<u16, String>,
    ticket_cache: Option<(String, Instant)>,
    pub host: Option<session::HostState>,
    /// Прежний хост, который досылает последний пакет и ждёт «handed»/«alone».
    pub leaving: Option<session::HostState>,
    pub member: Option<session::MemberState>,
    pub pending: Option<Pending>,
    pub ui: Ui,
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Ui {
    /// "", "host", "member", "changing", "taking", "leaving", "idle"
    pub mode: String,
    pub world: Option<String>,
    pub name: Option<String>,
    pub host: Option<String>,
    pub best: Option<String>,
    pub members: Vec<Value>,
    pub changing: Option<String>,
    pub note: Option<String>,
    pub stored: Option<bool>,
    pub synced_at: Option<u64>,
    pub progress: Option<Value>,
}

fn hub_cell() -> &'static Mutex<Hub> {
    static HUB: OnceLock<Mutex<Hub>> = OnceLock::new();
    HUB.get_or_init(|| Mutex::new(Hub::default()))
}

pub(crate) fn hub() -> MutexGuard<'static, Hub> {
    hub_cell().lock().unwrap_or_else(PoisonError::into_inner)
}

impl Hub {
    fn registry_path(&self) -> Option<PathBuf> {
        self.profile.as_ref().map(|p| p.join("company-worlds.json"))
    }

    pub fn save(&self) {
        if let Some(path) = self.registry_path() {
            let _ = util::write_json(&path, &self.reg);
        }
    }

    pub fn world(&self, id: &str) -> Option<&LocalWorld> {
        self.reg.worlds.iter().find(|w| w.id == id)
    }

    pub fn upsert(&mut self, world: LocalWorld) {
        match self.reg.worlds.iter_mut().find(|w| w.id == world.id) {
            Some(old) => *old = world,
            None => self.reg.worlds.push(world),
        }
        self.reg.worlds.truncate(32);
        self.save();
    }

    pub fn update(&mut self, id: &str, f: impl FnOnce(&mut LocalWorld)) {
        if let Some(world) = self.reg.worlds.iter_mut().find(|w| w.id == id) {
            f(world);
            self.save();
        }
    }

    pub fn note_drop(&mut self) {
        let now = util::time_ms();
        self.reg.drops.retain(|t| now.saturating_sub(*t) < 7 * 86_400_000);
        self.reg.drops.push(now);
        self.save();
    }

    pub fn note_upload(&mut self, kbps: u32) {
        if kbps > 0 {
            // Сглаживаем: одна медленная отправка не роняет оценку.
            self.reg.upload_kbps = if self.reg.upload_kbps == 0 { kbps } else { (self.reg.upload_kbps * 3 + kbps) / 4 };
        }
    }

    /// Оценка этого ПК для выбора хоста.
    pub fn score(&self, rtt_ms: u32) -> u32 {
        let now = util::time_ms();
        let drops = self.reg.drops.iter().filter(|t| now.saturating_sub(**t) < 7 * 86_400_000).count() as u32;
        score::score(&score::Machine { upload_kbps: self.reg.upload_kbps, rtt_ms, drops_week: drops, ..score::this_machine() })
    }

    /// Пропуск хозяина (для всех соединений мира компании): с сайта раз в 4 минуты (он живёт 5).
    pub fn ticket(&mut self) -> Res<String> {
        if let Some((ticket, at)) = &self.ticket_cache {
            if at.elapsed() < Duration::from_secs(240) {
                return Ok(ticket.clone());
            }
        }
        let (account, owner, nickname) = self.account.clone().ok_or("Войди в аккаунт VORDA.")?;
        let ticket = account.link_ticket(&owner, &nickname).map_err(|(_, text)| text)?;
        let text = ticket.as_str().to_string();
        self.ticket_cache = Some((text.clone(), Instant::now()));
        Ok(text)
    }

    pub fn relay(&self) -> Res<SocketAddr> {
        let local = self.account.as_ref().map(|a| a.0.local_test_relay()).transpose()?.flatten();
        super::host::relay_address(local, &util::Cancel::new())
    }
}

// ------------------------------------------------------------------ файлы для мода

fn vorda_dir(game: &Path) -> Option<PathBuf> {
    let dir = game.join(".vorda");
    match fs::symlink_metadata(&dir) {
        Ok(meta) if util::is_link(&meta) || !meta.is_dir() => None,
        Ok(_) => Some(dir),
        Err(_) => fs::create_dir_all(&dir).ok().map(|()| dir),
    }
}

/// Открытый сейчас одиночный мир (его пишет мод): путь внутри `saves` сборки и название.
pub(crate) fn current_world(game: &Path) -> Option<(PathBuf, String)> {
    let text = fs::read_to_string(game.join(".vorda").join("world.current")).ok().filter(|t| t.len() < 4096)?;
    let mut lines = text.lines();
    let path = PathBuf::from(lines.next()?.trim());
    let name = util::clean_text(lines.next().unwrap_or_default(), 64);
    let saves = fs::canonicalize(game.join("saves")).ok()?;
    let real = fs::canonicalize(&path).ok()?;
    (real.parent() == Some(saves.as_path()) && real.is_dir()).then_some((path, name))
}

/// Запрос моду и ответ с тем же id (или None за `wait` — старый мод/игра занята).
pub(crate) fn mod_request(game: &Path, request: &str, answer: &str, body: &str, wait: Duration, alive: impl Fn() -> bool) -> Option<String> {
    let dir = vorda_dir(game)?;
    let id = format!("w{}", util::time_ms());
    let _ = fs::remove_file(dir.join(answer));
    util::atomic_write(&dir.join(request), format!("{id}\n{body}").as_bytes()).ok()?;
    let until = Instant::now() + wait;
    while Instant::now() < until && alive() {
        if let Ok(text) = fs::read_to_string(dir.join(answer)) {
            let mut lines = text.lines();
            if lines.next() == Some(id.as_str()) {
                let _ = fs::remove_file(dir.join(answer));
                return Some(lines.next().unwrap_or_default().trim().to_string());
            }
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    let _ = fs::remove_file(dir.join(request));
    None
}

/// Что мод показывает игроку (экран «Хост меняется…», список для «Кому передать хост?»).
pub(crate) fn write_overlay(game: &Path, value: &Value) {
    if let Some(dir) = vorda_dir(game) {
        let _ = util::atomic_write(&dir.join("company.json"), value.to_string().as_bytes());
    }
}

/// Строка в чат игрока (тот же файл, что у приглашений друзей).
pub(crate) fn notice(game: &Path, text: &str) {
    if let Some(dir) = vorda_dir(game) {
        let body = json!({ "id": format!("c{}", util::time_ms()), "text": text });
        let _ = util::atomic_write(&dir.join("notice.json"), body.to_string().as_bytes());
    }
}

/// Маркер папки мира: {id, name}. Эпоха и номер — в реестре этого ПК.
pub(crate) fn marker(folder: &Path) -> Option<(String, String)> {
    let value: Value = serde_json::from_slice(&fs::read(folder.join(pack::MARKER)).ok()?).ok()?;
    let id = value["id"].as_str().filter(|id| util::is_hex(id, 32))?.to_string();
    Some((id, value["name"].as_str().map(|n| util::clean_text(n, 64)).unwrap_or_default()))
}

pub(crate) fn write_marker(folder: &Path, id: &str, name: &str) {
    let _ = util::atomic_write(&folder.join(pack::MARKER), json!({ "id": id, "name": name, "v": 1 }).to_string().as_bytes());
}

/// Участники мира компании, открытого сейчас в игре: (ники, true). Не мир компании — None.
pub(crate) fn company_guests(game: &Path) -> Option<Vec<String>> {
    let (folder, _) = current_world(game)?;
    let hub = hub();
    let id = hub.pending.as_ref().filter(|p| same_dir(&p.folder, &folder)).map(|p| p.id.clone()).or_else(|| marker(&folder).map(|m| m.0))?;
    Some(hub.world(&id).map(|w| w.players.clone()).unwrap_or_default())
}

/// Новые участники (members от ретранслятора): запомнить и, если этот ПК хостит, сразу пустить их (link-host.json).
pub(crate) fn add_players(hub: &mut Hub, id: &str, nicks: &[String], game: Option<&Path>) {
    let valid = |n: &&String| (3..=16).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    let mut changed = false;
    hub.update(id, |w| {
        for nick in nicks.iter().filter(valid) {
            if !w.players.iter().any(|p| p.eq_ignore_ascii_case(nick)) && w.players.len() < 24 {
                w.players.push(nick.clone());
                changed = true;
            }
        }
    });
    let Some(game) = game.filter(|_| changed) else { return };
    let path = game.join(".vorda").join("link-host.json");
    let Ok(Some(mut body)) = util::read_json::<Value>(&path, 16_000) else { return };
    let mut friends: Vec<Value> = body["friends"].as_array().cloned().unwrap_or_default();
    for nick in nicks.iter().filter(valid) {
        if !friends.iter().any(|f| f.as_str().is_some_and(|f| f.eq_ignore_ascii_case(nick))) && friends.len() < 24 {
            friends.push(json!(nick));
        }
    }
    body["friends"] = json!(friends);
    body["company"] = json!(true);
    body["maxGuests"] = json!(6);
    let _ = util::atomic_write(&path, body.to_string().as_bytes());
}

// ------------------------------------------------------------------ вызовы из остального лаунчера

/// При старте лаунчера: где хранить реестр миров компании.
pub fn init(profile: &Path) {
    let mut hub = hub();
    hub.profile = Some(profile.to_path_buf());
    if let Ok(Some(reg)) = util::read_json::<Registry>(&profile.join("company-worlds.json"), 1024 * 1024) {
        hub.reg = reg;
    }
}

/// Игра запущена (game.rs): кто играет — для пропусков и чтобы знать, куда класть копию.
pub(crate) fn game_started(info: GameInfo) {
    let mut hub = hub();
    hub.ticket_cache = None;
    hub.account = Some((Arc::clone(&info.account), info.owner.clone(), info.nickname.clone()));
    hub.game = Some(info);
}

/// Вошедший игрок VORDA (lib.rs, перед списком миров и «Продолжить»).
pub fn set_account(account: Arc<dyn LinkAccount>, owner: &str, nickname: &str) {
    let mut hub = hub();
    if hub.account.as_ref().is_none_or(|(_, o, n)| o != owner || n != nickname) {
        hub.ticket_cache = None;
    }
    hub.account = Some((account, owner.to_string(), nickname.to_string()));
}

/// Игра закрылась: связь участника рвётся (хостинг досылает пакет сам — `keep_relay`).
pub fn game_exited(dir: &Path) {
    let mut hub = hub();
    if hub.game.as_ref().is_some_and(|g| g.dir == dir) {
        hub.game = None;
        if let Some(member) = hub.member.take() {
            member.stop();
        }
        hub.pending = None;
        if hub.host.is_none() {
            hub.ui = Ui::default();
        }
    }
}

/// Пропуск сайта в мир друга (game.rs, после ретранслятора) — с ним гость становится участником мира компании.
pub fn remember_guest_ticket(port: u16, ticket: &str) {
    let mut hub = hub();
    if hub.tickets.len() > 16 {
        hub.tickets.clear();
    }
    hub.tickets.insert(port, ticket.to_string());
}

/// Раз в секунду из game.rs: игрок на сервере `server` (или в своём мире) — держать связь участника мира компании.
pub fn game_tick(dir: &Path, server: Option<&str>, own_world: bool) {
    session::member_tick(dir, server, own_world);
}

/// Приветствие хоста для ретранслятора, если открытый мир — мир компании (lifecycle.rs, start_relay).
pub fn host_hello(game: &Path) -> Option<Value> {
    let (folder, name) = current_world(game)?;
    let hub = hub();
    let info = hub.game.as_ref()?;
    let (nick, uuid) = (info.game_nick.clone(), info.game_uuid.clone());
    if let Some(p) = hub.pending.as_ref().filter(|p| same_dir(&p.folder, &folder)) {
        return Some(json!({ "id": p.id, "epoch": p.epoch, "nick": nick, "uuid": uuid, "name": name }));
    }
    let (id, _) = marker(&folder)?;
    let epoch = hub.world(&id).map_or(0, |w| w.epoch);
    drop(hub);
    // Мир открыт напрямую из «Одиночной игры»: копия здесь начинает меняться — журнал по номеру больше не про неё.
    self::hub().update(&id, |w| w.clean = false);
    Some(json!({ "id": id, "epoch": epoch, "nick": nick, "uuid": uuid, "name": name }))
}

/// Новый хост мира компании открыл мир — открыть его друзьям сразу, без кнопки (lifecycle.rs, tick).
pub fn wants_host(game: &Path) -> bool {
    let hub = hub();
    hub.pending.is_some() && current_world(game).is_some_and(|(f, _)| hub.pending.as_ref().is_some_and(|p| same_dir(&p.folder, &f)))
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Мир открыт через ретранслятор (lifecycle.rs). Для мира компании начинаются пакеты; для обычного — запоминаем
/// связь: игрок может нажать «Сделать миром компании».
pub fn hosting_started(game: &Path, relay: &RelaySession) {
    session::hosting_started(game, relay);
}

/// Связь хоста больше не нужна lifecycle (мир закрыт, игра вышла). У мира компании она живёт ещё немного:
/// последний пакет, «Кому передать хост?», «final» — и только потом закрывается.
pub fn keep_relay(relay: RelaySession, game: &Path) -> Option<RelaySession> {
    session::keep_relay(relay, game)
}

/// Сообщение ретранслятора хосту (поток управления RelaySession).
pub fn relay_message(message: Value) {
    session::relay_message(message);
}

/// Для интерфейса: что происходит с миром компании сейчас.
pub fn state() -> Value {
    let hub = hub();
    json!({ "ui": hub.ui, "local": hub.reg.worlds, "playing": hub.game.as_ref().map(|g| &g.slug) })
}

/// Миры компании игрока: с ретранслятора (кто хостит, копия, срок) + что лежит на этом ПК.
pub fn list() -> Res<Value> {
    let (address, ticket, local) = {
        let mut hub = hub();
        (hub.relay(), hub.ticket(), hub.reg.worlds.clone())
    };
    let remote = match (address, ticket) {
        (Ok(address), Ok(ticket)) => client::request(address, &json!({ "t": "worlds", "ticket": ticket })).ok(),
        _ => None,
    };
    let remote = remote.and_then(|r| r["worlds"].as_array().cloned()).unwrap_or_default();
    Ok(json!({ "worlds": remote, "local": local, "online": !remote.is_empty() }))
}
