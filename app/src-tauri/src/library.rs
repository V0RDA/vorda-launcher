//! Библиотека установленных сборок (BRIDGE §5). Формат `vorda-instance.json` совместим со старым лаунчером:
//! неизвестные поля сохраняются при перезаписи.
use crate::runtime::{self, Layout};
use crate::util::{self, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const MANIFEST: &str = "vorda-instance.json";
const MANIFEST_LIMIT: u64 = 512 * 1024;
const SETTINGS: &str = "settings.json";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockedFile {
    pub name: String,
    pub file_name: String,
    pub website: Option<String>,
    pub folder: String,
    pub sha1: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub minecraft: Option<String>,
    pub loader: Option<String>,
    pub loader_version: Option<String>,
    pub source: String,
    pub catalog_id: Option<String>,
    pub version: Option<String>,
    pub logo: Option<String>,
    pub installed_at: Option<String>,
    pub last_played_at: Option<String>,
    pub playtime_min: u64,
    pub mod_count: usize,
    pub effect: String,
    pub ru: bool,
    pub blocked: Vec<BlockedFile>,
    pub prepared: bool,
    /// Итог последней проверки совместимости (из vorda-instance.json, поле "verify").
    pub verify: Option<Value>,
    /// Только от library_create: версию загрузчика не удалось проверить (нет сети).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
    #[serde(skip)]
    pub loader_spec: Option<String>,
    #[serde(skip)]
    pub server: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub root: String,
    pub found: bool,
    pub instances: Vec<Instance>,
    pub warnings: Vec<String>,
    pub elapsed_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PackSettings {
    pub memory_mode: String,
    pub memory_mb: u32,
    pub java_path: String,
    pub jvm_args: String,
    pub game_tuning: String,
    pub link: String,
    pub effect: String,
    pub server: String,
    /// Окно игры для этой сборки: "inherit" | "window" | "fullscreen"; размер 0 — как в общих настройках.
    pub game_window: String,
    pub game_width: u32,
    pub game_height: u32,
    /// FPS-бустер для этой сборки: "inherit" | "on" | "off".
    pub boost: String,
}

impl Default for PackSettings {
    fn default() -> Self {
        Self {
            memory_mode: "inherit".into(),
            memory_mb: 4096,
            java_path: String::new(),
            jvm_args: String::new(),
            game_tuning: "inherit".into(),
            link: "inherit".into(),
            effect: "catalog".into(),
            server: String::new(),
            game_window: "inherit".into(),
            game_width: 0,
            game_height: 0,
            boost: "inherit".into(),
        }
    }
}

pub fn validate_settings(mut s: PackSettings) -> Res<PackSettings> {
    let one = |v: &str, allowed: &[&str], what: &str| -> Res<()> {
        if allowed.contains(&v) { Ok(()) } else { Err(format!("Недопустимое значение «{what}».")) }
    };
    one(&s.memory_mode, &["inherit", "auto", "manual"], "память")?;
    s.memory_mb = (s.memory_mb.clamp(1024, 32768) / 256) * 256;
    one(&s.game_tuning, &["inherit", "off", "auto", "weak"], "автонастройка")?;
    one(&s.link, &["inherit", "on", "off"], "VORDA Link")?;
    one(&s.boost, &["inherit", "on", "off"], "FPS-бустер")?;
    one(&s.effect, &["catalog", "embers", "snow", "leaves", "sparks", "bubbles", "stars", "aurora", "none"], "эффект")?;
    s.java_path = s.java_path.trim().to_string();
    if !s.java_path.is_empty() {
        let path = Path::new(&s.java_path);
        let name = path.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        if !path.is_absolute() || !crate::platform::java::custom_names(crate::platform::OS).contains(&name.as_str()) {
            return Err(crate::platform::java::custom_hint(crate::platform::OS).into());
        }
        // Java from a network share would run another computer's code (security audit 19.11).
        if !util::local_disk_path(path) {
            return Err("Java должна лежать на диске этого компьютера, не в сетевой папке.".into());
        }
    }
    if s.jvm_args.chars().count() > 1000 || s.jvm_args.contains(['\n', '\r', '\0']) {
        return Err("Аргументы Java: одна строка до 1000 знаков.".into());
    }
    runtime::validate_jvm_args(&s.jvm_args)?;
    one(&s.game_window, &["inherit", "window", "fullscreen"], "окно игры")?;
    if s.game_width != 0 || s.game_height != 0 {
        s.game_width = s.game_width.clamp(640, 7680);
        s.game_height = s.game_height.clamp(480, 4320);
    }
    s.server = s.server.trim().to_ascii_lowercase();
    if !s.server.is_empty() && parse_server(&s.server).is_none() {
        return Err("Адрес сервера: host или host:port.".into());
    }
    Ok(s)
}

/// `host[:port]` → (host, port). Только латинские буквы, цифры, точки и дефисы.
pub fn parse_server(text: &str) -> Option<(String, u16)> {
    let text = text.trim().to_ascii_lowercase();
    let (host, port) = match text.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse::<u16>().ok().filter(|p| *p > 0)?),
        None => (text.clone(), 25565),
    };
    let ok = !host.is_empty()
        && host.len() <= 253
        && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        && !host.starts_with(['.', '-'])
        && !host.ends_with(['.', '-']);
    ok.then_some((host, port))
}

