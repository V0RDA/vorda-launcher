//! Кэш разбора JAR на диске сборки: `.vorda/studio-recipes-cache/<хэш имени>.bin` — что Студии нужно из мода
//! (`scan::Extract`: имена моделей и текстур, тексты рецептов, тегов, добычи, генерации мира, языков), сжато.
//! Ключ — имя, размер и время изменения JAR, схема кэша и «старая ли версия игры». Поменялся мод — перечитывается
//! только он; файлы удалённых модов стираются после чтения сборки. Битый или чужой файл кэша — просто читаем JAR.
use super::scan::{self, Extract};
use crate::util;
use std::collections::HashSet;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub const DIR: &str = ".vorda/studio-recipes-cache";
const MAGIC: &[u8; 4] = b"VSRC";
const SCHEMA: u32 = 1;
/// Больше этого распакованного не читаем (у самых больших модов — десятки МБ текста)
const MAX: u64 = 512 << 20;

/// Ключ кэша JAR; None — файл не прочитать (тогда без кэша).
pub fn key(jar: &Path, legacy: bool) -> Option<String> {
    let m = fs::metadata(jar).ok()?;
    let t = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some(format!("{SCHEMA}|{}|{}|{}|{}.{}", legacy as u8, jar.file_name()?.to_string_lossy(), m.len(), t.as_secs(), t.subsec_nanos()))
}

fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

pub fn file_of(dir: &Path, jar: &Path) -> PathBuf {
    let name = jar.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    dir.join(DIR).join(format!("{:016x}.bin", fnv(&name)))
}

/// Разобранный JAR: из кэша (второе открытие — JAR не открывается) или чтением с записью в кэш. `.1` — из кэша ли.
pub fn load(dir: &Path, jar: &Path, legacy: bool) -> (Extract, bool) {
    let Some(k) = key(jar, legacy) else {
        return (scan::extract(jar, true, legacy, &|_| false), false);
    };
    let f = file_of(dir, jar);
    if let Some(x) = read(&f, &k) {
        return (x, true);
    }
    let x = scan::extract(jar, true, legacy, &|_| false);
    if !x.failed {
        // антивирус мог держать файл — битый результат не запоминаем
        let _ = write(&f, &k, &x);
    }
    (x, false)
}

/// Убрать файлы кэша модов, которых в сборке больше нет.
pub fn prune(dir: &Path, keep: &HashSet<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir.join(DIR)) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "bin") && !keep.contains(&p) {
            let _ = fs::remove_file(&p);
        }
    }
}

fn put(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

pub fn encode(key: &str, x: &Extract) -> Vec<u8> {
    let mut raw = Vec::with_capacity(x.files.iter().map(|f| f.0.len() + f.1.len() + 8).sum::<usize>() + x.notes.len() * 48 + 64);
    raw.extend_from_slice(MAGIC);
    put(&mut raw, key);
    raw.push(x.failed as u8);
    raw.extend_from_slice(&(x.notes.len() as u32).to_le_bytes());
    for n in &x.notes {
        put(&mut raw, n);
    }
    raw.extend_from_slice(&(x.files.len() as u32).to_le_bytes());
    for (n, t) in &x.files {
        put(&mut raw, n);
        put(&mut raw, t);
    }
    let mut z = flate2::write::DeflateEncoder::new(Vec::with_capacity(raw.len() / 6), flate2::Compression::fast());
    let _ = z.write_all(&raw);
    z.finish().unwrap_or_default()
}

pub fn decode(bytes: &[u8], key: &str) -> Option<Extract> {
    let mut raw = Vec::new();
    flate2::read::DeflateDecoder::new(bytes).take(MAX).read_to_end(&mut raw).ok()?;
    let mut c = Cur { b: &raw, i: 0 };
    if c.take(4)? != MAGIC || c.str()? != key {
        return None;
    }
    let failed = c.take(1)?[0] != 0;
    let n = c.u32()? as usize;
    let mut notes = Vec::with_capacity(n.min(1 << 20));
    for _ in 0..n {
        notes.push(c.str()?);
    }
    let n = c.u32()? as usize;
    let mut files = Vec::with_capacity(n.min(1 << 20));
    for _ in 0..n {
        files.push((c.str()?, c.str()?));
    }
    (c.i == raw.len()).then_some(Extract { notes, files, failed })
}

fn write(path: &Path, key: &str, x: &Extract) -> util::Res<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    util::atomic_write(path, &encode(key, x))
}

fn read(path: &Path, key: &str) -> Option<Extract> {
    decode(&fs::read(path).ok()?, key)
}

struct Cur<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Cur<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.i..self.i.checked_add(n)?)?;
        self.i += n;
        Some(s)
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn str(&mut self) -> Option<String> {
        let n = self.u32()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).ok()
    }
}
