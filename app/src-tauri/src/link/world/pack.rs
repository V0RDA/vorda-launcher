//! Пакет «Мира компании»: весь мир (base) или изменения с прошлого пакета (delta). Хост собирает пакет раз в
//! 10–20 с, ретранслятор отдаёт его преемнику и кладёт в журнал (deploy/link-company.cjs; для него это просто байты).
//!
//! Формат (после gzip): `VWP1`, вид (1 base, 2 delta), seq (u64), записи, 0.
//!   1 файл целиком: путь, mtime (мс), длина (u64), байты      2 файл удалён: путь
//!   3 чанк региона: путь, номер 0…1023, отметка, сжатие, длина (u32), байты      4 чанк удалён: путь, номер
//! Числа — big-endian, путь — u16 + UTF-8 с «/». Чанки одного региона идут подряд: получатель переписывает регион
//! один раз (без дыр) и атомарно (временный файл → rename).

use super::region::{self, Chunk, Header};
use crate::util::{self, Res};
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const MAGIC: &[u8; 4] = b"VWP1";
const MAX_FILE: u64 = 256 * 1024 * 1024;
const MAX_CHUNK: u32 = 2 * 1024 * 1024;
const MAX_FILES: usize = 200_000;
const MAX_DEPTH: usize = 10;
/// Свой файл каждого ПК — не синхронизируется.
pub const MARKER: &str = "vorda-company.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Base,
    Delta,
}

/// Что уже отправлено с этого ПК: у файла — (длина, mtime мс), у региона — подписи 1024 чанков.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Signatures {
    pub files: BTreeMap<String, (u64, u64)>,
    pub regions: BTreeMap<String, Vec<u64>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub files: usize,
    pub chunks: usize,
    pub deleted: usize,
    /// Байт мира в пакете (до gzip пакета).
    pub bytes: u64,
}

impl Stats {
    pub fn is_empty(&self) -> bool {
        self.files == 0 && self.chunks == 0 && self.deleted == 0
    }
}

/// Не синхронизируются: замок игры, резервные копии игры, временные файлы, свой маркер.
fn skipped(name: &str) -> bool {
    name == "session.lock" || name == MARKER || name.ends_with(".tmp") || name.ends_with("_old") || name.starts_with(".vwp")
}

