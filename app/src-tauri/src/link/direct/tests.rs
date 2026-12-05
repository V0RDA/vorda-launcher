//! Тесты прямого пути: две стороны на локальной петле с ретранслятором-заглушкой, который говорит тем же протоколом,
//! что site/deploy/link-direct.cjs (у того свои тесты: tests/link-direct.test.mjs).

use super::*;
use crate::link::host::{RelaySession, RelayTicket};
use crate::util::Cancel;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;

/// Состояние гостя — одно на процесс (как в лаунчере: одна игра за раз), поэтому тесты с гостем идут по очереди.
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

fn framed(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    write_varint(body.len() as u32, &mut out);
    out.extend_from_slice(body);
    out
}

fn handshake(next: u32) -> Vec<u8> {
    let mut body = vec![0];
    write_varint(767, &mut body);
    write_varint(12, &mut body);
    body.extend_from_slice(b"playvorda.ru");
    body.extend_from_slice(&25690u16.to_be_bytes());
    write_varint(next, &mut body);
    framed(&body)
}

fn login(nick: &str) -> Vec<u8> {
    let mut body = vec![0];
    write_varint(nick.len() as u32, &mut body);
    body.extend_from_slice(nick.as_bytes());
    body.extend_from_slice(&[7u8; 16]);
    let mut out = handshake(2);
    out.extend(framed(&body));
    out
}

#[test]
fn reads_minecraft_hello_like_the_relay() {
    assert_eq!(hello(&[]), Hello::Wait);
    assert_eq!(hello(&[0xfe, 0x01]), Hello::Status);
    let mut status = handshake(1);
    status.extend_from_slice(&[1, 0]);
    assert_eq!(hello(&status), Hello::Status);
    assert_eq!(hello(&handshake(2)), Hello::Wait, "ник ещё не пришёл");
    let full = login("Kira_7");
    assert_eq!(hello(&full[..full.len() - 3]), Hello::Wait);
    assert_eq!(hello(&full), Hello::Login(Some("Kira_7".into())));
    assert_eq!(hello(&login("a b")), Hello::Login(None));
    assert_eq!(hello(&login("ab")), Hello::Login(None));
    assert_eq!(hello(&handshake(3)[..2]), Hello::Wait);
    // Как у ретранслятора (intent): «длина» из первого байта больше пришедшего — ждём; кадр не рукопожатия — Other.
    assert_eq!(hello(b"GET / HTTP/1.1\r\n\r\n"), Hello::Wait);
    assert_eq!(hello(&[6, 1, 0, 0, 0, 0, 0]), Hello::Other);
    assert_eq!(hello(&[0xff, 0xff, 0xff, 0xff, 0xff, 0xff]), Hello::Other);
    assert_eq!(hello(&handshake(9)), Hello::Other);
}

#[test]
fn friend_limit_is_shared_and_released() {
    let gate = Gate::new(2);
    let a = gate.enter().unwrap();
    let b = gate.enter().unwrap();
    assert!(gate.enter().is_none());
    drop(a);
    assert_eq!(gate.count(), 1);
    let c = gate.enter().unwrap();
    drop((b, c));
    assert_eq!(gate.count(), 0);
}

#[test]
fn relay_connections_take_a_place_only_for_a_login() {
    let gate = Gate::new(1);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    // «Ретранслятор» шлёт первые байты каждого соединения и держит соединения открытыми.
    let writer = thread::spawn(move || {
        let mut kept = Vec::new();
        for bytes in [login("Kira"), login("Olga"), b"ping".to_vec()] {
            let (mut s, _) = listener.accept().unwrap();
            s.write_all(&bytes).unwrap();
            kept.push(s);
        }
        kept
    });
    let mut first = TcpStream::connect(address).unwrap();
    let (bytes, slot) = gate_relay(&gate, &mut first).unwrap().unwrap();
    assert_eq!(bytes, login("Kira"));
    assert!(slot.is_some());
    let mut second = TcpStream::connect(address).unwrap();
    let full = gate_relay(&gate, &mut second).unwrap().unwrap_err();
    assert!(String::from_utf8_lossy(&full).contains("Мир полон"));
    drop(second);
    // Старый протокол / не Minecraft: байты проходят без счёта (решает ретранслятор), даже если их мало.
    let mut third = TcpStream::connect(address).unwrap();
    let started = Instant::now();
    let (bytes, slot) = gate_relay(&gate, &mut third).unwrap().unwrap();
    assert_eq!(bytes, b"ping");
    assert!(slot.is_none());
    assert!(started.elapsed() < Duration::from_secs(2));
    drop((first, third));
    drop(slot);
    assert_eq!(writer.join().unwrap().len(), 3);
}

