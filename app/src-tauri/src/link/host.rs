//! Сторона хозяина: LAN-агент в игре (открывает мир для сети по запросу лаунчера)
//! и ретранслятор VORDA Link (playvorda.ru:25600), который даёт миру публичный адрес.

use super::{
    direct,
    join::{self, JoinTarget},
    nexus,
};
use crate::util::{self, Cancel, Res};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{self, BufRead, BufReader, Write},
    net::{Shutdown, SocketAddr, TcpStream},
    path::{Component, Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, OnceLock, PoisonError,
    },
    thread,
    time::{Duration, Instant},
};

const PUBLIC_HOST: &str = "playvorda.ru";
const CONTROL_PORT: u16 = 25600;
const MAX_CONTROL: usize = 2048;
const MAX_FORWARDS: usize = 12;
const REPLY_LIMIT: u64 = 1024;
/// Сколько ждать ответа агента. Агенту в игре даётся 20 с на игровом потоке, плюс загрузка классов.
const LAN_TIMEOUT: Duration = Duration::from_secs(45);
/// Пока ждём «ready» от ретранслятора — активное ожидание, проверяем отмену часто.
const HANDSHAKE_POLL: Duration = Duration::from_millis(250);
/// После «ready» поток управления спит в чтении: просыпается не чаще раза в 30 с.
const IDLE_READ: Duration = Duration::from_secs(30);
/// Ретранслятор пингует регулярно; столько тишины — связь потеряна.
const SILENCE_LIMIT: Duration = Duration::from_secs(70);

#[derive(Debug, PartialEq, Eq)]
pub enum LanReply {
    Opened(u16),
    AlreadyOpen,
    NoWorld,
}

/// `root/instances/<папка>` — обычные папки; возвращает `<папка>/.vorda` (создаёт при нужде).
fn lan_directory(root: &Path, game: &Path) -> Res<PathBuf> {
    let valid = game.strip_prefix(root).is_ok_and(|relative| {
        let mut components = relative.components();
        matches!(components.next(), Some(Component::Normal(name)) if name == "instances")
            && matches!(components.next(), Some(Component::Normal(_)))
            && components.next().is_none()
    });
    if !valid || !util::real_dir(root) || !util::real_dir(&root.join("instances")) || !util::real_dir(game) {
        return Err("Не удалось подтвердить папку текущей сборки.".into());
    }
    let metadata = game.join(".vorda");
    if !util::real_dir(&metadata) {
        match fs::create_dir(&metadata) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists && util::real_dir(&metadata) => {}
            Err(_) => return Err("Папка настроек сборки недоступна.".into()),
        }
    }
    Ok(metadata)
}

/// `-javaagent:` с LAN-агентом. Игра запускается с папкой сборки как текущей, поэтому путь
/// относительный: особые символы в пути диска не смогут поменять параметры JVM.
pub fn agent_argument(root: &Path, game: &Path, cancel: &Cancel) -> Res<String> {
    if cancel.is_canceled() {
        return Err("Подготовка VORDA Link отменена.".into());
    }
    let directory = lan_directory(root, game)?;
    check_lan_artifacts(&directory)?;
    let jar = nexus::ensure_lan_agent(root, cancel)?;
    let relative = jar.strip_prefix(root).map_err(|_| "Не удалось подтвердить файл подключения VORDA Link.")?;
    let tail = relative.to_str().ok_or("Не удалось прочитать путь к файлу VORDA Link.")?.replace('\\', "/");
    if tail.chars().any(|c| c.is_whitespace() || c == '=' || c.is_control()) {
        return Err("Не удалось подтвердить файл подключения VORDA Link.".into());
    }
    Ok(format!("-javaagent:../../{tail}"))
}

/// Одно открытие мира на папку сборки одновременно.
struct OpenRequest(PathBuf);

fn requests() -> &'static Mutex<HashSet<PathBuf>> {
    static ACTIVE: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    ACTIVE.get_or_init(|| Mutex::new(HashSet::new()))
}

