//! Оптимизация сборки (`pack_optimize`) и исполнитель плана «Исправить с VORDA AI» (`pack_fix_plan_apply`).
//! Оба работают одинаково: снимок «Машины времени» до изменений → шаги из белого списка → проверка
//! совместимости → отчёт. Откат — восстановлением снимка (`pack_optimize_undo`, `pack_fix_undo`).
use crate::account::Accounts;
use crate::content::{self, ContentKind};
use crate::library;
use crate::maintenance;
use crate::modinstall::{self, ModSource};
use crate::runtime::{self, Layout};
use crate::util::{self, Cancel, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub type Progress = std::sync::Arc<dyn Fn(usize, usize, &str) + Send + Sync>;

// ---------------------------------------------------------------------------------------------
// Правка ключа конфига (общая для оптимизации и плана AI)
// ---------------------------------------------------------------------------------------------

/// Файл конфига внутри сборки: только `config/` и `defaultconfigs/`, только текстовые форматы.
pub fn config_path(dir: &Path, file: &str) -> Res<PathBuf> {
    let rel = util::safe_relative(file).ok_or("Недопустимый путь к конфигу.")?;
    let first = rel.components().next().map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let ext = rel.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if !matches!(first.as_str(), "config" | "defaultconfigs") || !matches!(ext.as_str(), "json" | "json5" | "toml" | "properties" | "cfg" | "txt") {
        return Err("Править можно только конфиги в config/ и defaultconfigs/.".into());
    }
    Ok(dir.join(rel))
}

/// Ставит значение ключа: JSON — по пути через точку; TOML — `key = value` в нужной секции;
/// .properties/.cfg/.txt — строка `key=value` (или `key:value`). Возвращает (было, стало).
pub fn edit_config(dir: &Path, file: &str, key: &str, value: &str) -> Res<(Option<String>, String)> {
    edit_config_if(dir, file, key, value, &|_| true)?.ok_or_else(|| "Правка конфига пропущена.".into())
}

/// Как `edit_config`, но пишет, только если `guard(прежнее значение)` разрешает; `Ok(None)` — пропущено.
pub fn edit_config_if(dir: &Path, file: &str, key: &str, value: &str, guard: &dyn Fn(Option<&str>) -> bool) -> Res<Option<(Option<String>, String)>> {
    let path = config_path(dir, file)?;
    if key.is_empty() || key.len() > 200 || key.contains(['\n', '\r']) || value.contains(['\n', '\r']) || value.len() > 1000 {
        return Err("Недопустимый ключ или значение конфига.".into());
    }
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let (before, next) = match ext.as_str() {
        "json" | "json5" => {
            let mut root: Value = if text.trim().is_empty() { json!({}) } else { serde_json::from_str(&text).map_err(|_| format!("{file}: JSON повреждён, правка отменена."))? };
            // Корень-массив или скаляр: индексация по имени паниковала бы (аудит AI, A7) — отказ.
            if !root.is_object() {
                return Err(format!("{file}: в корне не объект JSON, правка отменена."));
            }
            let parts: Vec<&str> = key.split('.').collect();
            if parts.iter().any(|p| p.is_empty()) {
                return Err("Недопустимый ключ конфига.".into());
            }
            let mut node = &mut root;
            for part in &parts[..parts.len() - 1] {
                if !node.get(*part).is_some_and(Value::is_object) {
                    node[*part] = json!({});
                }
                node = node.get_mut(*part).ok_or("Ключ недоступен.")?;
            }
            let last = parts[parts.len() - 1];
            let before = node.get(last).map(|v| v.to_string());
            // Тип значения: число, логическое или строка — как у прежнего, иначе по виду.
            let typed = match node.get(last) {
                Some(Value::String(_)) => json!(value),
                _ => serde_json::from_str::<Value>(value).ok().filter(|v| !v.is_object() && !v.is_array()).unwrap_or_else(|| json!(value)),
            };
            node[last] = typed;
            (before, serde_json::to_string_pretty(&root).map_err(|e| e.to_string())? + "\n")
        }
        "toml" => {
            let (section, leaf) = key.rsplit_once('.').map(|(s, l)| (Some(s), l)).unwrap_or((None, key));
            let mut current: Option<String> = None;
            let mut done = false;
            let mut before = None;
            let mut lines: Vec<String> = Vec::new();
            for line in text.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with('[') && !trimmed.starts_with("[[") {
                    if !done && current.as_deref() == section && section.is_some() {
                        lines.push(format!("{leaf} = {value}"));
                        done = true;
                    }
                    current = Some(trimmed.trim_matches(['[', ']', ' ']).to_string());
                }
                let here = current.as_deref() == section || (section.is_none() && current.is_none());
                if !done && here {
                    if let Some((k, v)) = trimmed.split_once('=') {
                        if k.trim().trim_matches('"') == leaf {
                            before = Some(v.trim().to_string());
                            let indent: String = line.chars().take_while(|c| c.is_whitespace()).collect();
                            lines.push(format!("{indent}{leaf} = {value}"));
                            done = true;
                            continue;
                        }
                    }
                }
                lines.push(line.to_string());
            }
            if !done {
                if current.as_deref() != section {
                    if let Some(s) = section {
                        lines.push(format!("[{s}]"));
                    }
                }
                lines.push(format!("{leaf} = {value}"));
            }
            (before, lines.join("\n") + "\n")
        }
        _ => {
            let mut before = None;
            let mut done = false;
            let mut lines: Vec<String> = text
                .lines()
                .map(|line| {
                    let sep = if line.contains('=') { '=' } else { ':' };
                    match line.split_once(sep) {
                        Some((k, v)) if !done && k.trim() == key && !line.trim_start().starts_with('#') => {
                            before = Some(v.trim().to_string());
                            done = true;
                            format!("{key}{sep}{value}")
                        }
                        _ => line.to_string(),
                    }
                })
                .collect();
            if !done {
                lines.push(format!("{key}={value}"));
            }
            (before, lines.join("\n") + "\n")
        }
    };
    if !guard(before.as_deref()) {
        return Ok(None);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    util::atomic_write(&path, next.as_bytes())?;
    Ok(Some((before, value.to_string())))
}

// ---------------------------------------------------------------------------------------------
// Общие: снимок до изменений и состояние для отката
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct UndoState {
    snapshot_id: String,
    settings_before: Option<Value>,
    at: String,
    /// Состав mods/ сразу после применения: если игрок с тех пор менял моды, повторное применение получает свой снимок.
    #[serde(default)]
    mods_after: Option<Vec<String>>,
}

fn undo_file(dir: &Path, kind: &str) -> PathBuf {
    dir.join(".vorda").join(format!("{kind}-undo.json"))
}

/// Сколько держится цепочка: второе применение в течение этого времени откатывается вместе с первым.
const UNDO_CHAIN_MS: u64 = 2 * 3600 * 1000;

pub(crate) fn begin(dir: &Path, kind: &str, label: &str, cancel: &Cancel) -> Res<String> {
    // Второе применение подряд («Применить запасной вариант»): «Откатить всё» должно вернуть сборку к состоянию
    // ДО первого, поэтому свежую точку отката не перезаписываем.
    if let Ok(Some(state)) = util::read_json::<UndoState>(&undo_file(dir, kind), 64 * 1024) {
        let fresh = util::ms_from_iso(&state.at).is_some_and(|at| util::time_ms().saturating_sub(at) < UNDO_CHAIN_MS);
        // Аудит AI, A8: ручные правки между двумя применениями «Откатить всё» не стирает.
        let untouched = state.mods_after.as_ref().is_some_and(|after| *after == mods_fingerprint(dir));
        if fresh && untouched && maintenance::list(dir).iter().any(|s| s.id == state.snapshot_id) {
            return Ok(state.snapshot_id);
        }
    }
    let snapshot = maintenance::create(dir, "pack", None, Some(label), false, cancel)?;
    let state = UndoState {
        snapshot_id: snapshot.id.clone(),
        settings_before: serde_json::to_value(library::read_settings(dir)).ok(),
        at: util::iso_now(),
        mods_after: None,
    };
    util::write_json(&undo_file(dir, kind), &state)?;
    Ok(snapshot.id)
}

/// Имена и размеры файлов mods/ — чтобы заметить ручные правки между применениями.
fn mods_fingerprint(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir.join("mods"))
        .map(|rd| rd.filter_map(Result::ok).filter_map(|e| Some(format!("{}:{}", e.file_name().to_string_lossy(), e.metadata().ok()?.len()))).collect())
        .unwrap_or_default();
    out.sort();
    out
}

