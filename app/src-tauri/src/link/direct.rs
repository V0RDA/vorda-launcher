//! VORDA Link «напрямую» (05.12, docs/handoff/link-direct.md): игра с другом идёт напрямую между лаунчерами хоста и
//! гостя по UDP (QUIC), а ретранслятор VORDA остаётся запасным путём.
//!
//! Как это устроено:
//! - **Встреча** на ретрансляторе (site/deploy/link-direct.cjs): хост открывает мир с `"direct":1`, гость предъявляет
//!   тикет с `"direct":{v,fp,lan}`. Ретранслятор даёт паре id, обе стороны с одного UDP-сокета шлют ему «VDR1 <id> h|g»
//!   и узнают свой внешний адрес; ретранслятор передаёт каждой стороне адрес другой («punch») и отпечаток сертификата.
//! - **Пробив NAT**: обе стороны шлют друг другу короткие датаграммы с того же сокета (открывают «дырку» в своём NAT),
//!   гость подключается по QUIC. На всё — `WINDOW` (3 с) с момента ответа ретранслятора; не вышло — игра идёт через
//!   ретранслятор, как раньше, игрок ничего не замечает.
//! - **Шифрование и подмена**: TLS 1.3 внутри QUIC, у каждой стороны одноразовый самоподписанный сертификат, и каждая
//!   проверяет сертификат другой по отпечатку SHA-256, полученному от ретранслятора (взаимная проверка).
//! - **Гость**: Minecraft подключается к прокси лаунчера на 127.0.0.1; каждое TCP-соединение игры — отдельный поток
//!   QUIC к лаунчеру хоста. Прямое соединение пропало — новые соединения игры идут через ретранслятор.
//! - **Хост**: поток QUIC → TCP к своему миру (127.0.0.1 / [::1]). Вход в игру — только под ником из гостевого тикета
//!   (ретранслятор передаёт его в «peer»), лимит друзей общий для прямого пути и ретранслятора (`Gate`).

use crate::util::{self, Res};
use quinn::{crypto::rustls::QuicClientConfig, crypto::rustls::QuicServerConfig, Connection, Endpoint};
use rustls::{
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::{CryptoProvider, WebPkiSupportedAlgorithms},
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime},
    server::danger::{ClientCertVerified, ClientCertVerifier},
    CertificateError, DigitallySignedStruct, DistinguishedName, SignatureScheme,
};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io::{self, Read},
    net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream, UdpSocket},
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        mpsc, Arc, Mutex, OnceLock, PoisonError,
    },
    thread,
    time::{Duration, Instant},
};
use tokio::io::AsyncWriteExt;

/// Версия протокола встречи (поле `v` гостя).
pub const VERSION: u64 = 1;
/// Сколько даём прямому пути с момента ответа ретранслятора: дольше — тихо остаёмся на ретрансляторе.
pub(crate) const WINDOW: Duration = Duration::from_millis(3000);
/// Сколько хост ждёт первое QUIC-соединение гостя после «punch» (гость сдаётся раньше — через WINDOW).
const HOST_ACCEPT: Duration = Duration::from_secs(8);
/// Датаграмма пробива: первый байт 0 — QUIC её отбросит (у пакетов QUIC второй бит первого байта всегда 1).
const PUNCH: &[u8] = &[0, b'V', b'D', b'P', b'1'];
const PUNCH_EVERY: Duration = Duration::from_millis(100);
const PROBE_EVERY: Duration = Duration::from_millis(250);
const ALPN: &[u8] = b"vorda-link/1";
const SERVER_NAME: &str = "vorda-link";
/// Первый байт потока QUIC: «соединение игры». Другие значения — на будущее, хост их закрывает.
const STREAM_GAME: u8 = b'M';
/// Первые пакеты Minecraft (рукопожатие + Login Start) — не больше этого, как у ретранслятора (HANDSHAKE_BYTES).
const HELLO_LIMIT: usize = 2048;
const HELLO_WAIT: Duration = Duration::from_secs(5);
/// Пар на один открытый мир одновременно (у ретранслятора — MAX_PER_WORLD).
const MAX_PEERS: usize = 16;
const MAX_LAN: usize = 4;

// ------------------------------------------------------------------------------------------------ общее

/// Свой небольшой рантайм tokio: лаунчер в остальном на потоках, а QUIC живёт в async. None — прямой путь выключен.
fn runtime() -> Option<&'static tokio::runtime::Runtime> {
    static RUNTIME: OnceLock<Option<tokio::runtime::Runtime>> = OnceLock::new();
    RUNTIME
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .thread_name("vorda-direct")
                .enable_all()
                .build()
                .ok()
        })
        .as_ref()
}

/// Лаунчер умеет прямой путь (рантайм поднялся). Иначе хост и гость не объявляют его ретранслятору.
pub fn available() -> bool {
    runtime().is_some()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn fingerprint(cert: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex(&Sha256::digest(cert))
}

/// Одноразовый самоподписанный сертификат стороны (ECDSA P-256). Ключ живёт только в памяти лаунчера.
pub(crate) struct Identity {
    cert: CertificateDer<'static>,
    key: Vec<u8>,
    fp: String,
}

impl Identity {
    pub(crate) fn new() -> Res<Self> {
        let made = rcgen::generate_simple_self_signed(vec![SERVER_NAME.to_string()])
            .map_err(|_| "Не удалось подготовить ключ прямого соединения.")?;
        let cert = made.cert.der().clone();
        Ok(Self { fp: fingerprint(&cert), cert, key: made.signing_key.serialize_der() })
    }

    pub(crate) fn fp(&self) -> &str {
        &self.fp
    }

    fn key(&self) -> PrivateKeyDer<'static> {
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key.clone()))
    }
}

/// Проверка сертификата другой стороны: только тот, чей SHA-256 сообщил ретранслятор. Цепочек и имён нет —
/// сертификаты одноразовые, доверие — к отпечатку.
#[derive(Debug)]
struct Pinned {
    fp: String,
    algorithms: WebPkiSupportedAlgorithms,
}