impl OpenRequest {
    /// Предыдущий запрос (отменённый «Повторить») освобождает папку в пределах ~250 мс —
    /// подождём его чуть-чуть, а не откажем сразу.
    fn acquire(metadata: &Path, cancel: &Cancel) -> Res<Self> {
        let key = fs::canonicalize(metadata).map_err(|_| "Папка настроек сборки недоступна.")?;
        let until = Instant::now() + Duration::from_secs(2);
        loop {
            if requests().lock().unwrap_or_else(PoisonError::into_inner).insert(key.clone()) {
                return Ok(Self(key));
            }
            if cancel.is_canceled() {
                return Err("Открытие мира отменено.".into());
            }
            if Instant::now() >= until {
                return Err("Открытие этого мира уже идёт.".into());
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for OpenRequest {
    fn drop(&mut self) {
        requests().lock().unwrap_or_else(PoisonError::into_inner).remove(&self.0);
    }
}

pub fn request_world(root: &Path, game: &Path, cancel: &Cancel) -> Res<LanReply> {
    let metadata = lan_directory(root, game)?;
    let _request = OpenRequest::acquire(&metadata, cancel)?;
    request_world_with_timeout(&metadata, cancel, LAN_TIMEOUT)
}

/// Случайная метка запроса (32 hex): по ней отличаем ответ на этот запрос от устаревшего.
fn nonce() -> String {
    use sha2::{Digest, Sha256};
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::AtomicU64;
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u64(SEQUENCE.fetch_add(1, Ordering::Relaxed));
    let local = 0u8;
    let seed = format!(
        "{}-{:?}-{}-{:p}-{:?}",
        hasher.finish(),
        std::time::SystemTime::now(),
        std::process::id(),
        &local,
        thread::current().id()
    );
    let digest = Sha256::digest(seed.as_bytes());
    digest[..16].iter().map(|byte| format!("{byte:02x}")).collect()
}

fn request_world_with_timeout(metadata: &Path, cancel: &Cancel, timeout: Duration) -> Res<LanReply> {
    const STOPPED: &str = "Открытие мира отменено.";
    if cancel.is_canceled() {
        return Err(STOPPED.into());
    }
    let pending = metadata.join("lan.request");
    let reply = metadata.join("lan.result");
    check_lan_artifacts(metadata)?;
    let nonce = nonce();
    // После прерванной игры может остаться старый запрос: свежая метка отличает ответы,
    // а атомарная замена гарантирует, что Java увидит запрос целиком.
    util::atomic_write(&pending, nonce.as_bytes()).map_err(|_| "Minecraft не получил запрос на открытие мира.")?;
    let until = Instant::now() + timeout;
    loop {
        let canceled = cancel.is_canceled();
        if canceled || Instant::now() >= until {
            if read_lan_file(&pending).ok().flatten().as_deref() == Some(nonce.as_str()) {
                let _ = fs::remove_file(&pending);
            }
            return Err(if canceled {
                STOPPED
            } else {
                "Minecraft не ответил на открытие мира. Открой мир для сети в игре и повтори."
            }
            .into());
        }
        if let Some(text) = read_lan_file(&reply)? {
            let mut lines = text.lines();
            if lines.next().map(str::trim) == Some(nonce.as_str()) {
                return parse_reply(lines.next().unwrap_or(""));
            }
        }
        thread::sleep(Duration::from_millis(200));
    }
}

/// 03.12 (пати, B4): игра гостя уже идёт — попросить мод VORDA Link 1.0.4+ зайти в мир друга без перезапуска.
/// `.vorda/join.request` = «метка\nадрес\nсрок (мс эпохи)», ответ `join.result` = «метка\nok|busy|bad|error …».
/// true — мод начал вход; false — игрок в мире или подключается (busy), мод не ответил за `limit` (старый мод, игра
/// висит), игра закрылась (`alive`) или файлы подменены: лаунчер перезапустит игру с входом.
pub fn ask_mod_to_join(root: &Path, game: &Path, address: &str, limit: Duration, alive: impl Fn() -> bool) -> bool {
    match lan_directory(root, game) {
        Ok(metadata) => join_request(&metadata, address, limit, alive),
        Err(_) => false,
    }
}

fn join_request(metadata: &Path, address: &str, limit: Duration, alive: impl Fn() -> bool) -> bool {
    if JoinTarget::parse(address).is_err() {
        return false;
    }
    let pending = metadata.join("join.request");
    let reply = metadata.join("join.result");
    for file in ["join.request", "join.result", "join.result.tmp"] {
        let path = metadata.join(file);
        match fs::symlink_metadata(&path) {
            // подложенная ссылка — мод писал бы через неё; не просим
            Ok(info) if !info.is_file() || util::is_link(&info) => return false,
            // старый ответ и недописанный файл мода — убрать, чтобы не принять чужой ответ и не писать через жёсткую ссылку
            Ok(_) if file != "join.request" => {
                let _ = fs::remove_file(&path);
            }
            _ => {}
        }
    }
    let id = nonce();
    let until = util::time_ms() + limit.as_millis() as u64;
    if util::atomic_write(&pending, format!("{id}\n{address}\n{until}\n").as_bytes()).is_err() {
        return false;
    }
    let deadline = Instant::now() + limit;
    let answer = loop {
        if Instant::now() >= deadline || !alive() {
            break None;
        }
        if let Ok(Some(text)) = read_lan_file(&reply) {
            let mut lines = text.lines();
            if lines.next().map(str::trim) == Some(id.as_str()) {
                break Some(lines.next().unwrap_or("").trim().to_string());
            }
        }
        thread::sleep(Duration::from_millis(200));
    };
    // Мод не взял запрос — убрать, чтобы он не зашёл позже, когда игра уже перезапускается
    if read_lan_file(&pending).ok().flatten().is_some_and(|t| t.lines().next().map(str::trim) == Some(id.as_str())) {
        let _ = fs::remove_file(&pending);
    }
    answer.as_deref() == Some("ok")
}

fn parse_reply(status: &str) -> Res<LanReply> {
    match status.trim() {
        "already" => Ok(LanReply::AlreadyOpen),
        "no-world" => Ok(LanReply::NoWorld),
        status => status
            .strip_prefix("ok ")
            .and_then(|port| port.trim().parse::<u16>().ok())
            .filter(|port| *port > 0)
            .map(LanReply::Opened)
            .ok_or_else(|| "Minecraft не открыл мир для сети. Попробуй открыть его из игры.".into()),
    }
}

fn read_lan_file(path: &Path) -> Res<Option<String>> {
    match fs::symlink_metadata(path) {
        Ok(info) if info.is_file() && !util::is_link(&info) && info.len() <= REPLY_LIMIT => {
            match util::read_limited(path, REPLY_LIMIT) {
                Ok(Some(bytes)) => Ok(String::from_utf8(bytes).ok()),
                Ok(None) => Ok(None),
                // Агент как раз заменяет файл — прочитаем на следующем круге.
                Err(_) => Ok(None),
            }
        }
        // Ответ агента не бывает больше килобайта: слишком большой файл — чужой, игнорируем.
        Ok(info) if info.is_file() && !util::is_link(&info) => Ok(None),
        Ok(_) => Err("Формат файла ответа Minecraft не поддерживается.".into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err("Не удалось проверить ответ Minecraft.".into()),
    }
}

fn check_lan_artifacts(metadata: &Path) -> Res<()> {
    for file in ["lan.request", "lan.result", "lan.result.tmp"] {
        let path = metadata.join(file);
        match fs::symlink_metadata(&path) {
            Ok(info) if !info.is_file() || util::is_link(&info) => {
                return Err("Открытие мира остановлено: файл ответа ссылается на другое место.".into());
            }
            Ok(_) if file == "lan.result.tmp" => {
                // Агент обрезает этот файл по имени. Сначала удаляем старый, чтобы подложенная
                // жёсткая ссылка не дала агенту обрезать чужой файл.
                match fs::remove_file(path) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                    Err(_) => return Err("Временный файл ответа Minecraft недоступен.".into()),
                }
            }
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                return Err("Файл ответа Minecraft недоступен.".into());
            }
            _ => {}
        }
    }
    Ok(())
}

/// Пропуск хозяина для ретранслятора. Не попадает ни в интерфейс, ни в логи, ни в аргументы Java.
pub struct RelayTicket(String);

impl std::fmt::Debug for RelayTicket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RelayTicket([скрыто])")
    }
}

impl RelayTicket {
    /// Сам пропуск — для соединений «Мира компании» с тем же ретранслятором (link/world/client.rs).
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    /// Сколько друзей пускает мир (число «f<N>» в пропуске; старый пропуск без числа — 2, как у ретранслятора).
    pub(crate) fn friends(&self) -> usize {
        self.0
            .split('.')
            .find_map(|part| part.strip_prefix('f').filter(|n| (1..=2).contains(&n.len())).and_then(|n| n.parse().ok()))
            .map_or(2, |n: usize| n.min(12))
    }