pub fn instance_dir(layout: &Layout, slug: &str) -> Res<PathBuf> {
    if !util::valid_slug(slug) {
        return Err("Недопустимое имя папки сборки.".into());
    }
    let instances = layout.instances();
    if !util::real_dir(&instances) {
        return Err("Папка сборок VORDA недоступна.".into());
    }
    let dir = instances.join(slug);
    if !util::real_dir(&dir) || !util::real_file(&dir.join(MANIFEST)) {
        return Err("Сборка не найдена. Обнови Библиотеку.".into());
    }
    Ok(dir)
}

pub fn read_manifest(dir: &Path) -> Res<Map<String, Value>> {
    let value: Value = util::read_json(&dir.join(MANIFEST), MANIFEST_LIMIT)?.ok_or("Описание сборки не найдено.")?;
    match value {
        Value::Object(map) => Ok(map),
        _ => Err("Описание сборки повреждено.".into()),
    }
}

pub fn write_manifest(dir: &Path, manifest: &Map<String, Value>) -> Res<()> {
    util::write_json(&dir.join(MANIFEST), manifest)
}

/// Изменяет поля описания сборки, сохраняя остальные.
pub fn update_manifest(dir: &Path, change: impl FnOnce(&mut Map<String, Value>)) -> Res<Map<String, Value>> {
    let mut manifest = read_manifest(dir)?;
    change(&mut manifest);
    write_manifest(dir, &manifest)?;
    Ok(manifest)
}

pub fn read_settings(dir: &Path) -> PackSettings {
    util::read_json::<PackSettings>(&dir.join(".vorda").join(SETTINGS), 64 * 1024)
        .ok()
        .flatten()
        .and_then(|s| validate_settings(s).ok())
        .unwrap_or_default()
}

pub fn save_settings(dir: &Path, patch: &Value) -> Res<PackSettings> {
    let fields = patch.as_object().ok_or("Настройки сборки должны быть объектом.")?;
    let mut merged = serde_json::to_value(read_settings(dir)).map_err(|e| e.to_string())?;
    for (key, value) in fields {
        if merged.get(key).is_none() {
            return Err(format!("Неизвестная настройка сборки «{key}»."));
        }
        merged[key] = value.clone();
    }
    let next: PackSettings = serde_json::from_value(merged).map_err(|_| "Неверный тип значения настройки.")?;
    let next = validate_settings(next)?;
    util::write_json(&dir.join(".vorda").join(SETTINGS), &next)?;
    Ok(next)
}

fn text(map: &Map<String, Value>, key: &str, max: usize) -> Option<String> {
    map.get(key).and_then(Value::as_str).map(|s| util::clean_text(s, max)).filter(|s| !s.is_empty())
}

/// Число модов: файлы `mods/*.jar` (выключенные не считаются).
pub fn count_mods(dir: &Path) -> usize {
    fs::read_dir(dir.join("mods"))
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|e| e.file_name().to_string_lossy().to_ascii_lowercase().ends_with(".jar"))
                .count()
        })
        .unwrap_or(0)
}

