//! «Автонастройка игры» и «Для слабых ПК»: правка `options.txt` с бэкапом и откатом.
//!
//! Исходные значения изменённых ключей лежат в `dir/.vorda/tuning-backup.json` (`null` — ключа не было).
//! Бэкап хранит самые первые значения игрока: повторный `apply` другого профиля их не теряет.
//!
//! Ключи профиля пишутся в «современном» виде (`graphicsMode`, `renderClouds`, `ao`…), а под конкретную
//! версию игры переводятся здесь: до 1.16 графика — `fancyGraphics`, облака до 1.8 — `clouds`, с 1.19
//! строковые значения в кавычках (`renderClouds:"false"`), `ao` до 1.19 — число 0/1/2. Если ключ уже есть
//! в файле, формат значения (кавычки, число или true/false) берётся из файла — так файл не сломается.
use crate::util::{self, Res};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TuningProfile {
    /// "auto" | "weak"
    pub id: String,
    pub title: String,
    pub description: String,
    pub options: BTreeMap<String, String>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TuningResult {
    pub applied: bool,
    /// "auto" | "weak" | "off"
    pub profile: String,
    /// ключ → (было, стало). Пустая строка в «стало» — ключ удалён из файла (его не было до настройки).
    pub changed: BTreeMap<String, (Option<String>, String)>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Backup {
    profile: String,
    minecraft: String,
    applied_at: String,
    original: BTreeMap<String, Option<String>>,
}

const OPTIONS_LIMIT: u64 = 4 * 1024 * 1024;

pub fn builtin_profiles() -> Vec<TuningProfile> {
    let make = |id: &str, title: &str, description: &str, options: &[(&str, &str)]| TuningProfile {
        id: id.into(),
        title: title.into(),
        description: description.into(),
        options: options.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
    };
    vec![
        make(
            "auto",
            "Автонастройка игры",
            "Умеренные настройки: дальность 10 чанков, меньше частиц, быстрые облака, лимит 120 FPS без VSync. \
             Игра выглядит почти так же, а работает ровнее.",
            &[
                ("renderDistance", "10"),
                ("simulationDistance", "8"),
                ("particles", "1"),
                ("renderClouds", "fast"),
                ("biomeBlendRadius", "2"),
                ("ao", "true"),
                ("enableVsync", "false"),
                ("maxFps", "120"),
            ],
        ),
        make(
            "weak",
            "Для слабых ПК",
            "Максимум FPS: дальность 6 чанков, быстрая графика, минимум частиц, без облаков и теней сущностей. \
             Свои настройки вернутся, когда выключишь режим.",
            &[
                ("renderDistance", "6"),
                ("simulationDistance", "5"),
                ("graphicsMode", "0"),
                ("particles", "2"),
                ("entityShadows", "false"),
                ("biomeBlendRadius", "0"),
                ("renderClouds", "false"),
                ("entityDistanceScaling", "0.75"),
                ("mipmapLevels", "0"),
                ("ao", "false"),
                ("enableVsync", "false"),
            ],
        ),
    ]
}

/// Профили из `packs/optimization-profiles.json`: `{ "profiles": [ … ] }` или просто массив.
/// Терпим к формату: неизвестные поля игнорируем, значения-числа и true/false превращаем в строки,
/// профили не с id «auto»/«weak» пропускаем, недостающие title/description берём у встроенных.
pub fn load_profiles(path: &Path) -> Option<Vec<TuningProfile>> {
    let value: Value = util::read_json(path, 1024 * 1024).ok().flatten()?;
    let list = match &value {
        Value::Array(a) => a,
        Value::Object(o) => o.get("profiles")?.as_array()?,
        _ => return None,
    };
    let builtin = builtin_profiles();
    let mut out: Vec<TuningProfile> = Vec::new();
    for p in list {
        let Some(id) = p.get("id").and_then(Value::as_str).map(str::trim) else { continue };
        let Some(base) = builtin.iter().find(|b| b.id == id) else { continue };
        let text = |key: &str, fallback: &str| {
            p.get(key).and_then(Value::as_str).map(|s| util::clean_text(s, 400)).filter(|s| !s.is_empty()).unwrap_or_else(|| fallback.to_string())
        };
        let mut options = BTreeMap::new();
        for (k, v) in p.get("options").and_then(Value::as_object).into_iter().flatten() {
            let value = match v {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.to_string(),
                Value::Bool(b) => b.to_string(),
                _ => continue,
            };
            let key_ok = !k.is_empty() && k.len() <= 100 && !k.contains([':', '\n', '\r']);
            if key_ok && value.len() <= 1000 && !value.contains(['\n', '\r']) {
                options.insert(k.clone(), value);
            }
        }
        if options.is_empty() {
            continue;
        }
        let profile = TuningProfile { id: id.to_string(), title: text("title", &base.title), description: text("description", &base.description), options };
        out.retain(|x| x.id != profile.id);
        out.push(profile);
    }
    (!out.is_empty()).then_some(out)
}

/// Применяет профиль. Числовые «тяжёлые» настройки только уменьшаются (если у игрока уже меньше —
/// остаётся его значение). При повторном вызове считает от исходных значений игрока.
pub fn apply(dir: &Path, minecraft: &str, profile: &TuningProfile) -> Res<TuningResult> {
    if profile.id != "auto" && profile.id != "weak" {
        return Err("Неизвестный профиль настройки.".into());
    }
    let mut file = Options::read(&options_path(dir))?;
    let before = file.clone();
    let backup = read_backup(dir);
    let minor = mc_minor(minecraft);

    // Исходное состояние игрока: текущие значения, поверх — сохранённые в бэкапе.
    let mut original = file.clone();
    if let Some(b) = &backup {
        for (k, v) in &b.original {
            original.set_opt(k, v.as_deref());
        }
    }
    file = original.clone();

    let mut touched: BTreeMap<String, Option<String>> = BTreeMap::new();
    for (key, value) in &profile.options {
        for (k, v) in adapt(key, value, minor, &original) {
            touched.entry(k.clone()).or_insert_with(|| original.get(&k).map(str::to_string));
            file.set(&k, &v);
        }
    }
    // В бэкапе — только ключи этого профиля; остальные уже возвращены игроку выше.
    let mut keep: BTreeMap<String, Option<String>> = BTreeMap::new();
    for (k, v) in touched {
        let first = backup.as_ref().and_then(|b| b.original.get(&k).cloned()).unwrap_or(v);
        keep.insert(k, first);
    }

    let changed = diff(&before, &file);
    if !changed.is_empty() || !file.exists {
        file.write(&options_path(dir))?;
    }
    let record = Backup { profile: profile.id.clone(), minecraft: minecraft.to_string(), applied_at: util::iso_now(), original: keep };
    util::write_json(&backup_path(dir), &record)?;
    Ok(TuningResult { applied: true, profile: profile.id.clone(), changed })
}

/// Возвращает настройки игрока и удаляет бэкап. Нет бэкапа — `applied: false`.
pub fn restore(dir: &Path) -> Res<TuningResult> {
    let off = |applied| TuningResult { applied, profile: "off".into(), changed: BTreeMap::new() };
    let path = backup_path(dir);
    let Some(backup) = read_backup(dir) else {
        let _ = fs::remove_file(&path);
        return Ok(off(false));
    };
    let mut file = Options::read(&options_path(dir))?;
    let before = file.clone();
    for (k, v) in &backup.original {
        file.set_opt(k, v.as_deref());
    }
    let changed = diff(&before, &file);
    if !changed.is_empty() {
        file.write(&options_path(dir))?;
    }
    fs::remove_file(&path).map_err(|e| format!("Не удалось удалить бэкап настроек ({e})."))?;
    Ok(TuningResult { changed, ..off(true) })
}

/// Какой профиль сейчас применён (по бэкапу).
pub fn current(dir: &Path) -> Option<String> {
    read_backup(dir).map(|b| b.profile).filter(|p| p == "auto" || p == "weak")
}

// ---------------------------------------------------------------------------------------------

fn options_path(dir: &Path) -> PathBuf {
    dir.join("options.txt")
}

fn backup_path(dir: &Path) -> PathBuf {
    dir.join(".vorda").join("tuning-backup.json")
}

/// Бэкап; повреждённый откладывается в `tuning-backup.broken.json`, чтобы его не перезаписать молча.
fn read_backup(dir: &Path) -> Option<Backup> {
    let path = backup_path(dir);
    match util::read_json::<Backup>(&path, 1024 * 1024) {
        Ok(found) => found,
        Err(_) => {
            let _ = fs::rename(&path, dir.join(".vorda").join("tuning-backup.broken.json"));
            None
        }
    }
}

fn diff(before: &Options, after: &Options) -> BTreeMap<String, (Option<String>, String)> {
    let mut keys: Vec<&str> = before.keys().chain(after.keys()).collect();
    keys.sort();
    keys.dedup();
    keys.into_iter()
        .filter_map(|k| {
            let (a, b) = (before.get(k), after.get(k));
            (a != b).then(|| (k.to_string(), (a.map(str::to_string), b.unwrap_or_default().to_string())))
        })
        .collect()
}

/// Версия Minecraft → «минорный» номер для сравнений, как `mcAtLeast` в старом коде:
/// 1.20.1 → 20; 26.x и новее → 100+; снапшоты «24w10a» — по году; альфы/беты — 0;
/// непонятное (в т. ч. пустое) считаем новейшим: современные ключи безопаснее.
pub(crate) fn mc_minor(version: &str) -> u32 {
    let v = version.trim().to_ascii_lowercase();
    let b = v.as_bytes();
    if (b.first().is_some_and(|c| *c == b'a' || *c == b'b') && b.get(1).is_some_and(u8::is_ascii_digit))
        || v.starts_with("rd-")
        || v.starts_with("c0.")
        || v.starts_with("inf-")
    {
        return 0;
    }
    if b.len() >= 5 && b[..2].iter().all(u8::is_ascii_digit) && b[2] == b'w' && b[3..5].iter().all(u8::is_ascii_digit) {
        let year: u32 = v[..2].parse().unwrap_or(99);
        return match year {
            0..=12 => 4,
            13 => 7,
            14 => 8,
            15 => 9,
            16 => 10,
            17 => 12,
            18 => 13,
            19 => 14,
            20 => 16,
            21 => 17,
            22 => 19,
            23 => 20,
            24 | 25 => 21,
            y => 100 + y,
        };
    }
    let mut parts = v.split(|c: char| !c.is_ascii_digit());
    let major: Option<u32> = parts.next().and_then(|p| p.parse().ok());
    match major {
        Some(1) => v
            .strip_prefix("1.")
            .map(|rest| rest.chars().take_while(char::is_ascii_digit).collect::<String>())
            .and_then(|d| d.parse().ok())
            .unwrap_or(100),
        Some(m) if m >= 2 => 100 + m,
        _ => 100,
    }
}

/// Куда «легче» для ПК двигается значение.
#[derive(Clone, Copy, PartialEq)]
enum Lighter {
    Lower,
    Higher,
    Any,
}

/// Ключ профиля → строки `options.txt` под версию игры с учётом текущего значения.
fn adapt(key: &str, value: &str, minor: u32, file: &Options) -> Vec<(String, String)> {
    let value = unquote(value.trim());
    let existing = |k: &str| file.get(k).map(str::to_string);
    let mut out = Vec::new();
    let mut put = |k: &str, v: String, lighter: Lighter| {
        let now = existing(k);
        let v = match (&now, lighter) {
            (Some(n), Lighter::Lower | Lighter::Higher) => match (unquote(n).parse::<f64>(), v.parse::<f64>()) {
                (Ok(have), Ok(want)) if (lighter == Lighter::Lower && have < want) || (lighter == Lighter::Higher && have > want) => n.clone(),
                _ => v,
            },
            _ => v,
        };
        out.push((k.to_string(), v));
    };
    match key {
        "renderDistance" | "maxFps" | "mipmapLevels" => put(key, value, Lighter::Lower),
        "simulationDistance" if minor >= 18 => put(key, value, Lighter::Lower),
        "simulationDistance" => {}
        "biomeBlendRadius" if minor >= 13 => put(key, value, Lighter::Lower),
        "biomeBlendRadius" => {}
        "entityDistanceScaling" if minor >= 16 => put(key, value, Lighter::Lower),
        "entityDistanceScaling" => {}
        "particles" => put(key, value, Lighter::Higher),
        "graphicsMode" if minor >= 16 => {
            let now = existing("graphicsMode");
            match now.as_deref() {
                // Вдруг в будущих версиях режим станет строкой — тогда пишем строку в том же виде.
                Some(n) if n.starts_with('"') => {
                    let name = match value.as_str() {
                        "0" => "fast",
                        "1" => "fancy",
                        "2" => "fabulous",
                        other => other,
                    };
                    let current_rank = match unquote(n).as_str() {
                        "fast" => 0,
                        "fancy" => 1,
                        _ => 2,
                    };
                    let want_rank: u8 = value.parse().unwrap_or(2);
                    if current_rank > want_rank {
                        out.push(("graphicsMode".into(), format!("\"{name}\"")));
                    }
                }
                _ => put("graphicsMode", value, Lighter::Lower),
            }
        }
        "graphicsMode" => {
            let fancy = value != "0";
            // Только «вниз»: если у игрока уже быстрая графика, не включаем красивую.
            if !(fancy && existing("fancyGraphics").as_deref() == Some("false")) {
                out.push(("fancyGraphics".into(), fancy.to_string()));
            }
        }
        "renderClouds" => {
            let rank = |s: &str| match s {
                "false" | "off" => 0,
                "fast" => 1,
                _ => 2,
            };
            let want = match value.as_str() {
                "off" => "false".to_string(),
                "fancy" => "true".to_string(),
                v => v.to_string(),
            };
            let (k, quoted) = if minor < 8 { ("clouds", false) } else { ("renderClouds", minor >= 19) };
            let want = if k == "clouds" { (rank(&want) > 0).to_string() } else { want };
            let now = existing(k);
            if now.as_deref().is_some_and(|n| rank(&unquote(n)) < rank(&want)) {
                return out;
            }
            // Формат кавычек — как в файле; если ключа нет — по версии.
            let quoted = now.as_deref().map(|n| n.starts_with('"')).unwrap_or(quoted);
            out.push((k.to_string(), if quoted { format!("\"{want}\"") } else { want }));
        }
        "ao" => {
            let on = !matches!(value.as_str(), "false" | "0" | "off");
            let now = existing("ao");
            let numeric = match now.as_deref() {
                Some(n) => n.parse::<u8>().is_ok(),
                None => minor < 19,
            };
            out.push(("ao".into(), if numeric { (if on { "2" } else { "0" }).into() } else { on.to_string() }));
        }
        "fancyGraphics" | "clouds" | "enableVsync" | "entityShadows" => put(key, value, Lighter::Any),
        // Незнакомый ключ из внешнего профиля пишем как есть.
        _ => put(key, value, Lighter::Any),
    }
    out
}

fn unquote(v: &str) -> String {
    let v = v.trim();
    v.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(v).to_string()
}

/// `options.txt` построчно: порядок, строки без «:», перевод строк и BOM сохраняются.
#[derive(Clone)]
struct Options {
    lines: Vec<Line>,
    eol: &'static str,
    bom: bool,
    trailing: bool,
    exists: bool,
}

#[derive(Clone)]
enum Line {
    Raw(String),
    Pair(String, String),
}

impl Options {
    fn read(path: &Path) -> Res<Options> {
        if fs::symlink_metadata(path).is_ok() && !util::real_file(path) {
            return Err("options.txt — не обычный файл (ссылка или папка), лаунчер его не трогает.".into());
        }
        let Some(bytes) = util::read_limited(path, OPTIONS_LIMIT)? else {
            return Ok(Options { lines: Vec::new(), eol: "\n", bom: false, trailing: true, exists: false });
        };
        let bom = bytes.starts_with(b"\xEF\xBB\xBF");
        let text = String::from_utf8(util::strip_bom(&bytes).to_vec())
            .map_err(|_| "options.txt в непонятной кодировке — лаунчер не будет его менять.".to_string())?;
        let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let trailing = text.is_empty() || text.ends_with('\n');
        let body = text.strip_suffix('\n').map(|t| t.strip_suffix('\r').unwrap_or(t)).unwrap_or(&text);
        let lines = if body.is_empty() && text.is_empty() {
            Vec::new()
        } else {
            body.split('\n')
                .map(|l| {
                    let l = l.strip_suffix('\r').unwrap_or(l);
                    match l.find(':') {
                        Some(i) if i > 0 => Line::Pair(l[..i].to_string(), l[i + 1..].to_string()),
                        _ => Line::Raw(l.to_string()),
                    }
                })
                .collect()
        };
        Ok(Options { lines, eol, bom, trailing, exists: true })
    }

    fn keys(&self) -> impl Iterator<Item = &str> {
        self.lines.iter().filter_map(|l| match l {
            Line::Pair(k, _) => Some(k.as_str()),
            Line::Raw(_) => None,
        })
    }

    /// Значение ключа; при повторах действует последнее (так читает игра).
    fn get(&self, key: &str) -> Option<&str> {
        self.lines.iter().rev().find_map(|l| match l {
            Line::Pair(k, v) if k == key => Some(v.as_str()),
            _ => None,
        })
    }

    fn set(&mut self, key: &str, value: &str) {
        let mut found = false;
        for l in &mut self.lines {
            if let Line::Pair(k, v) = l {
                if k == key {
                    *v = value.to_string();
                    found = true;
                }
            }
        }
        if !found {
            self.lines.push(Line::Pair(key.to_string(), value.to_string()));
        }
    }

    fn set_opt(&mut self, key: &str, value: Option<&str>) {
        match value {
            Some(v) => self.set(key, v),
            None => self.lines.retain(|l| !matches!(l, Line::Pair(k, _) if k == key)),
        }
    }

    fn write(&self, path: &Path) -> Res<()> {
        let mut text = String::new();
        if self.bom {
            text.push('\u{FEFF}');
        }
        let body: Vec<String> = self
            .lines
            .iter()
            .map(|l| match l {
                Line::Raw(s) => s.clone(),
                Line::Pair(k, v) => format!("{k}:{v}"),
            })
            .collect();
        text.push_str(&body.join(self.eol));
        if self.trailing && !body.is_empty() {
            text.push_str(self.eol);
        }
        util::atomic_write(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(id: &str) -> TuningProfile {
        builtin_profiles().into_iter().find(|p| p.id == id).unwrap()
    }

    const MODERN: &str = "version:3465\r\nautoJump:false\r\nrenderDistance:12\r\nsimulationDistance:4\r\ngraphicsMode:1\r\nao:true\r\nbiomeBlendRadius:2\r\nrenderClouds:\"true\"\r\nparticles:0\r\nentityShadows:true\r\nentityDistanceScaling:0.5\r\nmipmapLevels:4\r\nkey_key.attack:key.mouse.left\r\nlastServer:mc.example.org:25565\r\nsoundCategory_master:1.0\r\n";

    #[test]
    fn weak_on_modern_and_restore() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        fs::write(d.join("options.txt"), MODERN).unwrap();
        let r = apply(d, "1.20.1", &profile("weak")).unwrap();
        assert!(r.applied);
        let text = fs::read_to_string(d.join("options.txt")).unwrap();
        assert!(text.contains("\r\nrenderDistance:6\r\n"));
        assert!(text.contains("\r\nsimulationDistance:4\r\n"), "у игрока было меньше — оставили");
        assert!(text.contains("graphicsMode:0\r\n"));
        assert!(text.contains("renderClouds:\"false\"\r\n"));
        assert!(text.contains("particles:2\r\n"));
        assert!(text.contains("ao:false\r\n"));
        assert!(text.contains("entityDistanceScaling:0.5\r\n"), "0.5 меньше 0.75 — не трогаем");
        assert!(text.contains("key_key.attack:key.mouse.left\r\n"));
        assert!(text.contains("lastServer:mc.example.org:25565\r\n"));
        assert!(text.starts_with("version:3465\r\nautoJump:false\r\n"));
        assert!(!text.contains("fancyGraphics"));
        assert_eq!(r.changed.get("renderDistance"), Some(&(Some("12".to_string()), "6".to_string())));
        assert!(!r.changed.contains_key("simulationDistance"));
        assert_eq!(current(d).as_deref(), Some("weak"));

        // Повторно — уже «auto»: считается от исходных значений игрока, а не от «weak».
        let r = apply(d, "1.20.1", &profile("auto")).unwrap();
        let text = fs::read_to_string(d.join("options.txt")).unwrap();
        assert!(text.contains("renderDistance:10\r\n"));
        assert!(text.contains("graphicsMode:1\r\n"), "auto графику не трогает — вернулась игроку");
        assert!(text.contains("renderClouds:\"fast\"\r\n"));
        assert!(text.contains("particles:1\r\n"));
        assert!(text.contains("enableVsync:false\r\n") && text.contains("maxFps:120\r\n"));
        assert_eq!(r.profile, "auto");
        assert_eq!(current(d).as_deref(), Some("auto"));

        let r = restore(d).unwrap();
        assert!(r.applied);
        assert_eq!(r.profile, "off");
        assert_eq!(fs::read_to_string(d.join("options.txt")).unwrap(), MODERN);
        assert_eq!(current(d), None);
        assert!(!restore(d).unwrap().applied);
    }

    #[test]
    fn legacy_versions_use_old_keys() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        fs::write(d.join("options.txt"), "renderDistance:16\nfancyGraphics:true\nrenderClouds:true\nao:2\nparticles:0\n").unwrap();
        apply(d, "1.12.2", &profile("weak")).unwrap();
        let text = fs::read_to_string(d.join("options.txt")).unwrap();
        assert!(text.contains("fancyGraphics:false\n"));
        assert!(text.contains("renderClouds:false\n"), "1.8–1.12: без кавычек");
        assert!(text.contains("ao:0\n"));
        assert!(!text.contains("graphicsMode") && !text.contains("simulationDistance") && !text.contains("biomeBlendRadius"));
        assert!(!text.contains("entityDistanceScaling"));
        restore(d).unwrap();
        let text = fs::read_to_string(d.join("options.txt")).unwrap();
        assert_eq!(text, "renderDistance:16\nfancyGraphics:true\nrenderClouds:true\nao:2\nparticles:0\n");

        // 1.7.10: облака — «clouds».
        apply(d, "1.7.10", &profile("weak")).unwrap();
        assert!(fs::read_to_string(d.join("options.txt")).unwrap().contains("clouds:false\n"));
        restore(d).unwrap();
        // 1.13–1.15: графика ещё fancyGraphics, облака без кавычек.
        apply(d, "1.14.4", &profile("weak")).unwrap();
        let text = fs::read_to_string(d.join("options.txt")).unwrap();
        assert!(text.contains("fancyGraphics:false") && text.contains("renderClouds:false") && text.contains("biomeBlendRadius:0"));
    }

    #[test]
    fn creates_missing_options() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let r = apply(d, "26.1", &profile("weak")).unwrap();
        assert!(r.changed.values().all(|(old, _)| old.is_none()));
        let text = fs::read_to_string(d.join("options.txt")).unwrap();
        assert!(text.contains("renderClouds:\"false\"\n") && text.contains("simulationDistance:5\n") && text.contains("ao:false\n"));
        let r = restore(d).unwrap();
        assert_eq!(r.changed.get("renderDistance"), Some(&(Some("6".to_string()), String::new())));
        assert_eq!(fs::read_to_string(d.join("options.txt")).unwrap(), "");
    }

    #[test]
    fn versions_compare_like_old_code() {
        assert_eq!(mc_minor("1.20.1"), 20);
        assert_eq!(mc_minor("1.8.9"), 8);
        assert_eq!(mc_minor("1.21-pre1"), 21);
        assert_eq!(mc_minor("1.21 Pre-Release 1"), 21);
        assert!(mc_minor("26.1") > 21);
        assert_eq!(mc_minor("24w10a"), 21);
        assert_eq!(mc_minor("b1.7.3"), 0);
        assert_eq!(mc_minor(""), 100);
    }

    #[test]
    fn external_profiles_are_tolerant() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("optimization-profiles.json");
        fs::write(
            &path,
            r#"{"schema":2,"profiles":[
                {"id":"weak","options":{"renderDistance":5,"entityShadows":false,"renderClouds":"\"false\"","bad\nkey":"1"},"unknown":[1]},
                {"id":"ultra","options":{"renderDistance":32}},
                {"title":"без id"}
            ]}"#,
        )
        .unwrap();
        let list = load_profiles(&path).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].title, "Для слабых ПК");
        assert_eq!(list[0].options.get("renderDistance").map(String::as_str), Some("5"));
        assert_eq!(list[0].options.len(), 3);
        let d = dir.path();
        fs::write(d.join("options.txt"), "renderClouds:\"true\"\n").unwrap();
        apply(d, "1.20.1", &list[0]).unwrap();
        let text = fs::read_to_string(d.join("options.txt")).unwrap();
        assert!(text.contains("renderClouds:\"false\"\n") && text.contains("renderDistance:5\n") && text.contains("entityShadows:false\n"));
        assert!(load_profiles(&d.join("none.json")).is_none());
    }

    #[test]
    fn broken_backup_is_kept_aside() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        fs::create_dir_all(d.join(".vorda")).unwrap();
        fs::write(d.join(".vorda/tuning-backup.json"), "{oops").unwrap();
        assert_eq!(current(d), None);
        assert!(d.join(".vorda/tuning-backup.broken.json").exists());
        assert!(!restore(d).unwrap().applied);
    }
}
