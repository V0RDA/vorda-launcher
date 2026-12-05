//! Гостевая сторона приглашения: адрес VORDA Link, проба статуса мира друга,
//! аргументы запуска и запись мира в «Сетевую игру» (servers.dat).

use crate::util::{self, Cancel, Res};
use std::{
    fs,
    io::{self, Read, Write},
    net::{SocketAddr, TcpStream, ToSocketAddrs},
    path::Path,
    thread,
    time::{Duration, Instant},
};

const HOST: &str = "playvorda.ru";
const LINK_PORTS: std::ops::RangeInclusive<u16> = 25601..=25799;
const STATUS_PROTOCOL: u32 = 767;
const STATUS_LIMIT: usize = 200_000;
const SERVER_LIST_LIMIT: u64 = 8 * 1024 * 1024;
const MAX_SERVERS: usize = 50_000;
const NBT_DEPTH: u8 = 64;
const TITLE: &str = "Мир друга · VORDA Link";
const CANCELLED: &str = "Подключение к миру друга отменено.";
const NO_RESPONSE: &str =
    "Мир друга пока не отвечает через VORDA Link. Проверь, что друг остаётся в мире, и повтори подключение.";
const UNSUPPORTED: &str = "В сборке указана неподдерживаемая версия Minecraft.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JoinTarget {
    port: u16,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct LaunchArgs {
    pub jvm_arguments: Vec<String>,
    pub game_arguments: Vec<String>,
}

impl JoinTarget {
    pub fn parse(address: &str) -> Res<Self> {
        let (host, port) = address.rsplit_once(':').ok_or("Приглашение VORDA Link пришло без порта.")?;
        if !host.eq_ignore_ascii_case(HOST) || port.len() != 5 || !port.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err("Неверный адрес приглашения VORDA Link.".into());
        }
        let port: u16 = port.parse().map_err(|_| "Некорректный порт VORDA Link.")?;
        if !LINK_PORTS.contains(&port) {
            return Err("Порт не относится к приглашениям VORDA Link.".into());
        }
        Ok(Self { port })
    }

    pub(crate) fn from_port(port: u64) -> Res<Self> {
        Self::parse(&format!("{HOST}:{port}"))
    }

    pub fn port(self) -> u16 {
        self.port
    }

    pub fn address(self) -> String {
        format!("{HOST}:{}", self.port)
    }

    /// Ждёт, пока мир друга ответит на пакет статуса Minecraft (до ~25 с). Активное ожидание
    /// подключения: попытка раз в ~2,3 с, отмена проверяется каждые 50 мс.
    pub fn wait_until_ready(self, cancel: &Cancel) -> Res<()> {
        if cancel.is_canceled() {
            return Err(CANCELLED.into());
        }
        let mut addresses = resolve(HOST, self.port, cancel, DNS_LIMIT).map_err(|error| {
            if error.kind() == io::ErrorKind::Interrupted {
                CANCELLED
            } else {
                "Не удалось найти адрес VORDA Link. Проверь интернет."
            }
        })?;
        // Ретранслятор слушает IPv4; недоступный IPv6 не должен съедать окно пробы.
        addresses.sort_by_key(|address| !address.is_ipv4());
        addresses.truncate(4);
        wait_for_status(
            10,
            Duration::from_millis(650),
            || {
                let deadline = Instant::now() + Duration::from_millis(1600);
                addresses.iter().any(|address| probe(*address, self.port, deadline).is_ok())
            },
            cancel,
        )
    }

    /// 30.11 (владелец: «нажал войти — ничего не вошло… так во всех версиях должно быть»): вход в мир друга — всегда
    /// быстрым входом самой игры, на любой версии. Раньше на 1.20.1 с VORDA Nexus вход отдавался моду
    /// (`-Dvorda.linkJoin`), и игра оставалась в меню. `_nexus_deferred` больше ничего не меняет.
    pub fn launch_arguments(self, minecraft: &str, _nexus_deferred: bool) -> Res<LaunchArgs> {
        self.launch_arguments_via(minecraft, None)
    }

    /// 05.12: вышло напрямую — игра идёт через прокси лаунчера на 127.0.0.1 (link/direct.rs), иначе адрес на ретрансляторе.
    pub fn launch_arguments_via(self, minecraft: &str, local: Option<SocketAddr>) -> Res<LaunchArgs> {
        let version = super::minecraft_version(minecraft).ok_or(UNSUPPORTED)?;
        let local = local.filter(|a| a.ip().is_loopback() && a.is_ipv4());
        let address = local.map_or_else(|| self.address(), |a| a.to_string());
        let (host, port) = local.map_or_else(|| (HOST.to_string(), self.port), |a| (a.ip().to_string(), a.port()));
        let mut args = LaunchArgs::default();
        // 01.12: и мод VORDA Link знает адрес — если игра всё же осталась в главном меню, он зайдёт сам (LinkClient.autoJoin)
        args.jvm_arguments.push(format!("-Dvorda.join={address}"));
        args.game_arguments = match version.as_slice() {
            // --quickPlayMultiplayer есть с 1.20; новая схема 26.x — тоже.
            [1, minor, ..] if *minor >= 20 => vec!["--quickPlayMultiplayer".into(), address],
            [major, ..] if *major >= 26 => vec!["--quickPlayMultiplayer".into(), address],
            [1, ..] => vec!["--server".into(), host, "--port".into(), port.to_string()],
            _ => return Err(UNSUPPORTED.into()),
        };
        Ok(args)
    }

    /// Мир друга остаётся в «Сетевой игре», даже если первое подключение не удалось.
    /// Чужие серверы, их иконки и неизвестные поля сохраняются байт в байт.
    pub fn save_to_servers(self, game_directory: &Path) -> Res<()> {
        let directory = fs::symlink_metadata(game_directory).map_err(|_| "Папка сборки недоступна.")?;
        if !directory.is_dir() || util::is_link(&directory) {
            return Err("Папка сборки ссылается на другое место.".into());
        }
        let path = game_directory.join("servers.dat");
        let original = read_server_list(&path)?;
        if original.as_ref().is_some_and(Vec::is_empty) {
            return Err("Файл списка серверов сборки пуст. Он сохранён.".into());
        }
        let updated = splice_server(original.as_deref().unwrap_or(&[]), &self.address())
            .map_err(|_| "Не удалось прочитать формат списка серверов. Файл сборки сохранён.")?;
        if original.as_deref() == Some(updated.as_slice()) {
            return Ok(());
        }
        // Игра могла переписать список, пока мы его готовили: тогда не затираем её версию.
        if read_server_list(&path)? != original {
            return Err("Список серверов изменился во время подготовки. Прежний файл сохранён.".into());
        }
        util::atomic_write(&path, &updated).map_err(|_| "Не удалось сохранить адрес мира в списке серверов.".into())
    }
}