/// После применения: запомнить состав mods/ для проверки в следующем `begin`.
pub(crate) fn finish(dir: &Path, kind: &str) {
    if let Ok(Some(mut state)) = util::read_json::<UndoState>(&undo_file(dir, kind), 64 * 1024) {
        state.mods_after = Some(mods_fingerprint(dir));
        let _ = util::write_json(&undo_file(dir, kind), &state);
    }
}

/// Откат оптимизации или исправления: восстановление снимка и прежних настроек сборки.
pub fn undo(dir: &Path, kind: &str, cancel: &Cancel) -> Res<String> {
    let state: UndoState = util::read_json(&undo_file(dir, kind), 64 * 1024)?.ok_or("Откатывать нечего: изменений не было.")?;
    maintenance::restore(dir, &state.snapshot_id, cancel)?;
    if let Some(settings) = state.settings_before {
        let _ = util::write_json(&dir.join(".vorda").join("settings.json"), &settings);
    }
    let _ = std::fs::remove_file(undo_file(dir, kind));
    Ok(state.snapshot_id)
}

fn pack_info(dir: &Path) -> Res<(String, String, String)> {
    let manifest = library::read_manifest(dir)?;
    let mc = manifest.get("minecraft").and_then(Value::as_str).ok_or("В сборке не указана версия Minecraft.")?.to_string();
    let parsed = runtime::parse_loader_spec(manifest.get("loader").and_then(Value::as_str))?;
    let loader = parsed.as_ref().map(|(k, _)| k.id().to_string()).unwrap_or_default();
    let lv = parsed.and_then(|(_, v)| v).unwrap_or_default();
    Ok((mc, loader, lv))
}

