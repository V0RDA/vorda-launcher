//! Файлы регионов Minecraft (`*.mca`, Anvil): 1024 чанка, заголовок из 1024 мест (смещение в секторах по 4 КБ и
//! их число) и 1024 отметок времени. «Мир компании» передаёт не весь файл региона, а только изменившиеся чанки:
//! отметку времени чанка игра обновляет при каждой записи, а данные чанка уже сжаты.
//!
//! Игра пишет регион, пока лаунчер его читает. Поэтому каждый вынутый чанк проверяется (zlib/gzip — по контрольной
//! сумме): «порванный» чанк не уходит, а берётся при следующем проходе.

use flate2::read::{GzDecoder, ZlibDecoder};
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
};

pub const SECTOR: usize = 4096;
pub const CHUNKS: usize = 1024;
/// Больше 255 секторов в файле региона не помещается — такие чанки игра сама кладёт в `c.X.Z.mcc`.
const MAX_IN_FILE: usize = 255 * SECTOR - 5;
/// Распакованный чанк больше этого — не настоящий чанк.
const MAX_UNPACKED: u64 = 64 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk {
    /// Отметка времени (секунды), которую игра ставит при записи.
    pub stamp: u32,
    /// Байт сжатия: 1 gzip, 2 zlib, 3 без сжатия, 4 LZ4 (1.20.5+), 127 своё; +128 — данные во внешнем `.mcc`.
    pub kind: u8,
    pub data: Vec<u8>,
}

pub struct Header {
    pub locations: [u32; CHUNKS],
    pub stamps: [u32; CHUNKS],
}

impl Header {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 2 * SECTOR {
            return None;
        }
        let word = |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        let mut header = Header { locations: [0; CHUNKS], stamps: [0; CHUNKS] };
        for i in 0..CHUNKS {
            header.locations[i] = word(i * 4);
            header.stamps[i] = word(SECTOR + i * 4);
        }
        Some(header)
    }

    /// Подпись чанка для сравнения между проходами: место в файле и отметка времени. 0 — чанка нет.
    pub fn signature(&self, index: usize) -> u64 {
        if self.locations[index] == 0 {
            0
        } else {
            (u64::from(self.stamps[index]) << 32) | u64::from(self.locations[index])
        }
    }
}

/// Данные чанка целы: распаковываются до конца без ошибки контрольной суммы.
pub fn valid(kind: u8, data: &[u8]) -> bool {
    if kind & 0x80 != 0 {
        return data.is_empty();
    }
    let drain = |mut reader: Box<dyn Read + '_>| io::copy(&mut reader.by_ref().take(MAX_UNPACKED), &mut io::sink()).is_ok();
    match kind {
        1 => !data.is_empty() && drain(Box::new(GzDecoder::new(data))),
        2 => !data.is_empty() && drain(Box::new(ZlibDecoder::new(data))),
        3 | 4 | 127 => !data.is_empty(),
        _ => false,
    }
}

/// Чанк по месту из заголовка; None — нет, или он сейчас переписывается (проверка не прошла).
pub fn read_chunk(file: &mut File, location: u32, file_len: u64) -> Option<(u8, Vec<u8>)> {
    let (offset, count) = ((location >> 8) as u64, (location & 0xff) as u64);
    if offset < 2 || count == 0 || (offset + count) * SECTOR as u64 > file_len {
        return None;
    }
    file.seek(SeekFrom::Start(offset * SECTOR as u64)).ok()?;
    let mut head = [0u8; 5];
    file.read_exact(&mut head).ok()?;
    let length = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as u64;
    if length == 0 || length + 4 > count * SECTOR as u64 {
        return None;
    }
    let mut data = vec![0u8; (length - 1) as usize];
    file.read_exact(&mut data).ok()?;
    let kind = head[4];
    if kind & 0x80 != 0 {
        data.clear();
    }
    valid(kind, &data).then_some((kind, data))
}

