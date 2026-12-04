//! Соединения «Мира компании» с ретранслятором VORDA Link (deploy/link-company.cjs): строки JSON и, для пакетов,
//! байты сразу за строкой. Всё блокирующее, с таймаутами — живёт в своих потоках.

use crate::util::{self, Res};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, BufRead, BufReader, Read, Write},
    net::{Shutdown, SocketAddr, TcpStream},
    path::Path,
    time::{Duration, Instant},
};

const MAX_LINE: usize = 64 * 1024;
const OFFLINE: &str = "Нет связи с VORDA Link. Проверь интернет.";

pub struct Conn {
    stream: TcpStream,
    reader: BufReader<TcpStream>,
    partial: Vec<u8>,
    /// Сколько заняло соединение — оценка задержки до ретранслятора.
    pub connect_ms: u32,
}

impl Conn {
    pub fn open(address: SocketAddr, hello: &Value) -> Res<Self> {
        let started = Instant::now();
        let stream = TcpStream::connect_timeout(&address, Duration::from_secs(6)).map_err(|_| OFFLINE)?;
        let connect_ms = started.elapsed().as_millis().min(10_000) as u32;
        let _ = stream.set_nodelay(true);
        let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
        let reader = BufReader::with_capacity(256 * 1024, stream.try_clone().map_err(|_| OFFLINE)?);
        let mut conn = Self { stream, reader, partial: Vec::new(), connect_ms };
        conn.send(hello).map_err(|_| OFFLINE)?;
        Ok(conn)
    }

    pub fn send(&mut self, message: &Value) -> io::Result<()> {
        let mut bytes = serde_json::to_vec(message)?;
        bytes.push(b'\n');
        self.stream.write_all(&bytes)
    }

    /// Писатель для другого потока (score, in): одна строка — одна запись.
    pub fn writer(&self) -> io::Result<TcpStream> {
        self.stream.try_clone()
    }

    pub fn shutdown(&self) {
        let _ = self.stream.shutdown(Shutdown::Both);
    }

    /// Следующая строка; `Ok(None)` — за `wait` ничего не пришло (недочитанное хранится).
    pub fn next(&mut self, wait: Duration) -> io::Result<Option<Value>> {
        self.reader.get_ref().set_read_timeout(Some(wait.max(Duration::from_millis(10))))?;
        loop {
            let bytes = match self.reader.fill_buf() {
                Ok([]) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(bytes) => bytes,
                Err(e) if matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock) => return Ok(None),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            };
            let end = bytes.iter().position(|b| *b == b'\n');
            let size = end.map_or(bytes.len(), |at| at + 1);
            if self.partial.len() + size > MAX_LINE {
                return Err(io::ErrorKind::InvalidData.into());
            }
            self.partial.extend_from_slice(&bytes[..size]);
            self.reader.consume(size);
            if end.is_some() {
                let message = serde_json::from_slice(&self.partial);
                self.partial.clear();
                return message.map(Some).map_err(Into::into);
            }
        }
    }

    /// Первая строка ответа за `wait` (или ошибка).
    pub fn reply(&mut self, wait: Duration) -> Res<Value> {
        let until = Instant::now() + wait;
        while Instant::now() < until {
            if let Some(message) = self.next(Duration::from_millis(500)).map_err(|_| OFFLINE)? {
                return Ok(message);
            }
        }
        Err("VORDA Link не ответил.".into())
    }

    /// Ровно `len` байт пакета в файл; SHA-256 должен совпасть.
    pub fn body_to(&mut self, len: u64, sha: &str, file: &Path) -> Res<()> {
        self.reader.get_ref().set_read_timeout(Some(Duration::from_secs(60))).map_err(|_| OFFLINE)?;
        let mut out = HashWriter::new(File::create(file).map_err(|_| "Не удалось сохранить пакет мира.")?);
        let copied = io::copy(&mut (&mut self.reader).take(len), &mut out).map_err(|_| "Пакет мира не докачался.")?;
        let (_, digest) = out.finish().map_err(|_| "Не удалось сохранить пакет мира.")?;
        if copied != len || digest != sha {
            return Err("Пакет мира пришёл повреждённым.".into());
        }
        Ok(())
    }
}