#[test]
fn candidates_are_ipv4_with_port_only() {
    let message = json!({ "addr": "203.0.113.5:40000", "lan": ["192.168.1.5:40000", "203.0.113.5:40000", "[::1]:5", "0.0.0.0:5", "10.0.0.1:0", "x", 7, "10.0.0.2:1", "10.0.0.3:1", "10.0.0.4:1"] });
    let list: Vec<String> = candidates(&message).iter().map(ToString::to_string).collect();
    assert_eq!(list, ["203.0.113.5:40000", "192.168.1.5:40000"]);
    assert!(candidates(&json!({})).is_empty());
}

/// QUIC-сервер на петле с проверкой клиента по отпечатку; клиент проверяет сервер так же.
fn pinned_pair(server_pins: &str, client: &Identity, client_pins: &str, host: &Identity) -> bool {
    let rt = runtime().unwrap();
    let server_socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let server_address = server_socket.local_addr().unwrap();
    let guard = rt.enter();
    let server = Endpoint::new(
        quinn::EndpointConfig::default(),
        Some(server_config(host, server_pins).unwrap()),
        server_socket,
        Arc::new(quinn::TokioRuntime),
    )
    .unwrap();
    let client_endpoint = Endpoint::new(
        quinn::EndpointConfig::default(),
        None,
        UdpSocket::bind("127.0.0.1:0").unwrap(),
        Arc::new(quinn::TokioRuntime),
    )
    .unwrap();
    drop(guard);
    let config = client_config(client, client_pins).unwrap();
    rt.block_on(async move {
        let accept = tokio::spawn(async move {
            let incoming = server.accept().await?;
            let connection = incoming.await.ok()?;
            // Сервер дождётся первого потока: при отвергнутом сертификате клиента его не будет.
            let (_, mut recv) = connection.accept_bi().await.ok()?;
            let mut byte = [0u8; 1];
            recv.read_exact(&mut byte).await.ok()?;
            Some(byte[0])
        });
        let client_side = async {
            let connection = client_endpoint.connect_with(config, server_address, SERVER_NAME).ok()?.await.ok()?;
            let (mut send, _recv) = connection.open_bi().await.ok()?;
            send.write_all(&[STREAM_GAME]).await.ok()?;
            Some(connection)
        };
        let connection = tokio::time::timeout(Duration::from_secs(3), client_side).await.ok().flatten();
        let accepted = tokio::time::timeout(Duration::from_secs(3), accept).await.ok().and_then(Result::ok).flatten();
        drop(connection);
        accepted == Some(STREAM_GAME)
    })
}

#[test]
fn both_sides_check_certificates_by_fingerprint() {
    let host = Identity::new().unwrap();
    let guest = Identity::new().unwrap();
    let stranger = Identity::new().unwrap();
    assert_ne!(host.fp(), guest.fp());
    assert!(util::is_hex(host.fp(), 64));
    assert!(pinned_pair(guest.fp(), &guest, host.fp(), &host), "свои отпечатки — соединение есть");
    assert!(!pinned_pair(guest.fp(), &guest, stranger.fp(), &host), "гость ждал другого хоста — отказ");
    assert!(!pinned_pair(guest.fp(), &stranger, host.fp(), &host), "чужой клиент — хост не пускает");
}

// ------------------------------------------------------------------ ретранслятор-заглушка и мир

/// «Мир» хоста: эхо всех байтов, по потоку на соединение.
fn echo_game() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            thread::spawn(move || {
                let _ = stream.set_nodelay(true);
                let mut reader = stream.try_clone().unwrap();
                let mut writer = stream;
                let _ = io::copy(&mut reader, &mut writer);
            });
        }
    });
    port
}

struct Mock {
    control: SocketAddr,
    /// Порт мира на ретрансляторе (запасной путь): соединение отсюда идёт к миру хоста.
    world: SocketAddr,
    relayed: Arc<AtomicUsize>,
    finish: mpsc::Sender<()>,
    thread: thread::JoinHandle<Option<String>>,
}

