//! Облегчённый 3D-вид мира для Витрины Музея — VMUW v1 (docs/features/cloud-worlds.md §4, сайт —
//! site/lib/museum-world-format.mjs): область вокруг спавна, нарезанная на плитки VMUS v1 (museum.rs). Целый мир в
//! браузер не влезет, поэтому:
//!   • по горизонтали — сетка ячеек 64×64 блока вокруг спавна (по умолчанию 4×4 = 256×256 блоков);
//!   • по вертикали — полоса вокруг поверхности (до 128 блоков), а не вся высота мира;
//!   • LOD: центральные ячейки — блок в блок, следующее кольцо — 2×2×2 блока в одном, дальше — 4×4×4.
//! Читаются только состояния блоков (как у построек Музея): ни сундуков, ни табличек, ни игроков.
//! Поддерживаются миры 1.13+ (палитра состояний в секциях чанка); старые — честный отказ.
use crate::link::world::{nbt, nbt::Tag, region};
use crate::museum::{self, Build};
use crate::util::Res;
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::Path;

const CELL: i32 = 64;
const BAND: i32 = 128;
const MAX_TILES: usize = 128;
const MAX_BYTES: usize = 6_000_000;
const AIR: &str = "minecraft:air";

/// Спавн из level.dat: Data.SpawnX/Y/Z или (1.21.9+) Data.spawn.pos.
pub fn spawn_of(world: &Path) -> Res<(i32, i32, i32)> {
    let raw = fs::read(world.join("level.dat")).map_err(|_| "Не читается level.dat — это точно мир Minecraft?")?;
    let (_, root) = nbt::read_gzip(&raw)?;
    let data = root.get("Data").ok_or("level.dat повреждён.")?;
    let int = |t: Option<&Tag>| match t {
        Some(Tag::Int(v)) => Some(*v),
        _ => None,
    };
    if let (Some(x), Some(y), Some(z)) = (int(data.get("SpawnX")), int(data.get("SpawnY")), int(data.get("SpawnZ"))) {
        return Ok((x, y, z));
    }
    if let Some(Tag::IntArray(p)) = data.get("spawn").and_then(|s| s.get("pos")) {
        if p.len() == 3 {
            return Ok((p[0], p[1], p[2]));
        }
    }
    Ok((0, 64, 0))
}

fn text(t: Option<&Tag>) -> Option<String> {
    t.and_then(Tag::text)
}

/// Состояние блока из записи палитры: `ns:path[k=v,…]` со свойствами по алфавиту; недопустимое имя — None.
fn state_of(entry: &Tag) -> Option<String> {
    let name = text(entry.get("Name"))?;
    let mut props: Vec<(String, String)> = match entry.get("Properties") {
        Some(Tag::Compound(kv)) => kv.iter().filter_map(|(k, v)| Some((String::from_utf8_lossy(k).into_owned(), v.text()?))).collect(),
        _ => Vec::new(),
    };
    props.sort();
    let s = if props.is_empty() { name } else { format!("{name}[{}]", props.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(",")) };
    museum::valid_state(&s).then_some(s)
}

/// Индексы 4096 блоков секции из упакованного массива (1.16+: значения не переходят через границу long).
fn unpack(data: &[i64], palette_len: usize) -> Option<Vec<u16>> {
    if palette_len <= 1 {
        return Some(vec![0; 4096]);
    }
    let bits = (usize::BITS - (palette_len - 1).leading_zeros()).max(4) as usize;
    let per = 64 / bits;
    if data.len() < 4096_usize.div_ceil(per) {
        return None;
    }
    let mask = (1u64 << bits) - 1;
    let mut out = Vec::with_capacity(4096);
    for i in 0..4096 {
        let v = ((data[i / per] as u64) >> ((i % per) * bits)) & mask;
        if v as usize >= palette_len {
            return None;
        }
        out.push(v as u16);
    }
    Some(out)
}

/// Блоки области в одном массиве: x, z — от угла области, y — от низа полосы.
struct Grid {
    y0: i32,
    sx: i32,
    sz: i32,
    sy: i32,
    palette: Vec<String>,
    ids: HashMap<String, u16>,
    cells: Vec<u16>,
    /// Верхний не-воздух в каждой колонке (абсолютный y) — для выбора полосы.
    top: Vec<i32>,
}