/// Управляющий порт ретранслятора VORDA Link.
const CONTROL_PORT: u16 = 25600;
const TICKET_MAX: usize = 1024;

/// Гостевой тикет сайта (POST link/join) → ретранслятор: `{"t":"guest","ticket":"…"}\n` по IPv4
/// (Minecraft на Java тоже идёт по IPv4 — адреса должны совпасть). Ответ `{"t":"ok","port":N}` — порт мира друга.
pub fn present_guest_ticket(ticket: &str, host: &str, port: u64, cancel: &Cancel) -> Res<JoinTarget> {
    if !host.eq_ignore_ascii_case(HOST) || port != u64::from(CONTROL_PORT) {
        return Err("Сайт прислал неизвестный адрес VORDA Link.".into());
    }
    let mut addresses = resolve(HOST, CONTROL_PORT, cancel, DNS_LIMIT).map_err(|error| {
        if error.kind() == io::ErrorKind::Interrupted {
            CANCELLED
        } else {
            "Не удалось найти адрес VORDA Link. Проверь интернет."
        }
    })?;
    addresses.retain(SocketAddr::is_ipv4);
    let address = *addresses.first().ok_or("У VORDA Link нет адреса IPv4. Проверь интернет.")?;
    guest_exchange(address, ticket, Duration::from_secs(8))
}

/// 05.12: то же, что `present_guest_ticket`, и попытка напрямую (link/direct.rs): лаунчер предлагает ретранслятору
/// свой отпечаток; если хост тоже умеет, попытка идёт в фоне (`Pending::wait` — до ~3 с), иначе — через ретранслятор.
pub fn present_guest_ticket_direct(
    ticket: &str,
    host: &str,
    port: u64,
    cancel: &Cancel,
) -> Res<(JoinTarget, Option<super::direct::Pending>)> {
    if !host.eq_ignore_ascii_case(HOST) || port != u64::from(CONTROL_PORT) {
        return Err("Сайт прислал неизвестный адрес VORDA Link.".into());
    }
    let mut addresses = resolve(HOST, CONTROL_PORT, cancel, DNS_LIMIT).map_err(|error| {
        if error.kind() == io::ErrorKind::Interrupted {
            CANCELLED
        } else {
            "Не удалось найти адрес VORDA Link. Проверь интернет."
        }
    })?;
    addresses.retain(SocketAddr::is_ipv4);
    let address = *addresses.first().ok_or("У VORDA Link нет адреса IPv4. Проверь интернет.")?;
    // Мир на ретрансляторе — тот же узел, порт мира (как у Minecraft: playvorda.ru:N по IPv4).
    guest_exchange_direct(address, ticket, Duration::from_secs(8), |target| SocketAddr::new(address.ip(), target.port()))
}

/// Обмен с прямым путём; `world` — адрес мира на ретрансляторе (запасной путь прокси гостя).
pub(crate) fn guest_exchange_direct(
    address: SocketAddr,
    ticket: &str,
    limit: Duration,
    world: impl FnOnce(JoinTarget) -> SocketAddr,
) -> Res<(JoinTarget, Option<super::direct::Pending>)> {
    let prep = super::direct::GuestPrep::new(address);
    let (target, reply, stream) = exchange(address, ticket, limit, prep.as_ref().map(super::direct::GuestPrep::request))?;
    let relay_world = world(target);
    let pending = match prep {
        Some(prep) if reply.get("direct").is_some() => super::direct::start_guest(prep, &reply, stream, relay_world),
        _ => None,
    };
    if pending.is_none() {
        super::direct::note_relay(address);
    }
    Ok((target, pending))
}