/// Описание сборки → карточка Библиотеки. `effect_of`: catalogId → эффект каталога.
pub fn to_instance(slug: &str, dir: &Path, manifest: &Map<String, Value>, effect_of: &dyn Fn(&str) -> Option<&'static str>) -> Instance {
    let loader_spec = text(manifest, "loader", 80);
    let parsed = runtime::parse_loader_spec(loader_spec.as_deref()).ok().flatten();
    let settings = read_settings(dir);
    let catalog_id = text(manifest, "catalogId", 120);
    let effect = if settings.effect != "catalog" {
        settings.effect.clone()
    } else {
        catalog_id.as_deref().and_then(effect_of).unwrap_or("none").to_string()
    };
    let minecraft = text(manifest, "minecraft", 40);
    let prepared = minecraft.as_deref().is_some_and(|mc| {
        let loader = parsed.clone().and_then(|(k, v)| v.map(|v| (k, v)));
        runtime::marker_matches(dir, mc, loader.as_ref())
    });
    let blocked = manifest
        .get("blocked")
        .and_then(|b| serde_json::from_value::<Vec<BlockedFile>>(b.clone()).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|b| util::valid_file_name(&b.file_name) && !dir.join(&b.folder).join(&b.file_name).exists())
        .take(100)
        .collect();
    let server = manifest.get("server").and_then(|s| s.get("address")).and_then(Value::as_str).map(str::to_owned);
    Instance {
        id: slug.to_string(),
        name: text(manifest, "name", 80).unwrap_or_else(|| slug.to_string()),
        loader: parsed.as_ref().map(|(k, _)| k.id().to_string()).or_else(|| minecraft.as_ref().map(|_| "vanilla".into())),
        loader_version: parsed.and_then(|(_, v)| v),
        minecraft,
        source: text(manifest, "source", 40).unwrap_or_else(|| "custom".into()),
        catalog_id,
        version: text(manifest, "version", 60),
        logo: text(manifest, "logo", 400).filter(|l| l.starts_with("https://") || l.starts_with("data:image/")).or_else(|| studio_icon(dir)),
        installed_at: text(manifest, "installedAt", 40),
        last_played_at: text(manifest, "lastPlayedAt", 40),
        playtime_min: manifest.get("playtimeMin").and_then(Value::as_u64).unwrap_or(0),
        mod_count: count_mods(dir),
        effect,
        ru: manifest.get("localization").is_some_and(|l| l["language"] == "ru_ru") || text(manifest, "translation", 60).is_some(),
        blocked,
        prepared,
        verify: manifest.get("verify").filter(|v| v.is_object()).cloned(),
        warning: None,
        loader_spec,
        server,
    }
}

/// Своя иконка сборки из Студии («Выпуск» → меню): в манифест её не кладём (logo — только URL до 400 символов),
/// карточка берёт PNG до 64 КБ прямо с диска.
fn studio_icon(dir: &Path) -> Option<String> {
    let png = dir.join(".vorda").join("studio").join("publish").join("menu").join("icon.png");
    util::real_file(&png).then_some(())?;
    util::read_limited(&png, 64 * 1024).ok().flatten().and_then(|b| crate::content::png_data_url(&b))
}