    /// Разбирает ответ POST /api/link/ticket. Узел и порт обязаны быть ретранслятором VORDA.
    pub fn parse(reply: &Value) -> Res<Self> {
        if reply.get("host").and_then(Value::as_str) != Some(PUBLIC_HOST)
            || reply.get("port").and_then(Value::as_u64) != Some(CONTROL_PORT.into())
        {
            return Err("Сайт вернул неизвестный узел VORDA Link.".into());
        }
        let ticket = reply.get("ticket").and_then(Value::as_str).ok_or("Сайт не выдал пропуск VORDA Link.")?;
        if ticket.len() > 164 {
            return Err("Формат пропуска VORDA Link не распознан.".into());
        }
        let parts = ticket.split('.').collect::<Vec<_>>();
        let (user, expires, signature) = match parts.as_slice() {
            [user, expires, signature] => (*user, *expires, *signature),
            [user, expires, friends, signature]
                if friends.strip_prefix('f').is_some_and(|value| {
                    (1..=2).contains(&value.len())
                        && value.bytes().all(|b| b.is_ascii_digit())
                        && value.parse::<u8>().is_ok_and(|value| value <= 12)
                }) =>
            {
                (*user, *expires, *signature)
            }
            _ => return Err("Формат пропуска VORDA Link не распознан.".into()),
        };
        if !(1..=80).contains(&user.len())
            || !user.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
            || !(10..=13).contains(&expires.len())
            || !expires.bytes().all(|byte| byte.is_ascii_digit())
            || !expires.parse::<u64>().is_ok_and(|expires| expires > util::time_ms())
            || !util::is_hex(signature, 64)
        {
            return Err("Сайт выдал недействительный пропуск VORDA Link.".into());
        }
        Ok(Self(ticket.into()))
    }
}

type Sockets = (TcpStream, TcpStream);

struct Active {
    open: AtomicBool,
    forwards: Mutex<HashMap<String, Option<Sockets>>>,
    /// 05.12: лимит друзей — общий для ретранслятора и прямого пути (link/direct.rs).
    gate: Arc<direct::Gate>,
}

impl Active {
    fn forwards(&self) -> std::sync::MutexGuard<'_, HashMap<String, Option<Sockets>>> {
        self.forwards.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn stop(&self) {
        self.open.store(false, Ordering::Release);
        let sockets = self.forwards().drain().filter_map(|(_, value)| value).collect::<Vec<_>>();
        for (one, other) in sockets {
            let _ = one.shutdown(Shutdown::Both);
            let _ = other.shutdown(Shutdown::Both);
        }
    }
}

/// Строки ретранслятору из другого потока («Мир компании»: beat, leave, final, company).
#[derive(Clone)]
pub struct LineSender {
    stream: Arc<Mutex<TcpStream>>,
    active: Arc<Active>,
}

impl LineSender {
    pub fn send(&self, message: Value) -> bool {
        self.is_open() && self.stream.lock().map(|mut stream| send(&mut stream, message).is_ok()).unwrap_or(false)
    }

    pub fn is_open(&self) -> bool {
        self.active.open.load(Ordering::Acquire)
    }
}

/// Открытый через ретранслятор мир. Drop закрывает управление и все соединения друзей.
pub struct RelaySession {
    target: JoinTarget,
    control: TcpStream,
    active: Arc<Active>,
    /// Кроссплей: адрес шлюза для друзей с Bedrock («playvorda.ru:19132»), если ретранслятор открыл мир для Bedrock.
    bedrock: Option<String>,
    /// «Мир компании» (04.12): ответ ретранслятора о мире ({id, epoch, seq, stored, name}), если мир — компании.
    company: Option<Value>,
    /// Адрес ретранслятора — для пакетов мира компании (отдельные соединения к тому же узлу).
    relay: SocketAddr,
    /// 05.12: прямой путь к гостям (QUIC), ретранслятор — встреча и запасной путь. Живёт, пока открыт мир:
    /// Drop закрывает прямые соединения.
    _direct: direct::HostDirect,
}

/// Сообщения ретранслятора о мире компании (members, changing, handed, alone, rebase, ready, error) — в link/world.
pub type CompanyMessages = Box<dyn Fn(Value) + Send + 'static>;

/// Версия Minecraft, которую переводит Geyser на шлюзе VORDA (docs/android/CROSSPLAY.md; то же — LINK_BEDROCK_JAVA).
pub const BEDROCK_JAVA: &str = "26.3";

/// Можно ли просить кроссплей для ванильного мира этой версии (26.11): 26.3 Geyser переводит сам, остальные релизы
/// 1.8 … 26.3 — через ViaProxy на шлюзе VORDA (site/deploy/link-relay.cjs, LINK_BEDROCK_VIA). Решает ретранслятор:
/// старый или без ViaProxy ответит «ready» без `bedrock`, и мир откроется как обычно — `bedrock_address()` пуст.
pub fn crossplay_version(minecraft: &str) -> bool {
    let parts: Vec<u32> = match minecraft.split('.').map(str::parse).collect::<Result<_, _>>() {
        Ok(parts) => parts,
        Err(_) => return false,
    };
    match parts.as_slice() {
        [1, minor] | [1, minor, _] => *minor >= 8,
        [26, minor] | [26, minor, _] => *minor <= 3,
        _ => false,
    }
}

impl RelaySession {
    /// Открыть мир и пустить в него друзей с Bedrock (Geyser на сервере VORDA). `minecraft` — версия мира хозяина:
    /// ретранслятор откроет мир для Bedrock, только если это версия Geyser или (с ViaProxy на шлюзе) другой релиз из
    /// `crossplay_version`, иначе — обычный мир, `bedrock_address()` пуст.
    pub fn connect_crossplay(
        ticket: RelayTicket,
        local_port: u16,
        minecraft: &str,
        cancel: &Cancel,
        on_full: impl Fn(u8) + Send + 'static,
    ) -> Res<Self> {
        if local_port == 0 {
            return Err("Minecraft не сообщил номер своего сетевого порта.".into());
        }
        let address = join::resolve(PUBLIC_HOST, CONTROL_PORT, cancel, join::DNS_LIMIT)
            .map_err(|_| "Узел VORDA Link недоступен. Проверь интернет.")?
            .into_iter()
            .find(SocketAddr::is_ipv4)
            .ok_or("Узел VORDA Link недоступен.")?;
        Self::connect_with(ticket, address, local_port, Some(minecraft), cancel, on_full)
    }

    /// Адрес для друзей с Bedrock, если мир открыт для них.
    pub fn bedrock_address(&self) -> Option<&str> {
        self.bedrock.as_deref()
    }