impl Pinned {
    fn new(fp: &str) -> Arc<Self> {
        Arc::new(Self { fp: fp.to_string(), algorithms: provider().signature_verification_algorithms })
    }

    fn check(&self, cert: &CertificateDer<'_>) -> Result<(), rustls::Error> {
        if fingerprint(cert) == self.fp {
            Ok(())
        } else {
            Err(rustls::Error::InvalidCertificate(CertificateError::ApplicationVerificationFailure))
        }
    }
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        self.check(end_entity).map(|()| ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::General("TLS 1.2 is not used by QUIC".into()))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

impl ClientCertVerifier for Pinned {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _now: UnixTime,
    ) -> Result<ClientCertVerified, rustls::Error> {
        self.check(end_entity).map(|()| ClientCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::General("TLS 1.2 is not used by QUIC".into()))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

/// ring без постквантового обмена ключами (его нет в ring) — для одноразовых ключей пары этого достаточно; aws-lc-rs
/// потянул бы cmake и NASM в сборку.
#[allow(deprecated)]
fn provider() -> CryptoProvider {
    rustls::crypto::ring::default_provider()
}

fn transport() -> Arc<quinn::TransportConfig> {
    let mut transport = quinn::TransportConfig::default();
    // NAT забывает «дырку» за 30–60 с тишины: держим её открытой; 20 с без ответа — соединения нет.
    transport.keep_alive_interval(Some(Duration::from_secs(4)));
    transport.max_idle_timeout(quinn::IdleTimeout::try_from(Duration::from_secs(20)).ok());
    // Пока NAT не открыт, первые пакеты теряются: повторяем рукопожатие чаще, чем по умолчанию (333 мс).
    transport.initial_rtt(Duration::from_millis(100));
    transport.max_concurrent_bidi_streams(quinn::VarInt::from_u32(32));
    transport.max_concurrent_uni_streams(quinn::VarInt::from_u32(0));
    Arc::new(transport)
}

fn server_config(identity: &Identity, guest_fp: &str) -> Res<quinn::ServerConfig> {
    const SETUP: &str = "Не удалось настроить прямое соединение.";
    let mut tls = rustls::ServerConfig::builder_with_provider(Arc::new(provider()))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|_| SETUP)?
        .with_client_cert_verifier(Pinned::new(guest_fp))
        .with_single_cert(vec![identity.cert.clone()], identity.key())
        .map_err(|_| SETUP)?;
    tls.alpn_protocols = vec![ALPN.to_vec()];
    let crypto = QuicServerConfig::try_from(tls).map_err(|_| SETUP)?;
    let mut config = quinn::ServerConfig::with_crypto(Arc::new(crypto));
    config.transport_config(transport());
    Ok(config)
}

fn client_config(identity: &Identity, host_fp: &str) -> Res<quinn::ClientConfig> {
    const SETUP: &str = "Не удалось настроить прямое соединение.";
    let mut tls = rustls::ClientConfig::builder_with_provider(Arc::new(provider()))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|_| SETUP)?
        .dangerous()
        .with_custom_certificate_verifier(Pinned::new(host_fp))
        .with_client_auth_cert(vec![identity.cert.clone()], identity.key())
        .map_err(|_| SETUP)?;
    tls.alpn_protocols = vec![ALPN.to_vec()];
    let crypto = QuicClientConfig::try_from(tls).map_err(|_| SETUP)?;
    let mut config = quinn::ClientConfig::new(Arc::new(crypto));
    config.transport_config(transport());
    Ok(config)
}

/// Адрес этого ПК в локальной сети для того же UDP-порта (друзья в одной квартире: роутер может не уметь «петлю»).
/// Только частный IPv4; пакетов не шлёт (connect у UDP лишь выбирает маршрут).
fn lan_address(port: u16, relay: SocketAddr) -> Option<String> {
    let route = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    route.connect(relay).ok()?;
    match route.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if ip.is_private() => Some(format!("{ip}:{port}")),
        _ => None,
    }
}

/// Адреса из «punch»: внешний адрес стороны и до четырёх адресов в её локальной сети. Только IPv4 с портом.
fn candidates(message: &Value) -> Vec<SocketAddr> {
    let parse = |text: &str| text.parse::<SocketAddrV4>().ok().filter(|a| a.port() != 0 && !a.ip().is_unspecified());
    let mut list: Vec<SocketAddr> = Vec::new();
    let lan = message["lan"].as_array().into_iter().flatten().take(MAX_LAN);
    for text in std::iter::once(&message["addr"]).chain(lan).filter_map(Value::as_str) {
        if let Some(address) = parse(text).map(SocketAddr::V4) {
            if !list.contains(&address) {
                list.push(address);
            }
        }
    }
    list
}

/// «VDR1 <id> h|g» на UDP-порт ретранслятора, пока не придёт «VDR1 ok <id> …» или `stop()`/срок.
/// Возвращает внешний адрес, каким его видит ретранслятор (для журнала).
fn probe(socket: &UdpSocket, relay: SocketAddr, id: &str, role: char, until: Instant, mut stop: impl FnMut() -> bool) -> Option<String> {
    let request = format!("VDR1 {id} {role}");
    let expect = format!("VDR1 ok {id} ");
    let mut buffer = [0u8; 128];
    let mut last = None::<Instant>;
    while Instant::now() < until && !stop() {
        if last.is_none_or(|t| t.elapsed() >= PROBE_EVERY) {
            let _ = socket.send_to(request.as_bytes(), relay);
            last = Some(Instant::now());
        }
        let _ = socket.set_read_timeout(Some(Duration::from_millis(50)));
        if let Ok((size, from)) = socket.recv_from(&mut buffer) {
            if from == relay {
                if let Some(seen) = std::str::from_utf8(&buffer[..size]).ok().and_then(|t| t.strip_prefix(expect.as_str())) {
                    return Some(seen.to_string());
                }
            }
        }
    }
    None
}