fn send_line(stream: &mut TcpStream, message: Value) {
    let mut text = message.to_string();
    text.push('\n');
    stream.write_all(text.as_bytes()).unwrap();
}

fn read_json(reader: &mut BufReader<TcpStream>) -> Value {
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    serde_json::from_str(&line).unwrap()
}

/// Ретранслятор: хост (ждёт `"direct":1`), гость с полем direct, встреча по UDP. `host_seen` — подменить адрес хоста в
/// «punch» (симуляция NAT, через который пакеты гостя не проходят). Поток возвращает ник из «peer».
fn mock_relay(game_port: u16, host_seen: Option<SocketAddr>, nick: &'static str, offer_direct: bool) -> Mock {
    let control = TcpListener::bind("127.0.0.1:0").unwrap();
    let control_address = control.local_addr().unwrap();
    let world = TcpListener::bind("127.0.0.1:0").unwrap();
    let world_address = world.local_addr().unwrap();
    let relayed = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&relayed);
    thread::spawn(move || {
        for player in world.incoming().flatten() {
            counter.fetch_add(1, Ordering::SeqCst);
            thread::spawn(move || {
                let game = TcpStream::connect(("127.0.0.1", game_port)).unwrap();
                let (mut a, mut b) = (player.try_clone().unwrap(), game.try_clone().unwrap());
                let up = thread::spawn(move || {
                    let _ = io::copy(&mut a, &mut b);
                    let _ = b.shutdown(std::net::Shutdown::Write);
                });
                let (mut c, mut d) = (game, player);
                let _ = io::copy(&mut c, &mut d);
                let _ = d.shutdown(std::net::Shutdown::Both);
                let _ = up.join();
            });
        }
    });
    let (finish, done) = mpsc::channel::<()>();
    let thread = thread::spawn(move || {
        let (mut host, _) = control.accept().unwrap();
        let mut host_reader = BufReader::new(host.try_clone().unwrap());
        let hello = read_json(&mut host_reader);
        assert_eq!(hello["t"], "host");
        assert_eq!(hello["direct"], 1, "новый лаунчер объявляет прямой путь");
        send_line(&mut host, json!({ "t": "ready", "port": 25690 }));
        let (mut guest, _) = control.accept().unwrap();
        let mut guest_reader = BufReader::new(guest.try_clone().unwrap());
        let request = read_json(&mut guest_reader);
        assert_eq!(request["t"], "guest");
        let guest_fp = request["direct"]["fp"].as_str().unwrap().to_string();
        assert!(util::is_hex(&guest_fp, 64));
        if !offer_direct {
            // Старый ретранслятор: поле direct не знает.
            send_line(&mut guest, json!({ "t": "ok", "port": 25690 }));
            let _ = done.recv_timeout(Duration::from_secs(30));
            return None;
        }
        let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
        let udp_port = udp.local_addr().unwrap().port();
        let id = "c".repeat(24);
        send_line(&mut guest, json!({ "t": "ok", "port": 25690, "direct": { "id": id, "udp": udp_port } }));
        send_line(&mut host, json!({ "t": "peer", "id": id, "fp": guest_fp, "nick": nick, "udp": udp_port }));
        let answer = read_json(&mut host_reader);
        assert_eq!(answer["t"], "peer");
        assert_eq!(answer["id"], id.as_str());
        let host_fp = answer["fp"].as_str().unwrap().to_string();
        let (mut host_udp, mut guest_udp) = (None, None);
        udp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut buffer = [0u8; 128];
        while host_udp.is_none() || guest_udp.is_none() {
            let (size, from) = udp.recv_from(&mut buffer).unwrap();
            let text = std::str::from_utf8(&buffer[..size]).unwrap().to_string();
            let role = text.strip_prefix(&format!("VDR1 {id} ")).unwrap();
            udp.send_to(format!("VDR1 ok {id} {from}").as_bytes(), from).unwrap();
            if role == "h" {
                host_udp = Some(from);
            } else {
                guest_udp = Some(from);
            }
        }
        let shown_host = host_seen.unwrap_or(host_udp.unwrap());
        send_line(&mut guest, json!({ "t": "punch", "id": id, "addr": shown_host.to_string(), "fp": host_fp, "lan": [] }));
        send_line(&mut host, json!({ "t": "punch", "id": id, "addr": guest_udp.unwrap().to_string(), "lan": [] }));
        drop(guest);
        let _ = done.recv_timeout(Duration::from_secs(60));
        drop(host);
        Some(nick.to_string())
    });
    Mock { control: control_address, world: world_address, relayed, finish, thread }
}

