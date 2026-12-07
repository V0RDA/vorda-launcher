//! «Музей построек» (docs/features/museum.md): снимки построек из игры и текстуры для просмотра.
//!
//! * Формат VMUS v1 — строгий разбор и сборка (те же правила, что в моде, на сайте и в интерфейсе; общие образцы —
//!   `docs/features/museum-samples/`). Каждая длина проверяется до чтения, распаковка — ровно в ожидаемый размер.
//! * Снимки лежат в `instances/<сборка>/vorda-museum/*.vmus` (их пишет VORDA Nexus по клавише O).
//! * Текстуры НЕ приходят с сервера: ядро читает `assets/<ns>/blockstates → models → textures` из `client.jar`
//!   и модов, которые уже есть на этом ПК. Нет файла — блок рисуется нейтральным цветом.

use crate::{runtime::Layout, util, Core, Res};
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::UNIX_EPOCH;
use tauri::State;

pub const VERSION: u8 = 1;
pub const MAX_SIDE: usize = 64;
pub const MAX_PALETTE: usize = 4096;
pub const MAX_FILE: usize = 300_000;
pub const MAX_PACKED: usize = 262_144;
pub const MAX_ENTRY: usize = 200;
pub const MAX_TITLE_BYTES: usize = 96;
pub const MAX_TITLE_CHARS: usize = 48;
const BROKEN: &str = "Файл постройки повреждён.";
const FOLDER: &str = "vorda-museum";

/// Сюрприз к обновлению 01.12: музей включается только в сборке с переменной окружения `VORDA_MUSEUM=1`
/// (вместе с `VITE_VORDA_MUSEUM=1` для интерфейса). В обычной сборке команды отвечают «нет такой функции»,
/// а маршруты `museum/*` закрыты в белом списке `vorda_api`.
pub const ENABLED: bool = match option_env!("VORDA_MUSEUM") {
    Some(v) => v.len() == 1 && v.as_bytes()[0] == b'1',
    None => false,
};
const OFF: &str = "unknown command";

// ---------------------------------------------------------------------------------------------
// Формат VMUS v1

#[derive(Debug, Clone, PartialEq)]
pub struct Build {
    pub sx: usize,
    pub sy: usize,
    pub sz: usize,
    pub title: String,
    pub mc: String,
    pub palette: Vec<String>,
    /// Порядок `(y * sz + z) * sx + x`; 0 — воздух.
    pub indices: Vec<u16>,
}

impl Build {
    pub fn blocks(&self) -> usize {
        self.indices.iter().filter(|v| **v != 0).count()
    }
    /// Отпечаток для сверки между языками: FNV-1a по строкам состояний всех блоков, после каждой — 0x0A.
    pub fn fingerprint(&self) -> String {
        let mut h: u32 = 0x811c9dc5;
        for &v in &self.indices {
            for b in self.palette[v as usize].bytes().chain(std::iter::once(b'\n')) {
                h ^= b as u32;
                h = h.wrapping_mul(0x01000193);
            }
        }
        format!("{h:08x}")
    }
}

fn is_ns(s: &str) -> bool {
    (1..=32).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b))
}
fn is_path(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_./-".contains(&b))
        && !s.contains("..")
        && !s.starts_with('/')
        && !s.ends_with('/')
        && !s.contains("//")
}
fn is_word(s: &str) -> bool {
    (1..=32).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// `ns:path` или `ns:path[k=v,…]`: печатный ASCII, свойства по алфавиту и без повторов, ≤ 200 байт.
pub fn valid_state(s: &str) -> bool {
    if s.len() < 3 || s.len() > MAX_ENTRY || !s.bytes().all(|b| (0x21..=0x7e).contains(&b)) {
        return false;
    }
    let (head, props) = match s.find('[') {
        Some(i) => {
            if !s.ends_with(']') {
                return false;
            }
            (&s[..i], Some(&s[i + 1..s.len() - 1]))
        }
        None => (s, None),
    };
    let Some((ns, path)) = head.split_once(':') else { return false };
    if !is_ns(ns) || !is_path(path) {
        return false;
    }
    let Some(props) = props else { return true };
    if props.is_empty() {
        return false;
    }
    let pairs: Vec<&str> = props.split(',').collect();
    if pairs.len() > 16 {
        return false;
    }
    let mut prev = "";
    for p in pairs {
        let Some((k, v)) = p.split_once('=') else { return false };
        if !is_word(k) || !is_word(v) || k <= prev {
            return false;
        }
        prev = k;
    }
    true
}

fn hidden_char(c: char) -> bool {
    matches!(c as u32, 0x00..=0x1f | 0x7f..=0x9f | 0x200b..=0x200f | 0x202a..=0x202e | 0x2060..=0x2069 | 0xfeff)
}

/// Название: одиночные пробелы, без управляющих и «невидимых» символов, ≤ 48 символов и ≤ 96 байт.
/// (NFC-нормализацию делает интерфейс перед вызовом: в ядре нет таблиц Unicode.)
pub fn clean_title(t: &str) -> Res<String> {
    let s = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().any(hidden_char) {
        return Err("В названии есть недопустимые символы.".into());
    }
    if s.chars().count() > MAX_TITLE_CHARS || s.len() > MAX_TITLE_BYTES {
        return Err("Название длиннее 48 символов.".into());
    }
    Ok(s)
}

pub(crate) fn crc32(b: &[u8]) -> u32 {
    static TABLE: OnceLock<[u32; 256]> = OnceLock::new();
    let t = TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (n, slot) in t.iter_mut().enumerate() {
            let mut c = n as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xedb88320 ^ (c >> 1) } else { c >> 1 };
            }
            *slot = c;
        }
        t
    });
    let mut c = 0xffffffffu32;
    for &x in b {
        c = t[((c ^ x as u32) & 0xff) as usize] ^ (c >> 8);
    }
    c ^ 0xffffffff
}

/// zlib ровно в `want` байт: больше — «бомба» (обрываем на первом лишнем байте), меньше — обрыв, хвост — мусор.
fn inflate_exact(packed: &[u8], want: usize) -> Res<Vec<u8>> {
    let mut dec = flate2::read::ZlibDecoder::new(packed);
    let mut out = Vec::with_capacity(want);
    (&mut dec).take(want as u64 + 1).read_to_end(&mut out).map_err(|_| BROKEN.to_string())?;
    if out.len() > want {
        return Err("Постройка распаковывается больше заявленного размера.".into());
    }
    if out.len() != want || dec.total_in() != packed.len() as u64 {
        return Err(BROKEN.into());
    }
    Ok(out)
}