/// Датаграммы пробива на все адреса другой стороны, пока не `done` или не истечёт `until`.
fn punch_in_background(socket: &UdpSocket, targets: Vec<SocketAddr>, until: Instant, done: Arc<AtomicBool>) {
    let Ok(socket) = socket.try_clone() else { return };
    let _ = thread::Builder::new().name("vorda-direct-punch".into()).spawn(move || {
        while Instant::now() < until && !done.load(Ordering::Acquire) {
            for target in &targets {
                let _ = socket.send_to(PUNCH, target);
            }
            thread::sleep(PUNCH_EVERY);
        }
    });
}

// ------------------------------------------------------------------------- первые пакеты Minecraft

/// Что за соединение открыла игра: как `intent`/`loginName` ретранслятора.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Hello {
    /// Байтов ещё мало.
    Wait,
    /// Пинг списка серверов.
    Status,
    /// Вход в игру; ник из Login Start, если он читается и похож на ник Minecraft.
    Login(Option<String>),
    Other,
}

/// VarInt: Ok(None) — байтов не хватает, Err — длиннее 5 байт.
fn varint(buf: &[u8], at: usize) -> Result<Option<(u32, usize)>, ()> {
    let mut value = 0u32;
    for i in 0..5 {
        let Some(&byte) = buf.get(at + i) else { return Ok(None) };
        value |= u32::from(byte & 0x7f) << (7 * i);
        if byte & 0x80 == 0 {
            return Ok(Some((value, at + i + 1)));
        }
    }
    Err(())
}

