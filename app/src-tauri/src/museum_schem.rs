//! «Поставить себе»: постройка из Музея → схема Sponge Schematic v2 (`.schem`) в папку сборки.
//!
//! Схему открывают WorldEdit/FAWE (`//schem load <имя>`) и Litematica (Загрузить схему → .schem). В VMUS только
//! состояния блоков, поэтому и в схеме только палитра и блоки: ни сундуков, ни табличек, ни сущностей (их там нет).
//! Порядок блоков у VMUS и Sponge один и тот же — `(y * длина + z) * ширина + x`.
//! Пишем в `instances/<сборка>/schematics/` (Litematica) и, если в сборке есть WorldEdit, в
//! `config/worldedit/schematics/`. Имя файла — латиница, цифры, `_` и `-`: команды WorldEdit и чужие ОС не споткнутся.
use crate::{museum, runtime::Layout, util, Core, Res};
use flate2::{write::GzEncoder, Compression};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::State;

/// Версия данных Minecraft для схемы: WorldEdit обновляет старые схемы сам, а слишком новую может не открыть,
/// поэтому для неизвестной версии берём последнюю известную.
pub fn data_version(mc: &str) -> i32 {
    const KNOWN: &[(&str, i32)] = &[
        ("1.20", 3463), ("1.20.1", 3465), ("1.20.2", 3578), ("1.20.3", 3698), ("1.20.4", 3700), ("1.20.5", 3837), ("1.20.6", 3839),
        ("1.21", 3953), ("1.21.1", 3955), ("1.21.2", 4080), ("1.21.3", 4082), ("1.21.4", 4189), ("1.21.5", 4325), ("1.21.6", 4435),
        ("1.21.7", 4438), ("1.21.8", 4440),
    ];
    if let Some((_, v)) = KNOWN.iter().find(|(name, _)| *name == mc) {
        return *v;
    }
    let old = mc.strip_prefix("1.").and_then(|r| r.split('.').next()).and_then(|m| m.parse::<u32>().ok()).is_some_and(|m| m < 20);
    if old { 3465 } else { 4440 }
}

// ---- NBT (только нужные теги) ----
fn put_str(out: &mut Vec<u8>, s: &str) {
    let b = s.as_bytes();
    out.extend_from_slice(&(b.len().min(u16::MAX as usize) as u16).to_be_bytes());
    out.extend_from_slice(&b[..b.len().min(u16::MAX as usize)]);
}
fn tag(out: &mut Vec<u8>, kind: u8, name: &str) {
    out.push(kind);
    put_str(out, name);
}
fn int(out: &mut Vec<u8>, name: &str, v: i32) {
    tag(out, 3, name);
    out.extend_from_slice(&v.to_be_bytes());
}
fn short(out: &mut Vec<u8>, name: &str, v: i16) {
    tag(out, 2, name);
    out.extend_from_slice(&v.to_be_bytes());
}

/// Постройка → несжатый NBT схемы.
pub fn schem_nbt(b: &museum::Build, name: &str) -> Vec<u8> {
    let mut out = Vec::new();
    tag(&mut out, 10, "Schematic");
    int(&mut out, "Version", 2);
    int(&mut out, "DataVersion", data_version(&b.mc));
    short(&mut out, "Width", b.sx as i16);
    short(&mut out, "Height", b.sy as i16);
    short(&mut out, "Length", b.sz as i16);
    int(&mut out, "PaletteMax", b.palette.len() as i32);
    tag(&mut out, 10, "Palette");
    for (i, state) in b.palette.iter().enumerate() {
        // Нулевая запись VMUS — воздух, как бы она ни называлась.
        int(&mut out, if i == 0 { "minecraft:air" } else { state }, i as i32);
    }
    out.push(0);
    let mut data = Vec::with_capacity(b.indices.len());
    for &v in &b.indices {
        let mut v = v as u32;
        loop {
            if v < 0x80 {
                data.push(v as u8);
                break;
            }
            data.push((v as u8 & 0x7f) | 0x80);
            v >>= 7;
        }
    }
    tag(&mut out, 7, "BlockData");
    out.extend_from_slice(&(data.len() as i32).to_be_bytes());
    out.extend_from_slice(&data);
    tag(&mut out, 11, "Offset");
    out.extend_from_slice(&3i32.to_be_bytes());
    out.extend_from_slice(&[0u8; 12]);
    tag(&mut out, 10, "Metadata");
    tag(&mut out, 8, "Name");
    put_str(&mut out, name);
    tag(&mut out, 8, "Author");
    put_str(&mut out, "VORDA Музей");
    out.push(0);
    out.push(0);
    out
}

pub fn file_stem(title: &str, id: &str) -> String {
    let t: String = title.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
    let t = t.split('_').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("_");
    let id: String = id.chars().filter(|c| c.is_ascii_alphanumeric()).take(8).collect();
    let base = if t.len() >= 3 { t.chars().take(32).collect() } else { "build".to_string() };
    format!("vorda_{base}_{}", if id.is_empty() { "x".into() } else { id.to_ascii_lowercase() })
}

fn unbase64(s: &str) -> Option<Vec<u8>> {
    let val = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let s = s.trim_end_matches('=').as_bytes();
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    for chunk in s.chunks(4) {
        let v: Vec<u8> = chunk.iter().map(|c| val(*c)).collect::<Option<_>>()?;
        if v.len() < 2 {
            return None;
        }
        out.push(v[0] << 2 | v[1] >> 4);
        if v.len() > 2 {
            out.push(v[1] << 4 | v[2] >> 2);
        }
        if v.len() > 3 {
            out.push(v[2] << 6 | v[3]);
        }
    }
    Some(out)
}