pub(crate) fn mods_present(dir: &Path) -> Vec<String> {
    content::mods_index(dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|m| m.enabled)
        .filter_map(|m| m.mod_id)
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Оптимизация
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Recipe {
    pub level: String,
    pub minecraft: String,
    pub loader: String,
    pub add: Vec<AddMod>,
    pub skip_if_present: Vec<String>,
    pub conflicts: Vec<ConflictRule>,
    pub disable: Vec<DisableRule>,
    pub options: BTreeMap<String, String>,
    pub configs: Vec<ConfigEdit>,
    pub jvm: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct AddMod {
    pub modrinth: String,
    pub why: String,
    #[serde(rename = "skipIfPresent")]
    pub skip_if_present: Vec<String>,
    /// Проверенная версия Modrinth (набор сверен по jar сессией «Сборки»): ставим её, новейшую — только если не вышло.
    pub pin: Option<Pin>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Pin {
    #[serde(deserialize_with = "text_or_null")]
    pub version_id: String,
    #[serde(deserialize_with = "text_or_null")]
    pub version: String,
    /// Для FPS-бустера: файл, ссылка cdn.modrinth.com и SHA-512 из рецепта (у части пинов хэша нет — бустер их не берёт).
    #[serde(deserialize_with = "text_or_null")]
    pub file: String,
    #[serde(deserialize_with = "text_or_null")]
    pub url: String,
    #[serde(deserialize_with = "text_or_null")]
    pub sha512: String,
}

/// Строка или null → строка (null — пусто).
fn text_or_null<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(d)?.unwrap_or_default())
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ConflictRule {
    pub if_present: String,
    pub skip: Vec<String>,
    /// Срабатывает, только если версия мода `if_present` в этом диапазоне Maven (например, oculus `(,1.6.15]`).
    pub if_version: Option<String>,
    /// …и только если этого мода в сборке нет.
    pub if_not_present: Option<String>,
    pub why: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DisableRule {
    pub mod_id: String,
    pub optional: bool,
    /// Только клиентский мод: выключать без вопроса можно лишь такой — иначе разойдутся моды в LAN/на сервере.
    pub client_only: bool,
    pub why: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ConfigEdit {
    pub file: String,
    pub key: String,
    /// В файле рецептов — строка, число или логическое.
    #[serde(deserialize_with = "scalar_text")]
    pub value: String,
    pub if_mod_present: Option<String>,
    /// Править только существующий ключ: мод сам создаёт конфиг с правильной структурой.
    pub only_if_key_exists: bool,
    /// Только уменьшать (дистанции): если у игрока меньше — оставить.
    pub only_decrease: bool,
}

/// Строка, число или логическое → текст (`true`, `4`, `FAST`).
fn scalar_text<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    match Value::deserialize(d)? {
        Value::String(s) => Ok(s),
        Value::Bool(b) => Ok(b.to_string()),
        Value::Number(n) => Ok(n.to_string()),
        Value::Null => Ok(String::new()),
        _ => Err(serde::de::Error::custom("значение конфига должно быть строкой, числом или логическим")),
    }
}

/// Встроенные рецепты (пока нет `packs\optimization-recipes.json`): только проверенные моды производительности
/// и безопасные настройки; рендер-мод не ставится, если в сборке уже есть свой (OptiFine, Sodium, Embeddium…).
pub fn builtin_recipes() -> Vec<Recipe> {
    let renderers = ["optifine", "sodium", "embeddium", "rubidium", "magnesium", "canvas", "nvidium"];
    let mut out = Vec::new();
    for loader in ["fabric", "quilt", "forge", "neoforge"] {
        let fabricish = matches!(loader, "fabric" | "quilt");
        let renderer = if fabricish { "sodium" } else { "embeddium" };
        let mut light = vec![AddMod { modrinth: "ferrite-core".into(), why: "меньше памяти".into(), skip_if_present: vec!["ferritecore".into()], ..AddMod::default() }];
        light.push(AddMod { modrinth: "modernfix".into(), why: "быстрее запуск, меньше памяти".into(), skip_if_present: vec!["modernfix".into()], ..AddMod::default() });
        let mut balanced = light.clone();
        balanced.push(AddMod { modrinth: renderer.into(), why: "быстрый рендер".into(), skip_if_present: renderers.iter().map(|s| s.to_string()).collect(), ..AddMod::default() });
        balanced.push(AddMod { modrinth: "entityculling".into(), why: "не рисовать скрытое".into(), skip_if_present: vec!["entityculling".into()], ..AddMod::default() });
        if fabricish {
            balanced.push(AddMod { modrinth: "lithium".into(), why: "быстрее игровая логика".into(), skip_if_present: vec!["lithium".into(), "canary".into(), "radium".into()], ..AddMod::default() });
        }
        let options = |rd: &str, sd: &str, particles: &str| {
            BTreeMap::from([
                ("renderDistance".to_string(), rd.to_string()),
                ("simulationDistance".to_string(), sd.to_string()),
                ("particles".to_string(), particles.to_string()),
                ("entityDistanceScaling".to_string(), "0.75".to_string()),
            ])
        };
        out.push(Recipe { level: "light".into(), minecraft: "*".into(), loader: loader.into(), add: light, ..Recipe::default() });
        out.push(Recipe {
            level: "balanced".into(),
            minecraft: "*".into(),
            loader: loader.into(),
            add: balanced.clone(),
            conflicts: vec![ConflictRule { if_present: "optifine".into(), skip: vec!["embeddium".into(), "sodium".into(), "entityculling".into()], ..ConflictRule::default() }],
            options: options("12", "8", "1"),
            ..Recipe::default()
        });
        out.push(Recipe {
            level: "max".into(),
            minecraft: "*".into(),
            loader: loader.into(),
            add: balanced,
            conflicts: vec![ConflictRule { if_present: "optifine".into(), skip: vec!["embeddium".into(), "sodium".into(), "entityculling".into()], ..ConflictRule::default() }],
            disable: vec![DisableRule { mod_id: "distanthorizons".into(), optional: true, why: "очень тяжёлый для видеокарты".into(), ..DisableRule::default() }],
            options: options("8", "6", "2"),
            ..Recipe::default()
        });
    }
    out
}

/// Рецепты «Сборок» вшиты в лаунчер при сборке (аудит R2-C10: файл рядом с exe в выпуск не попадал, и бустер был пуст).
const EMBEDDED_RECIPES: &str = include_str!("../../../packs/optimization-recipes.json");

/// Файл рецептов «Сборок» целиком. В отладке — свежий из packs/ (если есть), в выпуске — вшитый.
pub(crate) fn recipes_file() -> Option<Value> {
    if cfg!(debug_assertions) {
        let fresh = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("packs").join("optimization-recipes.json");
        if let Ok(Some(v)) = util::read_json::<Value>(&fresh, 8 * 1024 * 1024) {
            return Some(v);
        }
    }
    serde_json::from_str(EMBEDDED_RECIPES).ok()
}

pub fn recipes() -> Vec<Recipe> {
    recipes_file()
        .and_then(|v| match serde_json::from_value::<Vec<Recipe>>(v["recipes"].clone()) {
            Ok(list) => Some(list),
            Err(e) => {
                // Раньше файл молча подменялся встроенными рецептами — ошибку хотя бы видно в отладке.
                eprintln!("optimization-recipes.json не разобран: {e}");
                None
            }
        })
        .filter(|r| !r.is_empty())
        .unwrap_or_else(builtin_recipes)
}

/// modId → версия включённых модов.
pub(crate) fn mods_versions(dir: &Path) -> BTreeMap<String, String> {
    content::mods_index(dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|m| m.enabled)
        .filter_map(|m| Some((m.mod_id?, m.version.unwrap_or_default())))
        .collect()
}

pub(crate) fn conflict_applies(rule: &ConflictRule, present: &[String], versions: &BTreeMap<String, String>) -> bool {
    if !present.contains(&rule.if_present) {
        return false;
    }
    if rule.if_not_present.as_ref().is_some_and(|m| present.contains(m)) {
        return false;
    }
    match rule.if_version.as_deref() {
        // Версию не понять — считаем, что правило срабатывает: лучше не поставить мод, чем сломать сборку.
        Some(range) => versions.get(&rule.if_present).and_then(|v| crate::compat::maven_ok(range, v)) != Some(false),
        None => true,
    }
}

/// Значение для файла конфига: в TOML строку нужно взять в кавычки (числа и логические — как есть).
fn config_value_text(file: &str, value: &str) -> String {
    let toml = file.to_ascii_lowercase().ends_with(".toml");
    let bare = value.parse::<f64>().is_ok() || matches!(value, "true" | "false") || value.starts_with('"');
    if toml && !bare { format!("\"{value}\"") } else { value.to_string() }
}

fn mc_matches(pattern: &str, minecraft: &str) -> bool {
    pattern == "*" || pattern.is_empty() || pattern == minecraft || pattern.strip_suffix(".x").is_some_and(|p| minecraft == p || minecraft.starts_with(&format!("{p}.")))
}

pub fn pick_recipe(all: &[Recipe], level: &str, minecraft: &str, loader: &str) -> Option<Recipe> {
    let fits = |r: &&Recipe| r.level == level && r.loader == loader && mc_matches(&r.minecraft, minecraft);
    // Точная версия важнее маски «*».
    all.iter().filter(fits).find(|r| r.minecraft == minecraft).or_else(|| all.iter().find(fits)).cloned()
}

/// Дистанции и подобные числа только уменьшаем: если у игрока уже меньше — оставляем его значение.
pub(crate) fn lower_only(key: &str, current: Option<&str>, wanted: &str) -> String {
    const DOWN: &[&str] = &["renderDistance", "simulationDistance", "entityDistanceScaling", "maxFps", "mipmapLevels", "biomeBlendRadius"];
    if key == "particles" {
        // 0 — все, 1 — меньше, 2 — минимум: только в сторону «меньше частиц».
        if let (Some(c), Ok(w)) = (current.and_then(|c| c.parse::<f64>().ok()), wanted.parse::<f64>()) {
            return if c > w { current.unwrap_or(wanted).to_string() } else { wanted.to_string() };
        }
    }
    if DOWN.contains(&key) {
        if let (Some(c), Ok(w)) = (current.and_then(|c| c.trim_matches('"').parse::<f64>().ok()), wanted.parse::<f64>()) {
            if c < w {
                return current.unwrap_or(wanted).to_string();
            }
        }
    }
    wanted.to_string()
}

pub(crate) fn read_options(dir: &Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(dir.join("options.txt"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once(':').map(|(k, v)| (k.to_string(), v.to_string())))
        .collect()
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizeReport {
    pub level: String,
    pub snapshot_id: String,
    pub added: Vec<String>,
    pub skipped: Vec<String>,
    pub disabled: Vec<String>,
    pub options: BTreeMap<String, String>,
    pub configs: Vec<String>,
    pub jvm: Option<String>,
    pub verdict: String,
    pub issues: Vec<content::Issue>,
    pub message: String,
}

pub async fn optimize(layout: &Layout, slug: &str, level: &str, disable_heavy: bool, accounts: &Accounts, progress: Progress) -> Res<OptimizeReport> {
    if !matches!(level, "light" | "balanced" | "max") {
        return Err("Уровень оптимизации: light, balanced или max.".into());
    }
    let dir = library::instance_dir(layout, slug)?;
    let (mc, loader, _) = pack_info(&dir)?;
    if loader.is_empty() {
        return Err("В чистом Minecraft моды оптимизации не ставятся — включи «Для слабых ПК» в настройках сборки.".into());
    }
    let recipe = pick_recipe(&recipes(), level, &mc, &loader).ok_or("Для этой версии нет рецепта оптимизации.")?;
    let cancel = Cancel::new();
    progress(0, 4, "Снимок сборки");
    let snapshot_id = {
        let d = dir.clone();
        tokio::task::spawn_blocking(move || begin(&d, "optimize", "Перед оптимизацией", &Cancel::new())).await.map_err(|_| "Снимок прервался.")??
    };
    let mut report = OptimizeReport { level: level.into(), snapshot_id, ..OptimizeReport::default() };

    // Моды производительности: через modinstall (проверка совместимости, откат при fatal).
    progress(1, 4, "Моды производительности");
    let present = mods_present(&dir);
    let versions = mods_versions(&dir);
    let blocked: Vec<String> = recipe
        .conflicts
        .iter()
        .filter(|c| conflict_applies(c, &present, &versions))
        .flat_map(|c| c.skip.iter().cloned())
        .collect();
    for add in &recipe.add {
        let skip_ids: Vec<&String> = add.skip_if_present.iter().chain(recipe.skip_if_present.iter()).collect();
        if skip_ids.iter().any(|id| present.contains(id)) || blocked.contains(&add.modrinth) {
            report.skipped.push(format!("{} — уже есть или конфликтует с модом сборки", add.modrinth));
            continue;
        }
        // Сначала проверенная версия из рецепта, если её нет или не подошла — новейшая под MC и загрузчик.
        let pinned = match add.pin.as_ref().filter(|p| !p.version_id.is_empty()) {
            Some(pin) => match modinstall::install_pinned(&dir, &pin.version_id, accounts, &cancel).await {
                Ok(result) if result.ok => Some(result),
                _ => None,
            },
            None => None,
        };
        if let Some(result) = pinned {
            report.added.extend(result.added);
            continue;
        }
        match modinstall::install(&dir, ModSource::Modrinth { project_id: add.modrinth.clone() }, accounts, &cancel).await {
            Ok(result) if result.ok => report.added.extend(result.added),
            Ok(result) => report.skipped.push(format!("{} — {}", add.modrinth, result.message)),
            Err(e) => report.skipped.push(format!("{} — {e}", add.modrinth)),
        }
    }

    // Тяжёлые моды — только по выбору игрока (optional) или обязательные из рецепта.
    progress(2, 4, "Настройки игры");
    let index = content::mods_index(&dir).unwrap_or_default();
    for rule in &recipe.disable {
        // Без вопроса — только клиентские моды; остальное (и optional) — когда игрок сам выбрал «выключить тяжёлое».
        let allowed = if rule.optional || !rule.client_only { disable_heavy } else { true };
        if !allowed {
            continue;
        }
        for item in index.iter().filter(|m| m.enabled && m.mod_id.as_deref() == Some(rule.mod_id.as_str())) {
            if content::disable(&dir, &item.file).is_ok() {
                report.disabled.push(format!("{} — {}", item.name, rule.why));
            }
        }
    }
    let current = read_options(&dir);
    for (key, wanted) in &recipe.options {
        let value = lower_only(key, current.get(key).map(String::as_str), wanted);
        crate::game::set_option(&dir, key, &value);
        report.options.insert(key.clone(), value);
    }
    let present_now = mods_present(&dir);
    for edit in &recipe.configs {
        if edit.if_mod_present.as_ref().is_some_and(|m| !present_now.contains(m)) {
            continue;
        }
        let value = config_value_text(&edit.file, &edit.value);
        let guard = |before: Option<&str>| -> bool {
            if edit.only_if_key_exists && before.is_none() {
                return false;
            }
            if edit.only_decrease {
                let num = |s: &str| s.trim().trim_matches('"').parse::<f64>().ok();
                if let (Some(current), Some(wanted)) = (before.and_then(num), num(&edit.value)) {
                    return wanted < current;
                }
            }
            true
        };
        if let Ok(Some(_)) = edit_config_if(&dir, &edit.file, &edit.key, &value, &guard) {
            report.configs.push(format!("{}: {} = {}", edit.file, edit.key, edit.value));
        }
    }
    // Флаги JVM под Java сборки.
    let java = crate::compat::java_for(&mc).to_string();
    // «21_ram16gb+» (ZGC) — только на ПК с 16 ГБ и больше; иначе обычные флаги этой Java.
    let big = crate::system::memory_mb().0 >= 15 * 1024;
    let flags = big.then(|| recipe.jvm.get(&format!("{java}_ram16gb+"))).flatten().or_else(|| recipe.jvm.get(&java));
    if let Some(flags) = flags.filter(|f| !f.trim().is_empty()) {
        if runtime::validate_jvm_args(flags).is_ok() && library::save_settings(&dir, &json!({"jvmArgs": flags})).is_ok() {
            report.jvm = Some(flags.clone());
        }
    }

    progress(3, 4, "Проверка сборки");
    let verify = {
        let d = dir.clone();
        tokio::task::spawn_blocking(move || library::verify_pack(&d, crate::compat::java_for(&mc))).await.map_err(|_| "Проверка прервалась.")??
    };
    report.verdict = verify["verdict"].as_str().unwrap_or("ok").to_string();
    report.issues = serde_json::from_value(verify["issues"].clone()).unwrap_or_default();
    report.message = if report.verdict == "fatal" {
        "После оптимизации проверка нашла проблемы — откати изменения кнопкой «Вернуть как было».".into()
    } else {
        format!("Готово: добавлено модов {}, настроек {}. Вернуть всё как было можно в один клик.", report.added.len(), report.options.len() + report.configs.len())
    };
    finish(&dir, "optimize");
    progress(4, 4, "Готово");
    Ok(report)
}

// ---------------------------------------------------------------------------------------------
// План «Исправить с VORDA AI»
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "action", rename_all = "snake_case", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum Step {
    /// 1.6: `source`/`projectId` необязательны — достаточно `modId` (проект ищется по SHA-1 старого jar на Modrinth,
    /// затем по modId как slug); ставится новейшая версия под Minecraft и загрузчик сборки.
    ReplaceModVersion {
        file: String,
        source: Option<String>,
        project_id: Option<Value>,
        mod_id: Option<String>,
        version_id: Option<String>,
        file_id: Option<u64>,
    },
    RemoveMod { file: String },
    AddDependency { source: Option<String>, project_id: Option<Value>, mod_id: Option<String> },
    SetLoaderVersion { version: String },
    ToggleMod { file: String, enabled: bool },
    EditConfigKey { file: String, key: String, value: String },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub summary: String,
    pub steps: Vec<Step>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepResult {
    pub action: String,
    pub ok: bool,
    pub message: String,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FixReport {
    pub ok: bool,
    pub snapshot_id: String,
    pub steps: Vec<StepResult>,
    pub verdict: String,
    pub issues: Vec<content::Issue>,
    pub message: String,
}

fn action_name(step: &Step) -> &'static str {
    match step {
        Step::ReplaceModVersion { .. } => "replace_mod_version",
        Step::RemoveMod { .. } => "remove_mod",
        Step::AddDependency { .. } => "add_dependency",
        Step::SetLoaderVersion { .. } => "set_loader_version",
        Step::ToggleMod { .. } => "toggle_mod",
        Step::EditConfigKey { .. } => "edit_config_key",
    }
}

/// Проверка плана целиком до первого шага: белый список действий, имена файлов, пути конфигов.
pub fn validate_plan(dir: &Path, plan: &Plan) -> Res<()> {
    if plan.steps.is_empty() || plan.steps.len() > 50 {
        return Err("В плане должно быть от 1 до 50 шагов.".into());
    }
    let mod_file = |f: &str| -> Res<()> {
        if util::valid_file_name(f) && f.to_ascii_lowercase().ends_with(".jar") { Ok(()) } else { Err(format!("Недопустимое имя файла мода: {f}")) }
    };
    for step in &plan.steps {
        match step {
            Step::ReplaceModVersion { file, source, project_id, mod_id, .. } => {
                mod_file(file)?;
                if !matches!(source.as_deref(), None | Some("modrinth" | "curseforge")) {
                    return Err("Источник мода: modrinth или curseforge.".into());
                }
                if source.as_deref() == Some("curseforge") && project_id.is_none() {
                    return Err("Для CurseForge нужен projectId.".into());
                }
                if mod_id.as_deref().is_some_and(|m| m.is_empty() || m.len() > 64 || !m.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))) {
                    return Err("Недопустимый modId.".into());
                }
            }
            Step::RemoveMod { file } | Step::ToggleMod { file, .. } => mod_file(file)?,
            Step::AddDependency { mod_id, .. } => {
                // Аудит AI, A1: ставим только недостающую зависимость сборки, а не любой проект Modrinth/CurseForge.
                let m = mod_id.as_deref().ok_or("Для add_dependency нужен modId — проект сверяется с недостающими зависимостями.")?;
                if m.is_empty() || m.len() > 64 || !m.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b)) {
                    return Err("Недопустимый modId.".into());
                }
                // L11: недостающее по модам ИЛИ прямо по журналу игры; уже стоящее — не ошибка (шаг просто ничего не сделает).
                crate::fixcheck::dependency_allowed(dir, m)?;
            }
            Step::SetLoaderVersion { version } => {
                if !runtime::version::valid_version_id(version) {
                    return Err("Недопустимая версия загрузчика.".into());
                }
            }
            Step::EditConfigKey { file, value, .. } => {
                // Аудит AI, A6: только существующий конфиг, без адресов и путей в значении.
                if !config_path(dir, file)?.is_file() {
                    return Err(format!("{file}: такого конфига в сборке нет — VORDA AI правит только существующие."));
                }
                if value.contains("://") || value.contains(['\\', '/']) || value.contains("..") {
                    return Err("Адреса и пути VORDA AI в конфиги не пишет.".into());
                }
            }
        }
    }
    Ok(())
}

fn norm_id(id: &str) -> String {
    id.to_ascii_lowercase().replace('-', "_")
}

/// modId, которых требуют включённые моды сборки, но которых в ней нет (нормализованные: lower, «-» → «_»).
/// Только их VORDA AI (план и кнопка чата) может доставить в сборку.
pub fn missing_dependency_ids(dir: &Path) -> std::collections::BTreeSet<String> {
    let items = content::mods_index(dir).unwrap_or_default();
    let present: std::collections::BTreeSet<String> = items.iter().filter(|m| m.enabled).filter_map(|m| m.mod_id.as_deref().map(norm_id)).collect();
    items.iter().filter(|m| m.enabled).flat_map(|m| m.depends.iter().map(|d| norm_id(d))).filter(|d| !present.contains(d)).collect()
}

/// modId, которых требует хоть один включённый мод (есть они в сборке или нет): для доктора крашей —
/// он ставит и недостающую зависимость, и зависимость «не той версии».
pub fn required_dependency_ids(dir: &Path) -> std::collections::BTreeSet<String> {
    content::mods_index(dir).unwrap_or_default().iter().filter(|m| m.enabled).flat_map(|m| m.depends.iter().map(|d| norm_id(d))).collect()
}

/// Объявляет ли кто-то из только что поставленных jar нужный modId.
fn added_declares(dir: &Path, added: &[String], mod_id: &str) -> bool {
    // L11: одно написание id (cloth-config = cloth_config, fabric = fabric_api).
    let want = crate::fixcheck::canon_id(mod_id);
    let provided = content::provided_by_file(dir);
    content::mods_index(dir).is_ok_and(|items| {
        items.iter().any(|i| {
            added.contains(&i.file)
                && (i.mod_id.as_deref().is_some_and(|m| crate::fixcheck::canon_id(m) == want) || provided.get(&i.file).is_some_and(|ids| ids.iter().any(|x| crate::fixcheck::canon_id(x) == want)))
        })
    })
}

fn project_text(v: &Value) -> Option<String> {
    v.as_str().map(str::to_owned).or_else(|| v.as_u64().map(|n| n.to_string()))
}

async fn run_step(layout: &Layout, dir: &Path, step: &Step, accounts: &Accounts, cancel: &Cancel) -> Res<String> {
    match step {
        Step::RemoveMod { file } => {
            // L11 (скрин 12): файла нет под этим именем — ищем по .disabled и основе имени; нет вовсе — цель достигнута.
            let real = match crate::fixcheck::resolve_file(dir, file, None) {
                crate::fixcheck::Resolved::Found { file, .. } => file,
                crate::fixcheck::Resolved::Gone => return Ok(format!("{file} в сборке уже нет — удалять нечего.")),
                crate::fixcheck::Resolved::Ambiguous(list) => return Err(format!("Под {file} подходят несколько файлов ({}) — выключи лишний сам.", list.join(", "))),
            };
            content::remove(dir, ContentKind::Mods, &real)?;
            Ok(format!("Убран {real}."))
        }
        Step::ToggleMod { file, enabled } => {
            let real = match crate::fixcheck::resolve_file(dir, file, None) {
                crate::fixcheck::Resolved::Found { file, .. } => file,
                crate::fixcheck::Resolved::Gone => return Err(format!("{file} в сборке нет — нечего {}.", if *enabled { "включать" } else { "выключать" })),
                crate::fixcheck::Resolved::Ambiguous(list) => return Err(format!("Под {file} подходят несколько файлов ({}) — выключи лишний сам.", list.join(", "))),
            };
            content::toggle(dir, ContentKind::Mods, &real, *enabled, true)?;
            Ok(format!("{real} {}.", if *enabled { "включён" } else { "выключен" }))
        }
        Step::EditConfigKey { file, key, value } => {
            // Только существующий ключ и значение того же вида (логическое, число или строка).
            let kind = |s: &str| {
                let s = s.trim().trim_matches('"');
                if s == "true" || s == "false" {
                    0
                } else if s.parse::<f64>().is_ok() {
                    1
                } else {
                    2
                }
            };
            let wanted = kind(value);
            let guard = |before: Option<&str>| before.is_some_and(|b| kind(b) == wanted);
            match edit_config_if(dir, file, key, value, &guard)? {
                Some((before, after)) => Ok(format!("{file}: {key} = {after} (было {}).", before.unwrap_or_default())),
                None => Err(format!("{file}: ключа {key} нет или тип значения другой — правка отменена.")),
            }
        }
        Step::AddDependency { source, project_id, mod_id } => {
            // L11: уже стоит — ничего не ставим; выключен — включаем, а не качаем второй раз.
            if let Some(m) = mod_id.as_deref() {
                match crate::fixcheck::dependency_verdict(dir, m) {
                    crate::fixcheck::DepVerdict::Present { file } => return Ok(format!("{m} уже стоит ({file}).")),
                    crate::fixcheck::DepVerdict::Disabled { file } => {
                        content::toggle(dir, ContentKind::Mods, &file, true, true)?;
                        return Ok(format!("{m} был выключен — включил {file}."));
                    }
                    _ => {}
                }
            }
            let loader = pack_info(dir).map(|(_, l, _)| l).unwrap_or_default();
            let src = match (source.as_deref(), project_id.as_ref().and_then(project_text), mod_id) {
                (Some("curseforge"), Some(id), _) => ModSource::Curseforge { project_id: id.parse().map_err(|_| "Неверный id CurseForge.")? },
                (_, Some(id), _) => ModSource::Modrinth { project_id: id },
                (_, None, Some(m)) => ModSource::Modrinth { project_id: crate::fixcheck::modrinth_slug(m, &loader) },
                _ => return Err("Не указан мод.".into()),
            };
            let result = modinstall::install(dir, src, accounts, cancel).await?;
            if result.ok && !result.added.is_empty() && !added_declares(dir, &result.added, mod_id.as_deref().unwrap_or_default()) {
                for added in &result.added {
                    let _ = content::remove(dir, ContentKind::Mods, added);
                }
                return Err("Под этим именем на Modrinth другой мод — не ставлю.".into());
            }
            if result.ok || result.added.is_empty() && result.skipped.iter().any(|s| !s.is_empty()) && result.issues.iter().all(|i| i.severity != "fatal") {
                Ok(if result.added.is_empty() { "Уже есть в сборке.".into() } else { format!("Добавлено: {}.", result.added.join(", ")) })
            } else {
                Err(result.message)
            }
        }
        Step::ReplaceModVersion { file, source, project_id, mod_id, version_id, file_id } => {
            // Новый файл ставим через modinstall (проверка совместимости и откат), старый убираем после.
            let old = dir.join("mods").join(file);
            let old_off = dir.join("mods").join(format!("{file}.disabled"));
            if !old.exists() && !old_off.exists() {
                return Err(format!("{file} нет в сборке."));
            }
            let from = if old.exists() { &old } else { &old_off };
            let source = source.as_deref().unwrap_or("modrinth");
            // Проект найден только по modId как slug — под этим slug на Modrinth может лежать ДРУГОЙ мод:
            // тогда новый jar обязан объявить тот же modId, иначе шаг откатывается.
            let mut by_slug = false;
            let id = match project_id.as_ref().and_then(project_text) {
                Some(id) => id,
                None => match modinstall::modrinth_project_of(from, cancel).await {
                    Some(id) => id,
                    None => {
                        by_slug = true;
                        mod_id.as_ref().map(|m| m.replace('_', "-")).ok_or("Не указан проект мода.")?
                    }
                },
            };
            let staged = dir.join(".vorda").join(format!("replace-{}", util::time_ms()));
            std::fs::create_dir_all(&staged).map_err(|e| e.to_string())?;
            // Убираем старую версию во временную папку (чтобы дубль modId не отменил установку), при неудаче — возвращаем.
            let moved = staged.join(file);
            std::fs::rename(from, &moved).map_err(|e| format!("Не удалось убрать {file} ({e})."))?;
            let src = if source == "curseforge" {
                ModSource::Curseforge { project_id: id.parse().map_err(|_| "Неверный id CurseForge.")? }
            } else {
                ModSource::Modrinth { project_id: id.clone() }
            };
            let result = match (source, version_id, file_id) {
                ("modrinth", Some(v), _) => modinstall::install_pinned(dir, v, accounts, cancel).await,
                _ => modinstall::install(dir, src, accounts, cancel).await,
            };
            let _ = file_id;
            match result {
                Ok(r) if r.ok && by_slug && !added_declares(dir, &r.added, mod_id.as_deref().unwrap_or_default()) => {
                    for added in &r.added {
                        let _ = content::remove(dir, ContentKind::Mods, added);
                    }
                    let _ = std::fs::rename(&moved, from);
                    let _ = std::fs::remove_dir_all(&staged);
                    Err(format!("На Modrinth под именем «{}» другой мод — {file} оставлен как был.", mod_id.as_deref().unwrap_or_default()))
                }
                Ok(r) if r.ok => {
                    let _ = std::fs::remove_dir_all(&staged);
                    Ok(format!("{file} заменён на {}.", r.added.join(", ")))
                }
                Ok(r) => {
                    let _ = std::fs::rename(&moved, from);
                    let _ = std::fs::remove_dir_all(&staged);
                    Err(if r.message.is_empty() { "Новая версия не подошла сборке.".into() } else { r.message })
                }
                Err(e) => {
                    let _ = std::fs::rename(&moved, from);
                    let _ = std::fs::remove_dir_all(&staged);
                    Err(e)
                }
            }
        }
        Step::SetLoaderVersion { version } => {
            let manifest = library::read_manifest(dir)?;
            let mc = manifest.get("minecraft").and_then(Value::as_str).unwrap_or_default().to_string();
            let (kind, _) = runtime::parse_loader_spec(manifest.get("loader").and_then(Value::as_str))?.ok_or("В чистом Minecraft нет загрузчика.")?;
            let short = version.strip_prefix(&format!("{mc}-")).unwrap_or(version).to_string();
            if !runtime::loaders::exists_in(&layout.root.join("cache"), kind, &mc, &short).await.unwrap_or(false) {
                return Err(format!("{} {short} не существует для Minecraft {mc}.", kind.title()));
            }
            library::update_manifest(dir, |m| {
                m.insert("loader".into(), json!(format!("{}-{short}", kind.id())));
            })?;
            runtime::forget(dir);
            Ok(format!("{} {short} — скачается при запуске.", kind.title()))
        }
    }
}

pub async fn apply_plan(layout: &Layout, slug: &str, plan: Plan, accounts: &Accounts, progress: Progress) -> Res<FixReport> {
    apply_plan_as(layout, slug, plan, accounts, progress, "fix", "Перед исправлением VORDA AI").await
}

/// Исполнитель плана с собственной точкой отката (`kind`): «Исправить с VORDA AI» — "fix", Пульс сборки — "pulse".
pub(crate) async fn apply_plan_as(layout: &Layout, slug: &str, plan: Plan, accounts: &Accounts, progress: Progress, kind: &str, label: &str) -> Res<FixReport> {
    let dir = library::instance_dir(layout, slug)?;
    // L11: имена файлов из плана сверяются с папкой (регистр, .disabled, другая версия того же мода).
    let plan = crate::fixcheck::corrected(&dir, &plan);
    validate_plan(&dir, &plan)?;
    let total = plan.steps.len() + 2;
    progress(0, total, "Снимок сборки");
    let snapshot_id = {
        let (d, k, l) = (dir.clone(), kind.to_string(), label.to_string());
        tokio::task::spawn_blocking(move || begin(&d, &k, &l, &Cancel::new())).await.map_err(|_| "Снимок прервался.")??
    };
    let mut report = FixReport { snapshot_id, ..FixReport::default() };
    let cancel = Cancel::new();
    let mut failed = false;
    for (i, step) in plan.steps.iter().enumerate() {
        progress(i + 1, total, action_name(step));
        let outcome = run_step(layout, &dir, step, accounts, &cancel).await;
        let ok = outcome.is_ok();
        report.steps.push(StepResult { action: action_name(step).into(), ok, message: outcome.unwrap_or_else(|e| e) });
        if !ok {
            // Дальше не идём: следующие шаги рассчитаны на успех этого.
            failed = true;
            break;
        }
    }
    progress(total - 1, total, "Проверка сборки");
    let (mc, _, _) = pack_info(&dir)?;
    let verify = {
        let d = dir.clone();
        tokio::task::spawn_blocking(move || library::verify_pack(&d, crate::compat::java_for(&mc))).await.map_err(|_| "Проверка прервалась.")??
    };
    report.verdict = verify["verdict"].as_str().unwrap_or("ok").to_string();
    report.issues = serde_json::from_value(verify["issues"].clone()).unwrap_or_default();
    report.ok = !failed && report.verdict != "fatal";
    report.message = if report.ok {
        "Всё исправлено — можно играть.".into()
    } else if failed {
        "Не всё удалось: шаг не выполнился. Можно вернуть сборку как было.".into()
    } else {
        "Шаги выполнены, но проверка всё ещё находит проблемы. Можно вернуть сборку как было.".into()
    };
    finish(&dir, kind);
    progress(total, total, "Готово");
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_edits_keep_formats() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("config")).unwrap();
        std::fs::write(d.join("config/a.json"), r#"{"quality":{"weather_quality":"FANCY","clouds":true},"n":1}"#).unwrap();
        let (before, _) = edit_config(d, "config/a.json", "quality.weather_quality", "FAST").unwrap();
        assert_eq!(before.as_deref(), Some("\"FANCY\""));
        edit_config(d, "config/a.json", "n", "5").unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(d.join("config/a.json")).unwrap()).unwrap();
        assert_eq!((v["quality"]["weather_quality"].clone(), v["n"].clone()), (json!("FAST"), json!(5)));

        std::fs::write(d.join("config/b.toml"), "[client]\n  renderBoost = false\n[server]\nrenderBoost = true\n").unwrap();
        edit_config(d, "config/b.toml", "client.renderBoost", "true").unwrap();
        let toml = std::fs::read_to_string(d.join("config/b.toml")).unwrap();
        assert!(toml.contains("  renderBoost = true\n[server]\nrenderBoost = true"), "{toml}");

        std::fs::write(d.join("config/c.properties"), "# comment\nfps=60\n").unwrap();
        edit_config(d, "config/c.properties", "fps", "120").unwrap();
        assert_eq!(std::fs::read_to_string(d.join("config/c.properties")).unwrap(), "# comment\nfps=120\n");

        for bad in ["../x.json", "mods/a.json", "config/a.exe", "saves/a.json"] {
            assert!(edit_config(d, bad, "k", "v").is_err(), "{bad}");
        }
        assert!(edit_config(d, "config/a.json", "k", "a\nb").is_err());
    }

    #[test]
    fn plans_are_validated_before_anything_runs() {
        let dir = tempfile::tempdir().unwrap();
        // Мод, которому нужен architectury, и существующий конфиг — иначе AI их не тронет (аудит AI, A1/A6).
        std::fs::create_dir_all(dir.path().join("mods")).unwrap();
        std::fs::create_dir_all(dir.path().join("config")).unwrap();
        std::fs::write(dir.path().join("mods/needy.jar"), crate::content::tests::fabric_jar("needy", "Needy", "1.0", &["architectury"], "")).unwrap();
        std::fs::write(dir.path().join("config/x.toml"), "[a]\nb = 2\n").unwrap();
        let good: Plan = serde_json::from_value(json!({"schemaVersion": 1, "steps": [
            {"action": "toggle_mod", "file": "a.jar", "enabled": false},
            {"action": "edit_config_key", "file": "config/x.toml", "key": "a.b", "value": "1"},
            {"action": "set_loader_version", "version": "47.4.16"},
            {"action": "add_dependency", "modId": "architectury"},
            {"action": "replace_mod_version", "file": "b.jar", "source": "modrinth", "projectId": "LNytGWDc"},
            {"action": "replace_mod_version", "file": "c.jar", "modId": "simulated"}
        ]})).unwrap();
        assert!(validate_plan(dir.path(), &good).is_ok());
        let bad: Plan = serde_json::from_value(json!({"steps": [{"action": "replace_mod_version", "file": "c.jar", "source": "curseforge"}]})).unwrap();
        assert!(validate_plan(dir.path(), &bad).is_err());
        assert!(serde_json::from_value::<Plan>(json!({"steps": [{"action": "run_command", "cmd": "calc"}]})).is_err());
        assert!(serde_json::from_value::<Plan>(json!({"steps": [{"action": "remove_mod", "file": "a.jar", "extra": 1}]})).is_err());
        let bad: Plan = serde_json::from_value(json!({"steps": [{"action": "remove_mod", "file": "../../evil.jar"}]})).unwrap();
        assert!(validate_plan(dir.path(), &bad).is_err());
        let bad: Plan = serde_json::from_value(json!({"steps": [{"action": "edit_config_key", "file": "options.txt", "key": "a", "value": "b"}]})).unwrap();
        assert!(validate_plan(dir.path(), &bad).is_err());
    }

    #[test]
    fn add_dependency_is_limited_to_missing_dependencies() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("mods")).unwrap();
        std::fs::write(d.join("mods/needy.jar"), crate::content::tests::fabric_jar("needy", "Needy", "1.0", &["architectury"], "")).unwrap();
        let plan = |m: &str| serde_json::from_value::<Plan>(json!({"steps": [{"action": "add_dependency", "modId": m}]})).unwrap();
        assert!(validate_plan(d, &plan("architectury")).is_ok());
        assert!(validate_plan(d, &plan("x-miner")).is_err(), "любой проект Modrinth ставиться не должен");
        let by_project: Plan = serde_json::from_value(json!({"steps": [{"action": "add_dependency", "projectId": "AANobbMI"}]})).unwrap();
        assert!(validate_plan(d, &by_project).is_err(), "без modId проект не сверить с недостающими");
    }

    #[test]
    fn ai_config_edits_only_existing_files_and_no_urls() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("config")).unwrap();
        std::fs::write(d.join("config/m.toml"), "[client]\nfps = 60\nupdateUrl = \"https://ok\"\n").unwrap();
        let plan = |f: &str, k: &str, v: &str| serde_json::from_value::<Plan>(json!({"steps": [{"action": "edit_config_key", "file": f, "key": k, "value": v}]})).unwrap();
        assert!(validate_plan(d, &plan("config/m.toml", "client.fps", "30")).is_ok());
        assert!(validate_plan(d, &plan("config/m.toml", "client.updateUrl", "\"https://evil.example/x\"")).is_err());
        assert!(validate_plan(d, &plan("config/m.toml", "client.fps", "..\\x")).is_err());
        assert!(validate_plan(d, &plan("config/new-mod.json", "a", "1")).is_err());
    }

    #[test]
    fn config_edit_on_non_object_json_is_an_error_not_a_panic() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("config")).unwrap();
        for (name, body) in [("arr.json", "[1,2]"), ("str.json", "\"x\""), ("num.json", "5")] {
            std::fs::write(d.join("config").join(name), body).unwrap();
            let r = std::panic::catch_unwind(|| edit_config(d, &format!("config/{name}"), "a.b", "1"));
            assert!(matches!(r, Ok(Err(_))), "{name}: {r:?}");
        }
        std::fs::write(d.join("config/o.json"), "{\"a\":{\"b\":1}}").unwrap();
        assert!(edit_config(d, "config/o.json", "a..b", "1").is_err());
    }

    #[test]
    fn undo_point_is_reused_only_while_mods_are_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("mods")).unwrap();
        crate::util::write_json(&d.join(library::MANIFEST), &json!({"name": "P", "minecraft": "1.20.1", "loader": "fabric-0.16.10"})).unwrap();
        std::fs::write(d.join("mods/a.jar"), b"a").unwrap();
        let first = begin(d, "fix", "1", &Cancel::new()).unwrap();
        finish(d, "fix");
        // Сразу второе применение — та же точка отката (до первого).
        assert_eq!(begin(d, "fix", "2", &Cancel::new()).unwrap(), first);
        finish(d, "fix");
        // Игрок сам добавил мод — новая точка, его правку «Откатить всё» не сотрёт.
        std::fs::write(d.join("mods/mine.jar"), b"m").unwrap();
        assert_ne!(begin(d, "fix", "3", &Cancel::new()).unwrap(), first);
    }

    /// Файл рецептов «Сборок» разбирается целиком (раньше падал на числах/логических в configs[].value
    /// и молча подменялся встроенными рецептами).
    #[test]
    fn packs_recipe_file_parses_and_its_rules_apply() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("packs").join("optimization-recipes.json");
        let Ok(Some(file)) = util::read_json::<Value>(&path, 4 * 1024 * 1024) else { return };
        let list: Vec<Recipe> = serde_json::from_value(file["recipes"].clone()).unwrap();
        assert!(list.len() >= 30, "{}", list.len());
        assert_eq!(recipes().len(), list.len());
        let fabric = pick_recipe(&list, "balanced", "1.20.1", "fabric").unwrap();
        assert!(fabric.add.len() >= 8, "{}", fabric.add.len());
        assert!(fabric.add.iter().all(|a| a.pin.as_ref().is_some_and(|p| !p.version_id.is_empty()) || a.pin.is_none()));
        let neo = pick_recipe(&list, "balanced", "1.21.1", "neoforge").unwrap();
        assert!(neo.add.iter().any(|a| a.modrinth == "sodium"), "{:?}", neo.add.iter().map(|a| &a.modrinth).collect::<Vec<_>>());
        assert!(list.iter().flat_map(|r| &r.configs).any(|c| c.value == "true"));
        // Условные конфликты: старый Oculus блокирует Embeddium, новый — нет; Rubidium — только без Embeddium.
        let rule = ConflictRule { if_present: "oculus".into(), if_version: Some("(,1.6.15]".into()), skip: vec!["embeddium".into()], ..ConflictRule::default() };
        let present = vec!["oculus".to_string()];
        let old = BTreeMap::from([("oculus".to_string(), "1.6.9a".to_string())]);
        let new = BTreeMap::from([("oculus".to_string(), "1.7.0".to_string())]);
        assert!(conflict_applies(&rule, &present, &old));
        assert!(!conflict_applies(&rule, &present, &new));
        let rule = ConflictRule { if_present: "rubidium".into(), if_not_present: Some("embeddium".into()), ..ConflictRule::default() };
        assert!(conflict_applies(&rule, &["rubidium".into()], &BTreeMap::new()));
        assert!(!conflict_applies(&rule, &["rubidium".into(), "embeddium".into()], &BTreeMap::new()));
        assert_eq!(config_value_text("config/DistantHorizons.toml", "LOW"), "\"LOW\"");
        assert_eq!(config_value_text("config/DistantHorizons.toml", "64"), "64");
        assert_eq!(config_value_text("config/sodium-options.json", "FAST"), "FAST");
    }

    #[test]
    fn config_guards_only_existing_keys_and_only_down() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("config")).unwrap();
        std::fs::write(dir.path().join("config/iris.properties"), "maxShadowRenderDistance=6\n").unwrap();
        fn down(wanted: f64) -> impl Fn(Option<&str>) -> bool {
            move |before| before.and_then(|b| b.parse::<f64>().ok()).is_some_and(|b| wanted < b)
        }
        // 8 > 6 — не поднимаем.
        assert!(edit_config_if(dir.path(), "config/iris.properties", "maxShadowRenderDistance", "8", &down(8.0)).unwrap().is_none());
        assert!(edit_config_if(dir.path(), "config/iris.properties", "maxShadowRenderDistance", "4", &down(4.0)).unwrap().is_some());
        assert!(std::fs::read_to_string(dir.path().join("config/iris.properties")).unwrap().contains("maxShadowRenderDistance=4"));
        // Ключа нет — onlyIfKeyExists не создаёт его и не создаёт файл.
        let exists = |before: Option<&str>| before.is_some();
        assert!(edit_config_if(dir.path(), "config/sodium-options.json", "performance.use_entity_culling", "true", &exists).unwrap().is_none());
        assert!(!dir.path().join("config/sodium-options.json").exists());
    }

    #[test]
    fn recipes_and_lower_only() {
        let all = builtin_recipes();
        let r = pick_recipe(&all, "balanced", "1.20.1", "forge").unwrap();
        assert!(r.add.iter().any(|a| a.modrinth == "embeddium"));
        assert!(pick_recipe(&all, "max", "1.21.1", "fabric").unwrap().add.iter().any(|a| a.modrinth == "sodium"));
        assert_eq!(lower_only("renderDistance", Some("6"), "12"), "6");
        assert_eq!(lower_only("renderDistance", Some("16"), "12"), "12");
        assert_eq!(lower_only("particles", Some("2"), "1"), "2");
        assert_eq!(lower_only("particles", Some("0"), "1"), "1");
        assert!(mc_matches("1.20.x", "1.20.1") && !mc_matches("1.20.x", "1.21"));
    }

    #[test]
    fn undo_restores_the_snapshot_and_settings() {
        let tmp = tempfile::tempdir().unwrap();
        let layout = Layout::new(tmp.path());
        let (_, dir) = library::create(&layout, "P", "1.20.1", Some((runtime::LoaderKind::Fabric, "0.16.10".into()))).unwrap();
        std::fs::write(dir.join("options.txt"), "renderDistance:16\n").unwrap();
        begin(&dir, "optimize", "Перед оптимизацией", &Cancel::new()).unwrap();
        crate::game::set_option(&dir, "renderDistance", "8");
        library::save_settings(&dir, &json!({"jvmArgs": "-XX:+UseStringDeduplication"})).unwrap();
        undo(&dir, "optimize", &Cancel::new()).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("options.txt")).unwrap(), "renderDistance:16\n");
        assert_eq!(library::read_settings(&dir).jvm_args, "");
        assert!(undo(&dir, "optimize", &Cancel::new()).is_err());
    }
}