fn valid_nick(name: &str) -> bool {
    (3..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

pub(crate) fn hello(buf: &[u8]) -> Hello {
    if buf.is_empty() {
        return Hello::Wait;
    }
    if buf[0] == 0xfe {
        return Hello::Status;
    }
    let read = |at| varint(buf, at);
    let (size, start) = match read(0) {
        Ok(Some(v)) => v,
        Ok(None) => return Hello::Wait,
        Err(()) => return Hello::Other,
    };
    if !(6..=1024).contains(&size) {
        return Hello::Other;
    }
    let end = start + size as usize;
    if buf.len() < end {
        return Hello::Wait;
    }
    let field = |at| read(at).ok().flatten();
    let Some((0, after_id)) = field(start) else { return Hello::Other };
    let Some((_, after_protocol)) = field(after_id) else { return Hello::Other };
    let Some((host_len, host_start)) = field(after_protocol) else { return Hello::Other };
    let at = host_start + host_len as usize + 2;
    if at >= end {
        return Hello::Other;
    }
    let Some((next, after_next)) = field(at) else { return Hello::Other };
    if after_next > end {
        return Hello::Other;
    }
    match next {
        1 => Hello::Status,
        2 | 3 => match login_name(buf, end) {
            None => Hello::Wait,
            Some(name) => Hello::Login(name),
        },
        _ => Hello::Other,
    }
}

/// Ник из Login Start за рукопожатием: None — пакет ещё не пришёл целиком, Some(None) — не читается.
fn login_name(buf: &[u8], at: usize) -> Option<Option<String>> {
    let (size, start) = match varint(buf, at) {
        Ok(Some(v)) => v,
        Ok(None) => return None,
        Err(()) => return Some(None),
    };
    if !(2..=512).contains(&size) {
        return Some(None);
    }
    let end = start + size as usize;
    if buf.len() < end {
        return None;
    }
    let field = |at| varint(buf, at).ok().flatten();
    let Some((0, after_id)) = field(start) else { return Some(None) };
    let Some((length, name_start)) = field(after_id) else { return Some(None) };
    let name_end = name_start + length as usize;
    if !(1..=64).contains(&length) || name_end > end {
        return Some(None);
    }
    Some(std::str::from_utf8(&buf[name_start..name_end]).ok().filter(|n| valid_nick(n)).map(str::to_string))
}

fn write_varint(mut value: u32, out: &mut Vec<u8>) {
    while value >= 0x80 {
        out.push((value as u8 & 0x7f) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

/// Disconnect на этапе входа: игрок читает причину на экране «Соединение потеряно».
pub(crate) fn disconnect_packet(text: &str, extra: &str) -> Vec<u8> {
    let message = if extra.is_empty() {
        json!({ "text": text, "color": "gold" })
    } else {
        json!({ "text": text, "color": "gold", "extra": [{ "text": extra, "color": "gray" }] })
    };
    let json = message.to_string();
    let mut body = Vec::new();
    write_varint(0, &mut body);
    write_varint(json.len() as u32, &mut body);
    body.extend_from_slice(json.as_bytes());
    let mut packet = Vec::new();
    write_varint(body.len() as u32, &mut packet);
    packet.extend_from_slice(&body);
    packet
}

fn full_packet(friends: usize) -> Vec<u8> {
    disconnect_packet(
        "Мир полон — сервер 24/7 вмещает больше",
        &format!("\n\nВ мир на компьютере хозяина заходят он сам и ещё {friends} (друзей по лимиту).\nНа Сервер 24/7 в лаунчере VORDA поместится вся компания."),
    )
}

const NOT_INVITED: &str = "Этот мир открыт только друзьям хозяина.";
const NOT_INVITED_MORE: &str = "\n\nЗайди через лаунчер VORDA: «Друзья» → «Присоединиться».";

// ----------------------------------------------------------------------------------- лимит друзей

/// Сколько друзей сейчас в мире хоста — общий счёт для прямого пути и ретранслятора. Ретранслятор не видит прямых
/// входов, поэтому лимит держит лаунчер хоста (и ретранслятор — для своего пути, как раньше).
pub struct Gate {
    friends: usize,
    logins: AtomicUsize,
}

/// Место друга в мире: освобождается, когда соединение закрыто.
pub struct LoginSlot(Arc<Gate>);

impl std::fmt::Debug for LoginSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LoginSlot")
    }
}

impl Drop for LoginSlot {
    fn drop(&mut self) {
        self.0.logins.fetch_sub(1, Ordering::AcqRel);
    }
}

impl Gate {
    pub fn new(friends: usize) -> Arc<Self> {
        Arc::new(Self { friends, logins: AtomicUsize::new(0) })
    }

    pub fn friends(&self) -> usize {
        self.friends
    }

    pub fn enter(self: &Arc<Self>) -> Option<LoginSlot> {
        let mut now = self.logins.load(Ordering::Acquire);
        loop {
            if now >= self.friends {
                return None;
            }
            match self.logins.compare_exchange_weak(now, now + 1, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => return Some(LoginSlot(Arc::clone(self))),
                Err(actual) => now = actual,
            }
        }
    }

    #[cfg(test)]
    fn count(&self) -> usize {
        self.logins.load(Ordering::Acquire)
    }
}

/// Соединение через ретранслятор (host.rs, pipe): первые байты гостя → занять место друга, если это вход.
/// Ok((байты, место)) — передать байты игре и держать место до конца соединения; Err(байты) — мир полон, ответить
/// ретранслятору этими байтами (пакет «Мир полон») и закрыть. Ретранслятор присылает рукопожатие сразу целиком;
/// если байтов мало и больше не идёт — соединение пропускается без счёта (решил ретранслятор, как раньше).
pub fn gate_relay(gate: &Arc<Gate>, relay: &mut TcpStream) -> io::Result<Result<(Vec<u8>, Option<LoginSlot>), Vec<u8>>> {
    let mut first = Vec::new();
    let mut chunk = [0u8; 1024];
    let until = Instant::now() + HELLO_WAIT;
    loop {
        let quiet = if first.is_empty() { HELLO_WAIT } else { Duration::from_millis(300) };
        let left = until.saturating_duration_since(Instant::now()).min(quiet);
        if left.is_zero() {
            break;
        }
        relay.set_read_timeout(Some(left))?;
        match relay.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => first.extend_from_slice(&chunk[..n]),
            Err(e) if matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock) => break,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
        if hello(&first) != Hello::Wait || first.len() > HELLO_LIMIT {
            break;
        }
    }
    relay.set_read_timeout(None)?;
    match hello(&first) {
        Hello::Login(_) => match gate.enter() {
            Some(slot) => Ok(Ok((first, Some(slot)))),
            None => Ok(Err(full_packet(gate.friends))),
        },
        _ => Ok(Ok((first, None))),
    }
}

// ----------------------------------------------------------------------------------------- хост

struct Peer {
    nick: Option<String>,
    punch: Option<mpsc::Sender<Value>>,
    connection: Option<Connection>,
}

struct HostShared {
    local_port: u16,
    gate: Arc<Gate>,
    identity: Option<Identity>,
    open: AtomicBool,
    peers: Mutex<HashMap<String, Peer>>,
    on_full: Box<dyn Fn(u8) + Send + Sync>,
}

impl HostShared {
    fn peers(&self) -> std::sync::MutexGuard<'_, HashMap<String, Peer>> {
        self.peers.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn hosts() -> &'static Mutex<Vec<std::sync::Weak<HostShared>>> {
    static HOSTS: OnceLock<Mutex<Vec<std::sync::Weak<HostShared>>>> = OnceLock::new();
    HOSTS.get_or_init(|| Mutex::new(Vec::new()))
}

/// Прямой путь открытого мира. Drop закрывает все прямые соединения этого мира.
pub struct HostDirect {
    handle: HostHandle,
}

/// Для потока управления (host.rs): «peer» и «punch» от ретранслятора. Копия не закрывает мир при Drop.
#[derive(Clone)]
pub struct HostHandle {
    shared: Arc<HostShared>,
}

/// Ответ ретранслятору по управляющему соединению.
pub type Reply = Box<dyn FnMut(Value) -> bool + Send>;

impl HostDirect {
    pub fn new(local_port: u16, gate: Arc<Gate>, on_full: Box<dyn Fn(u8) + Send + Sync>) -> Self {
        let identity = if available() { Identity::new().ok() } else { None };
        let shared = Arc::new(HostShared {
            local_port,
            gate,
            identity,
            open: AtomicBool::new(true),
            peers: Mutex::new(HashMap::new()),
            on_full,
        });
        let mut list = hosts().lock().unwrap_or_else(PoisonError::into_inner);
        list.retain(|weak| weak.strong_count() > 0);
        list.push(Arc::downgrade(&shared));
        Self { handle: HostHandle { shared } }
    }

    pub fn handle(&self) -> HostHandle {
        self.handle.clone()
    }

    pub fn stop(&self) {
        let shared = &self.handle.shared;
        shared.open.store(false, Ordering::Release);
        for (_, peer) in shared.peers().drain() {
            if let Some(connection) = peer.connection {
                connection.close(quinn::VarInt::from_u32(0), b"closed");
            }
        }
    }

    /// Сколько гостей сейчас напрямую (для тестов и журнала).
    pub fn direct_guests(&self) -> usize {
        self.handle.shared.peers().values().filter(|p| p.connection.as_ref().is_some_and(|c| c.close_reason().is_none())).count()
    }
}

impl HostHandle {
    /// «peer» {id, fp, nick, udp}: гость хочет напрямую. Ответ «peer» {id, fp, lan} (или {id, no:1}) уходит сразу,
    /// дальше — отдельный поток: отметка на UDP ретранслятора, ожидание «punch», пробив, приём QUIC.
    pub fn peer(&self, message: &Value, relay: IpAddr, mut reply: Reply) {
        let Some(id) = message["id"].as_str().filter(|id| util::is_hex(id, 24)).map(str::to_string) else { return };
        let guest_fp = message["fp"].as_str().filter(|fp| util::is_hex(fp, 64)).map(str::to_string);
        let nick = message["nick"].as_str().filter(|n| valid_nick(n)).map(str::to_string);
        let udp = message["udp"].as_u64().filter(|p| (1..=65535).contains(p)).map(|p| p as u16);
        let shared = Arc::clone(&self.shared);
        let decline = |reply: &mut Reply| {
            reply(json!({ "t": "peer", "id": id, "no": 1 }));
        };
        let (Some(guest_fp), Some(udp), Some(identity_fp)) = (guest_fp, udp, shared.identity.as_ref().map(|i| i.fp.clone()))
        else {
            return decline(&mut reply);
        };
        let (punch_tx, punch_rx) = mpsc::channel();
        {
            let mut peers = shared.peers();
            if !shared.open.load(Ordering::Acquire) || peers.len() >= MAX_PEERS || peers.contains_key(&id) {
                drop(peers);
                return decline(&mut reply);
            }
            peers.insert(id.clone(), Peer { nick: nick.clone(), punch: Some(punch_tx), connection: None });
        }
        let relay_udp = SocketAddr::new(relay, udp);
        let thread_id = id.clone();
        let spawned = thread::Builder::new().name("vorda-direct-host".into()).spawn(move || {
            let result = host_pairing(&shared, &thread_id, &guest_fp, &identity_fp, relay_udp, punch_rx, reply);
            if result.is_err() {
                shared.peers().remove(&thread_id);
            }
        });
        if spawned.is_err() {
            self.shared.peers().remove(&id);
        }
    }

    /// «punch» {id, addr, lan} — адрес гостя; передаём потоку этой пары.
    pub fn punch(&self, message: &Value) {
        let Some(id) = message["id"].as_str() else { return };
        if let Some(sender) = self.shared.peers().get_mut(id).and_then(|peer| peer.punch.take()) {
            let _ = sender.send(message.clone());
        }
    }
}

impl Drop for HostDirect {
    fn drop(&mut self) {
        self.stop();
    }
}

fn host_pairing(
    shared: &Arc<HostShared>,
    id: &str,
    guest_fp: &str,
    identity_fp: &str,
    relay_udp: SocketAddr,
    punch: mpsc::Receiver<Value>,
    mut reply: Reply,
) -> Result<(), ()> {
    let rt = runtime().ok_or(())?;
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).map_err(|_| ())?;
    let port = socket.local_addr().map_err(|_| ())?.port();
    let lan: Vec<String> = lan_address(port, relay_udp).into_iter().collect();
    if !reply(json!({ "t": "peer", "id": id, "fp": identity_fp, "lan": lan })) {
        return Err(());
    }
    // Ретранслятор пришлёт «punch», когда обе стороны отметились по UDP. Наша отметка — с этого же сокета.
    let until = Instant::now() + Duration::from_secs(6);
    let mut message = None;
    let _ = probe(&socket, relay_udp, id, 'h', until, || {
        message = message.take().or_else(|| punch.try_recv().ok());
        message.is_some()
    });
    let message = match message {
        Some(message) => message,
        None => punch.recv_timeout(until.saturating_duration_since(Instant::now())).map_err(|_| ())?,
    };
    let targets = candidates(&message);
    if targets.is_empty() || !shared.open.load(Ordering::Acquire) {
        return Err(());
    }
    let identity = shared.identity.as_ref().ok_or(())?;
    let config = server_config(identity, guest_fp).map_err(|_| ())?;
    let connected = Arc::new(AtomicBool::new(false));
    // Наши датаграммы открывают NAT хоста для пакетов гостя; QUIC их отбрасывает.
    punch_in_background(&socket, targets, Instant::now() + WINDOW + Duration::from_secs(1), Arc::clone(&connected));
    let endpoint = {
        let _guard = rt.enter();
        Endpoint::new(quinn::EndpointConfig::default(), Some(config), socket, Arc::new(quinn::TokioRuntime))
            .map_err(|_| ())?
    };
    let shared = Arc::clone(shared);
    let id = id.to_string();
    rt.spawn(async move {
        host_accept(&shared, &id, endpoint, connected).await;
        shared.peers().remove(&id);
    });
    Ok(())
}

async fn host_accept(shared: &Arc<HostShared>, id: &str, endpoint: Endpoint, connected: Arc<AtomicBool>) {
    let live = Arc::new(AtomicUsize::new(0));
    let first = tokio::time::Instant::now() + HOST_ACCEPT;
    loop {
        let next = if connected.load(Ordering::Acquire) {
            // Уже играем: ждём ещё соединения той же пары (гость мог соединиться и по второму адресу), пока живы прежние.
            tokio::select! {
                incoming = endpoint.accept() => incoming,
                () = wait_until_idle(&live) => None,
            }
        } else {
            tokio::time::timeout_at(first, endpoint.accept()).await.ok().flatten()
        };
        let Some(incoming) = next else { break };
        if !shared.open.load(Ordering::Acquire) {
            break;
        }
        let Ok(connecting) = incoming.accept() else { continue };
        // Рукопожатие с проверкой сертификата гостя по отпечатку (Pinned): чужой сюда не войдёт.
        let Ok(Ok(connection)) = tokio::time::timeout(Duration::from_secs(5), connecting).await else { continue };
        connected.store(true, Ordering::Release);
        let nick = {
            let mut peers = shared.peers();
            let Some(peer) = peers.get_mut(id) else {
                connection.close(quinn::VarInt::from_u32(0), b"closed");
                break;
            };
            peer.connection = Some(connection.clone());
            peer.nick.clone()
        };
        live.fetch_add(1, Ordering::AcqRel);
        let (shared, live) = (Arc::clone(shared), Arc::clone(&live));
        tokio::spawn(async move {
            while let Ok((send, recv)) = connection.accept_bi().await {
                tokio::spawn(host_stream(Arc::clone(&shared), send, recv, nick.clone()));
            }
            live.fetch_sub(1, Ordering::AcqRel);
        });
    }
    endpoint.close(quinn::VarInt::from_u32(0), b"bye");
}

async fn wait_until_idle(live: &AtomicUsize) {
    loop {
        tokio::time::sleep(Duration::from_millis(500)).await;
        if live.load(Ordering::Acquire) == 0 {
            return;
        }
    }
}

/// Поток гостя → мир на этом ПК. Вход — только под ником из тикета и в пределах лимита друзей.
async fn host_stream(shared: Arc<HostShared>, mut send: quinn::SendStream, mut recv: quinn::RecvStream, nick: Option<String>) {
    let mut tag = [0u8; 1];
    if !matches!(tokio::time::timeout(HELLO_WAIT, recv.read_exact(&mut tag)).await, Ok(Ok(()))) || tag[0] != STREAM_GAME {
        let _ = recv.stop(quinn::VarInt::from_u32(1));
        return;
    }
    let mut first = Vec::new();
    let until = tokio::time::Instant::now() + HELLO_WAIT;
    let mut chunk = [0u8; 1024];
    let kind = loop {
        let kind = hello(&first);
        if kind != Hello::Wait || first.len() > HELLO_LIMIT {
            break kind;
        }
        match tokio::time::timeout_at(until, recv.read(&mut chunk)).await {
            Ok(Ok(Some(n))) => first.extend_from_slice(&chunk[..n]),
            _ => return,
        }
    };
    let slot = match kind {
        Hello::Status => None,
        Hello::Login(name) => {
            // Пропуск v2 привязан к нику (ретранслятор передал его в «peer»); v1 — любой ник этого гостя.
            let allowed = nick.as_deref().is_none_or(|want| name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(want)));
            if !allowed {
                let _ = send.write_all(&disconnect_packet(NOT_INVITED, NOT_INVITED_MORE)).await;
                let _ = send.finish();
                return;
            }
            match shared.gate.enter() {
                Some(slot) => Some(slot),
                None => {
                    (shared.on_full)(shared.gate.friends.min(12) as u8);
                    let _ = send.write_all(&full_packet(shared.gate.friends)).await;
                    let _ = send.finish();
                    return;
                }
            }
        }
        // Не Minecraft — закрываем.
        Hello::Wait | Hello::Other => return,
    };
    let Some(game) = connect_game(shared.local_port).await else { return };
    let _ = game.set_nodelay(true);
    let (mut game_read, mut game_write) = game.into_split();
    if game_write.write_all(&first).await.is_err() {
        return;
    }
    tokio::select! {
        _ = tokio::io::copy(&mut recv, &mut game_write) => {}
        _ = tokio::io::copy(&mut game_read, &mut send) => {}
    }
    let _ = send.finish();
    let _ = recv.stop(quinn::VarInt::from_u32(0));
    let _ = game_write.shutdown().await;
    drop(slot);
}