/// Записать схему в сборку. Возвращает пути записанных файлов.
pub fn export(layout: &Layout, slug: &str, data: &str, id: &str) -> Res<Vec<String>> {
    if !util::valid_slug(slug) {
        return Err("Сборка не найдена.".into());
    }
    let dir = layout.instances().join(slug);
    if !util::real_dir(&dir) {
        return Err("Сборка не найдена.".into());
    }
    if data.len() > museum::MAX_FILE * 4 / 3 + 8 {
        return Err("Файл постройки больше 300 КБ.".into());
    }
    let raw = unbase64(data).ok_or("Файл постройки повреждён.")?;
    let build = museum::decode(&raw)?;
    let mut gz = GzEncoder::new(Vec::new(), Compression::default());
    gz.write_all(&schem_nbt(&build, &build.title)).map_err(|_| "Не удалось собрать схему.")?;
    let bytes = gz.finish().map_err(|_| "Не удалось собрать схему.")?;
    let name = format!("{}.schem", file_stem(&build.title, id));
    let mut targets: Vec<PathBuf> = vec![dir.join("schematics")];
    if util::real_dir(&dir.join("config").join("worldedit")) {
        targets.push(dir.join("config").join("worldedit").join("schematics"));
    }
    let mut written = Vec::new();
    for t in targets {
        if fs::symlink_metadata(&t).is_ok_and(|m| m.file_type().is_symlink()) {
            continue;
        }
        fs::create_dir_all(&t).map_err(|_| "Не удалось создать папку schematics в сборке.")?;
        let file = t.join(&name);
        fs::write(&file, &bytes).map_err(|_| "Не удалось записать схему.")?;
        written.push(file.display().to_string());
    }
    Ok(written)
}

#[tauri::command]
pub async fn museum_export_schem(core: State<'_, Arc<Core>>, slug: String, data: String, id: String) -> Res<Vec<String>> {
    if !museum::ENABLED {
        return Err("unknown command".into());
    }
    let core = core.inner().clone();
    crate::blocking(move || export(&core.layout()?, &slug, &data, &id)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn sample() -> museum::Build {
        museum::Build { sx: 2, sy: 1, sz: 2, title: "Домик".into(), mc: "1.21.1".into(), palette: vec!["minecraft:air".into(), "minecraft:oak_stairs[facing=east,half=bottom]".into()], indices: vec![0, 1, 1, 0] }
    }

    #[test]
    fn nbt_has_sponge_v2_fields_and_varint_data() {
        let n = schem_nbt(&sample(), "Домик");
        assert_eq!(&n[..12], b"\x0a\x00\x09Schematic");
        let has = |needle: &[u8]| n.windows(needle.len()).any(|w| w == needle);
        assert!(has(b"PaletteMax"));
        assert!(has(b"minecraft:oak_stairs[facing=east,half=bottom]"));
        // BlockData: длина 4, затем 0 1 1 0
        assert!(has(&[0, 9, b'B', b'l', b'o', b'c', b'k', b'D', b'a', b't', b'a', 0, 0, 0, 4, 0, 1, 1, 0]));
        assert_eq!(*n.last().unwrap(), 0);
    }

    #[test]
    fn big_palette_index_is_varint() {
        let mut b = sample();
        b.palette = (0..300).map(|i| if i == 0 { "minecraft:air".into() } else { format!("minecraft:b{i}") }).collect();
        b.indices = vec![299, 0, 1, 2];
        let n = schem_nbt(&b, "x");
        assert!(n.windows(4).any(|w| w == [0xab, 0x02, 0, 1]), "299 = 0xAB 0x02");
    }

    #[test]
    fn names_and_versions() {
        assert_eq!(file_stem("Мой дом", "AbC-123456789"), "vorda_build_abc12345");
        assert_eq!(file_stem("Castle of Snow!", "id"), "vorda_castle_of_snow_id");
        assert_eq!(data_version("1.21.1"), 3955);
        assert_eq!(data_version("26.1"), 4440);
        assert_eq!(data_version("1.16.5"), 3465);
        assert_eq!(unbase64("aGVsbG8="), Some(b"hello".to_vec()));
        assert_eq!(unbase64("a$"), None);
    }

    #[test]
    fn hall_routes_follow_the_museum_flag() {
        use crate::account::route_allowed as ok;
        let id = "AbCdEfGhIjKlMnOpQrStUv";
        for (m, r) in [("GET", "museum/feed?kind=shot&sort=top"), ("GET", "museum/week"), ("GET", "museum/contests"), ("POST", "museum/media"),
            ("GET", &format!("museum/media/{id}") as &str), ("POST", &format!("museum/media/{id}/like")), ("POST", "museum/contests/mc_1/vote"), ("GET", "museum/author/u-1")] {
            assert_eq!(ok(m, r), museum::ENABLED, "{m} {r}");
        }
        assert!(!ok("GET", "museum/media") && !ok("POST", "museum/media/short/like") && !ok("POST", "museum/contests/x/drop"));
    }

    #[test]
    fn gzip_round_trip() {
        let mut gz = GzEncoder::new(Vec::new(), Compression::default());
        gz.write_all(&schem_nbt(&sample(), "t")).unwrap();
        let mut back = Vec::new();
        flate2::read::GzDecoder::new(&gz.finish().unwrap()[..]).read_to_end(&mut back).unwrap();
        assert_eq!(back, schem_nbt(&sample(), "t"));
    }
}
