//! Обход корней: JAR модов и клиента, zip и папки датапаков, `kubejs/data`. Только чтение, с ограничениями размера.
use super::data::*;
use super::read::{self, Reader};
use serde_json::Value;
use std::fs;
use std::io::Read;
use std::path::Path;

const MAX_FILE: u64 = 4 << 20;
const MAX_ENTRIES: usize = 200_000;

/// Что Студии нужно из одного корня: имена моделей и текстур (без чтения) и тексты данных — в порядке файлов
/// в архиве. Не зависит от других модов, поэтому корни читаются параллельно и кэшируются на диске по одному.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Extract {
    pub notes: Vec<String>,
    pub files: Vec<(String, String)>,
    /// JAR не открылся (битый архив)
    pub failed: bool,
}

/// Разбирает корень. `skip` — пути, которые писала сама Студия (их видно как «изменения», а не как данные сборки).
pub fn extract(path: &Path, jar: bool, legacy: bool, skip: &dyn Fn(&str) -> bool) -> Extract {
    let mut x = Extract::default();
    if jar {
        let zip = fs::File::open(path).ok().and_then(|f| zip::ZipArchive::new(std::io::BufReader::new(f)).ok());
        match zip {
            Some(mut zip) => read_zip(&mut x, &mut zip, legacy, skip, false),
            None => x.failed = true,
        }
        return x;
    }
    for top in ["data", "assets"] {
        let dir = path.join(top);
        if dir.is_dir() {
            walk(&mut x, &dir, top, legacy, skip, 0);
        }
    }
    x
}

/// Отдаёт разобранное в `reader` (тот же порядок, что при чтении архива подряд).
pub fn replay(r: &mut Reader, root: u16, x: &Extract) {
    for n in &x.notes {
        r.note(root, n);
    }
    for (name, text) in &x.files {
        r.add(root, name, text);
    }
}

/// Читает корень сразу в `reader` (тесты и разовые чтения).
pub fn read_root(r: &mut Reader, root: u16, path: &Path, jar: bool, skip: &dyn Fn(&str) -> bool) -> Result<(), String> {
    let x = extract(path, jar, r.legacy(), skip);
    if x.failed {
        return Err(format!("{}: архив не читается", path.display()));
    }
    replay(r, root, &x);
    Ok(())
}

/// Вложенные JAR (Fabric `META-INF/jars/`, Forge/NeoForge `META-INF/jarjar/`): у Fabric API так лежат общие теги `c:`
/// и переводы. Из вложенных берём только данные и языки (не модели и текстуры — иконки читаются из внешних JAR).
const NESTED_MAX: u64 = 16 << 20;

fn read_zip<R: Read + std::io::Seek>(x: &mut Extract, zip: &mut zip::ZipArchive<R>, legacy: bool, skip: &dyn Fn(&str) -> bool, nested: bool) {
    let names: Vec<String> = zip.file_names().take(MAX_ENTRIES).map(str::to_string).collect();
    for name in names {
        if name.ends_with('/') {
            continue;
        }
        if !nested && (name.starts_with("META-INF/jars/") || name.starts_with("META-INF/jarjar/")) && name.ends_with(".jar") {
            let Ok(mut f) = zip.by_name(&name) else { continue };
            if f.size() > NESTED_MAX {
                continue;
            }
            let mut bytes = Vec::with_capacity(f.size() as usize);
            if f.read_to_end(&mut bytes).is_ok() {
                if let Ok(mut inner) = zip::ZipArchive::new(std::io::Cursor::new(bytes)) {
                    read_zip(x, &mut inner, legacy, skip, true);
                }
            }
            continue;
        }
        if nested {
            // файл вложенного JAR нельзя перечитать по пути внешнего — только данные, которые разбираются сразу
            if !name.starts_with("data/") && !name.ends_with("/lang/ru_ru.json") && !name.ends_with("/lang/en_us.json") {
                continue;
            }
        } else if read::noteworthy(&name) {
            x.notes.push(name.clone());
        }
        if !read::wants(&name, legacy) || skip(&name) {
            continue;
        }
        let Ok(mut f) = zip.by_name(&name) else { continue };
        if f.size() > MAX_FILE {
            continue;
        }
        let mut bytes = Vec::with_capacity(f.size() as usize);
        if f.read_to_end(&mut bytes).is_ok() {
            x.files.push((name, String::from_utf8_lossy(&bytes).into_owned()));
        }
    }
}