fn ms(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Все файлы мира: относительный путь с «/» → полный путь. Ссылки и чужие типы файлов пропускаются.
fn walk(world: &Path) -> Res<Vec<(String, PathBuf)>> {
    let mut out = Vec::new();
    let mut stack = vec![(world.to_path_buf(), String::new(), 0usize)];
    while let Some((dir, prefix, depth)) = stack.pop() {
        let entries = fs::read_dir(&dir).map_err(|_| "Папка мира недоступна.")?;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if skipped(&name) || !util::valid_file_name(&name) {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(entry.path()) else { continue };
            if util::is_link(&meta) {
                continue;
            }
            let rel = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
            if meta.is_dir() && depth < MAX_DEPTH {
                stack.push((entry.path(), rel, depth + 1));
            } else if meta.is_file() {
                out.push((rel, entry.path()));
                if out.len() > MAX_FILES {
                    return Err("В мире слишком много файлов для «Мира компании».".into());
                }
            }
        }
    }
    out.sort();
    Ok(out)
}

struct Out<W: Write> {
    w: GzEncoder<BufWriter<W>>,
    stats: Stats,
}

impl<W: Write> Out<W> {
    fn path(&mut self, op: u8, path: &str) -> io::Result<()> {
        self.w.write_all(&[op])?;
        self.w.write_all(&(path.len() as u16).to_be_bytes())?;
        self.w.write_all(path.as_bytes())
    }
    fn file(&mut self, path: &str, mtime: u64, data: &[u8]) -> io::Result<()> {
        self.path(1, path)?;
        self.w.write_all(&mtime.to_be_bytes())?;
        self.w.write_all(&(data.len() as u64).to_be_bytes())?;
        self.w.write_all(data)?;
        self.stats.files += 1;
        self.stats.bytes += data.len() as u64;
        Ok(())
    }
    fn chunk(&mut self, path: &str, index: usize, stamp: u32, kind: u8, data: &[u8]) -> io::Result<()> {
        self.path(3, path)?;
        self.w.write_all(&(index as u16).to_be_bytes())?;
        self.w.write_all(&stamp.to_be_bytes())?;
        self.w.write_all(&[kind])?;
        self.w.write_all(&(data.len() as u32).to_be_bytes())?;
        self.w.write_all(data)?;
        self.stats.chunks += 1;
        self.stats.bytes += data.len() as u64;
        Ok(())
    }
    fn deleted(&mut self, op: u8, path: &str, index: Option<usize>) -> io::Result<()> {
        self.path(op, path)?;
        if let Some(index) = index {
            self.w.write_all(&(index as u16).to_be_bytes())?;
        }
        self.stats.deleted += 1;
        Ok(())
    }
}

/// Собрать пакет в `out`. `previous` — подписи прошлого пакета (None — весь мир, base). Возвращает подписи для
/// следующего раза: их надо сохранить, только когда ретранслятор принял пакет (иначе изменения уйдут повторно).
pub fn build<W: Write>(world: &Path, previous: Option<&Signatures>, seq: u64, out: W, now: SystemTime) -> Res<(Signatures, Stats)> {
    const WRITE: &str = "Не удалось записать пакет мира.";
    let kind = if previous.is_some() { Kind::Delta } else { Kind::Base };
    let empty = Signatures::default();
    let prev = previous.unwrap_or(&empty);
    let now_ms = ms(now);
    let now_s = (now_ms / 1000) as u32;
    let mut out = Out { w: GzEncoder::new(BufWriter::new(out), Compression::fast()), stats: Stats::default() };
    out.w.write_all(MAGIC).map_err(|_| WRITE)?;
    out.w.write_all(&[if kind == Kind::Base { 1 } else { 2 }]).map_err(|_| WRITE)?;
    out.w.write_all(&seq.to_be_bytes()).map_err(|_| WRITE)?;
    let mut next = Signatures::default();
    for (rel, path) in walk(world)? {
        if rel.ends_with(".mca") {
            region_entries(&mut out, &rel, &path, prev.regions.get(&rel), &mut next, now_s).map_err(|_| WRITE)?;
            continue;
        }
        let Ok(meta) = fs::metadata(&path) else { continue };
        if meta.len() > MAX_FILE {
            continue;
        }
        let mtime = meta.modified().map(ms).unwrap_or(0);
        let sig = (meta.len(), mtime);
        // Только что изменённый файл мог дописываться: отправим и в следующий раз (подпись с mtime 0 не совпадёт).
        let settled = if now_ms.saturating_sub(mtime) < 2000 { (meta.len(), 0) } else { sig };
        if prev.files.get(&rel) == Some(&sig) {
            next.files.insert(rel, sig);
            continue;
        }
        let Ok(data) = fs::read(&path) else { continue };
        out.file(&rel, mtime, &data).map_err(|_| WRITE)?;
        next.files.insert(rel, settled);
    }
    for rel in prev.files.keys().filter(|rel| !next.files.contains_key(*rel)) {
        out.deleted(2, rel, None).map_err(|_| WRITE)?;
    }
    for rel in prev.regions.keys().filter(|rel| !next.regions.contains_key(*rel)) {
        out.deleted(2, rel, None).map_err(|_| WRITE)?;
    }
    out.w.write_all(&[0]).map_err(|_| WRITE)?;
    out.w.finish().and_then(|mut w| w.flush()).map_err(|_| WRITE)?;
    Ok((next, out.stats))
}

fn region_entries<W: Write>(out: &mut Out<W>, rel: &str, path: &Path, prev: Option<&Vec<u64>>, next: &mut Signatures, now_s: u32) -> io::Result<()> {
    let Ok(mut file) = File::open(path) else { return Ok(()) };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let mut head = vec![0u8; 2 * region::SECTOR];
    if len < head.len() as u64 || file.read_exact(&mut head).is_err() {
        // Пустой регион игра создаёт заранее; в нём нет чанков.
        if let Some(prev) = prev {
            next.regions.insert(rel.into(), prev.clone());
        }
        return Ok(());
    }
    let Some(header) = Header::parse(&head) else { return Ok(()) };
    let mut sigs = vec![0u64; region::CHUNKS];
    for (i, sig) in sigs.iter_mut().enumerate() {
        let now = header.signature(i);
        let was = prev.map_or(0, |p| p.get(i).copied().unwrap_or(0));
        if now == 0 {
            if was != 0 {
                out.deleted(4, rel, Some(i))?;
            }
            continue;
        }
        if now == was {
            *sig = now;
            continue;
        }
        match region::read_chunk(&mut file, header.locations[i], len) {
            Some((kind, data)) => {
                out.chunk(rel, i, header.stamps[i], kind, &data)?;
                // Записан в эту же секунду — мог измениться ещё раз с той же отметкой: проверим снова.
                *sig = if header.stamps[i] >= now_s.saturating_sub(1) { 0 } else { now };
            }
            // Чанк переписывается прямо сейчас — прежняя подпись, возьмём в следующий раз.
            None => *sig = was,
        }
    }
    next.regions.insert(rel.into(), sigs);
    Ok(())
}

/// Подписи мира без чтения данных (заголовки регионов и размеры файлов) — точка отсчёта у нового хоста: копия
/// только что догнана по журналу, слать её заново не нужно.
pub fn scan(world: &Path, now: SystemTime) -> Res<Signatures> {
    let now_ms = ms(now);
    let now_s = (now_ms / 1000) as u32;
    let mut sigs = Signatures::default();
    for (rel, path) in walk(world)? {
        if rel.ends_with(".mca") {
            let mut head = vec![0u8; 2 * region::SECTOR];
            let Ok(mut file) = File::open(&path) else { continue };
            if file.read_exact(&mut head).is_err() {
                continue;
            }
            let Some(header) = Header::parse(&head) else { continue };
            let list = (0..region::CHUNKS)
                .map(|i| if header.stamps[i] >= now_s.saturating_sub(1) { 0 } else { header.signature(i) })
                .collect();
            sigs.regions.insert(rel, list);
        } else if let Ok(meta) = fs::metadata(&path) {
            let mtime = meta.modified().map(ms).unwrap_or(0);
            sigs.files.insert(rel, (meta.len(), if now_ms.saturating_sub(mtime) < 2000 { 0 } else { mtime }));
        }
    }
    Ok(sigs)
}

// ------------------------------------------------------------------ приём

struct In<R: Read> {
    r: R,
}

impl<R: Read> In<R> {
    fn arr<const N: usize>(&mut self) -> Res<[u8; N]> {
        let mut b = [0u8; N];
        self.r.read_exact(&mut b).map_err(|_| "Пакет мира обрывается.")?;
        Ok(b)
    }
    fn bytes(&mut self, n: u64) -> Res<Vec<u8>> {
        let mut out = Vec::with_capacity(n.min(16 * 1024 * 1024) as usize);
        (&mut self.r).take(n).read_to_end(&mut out).map_err(|_| "Пакет мира обрывается.")?;
        if out.len() as u64 != n {
            return Err("Пакет мира обрывается.".into());
        }
        Ok(out)
    }
    fn path(&mut self) -> Res<(String, PathBuf)> {
        let n = u16::from_be_bytes(self.arr()?) as u64;
        let text = String::from_utf8(self.bytes(n)?).map_err(|_| "Неверный путь в пакете мира.")?;
        let name = text.rsplit('/').next().unwrap_or_default();
        let path = util::safe_relative(&text)
            .filter(|p| p.components().count() <= MAX_DEPTH + 1 && !skipped(name))
            .ok_or("Неверный путь в пакете мира.")?;
        Ok((text, path))
    }
}

/// Одна запись пакета.
enum Entry {
    File { path: PathBuf, mtime: u64, data: Vec<u8> },
    Gone { path: PathBuf },
    Chunk { rel: String, path: PathBuf, index: usize, chunk: Option<Chunk> },
}

fn next_entry<R: Read>(input: &mut In<R>) -> Res<Option<Entry>> {
    let [op] = input.arr()?;
    Ok(Some(match op {
        0 => return Ok(None),
        1 => {
            let (_, path) = input.path()?;
            let mtime = u64::from_be_bytes(input.arr()?);
            let len = u64::from_be_bytes(input.arr()?);
            if len > MAX_FILE {
                return Err("В пакете мира слишком большой файл.".into());
            }
            Entry::File { path, mtime, data: input.bytes(len)? }
        }
        2 => Entry::Gone { path: input.path()?.1 },
        3 | 4 => {
            let (rel, path) = input.path()?;
            if !rel.ends_with(".mca") {
                return Err("Неверный регион в пакете мира.".into());
            }
            let index = u16::from_be_bytes(input.arr()?) as usize;
            if index >= region::CHUNKS {
                return Err("Неверный чанк в пакете мира.".into());
            }
            let chunk = if op == 3 {
                let stamp = u32::from_be_bytes(input.arr()?);
                let [kind] = input.arr()?;
                let len = u32::from_be_bytes(input.arr()?);
                if len > MAX_CHUNK {
                    return Err("В пакете мира слишком большой чанк.".into());
                }
                Some(Chunk { stamp, kind, data: input.bytes(u64::from(len))? })
            } else {
                None
            };
            Entry::Chunk { rel, path, index, chunk }
        }
        _ => return Err("Пакет мира повреждён.".into()),
    }))
}

/// Заголовок пакета: вид и номер.
pub fn header<R: Read>(reader: R) -> Res<(Kind, u64)> {
    let mut input = In { r: GzDecoder::new(reader) };
    read_header(&mut input)
}

fn read_header<R: Read>(input: &mut In<R>) -> Res<(Kind, u64)> {
    if &input.arr::<4>()? != MAGIC {
        return Err("Это не пакет мира VORDA.".into());
    }
    let kind = match input.arr::<1>()? {
        [1] => Kind::Base,
        [2] => Kind::Delta,
        _ => return Err("Пакет мира повреждён.".into()),
    };
    Ok((kind, u64::from_be_bytes(input.arr()?)))
}

/// Применить пакет к копии мира. Весь мир (base) собирается рядом и подменяет папку целиком; изменения (delta)
/// пишутся на месте, каждый файл — атомарно.
pub fn apply<R: Read>(reader: R, world: &Path) -> Res<(Kind, u64, Stats)> {
    let mut input = In { r: GzDecoder::new(BufReader::new(reader)) };
    let (kind, seq) = read_header(&mut input)?;
    let target = if kind == Kind::Base { staging(world, "incoming")? } else { world.to_path_buf() };
    fs::create_dir_all(&target).map_err(|_| "Не удалось создать папку мира.")?;
    let mut stats = Stats::default();
    let mut region: Option<(String, PathBuf, Vec<(usize, Option<Chunk>)>)> = None;
    let flush = |region: &mut Option<(String, PathBuf, Vec<(usize, Option<Chunk>)>)>| -> Res<()> {
        let Some((_, path, ops)) = region.take() else { return Ok(()) };
        let full = target.join(&path);
        let mut chunks = match fs::read(&full) {
            Ok(bytes) => region::parse(&bytes),
            Err(_) => vec![None; region::CHUNKS],
        };
        for (index, chunk) in ops {
            chunks[index] = chunk;
        }
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).map_err(|_| "Не удалось создать папку мира.")?;
        }
        util::atomic_write(&full, &region::write(&chunks))
    };
    while let Some(entry) = next_entry(&mut input)? {
        match entry {
            Entry::Chunk { rel, path, index, chunk } => {
                if region.as_ref().is_some_and(|(r, ..)| *r != rel) {
                    flush(&mut region)?;
                }
                if let Some(c) = &chunk {
                    stats.chunks += 1;
                    stats.bytes += c.data.len() as u64;
                } else {
                    stats.deleted += 1;
                }
                region.get_or_insert_with(|| (rel, path, Vec::new())).2.push((index, chunk));
            }
            Entry::File { path, mtime, data } => {
                flush(&mut region)?;
                let full = target.join(&path);
                util::atomic_write(&full, &data)?;
                if let Ok(file) = File::options().write(true).open(&full) {
                    let _ = file.set_modified(UNIX_EPOCH + Duration::from_millis(mtime));
                }
                stats.files += 1;
                stats.bytes += data.len() as u64;
            }
            Entry::Gone { path } => {
                flush(&mut region)?;
                let full = target.join(&path);
                if fs::symlink_metadata(&full).is_ok_and(|m| m.is_file()) {
                    let _ = fs::remove_file(&full);
                }
                stats.deleted += 1;
            }
        }
    }
    flush(&mut region)?;
    if kind == Kind::Base {
        swap_in(world, &target)?;
    }
    Ok((kind, seq, stats))
}

