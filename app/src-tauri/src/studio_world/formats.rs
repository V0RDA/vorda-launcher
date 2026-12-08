//! Постройка для «Мира и спавна» (docs/handoff/studio-world.md): файлы `.nbt` (структура Minecraft), `.schem`
//! (Sponge v1–v3: WorldEdit/FAWE), `.litematic` (Litematica), снимок Музея (VMUS) и датапак ИИ-строителя → одна модель.
//! Из неё: компактная копия в сборке, части структуры для `place template` и превью VMUW для карты.
//!
//! Строго: каждая длина проверяется до чтения, размер постройки и число блок-сущностей ограничены, файл — до 32 МБ.
//! Индекс 0 палитры — «пусто» (structure_void: блок мира не трогаем, а при «Расчистить место» — воздух); воздух из
//! файла — обычный блок `minecraft:air`.
use crate::link::world::nbt::{self, Tag};
use crate::museum;
use crate::util::Res;
use std::borrow::Cow;
use std::collections::HashMap;
use std::io::{Read, Write};

pub const VOID: &str = "minecraft:structure_void";
pub const AIR: &str = "minecraft:air";
pub const MAX_SIDE_XZ: usize = 512;
pub const MAX_SIDE_Y: usize = 384;
pub const MAX_VOLUME: usize = 24_000_000;
pub const MAX_FILE: usize = 32 * 1024 * 1024;
const MAX_EXTRA: usize = 20_000;
const MAX_PALETTE: usize = 65_000;
/// Сторона части для `place template`: столько же, сколько у блока структуры, — часть можно открыть и им.
pub const PART: usize = 48;

#[derive(Clone, Debug, PartialEq)]
pub struct Structure {
    pub sx: usize,
    pub sy: usize,
    pub sz: usize,
    pub data_version: i32,
    /// `[0]` — VOID; остальное — состояния `ns:id[k=v,…]`.
    pub palette: Vec<String>,
    /// Порядок `(y * sz + z) * sx + x`.
    pub blocks: Vec<u16>,
    /// Блок-сущности (сундуки, таблички): позиция внутри постройки и данные с `id`, без координат.
    pub block_nbt: Vec<([i32; 3], Tag)>,
    /// Сущности (рамки, стойки): позиция внутри и данные без `Pos`/`UUID`.
    pub entities: Vec<([f64; 3], Tag)>,
    /// Таблицы добычи из датапака (ИИ-строитель v2): `ns:path` → JSON. Проверяет safety::valid_loot.
    pub loot: Vec<(String, String)>,
}

impl Structure {
    pub fn empty(sx: usize, sy: usize, sz: usize) -> Res<Self> {
        check_size(sx, sy, sz)?;
        Ok(Self { sx, sy, sz, data_version: 0, palette: vec![VOID.into()], blocks: vec![0; sx * sy * sz], block_nbt: Vec::new(), entities: Vec::new(), loot: Vec::new() })
    }
    pub fn idx(&self, x: usize, y: usize, z: usize) -> usize {
        (y * self.sz + z) * self.sx + x
    }
    /// Блоков, которые что-то ставят (не пусто и не воздух).
    pub fn solid(&self) -> usize {
        let air = self.palette.iter().position(|s| s == AIR);
        self.blocks.iter().filter(|&&b| b != 0 && Some(b as usize) != air).count()
    }
}