fn host_ticket(friends: u8) -> RelayTicket {
    let expires = util::time_ms() + 60_000;
    RelayTicket::parse(&json!({ "host": "playvorda.ru", "port": 25600, "ticket": format!("test.{expires}.f{friends}.{}", "0".repeat(64)) }))
        .unwrap()
}

/// Minecraft гостя: подключиться, войти под ником, прочитать ответ (эхо мира или пакет отказа).
fn play(address: SocketAddr, nick: &str) -> (TcpStream, Vec<u8>) {
    let mut stream = TcpStream::connect(address).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let hello = login(nick);
    stream.write_all(&hello).unwrap();
    let mut answer = vec![0u8; hello.len()];
    let mut got = 0;
    while got < answer.len() {
        match stream.read(&mut answer[got..]) {
            Ok(0) | Err(_) => break,
            Ok(n) => got += n,
        }
    }
    answer.truncate(got);
    // Не эхо — значит пакет отказа: дочитать его целиком (сторона закрывает соединение).
    if answer != hello {
        let mut rest = Vec::new();
        let _ = stream.read_to_end(&mut rest);
        answer.extend(rest);
    }
    (stream, answer)
}

fn wait_for(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let until = Instant::now() + limit;
    while Instant::now() < until {
        if done() {
            return true;
        }
        thread::sleep(Duration::from_millis(50));
    }
    done()
}

#[test]
fn host_and_guest_play_directly_and_fall_back_to_the_relay() {
    let _serial = serial();
    let game = echo_game();
    let mock = mock_relay(game, None, "Kira", true);
    let session = RelaySession::connect(host_ticket(1), game, Some(mock.control), &Cancel::new(), |_| {}).unwrap();
    let started = Instant::now();
    let (target, pending) =
        crate::link::join::guest_exchange_direct(mock.control, "g2.host.guest.Kira.1.x", Duration::from_secs(3), |_| mock.world)
            .unwrap();
    assert_eq!(target.address(), "playvorda.ru:25690");
    let local = pending.expect("ретранслятор предложил прямой путь").wait().expect("напрямую на петле выходит");
    assert!(started.elapsed() < WINDOW + Duration::from_millis(500));
    assert!(local.ip().is_loopback());

    // Вход под ником из тикета: мир отвечает (эхо), ретранслятор не участвует.
    let (kira, answer) = play(local, "Kira");
    assert_eq!(answer, login("Kira"));
    assert_eq!(mock.relayed.load(Ordering::SeqCst), 0, "игра шла не через ретранслятор");
    let now = status();
    assert_eq!(now["guest"]["path"], "direct");
    assert!(now["guest"]["ms"].as_u64().is_some());
    assert!(now["host"].as_array().unwrap().iter().any(|h| h["nick"] == "Kira" && h["path"] == "direct"));

    // Пинг списка серверов проходит; чужой ник — отказ; лимит (f1) общий — второй вход «Мир полон».
    let mut ping = TcpStream::connect(local).unwrap();
    ping.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut status_hello = handshake(1);
    status_hello.extend_from_slice(&[1, 0]);
    ping.write_all(&status_hello).unwrap();
    let mut echoed = vec![0u8; status_hello.len()];
    ping.read_exact(&mut echoed).unwrap();
    assert_eq!(echoed, status_hello);
    drop(ping);
    let (_, refused) = play(local, "Mallory");
    assert!(String::from_utf8_lossy(&refused).contains("только друзьям"), "{:?}", String::from_utf8_lossy(&refused));
    let (_, full) = play(local, "Kira");
    assert!(String::from_utf8_lossy(&full).contains("Мир полон"));
    drop(kira);

    // Хост закрыл мир (прямое соединение пропало) — новые соединения игры идут через ретранслятор, молча.
    drop(session);
    assert!(wait_for(Duration::from_secs(5), || status()["guest"]["path"] == "relay"));
    let (_, again) = play(local, "Kira");
    assert_eq!(again, login("Kira"));
    assert_eq!(mock.relayed.load(Ordering::SeqCst), 1);

    game_exited();
    assert!(status()["guest"].is_null());
    let _ = mock.finish.send(());
    assert_eq!(mock.thread.join().unwrap().as_deref(), Some("Kira"));
}

