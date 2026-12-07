//! Обход корней: JAR модов и клиента, zip и папки датапаков, `kubejs/data`. Только чтение, с ограничениями размера.
use super::data::*;
use super::read::Reader;
use serde_json::Value;
use std::fs;
use std::io::Read;
use std::path::Path;

const MAX_FILE: u64 = 4 << 20;
const MAX_ENTRIES: usize = 200_000;

/// Читает корень в `reader`. `skip` — пути, которые писала сама Студия (их видно как «изменения», а не как данные сборки).
pub fn read_root(r: &mut Reader, root: u16, path: &Path, jar: bool, skip: &dyn Fn(&str) -> bool) -> Result<(), String> {
    if jar {
        let file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(|e| format!("{}: {e}", path.display()))?;
        let names: Vec<String> = zip.file_names().take(MAX_ENTRIES).map(str::to_string).collect();
        for name in names {
            if name.ends_with('/') {
                continue;
            }
            r.note(root, &name);
            if !r.wants(&name) || skip(&name) {
                continue;
            }
            let Ok(mut f) = zip.by_name(&name) else { continue };
            if f.size() > MAX_FILE {
                continue;
            }
            let mut bytes = Vec::with_capacity(f.size() as usize);
            if f.read_to_end(&mut bytes).is_ok() {
                r.add(root, &name, &String::from_utf8_lossy(&bytes));
            }
        }
        return Ok(());
    }
    for top in ["data", "assets"] {
        let dir = path.join(top);
        if dir.is_dir() {
            walk(r, root, &dir, top, skip, 0);
        }
    }
    Ok(())
}

fn walk(r: &mut Reader, root: u16, dir: &Path, rel: &str, skip: &dyn Fn(&str) -> bool, depth: u32) {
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
            walk(r, root, &e.path(), &child, skip, depth + 1);
        } else if meta.is_file() {
            r.note(root, &child);
            if r.wants(&child) && !skip(&child) && meta.len() <= MAX_FILE {
                if let Ok(bytes) = fs::read(e.path()) {
                    r.add(root, &child, &String::from_utf8_lossy(&bytes));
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

/// PNG иконки предмета или None. 1.21.4+: `items/<id>.json` → модель; дальше — родители модели до `layer0`
/// или граней блока (`all`, `side`, `top`…). Анимации отдаются полосой — интерфейс показывает первый кадр.
pub fn icon(pack: &Pack, id: &str) -> Option<Vec<u8>> {
    let (ns, p) = (namespace(id).to_string(), path_of(id).to_string());
    let mut model = format!("{ns}:item/{p}");
    if let Some(def) = asset_json(pack, &format!("{ns}:items/{p}")) {
        if let Some(m) = first_model(&def) {
            model = m;
        }
    }
    if let Some(png) = model_texture(pack, &model).and_then(|t| texture(pack, &t)) {
        return Some(png);
    }
    for t in [format!("{ns}:item/{p}"), format!("{ns}:block/{p}")] {
        if let Some(png) = texture(pack, &t) {
            return Some(png);
        }
    }
    None
}

fn asset_json(pack: &Pack, key: &str) -> Option<Value> {
    let root = *pack.assets.get(key)?;
    let (ns, rest) = key.split_once(':')?;
    let bytes = read_entry(pack.roots.get(root as usize)?, &format!("assets/{ns}/{rest}.json"))?;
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

/// Текстура модели: `layer0`, иначе грани блока; `#ссылки` разворачиваются, родители — до 8 уровней.
fn model_texture(pack: &Pack, model: &str) -> Option<String> {
    let mut textures: Vec<(String, String)> = Vec::new();
    let mut cur = full(model);
    for _ in 0..8 {
        let (ns, p) = (namespace(&cur), path_of(&cur));
        let Some(m) = asset_json(pack, &format!("{ns}:models/{p}")) else { break };
        if let Some(Value::Object(t)) = m.get("textures") {
            for (k, v) in t {
                if let Some(s) = v.as_str() {
                    if !textures.iter().any(|(kk, _)| kk == k) {
                        textures.push((k.clone(), s.to_string()));
                    }
                }
            }
        }
        match str_of(&m, "parent") {
            Some(par) if !par.starts_with("builtin/") => cur = full(par),
            _ => break,
        }
    }
    let get = |k: &str| textures.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.clone());
    let resolve = |mut v: String| {
        for _ in 0..8 {
            match v.strip_prefix('#') {
                Some(r) => v = get(r)?,
                None => return Some(full(&v)),
            }
        }
        None
    };
    for k in ["layer0", "all", "front", "side", "top", "texture", "cross", "plant", "end", "particle", "0"] {
        if let Some(t) = get(k).and_then(resolve) {
            return Some(t);
        }
    }
    textures.iter().find_map(|(_, v)| resolve(v.clone()))
}

fn texture(pack: &Pack, tex: &str) -> Option<Vec<u8>> {
    let (ns, p) = (namespace(tex), path_of(tex));
    let key = format!("{ns}:textures/{p}");
    let root = *pack.assets.get(&key)?;
    let bytes = read_entry(pack.roots.get(root as usize)?, &format!("assets/{ns}/textures/{p}.png"))?;
    (bytes.len() <= 256 * 1024 && bytes.starts_with(b"\x89PNG")).then_some(bytes)
}