fn check_size(sx: usize, sy: usize, sz: usize) -> Res<()> {
    if sx == 0 || sy == 0 || sz == 0 {
        return Err("Постройка пустая.".into());
    }
    if sx > MAX_SIDE_XZ || sz > MAX_SIDE_XZ || sy > MAX_SIDE_Y || sx * sy * sz > MAX_VOLUME {
        return Err(format!("Постройка {sx}×{sy}×{sz} больше предела {MAX_SIDE_XZ}×{MAX_SIDE_Y}×{MAX_SIDE_XZ} (и не больше 24 млн блоков)."));
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Помощники NBT

pub fn s(t: &str) -> Tag {
    Tag::String(java_utf8(t))
}
pub fn c(entries: Vec<(&str, Tag)>) -> Tag {
    Tag::Compound(entries.into_iter().map(|(k, v)| (k.as_bytes().to_vec(), v)).collect())
}

/// Строка для NBT в «modified UTF-8» Java: NUL — два байта, символы вне BMP — суррогатными парами.
pub fn java_utf8(t: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(t.len());
    for ch in t.chars() {
        let cp = ch as u32;
        if cp == 0 {
            out.extend_from_slice(&[0xC0, 0x80]);
        } else if cp >= 0x10000 {
            let mut buf = [0u16; 2];
            for unit in ch.encode_utf16(&mut buf) {
                let u = *unit as u32;
                out.extend_from_slice(&[0xE0 | (u >> 12) as u8, 0x80 | ((u >> 6) & 0x3F) as u8, 0x80 | (u & 0x3F) as u8]);
            }
        } else {
            let mut buf = [0u8; 4];
            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
        }
    }
    out
}

fn int(t: Option<&Tag>) -> Option<i64> {
    match t? {
        Tag::Byte(v) => Some(*v as i64),
        Tag::Short(v) => Some(*v as i64),
        Tag::Int(v) => Some(*v as i64),
        Tag::Long(v) => Some(*v),
        _ => None,
    }
}
pub fn list(t: Option<&Tag>) -> &[Tag] {
    match t {
        Some(Tag::List(_, items)) => items,
        _ => &[],
    }
}
fn ints3(t: Option<&Tag>) -> Option<[i64; 3]> {
    match t? {
        Tag::IntArray(v) if v.len() == 3 => Some([v[0] as i64, v[1] as i64, v[2] as i64]),
        Tag::List(_, v) if v.len() == 3 => Some([int(Some(&v[0]))?, int(Some(&v[1]))?, int(Some(&v[2]))?]),
        _ => None,
    }
}
fn doubles3(t: Option<&Tag>) -> Option<[f64; 3]> {
    let v = list(t);
    if v.len() != 3 {
        return None;
    }
    let d = |t: &Tag| match t {
        Tag::Double(v) => Some(*v),
        Tag::Float(v) => Some(*v as f64),
        _ => None,
    };
    Some([d(&v[0])?, d(&v[1])?, d(&v[2])?]).filter(|p| p.iter().all(|v| v.is_finite()))
}
fn without(tag: &Tag, keys: &[&str]) -> Tag {
    match tag {
        Tag::Compound(e) => Tag::Compound(e.iter().filter(|(k, _)| !keys.iter().any(|x| x.as_bytes() == k.as_slice())).cloned().collect()),
        other => other.clone(),
    }
}

/// Запись палитры `{Name, Properties}` → `ns:id[k=v,…]` (свойства по алфавиту). Плохое имя — None.
fn state_of(entry: &Tag) -> Option<String> {
    let name = entry.get("Name")?.text()?;
    let mut props: Vec<(String, String)> = match entry.get("Properties") {
        Some(Tag::Compound(kv)) => kv.iter().filter_map(|(k, v)| Some((String::from_utf8_lossy(k).into_owned(), v.text()?))).collect(),
        _ => Vec::new(),
    };
    props.sort();
    let text = if props.is_empty() { name } else { format!("{name}[{}]", props.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(",")) };
    valid_state(&text).then_some(text)
}

/// `ns:path[k=v,…]`: латиница в нижнем регистре, цифры, `_-./`; без пробелов и кавычек (строки идут в команды и файлы).
pub fn valid_state(t: &str) -> bool {
    let (name, props) = match t.split_once('[') {
        Some((n, rest)) => match rest.strip_suffix(']') {
            Some(p) => (n, Some(p)),
            None => return false,
        },
        None => (t, None),
    };
    let ok_id = |s: &str| !s.is_empty() && s.len() <= 200 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-./".contains(&b));
    let Some((ns, path)) = name.split_once(':') else { return false };
    if !ok_id(ns) || !ok_id(path) {
        return false;
    }
    props.is_none_or(|p| {
        p.split(',').all(|kv| kv.split_once('=').is_some_and(|(k, v)| ok_id(k) && !v.is_empty() && v.len() <= 64 && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')))
    })
}

/// `ns:id[k=v]` → (Name, [(k, v)]).
pub fn split_state(t: &str) -> (&str, Vec<(&str, &str)>) {
    match t.split_once('[') {
        Some((n, rest)) => (n, rest.trim_end_matches(']').split(',').filter_map(|kv| kv.split_once('=')).collect()),
        None => (t, Vec::new()),
    }
}

struct PaletteMap {
    ids: HashMap<String, u16>,
    list: Vec<String>,
}
impl PaletteMap {
    fn new() -> Self {
        Self { ids: HashMap::from([(VOID.to_string(), 0)]), list: vec![VOID.into()] }
    }
    fn id(&mut self, state: &str) -> Res<u16> {
        if state == VOID {
            return Ok(0);
        }
        if let Some(&i) = self.ids.get(state) {
            return Ok(i);
        }
        if self.list.len() >= MAX_PALETTE {
            return Err("В постройке слишком много разных блоков.".into());
        }
        let i = self.list.len() as u16;
        self.list.push(state.to_string());
        self.ids.insert(state.to_string(), i);
        Ok(i)
    }
}

// ---------------------------------------------------------------------------------------------
// Чтение

/// Что за файл — по расширению и содержимому. `name` — только для расширения.
pub fn parse_file(name: &str, bytes: &[u8]) -> Res<Structure> {
    if bytes.len() > MAX_FILE {
        return Err("Файл больше 32 МБ.".into());
    }
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".zip") {
        return from_datapack(bytes);
    }
    if lower.ends_with(".vmus") {
        return from_vmus(&museum::decode(bytes)?);
    }
    let (_, root) = if bytes.starts_with(&[0x1f, 0x8b]) { nbt::read_gzip(bytes)? } else { nbt::read(bytes)? };
    if lower.ends_with(".litematic") || root.get("Regions").is_some() {
        from_litematic(&root)
    } else if lower.ends_with(".schem") || lower.ends_with(".schematic") || root.get("Schematic").is_some() || root.get("Width").is_some() {
        from_sponge(&root)
    } else {
        from_vanilla(&root)
    }
}

/// Структура Minecraft (`.nbt`, блок структуры / `place template`).
pub fn from_vanilla(root: &Tag) -> Res<Structure> {
    let size = ints3(root.get("size")).ok_or("Это не файл структуры Minecraft: нет размера.")?;
    let [sx, sy, sz] = size.map(|v| usize::try_from(v).unwrap_or(0));
    let mut st = Structure::empty(sx, sy, sz)?;
    st.data_version = int(root.get("DataVersion")).unwrap_or(0) as i32;
    let palette_tag = match root.get("palette") {
        Some(p) => p,
        None => list(root.get("palettes")).first().ok_or("В структуре нет палитры.")?,
    };
    let mut pm = PaletteMap::new();
    let mut map = Vec::new();
    for e in list(Some(palette_tag)) {
        map.push(match state_of(e) {
            Some(st) => pm.id(&st)?,
            None => 0,
        });
    }
    let blocks = list(root.get("blocks"));
    for b in blocks {
        let Some([x, y, z]) = ints3(b.get("pos")) else { continue };
        let Some(state) = int(b.get("state")).and_then(|v| usize::try_from(v).ok()).and_then(|v| map.get(v)) else { continue };
        if x < 0 || y < 0 || z < 0 || x as usize >= sx || y as usize >= sy || z as usize >= sz {
            continue;
        }
        let i = st.idx(x as usize, y as usize, z as usize);
        st.blocks[i] = *state;
        if let Some(n @ Tag::Compound(_)) = b.get("nbt") {
            if st.block_nbt.len() < MAX_EXTRA && *state != 0 {
                st.block_nbt.push(([x as i32, y as i32, z as i32], without(n, &["x", "y", "z"])));
            }
        }
    }
    for e in list(root.get("entities")).iter().take(MAX_EXTRA) {
        if let (Some(pos), Some(n @ Tag::Compound(_))) = (doubles3(e.get("pos")), e.get("nbt")) {
            st.entities.push((pos, without(n, &["Pos", "UUID", "UUIDMost", "UUIDLeast"])));
        }
    }
    st.palette = pm.list;
    Ok(st)
}

fn varints(data: &[u8], n: usize) -> Res<Vec<u32>> {
    let mut out = Vec::with_capacity(n);
    let (mut v, mut shift) = (0u32, 0u32);
    for &b in data {
        if shift > 28 {
            return Err("Схема повреждена.".into());
        }
        v |= ((b & 0x7F) as u32) << shift;
        if b & 0x80 == 0 {
            out.push(v);
            if out.len() > n {
                return Err("Схема повреждена.".into());
            }
            v = 0;
            shift = 0;
        } else {
            shift += 7;
        }
    }
    if out.len() != n {
        return Err("Схема повреждена: блоков меньше, чем в размере.".into());
    }
    Ok(out)
}

/// Sponge Schematic v1/v2 (корень — сама схема) и v3 (корень → `Schematic`, блоки — в `Blocks`).
pub fn from_sponge(root: &Tag) -> Res<Structure> {
    let sch = root.get("Schematic").filter(|t| matches!(t, Tag::Compound(_))).unwrap_or(root);
    let dim = |k: &str| int(sch.get(k)).map(|v| (v as i16 as u16) as usize).unwrap_or(0);
    let (sx, sy, sz) = (dim("Width"), dim("Height"), dim("Length"));
    let mut st = Structure::empty(sx, sy, sz)?;
    st.data_version = int(sch.get("DataVersion")).unwrap_or(0) as i32;
    let v3 = int(sch.get("Version")) == Some(3) || sch.get("Blocks").is_some();
    let holder = if v3 { sch.get("Blocks").ok_or("Схема v3 без блоков.")? } else { sch };
    let palette = match holder.get("Palette") {
        Some(Tag::Compound(kv)) => kv,
        _ => return Err("В схеме нет палитры. Старый формат MCEdit (.schematic до 1.13) не поддерживается — пересохрани в WorldEdit.".into()),
    };
    let mut pm = PaletteMap::new();
    let mut map: HashMap<u32, u16> = HashMap::new();
    for (k, v) in palette {
        let state = String::from_utf8_lossy(k).into_owned();
        let Some(i) = int(Some(v)).and_then(|i| u32::try_from(i).ok()) else { continue };
        map.insert(i, if valid_state(&state) { pm.id(&state)? } else { 0 });
    }
    let data = match holder.get(if v3 { "Data" } else { "BlockData" }) {
        Some(Tag::ByteArray(b)) => b,
        _ => return Err("В схеме нет блоков.".into()),
    };
    let vals = varints(data, sx * sy * sz)?;
    for (i, v) in vals.into_iter().enumerate() {
        st.blocks[i] = map.get(&v).copied().unwrap_or(0);
    }
    let bes = if v3 { list(holder.get("BlockEntities")) } else if sch.get("BlockEntities").is_some() { list(sch.get("BlockEntities")) } else { list(sch.get("TileEntities")) };
    for be in bes.iter().take(MAX_EXTRA) {
        let Some([x, y, z]) = ints3(be.get("Pos")) else { continue };
        if x < 0 || y < 0 || z < 0 || x as usize >= sx || y as usize >= sy || z as usize >= sz {
            continue;
        }
        let id = be.get("Id").and_then(Tag::text).unwrap_or_default();
        let mut n = if v3 { be.get("Data").cloned().unwrap_or(Tag::Compound(Vec::new())) } else { without(be, &["Pos", "Id"]) };
        if let Tag::Compound(e) = &mut n {
            e.retain(|(k, _)| !matches!(k.as_slice(), b"x" | b"y" | b"z" | b"id"));
            if !id.is_empty() {
                e.push((b"id".to_vec(), s(&id)));
            }
        }
        st.block_nbt.push(([x as i32, y as i32, z as i32], n));
    }
    for e in list(sch.get("Entities")).iter().take(MAX_EXTRA) {
        let Some(p) = doubles3(e.get("Pos")) else { continue };
        let id = e.get("Id").and_then(Tag::text).unwrap_or_default();
        let mut n = if v3 { e.get("Data").cloned().unwrap_or(Tag::Compound(Vec::new())) } else { without(e, &["Pos", "Id", "UUID"]) };
        if let Tag::Compound(entries) = &mut n {
            entries.retain(|(k, _)| !matches!(k.as_slice(), b"Pos" | b"UUID" | b"id"));
            if !id.is_empty() {
                entries.push((b"id".to_vec(), s(&id)));
            }
        }
        // Sponge v2/v3: позиция сущности — от нижнего угла схемы.
        st.entities.push((p, n));
    }
    st.palette = pm.list;
    Ok(st)
}

/// Litematica: несколько областей сводятся в одну по общему охвату.
pub fn from_litematic(root: &Tag) -> Res<Structure> {
    let regions = match root.get("Regions") {
        Some(Tag::Compound(r)) if !r.is_empty() => r,
        _ => return Err("В файле Litematica нет областей.".into()),
    };
    // Охват всех областей: Position + Size (размер бывает отрицательным — область «назад» от позиции).
    struct Reg<'a> {
        min: [i64; 3],
        size: [usize; 3],
        tag: &'a Tag,
    }
    let mut regs = Vec::new();
    for (_, r) in regions {
        let p = r.get("Position").ok_or("Область Litematica без позиции.")?;
        let z = r.get("Size").ok_or("Область Litematica без размера.")?;
        let pos = [int(p.get("x")), int(p.get("y")), int(p.get("z"))].map(|v| v.unwrap_or(0));
        let size = [int(z.get("x")), int(z.get("y")), int(z.get("z"))].map(|v| v.unwrap_or(0));
        if size.contains(&0) || size.iter().any(|v| v.unsigned_abs() as usize > MAX_SIDE_XZ) {
            return Err("Область Litematica пустая или слишком большая.".into());
        }
        let min = [0, 1, 2].map(|i| if size[i] < 0 { pos[i] + size[i] + 1 } else { pos[i] });
        regs.push(Reg { min, size: size.map(|v| v.unsigned_abs() as usize), tag: r });
    }
    let lo = [0, 1, 2].map(|i| regs.iter().map(|r| r.min[i]).min().unwrap_or(0));
    let hi = [0, 1, 2].map(|i| regs.iter().map(|r| r.min[i] + r.size[i] as i64).max().unwrap_or(0));
    let [sx, sy, sz] = [0, 1, 2].map(|i| (hi[i] - lo[i]) as usize);
    let mut st = Structure::empty(sx, sy, sz)?;
    st.data_version = int(root.get("MinecraftDataVersion")).unwrap_or(0) as i32;
    let mut pm = PaletteMap::new();
    for r in &regs {
        let pal: Vec<u16> = list(r.tag.get("BlockStatePalette")).iter().map(|e| state_of(e).map(|s| pm.id(&s)).transpose().map(|v| v.unwrap_or(0))).collect::<Res<_>>()?;
        if pal.is_empty() {
            continue;
        }
        let longs = match r.tag.get("BlockStates") {
            Some(Tag::LongArray(v)) => v,
            _ => return Err("Область Litematica без блоков.".into()),
        };
        let bits = (usize::BITS - (pal.len() - 1).max(1).leading_zeros()).max(2) as usize;
        let [rx, ry, rz] = r.size;
        let n = rx * ry * rz;
        if longs.len() * 64 < n * bits {
            return Err("Файл Litematica повреждён.".into());
        }
        let off = [0, 1, 2].map(|i| (r.min[i] - lo[i]) as usize);
        let mask = (1u64 << bits) - 1;
        for i in 0..n {
            let bit = i * bits;
            let (w, o) = (bit / 64, bit % 64);
            let mut v = (longs[w] as u64) >> o;
            if o + bits > 64 {
                v |= (longs[w + 1] as u64) << (64 - o);
            }
            let p = (v & mask) as usize;
            let (x, rest) = (i % rx, i / rx);
            let (z, y) = (rest % rz, rest / rz);
            let at = st.idx(x + off[0], y + off[1], z + off[2]);
            st.blocks[at] = pal.get(p).copied().unwrap_or(0);
        }
        for be in list(r.tag.get("TileEntities")) {
            if st.block_nbt.len() >= MAX_EXTRA {
                break;
            }
            let [Some(x), Some(y), Some(z)] = [int(be.get("x")), int(be.get("y")), int(be.get("z"))] else { continue };
            if x < 0 || y < 0 || z < 0 || x as usize >= rx || y as usize >= ry || z as usize >= rz {
                continue;
            }
            st.block_nbt.push(([(x as usize + off[0]) as i32, (y as usize + off[1]) as i32, (z as usize + off[2]) as i32], without(be, &["x", "y", "z"])));
        }
        for e in list(r.tag.get("Entities")) {
            if st.entities.len() >= MAX_EXTRA {
                break;
            }
            if let Some(p) = doubles3(e.get("Pos")) {
                st.entities.push(([p[0] + off[0] as f64, p[1] + off[1] as f64, p[2] + off[2] as f64], without(e, &["Pos", "UUID", "UUIDMost", "UUIDLeast"])));
            }
        }
    }
    st.palette = pm.list;
    Ok(st)
}

/// Снимок Музея: все клетки заданы, 0 — воздух.
pub fn from_vmus(b: &museum::Build) -> Res<Structure> {
    let mut st = Structure::empty(b.sx, b.sy, b.sz)?;
    st.data_version = crate::museum_schem::data_version(&b.mc);
    let mut pm = PaletteMap::new();
    let map: Vec<u16> = b.palette.iter().enumerate().map(|(i, s)| if i == 0 { pm.id(AIR) } else if valid_state(s) { pm.id(s) } else { pm.id(AIR) }).collect::<Res<_>>()?;
    for (i, v) in b.indices.iter().enumerate() {
        st.blocks[i] = map.get(*v as usize).copied().unwrap_or(0);
    }
    st.palette = pm.list;
    Ok(st)
}

/// Датапак (ИИ-строитель, `tools/ai-builder/export/nbt.mjs`): первая структура `data/*/structure(s)/*.nbt`.
pub fn from_datapack(zip_bytes: &[u8]) -> Res<Structure> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)).map_err(|_| "Архив не открывается.")?;
    let mut best: Option<(String, u64)> = None;
    for i in 0..zip.len().min(5000) {
        let Ok(f) = zip.by_index(i) else { continue };
        let name = f.name().replace('\\', "/");
        let parts: Vec<&str> = name.split('/').collect();
        let ok = name.ends_with(".nbt") && parts.windows(2).any(|w| w[0] == "data") && parts.iter().any(|p| *p == "structure" || *p == "structures") && !parts.contains(&"..");
        if ok && best.as_ref().is_none_or(|(_, size)| f.size() > *size) {
            best = Some((name, f.size()));
        }
    }
    let (name, size) = best.ok_or("В архиве нет структуры (data/<имя>/structure/*.nbt).")?;
    if size > MAX_FILE as u64 {
        return Err("Структура в архиве больше 32 МБ.".into());
    }
    let mut raw = Vec::new();
    zip.by_name(&name).map_err(|_| "Архив повреждён.")?.take(MAX_FILE as u64 + 1).read_to_end(&mut raw).map_err(|_| "Архив повреждён.")?;
    let (_, root) = if raw.starts_with(&[0x1f, 0x8b]) { nbt::read_gzip(&raw)? } else { nbt::read(&raw)? };
    let mut st = from_vanilla(&root)?;
    st.loot = datapack_loot(&mut zip);
    Ok(st)
}

