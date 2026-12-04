//! Потоки «Мира компании»: пакеты хоста, уход хоста (последний пакет → «Кому передать хост?» → final),
//! связь участника, преемник (копия догоняет журнал), приём хоста и «Продолжить».

use super::{client, current_world, hub, marker, mod_request, notice, pack, players, write_marker, write_overlay, LocalWorld, Pending};
use crate::link::host::{LineSender, RelaySession};
use crate::link::JoinTarget;
use crate::util::{self, Res};
use serde_json::{json, Value};
use std::{
    fs::{self, File},
    net::{SocketAddr, TcpStream},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

/// Как часто хост шлёт пакет (решение владельца: 10–20 с).
const SYNC_EVERY: Duration = Duration::from_secs(15);
/// Сколько ждать выбора в «Кому передать хост?» (мод сам выбирает лучшего по истечении).
const CHOICE_WAIT: Duration = Duration::from_secs(12);

pub(crate) struct HostState {
    pub game: PathBuf,
    pub sender: LineSender,
    pub relay: SocketAddr,
    /// Мир компании: id, название, эпоха, последний принятый пакет, копия у нас.
    pub id: String,
    pub name: String,
    pub epoch: u64,
    pub seq: u64,
    pub stored: bool,
    pub folder: PathBuf,
    pub sigs: Option<pack::Signatures>,
    pub active: bool,
    pub rebase: bool,
    pub stop: Arc<AtomicBool>,
    pub finished: bool,
    pub stale: bool,
    pub leaving: bool,
    /// «Сделать миром компании» отправлено, ждём «ready» с миром.
    pub upgrade: Option<(String, String)>,
    pub kept: Option<RelaySession>,
}

pub(crate) struct MemberState {
    pub port: u16,
    pub id: Option<String>,
    pub stop: Arc<AtomicBool>,
    pub writer: Option<TcpStream>,
    pub in_world: bool,
    pub follower: Option<Arc<AtomicBool>>,
    pub taking: bool,
}

impl MemberState {
    pub fn stop(self) {
        self.stop.store(true, Ordering::Release);
        if let Some(f) = &self.follower {
            f.store(true, Ordering::Release);
        }
        if let Some(w) = &self.writer {
            let _ = w.shutdown(std::net::Shutdown::Both);
        }
    }

    fn say(&self, message: Value) {
        if let Some(mut w) = self.writer.as_ref().and_then(|w| w.try_clone().ok()) {
            let mut line = message.to_string();
            line.push('\n');
            let _ = std::io::Write::write_all(&mut w, line.as_bytes());
        }
    }
}

/// Хост мира `id`: играющий сейчас или уходящий (досылает последнее).
fn by_id<'a>(hub: &'a mut super::Hub, id: &str) -> Option<&'a mut HostState> {
    if hub.host.as_ref().is_some_and(|h| h.id == id) {
        return hub.host.as_mut();
    }
    hub.leaving.as_mut().filter(|h| h.id == id)
}

fn spawn(name: &str, f: impl FnOnce() + Send + 'static) {
    let _ = thread::Builder::new().name(name.into()).spawn(f);
}

fn log(game: &Path, text: &str) {
    crate::game::log_line(game, &format!("[VORDA] Мир компании: {text}"));
}

fn work_dir(id: &str) -> Option<PathBuf> {
    let hub = hub();
    let dir = hub.profile.as_ref()?.join("company").join(id);
    fs::create_dir_all(&dir).ok().map(|()| dir)
}

fn alive(dir: &Path) -> bool {
    hub().game.as_ref().is_some_and(|g| g.dir == dir)
}

// ------------------------------------------------------------------ хост

pub(crate) fn hosting_started(game: &Path, relay: &RelaySession) {
    let Some(sender) = relay.line_sender() else { return };
    let mut hub = hub();
    // Связь участника больше не нужна: этот ПК теперь хост.
    if let Some(member) = hub.member.take() {
        member.stop();
    }
    // Переподключение того же хоста (обрыв сети): прежний поток пакетов останавливается, а его подписи — точка
    // отсчёта, если ретранслятор вернул тот же номер.
    if let Some(old) = hub.host.take() {
        old.stop.store(true, Ordering::Release);
        if old.active {
            hub.note_drop();
            if hub.pending.is_none() {
                hub.pending = Some(Pending { id: old.id, epoch: old.epoch, folder: old.folder, seq: old.seq, sigs: old.sigs });
            }
        }
    }
    hub.host = Some(HostState {
        game: game.to_path_buf(),
        sender,
        relay: relay.relay_address(),
        id: String::new(),
        name: String::new(),
        epoch: 0,
        seq: 0,
        stored: false,
        folder: PathBuf::new(),
        sigs: None,
        active: false,
        rebase: false,
        stop: Arc::new(AtomicBool::new(false)),
        finished: false,
        stale: false,
        leaving: false,
        upgrade: None,
        kept: None,
    });
    if let Some(company) = relay.company().cloned() {
        activate(&mut hub, &company);
    }
}