impl Grid {
    fn id(&mut self, s: &str) -> u16 {
        if let Some(v) = self.ids.get(s) {
            return *v;
        }
        let v = self.palette.len() as u16;
        self.palette.push(s.to_string());
        self.ids.insert(s.to_string(), v);
        v
    }
}

fn chunk_nbt(kind: u8, data: &[u8]) -> Option<Tag> {
    let mut raw = Vec::new();
    let ok = match kind {
        1 => flate2::read::GzDecoder::new(data).take(64 << 20).read_to_end(&mut raw).is_ok(),
        2 => flate2::read::ZlibDecoder::new(data).take(64 << 20).read_to_end(&mut raw).is_ok(),
        3 => {
            raw = data.to_vec();
            true
        }
        _ => false, // LZ4 (1.20.5+, по желанию сервера) и внешние .mcc — пропуск
    };
    ok.then(|| nbt::read(&raw).ok().map(|(_, t)| t)).flatten()
}

/// Секции чанка: (Y секции, палитра состояний, индексы 4096). 1.18+ — sections/block_states; 1.13–1.17 — Level.Sections.
fn sections(root: &Tag) -> Vec<(i32, Vec<Option<String>>, Vec<u16>)> {
    let (list, new) = match (root.get("sections"), root.get("Level").and_then(|l| l.get("Sections"))) {
        (Some(Tag::List(_, l)), _) => (l, true),
        (_, Some(Tag::List(_, l))) => (l, false),
        _ => return Vec::new(),
    };
    let mut out = Vec::new();
    for s in list {
        let y = match s.get("Y") {
            Some(Tag::Byte(v)) => *v as i32,
            Some(Tag::Int(v)) => *v,
            _ => continue,
        };
        let (pal, data) = if new {
            let Some(bs) = s.get("block_states") else { continue };
            (bs.get("palette"), bs.get("data"))
        } else {
            (s.get("Palette"), s.get("BlockStates"))
        };
        let Some(Tag::List(_, pal)) = pal else { continue };
        if pal.is_empty() || pal.len() > 4096 {
            continue;
        }
        let names: Vec<Option<String>> = pal.iter().map(state_of).collect();
        let idx = match data {
            Some(Tag::LongArray(d)) => unpack(d, pal.len()),
            None if pal.len() == 1 => Some(vec![0; 4096]),
            _ => None,
        };
        if let Some(idx) = idx {
            out.push((y, names, idx));
        }
    }
    out
}

/// Прочитать блоки области [x0, x0+sx) × [z0, z0+sz) по всей высоте; полосу по y выбирает `band`.
fn read_area(world: &Path, x0: i32, z0: i32, sx: i32, sz: i32) -> Res<Grid> {
    // Сначала — вся высота мира (-64…320) крупно не храним: собираем колонки секций по чанкам и сразу пишем в сетку
    // с запасом по высоте, а полосу вырезаем потом.
    let (ymin, ymax) = (-64, 320);
    let sy = ymax - ymin;
    let mut g = Grid { y0: ymin, sx, sz, sy, palette: vec![AIR.into()], ids: HashMap::from([(AIR.to_string(), 0)]), cells: vec![0; (sx * sz * sy) as usize], top: vec![i32::MIN; (sx * sz) as usize] };
    let mut chunks = 0;
    for rx in x0.div_euclid(512)..=(x0 + sx - 1).div_euclid(512) {
        for rz in z0.div_euclid(512)..=(z0 + sz - 1).div_euclid(512) {
            let path = world.join("region").join(format!("r.{rx}.{rz}.mca"));
            let Ok(mut file) = fs::File::open(&path) else { continue };
            let len = file.metadata().map(|m| m.len()).unwrap_or(0);
            let mut head = vec![0u8; 2 * region::SECTOR];
            if file.read_exact(&mut head).is_err() {
                continue;
            }
            let Some(header) = region::Header::parse(&head) else { continue };
            for i in 0..region::CHUNKS {
                let (cx, cz) = (rx * 32 + (i % 32) as i32, rz * 32 + (i / 32) as i32);
                if cx * 16 + 15 < x0 || cx * 16 >= x0 + sx || cz * 16 + 15 < z0 || cz * 16 >= z0 + sz || header.locations[i] == 0 {
                    continue;
                }
                let Some((kind, data)) = region::read_chunk(&mut file, header.locations[i], len) else { continue };
                let Some(root) = chunk_nbt(kind, &data) else { continue };
                chunks += 1;
                for (sy_, names, idx) in sections(&root) {
                    let ids: Vec<u16> = names.iter().map(|n| n.as_deref().map(|s| g.id(s)).unwrap_or(0)).collect();
                    if g.palette.len() > 60_000 {
                        return Err("В мире слишком много разных блоков для превью.".into());
                    }
                    for (k, v) in idx.iter().enumerate() {
                        let id = ids[*v as usize];
                        if id == 0 {
                            continue;
                        }
                        let (lx, ly, lz) = ((k % 16) as i32, (k / 256) as i32, ((k / 16) % 16) as i32);
                        let (x, y, z) = (cx * 16 + lx - x0, sy_ * 16 + ly - ymin, cz * 16 + lz - z0);
                        if x < 0 || z < 0 || x >= sx || z >= sz || y < 0 || y >= sy {
                            continue;
                        }
                        g.cells[((y * sz + z) * sx + x) as usize] = id;
                        let t = &mut g.top[(z * sx + x) as usize];
                        *t = (*t).max(y + ymin);
                    }
                }
            }
        }
    }
    if chunks == 0 {
        return Err("Вокруг спавна нет прочитанных чанков (мир пустой, старше 1.13 или сжат LZ4).".into());
    }
    Ok(g)
}

