//! FPS-бустер (волна 4, docs/ROADMAP.md §1): моды производительности отдельным слоем `.vorda/boost/mods`.
//! Файлы сборки не меняются, слой подключается при запуске, только если он не добавляет сборке ни одной
//! проблемы совместимости (`content` — те же правила, что у «Проверить моды»).
//! - Fabric/Quilt: `-Dfabric.addMods` / `-Dloader.addMods`, файлы остаются в слое.
//! - Forge/NeoForge: на время игры копии кладутся в `mods/` с префиксом `vorda-boost-` и убираются после выхода
//!   (и перед каждым запуском — если игру убили).
//!
//! Рецепт — `packs/optimization-recipes.json` (уровень balanced), только моды с пином Modrinth и SHA-512;
//! Distant Horizons — никогда (только по выбору игрока в «Оптимизировать»).
//!
//! Замер: Nexus пишет `.vorda/perf.json` (средний FPS и 1 % low за первые 2 минуты в мире). Лаунчер сравнивает
//! «было / стало» и сам выключает бустер для сборки, если стало медленнее или игра упала с ним.
use crate::content;
use crate::packtools;
use crate::util::{self, Cancel, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha512};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const PLACED_PREFIX: &str = "vorda-boost-";
const RUNS_KEPT: usize = 20;
/// «Стало хуже» — средний FPS с бустером ниже 95 % от замера без него.
const SLOWER: f64 = 0.95;
const NEVER: &[&str] = &["distanthorizons", "distant-horizons"];
/// Sinytra Connector и его Forgified Fabric API: моды Fabric внутри Forge/NeoForge (см. prepare).
const CONNECTOR_IDS: &[&str] = &["connectormod", "connector", "connectorextras", "fabric_api"];
/// Игра шла дольше этого, но так и не дошла до меню — зависла на загрузке (для after_exit).
pub const STUCK_AFTER_MS: u64 = 120_000;

/// Forge/NeoForge со Sinytra Connector или Forgified Fabric API.
fn connector_pack(loader: &str, present: &[String]) -> bool {
    is_forge_family(loader) && present.iter().any(|id| CONNECTOR_IDS.contains(&id.to_ascii_lowercase().as_str()))
}

fn is_forge_family(loader: &str) -> bool {
    matches!(loader.split('-').next().unwrap_or("").to_ascii_lowercase().as_str(), "forge" | "neoforge")
}

fn root(dir: &Path) -> PathBuf {
    dir.join(".vorda").join("boost")
}

fn layer(dir: &Path) -> PathBuf {
    root(dir).join("mods")
}

/// Один замер FPS от Nexus.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Run {
    pub at: String,
    pub boost: bool,
    pub avg_fps: f64,
    pub low1: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Disabled {
    /// "crash" — игра упала с бустером; "slower" — с ним FPS ниже.
    pub reason: String,
    pub at: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct State {
    /// Файлы слоя, прошедшие проверку совместимости при последнем запуске.
    active: Vec<String>,
    /// Моды рецепта, которые не подошли сборке (имя — почему).
    skipped: Vec<String>,
    /// Файлы слоя, отклонённые проверкой, и состав модов сборки на тот момент: пока сборка та же — не качаем снова.
    rejected: Vec<String>,
    rejected_for: Vec<String>,
    /// Копии, положенные в mods/ на время игры (Forge/NeoForge).
    placed: Vec<String>,
    disabled: Option<Disabled>,
    runs: Vec<Run>,
    /// Был ли бустер в последнем запуске (чтобы отнести замер и краш к нему).
    last_launch: bool,
    /// Запуск без бустера ради замера «было» уже был. Если Nexus замер не прислал (старая версия мода) — больше не ждём.
    baseline_tried: bool,
    /// Настройки игры, которые бустер понизил: ключ → (было, поставили).
    options: BTreeMap<String, (Option<String>, String)>,
    /// Настройки, которые игрок поменял сам после бустера (в игре, в Nexus): бустер их больше не трогает.
    player_options: Vec<String>,
}

fn load(dir: &Path) -> State {
    util::read_json(&root(dir).join("state.json"), 256 * 1024).ok().flatten().unwrap_or_default()
}

fn save(dir: &Path, state: &State) {
    if std::fs::create_dir_all(root(dir)).is_ok() {
        let _ = util::write_json(&root(dir).join("state.json"), state);
    }
}

/// Включён ли бустер для сборки: переопределение сборки ("on"/"off") важнее общего переключателя.
pub fn wanted(global: bool, pack: &str) -> bool {
    match pack {
        "on" => true,
        "off" => false,
        _ => global,
    }
}

/// Убрать копии, положенные в `mods/` для Forge/NeoForge (после игры и перед каждым запуском). Только те, что
/// ядро само записало в состояние, — чужой файл с похожим именем не трогаем (аудит R2-C12).
pub fn cleanup_placed(dir: &Path) {
    let mut state = load(dir);
    if state.placed.is_empty() {
        return;
    }
    for name in std::mem::take(&mut state.placed) {
        if name.starts_with(PLACED_PREFIX) && util::valid_file_name(&name) {
            let _ = std::fs::remove_file(dir.join("mods").join(name));
        }
    }
    save(dir, &state);
}

/// Что подключить к запуску.
#[derive(Debug, Default)]
pub struct Prepared {
    pub jvm: Vec<String>,
    pub mods: Vec<String>,
    pub notice: Option<String>,
}

/// SHA-512 файла потоком (не читая целиком в память); файлы больше 64 МБ мод бустера быть не может.
fn sha512_file(path: &Path) -> Option<String> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > 64 * 1024 * 1024 {
        return None;
    }
    let mut reader = std::io::BufReader::new(file);
    let mut hasher = Sha512::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buffer).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Some(format!("{:x}", hasher.finalize()))
}

/// Мод бустера к скачиванию: файл, ссылка (только cdn.modrinth.com), хэши; `dependency_only` — ставится, только если
/// он нужен другому моду бустера, а в сборке его нет (Fabric API, Indium, Cloth Config…).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Pick {
    pub slug: String,
    pub file: String,
    pub url: String,
    pub sha512: String,
    pub sha1: String,
    /// Размер из рецепта (0 — неизвестен): потолок скачивания.
    pub size: u64,
    pub dependency_only: bool,
    pub mod_ids: Vec<String>,
}

fn pick_ok(p: &Pick) -> bool {
    p.url.starts_with("https://cdn.modrinth.com/")
        && util::is_hex(&p.sha512, 128)
        && (p.sha1.is_empty() || util::is_hex(&p.sha1, 40))
        && util::valid_file_name(&p.file)
        && p.file.to_ascii_lowercase().ends_with(".jar")
}

fn norm(id: &str) -> String {
    id.to_ascii_lowercase().replace('-', "_")
}

