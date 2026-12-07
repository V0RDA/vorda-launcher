//! Студия сборки, модуль «Проверка и выпуск» (docs/handoff/studio-publish.md, концепт docs/concepts-07-12/studio-publish.html).
//!
//! Всё хранится в папке сборки, в служебном `.vorda/studio/publish*` — файлы автора не трогаем:
//!   - `.vorda/studio/publish.json` — черновик (описание, версия, «первое впечатление»), выпуски, пробные запуски;
//!   - `.vorda/studio/publish/releases/<версия>.json` — опись выпуска (моды с хэшами, файлы) для «что поменялось»;
//!   - `.vorda/studio/publish/menu/` — картинки и музыка меню, которые выбрал автор;
//!   - `.vorda/studio/verified.json` — запись стенда команды («Проверено VORDA»);
//!   - `.vorda/studio/out/` — готовые архивы и заявка в каталог.
//! Меняет файлы сборки только откат версии — через Машину времени, со снимком «до отката».
pub mod check;
pub mod commands;
pub mod export;
pub mod first_run;
pub mod inventory;
pub mod license;
pub mod names;

use crate::content::{self, ContentKind, Issue};
use crate::library;
use crate::maintenance;
use crate::util::{self, Cancel, Res};
use check::{Finding, Trial, Verified};
use export::{Decision, Target};
use first_run::FirstRun;
use inventory::{Changes, Inventory, VersionHint};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const STATE_LIMIT: u64 = 4 * 1024 * 1024;
const MENU_FILE_LIMIT: u64 = 16 * 1024 * 1024;
const TRIALS_KEEP: usize = 20;
pub const LAUNCHER: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Release {
    pub version: String,
    pub at: String,
    pub changelog: String,
    pub fingerprint: String,
    pub mods: usize,
    /// Снимок Машины времени этой версии (для отката). None — снимок не сделан или удалён.
    pub snapshot_id: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct State {
    pub name: String,
    pub summary: String,
    pub description: String,
    pub author: String,
    pub version_draft: String,
    pub changelog_draft: String,
    pub first_run: FirstRun,
    /// Свои моды автора (имена файлов): их можно класть внутрь архива без лицензии.
    pub own_mods: Vec<String>,
    pub releases: Vec<Release>,
    pub trials: Vec<Trial>,
}

/// Что автор может менять из интерфейса (выпуски и пробные запуски пишет только ядро).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Patch {
    pub name: Option<String>,
    pub summary: Option<String>,
    pub description: Option<String>,
    pub author: Option<String>,
    pub version_draft: Option<String>,
    pub changelog_draft: Option<String>,
    pub first_run: Option<FirstRun>,
    pub own_mods: Option<Vec<String>>,
}

fn studio_dir(dir: &Path) -> PathBuf {
    dir.join(".vorda").join("studio")
}

fn state_path(dir: &Path) -> PathBuf {
    studio_dir(dir).join("publish.json")
}

fn releases_dir(dir: &Path) -> PathBuf {
    studio_dir(dir).join("publish").join("releases")
}

fn menu_dir(dir: &Path) -> PathBuf {
    studio_dir(dir).join("publish").join("menu")
}

pub fn out_dir(dir: &Path) -> PathBuf {
    studio_dir(dir).join("out")
}

pub fn load(dir: &Path) -> State {
    util::read_json::<State>(&state_path(dir), STATE_LIMIT).ok().flatten().unwrap_or_default()
}

fn save(dir: &Path, state: &State) -> Res<()> {
    fs::create_dir_all(studio_dir(dir)).map_err(|e| format!("Не удалось сохранить Студию ({e})."))?;
    util::write_json(&state_path(dir), state)
}

fn clip(text: &str, max: usize) -> String {
    text.chars().filter(|c| !c.is_control() || *c == '\n').take(max).collect::<String>().trim().to_string()
}

/// Версия: 1–3 числа и необязательный хвост (1.3.0, 2.0.0-beta1).
pub fn valid_version(v: &str) -> bool {
    let v = v.trim();
    !v.is_empty() && v.len() <= 24 && v.starts_with(|c: char| c.is_ascii_digit()) && v.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
}

pub fn apply_patch(dir: &Path, patch: Patch) -> Res<State> {
    let mut s = load(dir);
    if let Some(v) = patch.name {
        s.name = clip(&v, 80);
    }
    if let Some(v) = patch.summary {
        s.summary = clip(&v, 200);
    }
    if let Some(v) = patch.description {
        s.description = clip(&v, 20_000);
    }
    if let Some(v) = patch.author {
        s.author = clip(&v, 60);
    }
    if let Some(v) = patch.version_draft {
        let v = v.trim().to_string();
        if !v.is_empty() && !valid_version(&v) {
            return Err("Номер версии — цифры через точку, например 1.3.0.".into());
        }
        s.version_draft = v;
    }
    if let Some(v) = patch.changelog_draft {
        s.changelog_draft = clip(&v, 10_000);
    }
    if let Some(mut fr) = patch.first_run {
        fr.servers.truncate(50);
        if let Some(bad) = fr.servers.iter().find(|x| !first_run::valid_address(&x.address)) {
            return Err(format!("Адрес сервера «{}» выглядит неверно.", bad.address));
        }
        fr.overrides.retain(|k, v| first_run::safe_key(k) && !v.contains(['\n', '\r']));
        s.first_run = fr;
    }
    if let Some(v) = patch.own_mods {
        s.own_mods = v.into_iter().filter(|f| util::valid_file_name(f)).take(500).collect();
    }
    save(dir, &s)?;
    Ok(s)
}