/// Строгий разбор VMUS v1.
pub fn decode(b: &[u8]) -> Res<Build> {
    if b.len() > MAX_FILE {
        return Err("Файл постройки больше 300 КБ.".into());
    }
    if b.len() < 20 {
        return Err(BROKEN.into());
    }
    if &b[..4] != b"VMUS" {
        return Err("Это не файл постройки VORDA.".into());
    }
    if b[4] != VERSION {
        return Err("Постройка сохранена в новой версии формата. Обнови лаунчер.".into());
    }
    let end = b.len() - 4;
    if crc32(&b[..end]) != u32::from_le_bytes([b[end], b[end + 1], b[end + 2], b[end + 3]]) || b[5] != 0 {
        return Err(BROKEN.into());
    }
    let (sx, sy, sz) = (b[6] as usize, b[7] as usize, b[8] as usize);
    if [sx, sy, sz].iter().any(|s| !(1..=MAX_SIDE).contains(s)) {
        return Err("Постройка больше 64 блоков по одной из сторон.".into());
    }
    let mut at = 9usize;
    let take = |at: &mut usize, n: usize| -> Res<std::ops::Range<usize>> {
        if *at + n > end {
            return Err(BROKEN.into());
        }
        let r = *at..*at + n;
        *at += n;
        Ok(r)
    };
    let r = take(&mut at, 2)?;
    let n = u16::from_le_bytes([b[r.start], b[r.start + 1]]) as usize;
    if !(1..=MAX_PALETTE).contains(&n) {
        return Err("В постройке слишком много разных блоков.".into());
    }
    let tl = b[take(&mut at, 1)?.start] as usize;
    if tl > MAX_TITLE_BYTES {
        return Err(BROKEN.into());
    }
    let title = std::str::from_utf8(&b[take(&mut at, tl)?]).map_err(|_| BROKEN.to_string())?.to_string();
    if clean_title(&title).ok().as_deref() != Some(title.as_str()) {
        return Err(BROKEN.into());
    }
    let ml = b[take(&mut at, 1)?.start] as usize;
    let mc = std::str::from_utf8(&b[take(&mut at, ml)?]).map_err(|_| BROKEN.to_string())?.to_string();
    if !(1..=16).contains(&mc.len()) || !mc.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'.' || c == b'-') {
        return Err(BROKEN.into());
    }
    let mut palette = Vec::with_capacity(n);
    let mut seen = HashSet::with_capacity(n);
    for _ in 0..n {
        let l = b[take(&mut at, 1)?.start] as usize;
        let s = std::str::from_utf8(&b[take(&mut at, l)?]).map_err(|_| BROKEN.to_string())?;
        if !valid_state(s) || !seen.insert(s) {
            return Err("В постройке есть блок с недопустимым именем.".into());
        }
        palette.push(s.to_string());
    }
    if palette[0] != "minecraft:air" {
        return Err(BROKEN.into());
    }
    let r = take(&mut at, 4)?;
    let pl = u32::from_le_bytes([b[r.start], b[r.start + 1], b[r.start + 2], b[r.start + 3]]) as usize;
    if !(1..=MAX_PACKED).contains(&pl) || at + pl != end {
        return Err(BROKEN.into());
    }
    let count = sx * sy * sz;
    let w = if n <= 256 { 1 } else { 2 };
    let raw = inflate_exact(&b[at..end], count * w)?;
    let indices: Vec<u16> = if w == 1 { raw.iter().map(|v| *v as u16).collect() } else { raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect() };
    if indices.iter().any(|v| *v as usize >= n) {
        return Err(BROKEN.into());
    }
    let build = Build { sx, sy, sz, title, mc, palette, indices };
    if build.blocks() == 0 {
        return Err("Постройка пустая.".into());
    }
    Ok(build)
}