#[test]
fn nat_that_drops_guest_packets_falls_back_to_the_relay_in_time() {
    let _serial = serial();
    let game = echo_game();
    // Симметричный NAT хоста: ретранслятор видит один внешний адрес, а пакеты гостя туда не доходят
    // (сокет-«чёрная дыра»: принимает и молчит).
    let blackhole = UdpSocket::bind("127.0.0.1:0").unwrap();
    let mock = mock_relay(game, Some(blackhole.local_addr().unwrap()), "Olga", true);
    let session = RelaySession::connect(host_ticket(2), game, Some(mock.control), &Cancel::new(), |_| {}).unwrap();
    let started = Instant::now();
    let (_, pending) =
        crate::link::join::guest_exchange_direct(mock.control, "g2.host.guest.Olga.1.x", Duration::from_secs(3), |_| mock.world)
            .unwrap();
    let local = pending.unwrap().wait();
    let waited = started.elapsed();
    assert!(local.is_none(), "напрямую не вышло");
    assert!(waited >= Duration::from_millis(2500) && waited < Duration::from_millis(4000), "{waited:?}");
    assert_eq!(status()["guest"]["path"], "relay");
    // Игра идёт на адрес ретранслятора, как раньше.
    let (_, answer) = play(mock.world, "Olga");
    assert_eq!(answer, login("Olga"));
    game_exited();
    drop(session);
    let _ = mock.finish.send(());
    mock.thread.join().unwrap();
}

#[test]
fn old_relay_without_direct_keeps_the_old_path() {
    let _serial = serial();
    let game = echo_game();
    let mock = mock_relay(game, None, "Ivan", false);
    let session = RelaySession::connect(host_ticket(2), game, Some(mock.control), &Cancel::new(), |_| {}).unwrap();
    let (target, pending) =
        crate::link::join::guest_exchange_direct(mock.control, "g.host.guest.1.x", Duration::from_secs(3), |_| mock.world).unwrap();
    assert_eq!(target.port(), 25690);
    assert!(pending.is_none());
    assert_eq!(status()["guest"]["path"], "relay");
    game_exited();
    drop(session);
    let _ = mock.finish.send(());
    mock.thread.join().unwrap();
}

/// Замер на петле: круг 64 байт через прямой QUIC-туннель против TCP-ретранслятора (лишний узел и два TCP-плеча).
/// На петле сеть «бесплатна» — замер показывает накладные расходы туннеля; выигрыш в жизни — от геометрии маршрута
/// (см. docs/handoff/link-direct.md). Запуск: cargo test --lib link::direct -- --ignored --nocapture
#[test]
#[ignore]
fn measure_loopback_latency_direct_vs_relay() {
    let _serial = serial();
    let game = echo_game();
    let mock = mock_relay(game, None, "Kira", true);
    let session = RelaySession::connect(host_ticket(2), game, Some(mock.control), &Cancel::new(), |_| {}).unwrap();
    let (_, pending) =
        crate::link::join::guest_exchange_direct(mock.control, "g2.host.guest.Kira.1.x", Duration::from_secs(3), |_| mock.world)
            .unwrap();
    let local = pending.unwrap().wait().unwrap();
    let rounds = |address: SocketAddr| -> Vec<f64> {
        let (mut stream, _) = play(address, "Kira");
        stream.set_nodelay(true).unwrap();
        let message = [42u8; 64];
        let mut back = [0u8; 64];
        let mut times = Vec::new();
        for _ in 0..300 {
            let started = Instant::now();
            stream.write_all(&message).unwrap();
            stream.read_exact(&mut back).unwrap();
            times.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        times.sort_by(f64::total_cmp);
        times
    };
    let direct = rounds(local);
    let relay = rounds(mock.world);
    let p = |t: &[f64], q: f64| t[((t.len() - 1) as f64 * q) as usize];
    println!(
        "петля, 300 кругов по 64 байта: напрямую (QUIC) медиана {:.3} мс, p95 {:.3} мс; через ретранслятор (TCP) медиана {:.3} мс, p95 {:.3} мс",
        p(&direct, 0.5),
        p(&direct, 0.95),
        p(&relay, 0.5),
        p(&relay, 0.95)
    );
    game_exited();
    drop(session);
    let _ = mock.finish.send(());
    mock.thread.join().unwrap();
}