/// Ошибка ретранслятора текстом для игрока.
pub fn error_text(reply: &Value) -> String {
    let text = reply.get("error").and_then(Value::as_str).map(|t| util::clean_text(t, 200)).unwrap_or_default();
    if text.is_empty() { "VORDA Link отказал.".into() } else { text }
}

/// Запрос с одним ответом (claim, worlds).
pub fn request(address: SocketAddr, hello: &Value) -> Res<Value> {
    let mut conn = Conn::open(address, hello)?;
    let reply = conn.reply(Duration::from_secs(10));
    conn.shutdown();
    reply
}

/// Пишет в файл и сразу считает SHA-256 и длину.
pub struct HashWriter<W: Write> {
    inner: W,
    hash: Sha256,
    pub len: u64,
}

impl<W: Write> HashWriter<W> {
    pub fn new(inner: W) -> Self {
        Self { inner, hash: Sha256::new(), len: 0 }
    }
    pub fn finish(mut self) -> io::Result<(W, String)> {
        self.inner.flush()?;
        let digest = self.hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        Ok((self.inner, digest))
    }
}

impl<W: Write> Write for HashWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.hash.update(&buf[..n]);
        self.len += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

pub struct Put {
    pub stored: bool,
    /// Скорость отдачи, кбит/с (для оценки ПК).
    pub kbps: u32,
}

/// Отправить пакет хоста. Ошибка — (код ретранслятора, текст): `stale` — мир ушёл к другому хосту, `gap` — номер.
#[allow(clippy::too_many_arguments)]
pub fn put(address: SocketAddr, ticket: &str, id: &str, epoch: u64, seq: u64, base: bool, file: &Path, len: u64, sha: &str) -> Result<Put, (String, String, Value)> {
    let fail = |text: &str| (String::from("offline"), text.to_string(), Value::Null);
    let hello = json!({ "t": "wput", "ticket": ticket, "world": { "id": id, "epoch": epoch }, "seq": seq,
        "kind": if base { "base" } else { "delta" }, "len": len, "sha": sha });
    let started = Instant::now();
    let mut conn = Conn::open(address, &hello).map_err(|e| fail(&e))?;
    let mut source = File::open(file).map_err(|_| fail("Пакет мира пропал."))?;
    // Ретранслятор может отказать сразу (stale, gap): ответ читается и при оборванной записи.
    let sent = io::copy(&mut source, &mut conn.stream);
    let reply = conn.reply(Duration::from_secs(60 + len / (64 * 1024)));
    conn.shutdown();
    let reply = match (reply, sent) {
        (Ok(reply), _) => reply,
        (Err(_), Err(_)) => return Err(fail("Пакет мира не ушёл: связь прервалась.")),
        (Err(e), Ok(_)) => return Err(fail(&e)),
    };
    if reply["t"] == "ok" {
        let secs = started.elapsed().as_secs_f64().max(0.05);
        return Ok(Put { stored: reply["stored"].as_bool().unwrap_or(false), kbps: ((len as f64 * 8.0 / 1000.0) / secs).min(1e7) as u32 });
    }
    let code = reply["code"].as_str().unwrap_or("error").to_string();
    Err((code, error_text(&reply), reply))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn put_sends_line_then_bytes_and_reads_the_verdict() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let relay = std::thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(socket.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let hello: Value = serde_json::from_str(&line).unwrap();
            let mut body = vec![0u8; hello["len"].as_u64().unwrap() as usize];
            reader.read_exact(&mut body).unwrap();
            (&socket).write_all(b"{\"t\":\"ok\",\"seq\":4,\"stored\":true}\n").unwrap();
            (hello, body)
        });
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("p.vwp");
        let mut w = HashWriter::new(File::create(&file).unwrap());
        w.write_all(b"pack bytes").unwrap();
        let len = w.len;
        let (_, sha) = w.finish().unwrap();
        let done = put(address, "t", &"a".repeat(32), 2, 4, false, &file, len, &sha).unwrap();
        assert!(done.stored);
        let (hello, body) = relay.join().unwrap();
        assert_eq!(hello["kind"], "delta");
        assert_eq!(hello["sha"], sha);
        assert_eq!(body, b"pack bytes");
    }
}
