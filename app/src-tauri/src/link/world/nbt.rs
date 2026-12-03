//! Минимальный NBT (формат файлов Minecraft) для «Мира компании»: прочитать `level.dat`, убрать из него данные
//! прежнего хоста (`Data.Player`) и записать обратно байт в байт, сохраняя порядок полей. Строки хранятся как есть
//! (Java «modified UTF-8»), поэтому неизвестные символы не портятся.

use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use std::io::{Read, Write};

const MAX_DEPTH: u8 = 128;
const MAX_LEN: usize = 64 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub enum Tag {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<u8>),
    String(Vec<u8>),
    /// Тип элементов и сами элементы (у пустого списка тип может быть 0).
    List(u8, Vec<Tag>),
    Compound(Vec<(Vec<u8>, Tag)>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

impl Tag {
    fn id(&self) -> u8 {
        match self {
            Tag::Byte(_) => 1,
            Tag::Short(_) => 2,
            Tag::Int(_) => 3,
            Tag::Long(_) => 4,
            Tag::Float(_) => 5,
            Tag::Double(_) => 6,
            Tag::ByteArray(_) => 7,
            Tag::String(_) => 8,
            Tag::List(..) => 9,
            Tag::Compound(_) => 10,
            Tag::IntArray(_) => 11,
            Tag::LongArray(_) => 12,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Tag> {
        match self {
            Tag::Compound(entries) => entries.iter().find(|(k, _)| k == key.as_bytes()).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut Tag> {
        match self {
            Tag::Compound(entries) => entries.iter_mut().find(|(k, _)| k == key.as_bytes()).map(|(_, v)| v),
            _ => None,
        }
    }

    /// Убрать поле из Compound; true — было.
    pub fn remove(&mut self, key: &str) -> bool {
        match self {
            Tag::Compound(entries) => {
                let before = entries.len();
                entries.retain(|(k, _)| k != key.as_bytes());
                entries.len() != before
            }
            _ => false,
        }
    }

    pub fn text(&self) -> Option<String> {
        match self {
            Tag::String(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
            _ => None,
        }
    }
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).filter(|end| *end <= self.data.len()).ok_or("NBT обрывается")?;
        let out = &self.data[self.at..end];
        self.at = end;
        Ok(out)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn arr<const N: usize>(&mut self) -> Result<[u8; N], String> {
        Ok(self.take(N)?.try_into().map_err(|_| "NBT обрывается")?)
    }
    fn len(&mut self) -> Result<usize, String> {
        let n = i32::from_be_bytes(self.arr()?);
        usize::try_from(n).ok().filter(|n| *n <= MAX_LEN).ok_or_else(|| "NBT: неверная длина".into())
    }
    fn string(&mut self) -> Result<Vec<u8>, String> {
        let n = u16::from_be_bytes(self.arr()?) as usize;
        Ok(self.take(n)?.to_vec())
    }
    fn payload(&mut self, id: u8, depth: u8) -> Result<Tag, String> {
        if depth > MAX_DEPTH {
            return Err("NBT слишком глубокий".into());
        }
        Ok(match id {
            1 => Tag::Byte(self.u8()? as i8),
            2 => Tag::Short(i16::from_be_bytes(self.arr()?)),
            3 => Tag::Int(i32::from_be_bytes(self.arr()?)),
            4 => Tag::Long(i64::from_be_bytes(self.arr()?)),
            5 => Tag::Float(f32::from_be_bytes(self.arr()?)),
            6 => Tag::Double(f64::from_be_bytes(self.arr()?)),
            7 => {
                let n = self.len()?;
                Tag::ByteArray(self.take(n)?.to_vec())
            }
            8 => Tag::String(self.string()?),
            9 => {
                let kind = self.u8()?;
                let n = self.len()?;
                if n > 0 && !(1..=12).contains(&kind) {
                    return Err("NBT: неверный список".into());
                }
                let mut items = Vec::with_capacity(n.min(4096));
                for _ in 0..n {
                    items.push(self.payload(kind, depth + 1)?);
                }
                Tag::List(kind, items)
            }
            10 => {
                let mut entries = Vec::new();
                loop {
                    let kind = self.u8()?;
                    if kind == 0 {
                        break;
                    }
                    let name = self.string()?;
                    entries.push((name, self.payload(kind, depth + 1)?));
                }
                Tag::Compound(entries)
            }
            11 => {
                let n = self.len()?;
                let raw = self.take(n.checked_mul(4).ok_or("NBT: неверная длина")?)?;
                Tag::IntArray(raw.chunks_exact(4).map(|c| i32::from_be_bytes([c[0], c[1], c[2], c[3]])).collect())
            }
            12 => {
                let n = self.len()?;
                let raw = self.take(n.checked_mul(8).ok_or("NBT: неверная длина")?)?;
                Tag::LongArray(
                    raw.chunks_exact(8)
                        .map(|c| i64::from_be_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]))
                        .collect(),
                )
            }
            _ => return Err("NBT: неизвестный тип".into()),
        })
    }
}

/// Корень без сжатия: (имя, Compound).
pub fn read(data: &[u8]) -> Result<(Vec<u8>, Tag), String> {
    let mut r = Reader { data, at: 0 };
    if r.u8()? != 10 {
        return Err("NBT: корень не Compound".into());
    }
    let name = r.string()?;
    Ok((name, r.payload(10, 0)?))
}

/// Корень из gzip (`level.dat`, `playerdata/*.dat`).
pub fn read_gzip(data: &[u8]) -> Result<(Vec<u8>, Tag), String> {
    let mut raw = Vec::new();
    GzDecoder::new(data)
        .take(MAX_LEN as u64 + 1)
        .read_to_end(&mut raw)
        .map_err(|_| "Файл мира повреждён (gzip).")?;
    if raw.len() > MAX_LEN {
        return Err("Файл мира слишком большой.".into());
    }
    read(&raw)
}

fn write_payload(out: &mut Vec<u8>, tag: &Tag) {
    let string = |out: &mut Vec<u8>, s: &[u8]| {
        out.extend_from_slice(&(s.len().min(u16::MAX as usize) as u16).to_be_bytes());
        out.extend_from_slice(&s[..s.len().min(u16::MAX as usize)]);
    };
    match tag {
        Tag::Byte(v) => out.push(*v as u8),
        Tag::Short(v) => out.extend_from_slice(&v.to_be_bytes()),
        Tag::Int(v) => out.extend_from_slice(&v.to_be_bytes()),
        Tag::Long(v) => out.extend_from_slice(&v.to_be_bytes()),
        Tag::Float(v) => out.extend_from_slice(&v.to_be_bytes()),
        Tag::Double(v) => out.extend_from_slice(&v.to_be_bytes()),
        Tag::ByteArray(v) => {
            out.extend_from_slice(&(v.len() as i32).to_be_bytes());
            out.extend_from_slice(v);
        }
        Tag::String(v) => string(out, v),
        Tag::List(kind, items) => {
            out.push(if items.is_empty() { *kind } else { items[0].id() });
            out.extend_from_slice(&(items.len() as i32).to_be_bytes());
            for item in items {
                write_payload(out, item);
            }
        }
        Tag::Compound(entries) => {
            for (name, value) in entries {
                out.push(value.id());
                string(out, name);
                write_payload(out, value);
            }
            out.push(0);
        }
        Tag::IntArray(v) => {
            out.extend_from_slice(&(v.len() as i32).to_be_bytes());
            v.iter().for_each(|x| out.extend_from_slice(&x.to_be_bytes()));
        }
        Tag::LongArray(v) => {
            out.extend_from_slice(&(v.len() as i32).to_be_bytes());
            v.iter().for_each(|x| out.extend_from_slice(&x.to_be_bytes()));
        }
    }
}

pub fn write(name: &[u8], root: &Tag) -> Vec<u8> {
    let mut out = vec![10];
    out.extend_from_slice(&(name.len() as u16).to_be_bytes());
    out.extend_from_slice(name);
    write_payload(&mut out, root);
    out
}

pub fn write_gzip(name: &[u8], root: &Tag) -> Vec<u8> {
    let mut gz = GzEncoder::new(Vec::new(), Compression::default());
    let _ = gz.write_all(&write(name, root));
    gz.finish().unwrap_or_default()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn sample_level(with_player: bool) -> Tag {
        let mut data = vec![
            (b"LevelName".to_vec(), Tag::String("Северяне".as_bytes().to_vec())),
            (b"RandomSeed".to_vec(), Tag::Long(-42)),
            (b"Version".to_vec(), Tag::Compound(vec![(b"Name".to_vec(), Tag::String(b"1.20.1".to_vec()))])),
            (b"DataPacks".to_vec(), Tag::List(0, vec![])),
            (b"Pos".to_vec(), Tag::List(6, vec![Tag::Double(1.5), Tag::Double(64.0)])),
            (b"Heights".to_vec(), Tag::LongArray(vec![1, -2, i64::MAX])),
            (b"Ids".to_vec(), Tag::IntArray(vec![7, 8])),
            (b"Raw".to_vec(), Tag::ByteArray(vec![1, 2, 255])),
            (b"Flag".to_vec(), Tag::Byte(-1)),
            (b"S".to_vec(), Tag::Short(300)),
            (b"F".to_vec(), Tag::Float(0.25)),
        ];
        if with_player {
            data.push((b"Player".to_vec(), Tag::Compound(vec![(b"Health".to_vec(), Tag::Float(20.0))])));
        }
        Tag::Compound(vec![(b"Data".to_vec(), Tag::Compound(data))])
    }

    #[test]
    fn round_trips_byte_for_byte_and_removes_the_host_player() {
        let root = sample_level(true);
        let bytes = write(b"", &root);
        let (name, back) = read(&bytes).unwrap();
        assert!(name.is_empty());
        assert_eq!(back, root);
        assert_eq!(write(b"", &back), bytes);
        let (_, mut gz) = read_gzip(&write_gzip(b"", &root)).unwrap();
        assert!(gz.get_mut("Data").unwrap().remove("Player"));
        assert!(gz.get("Data").unwrap().get("Player").is_none());
        assert_eq!(gz.get("Data").unwrap().get("LevelName").unwrap().text().unwrap(), "Северяне");
    }

    #[test]
    fn rejects_broken_files_without_panicking() {
        let bytes = write(b"", &sample_level(false));
        for cut in [0, 1, 5, bytes.len() / 2, bytes.len() - 1] {
            assert!(read(&bytes[..cut]).is_err());
        }
        assert!(read(&[8, 0, 0]).is_err());
        assert!(read_gzip(b"not gzip").is_err());
        // глубокая вложенность не роняет стек
        let mut deep = vec![10, 0, 0];
        for _ in 0..1000 {
            deep.extend_from_slice(&[10, 0, 1, b'a']);
        }
        assert!(read(&deep).is_err());
    }
}