/// Сборка VMUS по тем же правилам (используется при переименовании снимка).
pub fn encode(m: &Build) -> Res<Vec<u8>> {
    use std::io::Write;
    if [m.sx, m.sy, m.sz].iter().any(|s| !(1..=MAX_SIDE).contains(s)) || m.palette.is_empty() || m.palette.len() > MAX_PALETTE || m.palette[0] != "minecraft:air" {
        return Err(BROKEN.into());
    }
    if m.palette.iter().collect::<HashSet<_>>().len() != m.palette.len() || !m.palette.iter().all(|s| valid_state(s)) {
        return Err("В постройке есть блок с недопустимым именем.".into());
    }
    let title = clean_title(&m.title)?;
    let count = m.sx * m.sy * m.sz;
    if m.indices.len() != count || m.indices.iter().any(|v| *v as usize >= m.palette.len()) {
        return Err(BROKEN.into());
    }
    let mut raw = Vec::with_capacity(count * 2);
    for &v in &m.indices {
        if m.palette.len() <= 256 {
            raw.push(v as u8);
        } else {
            raw.extend_from_slice(&v.to_le_bytes());
        }
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    z.write_all(&raw).map_err(|e| e.to_string())?;
    let packed = z.finish().map_err(|e| e.to_string())?;
    if packed.len() > MAX_PACKED {
        return Err("Постройка слишком пёстрая: после сжатия больше 256 КБ.".into());
    }
    let mut out = b"VMUS".to_vec();
    out.extend_from_slice(&[VERSION, 0, m.sx as u8, m.sy as u8, m.sz as u8]);
    out.extend_from_slice(&(m.palette.len() as u16).to_le_bytes());
    out.push(title.len() as u8);
    out.extend_from_slice(title.as_bytes());
    out.push(m.mc.len() as u8);
    out.extend_from_slice(m.mc.as_bytes());
    for s in &m.palette {
        out.push(s.len() as u8);
        out.extend_from_slice(s.as_bytes());
    }
    out.extend_from_slice(&(packed.len() as u32).to_le_bytes());
    out.extend_from_slice(&packed);
    let c = crc32(&out);
    out.extend_from_slice(&c.to_le_bytes());
    if out.len() > MAX_FILE {
        return Err("Файл постройки больше 300 КБ.".into());
    }
    Ok(out)
}

pub fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (chunk[0] as u32) << 16 | (*chunk.get(1).unwrap_or(&0) as u32) << 8 | *chunk.get(2).unwrap_or(&0) as u32;
        out.push(ABC[(n >> 18) as usize & 63] as char);
        out.push(ABC[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { ABC[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { ABC[n as usize & 63] as char } else { '=' });
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Снимки на этом ПК

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalBuild {
    /// `<сборка>/<имя файла без .vmus>`
    pub id: String,
    pub pack: String,
    pub title: String,
    pub size: [usize; 3],
    pub blocks: usize,
    pub palette: usize,
    pub mc: String,
    pub bytes: u64,
    /// Время сохранения, мс с 1970.
    pub saved_at: u64,
    /// Файл не прошёл проверку — показать «повреждён» и предложить удалить.
    pub error: Option<String>,
}

fn valid_stem(s: &str) -> bool {
    (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// `<сборка>/<файл>` → путь к снимку (только внутри instances/*/vorda-museum, без ссылок).
fn local_path(layout: &Layout, id: &str) -> Res<PathBuf> {
    let (slug, stem) = id.split_once('/').ok_or("Снимок не найден.")?;
    if !util::valid_slug(slug) || !valid_stem(stem) {
        return Err("Снимок не найден.".into());
    }
    let dir = layout.instances().join(slug).join(FOLDER);
    let file = dir.join(format!("{stem}.vmus"));
    if !util::real_dir(&dir) || !util::real_file(&file) {
        return Err("Снимок не найден.".into());
    }
    Ok(file)
}

fn read_capped(path: &Path) -> Res<Vec<u8>> {
    util::read_limited(path, MAX_FILE as u64 + 1)?.filter(|b| b.len() <= MAX_FILE).ok_or_else(|| "Файл постройки больше 300 КБ.".to_string())
}

fn describe(slug: &str, path: &Path) -> Option<LocalBuild> {
    let stem = path.file_stem()?.to_str()?;
    if !valid_stem(stem) || path.extension()?.to_str()? != "vmus" || !util::real_file(path) {
        return None;
    }
    let meta = fs::metadata(path).ok()?;
    let saved_at = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
    let mut item = LocalBuild { id: format!("{slug}/{stem}"), pack: slug.into(), title: stem.into(), size: [0; 3], blocks: 0, palette: 0, mc: String::new(), bytes: meta.len(), saved_at, error: None };
    match read_capped(path).and_then(|b| decode(&b)) {
        Ok(b) => {
            item.title = if b.title.is_empty() { "Постройка".into() } else { b.title.clone() };
            item.size = [b.sx, b.sy, b.sz];
            item.blocks = b.blocks();
            item.palette = b.palette.len();
            item.mc = b.mc;
        }
        Err(e) => item.error = Some(e),
    }
    Some(item)
}

/// Все снимки из папок сборок, новые первыми (до 500).
pub fn local_list(layout: &Layout) -> Vec<LocalBuild> {
    let mut out = Vec::new();
    let Ok(packs) = fs::read_dir(layout.instances()) else { return out };
    for pack in packs.flatten().take(1000) {
        let Some(slug) = pack.file_name().to_str().map(str::to_string) else { continue };
        let dir = pack.path().join(FOLDER);
        if !util::valid_slug(&slug) || !util::real_dir(&dir) {
            continue;
        }
        let Ok(files) = fs::read_dir(&dir) else { continue };
        for f in files.flatten().take(1000) {
            if let Some(item) = describe(&slug, &f.path()) {
                out.push(item);
            }
        }
    }
    out.sort_by(|a, b| b.saved_at.cmp(&a.saved_at).then_with(|| b.id.cmp(&a.id)));
    out.truncate(500);
    out
}

pub fn local_read(layout: &Layout, id: &str) -> Res<String> {
    let bytes = read_capped(&local_path(layout, id)?)?;
    decode(&bytes)?;
    Ok(base64(&bytes))
}

pub fn local_rename(layout: &Layout, id: &str, title: &str) -> Res<LocalBuild> {
    let path = local_path(layout, id)?;
    let mut b = decode(&read_capped(&path)?)?;
    b.title = clean_title(title)?;
    if b.title.is_empty() {
        return Err("Назови постройку.".into());
    }
    let bytes = encode(&b)?;
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, &bytes).map_err(|_| "Не удалось сохранить название.".to_string())?;
    fs::rename(&tmp, &path).map_err(|_| "Не удалось сохранить название.".to_string())?;
    describe(id.split('/').next().unwrap_or_default(), &path).ok_or_else(|| "Снимок не найден.".into())
}

pub fn local_delete(layout: &Layout, id: &str) -> Res<()> {
    fs::remove_file(local_path(layout, id)?).map_err(|_| "Не удалось удалить снимок. Закрой игру и попробуй снова.".into())
}

// ---------------------------------------------------------------------------------------------
// Текстуры из файлов игры на этом ПК

/// Грань части модели: номер текстуры в `Look::textures`, UV в пикселях 0..16, окраска биомом.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Face {
    pub tex: usize,
    pub uv: [f32; 4],
    pub tint: bool,
}

/// Коробка модели в «пикселях» блока 0..16; грани: верх, низ, север, юг, восток, запад.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Part {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub faces: [Option<Face>; 6],
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BlockLook {
    /// "air" | "model" | "cross" | "liquid" | "color" (текстур нет — нейтральный цвет)
    pub kind: &'static str,
    pub parts: Vec<Part>,
    /// Цвет окраски граней с `tint` (трава, листва, вода), 0xRRGGBB.
    pub tint: u32,
    /// Нейтральный цвет блока, если текстуры нет.
    pub color: u32,
    pub translucent: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Look {
    /// `data:image/png;base64,…` (анимации — полосой, первый кадр берёт интерфейс).
    pub textures: Vec<String>,
    pub blocks: Vec<BlockLook>,
    /// Откуда взяты текстуры Minecraft: версия client.jar или "" (не нашли).
    pub source: String,
    /// Сколько блоков нарисованы нейтральным цветом.
    pub missing: usize,
}

const UP: usize = 0;
const DOWN: usize = 1;
const NORTH: usize = 2;
const SOUTH: usize = 3;
const EAST: usize = 4;
const WEST: usize = 5;
const DIRS: [&str; 6] = ["up", "down", "north", "south", "east", "west"];
const MAX_JSON: u64 = 512 * 1024;
const MAX_PNG: u64 = 128 * 1024;
const MAX_TEXTURES: usize = 1024;
const MAX_PARTS: usize = 16;

/// Набор jar-файлов с ресурсами: client.jar для `minecraft`, моды — по своим пространствам имён.
struct Jars {
    client: Option<PathBuf>,
    by_ns: HashMap<String, Vec<PathBuf>>,
    open: HashMap<PathBuf, Option<zip::ZipArchive<File>>>,
}

impl Jars {
    fn read(&mut self, ns: &str, rel: &str, limit: u64) -> Option<Vec<u8>> {
        let jars: Vec<PathBuf> = if ns == "minecraft" {
            self.client.iter().cloned().chain(self.by_ns.get(ns).cloned().unwrap_or_default()).collect()
        } else {
            self.by_ns.get(ns).cloned().unwrap_or_default()
        };
        let name = format!("assets/{ns}/{rel}");
        for jar in jars {
            let zip = self.open.entry(jar.clone()).or_insert_with(|| File::open(&jar).ok().and_then(|f| zip::ZipArchive::new(f).ok()));
            let Some(zip) = zip.as_mut() else { continue };
            let Ok(entry) = zip.by_name(&name) else { continue };
            if entry.size() > limit || entry.is_dir() {
                continue;
            }
            let mut buf = Vec::with_capacity(entry.size() as usize);
            if entry.take(limit + 1).read_to_end(&mut buf).is_ok() && buf.len() as u64 <= limit {
                return Some(buf);
            }
        }
        None
    }
    fn json(&mut self, ns: &str, rel: &str) -> Option<Map<String, Value>> {
        let bytes = self.read(ns, rel, MAX_JSON)?;
        match serde_json::from_slice::<Value>(&bytes).ok()? {
            Value::Object(m) => Some(m),
            _ => None,
        }
    }
}

/// Кэш пространств имён: (путь, размер, время изменения) → имена.
type NamespaceCache = Mutex<HashMap<(PathBuf, u64, u64), Vec<String>>>;

/// Пространства имён ресурсов в jar мода (по `assets/<ns>/`). Кэш по пути, размеру и времени изменения.
fn namespaces_of(jar: &Path) -> Vec<String> {
    static CACHE: OnceLock<NamespaceCache> = OnceLock::new();
    let Ok(meta) = fs::metadata(jar) else { return Vec::new() };
    let key = (jar.to_path_buf(), meta.len(), meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0));
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
        return hit;
    }
    let mut set = HashSet::new();
    if meta.len() <= 300 * 1024 * 1024 {
        if let Some(zip) = File::open(jar).ok().and_then(|f| zip::ZipArchive::new(f).ok()) {
            for name in zip.file_names().take(200_000) {
                if let Some(rest) = name.strip_prefix("assets/") {
                    if let Some((ns, tail)) = rest.split_once('/') {
                        if is_ns(ns) && (tail.starts_with("blockstates/") || tail.starts_with("textures/block")) {
                            set.insert(ns.to_string());
                        }
                    }
                }
            }
        }
    }
    let list: Vec<String> = set.into_iter().collect();
    if let Ok(mut c) = cache.lock() {
        c.insert(key, list.clone());
    }
    list
}

/// client.jar: нужной версии, иначе самый новый установленный релиз.
fn client_jar(layout: &Layout, mc: &str) -> Option<(PathBuf, String)> {
    let versions = layout.minecraft.join("versions");
    let exact = versions.join(mc).join(format!("{mc}.jar"));
    if is_path(mc) && util::real_file(&exact) {
        return Some((exact, mc.to_string()));
    }
    let mut found: Vec<(Vec<u32>, PathBuf, String)> = Vec::new();
    for e in fs::read_dir(&versions).ok()?.flatten().take(500) {
        let Some(name) = e.file_name().to_str().map(str::to_string) else { continue };
        if !name.bytes().all(|b| b.is_ascii_digit() || b == b'.') || name.is_empty() {
            continue;
        }
        let jar = e.path().join(format!("{name}.jar"));
        if util::real_file(&jar) {
            found.push((name.split('.').filter_map(|p| p.parse().ok()).collect(), jar, name));
        }
    }
    found.sort();
    found.pop().map(|(_, jar, name)| (jar, name))
}

fn mod_jars(layout: &Layout, slug: Option<&str>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    match slug.filter(|s| util::valid_slug(s)) {
        Some(s) => dirs.push(layout.instances().join(s).join("mods")),
        None => {
            if let Ok(packs) = fs::read_dir(layout.instances()) {
                dirs.extend(packs.flatten().take(200).map(|p| p.path().join("mods")));
            }
        }
    }
    let mut out = Vec::new();
    for d in dirs.into_iter().filter(|d| util::real_dir(d)) {
        if let Ok(files) = fs::read_dir(&d) {
            out.extend(files.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "jar") && util::real_file(p)).take(1500));
        }
        if out.len() >= 3000 {
            break;
        }
    }
    out
}

/// `minecraft:block/stone` | `block/stone` → (ns, path); только по грамматике.
fn res_id(s: &str) -> Option<(String, String)> {
    let (ns, path) = s.split_once(':').unwrap_or(("minecraft", s));
    (is_ns(ns) && is_path(path)).then(|| (ns.to_string(), path.to_string()))
}

fn split_state(s: &str) -> (&str, HashMap<&str, &str>) {
    match s.find('[') {
        Some(i) => (&s[..i], s[i + 1..s.len() - 1].split(',').filter_map(|p| p.split_once('=')).collect()),
        None => (s, HashMap::new()),
    }
}

fn variant_matches(key: &str, props: &HashMap<&str, &str>) -> bool {
    key.is_empty() || key == "normal" || key.split(',').all(|kv| kv.split_once('=').is_some_and(|(k, v)| props.get(k) == Some(&v)))
}

fn when_matches(when: &Value, props: &HashMap<&str, &str>, depth: usize) -> bool {
    if depth > 6 {
        return false;
    }
    let Some(obj) = when.as_object() else { return false };
    if let Some(any) = obj.get("OR").and_then(Value::as_array) {
        return any.iter().any(|w| when_matches(w, props, depth + 1));
    }
    if let Some(all) = obj.get("AND").and_then(Value::as_array) {
        return all.iter().all(|w| when_matches(w, props, depth + 1));
    }
    obj.iter().all(|(k, v)| {
        let want = match v {
            Value::String(s) => s.clone(),
            Value::Bool(b) => b.to_string(),
            Value::Number(n) => n.to_string(),
            _ => return false,
        };
        let (neg, want) = want.strip_prefix('!').map(|w| (true, w.to_string())).unwrap_or((false, want));
        let hit = props.get(k.as_str()).is_some_and(|have| want.split('|').any(|w| w == *have));
        hit != neg
    })
}

/// (модель, поворот x, поворот y) из blockstate.
fn pick_models(state: &Map<String, Value>, props: &HashMap<&str, &str>) -> Vec<(String, i64, i64)> {
    let one = |v: &Value| -> Option<(String, i64, i64)> {
        let v = match v {
            Value::Array(a) => a.first()?,
            other => other,
        };
        Some((v.get("model")?.as_str()?.to_string(), v.get("x").and_then(Value::as_i64).unwrap_or(0), v.get("y").and_then(Value::as_i64).unwrap_or(0)))
    };
    if let Some(vars) = state.get("variants").and_then(Value::as_object) {
        let chosen = vars.iter().find(|(k, _)| variant_matches(k, props)).or_else(|| vars.iter().next());
        return chosen.and_then(|(_, v)| one(v)).into_iter().collect();
    }
    if let Some(parts) = state.get("multipart").and_then(Value::as_array) {
        return parts
            .iter()
            .filter(|p| p.get("when").is_none_or(|w| when_matches(w, props, 0)))
            .filter_map(|p| one(p.get("apply")?))
            .take(8)
            .collect();
    }
    Vec::new()
}

struct Model {
    textures: Map<String, Value>,
    elements: Option<Vec<Value>>,
    chain: Vec<String>,
}

fn load_model(jars: &mut Jars, id: &str) -> Option<Model> {
    let mut textures = Map::new();
    let mut elements = None;
    let mut chain = Vec::new();
    let mut next = Some(id.to_string());
    for _ in 0..10 {
        let Some(cur) = next.take() else { break };
        chain.push(cur.clone());
        if cur.starts_with("builtin/") || cur.starts_with("minecraft:builtin/") {
            break;
        }
        let (ns, path) = res_id(&cur)?;
        let Some(m) = jars.json(&ns, &format!("models/{path}.json")) else { break };
        if let Some(Value::Object(t)) = m.get("textures") {
            for (k, v) in t {
                textures.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
        if elements.is_none() {
            if let Some(Value::Array(e)) = m.get("elements") {
                elements = Some(e.iter().take(MAX_PARTS).cloned().collect());
            }
        }
        next = m.get("parent").and_then(Value::as_str).map(str::to_string);
    }
    Some(Model { textures, elements, chain })
}

/// `#side` → `minecraft:block/oak_log` через карту текстур модели (до 8 переходов).
fn resolve_tex(textures: &Map<String, Value>, r: &str) -> Option<String> {
    let mut cur = r.to_string();
    for _ in 0..8 {
        match cur.strip_prefix('#') {
            Some(name) => {
                cur = match textures.get(name)? {
                    Value::String(s) => s.clone(),
                    Value::Object(o) => o.get("sprite")?.as_str()?.to_string(),
                    _ => return None,
                }
            }
            None => return Some(cur),
        }
    }
    None
}

struct Atlas {
    index: HashMap<String, Option<usize>>,
    urls: Vec<String>,
}

impl Atlas {
    fn get(&mut self, jars: &mut Jars, id: &str) -> Option<usize> {
        if let Some(hit) = self.index.get(id) {
            return *hit;
        }
        let found = (self.urls.len() < MAX_TEXTURES)
            .then(|| res_id(id))
            .flatten()
            .and_then(|(ns, path)| jars.read(&ns, &format!("textures/{path}.png"), MAX_PNG))
            .filter(|b| b.starts_with(b"\x89PNG\r\n\x1a\n"))
            .map(|b| {
                self.urls.push(format!("data:image/png;base64,{}", base64(&b)));
                self.urls.len() - 1
            });
        self.index.insert(id.to_string(), found);
        found
    }
}

fn num3(v: Option<&Value>) -> Option<[f32; 3]> {
    let a = v?.as_array()?;
    if a.len() != 3 {
        return None;
    }
    let mut out = [0f32; 3];
    for (i, x) in a.iter().enumerate() {
        out[i] = (x.as_f64()? as f32).clamp(0.0, 16.0);
    }
    Some(out)
}

fn default_uv(dir: usize, f: [f32; 3], t: [f32; 3]) -> [f32; 4] {
    match dir {
        UP => [f[0], f[2], t[0], t[2]],
        DOWN => [f[0], 16.0 - t[2], t[0], 16.0 - f[2]],
        NORTH => [16.0 - t[0], 16.0 - t[1], 16.0 - f[0], 16.0 - f[1]],
        SOUTH => [f[0], 16.0 - t[1], t[0], 16.0 - f[1]],
        WEST => [f[2], 16.0 - t[1], t[2], 16.0 - f[1]],
        _ => [16.0 - t[2], 16.0 - t[1], 16.0 - f[2], 16.0 - f[1]],
    }
}

/// Поворот варианта: x (вокруг оси X), затем y (вокруг вертикали) шагами по 90°.
fn rotate(p: &mut Part, x: i64, y: i64) {
    for _ in 0..(x.rem_euclid(360) / 90) {
        // y,z → (16 - z, y): верх уходит на север.
        let (f, t) = (p.from, p.to);
        let (a, b) = ([f[0], 16.0 - t[2], f[1]], [t[0], 16.0 - f[2], t[1]]);
        p.from = [a[0], a[1].min(b[1]), a[2].min(b[2])];
        p.to = [b[0], a[1].max(b[1]), a[2].max(b[2])];
        let old = p.faces.clone();
        p.faces[NORTH] = old[UP].clone();
        p.faces[DOWN] = old[NORTH].clone();
        p.faces[SOUTH] = old[DOWN].clone();
        p.faces[UP] = old[SOUTH].clone();
    }
    for _ in 0..(y.rem_euclid(360) / 90) {
        // x,z → (16 - z, x): север уходит на восток.
        let (f, t) = (p.from, p.to);
        let (a, b) = ([16.0 - t[2], f[1], f[0]], [16.0 - f[2], t[1], t[0]]);
        p.from = [a[0].min(b[0]), a[1], a[2].min(b[2])];
        p.to = [a[0].max(b[0]), b[1], a[2].max(b[2])];
        let old = p.faces.clone();
        p.faces[EAST] = old[NORTH].clone();
        p.faces[SOUTH] = old[EAST].clone();
        p.faces[WEST] = old[SOUTH].clone();
        p.faces[NORTH] = old[WEST].clone();
    }
}

fn tint_for(id: &str) -> u32 {
    let n = id.rsplit(':').next().unwrap_or(id);
    match n {
        _ if n.contains("water") || n == "bubble_column" => 0x3f76e4,
        "birch_leaves" => 0x80a755,
        "spruce_leaves" => 0x619961,
        "lily_pad" => 0x208030,
        "redstone_wire" => 0xb01010,
        _ if n.contains("leaves") || n.contains("vine") || n.contains("stem") => 0x77ab2f,
        _ => 0x91bd59,
    }
}

/// Нейтральный цвет по названию блока (когда текстуры нет на этом ПК).
pub fn neutral_color(id: &str) -> u32 {
    let n = id.rsplit(':').next().unwrap_or(id);
    const DYES: [(&str, u32); 16] = [
        ("light_blue", 0x3aafd9), ("light_gray", 0x9d9d97), ("white", 0xe9ecec), ("orange", 0xf07613), ("magenta", 0xbd44b3), ("yellow", 0xf8c527),
        ("lime", 0x70b919), ("pink", 0xed8dac), ("gray", 0x3e4447), ("cyan", 0x158991), ("purple", 0x792aac), ("blue", 0x35399d),
        ("brown", 0x724728), ("green", 0x546d1b), ("red", 0xa12722), ("black", 0x141519),
    ];
    if let Some((_, c)) = DYES.iter().find(|(d, _)| n.starts_with(&format!("{d}_"))) {
        return *c;
    }
    const WORDS: [(&str, u32); 20] = [
        ("glass", 0xc0e0f0), ("water", 0x3f76e4), ("lava", 0xe0641c), ("leaves", 0x4f8a2a), ("grass", 0x6aa84f), ("moss", 0x5a7a2a),
        ("brick", 0x965a48), ("plank", 0xa2824e), ("log", 0x6b5130), ("wood", 0x8a6a40), ("door", 0x9c7a4c), ("dirt", 0x7a5a3a),
        ("sand", 0xdccf9a), ("snow", 0xf4f8fb), ("ice", 0xa0c0f0), ("gold", 0xf2d34b), ("iron", 0xd8d8d8), ("diamond", 0x5fd8d0),
        ("quartz", 0xeae5de), ("torch", 0xffc860),
    ];
    if let Some((_, c)) = WORDS.iter().find(|(w, _)| n.contains(w)) {
        return *c;
    }
    // Остальное — серые оттенки с небольшим разбросом по имени, чтобы соседние разные блоки различались.
    let h = n.bytes().fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    let g = 0x78 + (h % 0x28);
    g << 16 | (g + (h >> 8) % 8) << 8 | (g + (h >> 16) % 10)
}

fn translucent(id: &str) -> bool {
    let n = id.rsplit(':').next().unwrap_or(id);
    (n.contains("glass") || n == "ice" || n.contains("slime") || n.contains("honey_block") || n.contains("water")) && !n.contains("packed")
}

/// Форма блока по модели: коробки элементов с гранями (UV, окраска), повороты варианта.
fn look_of(jars: &mut Jars, atlas: &mut Atlas, state: &str) -> BlockLook {
    let (id, props) = split_state(state);
    let color = neutral_color(id);
    let mut look = BlockLook { kind: "color", parts: Vec::new(), tint: tint_for(id), color, translucent: translucent(id) };
    if matches!(id, "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air") {
        look.kind = "air";
        return look;
    }
    if matches!(id, "minecraft:water" | "minecraft:lava" | "minecraft:bubble_column") {
        let name = if id.ends_with("lava") { "minecraft:block/lava_still" } else { "minecraft:block/water_still" };
        look.kind = "liquid";
        if let Some(tex) = atlas.get(jars, name) {
            let face = Some(Face { tex, uv: [0.0, 0.0, 16.0, 16.0], tint: !id.ends_with("lava") });
            look.parts.push(Part { from: [0.0; 3], to: [16.0, 14.0, 16.0], faces: std::array::from_fn(|_| face.clone()) });
        }
        return look;
    }
    let Some((ns, path)) = res_id(id) else { return look };
    let Some(bs) = jars.json(&ns, &format!("blockstates/{path}.json")) else { return look };
    for (model_id, rx, ry) in pick_models(&bs, &props) {
        let Some(model) = load_model(jars, &model_id) else { continue };
        if model.chain.iter().any(|c| c.ends_with("block/cross") || c.ends_with("block/tinted_cross") || c.ends_with("cross_emissive")) {
            let tex = resolve_tex(&model.textures, "#cross").and_then(|t| atlas.get(jars, &t));
            if let Some(tex) = tex {
                look.kind = "cross";
                let tint = model.chain.iter().any(|c| c.contains("tinted_cross"));
                look.parts = vec![Part { from: [0.0; 3], to: [16.0; 3], faces: std::array::from_fn(|i| (i == NORTH).then_some(Face { tex, uv: [0.0, 0.0, 16.0, 16.0], tint })) }];
                return look;
            }
        }
        match &model.elements {
            Some(elements) => {
                for el in elements {
                    if look.parts.len() >= MAX_PARTS {
                        break;
                    }
                    let (Some(f), Some(t)) = (num3(el.get("from")), num3(el.get("to"))) else { continue };
                    let faces_obj = el.get("faces").and_then(Value::as_object);
                    let faces: [Option<Face>; 6] = std::array::from_fn(|d| {
                        let face = faces_obj?.get(DIRS[d])?;
                        let tex = resolve_tex(&model.textures, face.get("texture")?.as_str()?).and_then(|r| atlas.get(jars, &r))?;
                        let uv = face
                            .get("uv")
                            .and_then(Value::as_array)
                            .filter(|a| a.len() == 4)
                            .and_then(|a| Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32, a[2].as_f64()? as f32, a[3].as_f64()? as f32]))
                            .unwrap_or_else(|| default_uv(d, f, t));
                        Some(Face { tex, uv, tint: face.get("tintindex").is_some() })
                    });
                    if faces.iter().all(Option::is_none) {
                        continue;
                    }
                    let mut part = Part { from: f, to: t, faces };
                    rotate(&mut part, rx, ry);
                    look.parts.push(part);
                }
            }
            None => {
                // Модель без элементов (сундук, табличка, кровать, голова — рисуются «сущностью»):
                // коробка по названию, все грани — частица модели.
                let tex = resolve_tex(&model.textures, "#particle").and_then(|t| atlas.get(jars, &t));
                if let Some(tex) = tex {
                    let n = path.as_str();
                    let (from, to) = if n.contains("chest") {
                        ([1.0, 0.0, 1.0], [15.0, 14.0, 15.0])
                    } else if n.ends_with("_bed") {
                        ([0.0, 0.0, 0.0], [16.0, 9.0, 16.0])
                    } else if n.contains("head") || n.contains("skull") {
                        ([4.0, 0.0, 4.0], [12.0, 8.0, 12.0])
                    } else if n.contains("sign") || n.contains("banner") {
                        ([1.0, 4.0, 7.0], [15.0, 12.0, 9.0])
                    } else {
                        ([0.0; 3], [16.0; 3])
                    };
                    let mut part = Part { from, to, faces: std::array::from_fn(|d| Some(Face { tex, uv: default_uv(d, from, to), tint: false })) };
                    rotate(&mut part, rx, ry);
                    look.parts.push(part);
                }
            }
        }
    }
    if !look.parts.is_empty() {
        look.kind = "model";
    }
    look
}

/// Внешний вид палитры постройки из файлов игры на этом ПК.
pub fn textures(layout: &Layout, palette: &[String], mc: &str, slug: Option<&str>) -> Res<Look> {
    if palette.is_empty() || palette.len() > MAX_PALETTE || !palette.iter().all(|s| valid_state(s)) {
        return Err(BROKEN.into());
    }
    let client = client_jar(layout, mc);
    let needed: HashSet<&str> = palette.iter().filter_map(|s| s.split_once(':').map(|p| p.0)).filter(|ns| *ns != "minecraft").collect();
    let mut by_ns: HashMap<String, Vec<PathBuf>> = HashMap::new();
    if !needed.is_empty() {
        for jar in mod_jars(layout, slug) {
            for ns in namespaces_of(&jar) {
                if needed.contains(ns.as_str()) {
                    by_ns.entry(ns).or_default().push(jar.clone());
                }
            }
        }
    }
    let mut jars = Jars { client: client.as_ref().map(|c| c.0.clone()), by_ns, open: HashMap::new() };
    let mut atlas = Atlas { index: HashMap::new(), urls: Vec::new() };
    let blocks: Vec<BlockLook> = palette.iter().map(|s| look_of(&mut jars, &mut atlas, s)).collect();
    let missing = blocks.iter().filter(|b| b.kind == "color").count();
    Ok(Look { textures: atlas.urls, blocks, source: client.map(|c| c.1).unwrap_or_default(), missing })
}

// ---------------------------------------------------------------------------------------------
// Команды интерфейса

type CoreState<'a> = State<'a, Arc<Core>>;

#[tauri::command]
pub async fn museum_local_list(core: CoreState<'_>) -> Res<Vec<LocalBuild>> {
    if !ENABLED {
        return Err(OFF.into());
    }
    let core = core.inner().clone();
    crate::blocking(move || Ok(local_list(&core.layout()?))).await
}

#[tauri::command]
pub async fn museum_local_read(core: CoreState<'_>, id: String) -> Res<String> {
    if !ENABLED {
        return Err(OFF.into());
    }
    let core = core.inner().clone();
    crate::blocking(move || local_read(&core.layout()?, &id)).await
}

#[tauri::command]
pub async fn museum_local_rename(core: CoreState<'_>, id: String, title: String) -> Res<LocalBuild> {
    if !ENABLED {
        return Err(OFF.into());
    }
    let core = core.inner().clone();
    crate::blocking(move || local_rename(&core.layout()?, &id, &title)).await
}

#[tauri::command]
pub async fn museum_local_delete(core: CoreState<'_>, id: String) -> Res<()> {
    if !ENABLED {
        return Err(OFF.into());
    }
    let core = core.inner().clone();
    crate::blocking(move || local_delete(&core.layout()?, &id)).await
}

#[tauri::command]
pub async fn museum_textures(core: CoreState<'_>, palette: Vec<String>, mc: String, slug: Option<String>) -> Res<Look> {
    if !ENABLED {
        return Err(OFF.into());
    }
    let core = core.inner().clone();
    crate::blocking(move || textures(&core.layout()?, &palette, &mc, slug.as_deref())).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn samples() -> PathBuf {
        let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        while !p.join("docs/features/museum-samples/samples.json").is_file() {
            assert!(p.pop(), "нет docs/features/museum-samples");
        }
        p.join("docs/features/museum-samples")
    }

    #[test]
    fn shared_samples_match_expectations() {
        let dir = samples();
        let spec: Value = serde_json::from_slice(&fs::read(dir.join("samples.json")).unwrap()).unwrap();
        let list = spec["samples"].as_array().unwrap();
        assert!(list.len() >= 20);
        for s in list {
            let file = s["file"].as_str().unwrap();
            let bytes = fs::read(dir.join(file)).unwrap();
            let got = decode(&bytes);
            if s["ok"].as_bool().unwrap() {
                let b = got.unwrap_or_else(|e| panic!("{file}: {e}"));
                assert_eq!(b.fingerprint(), s["fingerprint"].as_str().unwrap(), "{file}");
                assert_eq!(b.blocks() as u64, s["blocks"].as_u64().unwrap(), "{file}");
                assert_eq!(b.palette.len() as u64, s["palette"].as_u64().unwrap(), "{file}");
                assert_eq!(b.title, s["title"].as_str().unwrap(), "{file}");
                let again = decode(&encode(&b).unwrap()).unwrap();
                assert_eq!(again, b, "{file}: сборка ядром → разбор ядром");
            } else {
                assert!(got.is_err(), "{file} должен быть отвергнут");
            }
        }
        assert!(decode(&fs::read(dir.join("bomb.vmus")).unwrap()).unwrap_err().contains("больше заявленного"));
    }

    #[test]
    fn closed_until_the_release_unless_built_with_the_flag() {
        // Обычная сборка (без VORDA_MUSEUM=1): маршрутов музея в белом списке нет.
        for route in ["museum", "museum/friends", "museum/mine", "museum/AAAAAAAAAAAAAAAAAAAAAA", "museum/AAAAAAAAAAAAAAAAAAAAAA/like"] {
            assert_eq!(crate::account::route_allowed("GET", route) || crate::account::route_allowed("POST", route), ENABLED, "{route}");
        }
    }

    #[test]
    fn grammar_and_titles() {
        assert!(valid_state("minecraft:oak_stairs[facing=east,half=bottom]"));
        for bad in ["stone", "minecraft:../x", "minecraft:a//b", "minecraft:x[b=1,a=1]", "minecraft:x[a=\"1\"]", "minecraft:камень", "minecraft:x[]"] {
            assert!(!valid_state(bad), "{bad}");
        }
        assert_eq!(clean_title("  Дом \t у  реки ").unwrap(), "Дом у реки");
        assert!(clean_title("a\u{202e}b").is_err());
        assert!(clean_title(&"ж".repeat(49)).is_err());
    }

    /// Мини-«client.jar» с blockstate, моделями и текстурами, как у настоящего.
    fn fake_jar(path: &Path, files: &[(&str, &[u8])]) {
        let mut z = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, data) in files {
            z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap();
    }
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n-not-a-real-picture-but-the-viewer-decodes-it";

    #[test]
    fn textures_come_from_local_jars_only() {
        let root = tempfile::tempdir().unwrap();
        let layout = Layout::new(root.path());
        let ver = layout.minecraft.join("versions/1.21.11");
        fs::create_dir_all(&ver).unwrap();
        fake_jar(
            &ver.join("1.21.11.jar"),
            &[
                ("assets/minecraft/blockstates/oak_log.json", br#"{"variants":{"axis=y":{"model":"minecraft:block/oak_log"},"axis=x":{"model":"minecraft:block/oak_log_horizontal","x":90,"y":90}}}"#),
                ("assets/minecraft/models/block/oak_log.json", br##"{"parent":"minecraft:block/cube_column","textures":{"end":"minecraft:block/oak_log_top","side":"minecraft:block/oak_log"}}"##),
                ("assets/minecraft/models/block/oak_log_horizontal.json", br##"{"parent":"minecraft:block/cube_column","textures":{"end":"minecraft:block/oak_log_top","side":"minecraft:block/oak_log"}}"##),
                ("assets/minecraft/models/block/cube_column.json", br##"{"parent":"block/cube","textures":{"up":"#end","down":"#end","north":"#side","south":"#side","east":"#side","west":"#side"}}"##),
                ("assets/minecraft/models/block/cube.json", br##"{"elements":[{"from":[0,0,0],"to":[16,16,16],"faces":{"up":{"texture":"#up"},"down":{"texture":"#down"},"north":{"texture":"#north"},"south":{"texture":"#south"},"east":{"texture":"#east"},"west":{"texture":"#west"}}}]}"##),
                ("assets/minecraft/blockstates/oak_slab.json", br#"{"variants":{"type=bottom":{"model":"minecraft:block/oak_slab"},"type=top":{"model":"minecraft:block/oak_slab_top"}}}"#),
                ("assets/minecraft/models/block/oak_slab.json", br##"{"textures":{"all":"minecraft:block/oak_planks"},"elements":[{"from":[0,0,0],"to":[16,8,16],"faces":{"up":{"texture":"#all"},"north":{"texture":"#all","uv":[0,8,16,16]}}}]}"##),
                ("assets/minecraft/blockstates/poppy.json", br#"{"variants":{"":{"model":"minecraft:block/poppy"}}}"#),
                ("assets/minecraft/models/block/poppy.json", br#"{"parent":"minecraft:block/cross","textures":{"cross":"minecraft:block/poppy"}}"#),
                ("assets/minecraft/models/block/cross.json", br#"{"elements":[]}"#),
                ("assets/minecraft/blockstates/evil.json", br#"{"variants":{"":{"model":"minecraft:../../secret"}}}"#),
                ("assets/minecraft/textures/block/oak_log.png", PNG),
                ("assets/minecraft/textures/block/oak_log_top.png", PNG),
                ("assets/minecraft/textures/block/oak_planks.png", PNG),
                ("assets/minecraft/textures/block/poppy.png", PNG),
                ("assets/minecraft/textures/block/water_still.png", PNG),
            ],
        );
        let palette: Vec<String> = ["minecraft:air", "minecraft:oak_log[axis=y]", "minecraft:oak_log[axis=x]", "minecraft:oak_slab[type=bottom,waterlogged=false]", "minecraft:poppy", "minecraft:water[level=0]", "create:shaft[axis=y]", "minecraft:evil", "minecraft:white_wool"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        // Постройка из 26.1, а установлен только 1.21.11 — берём самый новый установленный.
        let look = textures(&layout, &palette, "26.1", None).unwrap();
        assert_eq!(look.source, "1.21.11");
        let b = &look.blocks;
        assert_eq!(b[0].kind, "air");
        assert_eq!(b[1].kind, "model");
        let tex = |i: usize, d: usize| b[i].parts[0].faces[d].as_ref().unwrap().tex;
        assert_eq!(look.textures.len(), 5, "текстуры не дублируются");
        assert_eq!(tex(1, UP), tex(1, DOWN));
        assert_ne!(tex(1, UP), tex(1, NORTH));
        // Бревно лёжа (x=90, y=90): торец смотрит на восток/запад.
        assert_eq!(tex(2, EAST), tex(1, UP));
        assert_eq!(tex(2, UP), tex(1, NORTH));
        assert_eq!(b[3].parts[0].to, [16.0, 8.0, 16.0], "нижняя плита");
        assert_eq!(b[3].parts[0].faces[NORTH].as_ref().unwrap().uv, [0.0, 8.0, 16.0, 16.0]);
        assert!(b[3].parts[0].faces[SOUTH].is_none());
        assert_eq!(b[4].kind, "cross");
        assert_eq!(b[5].kind, "liquid");
        assert!(b[5].translucent);
        assert_eq!(b[6].kind, "color", "мода нет на ПК — нейтральный цвет");
        assert_eq!(b[7].kind, "color", "путь с .. в модели не читается");
        assert_eq!(b[8].color, 0xe9ecec, "белая шерсть без текстуры — белая");
        assert_eq!(look.missing, 3);
        assert!(look.textures.iter().all(|t| t.starts_with("data:image/png;base64,iVBORw0KGgo")));
    }

    #[test]
    fn local_snapshots_list_read_rename_delete() {
        let root = tempfile::tempdir().unwrap();
        let layout = Layout::new(root.path());
        let dir = layout.instances().join("my-pack").join(FOLDER);
        fs::create_dir_all(&dir).unwrap();
        fs::copy(samples().join("house.vmus"), dir.join("20261120-140500.vmus")).unwrap();
        fs::copy(samples().join("bomb.vmus"), dir.join("20261120-150000.vmus")).unwrap();
        // fs::copy в Windows сохраняет время исходника — порядок зависел от того, как git выложил образцы (CI 27.11).
        // Время задаём сами: бомба — новее.
        let at = |name: &str, secs: u64| {
            let f = fs::File::options().write(true).open(dir.join(name)).unwrap();
            f.set_modified(UNIX_EPOCH + std::time::Duration::from_secs(secs)).unwrap();
        };
        at("20261120-140500.vmus", 1_795_000_000);
        at("20261120-150000.vmus", 1_795_003_600);
        fs::write(dir.join("notes.txt"), "x").unwrap();
        let list = local_list(&layout);
        assert_eq!(list.len(), 2);
        assert!(list[0].error.is_some(), "бомба видна как повреждённый файл");
        let house = list.iter().find(|i| i.error.is_none()).unwrap();
        assert_eq!((house.title.as_str(), house.size, house.blocks), ("Домик у реки", [9, 7, 9], 269));
        assert!(local_read(&layout, &house.id).unwrap().starts_with("Vk1VUw"));
        assert!(local_read(&layout, &list[0].id).is_err());
        for bad in ["../my-pack/20261120-140500", "my-pack/../../x", "my-pack", "my-pack/a.b", "C:/x/y"] {
            assert!(local_read(&layout, bad).is_err(), "{bad}");
        }
        let renamed = local_rename(&layout, &house.id, "  Новый   дом ").unwrap();
        assert_eq!(renamed.title, "Новый дом");
        assert_eq!(renamed.blocks, 269);
        local_delete(&layout, &house.id).unwrap();
        assert_eq!(local_list(&layout).len(), 1);
    }
}