fn guest_exchange(address: SocketAddr, ticket: &str, limit: Duration) -> Res<JoinTarget> {
    exchange(address, ticket, limit, None).map(|(target, _, _)| target)
}

/// {"t":"guest","ticket",["direct"]} → порт мира, весь ответ и соединение (ретранслятор с прямым путём держит его до «punch»).
fn exchange(
    address: SocketAddr,
    ticket: &str,
    limit: Duration,
    direct: Option<serde_json::Value>,
) -> Res<(JoinTarget, serde_json::Value, TcpStream)> {
    if ticket.is_empty() || ticket.len() > TICKET_MAX || !ticket.bytes().all(|b| b.is_ascii_graphic()) {
        return Err("Сайт VORDA прислал неверный пропуск в мир друга.".into());
    }
    const OFFLINE: &str = "VORDA Link не отвечает. Проверь интернет и нажми «Присоединиться» ещё раз.";
    let mut stream = TcpStream::connect_timeout(&address, limit).map_err(|_| OFFLINE)?;
    let _ = stream.set_write_timeout(Some(limit));
    let _ = stream.set_read_timeout(Some(limit));
    let mut request = serde_json::json!({"t": "guest", "ticket": ticket});
    if let Some(direct) = direct {
        request["direct"] = direct;
    }
    let mut line = request.to_string();
    line.push('\n');
    stream.write_all(line.as_bytes()).map_err(|_| OFFLINE)?;
    let mut reply = Vec::new();
    let mut byte = [0u8; 1];
    while reply.len() < 4096 {
        match stream.read(&mut byte) {
            Ok(0) => break,
            Ok(_) if byte[0] == b'\n' => break,
            Ok(_) => reply.push(byte[0]),
            Err(_) => return Err(OFFLINE.into()),
        }
    }
    let reply: serde_json::Value = serde_json::from_slice(&reply).map_err(|_| OFFLINE)?;
    match reply["t"].as_str() {
        Some("ok") => Ok((JoinTarget::from_port(reply["port"].as_u64().unwrap_or(0))?, reply, stream)),
        Some("error") if reply["code"] == "ticket_used_elsewhere" => Err(USED_ELSEWHERE.into()),
        Some("error") => Err(reply["error"].as_str().map(|t| util::clean_text(t, 300)).filter(|t| !t.is_empty()).unwrap_or_else(|| "VORDA Link не пустил в мир друга.".into())),
        _ => Err(OFFLINE.into()),
    }
}

/// Ретранслятор: тикет уже предъявлен с другого IP (A-15, `code: ticket_used_elsewhere`) — нужен новый тикет.
const USED_ELSEWHERE: &str = "Пропуск в мир друга уже использован с другого адреса. Нажми «Присоединиться» ещё раз.";

pub fn ticket_used_elsewhere(error: &str) -> bool {
    error == USED_ELSEWHERE
}

/// Сколько ждать DNS: системный резолвер без сети может висеть десятки секунд.
pub(crate) const DNS_LIMIT: Duration = Duration::from_secs(10);

/// Разрешение имени с таймаутом и отменой. Резолвер работает в отдельном потоке: если он
/// завис, поток закончится сам, когда ОС вернёт ответ, а мы не ждём его дольше `limit`.
/// Ошибка `Interrupted` — отмена, `TimedOut` — таймаут.
pub(crate) fn resolve(host: &'static str, port: u16, cancel: &Cancel, limit: Duration) -> io::Result<Vec<SocketAddr>> {
    let (send, receive) = std::sync::mpsc::channel();
    thread::Builder::new().name("vorda-link-dns".into()).spawn(move || {
        let _ = send.send((host, port).to_socket_addrs().map(Iterator::collect::<Vec<_>>));
    })?;
    let until = Instant::now() + limit;
    loop {
        if cancel.is_canceled() {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let left =
            until.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()).ok_or(io::ErrorKind::TimedOut)?;
        match receive.recv_timeout(left.min(Duration::from_millis(100))) {
            Ok(Ok(addresses)) if !addresses.is_empty() => return Ok(addresses),
            Ok(Ok(_)) => return Err(io::ErrorKind::NotFound.into()),
            Ok(Err(error)) => return Err(error),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Err(io::ErrorKind::BrokenPipe.into()),
        }
    }
}

fn read_server_list(path: &Path) -> Res<Option<Vec<u8>>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() && !util::is_link(&metadata) && metadata.len() <= SERVER_LIST_LIMIT => {
            util::read_limited(path, SERVER_LIST_LIMIT)
                .map_err(|_| "Не удалось прочитать список серверов сборки.".into())
        }
        Ok(metadata) if metadata.is_file() && !util::is_link(&metadata) => {
            Err("Файл списка серверов сборки слишком большой.".into())
        }
        Ok(_) => Err("Файл списка серверов сборки недоступен.".into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err("Не удалось проверить список серверов сборки.".into()),
    }
}