/// Все чанки файла региона (повреждённые пропускаются) — для сборки «всего мира» и для слияния у получателя.
pub fn parse(bytes: &[u8]) -> Vec<Option<Chunk>> {
    let mut out = vec![None; CHUNKS];
    let Some(header) = Header::parse(bytes) else { return out };
    for (i, slot) in out.iter_mut().enumerate() {
        let location = header.locations[i];
        let (offset, count) = ((location >> 8) as usize, (location & 0xff) as usize);
        if location == 0 || offset < 2 || count == 0 || (offset + count) * SECTOR > bytes.len() {
            continue;
        }
        let at = offset * SECTOR;
        let length = u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as usize;
        if length == 0 || length + 4 > count * SECTOR {
            continue;
        }
        let kind = bytes[at + 4];
        let data = if kind & 0x80 != 0 { Vec::new() } else { bytes[at + 5..at + 4 + length].to_vec() };
        if valid(kind, &data) {
            *slot = Some(Chunk { stamp: header.stamps[i], kind, data });
        }
    }
    out
}

/// Файл региона без дыр: чанки подряд, каждый с границы сектора.
pub fn write(chunks: &[Option<Chunk>]) -> Vec<u8> {
    let mut out = vec![0u8; 2 * SECTOR];
    for (i, chunk) in chunks.iter().enumerate().take(CHUNKS) {
        let Some(chunk) = chunk else { continue };
        if chunk.data.len() > MAX_IN_FILE {
            continue;
        }
        let offset = out.len() / SECTOR;
        out.extend_from_slice(&((chunk.data.len() + 1) as u32).to_be_bytes());
        out.push(chunk.kind);
        out.extend_from_slice(&chunk.data);
        out.resize(out.len().div_ceil(SECTOR) * SECTOR, 0);
        let count = out.len() / SECTOR - offset;
        out[i * 4..i * 4 + 4].copy_from_slice(&(((offset as u32) << 8) | count as u32).to_be_bytes());
        out[SECTOR + i * 4..SECTOR + i * 4 + 4].copy_from_slice(&chunk.stamp.to_be_bytes());
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use flate2::{write::ZlibEncoder, Compression};
    use std::io::Write;

    pub(crate) fn zlib(text: &[u8]) -> Vec<u8> {
        let mut z = ZlibEncoder::new(Vec::new(), Compression::fast());
        z.write_all(text).unwrap();
        z.finish().unwrap()
    }

    pub(crate) fn chunk(stamp: u32, text: &str) -> Chunk {
        Chunk { stamp, kind: 2, data: zlib(text.as_bytes()) }
    }

    #[test]
    fn writes_and_reads_back_every_chunk() {
        let mut chunks = vec![None; CHUNKS];
        chunks[0] = Some(chunk(100, "first"));
        chunks[31] = Some(chunk(200, &"big".repeat(5000)));
        chunks[1023] = Some(Chunk { stamp: 300, kind: 130, data: vec![] }); // внешний .mcc
        let bytes = write(&chunks);
        assert_eq!(bytes.len() % SECTOR, 0);
        assert_eq!(parse(&bytes), chunks);
        let header = Header::parse(&bytes).unwrap();
        assert_ne!(header.signature(31), 0);
        assert_eq!(header.signature(5), 0);
        // чтение одного чанка из файла
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("r.0.0.mca");
        std::fs::write(&path, &bytes).unwrap();
        let mut file = File::open(&path).unwrap();
        let (kind, data) = read_chunk(&mut file, header.locations[31], bytes.len() as u64).unwrap();
        assert_eq!((kind, data), (2, chunks[31].clone().unwrap().data));
    }

    #[test]
    fn a_torn_chunk_is_not_sent() {
        let mut chunks = vec![None; CHUNKS];
        chunks[7] = Some(chunk(5, &"stone ".repeat(2000)));
        let mut bytes = write(&chunks);
        let header = Header::parse(&bytes).unwrap();
        let at = (header.locations[7] >> 8) as usize * SECTOR + 40;
        bytes[at] ^= 0xff; // игра переписала сектор посреди чтения
        assert!(parse(&bytes)[7].is_none());
        assert!(!valid(2, &bytes[at..at + 10]));
        assert!(!valid(9, b"x"));
        assert!(valid(3, b"raw nbt"));
        // заголовок, указывающий за конец файла, не роняет разбор
        let mut short = write(&chunks);
        short.truncate(2 * SECTOR + 10);
        assert!(parse(&short)[7].is_none());
        assert!(Header::parse(&short[..100]).is_none());
    }
}