/// Полоса высот: от «низа» поверхности (10-й процентиль колонок минус 12) до верха построек, не выше BAND.
fn band(g: &Grid) -> (i32, i32) {
    let mut tops: Vec<i32> = g.top.iter().copied().filter(|t| *t != i32::MIN).collect();
    if tops.is_empty() {
        return (g.y0, g.y0 + 1);
    }
    tops.sort_unstable();
    let low = tops[tops.len() / 10] - 12;
    let high = (*tops.last().unwrap_or(&low) + 1).min(low + BAND);
    (low.max(g.y0), high.max(low + 1))
}

fn bad_for_lod(s: &str) -> bool {
    s.contains("water") || s.contains("lava") || s.contains("air")
}

/// Плитка: блоки [x, x+w) × [y, y+h) × [z, z+d) с шагом lod; на ячейку lod³ — самый верхний твёрдый блок (иначе любой).
fn tile(g: &Grid, (x, y, z): (i32, i32, i32), (w, h, d): (i32, i32, i32), lod: i32, mc: &str) -> Option<Build> {
    let (sx, sy, sz) = ((w / lod) as usize, (h / lod).max(1) as usize, (d / lod) as usize);
    let mut local: HashMap<u16, u16> = HashMap::from([(0, 0)]);
    let mut palette = vec![AIR.to_string()];
    let mut indices = vec![0u16; sx * sy * sz];
    let at = |xx: i32, yy: i32, zz: i32| -> u16 {
        if xx < 0 || zz < 0 || yy < 0 || xx >= g.sx || zz >= g.sz || yy >= g.sy {
            0
        } else {
            g.cells[((yy * g.sz + zz) * g.sx + xx) as usize]
        }
    };
    let mut any = false;
    for vy in 0..sy as i32 {
        for vz in 0..sz as i32 {
            for vx in 0..sx as i32 {
                let mut pick = 0u16;
                'cell: for dy in (0..lod).rev() {
                    for dz in 0..lod {
                        for dx in 0..lod {
                            let v = at(x + vx * lod + dx, y - g.y0 + vy * lod + dy, z + vz * lod + dz);
                            if v != 0 {
                                if pick == 0 {
                                    pick = v;
                                }
                                if !bad_for_lod(&g.palette[v as usize]) {
                                    pick = v;
                                    break 'cell;
                                }
                            }
                        }
                    }
                }
                if pick == 0 {
                    continue;
                }
                let n = palette.len() as u16;
                let li = *local.entry(pick).or_insert_with(|| {
                    palette.push(g.palette[pick as usize].clone());
                    n
                });
                if palette.len() > museum::MAX_PALETTE {
                    return None;
                }
                indices[((vy as usize * sz) + vz as usize) * sx + vx as usize] = li;
                any = true;
            }
        }
    }
    any.then(|| Build { sx, sy, sz, title: String::new(), mc: mc.to_string(), palette, indices })
}