fn wait_for_status(attempts: usize, pause: Duration, mut online: impl FnMut() -> bool, cancel: &Cancel) -> Res<()> {
    for attempt in 0..attempts {
        if cancel.is_canceled() {
            return Err(CANCELLED.into());
        }
        let ready = online();
        if cancel.is_canceled() {
            return Err(CANCELLED.into());
        }
        if ready {
            return Ok(());
        }
        if attempt + 1 < attempts {
            let until = Instant::now() + pause;
            while let Some(remaining) = until.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) {
                if cancel.is_canceled() {
                    return Err(CANCELLED.into());
                }
                thread::sleep(remaining.min(Duration::from_millis(50)));
            }
        }
    }
    Err(NO_RESPONSE.into())
}

pub(crate) fn write_varint(mut value: u32, target: &mut Vec<u8>) {
    while value >= 0x80 {
        target.push((value as u8 & 0x7f) | 0x80);
        value >>= 7;
    }
    target.push(value as u8);
}

/// VarInt Minecraft: до 5 байт, в пятом — только 4 младших бита и без продолжения.
fn read_varint(mut read: impl FnMut() -> io::Result<u8>) -> io::Result<u32> {
    let mut value = 0u32;
    for shift in (0..35).step_by(7) {
        let byte = read()?;
        if shift == 28 && byte > 0x0f {
            break;
        }
        value |= u32::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err(invalid())
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn request(port: u16) -> Vec<u8> {
    let mut handshake = vec![0];
    write_varint(STATUS_PROTOCOL, &mut handshake);
    write_varint(HOST.len() as u32, &mut handshake);
    handshake.extend_from_slice(HOST.as_bytes());
    handshake.extend_from_slice(&port.to_be_bytes());
    handshake.push(1); // следующее состояние: Status
    let mut bytes = Vec::new();
    write_varint(handshake.len() as u32, &mut bytes);
    bytes.extend_from_slice(&handshake);
    bytes.extend_from_slice(&[1, 0]); // пустой Status Request, ID 0
    bytes
}

fn remaining(deadline: Instant) -> io::Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|duration| !duration.is_zero())
        .ok_or_else(|| io::ErrorKind::TimedOut.into())
}

fn probe(address: SocketAddr, port: u16, deadline: Instant) -> io::Result<()> {
    let mut stream = TcpStream::connect_timeout(&address, remaining(deadline)?)?;
    stream.set_write_timeout(Some(remaining(deadline)?))?;
    stream.write_all(&request(port))?;
    // Принятое ретранслятором соединение ещё не значит, что игра хозяина открыла мир.
    let mut read = |buffer: &mut [u8]| -> io::Result<()> {
        let mut offset = 0;
        while offset < buffer.len() {
            stream.set_read_timeout(Some(remaining(deadline)?))?;
            let count = stream.read(&mut buffer[offset..])?;
            if count == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            offset += count;
        }
        Ok(())
    };
    let length = read_varint(|| {
        let mut byte = [0];
        read(&mut byte)?;
        Ok(byte[0])
    })? as usize;
    if !(2..=STATUS_LIMIT).contains(&length) {
        return Err(invalid());
    }
    let mut frame = vec![0; length];
    read(&mut frame)?;
    let mut frame = frame.as_slice();
    let mut integer = || {
        read_varint(|| {
            let (byte, rest) = frame.split_first().ok_or_else(invalid)?;
            frame = rest;
            Ok(*byte)
        })
    };
    if integer()? != 0 || integer()? as usize != frame.len() {
        return Err(invalid());
    }
    let json = serde_json::from_slice::<serde_json::Value>(frame).map_err(|_| invalid())?;
    if json.pointer("/version/protocol").and_then(serde_json::Value::as_i64).is_none()
        || json.get("description").is_none()
    {
        return Err(invalid());
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Nbt<'a> {
    data: &'a [u8],
    offset: usize,
}

impl<'a> Nbt<'a> {
    fn left(&self) -> usize {
        self.data.len() - self.offset
    }

    fn take(&mut self, count: usize) -> io::Result<&'a [u8]> {
        let end = self.offset.checked_add(count).ok_or_else(invalid)?;
        let bytes = self.data.get(self.offset..end).ok_or_else(invalid)?;
        self.offset = end;
        Ok(bytes)
    }

    fn tag(&mut self) -> io::Result<u8> {
        Ok(self.take(1)?[0])
    }

    fn count(&mut self) -> io::Result<usize> {
        usize::try_from(i32::from_be_bytes(self.take(4)?.try_into().map_err(|_| invalid())?)).map_err(|_| invalid())
    }

    fn string(&mut self) -> io::Result<&'a [u8]> {
        let length = u16::from_be_bytes(self.take(2)?.try_into().map_err(|_| invalid())?);
        self.take(usize::from(length))
    }

    fn skip(&mut self, tag: u8, depth: u8) -> io::Result<()> {
        if depth > NBT_DEPTH {
            return Err(invalid());
        }
        let size = match tag {
            1 => 1,
            2 => 2,
            3 | 5 => 4,
            4 | 6 => 8,
            7 => self.count()?,
            11 => self.count()?.checked_mul(4).ok_or_else(invalid)?,
            12 => self.count()?.checked_mul(8).ok_or_else(invalid)?,
            8 => {
                self.string()?;
                return Ok(());
            }
            9 => {
                let kind = self.tag()?;
                let count = self.count()?;
                // Каждый элемент занимает хотя бы байт: длиннее остатка файла список быть не может.
                if count > self.left() || kind > 12 || (kind == 0 && count != 0) {
                    return Err(invalid());
                }
                for _ in 0..count {
                    self.skip(kind, depth + 1)?;
                }
                return Ok(());
            }
            10 => {
                loop {
                    let child = self.tag()?;
                    if child == 0 {
                        break;
                    }
                    self.string()?;
                    self.skip(child, depth + 1)?;
                }
                return Ok(());
            }
            _ => return Err(invalid()),
        };
        self.take(size)?;
        Ok(())
    }
}