/// Таблицы добычи датапака: `data/<ns>/loot_table(s)/<путь>.json` → (`ns:путь`, текст). До 24 штук по 8 КБ;
/// одна и та же таблица в обеих папках (для старых и новых версий) — один раз.
fn datapack_loot<R: Read + std::io::Seek>(zip: &mut zip::ZipArchive<R>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for i in 0..zip.len().min(5000) {
        let Ok(f) = zip.by_index(i) else { continue };
        let name = f.name().replace('\\', "/");
        let Some(rest) = name.strip_prefix("data/") else { continue };
        let Some((ns, rest)) = rest.split_once('/') else { continue };
        let Some(path) = rest.strip_prefix("loot_table/").or_else(|| rest.strip_prefix("loot_tables/")).and_then(|p| p.strip_suffix(".json")) else { continue };
        let id = format!("{ns}:{path}");
        if f.size() > 8 * 1024 || out.iter().any(|(n, _)| *n == id) || !super::safety::valid_resource(&id) {
            continue;
        }
        let mut text = String::new();
        if f.take(8 * 1024 + 1).read_to_string(&mut text).is_ok() {
            out.push((id, text));
        }
        if out.len() >= 24 {
            break;
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Хранение в сборке: gzip("VSW1" + размер + версия + палитра + блоки u16 LE + NBT доп. данных)

pub fn store(st: &Structure) -> Vec<u8> {
    let mut out = b"VSW1".to_vec();
    for v in [st.sx, st.sy, st.sz] {
        out.extend_from_slice(&(v as u32).to_le_bytes());
    }
    out.extend_from_slice(&st.data_version.to_le_bytes());
    out.extend_from_slice(&(st.palette.len() as u32).to_le_bytes());
    for p in &st.palette {
        out.extend_from_slice(&(p.len() as u16).to_le_bytes());
        out.extend_from_slice(p.as_bytes());
    }
    for b in &st.blocks {
        out.extend_from_slice(&b.to_le_bytes());
    }
    let extra = c(vec![
        ("be", Tag::List(10, st.block_nbt.iter().map(|(p, t)| c(vec![("p", Tag::IntArray(p.to_vec())), ("t", t.clone())])).collect())),
        ("en", Tag::List(10, st.entities.iter().map(|(p, t)| c(vec![("p", Tag::List(6, p.iter().map(|v| Tag::Double(*v)).collect())), ("t", t.clone())])).collect())),
        ("loot", Tag::List(10, st.loot.iter().map(|(n, j)| c(vec![("n", s(n)), ("j", s(j))])).collect())),
    ]);
    out.extend_from_slice(&nbt::write(b"", &extra));
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let _ = gz.write_all(&out);
    gz.finish().unwrap_or_default()
}

pub fn load(gz: &[u8]) -> Res<Structure> {
    const BAD: &str = "Сохранённая постройка повреждена — выбери карту заново.";
    let mut raw = Vec::new();
    flate2::read::GzDecoder::new(gz).take((MAX_VOLUME * 2 + 64 * 1024 * 1024) as u64).read_to_end(&mut raw).map_err(|_| BAD)?;
    let mut at = 0usize;
    let mut take = |n: usize| -> Res<&[u8]> {
        let end = at.checked_add(n).filter(|e| *e <= raw.len()).ok_or(BAD)?;
        let s = &raw[at..end];
        at = end;
        Ok(s)
    };
    if take(4)? != b"VSW1" {
        return Err(BAD.into());
    }
    let u32_ = |b: &[u8]| u32::from_le_bytes(b.try_into().unwrap_or([0; 4])) as usize;
    let (sx, sy, sz) = (u32_(take(4)?), u32_(take(4)?), u32_(take(4)?));
    let mut st = Structure::empty(sx, sy, sz)?;
    st.data_version = i32::from_le_bytes(take(4)?.try_into().map_err(|_| BAD)?);
    let n = u32_(take(4)?);
    if n == 0 || n > MAX_PALETTE {
        return Err(BAD.into());
    }
    st.palette.clear();
    for _ in 0..n {
        let len = u16::from_le_bytes(take(2)?.try_into().map_err(|_| BAD)?) as usize;
        st.palette.push(String::from_utf8(take(len)?.to_vec()).map_err(|_| BAD)?);
    }
    let body = take(sx * sy * sz * 2)?;
    for (i, ch) in body.chunks_exact(2).enumerate() {
        let v = u16::from_le_bytes([ch[0], ch[1]]);
        st.blocks[i] = if (v as usize) < n { v } else { 0 };
    }
    let rest = &raw[at..];
    let (_, extra) = nbt::read(rest).map_err(|_| BAD)?;
    for e in list(extra.get("be")) {
        if let (Some(Tag::IntArray(p)), Some(t)) = (e.get("p"), e.get("t")) {
            if p.len() == 3 {
                st.block_nbt.push(([p[0], p[1], p[2]], t.clone()));
            }
        }
    }
    for e in list(extra.get("en")) {
        if let (Some(p), Some(t)) = (doubles3(e.get("p")), e.get("t")) {
            st.entities.push((p, t.clone()));
        }
    }
    // старые файлы — без таблиц добычи
    for e in list(extra.get("loot")) {
        if let (Some(n), Some(j)) = (e.get("n").and_then(Tag::text), e.get("j").and_then(Tag::text)) {
            st.loot.push((n, j));
        }
    }
    Ok(st)
}

// ---------------------------------------------------------------------------------------------
// Части для `place template`

pub struct Part {
    /// Номер части и сдвиг её начала внутри постройки.
    pub index: usize,
    pub offset: [usize; 3],
    pub size: [usize; 3],
    /// gzip NBT структуры Minecraft.
    pub nbt: Vec<u8>,
}

/// Известные переименования блоков: (старое имя, новое, версия игры, с которой действует новое).
/// Сравниваем с версией игры, а не с DataVersion постройки: ИИ-строитель пишет 1.21 и для блоков 1.20.1,
/// а для игры новее 1.21.8 мы сами пишем DataVersion 1.21.8.
pub const RENAMES: &[(&str, &str, (u32, u32, u32))] = &[
    ("minecraft:grass_path", "minecraft:dirt_path", (1, 17, 0)),
    ("minecraft:grass", "minecraft:short_grass", (1, 20, 3)),
    ("minecraft:chain", "minecraft:iron_chain", (1, 21, 9)),
];

/// Имя состояния блока для этой версии игры (свойства `[…]` сохраняются); `None` — переименовывать нечего.
pub fn renamed(state: &str, game: (u32, u32, u32)) -> Option<String> {
    let (name, props) = state.split_at(state.find('[').unwrap_or(state.len()));
    RENAMES.iter().find_map(|&(old, new, since)| match (game >= since, name) {
        (true, n) if n == old => Some(format!("{new}{props}")),
        (false, n) if n == new => Some(format!("{old}{props}")),
        _ => None,
    })
}

/// Постройка с именами блоков той версии игры, куда её ставим. Чего в версии нет совсем (copper_bulb в 1.20.1),
/// не трогаем — это предупреждение о версии.
pub fn for_game<'a>(st: &'a Structure, mc: &str) -> Cow<'a, Structure> {
    let game = super::pack::ver(mc);
    if st.palette.iter().all(|p| renamed(p, game).is_none()) {
        return Cow::Borrowed(st);
    }
    let mut out = st.clone();
    for p in out.palette.iter_mut() {
        if let Some(n) = renamed(p, game) {
            *p = n;
        }
    }
    Cow::Owned(out)
}

/// Режет постройку на части не больше PART по каждой стороне. `keep_air` — «Расчистить место»: всё, что не блок
/// постройки (и воздух, и «пусто»), ставится воздухом — рельеф мира в её объёме убирается целиком. Без него воздух и
/// «пусто» не пишутся и рельеф остаётся; части, где нечего ставить, пропускаются.
///
/// Раньше «пусто» при расчистке пропускалось: у ИИ-строителя пустые клетки хранятся именно так, и в обычном мире
/// природная земля оставалась поверх его поля, а игрок появлялся внутри неё.
pub fn split(st: &Structure, keep_air: bool, data_version: i32) -> Vec<Part> {
    let air = st.palette.iter().position(|p| p == AIR).map(|v| v as u16);
    // Номер «воздуха» для «пусто» при расчистке, когда своего воздуха в палитре нет.
    const CLEAR: u16 = u16::MAX;
    let mut out = Vec::new();
    let dv = if st.data_version > 0 { st.data_version } else { data_version };
    for y0 in (0..st.sy).step_by(PART) {
        for z0 in (0..st.sz).step_by(PART) {
            for x0 in (0..st.sx).step_by(PART) {
                let size = [PART.min(st.sx - x0), PART.min(st.sy - y0), PART.min(st.sz - z0)];
                let mut pal: Vec<u16> = Vec::new();
                let mut local: HashMap<u16, i32> = HashMap::new();
                let mut blocks = Vec::new();
                let mut nbt_at: HashMap<[i32; 3], &Tag> = HashMap::new();
                for (p, t) in &st.block_nbt {
                    if (p[0] as usize) >= x0 && (p[0] as usize) < x0 + size[0] && (p[1] as usize) >= y0 && (p[1] as usize) < y0 + size[1] && (p[2] as usize) >= z0 && (p[2] as usize) < z0 + size[2] {
                        nbt_at.insert([p[0] - x0 as i32, p[1] - y0 as i32, p[2] - z0 as i32], t);
                    }
                }
                let mut solid = false;
                for y in 0..size[1] {
                    for z in 0..size[2] {
                        for x in 0..size[0] {
                            let mut b = st.blocks[st.idx(x0 + x, y0 + y, z0 + z)];
                            if b == 0 && keep_air {
                                b = air.unwrap_or(CLEAR);
                            }
                            if b == 0 || (!keep_air && Some(b) == air) {
                                continue;
                            }
                            solid |= b != CLEAR && Some(b) != air;
                            let n = pal.len() as i32;
                            let id = *local.entry(b).or_insert_with(|| {
                                pal.push(b);
                                n
                            });
                            let pos = [x as i32, y as i32, z as i32];
                            let mut e = vec![("pos", Tag::List(3, pos.iter().map(|v| Tag::Int(*v)).collect())), ("state", Tag::Int(id))];
                            if let Some(t) = nbt_at.get(&pos) {
                                e.push(("nbt", (*t).clone()));
                            }
                            blocks.push(c(e));
                        }
                    }
                }
                let entities: Vec<Tag> = st
                    .entities
                    .iter()
                    .filter(|(p, _)| in_box(p, [x0, y0, z0], size))
                    .map(|(p, t)| {
                        let l = [p[0] - x0 as f64, p[1] - y0 as f64, p[2] - z0 as f64];
                        c(vec![
                            ("pos", Tag::List(6, l.iter().map(|v| Tag::Double(*v)).collect())),
                            ("blockPos", Tag::List(3, l.iter().map(|v| Tag::Int(v.floor() as i32)).collect())),
                            ("nbt", t.clone()),
                        ])
                    })
                    .collect();
                if (!solid && !keep_air) || (blocks.is_empty() && entities.is_empty()) {
                    continue;
                }
                let palette = Tag::List(
                    10,
                    pal.iter()
                        .map(|&b| {
                            let (name, props) = if b == CLEAR { (AIR, Vec::new()) } else { split_state(&st.palette[b as usize]) };
                            let mut e = vec![("Name", s(name))];
                            if !props.is_empty() {
                                e.push(("Properties", c(props.into_iter().map(|(k, v)| (k, s(v))).collect())));
                            }
                            c(e)
                        })
                        .collect(),
                );
                let root = c(vec![
                    ("DataVersion", Tag::Int(dv)),
                    ("size", Tag::List(3, size.iter().map(|v| Tag::Int(*v as i32)).collect())),
                    ("palette", palette),
                    ("blocks", Tag::List(10, blocks)),
                    ("entities", Tag::List(10, entities)),
                ]);
                out.push(Part { index: out.len(), offset: [x0, y0, z0], size, nbt: nbt::write_gzip(b"", &root) });
            }
        }
    }
    out
}

/// Все ячейки сетки частей (сдвиг, размер) — и пустые: расчистке нужен весь объём постройки.
pub fn grid(st: &Structure) -> Vec<([usize; 3], [usize; 3])> {
    let mut out = Vec::new();
    for y0 in (0..st.sy).step_by(PART) {
        for z0 in (0..st.sz).step_by(PART) {
            for x0 in (0..st.sx).step_by(PART) {
                out.push(([x0, y0, z0], [PART.min(st.sx - x0), PART.min(st.sy - y0), PART.min(st.sz - z0)]));
            }
        }
    }
    out
}

/// Часть из одного воздуха размера `size` — первая фаза «Расчистить место».
pub fn air_part(size: [usize; 3], data_version: i32) -> Vec<u8> {
    let mut blocks = Vec::with_capacity(size[0] * size[1] * size[2]);
    for y in 0..size[1] {
        for z in 0..size[2] {
            for x in 0..size[0] {
                let pos = [x as i32, y as i32, z as i32];
                blocks.push(c(vec![("pos", Tag::List(3, pos.iter().map(|v| Tag::Int(*v)).collect())), ("state", Tag::Int(0))]));
            }
        }
    }
    let root = c(vec![
        ("DataVersion", Tag::Int(data_version)),
        ("size", Tag::List(3, size.iter().map(|v| Tag::Int(*v as i32)).collect())),
        ("palette", Tag::List(10, vec![c(vec![("Name", s(AIR))])])),
        ("blocks", Tag::List(10, blocks)),
        ("entities", Tag::List(10, Vec::new())),
    ]);
    nbt::write_gzip(b"", &root)
}

fn in_box(p: &[f64; 3], o: [usize; 3], s: [usize; 3]) -> bool {
    (0..3).all(|i| p[i] >= o[i] as f64 && p[i] < (o[i] + s[i]) as f64)
}

// ---------------------------------------------------------------------------------------------
// Поворот (для превью: Minecraft при `place template` поворачивает сам) и превью VMUW

/// Поворот по часовой на `quarter`×90° вокруг вертикали: новый размер — (sz, sy, sx) при нечётном.
/// Как в игре: CLOCKWISE_90 переводит (x, z) → (−z, x), после сдвига в положительные координаты.
pub fn rotated(st: &Structure, quarter: u8) -> Structure {
    let q = quarter % 4;
    if q == 0 {
        return st.clone();
    }
    let (nx, nz) = if q % 2 == 1 { (st.sz, st.sx) } else { (st.sx, st.sz) };
    let mut out = Structure { sx: nx, sy: st.sy, sz: nz, blocks: vec![0; st.blocks.len()], block_nbt: Vec::new(), entities: Vec::new(), ..st.clone() };
    for y in 0..st.sy {
        for z in 0..st.sz {
            for x in 0..st.sx {
                let (a, b) = rot_xz(x, z, st.sx, st.sz, q);
                out.blocks[(y * nz + b) * nx + a] = st.blocks[st.idx(x, y, z)];
            }
        }
    }
    out
}

pub fn rot_xz(x: usize, z: usize, sx: usize, sz: usize, q: u8) -> (usize, usize) {
    match q % 4 {
        1 => (sz - 1 - z, x),
        2 => (sx - 1 - x, sz - 1 - z),
        3 => (z, sx - 1 - x),
        _ => (x, z),
    }
}

/// VMUW (формат превью Витрины, world_preview.rs): постройка плитками до 64 вокселей с LOD 1/2/4.
pub fn preview(st: &Structure, mc: &str) -> Res<Vec<u8>> {
    let air = st.palette.iter().position(|p| p == AIR);
    // Палитра VMUS: 0 — воздух; плохие для VMUS имена — нейтральным камнем.
    let pal: Vec<String> = st.palette.iter().map(|p| if museum::valid_state(p) { p.clone() } else { "minecraft:stone".into() }).collect();
    for lod in [1usize, 2, 4] {
        let cell = 64 * lod;
        let (tx, ty, tz) = (st.sx.div_ceil(cell), st.sy.div_ceil(cell), st.sz.div_ceil(cell));
        if tx * ty * tz > 128 || st.sx > 1024 || st.sz > 1024 {
            continue;
        }
        let mut tiles = Vec::new();
        for cy in 0..ty {
            for cz in 0..tz {
                for cx in 0..tx {
                    let o = [cx * cell, cy * cell, cz * cell];
                    let size = [0, 1, 2].map(|i| ([st.sx, st.sy, st.sz][i] - o[i]).min(cell).div_ceil(lod));
                    let mut map: HashMap<u16, u16> = HashMap::new();
                    let mut palette = vec![AIR.to_string()];
                    let mut idx = vec![0u16; size[0] * size[1] * size[2]];
                    let mut any = false;
                    for y in 0..size[1] {
                        for z in 0..size[2] {
                            for x in 0..size[0] {
                                // Клетка LOD: верхний непустой блок внутри куба lod³.
                                let mut found = 0u16;
                                'cell: for dy in (0..lod).rev() {
                                    for dz in 0..lod {
                                        for dx in 0..lod {
                                            let (wx, wy, wz) = (o[0] + x * lod + dx, o[1] + y * lod + dy, o[2] + z * lod + dz);
                                            if wx >= st.sx || wy >= st.sy || wz >= st.sz {
                                                continue;
                                            }
                                            let b = st.blocks[st.idx(wx, wy, wz)];
                                            if b != 0 && Some(b as usize) != air {
                                                found = b;
                                                break 'cell;
                                            }
                                        }
                                    }
                                }
                                if found == 0 {
                                    continue;
                                }
                                any = true;
                                let n = palette.len() as u16;
                                let id = *map.entry(found).or_insert_with(|| {
                                    palette.push(pal[found as usize].clone());
                                    n
                                });
                                idx[(y * size[2] + z) * size[0] + x] = id;
                            }
                        }
                    }
                    if !any {
                        continue;
                    }
                    if palette.len() > museum::MAX_PALETTE {
                        return Err("Слишком пёстрая постройка для превью.".into());
                    }
                    let b = museum::Build { sx: size[0], sy: size[1], sz: size[2], title: String::new(), mc: mc.into(), palette, indices: idx };
                    tiles.push((o[0] as u16, o[1] as u16, o[2] as u16, lod as u8, museum::encode(&b)?));
                }
            }
        }
        if tiles.is_empty() {
            return Err("В постройке нет блоков.".into());
        }
        // Область — кратна LOD: крайняя плитка округляется вверх и не должна выходить за неё.
        let (ax, ay, az) = (st.sx.next_multiple_of(lod), st.sy.next_multiple_of(lod), st.sz.next_multiple_of(lod));
        let spawn = ((st.sx / 2) as u16, (ay - 1) as u16, (st.sz / 2) as u16);
        let out = crate::world_preview::encode(ax as u16, ay as u16, az as u16, spawn, &tiles);
        if out.len() <= 6_000_000 {
            return Ok(out);
        }
    }
    Err("Постройка слишком большая для превью — карта покажет только её контур.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Structure {
        let mut st = Structure::empty(3, 2, 2).unwrap();
        st.palette = vec![VOID.into(), AIR.into(), "minecraft:stone".into(), "minecraft:oak_stairs[facing=east,half=bottom]".into()];
        st.blocks = vec![2, 2, 2, 2, 2, 3, 1, 1, 0, 0, 0, 3];
        st.block_nbt.push(([0, 0, 0], c(vec![("id", s("minecraft:chest"))])));
        st.entities.push(([1.5, 1.0, 0.5], c(vec![("id", s("minecraft:armor_stand"))])));
        st.data_version = 3955;
        st
    }

    #[test]
    fn states_are_strict() {
        assert!(valid_state("minecraft:oak_stairs[facing=east,half=bottom]"));
        assert!(valid_state("create:shaft"));
        assert!(!valid_state("minecraft:stone]"));
        assert!(!valid_state("Minecraft:Stone"));
        assert!(!valid_state("minecraft:stone[facing=\"x\"]"));
        assert!(!valid_state("minecraft:stone run say hi"));
        assert!(!valid_state("stone"));
    }

    #[test]
    fn store_roundtrip() {
        let st = sample();
        assert_eq!(load(&store(&st)).unwrap(), st);
        assert!(load(b"garbage").is_err());
    }

    #[test]
    fn vanilla_split_roundtrip() {
        let st = sample();
        let parts = split(&st, true, 3955);
        assert_eq!(parts.len(), 1);
        let (_, root) = nbt::read_gzip(&parts[0].nbt).unwrap();
        let back = from_vanilla(&root).unwrap();
        assert_eq!((back.sx, back.sy, back.sz), (3, 2, 2));
        assert_eq!(back.solid(), st.solid());
        assert_eq!(back.block_nbt.len(), 1);
        assert_eq!(back.entities.len(), 1);
        assert_eq!(back.data_version, 3955);
        // Без воздуха: воздух не пишется, рельеф остаётся.
        let (_, r2) = nbt::read_gzip(&split(&st, false, 3955)[0].nbt).unwrap();
        assert_eq!(list(r2.get("blocks")).len(), st.solid());
    }

    /// Баг из теста «Мельницы»: поле ИИ-строителя на y=65, над ним «пусто» — в обычном мире там оставалась природная
    /// земля (трава на 69), игрок появлялся внутри неё. Расчистка должна ставить воздух и на месте «пусто».
    #[test]
    fn renames_follow_game_version() {
        assert_eq!(renamed("minecraft:short_grass", (1, 20, 1)).as_deref(), Some("minecraft:grass"));
        assert_eq!(renamed("minecraft:grass", (1, 20, 3)).as_deref(), Some("minecraft:short_grass"));
        assert_eq!(renamed("minecraft:short_grass", (1, 21, 1)), None);
        assert_eq!(renamed("minecraft:grass", (1, 20, 2)), None);
        assert_eq!(renamed("minecraft:grass_path", (1, 20, 1)).as_deref(), Some("minecraft:dirt_path"));
        assert_eq!(renamed("minecraft:dirt_path", (1, 16, 5)).as_deref(), Some("minecraft:grass_path"));
        assert_eq!(renamed("minecraft:chain[axis=y,waterlogged=false]", (1, 21, 9)).as_deref(), Some("minecraft:iron_chain[axis=y,waterlogged=false]"));
        assert_eq!(renamed("minecraft:iron_chain[axis=x,waterlogged=false]", (1, 20, 1)).as_deref(), Some("minecraft:chain[axis=x,waterlogged=false]"));
        assert_eq!(renamed("minecraft:grass_block[snowy=false]", (1, 20, 1)), None);
        assert_eq!(renamed("minecraft:copper_bulb[lit=false]", (1, 20, 1)), None, "нового блока в старой версии нет — не переименование");
        let mut st = Structure::empty(1, 1, 1).unwrap();
        st.palette.push("minecraft:stone".into());
        assert!(matches!(for_game(&st, "1.20.1"), Cow::Borrowed(_)));
        st.palette.push("minecraft:short_grass".into());
        let g = for_game(&st, "1.20.1");
        assert_eq!(g.palette[1..], ["minecraft:stone".to_string(), "minecraft:grass".into()]);
        assert_eq!(st.palette[2], "minecraft:short_grass", "исходная постройка не меняется");
    }

    #[test]
    fn clearing_turns_void_into_air_everywhere() {
        // 2×4×2: снизу земля, выше — только «пусто», своего воздуха в палитре нет (как у ИИ-строителя)
        let mut st = Structure::empty(2, 4, 2).unwrap();
        st.palette.push("minecraft:dirt".into());
        for x in 0..2 {
            for z in 0..2 {
                let i = st.idx(x, 0, z);
                st.blocks[i] = 1;
            }
        }
        let parts = split(&st, true, 3465);
        let (_, root) = nbt::read_gzip(&parts[0].nbt).unwrap();
        let pal: Vec<String> = list(root.get("palette")).iter().filter_map(|p| p.get("Name").and_then(Tag::text)).collect();
        let air = pal.iter().position(|n| n == AIR).expect("в палитре части есть воздух") as i32;
        let blocks = list(root.get("blocks"));
        assert_eq!(blocks.len(), 2 * 4 * 2, "каждая клетка объёма записана");
        let airs = blocks.iter().filter(|b| b.get("state") == Some(&Tag::Int(air))).count();
        assert_eq!(airs, 2 * 3 * 2);
        // без расчистки «пусто» не трогает мир
        let (_, keep) = nbt::read_gzip(&split(&st, false, 3465)[0].nbt).unwrap();
        assert_eq!(list(keep.get("blocks")).len(), 4);

        // Пустая сверху часть (над высокой постройкой) при расчистке тоже ставится, а без неё — пропускается.
        let mut tall = Structure::empty(2, PART + 10, 2).unwrap();
        tall.palette.push("minecraft:stone".into());
        tall.blocks[0] = 1;
        assert_eq!(split(&tall, true, 3465).len(), 2);
        assert_eq!(split(&tall, false, 3465).len(), 1);
    }

    #[test]
    fn big_structure_is_cut_into_48_parts() {
        let mut st = Structure::empty(100, 50, 49).unwrap();
        st.palette.push("minecraft:stone".into());
        st.blocks.iter_mut().for_each(|b| *b = 1);
        let parts = split(&st, false, 3955);
        assert_eq!(parts.len(), 3 * 2 * 2);
        assert!(parts.iter().all(|p| p.size.iter().all(|s| *s <= PART)));
        let last = parts.iter().find(|p| p.offset == [96, 48, 48]).unwrap();
        assert_eq!(last.size, [4, 2, 1]);
    }

    #[test]
    fn sponge_v2_and_v3() {
        // 2×1×1: камень и воздух; палитра — карта «состояние → номер», блоки — varint.
        let palette = c(vec![("minecraft:stone", Tag::Int(0)), ("minecraft:air", Tag::Int(1))]);
        let v2 = c(vec![("Version", Tag::Int(2)), ("DataVersion", Tag::Int(3465)), ("Width", Tag::Short(2)), ("Height", Tag::Short(1)), ("Length", Tag::Short(1)), ("Palette", palette.clone()), ("BlockData", Tag::ByteArray(vec![0, 1]))]);
        let a = from_sponge(&v2).unwrap();
        assert_eq!((a.sx, a.solid(), a.data_version), (2, 1, 3465));
        let v3 = c(vec![("Schematic", c(vec![("Version", Tag::Int(3)), ("Width", Tag::Short(2)), ("Height", Tag::Short(1)), ("Length", Tag::Short(1)), ("Blocks", c(vec![("Palette", palette), ("Data", Tag::ByteArray(vec![1, 0]))]))]))]);
        let b = from_sponge(&v3).unwrap();
        assert_eq!(b.palette[b.blocks[1] as usize], "minecraft:stone");
        // Обрыв данных — честная ошибка.
        let bad = c(vec![("Width", Tag::Short(4)), ("Height", Tag::Short(1)), ("Length", Tag::Short(1)), ("Palette", c(vec![("minecraft:stone", Tag::Int(0))])), ("BlockData", Tag::ByteArray(vec![0]))]);
        assert!(from_sponge(&bad).is_err());
    }

    #[test]
    fn litematic_packed_bits_cross_longs() {
        // 5 состояний → 3 бита; 30 блоков = 90 бит: значения переходят через границу long.
        let names = ["minecraft:air", "minecraft:stone", "minecraft:dirt", "minecraft:glass", "minecraft:oak_log[axis=y]"];
        let pal = Tag::List(10, names.iter().map(|n| { let (name, props) = split_state(n); let mut e = vec![("Name", s(name))]; if !props.is_empty() { e.push(("Properties", c(props.into_iter().map(|(k, v)| (k, s(v))).collect()))); } c(e) }).collect());
        let vals: Vec<u64> = (0..30).map(|i| (i % 5) as u64).collect();
        let mut longs = vec![0u64; 2];
        for (i, v) in vals.iter().enumerate() {
            let bit = i * 3;
            longs[bit / 64] |= v << (bit % 64);
            if bit % 64 + 3 > 64 {
                longs[bit / 64 + 1] |= v >> (64 - bit % 64);
            }
        }
        let xyz = |x: i32, y: i32, z: i32| c(vec![("x", Tag::Int(x)), ("y", Tag::Int(y)), ("z", Tag::Int(z))]);
        // Размер по x отрицательный: область идёт «назад» от позиции.
        let region = c(vec![("Position", xyz(10, 0, 0)), ("Size", xyz(-5, 3, 2)), ("BlockStatePalette", pal), ("BlockStates", Tag::LongArray(longs.iter().map(|v| *v as i64).collect()))]);
        let root = c(vec![("MinecraftDataVersion", Tag::Int(3955)), ("Regions", c(vec![("main", region)]))]);
        let st = from_litematic(&root).unwrap();
        assert_eq!((st.sx, st.sy, st.sz), (5, 3, 2));
        for (i, v) in vals.iter().enumerate() {
            let want = names[*v as usize];
            assert_eq!(st.palette[st.blocks[i] as usize], want, "блок {i}");
        }
    }

    #[test]
    fn rotation_matches_minecraft() {
        // CLOCKWISE_90: (x, z) → (−z, x) → со сдвигом: (sz-1-z, x)
        assert_eq!(rot_xz(0, 0, 3, 2, 1), (1, 0));
        assert_eq!(rot_xz(2, 1, 3, 2, 1), (0, 2));
        assert_eq!(rot_xz(2, 1, 3, 2, 2), (0, 0));
        let st = sample();
        let r = rotated(&st, 1);
        assert_eq!((r.sx, r.sz), (2, 3));
        assert_eq!(rotated(&rotated(&r, 2), 1), Structure { block_nbt: vec![], entities: vec![], ..st.clone() });
    }

    #[test]
    fn preview_is_valid_vmuw() {
        let st = sample();
        let v = preview(&st, "1.21.1").unwrap();
        assert_eq!(&v[0..4], b"VMUW");
    }

    #[test]
    fn java_strings() {
        assert_eq!(java_utf8("Ая"), "Ая".as_bytes());
        assert_eq!(java_utf8("\0"), vec![0xC0, 0x80]);
        assert_eq!(java_utf8("😀").len(), 6);
    }
}