fn mc_of(world: &Path) -> String {
    let raw = fs::read(world.join("level.dat")).unwrap_or_default();
    let v = nbt::read_gzip(&raw).ok().and_then(|(_, r)| r.get("Data").and_then(|d| d.get("Version")).and_then(|v| text(v.get("Name"))));
    v.filter(|s| !s.is_empty() && s.len() <= 16 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')).map(|s| s.to_ascii_lowercase()).unwrap_or_else(|| "1.21".into())
}

/// VMUW: область вокруг спавна радиусом `radius` блоков (округляется до ячеек 64; 64…192).
pub fn build(world: &Path, radius: u32) -> Res<Vec<u8>> {
    if !world.join("level.dat").is_file() {
        return Err("Мир не найден.".into());
    }
    let (spx, spy, spz) = spawn_of(world)?;
    let n = ((radius.clamp(64, 128) as i32 * 2) / CELL).max(2);
    let side = n * CELL;
    let (x0, z0) = (spx.div_euclid(16) * 16 - side / 2, spz.div_euclid(16) * 16 - side / 2);
    let g = read_area(world, x0, z0, side, side)?;
    let (lo, hi) = band(&g);
    let height = hi - lo;
    let mc = mc_of(world);
    let mut tiles: Vec<(u16, u16, u16, u8, Vec<u8>)> = Vec::new();
    let center = (n - 1) as f32 / 2.0;
    for cz in 0..n {
        for cx in 0..n {
            let ring = ((cx as f32 - center).abs().max((cz as f32 - center).abs()) - 0.5).ceil().max(0.0) as i32;
            let lod = match ring {
                0 => 1,
                1 => 2,
                _ => 4,
            };
            // По высоте плитка — не больше 64 вокселей: при lod 1 полоса режется на части по 64 блока.
            let step = 64 * lod;
            let mut y = lo;
            while y < hi {
                let h = (hi - y).min(step);
                let h = h - h % lod;
                if h <= 0 {
                    break;
                }
                if let Some(b) = tile(&g, (cx * CELL, y, cz * CELL), (CELL, h, CELL), lod, &mc) {
                    tiles.push(((cx * CELL) as u16, (y - lo) as u16, (cz * CELL) as u16, lod as u8, museum::encode(&b)?));
                }
                y += h;
            }
        }
    }
    if tiles.is_empty() {
        return Err("Вокруг спавна пусто — превью не из чего сделать.".into());
    }
    tiles.truncate(MAX_TILES);
    let spawn = ((spx - x0).clamp(0, side - 1) as u16, (spy - lo).clamp(0, height - 1) as u16, (spz - z0).clamp(0, side - 1) as u16);
    let out = encode(side as u16, height as u16, side as u16, spawn, &tiles);
    if out.len() > MAX_BYTES {
        return Err("Превью мира вышло больше 6 МБ — уменьши область.".into());
    }
    Ok(out)
}

/// Контейнер VMUW (формат — в шапке site/lib/museum-world-format.mjs).
pub fn encode(ax: u16, ay: u16, az: u16, spawn: (u16, u16, u16), tiles: &[(u16, u16, u16, u8, Vec<u8>)]) -> Vec<u8> {
    let mut b = b"VMUW".to_vec();
    b.extend([1u8, 0]);
    for v in [ax, ay, az, spawn.0, spawn.1, spawn.2, tiles.len() as u16] {
        b.extend(v.to_le_bytes());
    }
    for (ox, oy, oz, lod, vmus) in tiles {
        for v in [*ox, *oy, *oz] {
            b.extend(v.to_le_bytes());
        }
        b.push(*lod);
        b.extend((vmus.len() as u32).to_le_bytes());
        b.extend(vmus);
    }
    let crc = museum::crc32(&b);
    b.extend(crc.to_le_bytes());
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn s(v: &str) -> Tag {
        Tag::String(v.as_bytes().to_vec())
    }
    fn c(kv: Vec<(&str, Tag)>) -> Tag {
        Tag::Compound(kv.into_iter().map(|(k, v)| (k.as_bytes().to_vec(), v)).collect())
    }
    fn pack(idx: &[u16], bits: usize) -> Vec<i64> {
        let per = 64 / bits;
        let mut out = vec![0i64; 4096usize.div_ceil(per)];
        for (i, v) in idx.iter().enumerate() {
            out[i / per] |= ((*v as u64) << ((i % per) * bits)) as i64;
        }
        out
    }
    /// Чанк 1.18+: секция Y=4 (y 64…79): пол из камня на y=64, дубовые ступеньки на y=65 в углу.
    fn chunk(cx: i32, cz: i32) -> Vec<u8> {
        let mut idx = vec![0u16; 4096];
        for i in 0..256 {
            idx[i] = 1;
        }
        idx[256] = 2;
        let palette = Tag::List(10, vec![c(vec![("Name", s("minecraft:air"))]), c(vec![("Name", s("minecraft:stone"))]), c(vec![("Name", s("minecraft:oak_stairs")), ("Properties", c(vec![("half", s("bottom")), ("facing", s("east"))]))])]);
        let root = c(vec![
            ("DataVersion", Tag::Int(4189)),
            ("xPos", Tag::Int(cx)),
            ("zPos", Tag::Int(cz)),
            ("sections", Tag::List(10, vec![c(vec![("Y", Tag::Byte(4)), ("block_states", c(vec![("palette", palette), ("data", Tag::LongArray(pack(&idx, 4)))]))])])),
        ]);
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(&nbt::write(b"", &root)).unwrap();
        z.finish().unwrap()
    }

    #[test]
    fn unpack_matches_minecraft_layout() {
        let idx: Vec<u16> = (0..4096).map(|i| (i % 17) as u16).collect();
        assert_eq!(unpack(&pack(&idx, 5), 17).unwrap(), idx);
        assert!(unpack(&pack(&idx, 5), 10).is_none(), "индекс вне палитры");
    }

    #[test]
    fn builds_tiles_around_spawn() {
        let root = std::env::temp_dir().join(format!("vorda-wp-{}-{}", std::process::id(), crate::util::time_ms()));
        let world = root.join("Мир");
        fs::create_dir_all(world.join("region")).unwrap();
        let level = c(vec![("Data", c(vec![("SpawnX", Tag::Int(8)), ("SpawnY", Tag::Int(65)), ("SpawnZ", Tag::Int(8)), ("Version", c(vec![("Name", s("1.21.11"))]))]))]);
        fs::write(world.join("level.dat"), nbt::write_gzip(b"", &level)).unwrap();
        // Чанки -4…3 по обеим осям — область 128×128 вокруг спавна (регионы r.-1.-1 … r.0.0).
        for (rx, rz) in [(-1, -1), (-1, 0), (0, -1), (0, 0)] {
            let mut chunks = vec![None; region::CHUNKS];
            for (i, slot) in chunks.iter_mut().enumerate() {
                let (cx, cz) = (rx * 32 + (i % 32) as i32, rz * 32 + (i / 32) as i32);
                if (-4..4).contains(&cx) && (-4..4).contains(&cz) {
                    *slot = Some(region::Chunk { stamp: 1, kind: 2, data: chunk(cx, cz) });
                }
            }
            fs::write(world.join("region").join(format!("r.{rx}.{rz}.mca")), region::write(&chunks)).unwrap();
        }
        assert_eq!(spawn_of(&world).unwrap(), (8, 65, 8));
        let v = build(&world, 64).unwrap();
        assert_eq!(&v[..4], b"VMUW");
        let crc = u32::from_le_bytes(v[v.len() - 4..].try_into().unwrap());
        assert_eq!(crc, museum::crc32(&v[..v.len() - 4]));
        let ax = u16::from_le_bytes([v[6], v[7]]);
        let n = u16::from_le_bytes([v[18], v[19]]) as usize;
        assert_eq!(ax, 128);
        assert!(n >= 1);
        // Каждая плитка — настоящий VMUS: строгий разбор museum.rs, есть камень и ступеньки со свойствами по алфавиту.
        let mut o = 20;
        let mut seen = Vec::new();
        for _ in 0..n {
            let lod = v[o + 6];
            let len = u32::from_le_bytes(v[o + 7..o + 11].try_into().unwrap()) as usize;
            let b = museum::decode(&v[o + 11..o + 11 + len]).unwrap();
            assert_eq!(lod, 1, "при 2×2 ячейках все — центральные");
            seen.extend(b.palette);
            o += 11 + len;
        }
        assert_eq!(o, v.len() - 4);
        assert!(seen.contains(&"minecraft:stone".to_string()));
        assert!(seen.contains(&"minecraft:oak_stairs[facing=east,half=bottom]".to_string()));
        let _ = fs::remove_dir_all(root);
    }
}