/// Мир на этом ПК: 127.0.0.1, а если там закрыто — [::1] (как host.rs connect_game: Forge любит IPv6).
async fn connect_game(port: u16) -> Option<tokio::net::TcpStream> {
    let v4 = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let v6 = SocketAddr::from((std::net::Ipv6Addr::LOCALHOST, port));
    for address in [v4, v6] {
        if let Ok(Ok(stream)) = tokio::time::timeout(Duration::from_secs(3), tokio::net::TcpStream::connect(address)).await {
            return Some(stream);
        }
    }
    None
}

// ---------------------------------------------------------------------------------------- гость

/// Подготовка гостя до предъявления тикета: UDP-сокет и сертификат (их отпечаток и адрес уходят ретранслятору).
pub struct GuestPrep {
    socket: UdpSocket,
    identity: Identity,
    lan: Vec<String>,
}

impl GuestPrep {
    /// None — прямой путь недоступен (рантайм, сокет): тикет уходит без `direct`, всё как раньше.
    pub fn new(relay: SocketAddr) -> Option<Self> {
        runtime()?;
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
        let port = socket.local_addr().ok()?.port();
        let identity = Identity::new().ok()?;
        Some(Self { lan: lan_address(port, relay).into_iter().collect(), socket, identity })
    }

    /// Поле `direct` строки {"t":"guest",…}.
    pub fn request(&self) -> Value {
        json!({ "v": VERSION, "fp": self.identity.fp, "lan": self.lan })
    }
}