    pub fn connect(
        ticket: RelayTicket,
        local_port: u16,
        local_relay: Option<SocketAddr>,
        cancel: &Cancel,
        on_full: impl Fn(u8) + Send + 'static,
    ) -> Res<Self> {
        if local_port == 0 {
            return Err("Minecraft не сообщил номер своего сетевого порта.".into());
        }
        let address = match local_relay {
            Some(address) if address.ip().is_loopback() => address,
            Some(_) => return Err("Неверный адрес локального VORDA Link.".into()),
            None => join::resolve(PUBLIC_HOST, CONTROL_PORT, cancel, join::DNS_LIMIT)
                .map_err(|error| {
                    if error.kind() == io::ErrorKind::Interrupted {
                        "Открытие мира отменено."
                    } else {
                        "Узел VORDA Link недоступен. Проверь интернет."
                    }
                })?
                .into_iter()
                .find(SocketAddr::is_ipv4)
                .ok_or("Узел VORDA Link недоступен.")?,
        };
        Self::connect_to(ticket, address, local_port, cancel, on_full)
    }

    pub fn address(&self) -> String {
        self.target.address()
    }

    /// «Мир компании»: открыть мир хостом с приветствием `world` ({id, epoch, create?, name, mc, nick, uuid}).
    pub fn connect_company(
        ticket: RelayTicket,
        local_port: u16,
        local_relay: Option<SocketAddr>,
        world: Value,
        cancel: &Cancel,
        on_full: impl Fn(u8) + Send + 'static,
        on_company: CompanyMessages,
    ) -> Res<Self> {
        if local_port == 0 {
            return Err("Minecraft не сообщил номер своего сетевого порта.".into());
        }
        let address = relay_address(local_relay, cancel)?;
        Self::connect_inner(ticket, address, local_port, None, Some(world), cancel, on_full, Some(on_company))
    }

    pub fn line_sender(&self) -> Option<LineSender> {
        Some(LineSender { stream: Arc::new(Mutex::new(self.control.try_clone().ok()?)), active: Arc::clone(&self.active) })
    }

    pub fn company(&self) -> Option<&Value> {
        self.company.as_ref()
    }

    pub fn relay_address(&self) -> SocketAddr {
        self.relay
    }

    /// Строка ретранслятору по управляющему соединению (beat, leave, final, company). false — связи нет.
    pub fn send_line(&self, message: Value) -> bool {
        self.is_open() && self.control.try_clone().and_then(|mut stream| send(&mut stream, message)).is_ok()
    }

    /// «Мир компании»: держатель аренды раз в секунду говорит «жив» — иначе ретранслятор за 4 с передаст мир.
    pub fn start_beats(&self) {
        let (active, Ok(mut stream)) = (Arc::clone(&self.active), self.control.try_clone()) else { return };
        let _ = thread::Builder::new().name("vorda-company-beat".into()).spawn(move || {
            while active.open.load(Ordering::Acquire) {
                if send(&mut stream, json!({ "t": "beat" })).is_err() {
                    break;
                }
                thread::sleep(Duration::from_secs(1));
            }
        });
    }

    pub fn is_open(&self) -> bool {
        self.active.open.load(Ordering::Acquire)
    }

    fn connect_to(
        ticket: RelayTicket,
        address: SocketAddr,
        local_port: u16,
        cancel: &Cancel,
        on_full: impl Fn(u8) + Send + 'static,
    ) -> Res<Self> {
        Self::connect_with(ticket, address, local_port, None, cancel, on_full)
    }

    fn connect_with(
        ticket: RelayTicket,
        address: SocketAddr,
        local_port: u16,
        crossplay: Option<&str>,
        cancel: &Cancel,
        on_full: impl Fn(u8) + Send + 'static,
    ) -> Res<Self> {
        Self::connect_inner(ticket, address, local_port, crossplay, None, cancel, on_full, None)
    }