/// Семейства модов, из которых в сборке должен быть ровно один (OWNER 23.11): правило ядра поверх `skipIfPresent`
/// рецепта — если в JSON забудут аналог, бустер всё равно не поставит второй рендер-движок или дубль оптимизатора.
/// Первое семейство — движки отрисовки: OptiFine, Sodium и его порты не уживаются друг с другом.
pub(crate) const FAMILIES: &[&[&str]] = &[
    &["sodium", "embeddium", "rubidium", "magnesium", "xenon", "celeritas", "optifine", "optifabric", "vulkanmod", "acedium"],
    &["lithium", "canary", "radium", "roadrunner", "moonrise"],
    &["ferritecore", "ferrite_core"],
    &["modernfix"],
    &["entityculling"],
    &["moreculling"],
    &["immediatelyfast", "exordium"],
    &["dynamic_fps", "dynamicfps", "fpsreducer"],
];

/// Есть ли в сборке мод из того же семейства (возвращает его id) — тогда второй не ставим.
pub(crate) fn same_family(ids: &[String], present: &BTreeSet<String>) -> Option<String> {
    FAMILIES.iter().find(|fam| ids.iter().any(|i| fam.contains(&i.as_str()))).and_then(|fam| fam.iter().map(|f| norm(f)).find(|f| present.contains(f)))
}