/// Minecraft и загрузчик сборки из её описания.
pub fn base(dir: &Path) -> Res<(String, String, String)> {
    let manifest = library::read_manifest(dir)?;
    let minecraft = manifest.get("minecraft").and_then(Value::as_str).unwrap_or_default().to_string();
    let parsed = crate::runtime::parse_loader_spec(manifest.get("loader").and_then(Value::as_str)).ok().flatten();
    let loader = parsed.as_ref().map(|(k, _)| k.id().to_string()).unwrap_or_default();
    let loader_version = parsed.and_then(|(_, v)| v).unwrap_or_default();
    Ok((minecraft, loader, loader_version))
}

pub fn take_inventory(dir: &Path) -> Res<Inventory> {
    let (mc, loader, _) = base(dir)?;
    inventory::take(dir, &mc, &loader)
}

fn release_file(dir: &Path, version: &str) -> PathBuf {
    releases_dir(dir).join(format!("{}.json", version.replace(['/', '\\'], "_")))
}

fn read_release_inventory(dir: &Path, version: &str) -> Option<Inventory> {
    util::read_json::<Inventory>(&release_file(dir, version), 64 * 1024 * 1024).ok().flatten()
}

fn verified(dir: &Path) -> Option<Verified> {
    util::read_json::<Verified>(&studio_dir(dir).join("verified.json"), 64 * 1024).ok().flatten()
}

// ---------------------------------------------------------------------------------------------
// Обзор
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FirstRunStatus {
    pub kubejs: bool,
    /// FancyMenu / Custom Main Menu — если стоит.
    pub menu_mod: Option<String>,
    pub panorama_faces: usize,
    pub music: bool,
    pub logo: bool,
    /// Своя иконка сборки и иконка стартовой книги (PNG автора, проверены по размеру).
    pub icon: bool,
    pub book_icon: bool,
    /// Настройки автора (без клавиш и личного) — для списка «Отдельные настройки» с поиском.
    pub author_options: Vec<(String, String)>,
    /// Клавиши автора (ключ → значение) и конфликты.
    pub author_keys: Vec<(String, String)>,
    pub key_conflicts: Vec<(String, Vec<String>)>,
    /// Клавиши, которые стоит назначить новичку: (ключ, значение, зачем) — например, книга FTB Quests.
    pub suggest_keys: Vec<(String, String, String)>,
    /// Что попадёт в выпуск от «первого впечатления».
    pub ships: Vec<String>,
    pub notes: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub state: State,
    pub minecraft: String,
    pub loader: String,
    pub loader_version: String,
    pub fingerprint: String,
    pub mods: usize,
    pub mods_bytes: u64,
    pub files: usize,
    pub files_bytes: u64,
    /// verified | stale | none
    pub badge: String,
    pub verified: Option<Verified>,
    pub last_release: Option<Release>,
    pub changes: Changes,
    pub hint: VersionHint,
    pub changelog_suggestion: String,
    pub first_run: FirstRunStatus,
    pub launcher: String,
    /// Русские названия настроек и клавиш из ru_ru игры и модов (английские, если русских нет). Заполняет команда:
    /// ей известна папка Minecraft (ассеты версии).
    pub names: std::collections::BTreeMap<String, String>,
    /// Клавиша мода → название мода (из какого jar пришла строка).
    pub key_mods: std::collections::BTreeMap<String, String>,
}

fn mod_ids(inv: &Inventory) -> Vec<String> {
    inv.mods.iter().filter_map(|m| m.mod_id.clone()).collect()
}

fn menu_files_present(dir: &Path) -> (usize, bool, bool) {
    let m = menu_dir(dir);
    let faces = (0..6).filter(|i| m.join(format!("panorama_{i}.png")).is_file()).count();
    (faces, m.join("music.ogg").is_file(), m.join("logo.png").is_file())
}

/// Ключи options.txt, которые показываем в «Отдельных настройках»: безопасные, без клавиш и служебного.
fn listed_option(key: &str) -> bool {
    first_run::safe_key(key) && !key.starts_with("key_") && !matches!(key, "resourcePacks" | "incompatibleResourcePacks" | "tutorialStep" | "onboardAccessibility" | "skipMultiplayerWarning")
}