    #[allow(clippy::too_many_arguments)]
    fn connect_inner(
        ticket: RelayTicket,
        address: SocketAddr,
        local_port: u16,
        crossplay: Option<&str>,
        world: Option<Value>,
        cancel: &Cancel,
        on_full: impl Fn(u8) + Send + 'static,
        on_company: Option<CompanyMessages>,
    ) -> Res<Self> {
        const SETUP: &str = "Не удалось настроить соединение VORDA Link.";
        if cancel.is_canceled() {
            return Err("Открытие мира отменено.".into());
        }
        let mut control = TcpStream::connect_timeout(&address, Duration::from_secs(5))
            .map_err(|_| "Нет связи с VORDA Link. Проверь интернет.")?;
        control.set_nodelay(true).map_err(|_| SETUP)?;
        control.set_read_timeout(Some(HANDSHAKE_POLL)).map_err(|_| SETUP)?;
        control.set_write_timeout(Some(Duration::from_secs(3))).map_err(|_| SETUP)?;
        // Старый ретранслятор поля bedrock/mc/direct не знает и просто их не читает — мир откроется как обычно.
        let mut hello = match (crossplay, &world) {
            (_, Some(world)) => json!({ "t": "host", "ticket": ticket.0, "world": world }),
            (Some(minecraft), None) => json!({ "t": "host", "ticket": ticket.0, "bedrock": true, "mc": minecraft }),
            (None, None) => json!({ "t": "host", "ticket": ticket.0 }),
        };
        // 05.12: этот лаунчер умеет прямой путь (link/direct.rs) — ретранслятор будет сводить с ним гостей.
        if direct::available() {
            hello["direct"] = json!(1);
        }
        // Мир компании: лимит держит ретранслятор (у мира свой, бывает больше, чем в пропуске хоста).
        let gate = direct::Gate::new(if world.is_some() { 12 } else { ticket.friends() });
        send(&mut control, hello)
            .map_err(|_| "VORDA Link не принял запрос на открытие мира.")?;
        let read_socket = control.try_clone().map_err(|_| "Соединение VORDA Link недоступно.")?;
        let mut reader = BufReader::new(read_socket);
        let mut pending = Vec::new();
        let until = Instant::now() + Duration::from_secs(12);
        let (target, bedrock, company) = loop {
            if cancel.is_canceled() {
                return Err("Открытие мира отменено.".into());
            }
            if Instant::now() >= until {
                return Err("VORDA Link не подтвердил открытие мира.".into());
            }
            let Some(message) = line(&mut reader, &mut pending).map_err(|_| "VORDA Link закрыл подключение.")?
            else {
                continue;
            };
            match message.get("t").and_then(Value::as_str) {
                Some("ready") => {
                    let port =
                        message.get("port").and_then(Value::as_u64).ok_or("VORDA Link вернул неверный адрес.")?;
                    // Шлюз Bedrock — только наш хост и порт 19132–19199: ответ не уведёт друзей на чужой адрес.
                    let bedrock = message.get("bedrock").and_then(|b| {
                        let host = b.get("host").and_then(Value::as_str)?;
                        let port = b.get("port").and_then(Value::as_u64).filter(|p| (19132..=19199).contains(p))?;
                        (crossplay.is_some() && host == PUBLIC_HOST).then(|| format!("{host}:{port}"))
                    });
                    let company = message.get("company").filter(|c| c.is_object() && world.is_some()).cloned();
                    break (JoinTarget::from_port(port)?, bedrock, company);
                }
                // Мир компании: причина от ретранслятора (мир у другого хоста, сначала «Продолжить»…) — игроку как есть.
                Some("error") if world.is_some() => {
                    let text = message.get("error").and_then(Value::as_str).map(|t| util::clean_text(t, 200)).unwrap_or_default();
                    let code = message.get("code").and_then(Value::as_str).unwrap_or("error");
                    return Err(format!("{}{}", if text.is_empty() { "VORDA Link не открыл мир компании." } else { &text }, if code == "error" { String::new() } else { format!(" [{code}]") }));
                }
                Some("error") => return Err("VORDA Link не принял пропуск. Повтори открытие мира.".into()),
                Some("ping") => {
                    send(&mut control, json!({ "t": "pong" })).map_err(|_| "VORDA Link закрыл подключение.")?
                }
                _ => {}
            }
        };
        // Дальше поток управления спит в чтении; закрытие сессии будит его через shutdown.
        control.set_read_timeout(Some(IDLE_READ)).map_err(|_| SETUP)?;
        let active = Arc::new(Active { open: AtomicBool::new(true), forwards: Mutex::new(HashMap::new()), gate: Arc::clone(&gate) });
        let worker = Arc::clone(&active);
        let mut write_socket = control.try_clone().map_err(|_| "Соединение VORDA Link недоступно.")?;
        let on_full = Arc::new(Mutex::new(on_full));
        let full = Arc::clone(&on_full);
        let direct = direct::HostDirect::new(
            local_port,
            gate,
            Box::new(move |friends| (full.lock().unwrap_or_else(PoisonError::into_inner))(friends)),
        );
        let peers = direct.handle();
        thread::Builder::new()
            .name("vorda-link-control".into())
            .spawn(move || {
                let mut last_seen = Instant::now();
                while worker.open.load(Ordering::Acquire) && last_seen.elapsed() < SILENCE_LIMIT {
                    let message = match line(&mut reader, &mut pending) {
                        Ok(Some(message)) => message,
                        Ok(None) => continue,
                        Err(_) => break,
                    };
                    last_seen = Instant::now();
                    match message.get("t").and_then(Value::as_str) {
                        Some("ping") => {
                            if send(&mut write_socket, json!({ "t": "pong" })).is_err() {
                                break;
                            }
                        }
                        Some("open") => {
                            if let Some(id) =
                                message.get("id").and_then(Value::as_str).filter(|id| util::is_hex(id, 24))
                            {
                                forward(&worker, address, local_port, id);
                            }
                        }
                        Some("full") => {
                            if let Some(friends) =
                                message.get("friends").and_then(Value::as_u64).filter(|value| *value <= 12)
                            {
                                (on_full.lock().unwrap_or_else(PoisonError::into_inner))(friends as u8);
                            }
                        }
                        // 05.12, прямой путь: гость хочет напрямую / адрес гостя для пробива NAT.
                        Some("peer") => {
                            if let Ok(mut stream) = write_socket.try_clone() {
                                peers.peer(&message, address.ip(), Box::new(move |line| send(&mut stream, line).is_ok()));
                            }
                        }
                        Some("punch") => peers.punch(&message),
                        Some("error") => {
                            match &on_company {
                                Some(on_company) => on_company(message),
                                // Обычный мир, который хост сделал миром компании («company» → «ready» с миром).
                                None => super::world::relay_message(message),
                            }
                            break;
                        }
                        _ => {
                            match &on_company {
                                Some(on_company) => on_company(message),
                                // Обычный мир, который хост сделал миром компании («company» → «ready» с миром).
                                None => super::world::relay_message(message),
                            }
                        }
                    }
                }
                worker.stop();
                let _ = write_socket.shutdown(Shutdown::Both);
            })
            .map_err(|_| "Не удалось запустить соединение VORDA Link.")?;
        Ok(Self { target, control, active, bedrock, company, relay: address, _direct: direct })
    }
}

impl Drop for RelaySession {
    fn drop(&mut self) {
        self.active.stop();
        let _ = self.control.shutdown(Shutdown::Both);
    }
}

/// Адрес ретранслятора: свой для локальных тестов (только 127.0.0.1) или playvorda.ru по IPv4.
pub(crate) fn relay_address(local_relay: Option<SocketAddr>, cancel: &Cancel) -> Res<SocketAddr> {
    match local_relay {
        Some(address) if address.ip().is_loopback() => Ok(address),
        Some(_) => Err("Неверный адрес локального VORDA Link.".into()),
        None => join::resolve(PUBLIC_HOST, CONTROL_PORT, cancel, join::DNS_LIMIT)
            .map_err(|_| "Узел VORDA Link недоступен. Проверь интернет.")?
            .into_iter()
            .find(SocketAddr::is_ipv4)
            .ok_or_else(|| "Узел VORDA Link недоступен.".into()),
    }
}

fn send(stream: &mut TcpStream, message: Value) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(&message)?;
    bytes.push(b'\n');
    // Одной записью: сообщение не разорвётся между двумя потоками, пишущими в сокет.
    stream.write_all(&bytes)
}