/// Попытка напрямую идёт в фоне, пока лаунчер ждёт, что мир друга отвечает через ретранслятор.
pub struct Pending {
    result: mpsc::Receiver<Option<SocketAddr>>,
    until: Instant,
    relay_control: SocketAddr,
}

impl Pending {
    /// Адрес прокси на 127.0.0.1 для Minecraft, если вышло напрямую; None — играем через ретранслятор (адрес мира).
    pub fn wait(self) -> Option<SocketAddr> {
        let left = self.until.saturating_duration_since(Instant::now()) + Duration::from_millis(500);
        let local = self.result.recv_timeout(left).ok().flatten();
        if local.is_none() {
            note_relay(self.relay_control);
        }
        local
    }
}

/// Ответ ретранслятора {"t":"ok","port":N,"direct":{"id","udp"}} и всё ещё открытое соединение гостя → попытка напрямую.
/// `relay_world` — адрес мира на ретрансляторе (запасной путь прокси). None — ретранслятор прямой путь не предложил.
pub fn start_guest(prep: GuestPrep, reply: &Value, stream: TcpStream, relay_world: SocketAddr) -> Option<Pending> {
    let id = reply["direct"]["id"].as_str().filter(|id| util::is_hex(id, 24))?.to_string();
    let udp = reply["direct"]["udp"].as_u64().filter(|p| (1..=65535).contains(p))? as u16;
    let relay_control = stream.peer_addr().ok()?;
    let relay_udp = SocketAddr::new(relay_control.ip(), udp);
    let until = Instant::now() + WINDOW;
    let (send, result) = mpsc::channel();
    thread::Builder::new()
        .name("vorda-direct-guest".into())
        .spawn(move || {
            let local = guest_attempt(prep, stream, &id, relay_udp, relay_world, relay_control, until);
            let _ = send.send(local);
        })
        .ok()?;
    Some(Pending { result, until, relay_control })
}

fn read_line(stream: &mut TcpStream, partial: &mut Vec<u8>) -> Option<Value> {
    let mut byte = [0u8; 256];
    loop {
        if let Some(end) = partial.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = partial.drain(..=end).collect();
            return serde_json::from_slice(&line[..end]).ok();
        }
        match stream.read(&mut byte) {
            Ok(0) | Err(_) => return None,
            Ok(n) => partial.extend_from_slice(&byte[..n]),
        }
        if partial.len() > 4096 {
            return None;
        }
    }
}