pub fn first_run_status(dir: &Path, state: &State, inv: &Inventory) -> FirstRunStatus {
    let ids = mod_ids(inv);
    let kubejs = ids.iter().any(|i| i == "kubejs");
    let (faces, music, logo) = menu_files_present(dir);
    let icon = menu_dir(dir).join("icon.png").is_file();
    let book_icon = menu_dir(dir).join("book_icon.png").is_file();
    let author = crate::packtools::read_options(dir);
    let author_options: Vec<(String, String)> = author.iter().filter(|(k, _)| listed_option(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
    let keys = first_run::author_keys(&author);
    let conflicts = first_run::key_conflicts(&keys);
    let fr = &state.first_run;
    let suggest_keys = first_run::suggest_keys(&ids, &author, fr);
    let mut ships = Vec::new();
    let mut notes = Vec::new();
    if !fr.preset.is_empty() || fr.author_keys || !fr.overrides.is_empty() {
        ships.push("options.txt".to_string());
    }
    if !fr.servers.is_empty() {
        ships.push("servers.dat".to_string());
    }
    if fr.book.as_ref().is_some_and(|b| !b.pages.is_empty()) {
        if kubejs {
            ships.push(first_run::BOOK_SCRIPT.to_string());
        } else {
            notes.push("Стартовая книга выдаётся скриптом KubeJS — поставь мод KubeJS в сборку, иначе книги не будет.".into());
        }
    }
    let book_ships = kubejs && fr.book.as_ref().is_some_and(|b| !b.pages.is_empty());
    let menu_on = fr.menu.panorama && faces == 6 || fr.menu.music && music || fr.menu.logo && logo || book_ships && book_icon;
    if menu_on {
        ships.push(format!("resourcepacks/{}", first_run::MENU_PACK));
    }
    if fr.menu.panorama && faces < 6 {
        notes.push(format!("Для панорамы нужно 6 картинок, выбрано {faces}."));
    }
    let menu_mod = first_run::menu_mod(&ids).map(str::to_string);
    if menu_mod.is_none() {
        notes.push("Кнопки меню, картинка вместо панорамы и видео — только с модом FancyMenu: его нет в сборке. Панорама, музыка и логотип работают без модов.".into());
    }
    FirstRunStatus { kubejs, menu_mod, panorama_faces: faces, music, logo, icon, book_icon, author_options, author_keys: keys, key_conflicts: conflicts, suggest_keys, ships, notes }
}

pub fn overview(dir: &Path) -> Res<Overview> {
    let (minecraft, loader, loader_version) = base(dir)?;
    let inv = inventory::take(dir, &minecraft, &loader)?;
    let state = load(dir);
    let fingerprint = inv.fingerprint();
    let last = state.releases.last().cloned();
    let before = last.as_ref().and_then(|r| read_release_inventory(dir, &r.version));
    let changes = before.as_ref().map(|b| inventory::diff(b, &inv)).unwrap_or_default();
    let hint = inventory::version_hint(last.as_ref().map(|r| r.version.as_str()), &changes);
    let next = match hint.suggest.as_str() {
        "patch" => hint.patch.clone(),
        "minor" => hint.minor.clone(),
        _ => hint.major.clone(),
    };
    let version = if state.version_draft.is_empty() { next } else { state.version_draft.clone() };
    let changelog_suggestion = if before.is_some() { inventory::changelog(&version, &changes) } else { format!("Первая версия {version}.") };
    let v = verified(dir);
    let first_run = first_run_status(dir, &state, &inv);
    Ok(Overview {
        badge: check::badge(v.as_ref(), &fingerprint).into(),
        verified: v,
        mods: inv.mods.len(),
        mods_bytes: inv.mods_bytes(),
        files: inv.files.len(),
        files_bytes: inv.files_bytes(),
        fingerprint,
        last_release: last,
        changes,
        hint,
        changelog_suggestion,
        first_run,
        state,
        minecraft,
        loader,
        loader_version,
        launcher: LAUNCHER.into(),
        names: Default::default(),
        key_mods: Default::default(),
    })
}

/// Обзор с русскими названиями настроек и клавиш (`minecraft_root` — папка Minecraft лаунчера, где ассеты версии).
pub fn overview_named(dir: &Path, minecraft_root: Option<&Path>) -> Res<Overview> {
    let mut o = overview(dir)?;
    let inv = take_inventory(dir)?;
    let n = names::load(minecraft_root, dir, &o.minecraft, &inv);
    o.names = n.names;
    o.key_mods = n.key_mods;
    Ok(o)
}

// ---------------------------------------------------------------------------------------------
// Диагностика
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnosis {
    pub findings: Vec<Finding>,
    pub verdict: String,
    pub checked_at: String,
    pub fingerprint: String,
    pub mods: usize,
    pub elapsed_ms: u64,
}

/// `verify` — результат `library::verify_pack` (тот же, что у кнопки «Проверить» на вкладке модов).
pub fn diagnose(dir: &Path, verify: &Value, started_ms: u64) -> Res<Diagnosis> {
    let issues: Vec<Issue> = serde_json::from_value(verify["issues"].clone()).unwrap_or_default();
    let inv = take_inventory(dir)?;
    let disabled = content::list(dir, ContentKind::Mods)?.iter().filter(|m| !m.enabled).count();
    let mut findings = check::from_issues(&issues);
    findings.extend(check::release_findings(dir, &inv, disabled));
    // fatal → warning → info
    let rank = |s: &str| match s {
        "fatal" => 0,
        "warning" => 1,
        _ => 2,
    };
    findings.sort_by_key(|f| rank(&f.severity));
    Ok(Diagnosis {
        verdict: check::verdict(&findings).into(),
        findings,
        checked_at: util::iso_now(),
        fingerprint: inv.fingerprint(),
        mods: inv.mods.len(),
        elapsed_ms: util::time_ms().saturating_sub(started_ms),
    })
}

// ---------------------------------------------------------------------------------------------
// Пробный запуск
// ---------------------------------------------------------------------------------------------

pub fn trial_finish(dir: &Path, since_ms: u64) -> Res<Trial> {
    let inv = take_inventory(dir)?;
    let trial = check::trial_from_files(dir, since_ms, &inv, LAUNCHER)?;
    let mut s = load(dir);
    s.trials.push(trial.clone());
    let extra = s.trials.len().saturating_sub(TRIALS_KEEP);
    s.trials.drain(..extra);
    save(dir, &s)?;
    Ok(trial)
}

// ---------------------------------------------------------------------------------------------
// Меню: файлы автора
// ---------------------------------------------------------------------------------------------

/// Base64 для превью картинок в интерфейсе (data: URL).
pub fn base64_encode(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (chunk[0] as u32) << 16 | (*chunk.get(1).unwrap_or(&0) as u32) << 8 | *chunk.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

/// Превью «Глазами игрока»: стороны панорамы 0–3 (кольцо вокруг игрока) и логотип как data: URL.
/// Картинки больше 3 МБ не шлём — интерфейс покажет заглушку.
pub fn menu_preview(dir: &Path) -> Value {
    const LIMIT: u64 = 3 * 1024 * 1024;
    let m = menu_dir(dir);
    let url = |n: &str| util::read_limited(&m.join(n), LIMIT).ok().flatten().filter(|b| first_run::is_png(b)).map(|b| format!("data:image/png;base64,{}", base64_encode(&b)));
    let ring: Vec<Option<String>> = (0..4).map(|i| url(&format!("panorama_{i}.png"))).collect();
    json!({ "panorama": ring, "logo": url("logo.png"), "icon": url("icon.png"), "bookIcon": url("book_icon.png") })
}

/// Стандартный base64 (интерфейс читает файл в браузере и присылает байты: путь к файлу WebView не отдаёт).
pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let clean: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let body = clean.strip_suffix(b"==").or_else(|| clean.strip_suffix(b"=")).unwrap_or(&clean);
    if clean.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(body.len() * 3 / 4);
    for chunk in body.chunks(4) {
        let mut acc = 0u32;
        for (i, &c) in chunk.iter().enumerate() {
            acc |= val(c)? << (18 - 6 * i);
        }
        out.push((acc >> 16) as u8);
        if chunk.len() > 2 {
            out.push((acc >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(acc as u8);
        }
    }
    Some(out)
}

/// Кладёт выбранный автором файл в папку меню Студии.
/// `kind`: panorama_0..panorama_5 | music | logo | icon (иконка сборки) | book_icon (иконка стартовой книги).
pub fn set_menu_file(dir: &Path, kind: &str, bytes: &[u8]) -> Res<()> {
    let target = match kind {
        "music" => "music.ogg".to_string(),
        "logo" => "logo.png".to_string(),
        "icon" => "icon.png".to_string(),
        "book_icon" => "book_icon.png".to_string(),
        k if k.len() == 10 && k.starts_with("panorama_") && k.as_bytes()[9].is_ascii_digit() && k.as_bytes()[9] <= b'5' => format!("{k}.png"),
        _ => return Err("Неизвестный файл меню.".into()),
    };
    if bytes.len() as u64 > MENU_FILE_LIMIT {
        return Err("Файл больше 16 МБ.".into());
    }
    if kind == "music" {
        if !first_run::is_ogg(bytes) {
            return Err("Музыка меню — файл .ogg (Minecraft понимает только Ogg Vorbis).".into());
        }
    } else {
        first_run::check_image(kind, bytes)?;
    }
    fs::create_dir_all(menu_dir(dir)).map_err(|e| e.to_string())?;
    util::atomic_write(&menu_dir(dir).join(target), &bytes)
}

pub fn clear_menu_file(dir: &Path, kind: &str) -> Res<()> {
    let name = match kind {
        "music" => "music.ogg".to_string(),
        "logo" => "logo.png".to_string(),
        "icon" => "icon.png".to_string(),
        "book_icon" => "book_icon.png".to_string(),
        k if k.starts_with("panorama_") && k.len() == 10 => format!("{k}.png"),
        _ => return Err("Неизвестный файл меню.".into()),
    };
    let _ = fs::remove_file(menu_dir(dir).join(name));
    Ok(())
}

/// Файлы «первого впечатления» для архива: путь в сборке → байты.
pub fn studio_extra(dir: &Path, state: &State, inv: &Inventory, minecraft: &str, name: &str) -> Res<export::Extra> {
    let status = first_run_status(dir, state, inv);
    let fr = &state.first_run;
    let mut extra: export::Extra = Vec::new();
    let menu_pack_on = status.ships.iter().any(|p| p.ends_with(first_run::MENU_PACK));
    if menu_pack_on {
        let m = menu_dir(dir);
        let read = |n: &str| util::read_limited(&m.join(n), MENU_FILE_LIMIT).ok().flatten();
        let panorama = if fr.menu.panorama {
            let faces: Vec<Vec<u8>> = (0..6).filter_map(|i| read(&format!("panorama_{i}.png"))).collect();
            faces.try_into().ok()
        } else {
            None
        };
        let book_ships = status.kubejs && fr.book.as_ref().is_some_and(|b| !b.pages.is_empty());
        let files = first_run::MenuFiles {
            panorama,
            music: fr.menu.music.then(|| read("music.ogg")).flatten(),
            logo: fr.menu.logo.then(|| read("logo.png")).flatten(),
            book_icon: if book_ships { read("book_icon.png") } else { None },
            icon: read("icon.png"),
        };
        extra.push((format!("resourcepacks/{}", first_run::MENU_PACK), first_run::menu_pack(&files, minecraft, name)?));
    }
    if status.ships.iter().any(|p| p == "options.txt") {
        let mut author = crate::packtools::read_options(dir);
        // Ресурспаки автора, которых нет в выпуске (личный пак перевода и т. п.), игроку не прописываем
        first_run::keep_shipped_packs(&mut author, |name| {
            let p = format!("resourcepacks/{name}");
            inv.files.iter().any(|f| f.path == p || f.path.starts_with(&format!("{p}/")))
        });
        extra.push(("options.txt".into(), first_run::options_txt(fr, &author, minecraft, menu_pack_on).into_bytes()));
    }
    if !fr.servers.is_empty() {
        extra.push(("servers.dat".into(), first_run::servers_dat(&fr.servers)?));
    }
    if let (Some(book), true) = (&fr.book, status.kubejs) {
        if !book.pages.is_empty() {
            extra.push((first_run::BOOK_SCRIPT.into(), first_run::book_script_with(book, minecraft, status.book_icon)?.into_bytes()));
        }
    }
    Ok(extra)
}

// ---------------------------------------------------------------------------------------------
// Версии
// ---------------------------------------------------------------------------------------------

/// Фиксирует версию: опись + снимок Машины времени (для отката). Сборку не меняет.
pub fn release(dir: &Path, version: &str, changelog: &str, cancel: &Cancel) -> Res<Release> {
    let version = version.trim();
    if !valid_version(version) {
        return Err("Номер версии — цифры через точку, например 1.3.0.".into());
    }
    let mut s = load(dir);
    if s.releases.iter().any(|r| r.version == version) {
        return Err(format!("Версия {version} уже есть. Возьми следующий номер."));
    }
    let inv = take_inventory(dir)?;
    let snapshot = maintenance::create(dir, "pack", None, Some(&format!("Студия: версия {version}")), false, cancel).map(|snap| snap.id).ok();
    fs::create_dir_all(releases_dir(dir)).map_err(|e| e.to_string())?;
    util::write_json(&release_file(dir, version), &inv)?;
    let r = Release { version: version.into(), at: util::iso_now(), changelog: clip(changelog, 10_000), fingerprint: inv.fingerprint(), mods: inv.mods.len(), snapshot_id: snapshot };
    s.releases.push(r.clone());
    s.version_draft.clear();
    s.changelog_draft.clear();
    save(dir, &s)?;
    Ok(r)
}

/// Откат к версии: восстановление снимка версии. Машина времени сама делает снимок «Перед восстановлением» —
/// откат тоже отменяется.
pub fn rollback(dir: &Path, version: &str, cancel: &Cancel) -> Res<String> {
    let s = load(dir);
    let r = s.releases.iter().find(|r| r.version == version).ok_or("Такой версии нет.")?;
    let id = r.snapshot_id.clone().ok_or("Для этой версии нет снимка — откатить нельзя.")?;
    if !maintenance::list(dir).iter().any(|x| x.id == id) {
        return Err("Снимок этой версии удалён в Машине времени — откатить нельзя.".into());
    }
    maintenance::restore(dir, &id, cancel)?;
    Ok(id)
}

/// Разница между двумя выпусками (или выпуском и «сейчас», если `to` = None).
pub fn compare(dir: &Path, from: &str, to: Option<&str>) -> Res<(Changes, String)> {
    let a = read_release_inventory(dir, from).ok_or("Опись этой версии не найдена.")?;
    let b = match to {
        Some(v) => read_release_inventory(dir, v).ok_or("Опись этой версии не найдена.")?,
        None => take_inventory(dir)?,
    };
    let changes = inventory::diff(&a, &b);
    let text = inventory::changelog(to.unwrap_or("черновике"), &changes);
    Ok((changes, text))
}

// ---------------------------------------------------------------------------------------------
// Экспорт и заявка
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub path: String,
    pub bytes: u64,
    pub plan: export::Plan,
    /// Своя иконка сборки рядом с архивом — для страницы на площадке (в .mrpack/.zip иконки не бывает).
    pub icon: Option<String>,
}

pub async fn export_plan(dir: &Path, target: Target) -> Res<export::Plan> {
    let d = dir.to_path_buf();
    let inv = tokio::task::spawn_blocking(move || take_inventory(&d)).await.map_err(|e| e.to_string())??;
    let (located, online) = export::locate(dir, &inv.mods, target).await;
    let state = load(dir);
    let d = dir.to_path_buf();
    tokio::task::spawn_blocking(move || Ok::<_, String>(export::plan(&d, &inv, &located, target, &state.own_mods, online))).await.map_err(|e| e.to_string())?
}

fn pack_name(dir: &Path, state: &State) -> String {
    if !state.name.is_empty() {
        return state.name.clone();
    }
    library::read_manifest(dir).ok().and_then(|m| m.get("name").and_then(Value::as_str).map(str::to_string)).unwrap_or_else(|| "Сборка".into())
}

fn current_version(state: &State) -> String {
    if !state.version_draft.is_empty() {
        state.version_draft.clone()
    } else {
        state.releases.last().map(|r| r.version.clone()).unwrap_or_else(|| "1.0.0".into())
    }
}

pub async fn export(dir: &Path, target: Target, personal: bool) -> Res<ExportResult> {
    let d = dir.to_path_buf();
    let inv = tokio::task::spawn_blocking(move || take_inventory(&d)).await.map_err(|e| e.to_string())??;
    let (located, online) = export::locate(dir, &inv.mods, target).await;
    let d = dir.to_path_buf();
    tokio::task::spawn_blocking(move || -> Res<ExportResult> {
        let state = load(&d);
        let (minecraft, loader, loader_version) = base(&d)?;
        let plan = export::plan(&d, &inv, &located, target, &state.own_mods, online);
        let name = pack_name(&d, &state);
        let version = current_version(&state);
        let extra = studio_extra(&d, &state, &inv, &minecraft, &name)?;
        let meta = export::Meta { name: &name, version: &version, summary: &state.summary, author: &state.author, minecraft: &minecraft, loader: &loader, loader_version: &loader_version };
        fs::create_dir_all(out_dir(&d)).map_err(|e| e.to_string())?;
        let out = out_dir(&d).join(export::file_name(&name, &version, target, personal));
        let bytes = export::write_archive(&out, &d, target, &meta, &inv, &located, &plan, &extra, personal)?;
        let icon = menu_dir(&d).join("icon.png");
        let icon = if icon.is_file() {
            let stem = out.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let to = out_dir(&d).join(format!("{stem} — иконка.png"));
            fs::copy(&icon, &to).ok().map(|_| to.to_string_lossy().into_owned())
        } else {
            None
        };
        Ok(ExportResult { path: out.to_string_lossy().into_owned(), bytes, plan, icon })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageDraft {
    pub markdown: String,
    /// Последние скриншоты сборки (имена файлов в `screenshots/`).
    pub screenshots: Vec<String>,
}

/// Последние `n` скриншотов (png/jpg) по времени.
fn recent_screenshots(dir: &Path, n: usize) -> Vec<String> {
    let mut shots: Vec<(std::time::SystemTime, String)> = fs::read_dir(dir.join("screenshots"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let l = name.to_ascii_lowercase();
            (l.ends_with(".png") || l.ends_with(".jpg")).then_some(())?;
            Some((e.metadata().ok()?.modified().ok()?, name))
        })
        .collect();
    shots.sort_by(|a, b| b.0.cmp(&a.0));
    shots.into_iter().take(n).map(|(_, n)| n).collect()
}

pub fn page_draft(dir: &Path) -> Res<PageDraft> {
    let state = load(dir);
    let (minecraft, loader, loader_version) = base(dir)?;
    let inv = inventory::take(dir, &minecraft, &loader)?;
    let name = pack_name(dir, &state);
    let version = current_version(&state);
    let loader_title = match loader.as_str() {
        "forge" => "Forge",
        "neoforge" => "NeoForge",
        "fabric" => "Fabric",
        "quilt" => "Quilt",
        _ => "без загрузчика",
    };
    let mb = library::read_settings(dir).memory_mb;
    let mem_text = if mb > 0 { format!("\n- Память: от {} ГБ", (mb + 1023) / 1024) } else { String::new() };
    let mut md = format!("# {name}\n\n{}\n\n", if state.summary.is_empty() { "Коротко: о чём сборка — одной фразой." } else { state.summary.as_str() });
    md.push_str(if state.description.is_empty() { "_Опиши, во что тут играть: цель, атмосфера, чем отличается от других сборок._\n\n" } else { state.description.as_str() });
    md.push_str(&format!("\n\n## Что нужно\n\n- Minecraft {minecraft}, {loader_title} {loader_version}\n- Модов: {}{mem_text}\n", inv.mods.len()));
    if let Some(r) = state.releases.last() {
        md.push_str(&format!("\n## Что нового в {}\n\n{}\n", r.version, r.changelog));
    }
    md.push_str("\n## Моды\n\n");
    for m in &inv.mods {
        md.push_str(&format!("- {}{}\n", m.name, m.version.as_deref().map(|v| format!(" {v}")).unwrap_or_default()));
    }
    md.push_str(&format!("\n_Версия {version}. Подготовлено в Студии VORDA._\n"));
    Ok(PageDraft { markdown: md, screenshots: recent_screenshots(dir, 6) })
}

/// Заявка в каталог VORDA: папка в `.vorda/studio/out/` с .mrpack (ссылки на Modrinth + оверрайды), описанием,
/// черновиком страницы, скриншотами и итогами проверок. Отправки на сайт пока нет (приёма заявок на сайте нет,
/// каталог подписывает владелец) — команда получает папку; см. записку, «Выпуск в каталог».
pub async fn submission(dir: &Path) -> Res<String> {
    let exported = export(dir, Target::Modrinth, false).await?;
    let d = dir.to_path_buf();
    tokio::task::spawn_blocking(move || -> Res<String> {
        let state = load(&d);
        let (minecraft, loader, loader_version) = base(&d)?;
        let name = pack_name(&d, &state);
        let version = current_version(&state);
        let inv = take_inventory(&d)?;
        let folder = out_dir(&d).join(format!("Заявка VORDA — {}", export::file_name(&name, &version, Target::Modrinth, false).trim_end_matches(".mrpack")));
        fs::create_dir_all(folder.join("screenshots")).map_err(|e| e.to_string())?;
        let archive = PathBuf::from(&exported.path);
        let archive_name = archive.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        fs::copy(&archive, folder.join(&archive_name)).map_err(|e| e.to_string())?;
        let page = page_draft(&d)?;
        util::atomic_write(&folder.join("страница.md"), page.markdown.as_bytes())?;
        for shot in &page.screenshots {
            let _ = fs::copy(d.join("screenshots").join(shot), folder.join("screenshots").join(shot));
        }
        let _ = fs::copy(menu_dir(&d).join("icon.png"), folder.join("иконка.png"));
        let v = verified(&d);
        let fingerprint = inv.fingerprint();
        let info = json!({
            "schema": 1,
            "name": name, "version": version, "summary": state.summary, "author": state.author,
            "minecraft": minecraft, "loader": loader, "loaderVersion": loader_version,
            "mods": inv.mods.len(), "fingerprint": fingerprint,
            "archive": {"file": archive_name, "bytes": exported.bytes, "links": exported.plan.links, "embedded": exported.plan.embedded},
            "changelog": state.releases.last().map(|r| r.changelog.clone()).unwrap_or_default(),
            "trials": state.trials.iter().filter(|t| t.fingerprint == fingerprint).collect::<Vec<_>>(),
            "verified": v.filter(|x| x.fingerprint == fingerprint),
            "launcher": LAUNCHER, "createdAt": util::iso_now(),
        });
        util::write_json(&folder.join("заявка.json"), &info)?;
        Ok(folder.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Кабинет автора. Сейчас данных нет: анонимная статистика лаунчера намеренно не отправляет id сборки
/// (usage.rs, тест «в отчёте нет slug»). Как включить — записка, «Кабинет автора».
pub fn stats(dir: &Path) -> Value {
    let catalog_id = library::read_manifest(dir).ok().and_then(|m| m.get("catalogId").and_then(Value::as_str).map(str::to_string));
    json!({
        "available": false,
        "catalogId": catalog_id,
        "reason": "Цифры появятся, когда сборка будет в каталоге VORDA и сайт начнёт считать установки и запуски по сборкам каталога — только суммы, без игроков.",
    })
}

/// Сводка для экрана экспорта: решения по файлам одной строкой (для журнала и тестов).
pub fn plan_summary(plan: &export::Plan) -> String {
    let blocked: Vec<&str> = plan.files.iter().filter(|f| f.decision == Decision::Blocked).map(|f| f.name.as_str()).collect();
    format!("ссылкой {}, внутри {}, нельзя {}{}", plan.links, plan.embedded, plan.blocked, if blocked.is_empty() { String::new() } else { format!(": {}", blocked.join(", ")) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(library::MANIFEST), r#"{"name":"Заря","minecraft":"1.20.1","loader":"forge-47.2.0","source":"custom"}"#).unwrap();
        fs::create_dir_all(dir.path().join("mods")).unwrap();
        fs::create_dir_all(dir.path().join("config")).unwrap();
        fs::write(dir.path().join("config/a.toml"), "x=1").unwrap();
        dir
    }

    #[test]
    fn patch_validates_and_keeps_releases() {
        let dir = pack();
        assert!(apply_patch(dir.path(), Patch { version_draft: Some("один".into()), ..Default::default() }).is_err());
        let s = apply_patch(dir.path(), Patch { name: Some("Заря пустошей".into()), version_draft: Some("1.3.0".into()), ..Default::default() }).unwrap();
        assert_eq!((s.name.as_str(), s.version_draft.as_str()), ("Заря пустошей", "1.3.0"));
        let bad = FirstRun { servers: vec![first_run::Server { name: "x".into(), address: "a b".into() }], ..Default::default() };
        assert!(apply_patch(dir.path(), Patch { first_run: Some(bad), ..Default::default() }).is_err());
    }

    #[test]
    fn overview_and_release_diff() {
        let dir = pack();
        let o = overview(dir.path()).unwrap();
        assert_eq!((o.minecraft.as_str(), o.loader.as_str(), o.loader_version.as_str()), ("1.20.1", "forge", "47.2.0"));
        assert_eq!(o.hint.suggest, "major");
        assert_eq!(o.badge, "none");
        // Снимок Машины времени во временной папке тоже делается — откат проверяем целиком.
        let r = release(dir.path(), "1.0.0", "Первая", &Cancel::new()).unwrap();
        assert!(release(dir.path(), "1.0.0", "", &Cancel::new()).is_err(), "та же версия второй раз");
        fs::write(dir.path().join("config/a.toml"), "x=2").unwrap();
        let o = overview(dir.path()).unwrap();
        assert_eq!(o.changes.files_changed, vec!["config/a.toml"]);
        assert_eq!(o.hint.suggest, "patch");
        assert!(o.changelog_suggestion.contains("Настройки модов: изменено 1"), "{}", o.changelog_suggestion);
        if r.snapshot_id.is_some() {
            rollback(dir.path(), "1.0.0", &Cancel::new()).unwrap();
            assert_eq!(fs::read_to_string(dir.path().join("config/a.toml")).unwrap(), "x=1");
        }
    }

    #[test]
    fn verified_badge_from_bench_file() {
        let dir = pack();
        let fp = take_inventory(dir.path()).unwrap().fingerprint();
        fs::create_dir_all(studio_dir(dir.path())).unwrap();
        util::write_json(&studio_dir(dir.path()).join("verified.json"), &json!({"at": "2026-12-07T10:00:00Z", "launcher": "2.0.24", "fingerprint": fp, "version": "1.0.0", "bench": "mesa"})).unwrap();
        assert_eq!(overview(dir.path()).unwrap().badge, "verified");
        fs::write(dir.path().join("config/a.toml"), "x=3").unwrap();
        assert_eq!(overview(dir.path()).unwrap().badge, "stale");
    }

    #[test]
    fn extra_files_from_first_run() {
        let dir = pack();
        let state = State {
            first_run: FirstRun { preset: "weak".into(), servers: vec![first_run::Server { name: "Hub".into(), address: "hub.playvorda.ru".into() }], ..Default::default() },
            ..Default::default()
        };
        let inv = take_inventory(dir.path()).unwrap();
        let extra = studio_extra(dir.path(), &state, &inv, "1.20.1", "Заря").unwrap();
        let paths: Vec<&str> = extra.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(paths, vec!["options.txt", "servers.dat"]);
        let status = first_run_status(dir.path(), &state, &inv);
        assert!(status.notes.iter().any(|n| n.contains("FancyMenu")));
    }

    #[test]
    fn page_draft_lists_basics() {
        let dir = pack();
        let p = page_draft(dir.path()).unwrap();
        assert!(p.markdown.starts_with("# Заря"), "{}", p.markdown);
        assert!(p.markdown.contains("Minecraft 1.20.1, Forge 47.2.0"));
    }

    #[test]
    fn base64_and_menu_files() {
        assert_eq!(base64_decode("T2dnUw==").as_deref(), Some(&b"OggS"[..]));
        assert_eq!(base64_decode("TWFu").as_deref(), Some(&b"Man"[..]));
        assert_eq!(base64_decode("TWE=").as_deref(), Some(&b"Ma"[..]));
        assert!(base64_decode("T!==").is_none());
        assert_eq!(base64_encode(b"Man"), "TWFu");
        assert_eq!(base64_encode(b"Ma"), "TWE=");
        assert_eq!(base64_encode(b"OggS"), "T2dnUw==");
        let bytes: Vec<u8> = (0..=255).collect();
        assert_eq!(base64_decode(&base64_encode(&bytes)), Some(bytes));
        let dir = pack();
        assert!(set_menu_file(dir.path(), "music", b"OggS....").is_ok());
        assert!(set_menu_file(dir.path(), "music", b"ID3....").is_err(), "mp3 — нет");
        let png = |w: u32, h: u32| {
            let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
            b.extend_from_slice(&w.to_be_bytes());
            b.extend_from_slice(&h.to_be_bytes());
            b
        };
        assert!(set_menu_file(dir.path(), "panorama_6", &png(1024, 1024)).is_err());
        assert!(set_menu_file(dir.path(), "panorama_5", b"\x89PNG\r\n\x1a\n").is_err(), "без заголовка — не картинка");
        assert!(set_menu_file(dir.path(), "panorama_5", &png(1024, 1024)).is_ok());
        assert_eq!(menu_files_present(dir.path()), (1, true, false));
        assert!(set_menu_file(dir.path(), "icon", &png(300, 200)).unwrap_err().contains("квадратной"));
        assert!(set_menu_file(dir.path(), "icon", &png(256, 256)).is_ok());
        assert!(set_menu_file(dir.path(), "book_icon", &png(16, 16)).is_ok());
        // Книга с иконкой: скрипт ставит CustomModelData, ресурспак сборки рисует свою книгу
        let state = State { first_run: FirstRun { book: Some(first_run::Book { title: "Привет".into(), author: "Я".into(), pages: vec!["Стр".into()] }), ..Default::default() }, ..Default::default() };
        let mut inv = take_inventory(dir.path()).unwrap();
        inv.mods.push(inventory::ModEntry { file: "kubejs.jar".into(), name: "KubeJS".into(), mod_id: Some("kubejs".into()), ..Default::default() });
        let st = first_run_status(dir.path(), &state, &inv);
        assert!(st.icon && st.book_icon);
        let extra = studio_extra(dir.path(), &state, &inv, "1.20.1", "Заря").unwrap();
        let script = extra.iter().find(|(p, _)| p == first_run::BOOK_SCRIPT).map(|(_, b)| String::from_utf8_lossy(b).into_owned()).unwrap();
        assert!(script.contains("CustomModelData: 7301"), "{script}");
        assert!(extra.iter().any(|(p, _)| p.ends_with(first_run::MENU_PACK)), "иконка книги едет ресурспаком сборки");
    }

    #[test]
    fn versions_are_checked() {
        assert!(valid_version("1.3.0") && valid_version("2.0.0-beta1"));
        assert!(!valid_version("v1") && !valid_version("") && !valid_version("1.0/../x"));
    }
}