fn walk(x: &mut Extract, dir: &Path, rel: &str, legacy: bool, skip: &dyn Fn(&str) -> bool, depth: u32) {
    if depth > 16 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(meta) = fs::symlink_metadata(e.path()) else { continue };
        if meta.file_type().is_symlink() {
            continue;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        let child = format!("{rel}/{name}");
        if meta.is_dir() {
            walk(x, &e.path(), &child, legacy, skip, depth + 1);
        } else if meta.is_file() {
            if read::noteworthy(&child) {
                x.notes.push(child.clone());
            }
            if read::wants(&child, legacy) && !skip(&child) && meta.len() <= MAX_FILE {
                if let Ok(bytes) = fs::read(e.path()) {
                    x.files.push((child, String::from_utf8_lossy(&bytes).into_owned()));
                }
            }
        }
    }
}

/// Файл корня (JAR/zip или папка) целиком — для переноса чужого файла в датапак с правкой и для иконок.
pub fn read_entry(root: &Root, entry: &str) -> Option<Vec<u8>> {
    if entry.split('/').any(|s| s == ".." || s.is_empty()) {
        return None;
    }
    if root.jar {
        let file = fs::File::open(&root.path).ok()?;
        let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file)).ok()?;
        let mut f = zip.by_name(entry).ok()?;
        if f.size() > MAX_FILE {
            return None;
        }
        let mut out = Vec::new();
        f.read_to_end(&mut out).ok()?;
        return Some(out);
    }
    let p = root.path.join(entry);
    let meta = fs::symlink_metadata(&p).ok()?;
    (meta.is_file() && meta.len() <= MAX_FILE).then(|| fs::read(&p).ok()).flatten()
}

pub fn read_json_entry(pack: &Pack, src: &Src) -> Option<Value> {
    let root = pack.roots.get(src.root as usize)?;
    parse_json(&String::from_utf8_lossy(&read_entry(root, &src.entry)?))
}

/// Формат данных из version.json клиента: (major, minor). 1.20.1: `{"pack_version":{"data":15}}`, 1.21.9+: data_major/data_minor.
pub fn client_data_format(client_jar: &Path) -> Option<(u32, u32)> {
    let file = fs::File::open(client_jar).ok()?;
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file)).ok()?;
    let mut f = zip.by_name("version.json").ok()?;
    let mut text = String::new();
    f.read_to_string(&mut text).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let pv = v.get("pack_version")?;
    if let Some(n) = pv.as_u64() {
        return Some((n as u32, 0));
    }
    if let Some(m) = pv.get("data_major").and_then(Value::as_u64) {
        return Some((m as u32, pv.get("data_minor").and_then(Value::as_u64).unwrap_or(0) as u32));
    }
    pv.get("data").and_then(Value::as_u64).map(|n| (n as u32, 0))
}

// ---------------------------------------------------------------------------------------------
// Иконки предметов: модель предмета → текстура (настоящие PNG из JAR сборки)
// ---------------------------------------------------------------------------------------------

/// Открытые JAR на время одной пачки иконок: оглавление большого JAR (клиент — 20+ МБ, десятки тысяч файлов)
/// читается один раз, а не на каждый файл модели и текстуры. Файлы закрываются вместе со структурой.
#[derive(Default)]
pub struct Zips {
    open: std::cell::RefCell<std::collections::HashMap<u16, Option<zip::ZipArchive<std::io::BufReader<fs::File>>>>>,
}