/// Папка рядом с миром для сборки и подмены.
fn staging(world: &Path, what: &str) -> Res<PathBuf> {
    let name = world.file_name().ok_or("Неверная папка мира.")?.to_string_lossy();
    let dir = world.with_file_name(format!(".vwp-{what}-{name}"));
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|_| "Не удалось очистить временную папку мира.")?;
    }
    Ok(dir)
}

/// Новый мир на место старого: старый — в сторону, новый — на его имя, старый удаляется. Свой маркер остаётся.
fn swap_in(world: &Path, incoming: &Path) -> Res<()> {
    if let Ok(marker) = fs::read(world.join(MARKER)) {
        let _ = util::atomic_write(&incoming.join(MARKER), &marker);
    }
    if world.exists() {
        let old = staging(world, "old")?;
        fs::rename(world, &old).map_err(|_| "Папка мира занята (открыта в игре?).")?;
        if let Err(e) = fs::rename(incoming, world) {
            let _ = fs::rename(&old, world);
            return Err(format!("Не удалось подменить мир ({e})."));
        }
        let _ = fs::remove_dir_all(&old);
    } else {
        fs::rename(incoming, world).map_err(|_| "Не удалось сохранить мир.")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::world::region::tests::chunk;

    fn region_with(chunks: &[(usize, Chunk)]) -> Vec<u8> {
        let mut all = vec![None; region::CHUNKS];
        for (i, c) in chunks {
            all[*i] = Some(c.clone());
        }
        region::write(&all)
    }

    fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
        walk(dir).unwrap().into_iter().map(|(rel, path)| (rel, fs::read(path).unwrap())).collect()
    }

    fn chunks_of(dir: &Path, rel: &str) -> Vec<Option<Chunk>> {
        region::parse(&fs::read(dir.join(rel)).unwrap())
    }

    fn pack(world: &Path, prev: Option<&Signatures>, seq: u64, now: SystemTime) -> (Vec<u8>, Signatures, Stats) {
        let mut bytes = Vec::new();
        let (sigs, stats) = build(world, prev, seq, &mut bytes, now).unwrap();
        (bytes, sigs, stats)
    }

    #[test]
    fn base_then_deltas_reproduce_the_world() {
        let host = tempfile::tempdir().unwrap();
        let guest = tempfile::tempdir().unwrap();
        let world = host.path().join("Северяне");
        let copy = guest.path().join("Северяне (VORDA)");
        fs::create_dir_all(world.join("region")).unwrap();
        fs::create_dir_all(world.join("playerdata")).unwrap();
        fs::write(world.join("level.dat"), b"level v1").unwrap();
        fs::write(world.join("session.lock"), b"lock").unwrap();
        fs::write(world.join("playerdata/a.dat"), b"alice").unwrap();
        fs::write(world.join("region/r.0.0.mca"), region_with(&[(0, chunk(100, "spawn")), (5, chunk(100, "farm"))])).unwrap();
        fs::write(world.join("region/r.1.0.mca"), b"").unwrap(); // пустой регион
        let later = SystemTime::now() + Duration::from_secs(3600);

        let (base, sigs, stats) = pack(&world, None, 1, later);
        assert_eq!((stats.files, stats.chunks), (2, 2));
        assert_eq!(header(&base[..]).unwrap(), (Kind::Base, 1));
        assert_eq!(apply(&base[..], &copy).unwrap().0, Kind::Base);
        assert!(!copy.join("session.lock").exists(), "замок игры не переносится");
        assert_eq!(fs::read(copy.join("level.dat")).unwrap(), b"level v1");
        assert_eq!(chunks_of(&copy, "region/r.0.0.mca"), chunks_of(&world, "region/r.0.0.mca"));

        // ничего не менялось — пустая дельта; подписи без чтения данных — те же
        let (_, same, stats) = pack(&world, Some(&sigs), 2, later);
        assert!(stats.is_empty());
        assert_eq!(same, sigs);
        assert_eq!(scan(&world, later).unwrap(), sigs);

        // игра переписала чанк, добавила новый, удалила игрока и level.dat
        std::thread::sleep(Duration::from_millis(20));
        fs::write(world.join("region/r.0.0.mca"), region_with(&[(0, chunk(100, "spawn")), (5, chunk(200, "farm+wheat")), (9, chunk(200, "house"))])).unwrap();
        fs::write(world.join("level.dat"), b"level v2").unwrap();
        fs::remove_file(world.join("playerdata/a.dat")).unwrap();
        let (delta, sigs2, stats) = pack(&world, Some(&sigs), 2, later);
        assert_eq!((stats.chunks, stats.files, stats.deleted), (2, 1, 1), "только изменения");
        // у получателя есть свой маркер и он остаётся
        fs::write(copy.join(MARKER), b"{}").unwrap();
        assert_eq!(apply(&delta[..], &copy).unwrap(), (Kind::Delta, 2, Stats { files: 1, chunks: 2, deleted: 1, bytes: stats.bytes }));
        assert_eq!(chunks_of(&copy, "region/r.0.0.mca"), chunks_of(&world, "region/r.0.0.mca"));
        let (mut a, mut b) = (files(&world), files(&copy));
        a.remove("region/r.0.0.mca");
        b.remove("region/r.0.0.mca");
        b.remove(MARKER);
        a.remove("session.lock");
        a.remove("region/r.1.0.mca"); // пустой регион без чанков не переносится — игра создаст его сама
        assert_eq!(a, b);

        // чанк исчез из региона — удалится и у получателя; новый base подменяет мир целиком, маркер остаётся
        fs::write(world.join("region/r.0.0.mca"), region_with(&[(0, chunk(100, "spawn"))])).unwrap();
        let (delta, _, stats) = pack(&world, Some(&sigs2), 3, later);
        assert_eq!(stats.deleted, 2);
        apply(&delta[..], &copy).unwrap();
        assert_eq!(chunks_of(&copy, "region/r.0.0.mca"), chunks_of(&world, "region/r.0.0.mca"));
        let (base, ..) = pack(&world, None, 4, later);
        apply(&base[..], &copy).unwrap();
        assert!(copy.join(MARKER).exists());
        assert!(!guest.path().join(".vwp-old-Северяне (VORDA)").exists());
    }

    #[test]
    fn just_written_things_are_sent_again() {
        let host = tempfile::tempdir().unwrap();
        let world = host.path().join("w");
        fs::create_dir_all(world.join("region")).unwrap();
        let now = SystemTime::now();
        let stamp = (ms(now) / 1000) as u32;
        fs::write(world.join("region/r.0.0.mca"), region_with(&[(3, chunk(stamp, "fresh"))])).unwrap();
        fs::write(world.join("level.dat"), b"x").unwrap();
        let (_, sigs, _) = pack(&world, None, 1, now);
        let (_, _, again) = pack(&world, Some(&sigs), 2, now);
        assert_eq!((again.chunks, again.files), (1, 1), "чанк и файл этой секунды уходят повторно");
    }

    #[test]
    fn hostile_packs_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let world = dir.path().join("w");
        let make = |body: &[u8]| {
            let mut gz = GzEncoder::new(Vec::new(), Compression::fast());
            gz.write_all(MAGIC).unwrap();
            gz.write_all(&[2]).unwrap();
            gz.write_all(&7u64.to_be_bytes()).unwrap();
            gz.write_all(body).unwrap();
            gz.finish().unwrap()
        };
        let entry = |op: u8, path: &str, rest: &[u8]| {
            let mut v = vec![op];
            v.extend_from_slice(&(path.len() as u16).to_be_bytes());
            v.extend_from_slice(path.as_bytes());
            v.extend_from_slice(rest);
            v.push(0);
            v
        };
        let file = |len: u64| [0u64.to_be_bytes(), len.to_be_bytes()].concat();
        for bad in [
            entry(1, "../escape.dat", &[file(1).as_slice(), b"x"].concat()),
            entry(1, "C:/abs.dat", &[file(1).as_slice(), b"x"].concat()),
            entry(1, "session.lock", &[file(1).as_slice(), b"x"].concat()),
            entry(1, "big.dat", &file(MAX_FILE + 1)),
            entry(3, "region/r.0.0.dat", &[0, 0]),
            entry(4, "region/r.0.0.mca", &[4, 0]),
            vec![9],
        ] {
            assert!(apply(&make(&bad)[..], &world).is_err());
        }
        assert!(!dir.path().join("escape.dat").exists());
        assert!(apply(&b"garbage"[..], &world).is_err());
        assert!(apply(&make(&entry(1, "ok.dat", &[file(1).as_slice(), b"x"].concat()))[..], &world).is_ok());
    }
}