/// Ретранслятор подтвердил мир компании: пакеты пошли.
fn activate(hub: &mut super::Hub, company: &Value) {
    let Some(id) = company["id"].as_str().filter(|id| util::is_hex(id, 32)).map(str::to_owned) else { return };
    let (epoch, seq) = (company["epoch"].as_u64().unwrap_or(1), company["seq"].as_u64().unwrap_or(0));
    let stored = company["stored"].as_bool().unwrap_or(false);
    let Some(game) = hub.host.as_ref().map(|h| h.game.clone()) else { return };
    let Some((folder, level)) = current_world(&game) else { return };
    let name = company["name"].as_str().map(|n| util::clean_text(n, 64)).filter(|n| !n.is_empty()).unwrap_or(level);
    // Подписи копии, которую новый хост только что догнал по журналу: пакеты пойдут только с изменениями.
    let sigs = hub.pending.take().filter(|p| p.id == id && p.seq == seq).and_then(|p| p.sigs);
    let slug = hub.game.as_ref().map(|g| g.slug.clone()).unwrap_or_default();
    let nick = hub.game.as_ref().map(|g| g.game_nick.clone()).unwrap_or_default();
    write_marker(&folder, &id, &name);
    let old = hub.world(&id).cloned().unwrap_or_default();
    hub.upsert(LocalWorld {
        id: id.clone(),
        name: name.clone(),
        slug,
        folder: folder.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
        epoch,
        seq,
        clean: false,
        last_host: nick,
        seen: util::time_ms(),
        ..old
    });
    let Some(host) = hub.host.as_mut() else { return };
    host.id = id.clone();
    host.name = name.clone();
    host.epoch = epoch;
    host.seq = seq;
    host.stored = stored;
    host.folder = folder;
    host.sigs = sigs;
    host.active = true;
    host.upgrade = None;
    let (stop, sender) = (Arc::clone(&host.stop), host.sender.clone());
    hub.ui = super::Ui { mode: "host".into(), world: Some(id.clone()), name: Some(name), stored: Some(stored), ..super::Ui::default() };
    log(&game, &format!("хост, эпоха {epoch}, пакет {seq}"));
    // «Жив» раз в секунду: тишина дольше 4 с — ретранслятор передаёт мир.
    let beat_stop = Arc::clone(&stop);
    let beat_sender = sender.clone();
    spawn("vorda-company-beat", move || {
        while !beat_stop.load(Ordering::Acquire) && beat_sender.send(json!({ "t": "beat" })) {
            thread::sleep(Duration::from_secs(1));
        }
    });
    spawn("vorda-company-sync", move || host_loop(id, stop));
}

fn host_loop(id: String, stop: Arc<AtomicBool>) {
    let mut next = Instant::now();
    loop {
        thread::sleep(Duration::from_millis(250));
        if stop.load(Ordering::Acquire) {
            return;
        }
        let rebase = {
            let hub = hub();
            match hub.host.as_ref() {
                Some(h) if h.id == id && h.active && !h.leaving && !h.stale => h.rebase,
                _ => return,
            }
        };
        if Instant::now() < next && !rebase {
            continue;
        }
        next = Instant::now() + SYNC_EVERY;
        let _ = round(&id, true);
    }
}

/// Один пакет: сохранить мир (если игра его держит), собрать изменения, отправить. Возвращает принятый номер.
fn round(id: &str, save: bool) -> Res<u64> {
    let (game, folder, epoch, seq, sigs, relay) = {
        let mut hub = hub();
        let h = by_id(&mut hub, id).filter(|h| h.active && !h.stale).ok_or("Хостинг закончился.")?;
        (h.game.clone(), h.folder.clone(), h.epoch, h.seq, if h.rebase { None } else { h.sigs.clone() }, h.relay)
    };
    if save {
        let g = game.clone();
        // Мод сохраняет мир на своём потоке; запись чанков идёт фоном — даём ей секунду.
        if mod_request(&game, "world.save", "world.saved", id, Duration::from_secs(10), || alive(&g)).is_some() {
            thread::sleep(Duration::from_millis(1200));
        }
    }
    let dir = work_dir(id).ok_or("Нет папки лаунчера.")?;
    let file = dir.join("out.vwp");
    let base = sigs.is_none();
    let (next, stats, len, sha) = {
        let mut out = client::HashWriter::new(File::create(&file).map_err(|_| "Не удалось записать пакет мира.")?);
        let (next, stats) = pack::build(&folder, sigs.as_ref(), seq + 1, &mut out, SystemTime::now())?;
        let len = out.len;
        let (_, sha) = out.finish().map_err(|_| "Не удалось записать пакет мира.")?;
        (next, stats, len, sha)
    };
    if !base && stats.is_empty() {
        if let Some(h) = by_id(&mut hub(), id) {
            h.sigs = Some(next);
        }
        return Ok(seq);
    }
    let ticket = hub().ticket()?;
    let result = client::put(relay, &ticket, id, epoch, seq + 1, base, &file, len, &sha);
    let _ = fs::remove_file(&file);
    let mut hub = hub();
    match result {
        Ok(put) => {
            hub.note_upload(put.kbps);
            if let Some(h) = by_id(&mut hub, id) {
                h.seq = seq + 1;
                h.sigs = Some(next);
                h.stored = put.stored;
                if base {
                    h.rebase = false;
                }
            }
            hub.ui.synced_at = Some(util::time_ms());
            hub.ui.stored = Some(put.stored);
            hub.update(id, |w| w.seq = seq + 1);
            Ok(seq + 1)
        }
        Err((code, text, reply)) => {
            match code.as_str() {
                "stale" => {
                    if let Some(h) = by_id(&mut hub, id) {
                        h.stale = true;
                    }
                    hub.ui.note = Some("Мир компании уже у другого хоста — изменения здесь больше не попадают в общий мир.".into());
                    drop(hub);
                    notice(&game, "Мир компании уже у другого хоста — изменения здесь больше не сохраняются в общем мире.");
                }
                "gap" => {
                    // Номер разошёлся (ретранслятор перезапускался): весь мир следующим пакетом.
                    if let Some(h) = by_id(&mut hub, id) {
                        h.seq = reply["want"].as_u64().unwrap_or(1).saturating_sub(1);
                        h.sigs = None;
                    }
                }
                _ => {}
            }
            Err(text)
        }
    }
}