fn guest_attempt(
    prep: GuestPrep,
    stream: TcpStream,
    id: &str,
    relay_udp: SocketAddr,
    relay_world: SocketAddr,
    relay_control: SocketAddr,
    until: Instant,
) -> Option<SocketAddr> {
    let rt = runtime()?;
    // «punch» придёт по TCP; ждём его в отдельном потоке, пока отмечаемся по UDP.
    let (punch_tx, punch_rx) = mpsc::channel();
    let mut reader = stream.try_clone().ok()?;
    let _ = reader.set_read_timeout(Some(WINDOW));
    let _ = thread::Builder::new().name("vorda-direct-wait".into()).spawn(move || {
        let mut partial = Vec::new();
        while let Some(message) = read_line(&mut reader, &mut partial) {
            if message["t"] == "punch" {
                let _ = punch_tx.send(message);
                return;
            }
        }
    });
    let mut message = None;
    let _ = probe(&prep.socket, relay_udp, id, 'g', until, || {
        message = message.take().or_else(|| punch_rx.try_recv().ok());
        message.is_some()
    });
    let message = match message {
        Some(m) => m,
        None => punch_rx.recv_timeout(until.saturating_duration_since(Instant::now())).ok()?,
    };
    let _ = stream.shutdown(std::net::Shutdown::Both);
    if message["id"] != id {
        return None;
    }
    let host_fp = message["fp"].as_str().filter(|fp| util::is_hex(fp, 64))?;
    let targets = candidates(&message);
    if targets.is_empty() {
        return None;
    }
    let config = client_config(&prep.identity, host_fp).ok()?;
    let done = Arc::new(AtomicBool::new(false));
    punch_in_background(&prep.socket, targets.clone(), until, Arc::clone(&done));
    let endpoint = {
        let _guard = rt.enter();
        Endpoint::new(quinn::EndpointConfig::default(), None, prep.socket, Arc::new(quinn::TokioRuntime)).ok()?
    };
    let started = Instant::now();
    let connection = rt.block_on(connect_any(&endpoint, config, targets, until));
    done.store(true, Ordering::Release);
    let Some(connection) = connection else {
        endpoint.close(quinn::VarInt::from_u32(0), b"timeout");
        return None;
    };
    let handshake = started.elapsed();
    let listener = rt.block_on(tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))).ok()?;
    let local = listener.local_addr().ok()?;
    let link = Arc::new(GuestShared {
        endpoint,
        connection,
        relay_world,
        stop: tokio::sync::Notify::new(),
        stopped: AtomicBool::new(false),
        relay_ms: AtomicU64::new(0),
        relayed: AtomicUsize::new(0),
        handshake_ms: handshake.as_millis() as u64,
    });
    rt.spawn(guest_proxy(listener, Arc::clone(&link)));
    rt.spawn(measure_relay(Arc::downgrade(&link), relay_control));
    set_guest(Some(GuestState::Direct(link)));
    Some(local)
}

/// Первое QUIC-соединение к любому адресу хоста (внешний / в локальной сети); остальные попытки бросаем.
async fn connect_any(endpoint: &Endpoint, config: quinn::ClientConfig, targets: Vec<SocketAddr>, until: Instant) -> Option<Connection> {
    let deadline = tokio::time::Instant::from_std(until);
    let (send, mut receive) = tokio::sync::mpsc::channel(targets.len().max(1));
    let mut attempts = Vec::new();
    for target in targets {
        let Ok(connecting) = endpoint.connect_with(config.clone(), target, SERVER_NAME) else { continue };
        let send = send.clone();
        attempts.push(tokio::spawn(async move {
            if let Ok(connection) = connecting.await {
                let _ = send.send(connection).await;
            }
        }));
    }
    drop(send);
    let first = tokio::time::timeout_at(deadline, receive.recv()).await.ok().flatten();
    for attempt in attempts {
        attempt.abort();
    }
    // Вторая успевшая — лишняя.
    while let Ok(extra) = receive.try_recv() {
        if first.as_ref().is_some_and(|f| f.stable_id() != extra.stable_id()) {
            extra.close(quinn::VarInt::from_u32(0), b"extra");
        }
    }
    first
}

struct GuestShared {
    endpoint: Endpoint,
    connection: Connection,
    relay_world: SocketAddr,
    stop: tokio::sync::Notify,
    stopped: AtomicBool,
    /// Пинг до ретранслятора (TCP), мс; 0 — ещё не мерили.
    relay_ms: AtomicU64,
    /// Сколько соединений игры ушло через ретранслятор (прямое пропало).
    relayed: AtomicUsize,
    handshake_ms: u64,
}

impl GuestShared {
    fn direct(&self) -> bool {
        self.connection.close_reason().is_none()
    }

    fn close(&self) {
        self.stopped.store(true, Ordering::Release);
        self.stop.notify_one();
        self.connection.close(quinn::VarInt::from_u32(0), b"bye");
        self.endpoint.close(quinn::VarInt::from_u32(0), b"bye");
    }
}

async fn guest_proxy(listener: tokio::net::TcpListener, link: Arc<GuestShared>) {
    loop {
        let accepted = tokio::select! {
            accepted = listener.accept() => accepted,
            () = link.stop.notified() => break,
        };
        if link.stopped.load(Ordering::Acquire) {
            break;
        }
        let Ok((game, _)) = accepted else { continue };
        tokio::spawn(guest_connection(game, Arc::clone(&link)));
    }
}