impl Zips {
    pub fn read(&self, pack: &Pack, root: u16, entry: &str) -> Option<Vec<u8>> {
        let r = pack.roots.get(root as usize)?;
        if !r.jar || entry.split('/').any(|s| s == ".." || s.is_empty()) {
            return read_entry(r, entry);
        }
        let mut open = self.open.borrow_mut();
        let zip = open.entry(root).or_insert_with(|| fs::File::open(&r.path).ok().and_then(|f| zip::ZipArchive::new(std::io::BufReader::new(f)).ok())).as_mut()?;
        let mut f = zip.by_name(entry).ok()?;
        if f.size() > MAX_FILE {
            return None;
        }
        let mut out = Vec::new();
        f.read_to_end(&mut out).ok()?;
        Some(out)
    }
}

/// PNG иконки предмета или None (одна иконка, для тестов; в работе — `icon_with` с общими `Zips` на пачку).
#[cfg(test)]
pub fn icon(pack: &Pack, id: &str) -> Option<Vec<u8>> {
    icon_with(pack, &Zips::default(), id)
}

/// 1.21.4+: `items/<id>.json` → модель; дальше родители модели. Полный куб (`block/cube`: cube_all, cube_column,
/// orientable…) рисуется изометрическим кубиком, как в инвентаре; остальное — плоская текстура (`layer0` или грань),
/// у анимаций — первый кадр. Листва окрашивается, как в игре.
pub fn icon_with(pack: &Pack, zips: &Zips, id: &str) -> Option<Vec<u8>> {
    let (ns, p) = (namespace(id).to_string(), path_of(id).to_string());
    let mut model = format!("{ns}:item/{p}");
    if let Some(def) = asset_json(pack, zips, &format!("{ns}:items/{p}")) {
        if let Some(m) = first_model(&def) {
            model = m;
        }
    }
    let m = model_info(pack, zips, &model);
    let leaves = m.chain.iter().any(|c| c == "minecraft:block/leaves") || p.ends_with("leaves");
    let tint_color = if leaves { leaves_tint(&p) } else { GRASS };
    if let Some(cubes) = m.cubes() {
        // грань = слои полных кубов модели (у травы — земля и сверху окрашенная кромка)
        let face = |dir: &str| -> Option<super::img::Img> {
            let mut out: Option<super::img::Img> = None;
            for c in &cubes {
                let Some((tex, tinted)) = c.iter().find(|f| f.0 == dir).map(|f| (f.1.clone(), f.2)) else { continue };
                let Some(img) = m.resolve(&tex).and_then(|t| texture(pack, zips, &t)).and_then(|b| super::img::decode(&b)) else { continue };
                let img = img.first_frame().shrink(ICON_SIDE);
                let img = if tinted { super::img::tinted(img, tint_color) } else { img };
                out = Some(match out {
                    Some(mut base) => {
                        super::img::over(&mut base, &img);
                        base
                    }
                    None => img,
                });
            }
            out
        };
        if let (Some(up), Some(north), Some(east)) = (face("up"), face("north"), face("east")) {
            return Some(super::img::encode(&super::img::cube(&up, &north, &east, None)));
        }
    }
    let tint = leaves.then_some(tint_color);
    // яйцо призыва до 1.21.4: цвета задаёт код мода, в данных их нет — шаблон яйца с пятнами в серых тонах
    if m.chain.iter().any(|c| c == "minecraft:item/template_spawn_egg") {
        if let Some(png) = spawn_egg(pack, zips, &m) {
            return Some(png);
        }
    }
    // блок сложной формы (кастрюля, плита) — лучше картинка предмета, чем одна грань
    let item_png = || if m.get("layer0").is_none() { texture(pack, zips, &format!("{ns}:item/{p}")) } else { None };
    // первая текстура модели, которая правда есть в сборке (ступени, плита, табличка — грань; битая ссылка — следующая)
    let flat = item_png()
        .or_else(|| m.flats().iter().find_map(|t| texture(pack, zips, t)))
        .or_else(|| [format!("{ns}:item/{p}"), format!("{ns}:block/{p}")].iter().find_map(|t| texture(pack, zips, t)))?;
    Some(tidy(flat, tint))
}