/// OptiFine в `mods/` часто без описания мода (jar без mods.toml / fabric.mod.json): узнаём его по имени файла,
/// иначе бустер положил бы рядом Sodium или Embeddium. Выключенный игроком файл (.disabled) не считается.
pub(crate) fn file_name_ids(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir.join("mods")).into_iter().flatten().filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if !name.ends_with(".jar") || name.starts_with(PLACED_PREFIX) {
            continue;
        }
        if name.contains("optifabric") {
            out.push("optifabric".to_string());
        }
        if name.contains("optifine") {
            out.push("optifine".to_string());
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Набор бустера «Сборок» для `loader@mc` (блок `boost.combos` в optimization-recipes.json, schemaVersion 2).
pub(crate) fn boost_combo(file: &Value, loader: &str, minecraft: &str) -> Option<Vec<Value>> {
    file["boost"]["combos"][format!("{loader}@{minecraft}")]["mods"].as_array().cloned()
}

/// Выбор модов бустера по правилам «Сборок»: optional — только по выбору игрока; neverAuto (DH, C2ME, OptiFine,
/// шейдеры) — никогда; своё уже есть (skipIfPresent) — не дублируем; запрещённые пары (с диапазоном версии) — мимо.
pub(crate) fn select_boost(mods: &[Value], file: &Value, present: &[String], versions: &BTreeMap<String, String>) -> (Vec<Pick>, Vec<String>) {
    let present: BTreeSet<String> = present.iter().map(|p| norm(p)).collect();
    let versions: BTreeMap<String, String> = versions.iter().map(|(k, v)| (norm(k), v.clone())).collect();
    let never: BTreeSet<String> = file["boost"]["neverAuto"].as_array().into_iter().flatten().filter_map(Value::as_str).map(norm).collect();
    // Запрещено ставить: всё из b, если в сборке есть a (и его версия в aVersion, если указан).
    let mut forbidden: BTreeMap<String, String> = BTreeMap::new();
    for pair in file["boost"]["forbiddenPairs"].as_array().into_iter().flatten() {
        let Some(a) = pair["a"].as_str().map(norm) else { continue };
        if !present.contains(&a) {
            continue;
        }
        if let Some(range) = pair["aVersion"].as_str() {
            let version = versions.get(&a).cloned().unwrap_or_default();
            if crate::compat::maven_ok(range, &version) == Some(false) {
                continue;
            }
        }
        for b in pair["b"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            forbidden.insert(norm(b), pair["why"].as_str().unwrap_or("конфликтует с модом сборки").to_string());
        }
    }
    let mut out = Vec::new();
    let mut skipped = Vec::new();
    for m in mods {
        let slug = m["slug"].as_str().unwrap_or_default().to_string();
        let mod_ids: Vec<String> = m["modIds"].as_array().into_iter().flatten().filter_map(Value::as_str).map(norm).collect();
        if m["optional"] == true || never.contains(&norm(&slug)) || mod_ids.iter().any(|i| never.contains(i)) {
            continue;
        }
        let analogs = m["skipIfPresent"].as_array().into_iter().flatten().filter_map(Value::as_str).map(norm);
        if analogs.chain(mod_ids.iter().cloned()).any(|id| present.contains(&id)) {
            continue; // своё уже есть
        }
        let ids: Vec<String> = mod_ids.iter().cloned().chain([norm(&slug)]).collect();
        if same_family(&ids, &present).is_some() {
            continue; // аналог из того же семейства уже есть (правило ядра)
        }
        if let Some(why) = forbidden.get(&norm(&slug)).or_else(|| mod_ids.iter().find_map(|i| forbidden.get(i))) {
            skipped.push(format!("{slug} — {why}"));
            continue;
        }
        let pick = Pick {
            slug: slug.clone(),
            file: m["file"].as_str().unwrap_or_default().to_string(),
            url: m["url"].as_str().or(m["modrinth"]["url"].as_str()).unwrap_or_default().to_string(),
            sha512: m["sha512"].as_str().unwrap_or_default().to_ascii_lowercase(),
            sha1: m["sha1"].as_str().unwrap_or_default().to_ascii_lowercase(),
            size: m["size"].as_u64().unwrap_or(0),
            dependency_only: m["dependencyOnly"] == true || m["role"] == "dependency",
            mod_ids,
        };
        if pick_ok(&pick) {
            out.push(pick);
        } else {
            skipped.push(format!("{slug} — нет проверенного файла"));
        }
    }
    (out, skipped)
}

/// Зависимости бустера оставить, только если их требует выбранный мод бустера и их нет в сборке.
/// `requires` — какие modId нужны моду (по файлу).
pub(crate) fn drop_unneeded(picks: Vec<Pick>, requires: &dyn Fn(&Pick) -> Vec<String>) -> Vec<Pick> {
    let needed: BTreeSet<String> = picks.iter().filter(|p| !p.dependency_only).flat_map(|p| requires(p).into_iter().map(|r| norm(&r))).collect();
    // Зависимость зависимости (Indium → Fabric API) тоже нужна.
    let mut needed = needed;
    let deeper: Vec<String> = picks
        .iter()
        .filter(|p| p.dependency_only && p.mod_ids.iter().any(|i| needed.contains(i)))
        .flat_map(|p| requires(p).into_iter().map(|r| norm(&r)))
        .collect();
    needed.extend(deeper);
    picks.into_iter().filter(|p| !p.dependency_only || p.mod_ids.iter().any(|i| needed.contains(i))).collect()
}

/// Моды рецепта, подходящие этой сборке: с проверенным пином, без того, что уже есть, без конфликтов.
fn candidates(dir: &Path, recipe: &packtools::Recipe) -> (Vec<Pick>, Vec<String>) {
    let mut present = packtools::mods_present(dir);
    present.extend(file_name_ids(dir));
    let versions = packtools::mods_versions(dir);
    let blocked: Vec<String> = recipe.conflicts.iter().filter(|c| packtools::conflict_applies(c, &present, &versions)).flat_map(|c| c.skip.iter().cloned()).collect();
    let mut out = Vec::new();
    let mut skipped = Vec::new();
    for add in &recipe.add {
        if NEVER.contains(&add.modrinth.as_str()) {
            continue;
        }
        let already = add.skip_if_present.iter().chain(recipe.skip_if_present.iter()).any(|id| present.contains(id));
        let set: BTreeSet<String> = present.iter().map(|p| norm(p)).collect();
        if already || same_family(&[norm(&add.modrinth)], &set).is_some() {
            continue; // своё уже есть — не дублируем
        }
        if blocked.contains(&add.modrinth) {
            skipped.push(format!("{} — конфликтует с модом сборки", add.modrinth));
            continue;
        }
        let pick = add.pin.as_ref().map(|p| Pick {
            slug: add.modrinth.clone(),
            file: p.file.clone(),
            url: p.url.clone(),
            sha512: p.sha512.to_ascii_lowercase(),
            ..Pick::default()
        });
        match pick.filter(pick_ok) {
            Some(pick) => out.push(pick),
            None => skipped.push(format!("{} — нет проверенной версии", add.modrinth)),
        }
    }
    (out, skipped)
}

/// Скачать недостающие файлы слоя (только cdn.modrinth.com, сверка SHA-512) и убрать лишние.
fn sha1_ok(path: &Path, sha1: &str) -> bool {
    sha1.is_empty() || util::sha1_file(path).is_some_and(|h| h.eq_ignore_ascii_case(sha1))
}

async fn ensure_files(dir: &Path, pins: &[Pick], cancel: &Cancel) -> Vec<String> {
    let layer = layer(dir);
    let _ = std::fs::create_dir_all(&layer);
    let wanted: BTreeSet<&str> = pins.iter().map(|p| p.file.as_str()).collect();
    if let Ok(entries) = std::fs::read_dir(&layer) {
        for entry in entries.filter_map(Result::ok) {
            if !wanted.contains(entry.file_name().to_string_lossy().as_ref()) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    let mut ready = Vec::new();
    // Скачивание — во временную папку рядом со слоем; в слой файл попадает только после сверки хэшей (аудит R2-C11).
    let incoming = root(dir).join("incoming");
    let _ = std::fs::create_dir_all(&incoming);
    for pin in pins {
        let path = layer.join(&pin.file);
        if sha512_file(&path).as_deref() == Some(pin.sha512.as_str()) && sha1_ok(&path, &pin.sha1) {
            ready.push(pin.file.clone());
            continue;
        }
        let _ = std::fs::remove_file(&path);
        let temp = incoming.join(&pin.file);
        let expect = crate::net::Expect {
            sha1: (!pin.sha1.is_empty()).then(|| pin.sha1.clone()),
            sha256: None,
            size: (pin.size > 0).then_some(pin.size),
        };
        let fetched = crate::net::download(&pin.url, &temp, &expect, cancel, &|_| {}).await;
        if fetched.is_ok() && sha512_file(&temp).as_deref() == Some(pin.sha512.as_str()) && std::fs::rename(&temp, &path).is_ok() {
            ready.push(pin.file.clone());
        } else {
            let _ = std::fs::remove_file(&temp);
        }
    }
    let _ = std::fs::remove_dir_all(&incoming);
    ready
}

fn issue_key(i: &content::Issue) -> (String, String, String) {
    (i.severity.clone(), i.kind.clone(), i.detail.clone())
}

/// Оставить в слое только то, что не добавляет сборке проблем. Возвращает (оставлено, убрано с причиной).
fn prune(dir: &Path, info: &content::PackInfo) -> Res<(Vec<String>, Vec<String>)> {
    let mut removed = Vec::new();
    for _ in 0..6 {
        let (alone, with, items) = content::verify_with_layer(dir, &root(dir), info)?;
        let before: BTreeSet<_> = alone.iter().map(issue_key).collect();
        let fresh: Vec<&content::Issue> = with.iter().filter(|i| i.severity != "info" && !before.contains(&issue_key(i))).collect();
        if fresh.is_empty() {
            return Ok((items.into_iter().filter(|i| i.enabled).map(|i| i.file).collect(), removed));
        }
        // Моды слоя, названные в новых проблемах (по имени или файлу).
        let guilty: Vec<&content::ContentItem> =
            items.iter().filter(|item| fresh.iter().any(|i| i.mods.iter().any(|m| *m == item.name || *m == item.file))).collect();
        if guilty.is_empty() {
            // Проблема появилась, но мод слоя не назван — не рискуем: бустер целиком не подключаем.
            let first = fresh[0].detail.clone();
            for item in &items {
                let _ = std::fs::remove_file(layer(dir).join(&item.file));
            }
            removed.push(format!("весь слой — {first}"));
            return Ok((Vec::new(), removed));
        }
        for item in guilty {
            let why = fresh.iter().find(|i| i.mods.iter().any(|m| *m == item.name || *m == item.file)).map(|i| i.detail.clone()).unwrap_or_default();
            let _ = std::fs::remove_file(layer(dir).join(&item.file));
            removed.push(format!("{} — {why}", item.name));
        }
    }
    Ok((Vec::new(), removed))
}

/// Класс ПК для настроек игры: встройка или мало памяти/ядер — понижаем дальности; мощный ПК — не трогаем.
pub fn weak_pc(info: &crate::system::SystemInfo) -> bool {
    let gpu = info.gpu_name.to_ascii_lowercase();
    let integrated = (gpu.contains("intel") && !gpu.contains("arc"))
        || gpu.contains("radeon(tm) graphics")
        || gpu.contains("radeon graphics")
        || gpu.contains("vega")
        || gpu.is_empty();
    info.weak || integrated
}

/// Первая fatal-проблема сборки без слоя бустера (то, с чем игра не запустится в любом случае).
fn pack_fatal(dir: &Path, info: &content::PackInfo) -> Option<String> {
    let (alone, _, _) = content::verify_with_layer(dir, &root(dir), info).ok()?;
    alone.iter().find(|i| i.severity == "fatal").map(|i| i.detail.clone())
}

/// VORDA Nexus сам меняет графику (`NexusRuntime.performance`: «Лёгкий / Баланс / Детальный») и хранит прежние
/// значения в `config/vorda-nexus.json` → `performanceBackup`. Пока профиль Nexus применён, настройки — его.
pub(crate) fn nexus_preset(dir: &Path) -> bool {
    util::read_json::<Value>(&dir.join("config").join("vorda-nexus.json"), 256 * 1024)
        .ok()
        .flatten()
        .and_then(|v| v["performanceBackup"].as_object().map(|o| !o.is_empty()))
        .unwrap_or(false)
}

/// Какие настройки игры понизить (ключ → значение) и запомнить прежние. Ничего, если игрок выбрал графику сам —
/// профилем Nexus или «Автонастройкой» (`hands_off`). Ключ, который игрок поменял после бустера, — его навсегда:
/// раньше бустер на слабом ПК при каждом запуске снова урезал дальность, выбранную в Nexus.
fn options_to_lower(wanted: &BTreeMap<String, String>, current: &BTreeMap<String, String>, state: &mut State, hands_off: bool) -> Vec<(String, String)> {
    let changed: Vec<String> = state.options.iter().filter(|(k, (_, set))| current.get(*k) != Some(set)).map(|(k, _)| k.clone()).collect();
    for key in changed {
        state.options.remove(&key);
        if !state.player_options.contains(&key) {
            state.player_options.push(key);
        }
    }
    if hands_off {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (key, wanted) in wanted {
        if state.player_options.contains(key) {
            continue;
        }
        let value = packtools::lower_only(key, current.get(key).map(String::as_str), wanted);
        if current.get(key) != Some(&value) {
            state.options.entry(key.clone()).or_insert((current.get(key).cloned(), value.clone()));
            out.push((key.clone(), value));
        }
    }
    out
}

fn restore_options(dir: &Path, state: &mut State) {
    let current = packtools::read_options(dir);
    for (key, (before, set)) in std::mem::take(&mut state.options) {
        // Игрок сам поменял после нас — его значение не трогаем.
        if current.get(&key) == Some(&set) {
            crate::game::set_option(dir, &key, before.as_deref().unwrap_or(&set));
        }
    }
}

/// Подготовка бустера к запуску. Ошибки не мешают игре: бустер просто не подключается, игрок видит почему.
#[allow(clippy::too_many_arguments)]
pub async fn prepare(dir: &Path, enabled: bool, info: &content::PackInfo, user_jvm: &str, nexus: bool, ram_mb: u64, cancel: &Cancel) -> Prepared {
    cleanup_placed(dir);
    let mut state = load(dir);
    let mut out = Prepared::default();
    state.last_launch = false;
    if !enabled || info.loader.is_empty() {
        restore_options(dir, &mut state);
        save(dir, &state);
        return out;
    }
    if let Some(d) = &state.disabled {
        out.notice = Some(match d.reason.as_str() {
            "crash" => "FPS-бустер выключен для этой сборки: игра упала с ним. Включить снова можно в настройках сборки.".into(),
            "stuck" => "FPS-бустер выключен для этой сборки: с ним игра зависла на загрузке. Включить снова можно в настройках сборки.".into(),
            _ => "FPS-бустер выключен для этой сборки: с ним FPS был ниже. Включить снова можно в настройках сборки.".into(),
        });
        restore_options(dir, &mut state);
        save(dir, &state);
        return out;
    }
    // Сборка не запустится и без бустера (Lazyyyyy без Kotlin, нет обязательной зависимости): слой не подключаем —
    // иначе краш припишут бустеру и выключат его, а игрок будет искать причину не там.
    if let Some(why) = pack_fatal(dir, info) {
        out.notice = Some(format!("FPS-бустер не подключён: сборка не запустится и без него — {why}. Почини её в «Обслуживании» сборки."));
        restore_options(dir, &mut state);
        save(dir, &state);
        return out;
    }
    // Чтобы показать честное «было / стало», первый запуск с Nexus — без бустера (замер «было»).
    if nexus && !state.baseline_tried && !state.runs.iter().any(|r| !r.boost) {
        state.baseline_tried = true;
        out.notice = Some("FPS-бустер включится со следующего запуска: сначала замерим FPS без него.".into());
        save(dir, &state);
        return out;
    }
    // Набор бустера «Сборок» (точная связка loader@mc, каждый набор проверен по корпусу); иначе — рецепт balanced.
    let file = packtools::recipes_file().unwrap_or_default();
    let recipe = packtools::pick_recipe(&packtools::recipes(), "balanced", &info.minecraft, &info.loader);
    // Всё, что даёт сборка, включая provides и вложенные jar: Fabric API внутри мода — тоже «уже есть».
    let mut present = content::provided_ids(dir);
    present.extend(file_name_ids(dir));
    // 30.11 (Avaloria: NeoForge + Sinytra Connector + Forgified Fabric API, 265 модов): с ModernFix и ImmediatelyFast
    // поверх Connector игра зависла после загрузки ресурсов и так и не дошла до меню. Сборки с Connector (моды Fabric
    // на Forge/NeoForge) слишком хрупкие для лишних миксинов — бустер в них не добавляет модов.
    if connector_pack(&info.loader, &present) {
        out.notice = Some("FPS-бустер не подключён: в сборке Sinytra Connector (моды Fabric на Forge/NeoForge) — лишние моды оптимизации с ним зависают на загрузке.".into());
        restore_options(dir, &mut state);
        save(dir, &state);
        return out;
    }
    let (mut pins, mut skipped) = match (boost_combo(&file, &info.loader, &info.minecraft), &recipe) {
        (Some(mods), _) => select_boost(&mods, &file, &present, &packtools::mods_versions(dir)),
        (None, Some(recipe)) => candidates(dir, recipe),
        (None, None) => {
            out.notice = Some("Для этой версии Minecraft у FPS-бустера пока нет набора модов.".into());
            save(dir, &state);
            return out;
        }
    };
    if state.rejected_for != present {
        state.rejected.clear();
    }
    pins.retain(|p| !state.rejected.contains(&p.file));
    let mut ready = ensure_files(dir, &pins, cancel).await;
    // Зависимости — только нужные выбранным модам (по описаниям скачанных jar).
    {
        let index = content::mods_index(&root(dir)).unwrap_or_default();
        let requires = |p: &Pick| index.iter().find(|i| i.file == p.file).map(|i| i.depends.clone()).unwrap_or_default();
        let keep: BTreeSet<String> = drop_unneeded(pins.clone(), &requires).into_iter().map(|p| p.file).collect();
        for p in pins.iter().filter(|p| !keep.contains(&p.file)) {
            let _ = std::fs::remove_file(layer(dir).join(&p.file));
        }
        ready.retain(|f| keep.contains(f));
        pins.retain(|p| keep.contains(&p.file));
    }
    if ready.len() < pins.len() {
        skipped.push("часть модов не скачалась — подключим в следующий раз".into());
    }
    let (active, removed) = match prune(dir, info) {
        Ok(r) => r,
        Err(e) => (Vec::new(), vec![e]),
    };
    // Отклонённое запоминаем, чтобы не скачивать каждый запуск, пока моды сборки не поменялись.
    for pin in &pins {
        if !active.contains(&pin.file) && ready.contains(&pin.file) {
            state.rejected.push(pin.file.clone());
        }
    }
    state.rejected_for = present;
    skipped.extend(removed);
    state.skipped = skipped.clone();
    state.active = active.clone();
    if !active.is_empty() {
        let paths: Vec<PathBuf> = active.iter().map(|f| layer(dir).join(f)).collect();
        match info.loader.as_str() {
            "fabric" | "quilt" => {
                let joined = paths.iter().map(|p| p.to_string_lossy().to_string()).collect::<Vec<_>>().join(crate::platform::OS.classpath_separator()); // File.pathSeparator
                let property = if info.loader == "quilt" { "loader.addMods" } else { "fabric.addMods" };
                out.jvm.push(format!("-D{property}={joined}"));
            }
            _ => {
                // Сначала записываем, что кладём (чтобы убрать даже после падения), потом копируем.
                state.placed = active.iter().map(|f| format!("{PLACED_PREFIX}{f}")).collect();
                save(dir, &state);
                for (file, path) in active.iter().zip(&paths) {
                    let _ = std::fs::copy(path, dir.join("mods").join(format!("{PLACED_PREFIX}{file}")));
                }
            }
        }
        state.last_launch = true;
        out.mods = active.clone();
    }
    // Флаги Java и настройки игры — из рецепта balanced (если для версии он есть).
    let recipe = recipe.unwrap_or_default();
    // Флаги Java из рецепта — если игрок не задал свой сборщик мусора.
    let java = info.java_major.to_string();
    let big = ram_mb >= 15 * 1024;
    let flags = big.then(|| recipe.jvm.get(&format!("{java}_ram16gb+"))).flatten().or_else(|| recipe.jvm.get(&java));
    if let Some(flags) = flags.filter(|_| !user_jvm.contains("-XX:+Use")) {
        if crate::runtime::validate_jvm_args(flags).is_ok() {
            out.jvm.extend(flags.split_whitespace().map(str::to_string));
        }
    }
    // Настройки игры: на слабом ПК только понижаем (дальности, частицы), прежние значения запоминаем.
    if weak_pc(&crate::system::info()) {
        let current = packtools::read_options(dir);
        let hands_off = nexus_preset(dir) || crate::tuning::current(dir).is_some();
        for (key, value) in options_to_lower(&recipe.options, &current, &mut state, hands_off) {
            crate::game::set_option(dir, &key, &value);
        }
    }
    if out.mods.is_empty() {
        out.notice = Some(match skipped.first() {
            Some(why) => format!("FPS-бустер не подключён: {why}."),
            None => "FPS-бустер не нужен: всё, что он добавляет, в сборке уже есть.".into(),
        });
    } else if !skipped.is_empty() {
        out.notice = Some(format!("FPS-бустер: {} модов подключено, без: {}.", out.mods.len(), skipped.join("; ")));
    }
    save(dir, &state);
    out
}

fn median(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(|a, b| a.total_cmp(b));
    Some(values[values.len() / 2])
}

/// «Было / стало» по последним замерам.
fn report_of(runs: &[Run]) -> Value {
    let side = |boost: bool| {
        let mut avg: Vec<f64> = runs.iter().filter(|r| r.boost == boost).map(|r| r.avg_fps).collect();
        let mut low: Vec<f64> = runs.iter().filter(|r| r.boost == boost).map(|r| r.low1).collect();
        median(&mut avg).map(|a| json!({"avgFps": a.round(), "low1": median(&mut low).unwrap_or(0.0).round(), "runs": avg.len()}))
    };
    json!({"before": side(false), "after": side(true)})
}

/// После выхода из игры: убрать копии, записать замер Nexus, при краше или падении FPS — выключить бустер.
pub fn after_exit(dir: &Path, since_ms: u64, crashed: bool) {
    after_exit_with(dir, since_ms, crashed, false);
}

/// То же, и `stuck`: игра с бустером шла дольше STUCK_AFTER_MS, но так и не дошла до меню (зависла на загрузке, игрок
/// закрыл окно). 30.11, Avaloria: зависание не было «крашем», и бустер подключался снова при каждом запуске.
pub fn after_exit_with(dir: &Path, since_ms: u64, crashed: bool, stuck: bool) {
    cleanup_placed(dir);
    let mut state = load(dir);
    let perf = dir.join(".vorda").join("perf.json");
    let fresh = std::fs::metadata(&perf).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).is_some_and(|d| d.as_millis() as u64 + 2000 >= since_ms);
    if fresh {
        if let Ok(Some(v)) = util::read_json::<Value>(&perf, 64 * 1024) {
            let (avg, low) = (v["avgFps"].as_f64().unwrap_or(0.0), v["low1"].as_f64().unwrap_or(0.0));
            if avg > 0.0 && avg < 10_000.0 {
                state.runs.push(Run { at: util::iso_now(), boost: state.last_launch, avg_fps: avg, low1: low });
                let extra = state.runs.len().saturating_sub(RUNS_KEPT);
                state.runs.drain(..extra);
            }
        }
    }
    if state.last_launch && state.disabled.is_none() {
        if crashed {
            state.disabled = Some(Disabled { reason: "crash".into(), at: util::iso_now() });
        } else if stuck {
            state.disabled = Some(Disabled { reason: "stuck".into(), at: util::iso_now() });
        } else {
            let r = report_of(&state.runs);
            if let (Some(before), Some(after)) = (r["before"]["avgFps"].as_f64(), r["after"]["avgFps"].as_f64()) {
                if after < before * SLOWER {
                    state.disabled = Some(Disabled { reason: "slower".into(), at: util::iso_now() });
                }
            }
        }
        if state.disabled.is_some() {
            restore_options(dir, &mut state);
        }
    }
    save(dir, &state);
}

/// Для интерфейса: переключатель, состояние и «было / стало».
pub fn status(dir: &Path, global: bool, pack: &str) -> Value {
    let state = load(dir);
    let enabled = wanted(global, pack);
    let phase = if !enabled {
        "off"
    } else if state.disabled.is_some() {
        "disabled"
    } else if state.active.is_empty() && state.runs.is_empty() {
        "ready"
    } else if !state.runs.iter().any(|r| r.boost) && state.active.is_empty() {
        "measuring"
    } else {
        "active"
    };
    json!({
        "global": global,
        "pack": pack,
        "enabled": enabled,
        "state": phase,
        "reason": state.disabled.as_ref().map(|d| d.reason.clone()),
        "mods": state.active,
        "skipped": state.skipped,
        "report": report_of(&state.runs),
    })
}

/// Игрок включил бустер снова — снять автоматическое выключение.
pub fn clear_disabled(dir: &Path) {
    let mut state = load(dir);
    if state.disabled.take().is_some() {
        save(dir, &state);
    }
}

/// Выключили для сборки — вернуть понижённые настройки игры.
pub fn switch_off(dir: &Path) {
    let mut state = load(dir);
    restore_options(dir, &mut state);
    state.active.clear();
    save(dir, &state);
    cleanup_placed(dir);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_mods_that_add_problems_are_dropped_and_the_rest_stay() {
        use crate::content::tests::fabric_jar;
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("mods")).unwrap();
        std::fs::create_dir_all(layer(d)).unwrap();
        std::fs::write(d.join("mods").join("lithium.jar"), fabric_jar("lithium", "Lithium", "0.11.4", &[], "")).unwrap();
        // Дубль modId (на Fabric это fatal) и мод без нужной зависимости — уходят; безобидный остаётся.
        std::fs::write(layer(d).join("lithium-copy.jar"), fabric_jar("lithium", "Lithium copy", "0.11.2", &[], "")).unwrap();
        std::fs::write(layer(d).join("needs-api.jar"), fabric_jar("needy", "Needy", "1.0", &["fabric-api"], "")).unwrap();
        std::fs::write(layer(d).join("ferritecore.jar"), fabric_jar("ferritecore", "FerriteCore", "6.0.1", &[], "")).unwrap();
        let info = content::PackInfo { minecraft: "1.20.1".into(), loader: "fabric".into(), loader_version: "0.16.10".into(), java_major: 17 };
        let (kept, removed) = prune(d, &info).unwrap();
        assert_eq!(kept, vec!["ferritecore.jar".to_string()], "{removed:?}");
        assert_eq!(removed.len(), 2, "{removed:?}");
        assert!(d.join("mods").join("lithium.jar").exists(), "файлы сборки не трогаем");
    }

    #[test]
    fn baseline_run_is_waited_for_only_once() {
        // Nexus без замера FPS (старые версии): один запуск без бустера, дальше бустер включается.
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("mods")).unwrap();
        let info = content::PackInfo { minecraft: "0.0.0-none".into(), loader: "fabric".into(), loader_version: "0.16.10".into(), java_major: 17 };
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let first = rt.block_on(prepare(d, true, &info, "", true, 8192, &Cancel::new()));
        assert!(first.notice.unwrap().contains("со следующего запуска"));
        let second = rt.block_on(prepare(d, true, &info, "", true, 8192, &Cancel::new()));
        // Второй раз замер «было» уже не ждём (для этой версии просто нет набора — значит, дошли до выбора модов).
        assert!(!second.notice.unwrap_or_default().contains("со следующего запуска"));
    }

    #[test]
    fn pack_override_beats_the_global_switch() {
        assert!(wanted(true, "inherit") && !wanted(false, "inherit"));
        assert!(wanted(false, "on") && !wanted(true, "off"));
    }

    #[test]
    fn crash_or_lower_fps_switches_the_booster_off() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join(".vorda")).unwrap();
        let perf = |avg: f64| std::fs::write(d.join(".vorda").join("perf.json"), json!({"avgFps": avg, "low1": avg / 2.0}).to_string()).unwrap();
        // Замер без бустера.
        perf(100.0);
        after_exit(d, 0, false);
        // С бустером быстрее — остаётся включён, «было/стало» видно.
        save(d, &State { last_launch: true, runs: load(d).runs, ..State::default() });
        perf(140.0);
        after_exit(d, 0, false);
        let s = status(d, true, "inherit");
        assert_eq!(s["report"]["before"]["avgFps"], 100.0);
        assert_eq!(s["report"]["after"]["avgFps"], 140.0);
        assert!(s["reason"].is_null());
        // Стало хуже (медиана с бустером ниже 95 %) — выключен.
        let mut st = load(d);
        st.last_launch = true;
        st.runs = vec![Run { boost: false, avg_fps: 100.0, ..Run::default() }];
        save(d, &st);
        perf(80.0);
        after_exit(d, 0, false);
        assert_eq!(status(d, true, "inherit")["reason"], "slower");
        // Включил снова — снято; краш с бустером — снова выключен.
        clear_disabled(d);
        let mut st = load(d);
        st.last_launch = true;
        save(d, &st);
        after_exit(d, u64::MAX / 2, true);
        assert_eq!(status(d, true, "inherit")["state"], "disabled");
        assert_eq!(status(d, true, "inherit")["reason"], "crash");
        // 30.11: зависла на загрузке (до меню не дошла) — тоже выключен, со своей причиной.
        clear_disabled(d);
        let mut st = load(d);
        st.last_launch = true;
        save(d, &st);
        after_exit_with(d, u64::MAX / 2, false, true);
        assert_eq!(status(d, true, "inherit")["reason"], "stuck");
    }

    #[test]
    fn connector_packs_get_no_booster() {
        let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(connector_pack("neoforge-21.1.249", &ids(&["sodium", "connectormod"])));
        assert!(connector_pack("forge", &ids(&["fabric_api"])));
        assert!(!connector_pack("neoforge", &ids(&["sodium", "iris"])));
        assert!(!connector_pack("fabric-0.16.10", &ids(&["fabric_api"])), "на Fabric это обычный Fabric API");
    }

    #[test]
    fn placed_copies_are_always_cleaned_up() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("mods")).unwrap();
        std::fs::write(dir.path().join("mods").join("vorda-boost-sodium.jar"), b"x").unwrap();
        std::fs::write(dir.path().join("mods").join("vorda-boost-players-own.jar"), b"x").unwrap();
        std::fs::write(dir.path().join("mods").join("sodium.jar"), b"x").unwrap();
        save(dir.path(), &State { placed: vec!["vorda-boost-sodium.jar".into()], ..State::default() });
        cleanup_placed(dir.path());
        assert!(!dir.path().join("mods").join("vorda-boost-sodium.jar").exists());
        assert!(dir.path().join("mods").join("vorda-boost-players-own.jar").exists(), "не наше — не трогаем");
        assert!(dir.path().join("mods").join("sodium.jar").exists());
    }

    #[test]
    fn integrated_graphics_or_little_memory_count_as_weak() {
        let pc = |gpu: &str, weak: bool| crate::system::SystemInfo { gpu_name: gpu.into(), weak, ..crate::system::SystemInfo::default() };
        assert!(weak_pc(&pc("Intel(R) UHD Graphics 620", false)));
        assert!(weak_pc(&pc("AMD Radeon(TM) Graphics", false)));
        assert!(!weak_pc(&pc("NVIDIA GeForce RTX 4060", false)));
        assert!(!weak_pc(&pc("Intel(R) Arc(TM) A750 Graphics", false)));
        assert!(weak_pc(&pc("NVIDIA GeForce RTX 4060", true)));
    }

    /// Набор «Сборок» (boost.combos): optional и neverAuto не ставятся, своё уже есть — не дублируем,
    /// запрещённые пары — мимо, только файлы cdn.modrinth.com с SHA-512.
    #[test]
    fn boost_set_follows_the_packs_rules() {
        let file = packtools::recipes_file().unwrap_or_default();
        let Some(mods) = boost_combo(&file, "fabric", "1.20.1") else { return };
        let (picks, _) = select_boost(&mods, &file, &[], &BTreeMap::new());
        assert!(picks.iter().all(pick_ok));
        assert!(picks.iter().any(|p| p.slug == "sodium"));
        assert!(!picks.iter().any(|p| p.slug == "noisium"), "optional — только по выбору");
        let (picks, _) = select_boost(&mods, &file, &["sodium".to_string()], &BTreeMap::new());
        assert!(!picks.iter().any(|p| p.slug == "sodium" || p.slug == "indium"));
        let (picks, skipped) = select_boost(&mods, &file, &["optifine".to_string()], &BTreeMap::new());
        assert!(!picks.iter().any(|p| p.slug == "sodium") && !skipped.is_empty());
        // Зависимость только для своих: без Sodium (свой уже есть) Indium не нужен.
        let needs = |p: &Pick| if p.slug == "sodium" { vec!["indium".to_string()] } else { Vec::new() };
        let all = vec![
            Pick { slug: "sodium".into(), mod_ids: vec!["sodium".into()], ..Pick::default() },
            Pick { slug: "indium".into(), mod_ids: vec!["indium".into()], dependency_only: true, ..Pick::default() },
            Pick { slug: "cloth-config".into(), mod_ids: vec!["cloth_config".into()], dependency_only: true, ..Pick::default() },
        ];
        let kept: Vec<String> = drop_unneeded(all, &needs).into_iter().map(|p| p.slug).collect();
        assert_eq!(kept, vec!["sodium".to_string(), "indium".to_string()]);
    }

    /// Сверка с матрицей «Сборок» (packs/boost-matrix.json): по каждой сборке корпуса ядро выбирает те же моды
    /// бустера и даёт тот же вердикт со слоем (метаданные слоя — packs/boost/boost-mods.json, без скачивания).
    #[test]
    fn boost_matrix_of_the_corpus_matches() {
        let packs = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("packs");
        let (Ok(Some(matrix)), Ok(Some(metas))) = (
            util::read_json::<Value>(&packs.join("boost-matrix.json"), 8 * 1024 * 1024),
            util::read_json::<Value>(&packs.join("boost").join("boost-mods.json"), 8 * 1024 * 1024),
        ) else {
            return;
        };
        let file = packtools::recipes_file().unwrap_or_default();
        let mut wrong = Vec::new();
        for (name, row) in matrix["packs"].as_object().into_iter().flatten() {
            let corpus = packs.join("corpus").join(format!("{name}.json"));
            let corpus = if corpus.exists() { corpus } else { packs.join("corpus").join("pending").join(format!("{name}.json")) };
            let Ok(Some(pack)) = util::read_json::<Value>(&corpus, 64 * 1024 * 1024) else { continue };
            let combo = row["combo"].as_str().unwrap_or_default();
            let Some((loader, mc)) = combo.split_once('@') else { continue };
            let Some(mods) = boost_combo(&file, loader, mc) else { continue };
            let enabled: Vec<&Value> = pack["mods"].as_array().into_iter().flatten().filter(|m| m["enabled"] != false).collect();
            let present: Vec<String> = enabled
                .iter()
                .flat_map(|m| m["meta"]["ids"].as_array().into_iter().flatten().chain(m["meta"]["provides"].as_array().into_iter().flatten()))
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect();
            let mut versions = BTreeMap::new();
            for m in &enabled {
                if let (Some(id), Some(v)) = (m["meta"]["ids"][0].as_str(), m["meta"]["version"].as_str()) {
                    versions.insert(id.to_string(), v.to_string());
                }
            }
            let layer_meta = |file_name: &str| metas["combos"][combo]["mods"].as_array().into_iter().flatten().find(|m| m["file"] == file_name).map(|m| m["meta"].clone());
            let requires = |p: &Pick| {
                layer_meta(&p.file)
                    .map(|meta| meta["deps"].as_array().into_iter().flatten().filter(|d| d["loader"] == loader || (loader == "quilt" && d["loader"] == "fabric")).flat_map(|d| d["ids"].as_array().cloned().unwrap_or_default()).filter_map(|v| v.as_str().map(str::to_string)).collect())
                    .unwrap_or_default()
            };
            let (picks, _) = select_boost(&mods, &file, &present, &versions);
            let picks = drop_unneeded(picks, &requires);
            let mut ours: Vec<String> = picks.iter().map(|p| p.file.clone()).collect();
            // optional-моды (Noisium) в матрице лежат отдельно (optional[]) — в автоматическом наборе их нет.
            let mut theirs: Vec<String> = row["add"].as_array().into_iter().flatten().filter_map(|a| a["file"].as_str().map(str::to_string)).collect();
            ours.sort();
            theirs.sort();
            if ours != theirs {
                wrong.push(format!("{name}: выбор ядра {ours:?}, матрица {theirs:?}"));
                continue;
            }
            // Вердикт со слоем.
            let info = content::PackInfo {
                minecraft: pack["minecraft"].as_str().unwrap_or_default().into(),
                loader: pack["loader"].as_str().unwrap_or_default().into(),
                loader_version: pack["loaderVersion"].as_str().unwrap_or_default().into(),
                java_major: pack["java"].as_u64().unwrap_or(17) as u32,
            };
            let fatal = |issues: &[content::Issue]| issues.iter().filter(|i| i.severity == "fatal").count();
            let before = fatal(&content::verify_corpus(&pack, &info).unwrap());
            let mut with = pack.clone();
            if let Some(list) = with["mods"].as_array_mut() {
                for p in &picks {
                    list.push(json!({"file": format!("vorda-boost-{}", p.file), "meta": layer_meta(&p.file).unwrap_or_default()}));
                }
            }
            let after = fatal(&content::verify_corpus(&with, &info).unwrap());
            if after > before {
                wrong.push(format!("{name}: бустер добавил fatal ({before} → {after})"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// Мод набора бустера с проверенным (по форме) пином и БЕЗ skipIfPresent — чтобы проверить правило ядра.
    fn combo_mod(slug: &str, ids: &[&str]) -> Value {
        json!({"slug": slug, "modIds": ids, "file": format!("{slug}-1.0.jar"), "url": format!("https://cdn.modrinth.com/data/x/{slug}.jar"), "sha512": "a".repeat(128)})
    }
    fn chosen(mods: &[Value], present: &[&str]) -> Vec<String> {
        let present: Vec<String> = present.iter().map(|s| s.to_string()).collect();
        select_boost(mods, &json!({}), &present, &BTreeMap::new()).0.into_iter().map(|p| p.slug).collect()
    }

    /// OWNER 23.11: два движка отрисовки (Sodium + Embeddium/Rubidium, OptiFine + Sodium) и дубли FerriteCore /
    /// ModernFix / Lithium бустер не ставит, даже если в рецепте забыли skipIfPresent.
    #[test]
    fn one_render_engine_and_no_duplicate_optimizers() {
        let fabric = [combo_mod("sodium", &["sodium"]), combo_mod("ferrite-core", &["ferritecore"]), combo_mod("modernfix", &["modernfix"]), combo_mod("lithium", &["lithium"]), combo_mod("entityculling", &["entityculling"])];
        let forge = [combo_mod("embeddium", &["embeddium"]), combo_mod("ferrite-core", &["ferritecore"]), combo_mod("canary", &["canary"])];
        assert_eq!(chosen(&fabric, &[]), vec!["sodium", "ferrite-core", "modernfix", "lithium", "entityculling"]);
        for engine in ["embeddium", "rubidium", "optifine", "magnesium", "sodium"] {
            assert!(!chosen(&fabric, &[engine]).contains(&"sodium".to_string()), "Sodium рядом с {engine}");
            assert!(!chosen(&forge, &[engine]).contains(&"embeddium".to_string()), "Embeddium рядом с {engine}");
        }
        assert_eq!(chosen(&fabric, &["ferritecore", "modernfix"]), vec!["sodium", "lithium", "entityculling"]);
        assert_eq!(chosen(&forge, &["lithium"]), vec!["embeddium", "ferrite-core"], "Lithium через Connector = Canary не нужен");
        // Бустер на настоящем наборе forge@1.20.1 при OptiFine ничего рендерного и ModernFix не ставит (forbiddenPairs).
        let file = packtools::recipes_file().unwrap_or_default();
        if let Some(mods) = boost_combo(&file, "forge", "1.20.1") {
            let (picks, skipped) = select_boost(&mods, &file, &["optifine".to_string()], &BTreeMap::new());
            assert!(!picks.iter().any(|p| ["embeddium", "modernfix", "entityculling", "immediatelyfast"].contains(&p.slug.as_str())), "{picks:?}");
            assert!(!skipped.is_empty());
        }
    }

    /// OptiFine без описания мода узнаётся по имени файла; выключенный игроком и копии бустера — не считаются.
    #[test]
    fn optifine_is_found_by_file_name() {
        let dir = tempfile::tempdir().unwrap();
        let mods = dir.path().join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        assert!(file_name_ids(dir.path()).is_empty());
        std::fs::write(mods.join("OptiFine.jar.disabled"), b"x").unwrap();
        std::fs::write(mods.join("vorda-boost-optifine-test.jar"), b"x").unwrap();
        assert!(file_name_ids(dir.path()).is_empty());
        std::fs::write(mods.join("OptiFine_1.20.1_HD_U_I6.jar"), b"x").unwrap();
        std::fs::write(mods.join("optifabric-1.14.3.jar"), b"x").unwrap();
        assert_eq!(file_name_ids(dir.path()), vec!["optifabric".to_string(), "optifine".to_string()]);
    }

    /// Lazyyyyy без Kotlin (DeceasedCraft, 22.11): сборка не запустится и без бустера — слой не подключаем и краш
    /// бустеру не приписываем. Мод слоя, которому нужен Kotlin, а его нет, — убирается проверкой.
    #[test]
    fn broken_pack_is_not_boosted_and_kotlin_mods_need_kotlin() {
        use crate::content::tests::jar;
        let lazy = jar(&[("META-INF/mods.toml", b"modLoader=\"kotlinforforge\"\nloaderVersion=\"[4,)\"\n[[mods]]\nmodId=\"lazyyyyy\"\nversion=\"0.14.19\"\ndisplayName=\"Lazyyyyy\"\n".as_slice())]);
        let plain = jar(&[("META-INF/mods.toml", b"modLoader=\"javafml\"\nloaderVersion=\"[47,)\"\n[[mods]]\nmodId=\"plainmod\"\nversion=\"1\"\n".as_slice())]);
        let info = content::PackInfo { minecraft: "1.20.1".into(), loader: "forge".into(), loader_version: "47.4.16".into(), java_major: 17 };
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        // Сборка с Lazyyyyy без Kotlin for Forge.
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("mods")).unwrap();
        std::fs::write(d.join("mods").join("lazyyyyy-lexforge-mod-0.14.19.jar"), &lazy).unwrap();
        let out = rt.block_on(prepare(d, true, &info, "", false, 8192, &Cancel::new()));
        assert!(out.mods.is_empty() && out.jvm.is_empty());
        assert!(out.notice.as_deref().unwrap_or_default().contains("не запустится и без него"), "{:?}", out.notice);
        after_exit(d, u64::MAX / 2, true);
        assert!(status(d, true, "inherit")["reason"].is_null(), "краш не из-за бустера");
        // Исправная сборка, а в слое — мод на Kotlin без Kotlin: проверка его убирает.
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("mods")).unwrap();
        std::fs::create_dir_all(layer(d)).unwrap();
        std::fs::write(d.join("mods").join("plain.jar"), &plain).unwrap();
        std::fs::write(layer(d).join("lazyyyyy.jar"), &lazy).unwrap();
        assert!(pack_fatal(d, &info).is_none());
        let (kept, removed) = prune(d, &info).unwrap();
        assert!(kept.is_empty() && removed.iter().any(|r| r.contains("Lazyyyyy")), "{kept:?} {removed:?}");
    }

    /// Профиль графики Nexus и выбор игрока бустер не перебивает (раньше на слабом ПК дальность урезалась каждый запуск).
    #[test]
    fn players_graphics_choice_wins_over_the_booster() {
        let wanted: BTreeMap<String, String> = [("renderDistance".to_string(), "8".to_string())].into();
        let opts = |v: &str| -> BTreeMap<String, String> { [("renderDistance".to_string(), v.to_string())].into() };
        let mut state = State::default();
        assert_eq!(options_to_lower(&wanted, &opts("16"), &mut state, false), vec![("renderDistance".to_string(), "8".to_string())]);
        assert_eq!(state.options["renderDistance"], (Some("16".to_string()), "8".to_string()));
        // Следующий запуск: всё как бустер поставил — ничего не меняем.
        assert!(options_to_lower(&wanted, &opts("8"), &mut state, false).is_empty());
        // Игрок выбрал «Детальный» в Nexus (16) — его значение остаётся и дальше.
        assert!(options_to_lower(&wanted, &opts("16"), &mut state, false).is_empty());
        assert!(options_to_lower(&wanted, &opts("16"), &mut state, false).is_empty());
        assert!(state.player_options.contains(&"renderDistance".to_string()) && state.options.is_empty());
        // Профиль Nexus или «Автонастройка» применены — бустер настройки не трогает вовсе.
        assert!(options_to_lower(&wanted, &opts("16"), &mut State::default(), true).is_empty());
        let dir = tempfile::tempdir().unwrap();
        assert!(!nexus_preset(dir.path()));
        std::fs::create_dir_all(dir.path().join("config")).unwrap();
        std::fs::write(dir.path().join("config").join("vorda-nexus.json"), r#"{"performanceBackup":{}}"#).unwrap();
        assert!(!nexus_preset(dir.path()));
        std::fs::write(dir.path().join("config").join("vorda-nexus.json"), r#"{"performanceBackup":{"distance":"12"}}"#).unwrap();
        assert!(nexus_preset(dir.path()));
    }
}