/// Соединение игры гостя: напрямую, пока QUIC жив; иначе — через ретранслятор (адрес мира на нём).
async fn guest_connection(mut game: tokio::net::TcpStream, link: Arc<GuestShared>) {
    let _ = game.set_nodelay(true);
    if link.direct() {
        if let Ok((mut send, mut recv)) = link.connection.open_bi().await {
            if send.write_all(&[STREAM_GAME]).await.is_ok() {
                let (mut game_read, mut game_write) = game.into_split();
                tokio::select! {
                    _ = tokio::io::copy(&mut recv, &mut game_write) => {}
                    _ = tokio::io::copy(&mut game_read, &mut send) => {}
                }
                let _ = send.finish();
                let _ = recv.stop(quinn::VarInt::from_u32(0));
                let _ = game_write.shutdown().await;
                return;
            }
        }
    }
    link.relayed.fetch_add(1, Ordering::AcqRel);
    let Ok(Ok(mut relay)) = tokio::time::timeout(Duration::from_secs(5), tokio::net::TcpStream::connect(link.relay_world)).await
    else {
        return;
    };
    let _ = relay.set_nodelay(true);
    let _ = tokio::io::copy_bidirectional(&mut game, &mut relay).await;
}

/// Пинг до ретранслятора раз в 20 с — время TCP-рукопожатия с его управляющим портом (соединение сразу закрывается;
/// порт мира не трогаем, чтобы не будить ретранслятор зря): «через сервер» в интерфейсе и для сравнения.
async fn measure_relay(link: std::sync::Weak<GuestShared>, relay_control: SocketAddr) {
    loop {
        let started = tokio::time::Instant::now();
        let ms = match tokio::time::timeout(Duration::from_secs(3), tokio::net::TcpStream::connect(relay_control)).await {
            Ok(Ok(_)) => started.elapsed().as_millis().max(1) as u64,
            _ => 0,
        };
        let Some(link) = link.upgrade() else { return };
        if link.stopped.load(Ordering::Acquire) {
            return;
        }
        if ms > 0 {
            link.relay_ms.store(ms, Ordering::Release);
        }
        drop(link);
        tokio::time::sleep(Duration::from_secs(20)).await;
    }
}

enum GuestState {
    Direct(Arc<GuestShared>),
    Relay { relay_ms: Arc<AtomicU64>, stop: Arc<AtomicBool> },
}

fn guest() -> &'static Mutex<Option<GuestState>> {
    static GUEST: Mutex<Option<GuestState>> = Mutex::new(None);
    &GUEST
}

fn set_guest(state: Option<GuestState>) {
    let old = std::mem::replace(&mut *guest().lock().unwrap_or_else(PoisonError::into_inner), state);
    match old {
        Some(GuestState::Direct(link)) => link.close(),
        Some(GuestState::Relay { stop, .. }) => stop.store(true, Ordering::Release),
        None => {}
    }
}

/// Гость играет через ретранслятор (старый хост или ретранслятор, NAT не пробился): статус и пинг до сервера
/// (TCP-рукопожатие с управляющим портом ретранслятора, раз в 20 с).
pub fn note_relay(relay_control: SocketAddr) {
    let relay_ms = Arc::new(AtomicU64::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    set_guest(Some(GuestState::Relay { relay_ms: Arc::clone(&relay_ms), stop: Arc::clone(&stop) }));
    let _ = thread::Builder::new().name("vorda-direct-ping".into()).spawn(move || {
        while !stop.load(Ordering::Acquire) {
            let started = Instant::now();
            if TcpStream::connect_timeout(&relay_control, Duration::from_secs(3)).is_ok() {
                relay_ms.store(started.elapsed().as_millis().max(1) as u64, Ordering::Release);
            }
            for _ in 0..40 {
                if stop.load(Ordering::Acquire) {
                    return;
                }
                thread::sleep(Duration::from_millis(500));
            }
        }
    });
}

/// Игра закрылась: прокси гостя и замеры больше не нужны.
pub fn game_exited() {
    set_guest(None);
}

/// Состояние для интерфейса (пати, оверлей): путь и пинг гостя, гости хоста напрямую.
/// guest: {path: "direct"|"relay", ms, relay_ms} | null; host: [{nick, path: "direct", ms}].
pub fn status() -> Value {
    let guest = match &*guest().lock().unwrap_or_else(PoisonError::into_inner) {
        Some(GuestState::Direct(link)) => {
            let relay_ms = link.relay_ms.load(Ordering::Acquire);
            if link.direct() {
                json!({ "path": "direct", "ms": link.connection.rtt().as_millis() as u64, "relay_ms": (relay_ms > 0).then_some(relay_ms), "handshake_ms": link.handshake_ms })
            } else {
                json!({ "path": "relay", "ms": (relay_ms > 0).then_some(relay_ms), "relay_ms": (relay_ms > 0).then_some(relay_ms), "lost": true })
            }
        }
        Some(GuestState::Relay { relay_ms, .. }) => {
            let ms = relay_ms.load(Ordering::Acquire);
            json!({ "path": "relay", "ms": (ms > 0).then_some(ms), "relay_ms": (ms > 0).then_some(ms) })
        }
        None => Value::Null,
    };
    let mut host = Vec::new();
    for shared in hosts().lock().unwrap_or_else(PoisonError::into_inner).iter().filter_map(std::sync::Weak::upgrade) {
        for peer in shared.peers().values() {
            if let Some(connection) = peer.connection.as_ref().filter(|c| c.close_reason().is_none()) {
                host.push(json!({ "nick": peer.nick, "path": "direct", "ms": connection.rtt().as_millis() as u64 }));
            }
        }
    }
    json!({ "guest": guest, "host": host })
}

/// Строка для журнала игры: как гость подключился.
pub fn describe_guest() -> String {
    let status = status();
    let guest = &status["guest"];
    match guest["path"].as_str() {
        Some("direct") => format!(
            "напрямую, пинг {} мс (до сервера VORDA {}, соединение за {} мс)",
            guest["ms"],
            guest["relay_ms"].as_u64().map_or("не мерили".to_string(), |ms| format!("{ms} мс")),
            guest["handshake_ms"]
        ),
        Some(_) => "через сервер VORDA".to_string(),
        None => "без VORDA Link".to_string(),
    }
}

#[cfg(test)]
mod tests;