/// Яйцо призыва: `layer0` светло-серым, пятна `layer1` — тёмно-серым.
fn spawn_egg(pack: &Pack, zips: &Zips, m: &ModelInfo) -> Option<Vec<u8>> {
    let layer = |k: &str| m.texture(k).and_then(|t| texture(pack, zips, &t)).and_then(|b| super::img::decode(&b)).map(|i| i.first_frame().shrink(ICON_SIDE));
    let mut egg = super::img::tinted(layer("layer0")?, [0xB4, 0xB4, 0xB4]);
    if let Some(spots) = layer("layer1") {
        super::img::over(&mut egg, &super::img::tinted(spots, [0x5A, 0x5A, 0x5A]));
    }
    Some(super::img::encode(&egg))
}

/// Первый кадр и оттенок; если PNG не разобрать — как есть.
/// Сторона иконки не больше этой: HD-паки и анимации модов (512×512) не раздувают кэш иконок.
const ICON_SIDE: u32 = 64;

fn tidy(png: Vec<u8>, tint: Option<[u8; 3]>) -> Vec<u8> {
    let Some(img) = super::img::decode(&png) else { return png };
    if img.h <= img.w && img.w <= ICON_SIDE && tint.is_none() {
        return png;
    }
    let img = img.first_frame().shrink(ICON_SIDE);
    super::img::encode(&match tint {
        Some(t) => super::img::tinted(img, t),
        None => img,
    })
}

/// Цвет травы в инвентаре (как у блока травы в руке).
const GRASS: [u8; 3] = [0x7C, 0xBD, 0x6B];

fn leaves_tint(path: &str) -> [u8; 3] {
    match path {
        p if p.contains("birch") => [0x80, 0xA7, 0x55],
        p if p.contains("spruce") => [0x61, 0x99, 0x61],
        _ => [0x48, 0xB5, 0x18],
    }
}

fn asset_json(pack: &Pack, zips: &Zips, key: &str) -> Option<Value> {
    let root = *pack.assets.get(key)?;
    let (ns, rest) = key.split_once(':')?;
    let bytes = zips.read(pack, root, &format!("assets/{ns}/{rest}.json"))?;
    parse_json(&String::from_utf8_lossy(&bytes))
}

fn first_model(v: &Value) -> Option<String> {
    match v {
        Value::Object(o) => {
            if let Some(Value::String(m)) = o.get("model") {
                return Some(full(m));
            }
            // предпочитаем обычную ветку условных моделей («on_false», «fallback», первый случай)
            for k in ["model", "on_false", "fallback", "cases", "entries", "on_true"] {
                if let Some(x) = o.get(k).and_then(first_model) {
                    return Some(x);
                }
            }
            o.values().find_map(first_model)
        }
        Value::Array(a) => a.iter().find_map(first_model),
        _ => None,
    }
}

/// Модель с родителями: текстуры (ближняя модель главнее), цепочка id моделей и элементы (у ближайшей модели с ними).
struct ModelInfo {
    textures: Vec<(String, String)>,
    chain: Vec<String>,
    elements: Option<Vec<Value>>,
}

/// Грань полного куба: (направление, текстура `#ссылка` или id, окрашивается).
type CubeFace = (String, String, bool);