/// Одна строка JSON от ретранслятора. `Ok(None)` — истёк таймаут чтения, недочитанное
/// остаётся в `partial`.
fn line(reader: &mut BufReader<TcpStream>, partial: &mut Vec<u8>) -> io::Result<Option<Value>> {
    loop {
        let bytes = match reader.fill_buf() {
            Ok([]) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(bytes) => bytes,
            Err(error) if matches!(error.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock) => {
                return Ok(None)
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        let end = bytes.iter().position(|byte| *byte == b'\n');
        let size = end.map_or(bytes.len(), |offset| offset + 1);
        if partial.len() + size > MAX_CONTROL {
            return Err(io::ErrorKind::InvalidData.into());
        }
        partial.extend_from_slice(&bytes[..size]);
        reader.consume(size);
        if end.is_some() {
            let message = serde_json::from_slice(partial);
            partial.clear();
            return message.map(Some).map_err(Into::into);
        }
    }
}

fn forward(active: &Arc<Active>, address: SocketAddr, local_port: u16, id: &str) {
    {
        let mut forwards = active.forwards();
        if !active.open.load(Ordering::Acquire) || forwards.len() >= MAX_FORWARDS || forwards.contains_key(id) {
            return;
        }
        forwards.insert(id.into(), None);
    }
    let state = Arc::clone(active);
    let id = id.to_string();
    let worker_id = id.clone();
    let spawned = thread::Builder::new().name("vorda-link-player".into()).spawn(move || {
        let _ = pipe(&state, address, local_port, &worker_id);
        state.forwards().remove(&worker_id);
    });
    if spawned.is_err() {
        active.forwards().remove(&id);
    }
}

/// Мир хозяина на этом ПК: 127.0.0.1, а если там закрыто — [::1]. 30.11 (владелец: «мир друга не отвечает, хотя я
/// в мире»): Forge включает предпочтение IPv6, и мод VORDA Link 1.0.1 открывал мир на петле IPv6 (`::1`) — лаунчер
/// стучался только в 127.0.0.1, гости ждали и падали по тайм-ауту. Проверено на стенде Forge 1.20.1.
fn connect_game(local_port: u16) -> io::Result<TcpStream> {
    let v4 = SocketAddr::from(([127, 0, 0, 1], local_port));
    match TcpStream::connect_timeout(&v4, Duration::from_secs(3)) {
        Ok(stream) => Ok(stream),
        Err(first) => {
            let v6 = SocketAddr::from((std::net::Ipv6Addr::LOCALHOST, local_port));
            TcpStream::connect_timeout(&v6, Duration::from_secs(3)).map_err(|_| first)
        }
    }
}

fn pipe(active: &Active, address: SocketAddr, local_port: u16, id: &str) -> io::Result<()> {
    let mut game = connect_game(local_port)?;
    let mut relay = TcpStream::connect_timeout(&address, Duration::from_secs(5))?;
    relay.set_write_timeout(Some(Duration::from_secs(3)))?;
    {
        let mut forwards = active.forwards();
        if !active.open.load(Ordering::Acquire) {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        let state = forwards.get_mut(id).ok_or(io::ErrorKind::BrokenPipe)?;
        *state = Some((game.try_clone()?, relay.try_clone()?));
    }
    send(&mut relay, json!({ "t": "data", "id": id }))?;
    relay.set_write_timeout(None)?;
    game.set_nodelay(true)?;
    relay.set_nodelay(true)?;
    // 05.12: вход в игру занимает место друга — общий счёт с прямым путём; мест нет — «Мир полон» самому гостю.
    let _slot = match direct::gate_relay(&active.gate, &mut relay)? {
        Ok((first, slot)) => {
            game.write_all(&first)?;
            slot
        }
        Err(full) => {
            let _ = relay.write_all(&full);
            let _ = relay.shutdown(Shutdown::Write);
            return Ok(());
        }
    };
    let mut game_writer = game.try_clone()?;
    let mut relay_reader = relay.try_clone()?;
    thread::scope(|scope| {
        scope.spawn(|| {
            let _ = io::copy(&mut relay_reader, &mut game_writer);
            let _ = relay_reader.shutdown(Shutdown::Both);
            let _ = game_writer.shutdown(Shutdown::Both);
        });
        let _ = io::copy(&mut game, &mut relay);
        let _ = game.shutdown(Shutdown::Both);
        let _ = relay.shutdown(Shutdown::Both);
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::net::TcpListener;

    /// Forge + мод VORDA Link 1.0.1: мир слушает только [::1] (стенд 30.11) — лаунчер всё равно до него достаёт.
    #[test]
    fn game_on_ipv6_loopback_is_reached() {
        let Ok(listener) = TcpListener::bind("[::1]:0") else { return };
        let port = listener.local_addr().unwrap().port();
        let accept = std::thread::spawn(move || listener.accept().is_ok());
        assert!(connect_game(port).is_ok());
        assert!(accept.join().unwrap());
        let v4 = TcpListener::bind("127.0.0.1:0").unwrap();
        assert!(connect_game(v4.local_addr().unwrap().port()).is_ok());
    }

    fn ticket() -> Value {
        let expires = util::time_ms() + 60_000;
        json!({ "host": PUBLIC_HOST, "port": CONTROL_PORT, "ticket": format!("test.{expires}.f2.{}", "0".repeat(64)) })
    }

    #[test]
    fn host_ticket_cannot_contact_an_arbitrary_host_or_port() {
        let mut reply = ticket();
        assert!(RelayTicket::parse(&reply).is_ok());
        assert_eq!(format!("{:?}", RelayTicket::parse(&reply).unwrap()), "RelayTicket([скрыто])");
        reply["host"] = json!("127.0.0.1");
        assert!(RelayTicket::parse(&reply).is_err());
        reply["host"] = json!(PUBLIC_HOST);
        reply["port"] = json!(25602);
        assert!(RelayTicket::parse(&reply).is_err());
    }

    #[test]
    fn ticket_format_is_strict() {
        let expires = util::time_ms() + 60_000;
        let sig = "a".repeat(64);
        let ok = |ticket: String| {
            RelayTicket::parse(&json!({"host": PUBLIC_HOST, "port": CONTROL_PORT, "ticket": ticket})).is_ok()
        };
        assert!(ok(format!("user_1.{expires}.{sig}")));
        assert!(ok(format!("u.{expires}.f12.{sig}")));
        assert!(!ok(format!("u.{expires}.f13.{sig}")));
        assert!(!ok(format!("u.{expires}.f+1.{sig}")));
        assert!(!ok(format!("u.{}.{sig}", util::time_ms() - 1000)));
        assert!(!ok(format!("u.{expires}.{}", "A".repeat(64))));
        assert!(!ok(format!("u s.{expires}.{sig}")));
        assert!(!ok(format!("{}.{expires}.{sig}", "u".repeat(90))));
    }

    #[test]
    fn nonces_are_unique_hex() {
        let a = nonce();
        let b = nonce();
        assert!(util::is_hex(&a, 32));
        assert_ne!(a, b);
    }

    #[test]
    fn agent_argument_needs_an_instance_folder() {
        let root = tempfile::tempdir().unwrap();
        let game = root.path().join("instances").join("pack");
        assert!(agent_argument(root.path(), &game, &Cancel::new()).is_err());
        fs::create_dir_all(&game).unwrap();
        assert!(agent_argument(root.path(), &root.path().join("instances"), &Cancel::new()).is_err());
        assert!(agent_argument(root.path(), &game.join("x"), &Cancel::new()).is_err());
        let argument = agent_argument(root.path(), &game, &Cancel::new()).unwrap();
        assert_eq!(argument, "-javaagent:../../.vorda/lan-agent-2/vorda-lan-agent.jar");
        assert!(game.join(".vorda").is_dir());
        let cancel = Cancel::new();
        cancel.cancel();
        assert!(agent_argument(root.path(), &game, &cancel).is_err());
    }

    fn fake_agent(dir: PathBuf, answer: &'static str) -> thread::JoinHandle<()> {
        thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(3);
            loop {
                if let Ok(nonce) = fs::read_to_string(dir.join("lan.request")) {
                    util::atomic_write(&dir.join("lan.result"), format!("{nonce}\n{answer}\n").as_bytes()).unwrap();
                    break;
                }
                assert!(Instant::now() < deadline);
                thread::sleep(Duration::from_millis(10));
            }
        })
    }

    #[test]
    fn requests_a_nonce_and_ignores_a_stale_lan_result() {
        let directory = tempfile::tempdir().unwrap();
        let metadata = directory.path();
        fs::write(metadata.join("lan.result"), "stale\nok 25501\n").unwrap();
        let agent = fake_agent(metadata.to_path_buf(), "ok 25503");
        assert_eq!(
            request_world_with_timeout(metadata, &Cancel::new(), Duration::from_secs(3)).unwrap(),
            LanReply::Opened(25503)
        );
        agent.join().unwrap();
        fs::remove_file(metadata.join("lan.request")).unwrap();
        let agent = fake_agent(metadata.to_path_buf(), "no-world");
        assert_eq!(
            request_world_with_timeout(metadata, &Cancel::new(), Duration::from_secs(3)).unwrap(),
            LanReply::NoWorld
        );
        agent.join().unwrap();
    }

    #[test]
    fn times_out_and_cancels_leaving_no_request_behind() {
        let directory = tempfile::tempdir().unwrap();
        let metadata = directory.path();
        let started = Instant::now();
        assert!(request_world_with_timeout(metadata, &Cancel::new(), Duration::from_millis(300)).is_err());
        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(!metadata.join("lan.request").exists());
        let cancel = Cancel::new();
        let flag = cancel.clone();
        let stopper = thread::spawn(move || {
            thread::sleep(Duration::from_millis(150));
            flag.cancel();
        });
        let started = Instant::now();
        assert_eq!(
            request_world_with_timeout(metadata, &cancel, Duration::from_secs(30)),
            Err("Открытие мира отменено.".into())
        );
        assert!(started.elapsed() < Duration::from_secs(2));
        stopper.join().unwrap();
        assert!(!metadata.join("lan.request").exists());
    }

    /// Мод VORDA Link 1.0.4 (LinkClient.joinRequest): читает «метка\nадрес\nсрок» и отвечает в join.result.
    fn fake_mod_join(dir: PathBuf, answer: &'static str) -> thread::JoinHandle<String> {
        thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(3);
            loop {
                if let Ok(text) = fs::read_to_string(dir.join("join.request")) {
                    let id = text.lines().next().unwrap().to_string();
                    fs::remove_file(dir.join("join.request")).unwrap();
                    util::atomic_write(&dir.join("join.result"), format!("{id}\n{answer}\n").as_bytes()).unwrap();
                    return text;
                }
                assert!(Instant::now() < deadline);
                thread::sleep(Duration::from_millis(10));
            }
        })
    }

    #[test]
    fn link_join_into_the_running_game() {
        let directory = tempfile::tempdir().unwrap();
        let metadata = directory.path();
        // старый ответ прошлой игры не считается
        fs::write(metadata.join("join.result"), "stale\nok\n").unwrap();
        let game = fake_mod_join(metadata.to_path_buf(), "ok");
        assert!(join_request(metadata, "playvorda.ru:25647", Duration::from_secs(3), || true));
        let request = game.join().unwrap();
        let lines: Vec<&str> = request.lines().collect();
        assert_eq!(lines[1], "playvorda.ru:25647");
        assert!(lines[2].parse::<u64>().unwrap() > util::time_ms(), "срок запроса — в будущем");
        // игрок в мире — мод «busy», лаунчер перезапускает игру
        let game = fake_mod_join(metadata.to_path_buf(), "busy");
        assert!(!join_request(metadata, "playvorda.ru:25647", Duration::from_secs(3), || true));
        game.join().unwrap();
        // старый мод не отвечает — по сроку, запрос не остаётся
        let started = Instant::now();
        assert!(!join_request(metadata, "playvorda.ru:25647", Duration::from_millis(400), || true));
        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(!metadata.join("join.request").exists());
        // игра закрылась — не ждём
        let started = Instant::now();
        assert!(!join_request(metadata, "playvorda.ru:25647", Duration::from_secs(30), || false));
        assert!(started.elapsed() < Duration::from_secs(2));
        // чужой адрес в мод не уходит
        assert!(!join_request(metadata, "evil.example:25647", Duration::from_secs(3), || true));
        assert!(!metadata.join("join.request").exists());
    }

    #[test]
    fn replies_are_parsed_strictly() {
        assert_eq!(parse_reply("already"), Ok(LanReply::AlreadyOpen));
        assert_eq!(parse_reply("ok 51234\r"), Ok(LanReply::Opened(51234)));
        for bad in ["ok 0", "ok 70000", "ok", "error timeout", ""] {
            assert!(parse_reply(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn one_open_request_per_folder_and_the_slot_is_released() {
        let directory = tempfile::tempdir().unwrap();
        let first = OpenRequest::acquire(directory.path(), &Cancel::new()).unwrap();
        let cancel = Cancel::new();
        cancel.cancel();
        assert!(OpenRequest::acquire(directory.path(), &cancel).is_err());
        let path = directory.path().to_path_buf();
        let waiter = thread::spawn(move || OpenRequest::acquire(&path, &Cancel::new()).is_ok());
        thread::sleep(Duration::from_millis(100));
        drop(first);
        assert!(waiter.join().unwrap());
    }

    #[test]
    fn rejects_links_in_place_of_lan_files() {
        let directory = tempfile::tempdir().unwrap();
        fs::create_dir(directory.path().join("lan.result")).unwrap();
        assert!(check_lan_artifacts(directory.path()).is_err());
        fs::remove_dir(directory.path().join("lan.result")).unwrap();
        fs::write(directory.path().join("lan.result.tmp"), "x").unwrap();
        check_lan_artifacts(directory.path()).unwrap();
        assert!(!directory.path().join("lan.result.tmp").exists());
    }

    fn wait_gone(weak: &std::sync::Weak<Active>, limit: Duration) -> bool {
        let until = Instant::now() + limit;
        while Instant::now() < until {
            if weak.upgrade().is_none() {
                return true;
            }
            thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[test]
    fn shares_local_minecraft_over_the_old_relay_protocol() {
        let relay = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = relay.local_addr().unwrap();
        let local = TcpListener::bind("127.0.0.1:0").unwrap();
        let lan = local.local_addr().unwrap().port();
        let reply = ticket();
        let secret = reply["ticket"].as_str().unwrap().to_string();
        let game = thread::spawn(move || {
            let (mut stream, _) = local.accept().unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            let mut request = [0u8; 4];
            stream.read_exact(&mut request).unwrap();
            assert_eq!(&request, b"ping");
            stream.write_all(b"pong").unwrap();
        });
        let proxy = thread::spawn(move || {
            let (mut control, _) = relay.accept().unwrap();
            control.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            let mut lines = BufReader::new(control.try_clone().unwrap());
            let mut pending = Vec::new();
            assert_eq!(line(&mut lines, &mut pending).unwrap().unwrap(), json!({ "t": "host", "ticket": secret, "direct": 1 }));
            send(&mut control, json!({ "t": "ping" })).unwrap();
            assert_eq!(line(&mut lines, &mut pending).unwrap().unwrap(), json!({ "t": "pong" }));
            send(&mut control, json!({ "t": "ready", "port": 25690 })).unwrap();
            let id = "b".repeat(24);
            send(&mut control, json!({ "t": "open", "id": id })).unwrap();
            let (mut data, _) = relay.accept().unwrap();
            data.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            let mut data_lines = BufReader::new(data.try_clone().unwrap());
            assert_eq!(line(&mut data_lines, &mut pending).unwrap().unwrap(), json!({ "t": "data", "id": id }));
            data.write_all(b"ping").unwrap();
            let mut answer = [0u8; 4];
            data.read_exact(&mut answer).unwrap();
            assert_eq!(&answer, b"pong");
            send(&mut control, json!({ "t": "full", "friends": 2 })).unwrap();
            let mut byte = [0];
            assert_eq!(control.read(&mut byte).unwrap(), 0);
        });
        let (events, event) = std::sync::mpsc::channel();
        let session =
            RelaySession::connect_to(RelayTicket::parse(&reply).unwrap(), address, lan, &Cancel::new(), move |value| {
                let _ = events.send(value);
            })
            .unwrap();
        assert!(session.is_open());
        assert_eq!(session.address(), "playvorda.ru:25690");
        assert_eq!(event.recv_timeout(Duration::from_secs(4)).unwrap(), 2);
        let weak = Arc::downgrade(&session.active);
        drop(session);
        game.join().unwrap();
        proxy.join().unwrap();
        // Поток управления и потоки игроков завершились: никто больше не держит состояние.
        assert!(wait_gone(&weak, Duration::from_secs(5)));
    }

    #[test]
    fn crossplay_versions_are_releases_viaproxy_can_reach() {
        for ok in ["26.3", "26.1", "1.21.4", "1.20.1", "1.8.9", "1.8", "26.3.1"] {
            assert!(crossplay_version(ok), "{ok}");
        }
        for no in ["1.7.10", "26.4", "27.1", "25w14a", "1.21-pre1", "", "1", "a.b", "1.21.4.1"] {
            assert!(!crossplay_version(no), "{no}");
        }
    }

    #[test]
    fn crossplay_world_asks_relay_for_bedrock_and_keeps_only_our_gateway() {
        for (offered, expected) in [
            (json!({ "host": PUBLIC_HOST, "port": 19132 }), Some("playvorda.ru:19132")),
            (json!({ "host": "evil.example", "port": 19132 }), None),
            (json!({ "host": PUBLIC_HOST, "port": 25565 }), None),
        ] {
            let relay = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = relay.local_addr().unwrap();
            // Один билет на круг: ticket() ставит текущее время, два вызова расходились на миллисекунды (тест мигал).
            let issued = ticket();
            let secret = issued["ticket"].as_str().unwrap().to_string();
            let proxy = thread::spawn(move || {
                let (mut control, _) = relay.accept().unwrap();
                control.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                let mut lines = BufReader::new(control.try_clone().unwrap());
                let mut pending = Vec::new();
                assert_eq!(
                    line(&mut lines, &mut pending).unwrap().unwrap(),
                    json!({ "t": "host", "ticket": secret, "bedrock": true, "mc": BEDROCK_JAVA, "direct": 1 })
                );
                send(&mut control, json!({ "t": "ready", "port": 25692, "bedrock": offered })).unwrap();
                let mut byte = [0];
                let _ = control.read(&mut byte);
            });
            let session = RelaySession::connect_with(
                RelayTicket::parse(&issued).unwrap(),
                address,
                25565,
                Some(BEDROCK_JAVA),
                &Cancel::new(),
                |_| {},
            )
            .unwrap();
            assert_eq!(session.bedrock_address(), expected);
            drop(session);
            proxy.join().unwrap();
        }
    }

    #[test]
    fn closing_the_session_frees_threads_even_if_the_relay_keeps_the_socket() {
        let relay = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = relay.local_addr().unwrap();
        let (release, hold) = std::sync::mpsc::channel::<()>();
        let proxy = thread::spawn(move || {
            let (mut control, _) = relay.accept().unwrap();
            let mut lines = BufReader::new(control.try_clone().unwrap());
            let mut pending = Vec::new();
            control.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            line(&mut lines, &mut pending).unwrap().unwrap();
            send(&mut control, json!({ "t": "ready", "port": 25691 })).unwrap();
            // Ретранслятор не закрывает сокет сам, пока тест не разрешит.
            let _ = hold.recv_timeout(Duration::from_secs(40));
        });
        let session =
            RelaySession::connect_to(RelayTicket::parse(&ticket()).unwrap(), address, 25565, &Cancel::new(), |_| {})
                .unwrap();
        let weak = Arc::downgrade(&session.active);
        drop(session);
        let freed = wait_gone(&weak, Duration::from_secs(5));
        let _ = release.send(());
        proxy.join().unwrap();
        assert!(freed, "поток управления не завершился после закрытия сессии");
    }

    #[test]
    fn relay_that_never_says_ready_is_abandoned_on_cancel() {
        let relay = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = relay.local_addr().unwrap();
        let proxy = thread::spawn(move || {
            let (control, _) = relay.accept().unwrap();
            thread::sleep(Duration::from_millis(800));
            drop(control);
        });
        let cancel = Cancel::new();
        let flag = cancel.clone();
        let stopper = thread::spawn(move || {
            thread::sleep(Duration::from_millis(200));
            flag.cancel();
        });
        let started = Instant::now();
        let result = RelaySession::connect_to(RelayTicket::parse(&ticket()).unwrap(), address, 25565, &cancel, |_| {});
        assert_eq!(result.err().as_deref(), Some("Открытие мира отменено."));
        assert!(started.elapsed() < Duration::from_secs(2));
        stopper.join().unwrap();
        proxy.join().unwrap();
    }
}