pub fn scan(layout: &Layout, effect_of: &dyn Fn(&str) -> Option<&'static str>) -> Res<Snapshot> {
    let started = std::time::Instant::now();
    let root = layout.instances();
    let mut snapshot = Snapshot { root: root.display().to_string(), found: true, instances: Vec::new(), warnings: Vec::new(), elapsed_ms: 0 };
    let entries = match fs::read_dir(&root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            snapshot.found = false;
            return Ok(snapshot);
        }
        Err(_) => return Err("Нет доступа к папке сборок VORDA.".into()),
    };
    for entry in entries.filter_map(Result::ok).take(4096) {
        let slug = entry.file_name().to_string_lossy().into_owned();
        if !util::valid_slug(&slug) || !util::real_dir(&entry.path()) {
            continue;
        }
        let dir = entry.path();
        if !util::real_file(&dir.join(MANIFEST)) {
            continue;
        }
        match read_manifest(&dir) {
            Ok(manifest) => snapshot.instances.push(to_instance(&slug, &dir, &manifest, effect_of)),
            Err(error) => snapshot.warnings.push(format!("{slug}: {error}")),
        }
    }
    // Последняя запущенная — первой (карусель «Мои сборки»), затем недавно установленные.
    snapshot.instances.sort_by(|a, b| {
        b.last_played_at
            .cmp(&a.last_played_at)
            .then(b.installed_at.cmp(&a.installed_at))
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    snapshot.elapsed_ms = started.elapsed().as_millis() as u64;
    Ok(snapshot)
}

/// catalogId → slug установленной сборки (для отметки «уже стоит» в каталоге).
pub fn installed_catalog(snapshot: &Snapshot) -> HashMap<String, String> {
    snapshot.instances.iter().filter_map(|i| i.catalog_id.clone().map(|c| (c, i.id.clone()))).collect()
}

/// «Чистый Minecraft» / «Собрать свою»: папка с описанием. Подготовка — при первом «Играть».
pub fn create(layout: &Layout, name: &str, minecraft: &str, loader: Option<(runtime::LoaderKind, String)>) -> Res<(String, PathBuf)> {
    let instances = layout.instances();
    fs::create_dir_all(&instances).map_err(|_| "Не удалось создать папку сборок.")?;
    let title = util::clean_text(name, 60);
    let title = if title.is_empty() {
        match &loader {
            Some((kind, _)) => format!("Minecraft {minecraft} · {}", kind.title()),
            None => format!("Minecraft {minecraft}"),
        }
    } else {
        title
    };
    let slug = util::free_slug(&instances, &util::slugify(&title));
    let dir = instances.join(&slug);
    for folder in ["mods", "resourcepacks", "shaderpacks", "saves", ".vorda"] {
        fs::create_dir_all(dir.join(folder)).map_err(|_| "Не удалось создать папку сборки.")?;
    }
    let manifest = json!({
        "name": title, "slug": slug, "source": if loader.is_some() { "custom" } else { "vanilla" },
        "projectId": null, "fileId": null, "version": format!("Minecraft {minecraft}"), "logo": null,
        "minecraft": minecraft,
        "loader": loader.as_ref().map(|(k, v)| format!("{}-{v}", k.id())),
        "installedAt": util::iso_now(), "files": 0, "blocked": []
    });
    util::write_json(&dir.join(MANIFEST), &manifest)?;
    Ok((slug, dir))
}

pub fn rename(dir: &Path, name: &str) -> Res<()> {
    let name = util::clean_text(name, 60);
    if name.is_empty() {
        return Err("Название не может быть пустым.".into());
    }
    update_manifest(dir, |m| {
        m.insert("name".into(), json!(name));
    })?;
    Ok(())
}

pub fn delete(dir: &Path) -> Res<()> {
    delete_with_retry(dir, 6, std::time::Duration::from_millis(400))
}

/// pack-test 07.12: «Удалить» сразу после установки падало с os error 32 — jar ещё читает фоновый разбор модов
/// (content.rs) или антивирус. Занятый файл отпускают за доли секунды: повторяем, а не пугаем игрока.
fn delete_with_retry(dir: &Path, attempts: u32, pause: std::time::Duration) -> Res<()> {
    let mut last = None;
    for attempt in 0..attempts.max(1) {
        match fs::remove_dir_all(dir) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && attempt > 0 => return Ok(()),
            Err(e) => {
                // Не «занято» (нет прав, путь) — повтор не поможет.
                let busy = matches!(e.raw_os_error(), Some(32 | 33 | 5)) || e.kind() == std::io::ErrorKind::DirectoryNotEmpty;
                last = Some(e);
                if !busy {
                    break;
                }
                std::thread::sleep(pause);
            }
        }
    }
    let e = last.map(|e| e.to_string()).unwrap_or_default();
    Err(format!("Не удалось удалить сборку ({e}). Закрой игру и программы, которые держат её файлы."))
}

/// Отметить запуск: время и счётчик игрового времени.
pub fn mark_played(dir: &Path, minutes: u64) {
    let _ = update_manifest(dir, |m| {
        m.insert("lastPlayedAt".into(), json!(util::iso_now()));
        if minutes > 0 {
            let total = m.get("playtimeMin").and_then(Value::as_u64).unwrap_or(0) + minutes;
            m.insert("playtimeMin".into(), json!(total));
        }
    });
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct World {
    pub folder: String,
    pub name: String,
    pub last_played: Option<String>,
    pub size_bytes: u64,
    pub icon: Option<String>,
}

pub fn worlds(dir: &Path) -> Vec<World> {
    let Ok(entries) = fs::read_dir(dir.join("saves")) else { return Vec::new() };
    let mut out: Vec<World> = entries
        .filter_map(Result::ok)
        .filter(|e| util::real_dir(&e.path()) && e.path().join("level.dat").is_file())
        .take(500)
        .map(|e| {
            let folder = e.file_name().to_string_lossy().into_owned();
            let (name, played) = level_info(&e.path().join("level.dat")).unwrap_or((None, None));
            let icon = fs::read(e.path().join("icon.png"))
                .ok()
                .filter(|b| b.len() <= 64 * 1024 && b.starts_with(b"\x89PNG"))
                .map(|b| format!("data:image/png;base64,{}", base64(&b)));
            World {
                name: name.unwrap_or_else(|| folder.clone()),
                folder,
                last_played: played.map(util::iso_from_ms),
                size_bytes: util::dir_size(&e.path()),
                icon,
            }
        })
        .collect();
    out.sort_by(|a, b| b.last_played.cmp(&a.last_played));
    out
}

/// Из level.dat (NBT, gzip): Data.LevelName и Data.LastPlayed.
fn level_info(path: &Path) -> Option<(Option<String>, Option<u64>)> {
    use std::io::Read;
    let file = fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(file).take(16 * 1024 * 1024).read_to_end(&mut bytes).ok()?;
    let mut reader = Nbt { data: &bytes, at: 0, name: None, played: None };
    if reader.u8()? != 10 {
        return None;
    }
    reader.string()?;
    reader.compound(0, false)?;
    Some((reader.name, reader.played))
}

struct Nbt<'a> {
    data: &'a [u8],
    at: usize,
    name: Option<String>,
    played: Option<u64>,
}