impl ModelInfo {
    fn get(&self, k: &str) -> Option<String> {
        self.textures.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.clone())
    }
    /// Модель — только полные кубы 16×16×16 (обычный блок, листва, трава с кромкой): грани каждого слоя.
    /// Предметные шаблоны (`item/generated`, `item/handheld`) — не блок.
    fn cubes(&self) -> Option<Vec<Vec<CubeFace>>> {
        if self.chain.iter().any(|c| c.starts_with("minecraft:item/generated") || c.starts_with("minecraft:item/handheld") || c.starts_with("builtin/")) {
            return None;
        }
        let els = self.elements.as_ref()?;
        if els.is_empty() || els.len() > 4 {
            return None;
        }
        let full = |e: &Value, k: &str, v: f64| e.get(k).and_then(Value::as_array).is_some_and(|a| a.len() == 3 && a.iter().all(|x| x.as_f64() == Some(v)));
        let mut out = Vec::new();
        for e in els {
            if !full(e, "from", 0.0) || !full(e, "to", 16.0) || e.get("rotation").is_some() {
                return None;
            }
            let faces = e.get("faces").and_then(Value::as_object)?;
            out.push(faces.iter().filter_map(|(dir, f)| Some((dir.clone(), str_of(f, "texture")?.to_string(), f.get("tintindex").is_some()))).collect());
        }
        Some(out)
    }
    /// `#ссылка` или id текстуры → id текстуры.
    fn resolve(&self, v: &str) -> Option<String> {
        match v.strip_prefix('#') {
            Some(k) => self.texture(k),
            None => Some(full(v)),
        }
    }
    /// `#ссылки` разворачиваются до настоящей текстуры.
    fn texture(&self, k: &str) -> Option<String> {
        let mut v = self.get(k)?;
        for _ in 0..8 {
            match v.strip_prefix('#') {
                Some(r) => v = self.get(r)?,
                None => return Some(full(&v)),
            }
        }
        None
    }
    /// Плоские картинки по порядку: `layer0`, иначе грани блока, потом любые текстуры модели.
    fn flats(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let keys = ["layer0", "all", "front", "side", "top", "texture", "cross", "plant", "end", "north", "up", "particle", "0"];
        for k in keys.into_iter().map(str::to_string).chain(self.textures.iter().map(|(k, _)| k.clone())) {
            if let Some(t) = self.texture(&k) {
                if !out.contains(&t) {
                    out.push(t);
                }
            }
        }
        out
    }
}

fn model_info(pack: &Pack, zips: &Zips, model: &str) -> ModelInfo {
    let mut info = ModelInfo { textures: Vec::new(), chain: Vec::new(), elements: None };
    let mut cur = full(model);
    for _ in 0..10 {
        info.chain.push(cur.clone());
        let (ns, p) = (namespace(&cur), path_of(&cur));
        let Some(mut m) = asset_json(pack, zips, &format!("{ns}:models/{p}")) else { break };
        // модели загрузчиков Forge/NeoForge (`separate_transforms` — 3D в руке, плоская в инвентаре): берём `base`
        if m.get("loader").is_some() {
            if let Some(Value::Object(base)) = m.get("base").cloned() {
                for (k, v) in base {
                    if let Value::Object(o) = &mut m {
                        o.entry(k).or_insert(v);
                    }
                }
            }
        }
        if info.elements.is_none() {
            if let Some(Value::Array(e)) = m.get("elements") {
                info.elements = Some(e.clone());
            }
        }
        if let Some(Value::Object(t)) = m.get("textures") {
            for (k, v) in t {
                if let Some(s) = v.as_str() {
                    if !info.textures.iter().any(|(kk, _)| kk == k) {
                        info.textures.push((k.clone(), s.to_string()));
                    }
                }
            }
        }
        match str_of(&m, "parent") {
            Some(par) if !par.starts_with("builtin/") => cur = full(par),
            Some(par) => {
                info.chain.push(par.to_string());
                break;
            }
            None => break,
        }
    }
    info
}

fn texture(pack: &Pack, zips: &Zips, tex: &str) -> Option<Vec<u8>> {
    let (ns, p) = (namespace(tex), path_of(tex));
    let key = format!("{ns}:textures/{p}");
    let root = *pack.assets.get(&key)?;
    let bytes = zips.read(pack, root, &format!("assets/{ns}/textures/{p}.png"))?;
    // до 1 МБ: анимированные и HD-текстуры модов бывают крупными (первый кадр вырежет `tidy`)
    (bytes.len() <= 1 << 20 && bytes.starts_with(b"\x89PNG")).then_some(bytes)
}