/// lifecycle отпускает связь хоста. Мир компании: забираем её и досылаем последнее, потом закрываем сами.
pub(crate) fn keep_relay(relay: RelaySession, game: &Path) -> Option<RelaySession> {
    let mut hub = hub();
    let ours = hub.host.as_ref().is_some_and(|h| h.game == game && h.active && !h.leaving && !h.stale && h.sender.is_open());
    if !ours {
        if hub.host.as_ref().is_some_and(|h| h.game == game && !h.leaving) {
            if let Some(h) = hub.host.take() {
                h.stop.store(true, Ordering::Release);
            }
        }
        return Some(relay);
    }
    let Some(mut host) = hub.host.take() else { return Some(relay) };
    host.leaving = true;
    host.kept = Some(relay);
    let id = host.id.clone();
    if let Some(old) = hub.leaving.replace(host) {
        old.stop.store(true, Ordering::Release);
    }
    let game = game.to_path_buf();
    hub.ui.mode = "leaving".into();
    drop(hub);
    spawn("vorda-company-leave", move || finish(id, game));
    None
}

/// Хост уходит: мир закрыт (игра сохранила его) → последний пакет → выбор в «Кому передать хост?» → leave + final.
fn finish(id: String, game: PathBuf) {
    let folder = by_id(&mut hub(), &id).map(|h| h.folder.clone()).unwrap_or_default();
    let started = Instant::now();
    // Игра дописывает мир при закрытии; мод убирает world.current, когда сервер остановлен.
    while started.elapsed() < Duration::from_secs(25) && alive(&game) && current_world(&game).is_some_and(|(f, _)| f == folder) {
        thread::sleep(Duration::from_millis(200));
    }
    thread::sleep(Duration::from_millis(600));
    let last = round(&id, false);
    let choice_from = Instant::now();
    let mut to: Option<String> = None;
    let leave_file = game.join(".vorda").join("world.leave");
    while alive(&game) && choice_from.elapsed() < CHOICE_WAIT {
        if let Ok(text) = fs::read_to_string(&leave_file) {
            let _ = fs::remove_file(&leave_file);
            let nick = text.lines().next().unwrap_or_default().trim().to_string();
            to = (3..=16).contains(&nick.len()).then_some(nick).filter(|n| n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'));
            break;
        }
        thread::sleep(Duration::from_millis(150));
    }
    let (sender, seq) = {
        let mut hub = hub();
        match by_id(&mut hub, &id) {
            Some(h) => (h.sender.clone(), h.seq),
            None => return,
        }
    };
    sender.send(json!({ "t": "leave", "to": to }));
    sender.send(json!({ "t": "final", "seq": seq }));
    let until = Instant::now() + Duration::from_secs(15);
    while Instant::now() < until && sender.is_open() && !hub().leaving.as_ref().is_some_and(|h| h.finished) {
        thread::sleep(Duration::from_millis(100));
    }
    let mut hub = hub();
    let host = if hub.leaving.as_ref().is_some_and(|h| h.id == id) { hub.leaving.take() } else { None };
    if let Some(h) = &host {
        h.stop.store(true, Ordering::Release);
    }
    let ok = last.is_ok();
    hub.update(&id, |w| {
        w.seq = seq;
        w.clean = ok;
    });
    if hub.ui.mode == "leaving" {
        hub.ui.mode = String::new();
    }
    drop(hub);
    drop(host); // связь с ретранслятором закрывается здесь
    write_overlay(&game, &json!({ "state": "" }));
    log(&game, &format!("хост передан, последний пакет {seq}{}", if ok { "" } else { " (не отправлен)" }));
}

/// Сообщения ретранслятора хосту.
pub(crate) fn relay_message(message: Value) {
    let mut hub = hub();
    let t = message["t"].as_str().unwrap_or_default().to_string();
    match t.as_str() {
        "ready" => {
            let upgrading = hub.host.as_ref().and_then(|h| h.upgrade.clone());
            if let (Some((id, _)), Some(company)) = (upgrading, message.get("company")) {
                if company["id"] == id.as_str() {
                    activate(&mut hub, company);
                }
            }
        }
        "members" => {
            hub.ui.members = message["list"].as_array().cloned().unwrap_or_default();
            hub.ui.best = message["best"].as_str().map(str::to_owned);
            hub.ui.host = message["host"].as_str().map(str::to_owned);
            let nicks = nicks_of(&message);
            if let Some((id, game)) = hub.host.as_ref().filter(|h| h.active).map(|h| (h.id.clone(), h.game.clone())) {
                super::add_players(&mut hub, &id, &nicks, Some(game.as_path()));
            }
            if let Some(h) = hub.host.as_ref().filter(|h| h.active && !h.leaving) {
                // Список для «Кому передать хост?» — мод покажет его, когда хост закроет мир.
                let players: Vec<Value> = hub.ui.members.iter().map(|m| json!({ "nick": m["nick"], "best": m["best"] })).collect();
                write_overlay(&h.game, &json!({ "state": "host", "players": players, "until": util::time_ms() + 6 * 3600 * 1000 }));
            }
        }
        "rebase" => {
            if let Some(h) = hub.host.as_mut() {
                h.rebase = true;
            }
        }
        "handed" | "alone" => {
            if let Some(h) = hub.leaving.as_mut() {
                h.finished = true;
            }
            hub.ui.note = Some(if t == "handed" {
                format!("Хост передан: {}.", message["nick"].as_str().unwrap_or("друг"))
            } else if message["stored"].as_bool() == Some(true) {
                "Все вышли — мир сохранён у VORDA на 48 часов. Первый, кто нажмёт «Продолжить», станет хостом.".into()
            } else {
                "Все вышли — мир остался на этом ПК (копия у VORDA не поместилась).".into()
            });
        }
        "company" if message.get("error").is_some() => {
            if let Some(h) = hub.host.as_mut() {
                h.upgrade = None;
            }
            hub.ui.note = Some("Не удалось сделать мир миром компании.".into());
        }
        "error" => {
            if let Some(h) = hub.host.as_mut() {
                if message["code"] == "stale" {
                    h.stale = true;
                }
            }
        }
        _ => {}
    }
}

/// «Сделать миром компании»: мир уже открыт друзьям — тот же адрес, гости станут участниками.
pub fn create() -> Res<Value> {
    let mut hub = hub();
    let host = hub.host.as_ref().filter(|h| h.sender.is_open()).ok_or("Сначала открой мир друзьям (VORDA Link).")?;
    if host.active {
        return Err("Этот мир уже мир компании.".into());
    }
    let game = host.game.clone();
    let (folder, name) = current_world(&game).ok_or("Зайди в свой мир — мод VORDA Link 1.0.5+ сообщит, какой он.")?;
    if marker(&folder).is_some() {
        return Err("Этот мир уже мир компании (открой его через «Продолжить»).".into());
    }
    let info = hub.game.clone().ok_or("Игра не запущена.")?;
    let id = new_id(&info.owner);
    write_marker(&folder, &id, &name);
    let sent = host.sender.send(json!({ "t": "company", "world": { "id": id, "name": name, "nick": info.game_nick, "uuid": info.game_uuid } }));
    if !sent {
        return Err("Связь с VORDA Link прервалась.".into());
    }
    if let Some(h) = hub.host.as_mut() {
        h.upgrade = Some((id.clone(), name.clone()));
    }
    Ok(json!({ "id": id, "name": name }))
}

fn new_id(owner: &str) -> String {
    use sha2::{Digest, Sha256};
    let nanos = SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let digest = Sha256::digest(format!("{nanos}|{}|{owner}|{:p}", std::process::id(), &nanos).as_bytes());
    digest.iter().take(16).map(|b| format!("{b:02x}")).collect()
}

/// «Выйти» из лаунчера (хост): выбор для «Кому передать хост?» и просьба моду выйти из мира.
pub fn leave(to: Option<String>) -> Res<()> {
    let game = hub().host.as_ref().filter(|h| h.active).map(|h| h.game.clone()).ok_or("Ты сейчас не хост мира компании.")?;
    let dir = game.join(".vorda");
    util::atomic_write(&dir.join("world.leave"), to.unwrap_or_default().as_bytes())?;
    util::atomic_write(&dir.join("world.quit"), format!("q{}", util::time_ms()).as_bytes())
}

// ------------------------------------------------------------------ участник

pub(crate) fn member_tick(dir: &Path, server: Option<&str>, _own_world: bool) {
    let port = server.and_then(|s| JoinTarget::parse(s).ok()).map(JoinTarget::port);
    let mut hub = hub();
    if hub.game.as_ref().is_none_or(|g| g.dir != dir) || hub.host.as_ref().is_some_and(|h| h.active) {
        return;
    }
    let in_world = port.is_some();
    if let Some(member) = hub.member.as_mut() {
        if member.stop.load(Ordering::Acquire) {
            hub.member = None;
        } else {
            if member.in_world != in_world {
                member.in_world = in_world;
                member.say(json!({ "t": "in", "yes": in_world }));
            }
            // Ушёл в другой мир Link — эта связь больше не нужна (во время смены хоста порт тот же).
            if port.is_some_and(|p| p != member.port) && !member.taking {
                if let Some(m) = hub.member.take() {
                    m.stop();
                }
            }
            return;
        }
    }
    let Some(port) = port else { return };
    let guest = hub.tickets.get(&port).cloned();
    let id = hub.reg.worlds.iter().find(|w| w.port == port).map(|w| w.id.clone());
    if guest.is_none() && id.is_none() {
        return;
    }
    let stop = Arc::new(AtomicBool::new(false));
    hub.member = Some(MemberState { port, id: id.clone(), stop: Arc::clone(&stop), writer: None, in_world: true, follower: None, taking: false });
    drop(hub);
    spawn("vorda-company-member", move || {
        let result = member_loop(port, guest, id, &stop);
        let mut hub = super::hub();
        if hub.member.as_ref().is_some_and(|m| Arc::ptr_eq(&m.stop, &stop)) {
            // Обрыв: через 20 с member_tick попробует снова (а мир не компании — больше не пробуем с этим пропуском).
            if result.is_err() {
                hub.tickets.remove(&port);
            }
            if let Some(m) = hub.member.take() {
                m.stop();
            }
        }
    });
}

fn member_loop(port: u16, guest: Option<String>, id: Option<String>, stop: &Arc<AtomicBool>) -> Res<()> {
    let (address, ticket, nick, uuid, game) = {
        let mut hub = hub();
        let g = hub.game.clone().ok_or("Игра закрыта.")?;
        (hub.relay()?, hub.ticket()?, g.game_nick, g.game_uuid, g.dir)
    };
    let mut hello = json!({ "t": "member", "ticket": ticket, "nick": nick, "uuid": uuid, "inWorld": true, "score": hub().score(0) });
    match (&id, &guest) {
        (Some(id), _) => hello["world"] = json!({ "id": id }),
        (None, _) => hello["port"] = json!(port),
    }
    if let Some(guest) = guest {
        hello["guest"] = json!(guest);
    }
    let mut conn = client::Conn::open(address, &hello)?;
    let rtt = conn.connect_ms;
    if let Some(m) = hub().member.as_mut().filter(|m| Arc::ptr_eq(&m.stop, stop)) {
        m.writer = conn.writer().ok();
    }
    let mut last_score = Instant::now();
    while !stop.load(Ordering::Acquire) && alive(&game) {
        let message = match conn.next(Duration::from_secs(1)) {
            Ok(Some(m)) => m,
            Ok(None) => {
                if last_score.elapsed() > Duration::from_secs(300) {
                    last_score = Instant::now();
                    let score = hub().score(rtt);
                    let _ = conn.send(&json!({ "t": "score", "score": score }));
                }
                continue;
            }
            Err(_) => return Err("Связь участника прервалась.".into()),
        };
        // Первая оценка — с измеренной задержкой.
        if last_score.elapsed() > Duration::from_secs(2) && message["t"] == "company" {
            let score = hub().score(rtt);
            let _ = conn.send(&json!({ "t": "score", "score": score }));
        }
        member_message(&game, port, stop, message);
    }
    conn.shutdown();
    Ok(())
}

fn member_message(game: &Path, port: u16, stop: &Arc<AtomicBool>, message: Value) {
    let me = hub().game.as_ref().map(|g| g.game_nick.clone()).unwrap_or_default();
    match message["t"].as_str().unwrap_or_default() {
        "company" => {
            let w = &message["world"];
            let Some(id) = w["id"].as_str().filter(|id| util::is_hex(id, 32)).map(str::to_owned) else { return };
            let mut hub = hub();
            let slug = hub.game.as_ref().map(|g| g.slug.clone()).unwrap_or_default();
            let old = hub.world(&id).cloned().unwrap_or_default();
            hub.upsert(LocalWorld {
                id: id.clone(),
                name: w["name"].as_str().map(|n| util::clean_text(n, 64)).unwrap_or_default(),
                slug,
                port: message["port"].as_u64().and_then(|p| u16::try_from(p).ok()).unwrap_or(port),
                mc: w["mc"].as_str().unwrap_or_default().to_string(),
                epoch: w["epoch"].as_u64().unwrap_or(old.epoch),
                last_host: w["lastHost"].as_str().unwrap_or_default().to_string(),
                seen: util::time_ms(),
                ..old
            });
            if let Some(m) = hub.member.as_mut().filter(|m| Arc::ptr_eq(&m.stop, stop)) {
                m.id = Some(id.clone());
            }
            hub.ui = super::Ui { mode: "member".into(), world: Some(id), name: w["name"].as_str().map(str::to_owned), host: message["host"].as_str().map(str::to_owned), ..super::Ui::default() };
        }
        "members" => {
            let mut hub = hub();
            if let Some(id) = hub.member.as_ref().and_then(|m| m.id.clone()) {
                super::add_players(&mut hub, &id, &nicks_of(&message), None);
            }
            hub.ui.members = message["list"].as_array().cloned().unwrap_or_default();
            hub.ui.best = message["best"].as_str().map(str::to_owned);
            hub.ui.host = message["host"].as_str().map(str::to_owned);
        }
        "standby" => {
            let yes = message["yes"].as_bool().unwrap_or(false);
            let mut hub = hub();
            let Some(m) = hub.member.as_mut().filter(|m| Arc::ptr_eq(&m.stop, stop)) else { return };
            if yes && m.follower.is_none() {
                if let Some(id) = m.id.clone() {
                    let flag = Arc::new(AtomicBool::new(false));
                    m.follower = Some(Arc::clone(&flag));
                    let game = game.to_path_buf();
                    spawn("vorda-company-follow", move || {
                        let _ = follow_loop(&id, &game, &flag, None);
                    });
                }
            } else if !yes {
                if let Some(f) = m.follower.take() {
                    f.store(true, Ordering::Release);
                }
            }
        }
        "changing" => {
            let nick = message["nick"].as_str().unwrap_or_default().to_string();
            let mut hub = hub();
            hub.ui.changing = Some(nick.clone());
            hub.ui.mode = if nick.eq_ignore_ascii_case(&me) { "taking".into() } else { "changing".into() };
            drop(hub);
            write_overlay(game, &json!({ "state": "changing", "nick": nick, "you": nick.eq_ignore_ascii_case(&me), "until": util::time_ms() + 180_000 }));
        }
        "take" => {
            if let Some(m) = hub().member.as_mut().filter(|m| Arc::ptr_eq(&m.stop, stop)) {
                m.taking = true;
            }
            let game = game.to_path_buf();
            spawn("vorda-company-take", move || {
                if let Err(e) = take(&game, &message) {
                    log(&game, &format!("не удалось принять хост: {e}"));
                    hub().ui.note = Some(e);
                }
            });
        }
        "ready" => {
            let nick = message["nick"].as_str().unwrap_or_default().to_string();
            let port = message["port"].as_u64().unwrap_or(0);
            let mut hub = hub();
            let id = hub.member.as_ref().and_then(|m| m.id.clone());
            if let Some(id) = &id {
                let epoch = message["epoch"].as_u64();
                hub.update(id, |w| {
                    w.last_host = nick.clone();
                    if let Some(e) = epoch {
                        w.epoch = e;
                    }
                });
            }
            hub.ui.changing = None;
            hub.ui.host = Some(nick.clone());
            hub.ui.mode = "member".into();
            let in_world = hub.member.as_ref().is_some_and(|m| m.in_world);
            let root = hub.game.as_ref().map(|g| g.root.clone());
            drop(hub);
            write_overlay(game, &json!({ "state": "" }));
            // Хост сменился — мод заходит в тот же мир сам (игрок на экране «Хост меняется…»).
            if !nick.eq_ignore_ascii_case(&me) && !in_world {
                if let (Some(root), Ok(target)) = (root, JoinTarget::from_port(port)) {
                    let game = game.to_path_buf();
                    spawn("vorda-company-rejoin", move || {
                        let g = game.clone();
                        thread::sleep(Duration::from_millis(500));
                        crate::link::host::ask_mod_to_join(&root, &game, &target.address(), Duration::from_secs(20), || alive(&g));
                    });
                }
            }
        }
        "idle" => {
            let stored = message["stored"].as_bool() == Some(true);
            let mut hub = hub();
            hub.ui.mode = "idle".into();
            hub.ui.changing = None;
            hub.ui.note = Some(if stored { "Все вышли — мир сохранён у VORDA на 48 часов.".into() } else { "Все вышли — мир остался у последнего хоста.".into() });
            drop(hub);
            write_overlay(game, &json!({ "state": "idle", "stored": stored, "until": util::time_ms() + 60_000 }));
        }
        "error" => stop.store(true, Ordering::Release),
        _ => {}
    }
}

/// Папка копии мира в `saves` сборки: своё имя, не занятое чужим миром.
fn copy_folder(game: &Path, id: &str) -> PathBuf {
    let saves = game.join("saves");
    let (name, folder) = hub().world(id).map(|w| (w.name.clone(), w.folder.clone())).unwrap_or_default();
    if !folder.is_empty() && util::valid_file_name(&folder) {
        return saves.join(folder);
    }
    let base: String = name.chars().filter(|c| !"<>:\"/\\|?*".contains(*c) && !c.is_control()).collect::<String>().trim().to_string();
    let base = if base.is_empty() || !util::valid_file_name(&base) { "Мир компании".to_string() } else { base };
    let mut pick = saves.join(&base);
    let mut n = 2;
    while pick.exists() && marker(&pick).is_none_or(|(other, _)| other != id) {
        pick = saves.join(format!("{base} ({n})"));
        n += 1;
    }
    let chosen = pick.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    hub().update(id, |w| w.folder = chosen);
    pick
}

/// Копия мира догоняет журнал ретранслятора и дальше получает пакеты вживую. `until` — выйти, когда копия дошла до номера.
fn follow_loop(id: &str, game: &Path, stop: &Arc<AtomicBool>, until: Option<u64>) -> Res<u64> {
    let folder = copy_folder(game, id);
    let mut failures = 0;
    while !stop.load(Ordering::Acquire) {
        match follow_once(id, game, &folder, stop, until) {
            Ok(seq) if until.is_some_and(|u| seq >= u) => return Ok(seq),
            Ok(_) => failures = 0,
            Err(e) if e.contains("no_copy") || failures > 20 => return Err(e),
            Err(_) => failures += 1,
        }
        thread::sleep(Duration::from_secs(3));
    }
    Err("Остановлено.".into())
}

fn follow_once(id: &str, game: &Path, folder: &Path, stop: &Arc<AtomicBool>, until: Option<u64>) -> Res<u64> {
    let (address, ticket, have) = {
        let mut hub = hub();
        let have = hub.world(id).filter(|w| w.clean && folder.join("level.dat").exists()).map_or(-1, |w| w.seq as i64);
        (hub.relay()?, hub.ticket()?, have)
    };
    let mut conn = client::Conn::open(address, &json!({ "t": "wfollow", "ticket": ticket, "world": { "id": id }, "have": { "seq": have } }))?;
    let download = folder.with_file_name(format!(".vwp-dl-{id}"));
    let mut seq = have.max(0) as u64;
    while !stop.load(Ordering::Acquire) {
        let Some(message) = conn.next(Duration::from_secs(2)).map_err(|_| "Связь прервалась.")? else { continue };
        match message["t"].as_str().unwrap_or_default() {
            "pack" => {
                let (len, sha) = (message["len"].as_u64().unwrap_or(0), message["sha"].as_str().unwrap_or_default().to_string());
                conn.body_to(len, &sha, &download)?;
                hub().update(id, |w| w.clean = false);
                let applied = pack::apply(File::open(&download).map_err(|_| "Пакет пропал.")?, folder);
                let _ = fs::remove_file(&download);
                let (_, got, _) = applied?;
                seq = got;
                let name = hub().world(id).map(|w| w.name.clone()).unwrap_or_default();
                write_marker(folder, id, &name);
                hub().update(id, |w| {
                    w.seq = got;
                    w.clean = true;
                });
                if until.is_some_and(|u| got >= u) {
                    conn.shutdown();
                    return Ok(got);
                }
            }
            "caught" => {
                if until.is_some_and(|u| seq >= u) {
                    conn.shutdown();
                    return Ok(seq);
                }
            }
            "error" => {
                conn.shutdown();
                let code = message["code"].as_str().unwrap_or_default();
                log(game, &format!("копия мира: {}", client::error_text(&message)));
                return Err(format!("{} [{code}]", client::error_text(&message)));
            }
            _ => {}
        }
    }
    conn.shutdown();
    Ok(seq)
}

/// Ретранслятор отдал мир этому ПК («take»): догнать копию, разложить инвентари, открыть мир — хостом новой эпохи.
fn take(game: &Path, message: &Value) -> Res<()> {
    let epoch = message["epoch"].as_u64().ok_or("Неверная передача хоста.")?;
    let seq = message["seq"].as_u64().unwrap_or(0);
    let id = hub().member.as_ref().and_then(|m| m.id.clone()).ok_or("Мир компании неизвестен.")?;
    hub().ui.mode = "taking".into();
    // Копия уже идёт вживую (преемник) — ждём последний пакет; иначе догоняем сами.
    let ready = |hub: &super::Hub| hub.world(&id).is_some_and(|w| w.clean && w.seq >= seq);
    let started = Instant::now();
    while !ready(&hub()) && started.elapsed() < Duration::from_secs(8) {
        thread::sleep(Duration::from_millis(100));
    }
    if !ready(&hub()) {
        let stop = Arc::new(AtomicBool::new(false));
        follow_loop(&id, game, &stop, Some(seq))?;
    }
    if let Some(f) = hub().member.as_mut().and_then(|m| m.follower.take()) {
        f.store(true, Ordering::Release);
    }
    let folder = copy_folder(game, &id);
    let (me, list) = {
        let hub = hub();
        let g = hub.game.clone().ok_or("Игра закрыта.")?;
        (players::Player { nick: g.game_nick, uuid: Some(g.game_uuid).filter(|u| !u.is_empty()) }, players_of(message))
    };
    become_host(game, &id, epoch, seq, &folder, &list, &me)?;
    // Мод открывает мир (сам выходит из прежнего); дальше lifecycle откроет его друзьям с арендой этой эпохи.
    let name = folder.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    let g = game.to_path_buf();
    let answer = mod_request(game, "world.open", "world.opened", &name, Duration::from_secs(20), || alive(&g));
    if answer.as_deref() != Some("ok") {
        let text = format!("Мир компании перешёл к тебе. Открой «{name}» в «Одиночной игре» — друзья зайдут сами.");
        notice(game, &text);
        hub().ui.note = Some(text);
    }
    log(game, &format!("принимаю хост, эпоха {epoch}, пакет {seq}"));
    Ok(())
}

/// Ники из «members»: хост и все на связи.
fn nicks_of(message: &Value) -> Vec<String> {
    let mut out: Vec<String> = message["list"].as_array().into_iter().flatten().filter_map(|m| m["nick"].as_str().map(str::to_owned)).collect();
    if let Some(host) = message["host"].as_str() {
        out.push(host.to_string());
    }
    out
}

fn players_of(message: &Value) -> Vec<players::Player> {
    message["players"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|p| {
                    let nick = p["nick"].as_str()?.to_string();
                    Some(players::Player { nick, uuid: p["uuid"].as_str().map(str::to_owned) })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Копия готова: инвентари по местам, подписи — точка отсчёта пакетов, аренда ждёт открытия мира.
fn become_host(game: &Path, id: &str, epoch: u64, seq: u64, folder: &Path, list: &[players::Player], me: &players::Player) -> Res<()> {
    players::prepare_for_host(folder, list, me)?;
    let sigs = pack::scan(folder, SystemTime::now()).ok();
    let mut hub = hub();
    let nicks: Vec<String> = list.iter().map(|p| p.nick.clone()).collect();
    super::add_players(&mut hub, id, &nicks, None);
    hub.pending = Some(Pending { id: id.to_string(), epoch, folder: folder.to_path_buf(), seq, sigs });
    hub.update(id, |w| w.clean = false);
    drop(hub);
    write_overlay(game, &json!({ "state": "changing", "nick": me.nick, "you": true, "until": util::time_ms() + 120_000 }));
    Ok(())
}

// ------------------------------------------------------------------ «Продолжить»

/// «Продолжить» в карточке мира компании. `dir_of` — папка сборки по slug. Ответ интерфейсу:
/// `{action:"launch", slug, world}` — запустить сборку с входом в мир (и открыть друзьям), `{action:"join", slug, server}` —
/// мир уже хостит друг, `{action:"opened"}` — игра уже шла и мод открыл мир, `{action:"wait", nick}` — мир забирает друг.
pub fn continue_world(id: &str, dir_of: impl Fn(&str) -> Option<PathBuf>) -> Res<Value> {
    if !util::is_hex(id, 32) {
        return Err("Неверный мир.".into());
    }
    let (address, ticket, local) = {
        let mut hub = hub();
        (hub.relay()?, hub.ticket()?, hub.world(id).cloned())
    };
    let local = local.ok_or("Этот мир ещё не бывал на этом ПК — зайди в него к другу хотя бы раз.")?;
    let reply = client::request(address, &json!({ "t": "claim", "ticket": ticket, "world": { "id": id } }))?;
    match reply["t"].as_str().unwrap_or_default() {
        "hosted" => {
            let port = reply["port"].as_u64().unwrap_or(0);
            Ok(json!({ "action": "join", "slug": local.slug, "server": JoinTarget::from_port(port)?.address(), "nick": reply["nick"] }))
        }
        "taken" => Ok(json!({ "action": "wait", "nick": reply["nick"] })),
        "no_copy" => Err(format!("Свежая копия мира — у {}: подожди, пока он зайдёт.", reply["nick"].as_str().unwrap_or("последнего хоста"))),
        "granted" => {
            let epoch = reply["epoch"].as_u64().ok_or("Неверный ответ VORDA Link.")?;
            let seq = reply["seq"].as_u64().unwrap_or(0);
            let game = dir_of(&local.slug).ok_or("Сборка этого мира удалена — установи её снова.")?;
            let folder = copy_folder(&game, id);
            let fresh = local.clean && local.seq == seq && folder.join("level.dat").exists();
            if !fresh {
                hub().ui = super::Ui { mode: "taking".into(), world: Some(id.into()), name: Some(local.name.clone()), ..super::Ui::default() };
                let stop = Arc::new(AtomicBool::new(false));
                follow_loop(id, &game, &stop, Some(seq))?;
            }
            let list = players_of(&reply);
            let running = hub().game.as_ref().filter(|g| g.slug == local.slug).map(|g| (g.game_nick.clone(), g.game_uuid.clone()));
            let name = folder.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
            if let Some((nick, uuid)) = running {
                let me = players::Player { nick, uuid: Some(uuid).filter(|u| !u.is_empty()) };
                become_host(&game, id, epoch, seq, &folder, &list, &me)?;
                let g = game.clone();
                if mod_request(&game, "world.open", "world.opened", &name, Duration::from_secs(20), || alive(&g)).as_deref() == Some("ok") {
                    return Ok(json!({ "action": "opened" }));
                }
                return Ok(json!({ "action": "launch", "slug": local.slug, "world": name, "restart": true }));
            }
            // Игра ещё не запущена: инвентари разложит before_launch, когда станет известен игровой аккаунт.
            hub().pending = Some(Pending { id: id.into(), epoch, folder: folder.clone(), seq, sigs: None });
            hub().update(id, |w| w.slug = local.slug.clone());
            let mut hub = hub();
            hub.ui.mode = "taking".into();
            drop(hub);
            *PLAYERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = list;
            Ok(json!({ "action": "launch", "slug": local.slug, "world": name }))
        }
        _ => Err(client::error_text(&reply)),
    }
}

static PLAYERS: std::sync::Mutex<Vec<players::Player>> = std::sync::Mutex::new(Vec::new());

/// game.rs перед запуском с входом в мир: если это мир компании, который этот ПК забирает, — разложить инвентари под
/// игровой аккаунт этого запуска и запомнить точку отсчёта пакетов.
pub fn before_launch(dir: &Path, world: Option<&str>, nick: &str, uuid: &str) {
    let Some(world) = world else { return };
    let folder = dir.join("saves").join(world);
    let pending = hub().pending.as_ref().filter(|p| p.sigs.is_none() && p.folder == folder).map(|p| (p.id.clone(), p.epoch, p.seq));
    let Some((id, epoch, seq)) = pending else { return };
    let list = PLAYERS.lock().map(|l| l.clone()).unwrap_or_default();
    let me = players::Player { nick: nick.into(), uuid: Some(uuid.to_string()).filter(|u| !u.is_empty()) };
    if let Err(e) = become_host(dir, &id, epoch, seq, &folder, &list, &me) {
        log(dir, &format!("подготовка мира: {e}"));
    }
}