fn nbt_string(target: &mut Vec<u8>, text: &str) {
    target.extend_from_slice(&(text.len() as u16).to_be_bytes());
    target.extend_from_slice(text.as_bytes());
}

/// Одна запись списка серверов (содержимое compound без внешнего тега): её адрес и
/// байты без флага `hidden`. Minecraft 1.20+ сам кладёт адрес quickPlay в список
/// скрытым (`hidden:1`) — такая запись не видна в «Сетевой игре», поэтому флаг снимаем.
fn server_entry(cursor: &mut Nbt<'_>, depth: u8) -> io::Result<(Option<Vec<u8>>, Vec<u8>)> {
    let data = cursor.data;
    let mut ip = None;
    let mut visible = Vec::new();
    loop {
        let start = cursor.offset;
        let tag = cursor.tag()?;
        if tag == 0 {
            visible.push(0);
            return Ok((ip, visible));
        }
        let key = cursor.string()?;
        let value_start = cursor.offset;
        cursor.skip(tag, depth + 1)?;
        if tag == 8 && key == b"ip" && ip.is_none() {
            let mut value = Nbt { data, offset: value_start };
            ip = Some(value.string()?.to_vec());
        }
        if key != b"hidden" {
            visible.extend_from_slice(&data[start..cursor.offset]);
        }
    }
}