impl Nbt<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let slice = self.data.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(slice)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    fn i32(&mut self) -> Option<i32> {
        self.take(4).map(|b| i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn string(&mut self) -> Option<String> {
        let len = self.take(2).map(|b| u16::from_be_bytes([b[0], b[1]]) as usize)?;
        self.take(len).map(|b| String::from_utf8_lossy(b).into_owned())
    }
    fn compound(&mut self, depth: usize, in_data: bool) -> Option<()> {
        if depth > 32 {
            return None;
        }
        loop {
            let tag = self.u8()?;
            if tag == 0 {
                return Some(());
            }
            let name = self.string()?;
            if in_data && tag == 8 && name == "LevelName" {
                self.name = Some(util::clean_text(&self.string()?, 80));
                continue;
            }
            if in_data && tag == 4 && name == "LastPlayed" {
                let b = self.take(8)?;
                let v = i64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
                self.played = u64::try_from(v).ok();
                continue;
            }
            if tag == 10 {
                self.compound(depth + 1, depth == 0 && name == "Data")?;
            } else {
                self.skip(tag, depth)?;
            }
        }
    }
    fn skip(&mut self, tag: u8, depth: usize) -> Option<()> {
        // Lists of lists recurse here, not through `compound`: without this limit a crafted level.dat
        // (5 bytes per level) overflowed the stack and took the whole launcher down (security audit 19.11, L-M3).
        if depth > 32 {
            return None;
        }
        match tag {
            1 => self.take(1).map(|_| ()),
            2 => self.take(2).map(|_| ()),
            3 | 5 => self.take(4).map(|_| ()),
            4 | 6 => self.take(8).map(|_| ()),
            7 => {
                let n = usize::try_from(self.i32()?).ok()?;
                self.take(n).map(|_| ())
            }
            8 => self.string().map(|_| ()),
            9 => {
                let inner = self.u8()?;
                let n = usize::try_from(self.i32()?).ok()?;
                for _ in 0..n {
                    if inner == 10 {
                        self.compound(depth + 1, false)?;
                    } else {
                        self.skip(inner, depth + 1)?;
                    }
                }
                Some(())
            }
            10 => self.compound(depth + 1, false),
            11 => {
                let n = usize::try_from(self.i32()?).ok()?;
                self.take(n.checked_mul(4)?).map(|_| ())
            }
            12 => {
                let n = usize::try_from(self.i32()?).ok()?;
                self.take(n.checked_mul(8)?).map(|_| ())
            }
            _ => None,
        }
    }
}

pub fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(ABC[(n >> 18) as usize & 63] as char);
        out.push(ABC[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { ABC[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { ABC[n as usize & 63] as char } else { '=' });
    }
    out
}

/// Какая Java будет у игры: своя (из настроек сборки или общих) — её фактическая версия; иначе — по версии Minecraft.
pub fn effective_java(dir: &Path, prefs: &crate::prefs::Preferences, minecraft: &str) -> (u32, Option<PathBuf>) {
    let settings = read_settings(dir);
    let custom = if !settings.java_path.is_empty() {
        Some(PathBuf::from(&settings.java_path))
    } else if prefs.java_mode == "custom" && !prefs.java_path.is_empty() {
        Some(PathBuf::from(&prefs.java_path))
    } else {
        None
    };
    match custom {
        Some(path) => (crate::runtime::java::major_of(&path).unwrap_or_else(|| crate::compat::java_for(minecraft)), Some(path)),
        None => (crate::compat::java_for(minecraft), None),
    }
}

fn issue_key(issue: &Value) -> String {
    let mut mods: Vec<String> = issue["mods"].as_array().into_iter().flatten().filter_map(|m| m.as_str().map(str::to_owned)).collect();
    mods.sort();
    format!("{}|{}", issue["kind"].as_str().unwrap_or_default(), mods.join(","))
}

/// Сборка с fatal дошла до главного меню: эти проблемы для неё больше не блокируют запуск,
/// а обезличенный отчёт (id и версии модов, MC, загрузчик — без ника и путей) ждёт отправки на сайт.
pub fn learn_false_positive(dir: &Path, issues: &Value, minecraft: &str, loader: Option<&str>) {
    let fatal: Vec<&Value> = issues.as_array().into_iter().flatten().filter(|i| i["severity"] == "fatal").collect();
    if fatal.is_empty() {
        return;
    }
    let path = dir.join(".vorda").join("verify-override.json");
    let mut keys: Vec<String> = util::read_json::<Value>(&path, 256 * 1024).ok().flatten()
        .and_then(|v| v["keys"].as_array().map(|a| a.iter().filter_map(|k| k.as_str().map(str::to_owned)).collect()))
        .unwrap_or_default();
    for issue in &fatal {
        let key = issue_key(issue);
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    let _ = util::write_json(&path, &json!({"keys": keys, "at": util::iso_now()}));
    let index = crate::content::mods_index(dir).unwrap_or_default();
    let mod_of = |name: &str| index.iter().find(|m| m.name == name).map(|m| json!({"id": m.mod_id, "version": m.version}));
    let reports: Vec<Value> = fatal
        .iter()
        .map(|i| json!({
            "kind": i["kind"],
            "mods": i["mods"].as_array().into_iter().flatten().filter_map(|m| m.as_str().and_then(mod_of)).collect::<Vec<_>>(),
            "minecraft": minecraft,
            "loader": loader,
            "at": util::iso_now(),
        }))
        .collect();
    let queue = dir.join(".vorda").join("false-positives.json");
    let mut all: Vec<Value> = util::read_json::<Vec<Value>>(&queue, 1024 * 1024).ok().flatten().unwrap_or_default();
    all.extend(reports);
    all.truncate(200);
    let _ = util::write_json(&queue, &all);
}

/// Проверка совместимости сборки (BRIDGE `content_verify`); итог сохраняется в описание сборки.
pub fn verify_pack(dir: &Path, java_major: u32) -> Res<Value> {
    let manifest = read_manifest(dir)?;
    let minecraft = manifest.get("minecraft").and_then(Value::as_str).unwrap_or_default().to_string();
    let parsed = runtime::parse_loader_spec(manifest.get("loader").and_then(Value::as_str)).ok().flatten();
    let info = crate::content::PackInfo {
        minecraft,
        loader: parsed.as_ref().map(|(k, _)| k.id().to_string()).unwrap_or_default(),
        loader_version: parsed.and_then(|(_, v)| v).unwrap_or_default(),
        java_major,
    };
    let mut issues = crate::content::verify(dir, &info)?;
    // Что уже запускалось у игрока (дошло до меню), блокировать больше не будем.
    let overrides: Vec<String> = util::read_json::<Value>(&dir.join(".vorda").join("verify-override.json"), 256 * 1024)
        .ok()
        .flatten()
        .and_then(|v| v["keys"].as_array().map(|a| a.iter().filter_map(|k| k.as_str().map(str::to_owned)).collect()))
        .unwrap_or_default();
    for issue in &mut issues {
        if issue.severity == "fatal" {
            let key = issue_key(&serde_json::to_value(&*issue).unwrap_or_default());
            if overrides.contains(&key) {
                issue.severity = "warning".into();
                issue.detail.push_str(" У тебя сборка с этим уже запускалась — проверка, похоже, ошиблась.");
            }
        }
    }
    let verdict = crate::content::verdict(&issues);
    let checked_at = util::iso_now();
    let summary = json!({
        "verdict": verdict,
        "fatal": issues.iter().filter(|i| i.severity == "fatal").count(),
        "warnings": issues.iter().filter(|i| i.severity == "warning").count(),
        "checkedAt": checked_at,
    });
    let _ = update_manifest(dir, |m| {
        m.insert("verify".into(), summary);
    });
    Ok(json!({"issues": issues, "verdict": verdict, "checkedAt": checked_at}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn layout() -> (tempfile::TempDir, Layout) {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        fs::create_dir_all(layout.instances()).unwrap();
        (dir, layout)
    }

    #[test]
    fn studio_icon_shows_on_card_when_manifest_has_no_logo() {
        let (_tmp, layout) = layout();
        let dir = layout.instances().join("melnitsa");
        let menu = dir.join(".vorda").join("studio").join("publish").join("menu");
        fs::create_dir_all(&menu).unwrap();
        fs::write(dir.join(MANIFEST), br#"{"name":"Melnitsa","minecraft":"1.20.1"}"#).unwrap();
        fs::write(menu.join("icon.png"), b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR").unwrap();
        let snapshot = scan(&layout, &|_| None).unwrap();
        assert!(snapshot.instances[0].logo.as_deref().unwrap().starts_with("data:image/png;base64,iVBORw0KGgo"));
        fs::write(menu.join("icon.png"), b"<svg onload=alert(1)>").unwrap();
        assert!(scan(&layout, &|_| None).unwrap().instances[0].logo.is_none());
    }

    #[test]
    fn reads_legacy_manifests_and_keeps_unknown_fields() {
        let (_tmp, layout) = layout();
        let dir = layout.instances().join("epoch");
        fs::create_dir_all(dir.join("mods")).unwrap();
        fs::write(dir.join("mods").join("a.jar"), b"x").unwrap();
        fs::write(dir.join("mods").join("b.jar.disabled"), b"x").unwrap();
        fs::write(dir.join(MANIFEST), br#"{"name":"Epoch","minecraft":"1.20.1","loader":"forge-47.2.0","source":"vorda-pack","catalogId":"epoch","custom":42,"logo":"javascript:alert(1)"}"#).unwrap();
        let snapshot = scan(&layout, &|id| (id == "epoch").then_some("sparks")).unwrap();
        let card = &snapshot.instances[0];
        assert_eq!(card.loader.as_deref(), Some("forge"));
        assert_eq!(card.loader_version.as_deref(), Some("47.2.0"));
        assert_eq!(card.mod_count, 1);
        assert_eq!(card.effect, "sparks");
        assert!(card.logo.is_none());
        mark_played(&dir, 5);
        let manifest = read_manifest(&dir).unwrap();
        assert_eq!(manifest["custom"], 42);
        assert_eq!(manifest["playtimeMin"], 5);
        assert_eq!(installed_catalog(&snapshot)["epoch"], "epoch");
    }

    #[test]
    fn create_rename_settings() {
        let (_tmp, layout) = layout();
        let (slug, dir) = create(&layout, "Мой мир", "1.21.1", Some((runtime::LoaderKind::Fabric, "0.16.10".into()))).unwrap();
        assert_eq!(slug, "moy-mir");
        let (slug2, _) = create(&layout, "Мой мир", "1.21.1", None).unwrap();
        assert_eq!(slug2, "moy-mir-2");
        rename(&dir, "Новое имя").unwrap();
        assert_eq!(read_manifest(&dir).unwrap()["name"], "Новое имя");
        let s = save_settings(&dir, &json!({"memoryMode": "manual", "memoryMb": 5000, "effect": "snow"})).unwrap();
        assert_eq!(s.memory_mb, 4864);
        assert!(save_settings(&dir, &json!({"server": "bad host!"})).is_err());
        assert!(save_settings(&dir, &json!({"jvmArgs": "-javaagent:x.jar"})).is_err());
        assert_eq!(read_settings(&dir).effect, "snow");
        assert!(instance_dir(&layout, "../x").is_err());
        assert!(instance_dir(&layout, &slug).is_ok());
    }

    #[test]
    fn false_positive_learning_demotes_the_issue() {
        let tmp = tempfile::tempdir().unwrap();
        let layout = Layout::new(tmp.path());
        let (_, dir) = create(&layout, "P", "1.20.1", Some((runtime::LoaderKind::Fabric, "0.16.10".into()))).unwrap();
        let json = r#"{"schemaVersion":1,"id":"needy","version":"1.0","name":"Needy","depends":{"absent":"*"}}"#;
        let mut zip = zip::ZipWriter::new(fs::File::create(dir.join("mods").join("needy.jar")).unwrap());
        zip.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut zip, json.as_bytes()).unwrap();
        zip.finish().unwrap();
        let first = verify_pack(&dir, 17).unwrap();
        assert_eq!(first["verdict"], "fatal");
        learn_false_positive(&dir, &first["issues"], "1.20.1", Some("fabric-0.16.10"));
        let second = verify_pack(&dir, 17).unwrap();
        assert_eq!(second["verdict"], "warning", "{second}");
        let queue: Vec<Value> = util::read_json(&dir.join(".vorda").join("false-positives.json"), 65536).unwrap().unwrap();
        assert_eq!(queue[0]["mods"][0]["id"], "needy");
        assert!(!queue[0].to_string().contains(&*tmp.path().to_string_lossy()));
    }

    #[test]
    fn servers_parse() {
        assert_eq!(parse_server("mc.playvorda.ru"), Some(("mc.playvorda.ru".into(), 25565)));
        assert_eq!(parse_server("Play.Example.com:25601"), Some(("play.example.com".into(), 25601)));
        for bad in ["", "a b", "x:0", "x:99999", "-x.ru", "x.ru:"] {
            assert!(parse_server(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn world_names_from_level_dat() {
        let dir = tempfile::tempdir().unwrap();
        let world = dir.path().join("saves").join("w1");
        fs::create_dir_all(&world).unwrap();
        let mut nbt = vec![10u8, 0, 0];
        nbt.extend([10u8, 0, 4]);
        nbt.extend(b"Data");
        nbt.extend([3u8, 0, 7]);
        nbt.extend(b"version");
        nbt.extend(19133i32.to_be_bytes());
        nbt.extend([8u8, 0, 9]);
        nbt.extend(b"LevelName");
        nbt.extend((6u16).to_be_bytes());
        nbt.extend("Мир".as_bytes());
        nbt.extend([4u8, 0, 10]);
        nbt.extend(b"LastPlayed");
        nbt.extend(1_794_736_800_000i64.to_be_bytes());
        nbt.extend([0u8, 0]);
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&nbt).unwrap();
        fs::write(world.join("level.dat"), gz.finish().unwrap()).unwrap();
        let list = worlds(dir.path());
        assert_eq!(list[0].name, "Мир");
        assert_eq!(list[0].last_played.as_deref(), Some("2026-11-15T10:00:00.000Z"));
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
    }

    /// Security audit 19.11 (L-M3): a level.dat with 200 000 nested lists overflowed the stack and killed the
    /// launcher while it only listed worlds. Run in a thread with a 1 MiB stack, like a worker thread.
    #[test]
    fn nested_nbt_lists_do_not_overflow_the_stack() {
        let mut nbt = vec![10u8, 0, 0, 9, 0, 1, b'x'];
        for _ in 0..200_000 {
            nbt.extend([9u8, 0, 0, 0, 1]); // list of lists, one element
        }
        let result = std::thread::Builder::new()
            .stack_size(1 << 20)
            .spawn(move || {
                let mut reader = Nbt { data: &nbt, at: 0, name: None, played: None };
                reader.u8();
                reader.string();
                reader.compound(0, false)
            })
            .unwrap()
            .join()
            .expect("parser must not overflow the stack");
        assert!(result.is_none());
    }

    #[test]
    fn delete_waits_for_a_busy_file() {
        // pack-test 07.12: «Удалить» сразу после установки — jar ещё открыт фоновым разбором модов (os error 32).
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("pack");
        fs::create_dir_all(dir.join("mods")).unwrap();
        let jar = dir.join("mods").join("a.jar");
        fs::write(&jar, b"x").unwrap();
        // Как обычный читатель на Windows: без FILE_SHARE_DELETE (Rust по умолчанию его даёт).
        #[cfg(windows)]
        let held = {
            use std::os::windows::fs::OpenOptionsExt;
            fs::OpenOptions::new().read(true).share_mode(1).open(&jar).unwrap()
        };
        #[cfg(not(windows))]
        let held = fs::File::open(&jar).unwrap();
        let release = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            drop(held);
        });
        delete_with_retry(&dir, 10, std::time::Duration::from_millis(100)).unwrap();
        release.join().unwrap();
        assert!(!dir.exists());
        // Нет папки с первого раза — ошибка, как раньше (удалять нечего).
        assert!(delete_with_retry(&dir, 2, std::time::Duration::from_millis(1)).is_err());
    }
}