/// Ставит мир друга первым в списке серверов. Существующая запись с тем же адресом
/// переносится наверх целиком (имя, иконка, флаги), остальные записи не меняются.
fn splice_server(old: &[u8], address: &str) -> io::Result<Vec<u8>> {
    const EMPTY: &[u8] = &[10, 0, 0, 9, 0, 7, b's', b'e', b'r', b'v', b'e', b'r', b's', 10, 0, 0, 0, 0, 0];
    let data = if old.is_empty() { EMPTY } else { old };
    let mut cursor = Nbt { data, offset: 0 };
    if cursor.tag()? != 10 {
        return Err(invalid());
    }
    cursor.string()?;
    let mut found = None;
    loop {
        let tag = cursor.tag()?;
        if tag == 0 {
            break;
        }
        if cursor.string()? != b"servers" {
            cursor.skip(tag, 1)?;
            continue;
        }
        if tag != 9 || found.is_some() {
            return Err(invalid());
        }
        let count_offset = cursor.offset;
        let kind = cursor.tag()?;
        let count = cursor.count()?;
        if (kind != 10 && !(kind == 0 && count == 0)) || count > MAX_SERVERS || count > cursor.left() {
            return Err(invalid());
        }
        let mut current = None;
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            let start = cursor.offset;
            let (ip, visible) = server_entry(&mut cursor, 2)?;
            if current.is_none() && ip.is_some_and(|ip| ip.eq_ignore_ascii_case(address.as_bytes())) {
                current = Some(visible);
            } else {
                entries.push(&data[start..cursor.offset]);
            }
        }
        found = Some((count_offset, cursor.offset, current, entries));
    }
    if cursor.offset != data.len() {
        return Err(invalid());
    }
    let (start, end, current, entries) = found.unwrap_or_else(|| {
        let root_end = cursor.offset - 1;
        (root_end, root_end, None, Vec::new())
    });
    let first = current.unwrap_or_else(|| {
        let mut entry = Vec::new();
        for (key, value) in [("name", TITLE), ("ip", address)] {
            entry.push(8);
            nbt_string(&mut entry, key);
            nbt_string(&mut entry, value);
        }
        entry.push(1);
        nbt_string(&mut entry, "acceptTextures");
        entry.push(1);
        entry.push(0);
        entry
    });
    let mut result = Vec::with_capacity(data.len() + first.len() + 16);
    result.extend_from_slice(&data[..start]);
    if start == end {
        result.push(9);
        nbt_string(&mut result, "servers");
    }
    result.push(10);
    result.extend_from_slice(&((entries.len() + 1) as i32).to_be_bytes());
    result.extend(first);
    for entry in entries {
        result.extend_from_slice(entry);
    }
    result.extend_from_slice(&data[end..]);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, net::TcpListener};

    #[test]
    fn accepts_only_the_public_vorda_link_address() {
        assert_eq!(JoinTarget::parse("PLAYVORDA.RU:25601").unwrap().address(), "playvorda.ru:25601");
        assert!(JoinTarget::parse("playvorda.ru:25799").is_ok());
        for address in [
            "playvorda.ru:25600",
            "playvorda.ru:25800",
            "127.0.0.1:25610",
            "playvorda.ru.:25610",
            "playvorda.ru:25610/overworld",
            "https://playvorda.ru:25610",
            "playvorda.ru:+2561",
            "playvorda.ru.evil:25610",
            "",
            "playvorda.ru",
        ] {
            assert!(JoinTarget::parse(address).is_err(), "{address}");
        }
    }

    #[test]
    fn chooses_one_launch_path_for_each_game_version() {
        let target = JoinTarget::parse("playvorda.ru:25750").unwrap();
        // 30.11: и с VORDA Nexus на 1.20.1 — быстрый вход самой игры (раньше вход отдавался моду, и игра стояла в меню)
        for (version, nexus) in [
            ("1.20.1", true),
            ("1.20.1", false),
            ("1.21.1", true),
            ("1.20", false),
            ("26.1", false),
            ("26.1.2", false),
            ("26.2", true),
            ("1.21.11-pre2", false),
        ] {
            let args = target.launch_arguments(version, nexus).unwrap();
            assert_eq!(args.jvm_arguments, ["-Dvorda.join=playvorda.ru:25750"], "{version}");
            assert_eq!(args.game_arguments, ["--quickPlayMultiplayer", "playvorda.ru:25750"], "{version}");
        }
        assert_eq!(
            target.launch_arguments("1.19.4", false).unwrap().game_arguments,
            ["--server", "playvorda.ru", "--port", "25750"]
        );
        assert_eq!(target.launch_arguments("1.12.2", true).unwrap().game_arguments[0], "--server");
        for bad in ["not-a-version", "2.0", "25w14a", ""] {
            assert!(target.launch_arguments(bad, false).is_err(), "{bad}");
        }
    }

    fn status_frame(json: &[u8]) -> Vec<u8> {
        let mut body = vec![0];
        write_varint(json.len() as u32, &mut body);
        body.extend_from_slice(json);
        let mut frame = Vec::new();
        write_varint(body.len() as u32, &mut frame);
        frame.extend_from_slice(&body);
        frame
    }

    fn local_probe(body: Option<Vec<u8>>) -> io::Result<()> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut client, _) = listener.accept().unwrap();
            let expected = request(25601);
            let mut received = vec![0; expected.len()];
            client.read_exact(&mut received).unwrap();
            assert_eq!(received, expected);
            if let Some(body) = body {
                let _ = client.write_all(&body);
            }
        });
        let result = probe(address, 25601, Instant::now() + Duration::from_secs(2));
        server.join().unwrap();
        result
    }

    #[test]
    fn requires_minecraft_status_instead_of_a_tcp_accept() {
        assert!(local_probe(None).is_err());
        assert!(local_probe(Some(vec![0xff; 5])).is_err());
        assert!(local_probe(Some(status_frame(b"not json"))).is_err());
        assert!(local_probe(Some(status_frame(br#"{"description":"x"}"#))).is_err());
        let status = br#"{"version":{"protocol":763},"description":{"text":"Local World"}}"#;
        assert!(local_probe(Some(status_frame(status))).is_ok());
    }

    #[test]
    fn probe_gives_up_on_a_silent_relay_by_the_deadline() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (done, wait) = std::sync::mpsc::channel::<()>();
        let server = thread::spawn(move || {
            let (_client, _) = listener.accept().unwrap();
            let _ = wait.recv_timeout(Duration::from_secs(5));
        });
        let started = Instant::now();
        assert!(probe(address, 25601, Instant::now() + Duration::from_millis(300)).is_err());
        assert!(started.elapsed() < Duration::from_secs(2));
        done.send(()).unwrap();
        server.join().unwrap();
    }

    #[test]
    fn name_lookup_has_a_deadline_and_honours_cancel() {
        let addresses = resolve("localhost", 25601, &Cancel::new(), Duration::from_secs(5)).unwrap();
        assert!(addresses.iter().all(|address| address.ip().is_loopback() && address.port() == 25601));
        let cancel = Cancel::new();
        cancel.cancel();
        assert_eq!(
            resolve("localhost", 1, &cancel, Duration::from_secs(5)).unwrap_err().kind(),
            io::ErrorKind::Interrupted
        );
        assert_eq!(
            resolve("localhost", 1, &Cancel::new(), Duration::ZERO).unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
    }

    #[test]
    fn varint_round_trip_and_limits() {
        for value in [0u32, 1, 127, 128, 255, 25_565, 2_097_151, 767, u32::MAX >> 1, u32::MAX] {
            let mut bytes = Vec::new();
            write_varint(value, &mut bytes);
            assert!(bytes.len() <= 5);
            let mut iter = bytes.iter().copied();
            assert_eq!(read_varint(|| iter.next().ok_or_else(invalid)).unwrap(), value);
        }
        let too_long = [0x80u8, 0x80, 0x80, 0x80, 0x10];
        let mut iter = too_long.iter().copied();
        assert!(read_varint(|| iter.next().ok_or_else(invalid)).is_err());
        let endless = [0xffu8; 6];
        let mut iter = endless.iter().copied();
        assert!(read_varint(|| iter.next().ok_or_else(invalid)).is_err());
    }

    #[test]
    fn retries_cold_world_and_stops_cleanly_on_cancellation() {
        let probes = Cell::new(0);
        let attempt = || {
            probes.set(probes.get() + 1);
            probes.get() == 3
        };
        assert!(wait_for_status(4, Duration::ZERO, attempt, &Cancel::new()).is_ok());
        assert_eq!(probes.get(), 3);
        probes.set(0);
        let cancel = Cancel::new();
        let result = wait_for_status(
            4,
            Duration::ZERO,
            || {
                probes.set(probes.get() + 1);
                if probes.get() == 2 {
                    cancel.cancel();
                }
                false
            },
            &cancel,
        );
        assert_eq!(result, Err(CANCELLED.into()));
        assert_eq!(probes.get(), 2);
        assert_eq!(wait_for_status(1, Duration::ZERO, || false, &Cancel::new()), Err(NO_RESPONSE.into()));
        let cancel = Cancel::new();
        cancel.cancel();
        let target = JoinTarget::parse("playvorda.ru:25601").unwrap();
        assert_eq!(target.wait_until_ready(&cancel), Err(CANCELLED.into()));
    }

    /// servers.dat как его пишет Minecraft: имя, адрес, иконка, флаги.
    fn server(name: &str, ip: &str, icon: Option<&str>, hidden: Option<u8>) -> Vec<u8> {
        let mut entry = Vec::new();
        for (key, value) in [("name", name), ("ip", ip)].into_iter().chain(icon.map(|icon| ("icon", icon))) {
            entry.push(8);
            nbt_string(&mut entry, key);
            nbt_string(&mut entry, value);
        }
        if let Some(hidden) = hidden {
            entry.push(1);
            nbt_string(&mut entry, "hidden");
            entry.push(hidden);
        }
        entry.push(0);
        entry
    }

    fn list(entries: &[Vec<u8>]) -> Vec<u8> {
        let mut data = vec![10, 0, 0, 9];
        nbt_string(&mut data, "servers");
        data.push(10);
        data.extend_from_slice(&(entries.len() as i32).to_be_bytes());
        for entry in entries {
            data.extend_from_slice(entry);
        }
        data.push(0);
        data
    }

    fn contains(data: &[u8], needle: &[u8]) -> bool {
        data.windows(needle.len()).any(|window| window == needle)
    }

    #[test]
    fn adding_world_preserves_other_entries_and_never_duplicates_it() {
        let original = splice_server(&[], "other.example:25565").unwrap();
        let updated = splice_server(&original, "playvorda.ru:25601").unwrap();
        assert!(contains(&updated, b"other.example:25565"));
        assert_eq!(splice_server(&updated, "playvorda.ru:25601").unwrap(), updated);
        let invalid = &updated[..updated.len() - 3];
        assert!(splice_server(invalid, "playvorda.ru:25602").is_err());
    }

    #[test]
    fn keeps_icons_and_order_of_foreign_servers_and_unhides_quick_play_entry() {
        let icon = "iVBORw0KGgo".repeat(200);
        let mine = server("Мой сервер", "mc.example.org", Some(&icon), None);
        let other = server("Ещё", "play.example.net:25570", None, Some(0));
        let hidden = server("Minecraft Server", "playvorda.ru:25601", None, Some(1));
        let data = list(&[mine.clone(), hidden, other.clone()]);
        let updated = splice_server(&data, "PLAYVORDA.RU:25601").unwrap();
        let expected =
            list(&[server("Minecraft Server", "playvorda.ru:25601", None, None), mine.clone(), other.clone()]);
        assert_eq!(updated, expected);
        // Повтор не меняет файл.
        assert_eq!(splice_server(&updated, "playvorda.ru:25601").unwrap(), updated);
        // Новый адрес встаёт первым, иконка соседа на месте.
        let added = splice_server(&updated, "playvorda.ru:25602").unwrap();
        assert!(contains(&added, icon.as_bytes()));
        assert_eq!(&added[..4], &[10, 0, 0, 9]);
        assert!(contains(&added, b"playvorda.ru:25602"));
    }

    #[test]
    fn list_without_servers_key_or_with_other_root_tags_is_extended() {
        // Корень с посторонним тегом и без «servers».
        let mut data = vec![10, 0, 0, 3];
        nbt_string(&mut data, "version");
        data.extend_from_slice(&3i32.to_be_bytes());
        data.push(0);
        let updated = splice_server(&data, "playvorda.ru:25601").unwrap();
        assert!(contains(&updated, b"version"));
        assert!(contains(&updated, b"playvorda.ru:25601"));
        assert_eq!(splice_server(&updated, "playvorda.ru:25601").unwrap(), updated);
        // Пустой список типа End, как его пишет игра.
        let mut empty = vec![10, 0, 0, 9];
        nbt_string(&mut empty, "servers");
        empty.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
        let filled = splice_server(&empty, "playvorda.ru:25601").unwrap();
        assert_eq!(filled, splice_server(&[], "playvorda.ru:25601").unwrap());
    }

    #[test]
    fn rejects_malformed_or_hostile_nbt() {
        // Отрицательная длина, огромный счётчик, неизвестный тег, вложенность без конца, хвост после корня.
        let mut negative = vec![10, 0, 0, 9];
        nbt_string(&mut negative, "servers");
        negative.push(10);
        negative.extend_from_slice(&(-1i32).to_be_bytes());
        negative.push(0);
        assert!(splice_server(&negative, "playvorda.ru:25601").is_err());
        let mut huge = negative.clone();
        let at = huge.len() - 5;
        huge[at..at + 4].copy_from_slice(&i32::MAX.to_be_bytes());
        assert!(splice_server(&huge, "playvorda.ru:25601").is_err());
        assert!(splice_server(&[10, 0, 0, 13, 0, 1, b'x', 0], "playvorda.ru:25601").is_err());
        let mut deep = vec![10, 0, 0];
        for _ in 0..200 {
            deep.extend_from_slice(&[10, 0, 1, b'a']);
        }
        deep.extend(std::iter::repeat_n(0, 201));
        assert!(splice_server(&deep, "playvorda.ru:25601").is_err());
        let mut tail = list(&[]);
        tail.push(0);
        assert!(splice_server(&tail, "playvorda.ru:25601").is_err());
        assert!(splice_server(&[8, 0, 0, 0, 0], "playvorda.ru:25601").is_err());
    }

    #[test]
    fn records_invite_in_an_actual_server_list_and_preserves_unknown_formats() {
        let game = tempfile::tempdir().unwrap();
        let target = JoinTarget::parse("playvorda.ru:25601").unwrap();
        let path = game.path().join("servers.dat");
        target.save_to_servers(game.path()).unwrap();
        let expected = fs::read(&path).unwrap();
        target.save_to_servers(game.path()).unwrap();
        assert_eq!(fs::read(&path).unwrap(), expected);
        fs::write(&path, b"legacy or broken NBT").unwrap();
        assert!(target.save_to_servers(game.path()).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"legacy or broken NBT");
        fs::write(&path, b"").unwrap();
        assert!(target.save_to_servers(game.path()).is_err());
        assert!(target.save_to_servers(&game.path().join("missing")).is_err());
        // Временных файлов не остаётся.
        fs::remove_file(&path).unwrap();
        target.save_to_servers(game.path()).unwrap();
        assert_eq!(fs::read_dir(game.path()).unwrap().count(), 1);
    }
}

#[cfg(test)]
mod guest_tests {
    use super::*;
    use std::net::TcpListener;

    fn mock_relay(reply: &'static str) -> (SocketAddr, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut line = Vec::new();
            let mut byte = [0u8; 1];
            while socket.read(&mut byte).unwrap() == 1 && byte[0] != b'\n' {
                line.push(byte[0]);
            }
            socket.write_all(reply.as_bytes()).unwrap();
            String::from_utf8(line).unwrap()
        });
        (address, handle)
    }

    #[test]
    fn guest_ticket_opens_the_friends_port() {
        let (address, relay) = mock_relay("{\"t\":\"ok\",\"port\":25642}\n");
        let target = guest_exchange(address, "g.host-1.guest_2.1763580000000.abcdef", Duration::from_secs(3)).unwrap();
        assert_eq!(target.address(), "playvorda.ru:25642");
        assert_eq!(relay.join().unwrap(), r#"{"t":"guest","ticket":"g.host-1.guest_2.1763580000000.abcdef"}"#);
    }

    #[test]
    fn guest_ticket_errors_are_shown_and_stop_the_launch() {
        let (address, relay) = mock_relay("{\"t\":\"error\",\"error\":\"Друг уже закрыл мир.\"}\n");
        assert_eq!(guest_exchange(address, "g.a.b.1.c", Duration::from_secs(3)).unwrap_err(), "Друг уже закрыл мир.");
        relay.join().unwrap();
        // Порт не из диапазона миров, кривой пропуск, чужой адрес ретранслятора — отказ без соединения с игрой.
        let (address, relay) = mock_relay("{\"t\":\"ok\",\"port\":22}\n");
        assert!(guest_exchange(address, "g.a.b.1.c", Duration::from_secs(3)).is_err());
        relay.join().unwrap();
        assert!(guest_exchange(address, "bad ticket", Duration::from_secs(1)).is_err());
        assert!(present_guest_ticket("g.a.b.1.c", "evil.example", 25600, &Cancel::new()).is_err());
        // Тикет предъявлен с другого IP: по стабильному коду ретранслятора — повод взять новый тикет.
        let (address, relay) = mock_relay("{\"t\":\"error\",\"code\":\"ticket_used_elsewhere\",\"error\":\"…\"}\n");
        assert!(ticket_used_elsewhere(&guest_exchange(address, "g.a.b.1.c", Duration::from_secs(3)).unwrap_err()));
        relay.join().unwrap();
        let (address, relay) = mock_relay("{\"t\":\"error\",\"code\":\"ticket_too_long\",\"error\":\"уже использован с другого адреса\"}\n");
        assert!(!ticket_used_elsewhere(&guest_exchange(address, "g.a.b.1.c", Duration::from_secs(3)).unwrap_err()));
        relay.join().unwrap();
        assert!(present_guest_ticket("g.a.b.1.c", "playvorda.ru", 22, &Cancel::new()).is_err());
    }
}
