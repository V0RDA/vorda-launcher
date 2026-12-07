//! Содержимое сборки: моды, шейдеры и ресурспаки.
//!
//! Выключенный файл лежит рядом под именем `<имя>.disabled` (так делают старый лаунчер и Prism).
//! Метаданные модов читаются из jar: `fabric.mod.json`, `quilt.mod.json`, `META-INF/neoforge.mods.toml`,
//! `META-INF/mods.toml`, старый `mcmod.info`, плюс вложенные jar (`META-INF/jars`, `META-INF/jarjar`).
//! Разобранное кладётся в `dir/.vorda/content-cache.json` по ключу (имя, размер, время изменения).
use crate::util::{self, Res};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::{Cursor, Read, Seek};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const DISABLED: &str = ".disabled";
/// Метаданные внутри jar читаем, только если запись не больше 1 МБ.
const ENTRY_LIMIT: u64 = 1024 * 1024;
const ICON_LIMIT: u64 = 64 * 1024;
/// Вложенный jar разбираем в памяти, если он не больше 16 МБ.
const NESTED_LIMIT: u64 = 96 * 1024 * 1024;
const NESTED_MAX: usize = 160;
const NESTED_DEPTH: usize = 2;
const CACHE_VERSION: u32 = 6;
const CACHE_LIMIT: u64 = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ContentKind {
    Mods,
    Shaderpacks,
    Resourcepacks,
}

impl ContentKind {
    pub fn folder(self) -> &'static str {
        match self {
            ContentKind::Mods => "mods",
            ContentKind::Shaderpacks => "shaderpacks",
            ContentKind::Resourcepacks => "resourcepacks",
        }
    }

    /// Подходит ли элемент папки под этот вид содержимого (имя уже без `.disabled`).
    fn accepts(self, name: &str, is_dir: bool) -> bool {
        let lower = name.to_ascii_lowercase();
        match self {
            ContentKind::Mods => !is_dir && lower.ends_with(".jar"),
            _ => is_dir || lower.ends_with(".zip"),
        }
    }

    fn extension(self) -> &'static str {
        match self {
            ContentKind::Mods => ".jar",
            _ => ".zip",
        }
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ContentItem {
    /// Имя файла без `.disabled`.
    pub file: String,
    pub name: String,
    pub version: Option<String>,
    pub mod_id: Option<String>,
    pub enabled: bool,
    pub size_bytes: u64,
    /// "fabric", "forge", "neoforge", "quilt".
    pub loaders: Vec<String>,
    /// Обязательные modId (без встроенных вроде minecraft/java/загрузчика).
    pub depends: Vec<String>,
    /// `data:image/png;base64,…`, только PNG не больше 64 КБ.
    pub icon: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ToggleResult {
    pub ok: bool,
    /// Состояние файла после вызова.
    pub enabled: bool,
    /// Включённые моды, которые сломаются без выключаемого.
    pub breaks: Vec<String>,
    /// Каких modId не хватает включаемому моду.
    pub needs: Vec<String>,
}

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ContentReport {
    pub missing: Vec<Missing>,
    pub conflicts: Vec<Conflict>,
    pub duplicates: Vec<Duplicate>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Missing {
    pub mod_id: String,
    /// Имена модов, которым он нужен.
    pub required_by: Vec<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    pub a: String,
    pub b: String,
    pub reason: String,
    /// fatal — жёсткий breaks/incompatible; warning — мягкий (Fabric conflicts, нестрогая версия).
    pub severity: String,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Duplicate {
    pub mod_id: String,
    pub files: Vec<String>,
}

// ---------------------------------------------------------------------------------------------
// Публичные операции
// ---------------------------------------------------------------------------------------------

/// Содержимое папки сборки, отсортированное по имени без учёта регистра.
pub fn list(dir: &Path, kind: ContentKind) -> Res<Vec<ContentItem>> {
    Ok(entries(dir, kind)?.into_iter().map(|e| e.item).collect())
}

/// Все моды сборки (и выключенные) — для краш-доктора.
pub fn mods_index(dir: &Path) -> Res<Vec<ContentItem>> {
    list(dir, ContentKind::Mods)
}

/// Включает или выключает файл. Для модов проверяет зависимости: без `force` ничего не меняет,
/// если выключение сломает другие моды или включаемому моду чего-то не хватает.
pub fn toggle(dir: &Path, kind: ContentKind, file: &str, enabled: bool, force: bool) -> Res<ToggleResult> {
    let base = checked_name(file)?;
    let folder = content_folder(dir, kind)?;
    let on = folder.join(&base);
    let off = folder.join(format!("{base}{DISABLED}"));
    let (on_exists, off_exists) = (present(&on)?, present(&off)?);
    if !on_exists && !off_exists {
        return Err(format!("Не нашёл «{base}» в папке {}.", kind.folder()));
    }
    let is_dir = on.is_dir() || off.is_dir();
    if !kind.accepts(&base, is_dir) {
        return Err(format!("«{base}» не относится к папке {}.", kind.folder()));
    }
    let done = |enabled| ToggleResult { ok: true, enabled, breaks: Vec::new(), needs: Vec::new() };
    if enabled && on_exists {
        return Ok(done(true));
    }
    if !enabled && !on_exists {
        return Ok(done(false));
    }
    if on_exists && off_exists {
        return Err(format!(
            "В папке {} есть и включённая, и выключенная копия «{base}». Удали лишнюю и попробуй снова.",
            kind.folder()
        ));
    }
    let (mut breaks, mut needs) = (Vec::new(), Vec::new());
    if kind == ContentKind::Mods {
        let all = entries(dir, kind)?;
        let target = all.iter().find(|e| e.item.file == base);
        if let Some(target) = target {
            let others: Vec<&Entry> = all.iter().filter(|e| e.item.enabled && e.item.file != base).collect();
            if enabled {
                let mut have: BTreeSet<String> = others.iter().flat_map(|e| e.provided()).collect();
                have.extend(target.provided());
                needs = target.item.depends.iter().filter(|d| !have.contains(*d)).cloned().collect();
            } else {
                let gone: BTreeSet<String> = target.provided().into_iter().collect();
                let still: BTreeSet<String> = others.iter().flat_map(|e| e.provided()).collect();
                breaks = others
                    .iter()
                    .filter(|e| e.item.depends.iter().any(|d| gone.contains(d) && !still.contains(d)))
                    .map(|e| e.item.name.clone())
                    .collect();
            }
        }
        if (!breaks.is_empty() || !needs.is_empty()) && !force {
            return Ok(ToggleResult { ok: false, enabled: !enabled, breaks, needs });
        }
    }
    let (from, to) = if enabled { (&off, &on) } else { (&on, &off) };
    fs::rename(from, to).map_err(|e| {
        format!("Не удалось {} «{base}» ({e}). Возможно, игра ещё запущена.", if enabled { "включить" } else { "выключить" })
    })?;
    Ok(ToggleResult { ok: true, enabled, breaks, needs })
}

/// Проверка включённых модов: недостающие зависимости, конфликты, дубликаты.
pub fn check(dir: &Path) -> Res<ContentReport> {
    let all = entries(dir, ContentKind::Mods)?;
    let on: Vec<&Entry> = all.iter().filter(|e| e.item.enabled).collect();
    let mut report = ContentReport::default();

    // Кто что предоставляет (свои id, provides, вложенные jar).
    let mut providers: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, e) in on.iter().enumerate() {
        for id in e.provided() {
            providers.entry(id).or_default().push(i);
        }
    }

    let mut missing: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for e in &on {
        for dep in &e.item.depends {
            if !providers.contains_key(dep) {
                let list = missing.entry(dep.clone()).or_default();
                if !list.contains(&e.item.name) {
                    list.push(e.item.name.clone());
                }
            }
        }
    }
    report.missing = missing.into_iter().map(|(mod_id, required_by)| Missing { mod_id, required_by }).collect();

    let mut seen = BTreeSet::new();
    for (i, e) in on.iter().enumerate() {
        for rule in &e.meta.breaks {
            let Some(idx) = providers.get(&rule.id) else { continue };
            for &j in idx {
                if j == i {
                    continue;
                }
                let other = on[j];
                // Версию знаем только у «своего» id мода; у вложенных — только «любая версия».
                let version = if other.meta.ids.contains(&rule.id) { other.meta.version.as_deref() } else { None };
                if rule.matches(version) != Some(true) {
                    continue;
                }
                let (x, y) = (e.item.file.clone(), other.item.file.clone());
                if seen.contains(&(y.clone(), x.clone())) || !seen.insert((x, y)) {
                    continue;
                }
                let reason = if rule.soft {
                    format!("{} предупреждает, что с {} может работать плохо.", e.item.name, other.item.name)
                } else {
                    format!("{} не работает вместе с {}.", e.item.name, other.item.name)
                };
                let severity = if rule.soft || rule.soft_maven() { "warning" } else { "fatal" }.to_string();
                report.conflicts.push(Conflict { a: e.item.name.clone(), b: other.item.name.clone(), reason, severity });
            }
        }
    }

    let mut by_id: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for e in &on {
        for id in &e.meta.ids {
            by_id.entry(id.clone()).or_default().push(e.item.file.clone());
        }
    }
    report.duplicates = by_id
        .into_iter()
        // L11 (скрин 13): «examplemod» из шаблона MDK объявляют разные моды — это не дубль.
        .filter(|(id, files)| files.len() > 1 && !crate::fixcheck::placeholder_id(id))
        .map(|(mod_id, files)| Duplicate { mod_id, files })
        .collect();
    Ok(report)
}

// ---------------------------------------------------------------------------------------------
// Проверка совместимости сборки (BRIDGE §9, `content_verify`)
// ---------------------------------------------------------------------------------------------

/// Проблема совместимости. `fatal` — сборка не запустится; `warning` — может сломаться; `info` — к сведению.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub severity: String,
    pub kind: String,
    pub mods: Vec<String>,
    pub detail: String,
}

impl Issue {
    fn new(severity: &str, kind: &str, mods: Vec<String>, detail: String) -> Self {
        Self { severity: severity.into(), kind: kind.into(), mods, detail }
    }
}

/// Параметры сборки, против которых сверяются требования модов.
#[derive(Clone, Debug)]
pub struct PackInfo {
    pub minecraft: String,
    /// fabric | quilt | forge | neoforge | "" (ванилла)
    pub loader: String,
    pub loader_version: String,
    pub java_major: u32,
}

/// Итог: fatal, если есть хоть один fatal; warning — если есть предупреждения.
pub fn verdict(issues: &[Issue]) -> &'static str {
    if issues.iter().any(|i| i.severity == "fatal") {
        "fatal"
    } else if issues.iter().any(|i| i.severity == "warning") {
        "warning"
    } else {
        "ok"
    }
}

/// Встроенный id: `Some(версии)` — его даёт игра/загрузчик (пустой список — версия неизвестна, диапазон не проверяем);
/// `None` — не встроенный (или этому загрузчику не принадлежит).
fn builtin_versions(id: &str, info: &PackInfo) -> Option<Vec<String>> {
    let (mc, loader, lv) = (info.minecraft.as_str(), info.loader.as_str(), info.loader_version.as_str());
    let known = |v: &str| if v.is_empty() { Vec::new() } else { vec![v.to_string()] };
    match id {
        "minecraft" => Some(crate::compat::support_matrix("minecraft", mc, mc, loader)),
        "java" => Some(vec![info.java_major.to_string()]),
        "fml" | "javafml" | "lowcodefml" | "mcp" => Some(Vec::new()),
        "fabricloader" | "fabric-loader" => match loader {
            "fabric" => Some(known(lv)),
            "quilt" => Some(Vec::new()), // Quilt предоставляет совместимый fabricloader, версию не знаем
            _ => None,
        },
        "quilt_loader" => (loader == "quilt").then(|| known(lv)),
        "forge" => match loader {
            "forge" => Some(known(lv)),
            "neoforge" if mc == "1.20.1" => Some(known(lv)),
            _ => None,
        },
        "neoforge" => (loader == "neoforge").then(|| {
            if lv.is_empty() { Vec::new() } else { crate::compat::support_matrix("neoforge", lv, mc, loader) }
        }),
        "mixinextras" if loader != "forge" => Some(Vec::new()),
        _ => None,
    }
}

fn loader_title(id: &str) -> &str {
    match id {
        "fabric" => "Fabric",
        "quilt" => "Quilt",
        "forge" => "Forge",
        "neoforge" => "NeoForge",
        other => other,
    }
}

fn ranges_text(req: &Req) -> String {
    if req.ranges.is_empty() { "любой".into() } else { req.ranges.join(" или ") }
}

/// Полная проверка включённых модов против параметров сборки.
pub fn verify(dir: &Path, info: &PackInfo) -> Res<Vec<Issue>> {
    let all = entries(dir, ContentKind::Mods)?;
    let on: Vec<&Entry> = all.iter().filter(|e| e.item.enabled).collect();
    Ok(verify_entries(&on, info))
}

/// Все modId, которые дают включённые моды сборки: свои, provides и вложенные jar (Fabric API внутри мода и т. п.).
/// Пульс сборки: что предоставляет каждый мод (свои id и provides) — по имени файла, включённые и выключенные.
pub fn provided_by_file(dir: &Path) -> BTreeMap<String, Vec<String>> {
    entries(dir, ContentKind::Mods).map(|all| all.iter().map(|e| (e.item.file.clone(), e.provided())).collect()).unwrap_or_default()
}

/// Все modId, которые дают моды сборки — включённые и выключенные игроком (выключенный Sodium бустер не вернёт,
/// аудит R2-C12): свои, provides и вложенные jar (Fabric API внутри мода и т. п.).
pub fn provided_ids(dir: &Path) -> Vec<String> {
    let Ok(all) = entries(dir, ContentKind::Mods) else { return Vec::new() };
    all.iter().flat_map(|e| e.provided()).collect()
}

/// FPS-бустер: проверка сборки без слоя и вместе со слоем (`layer/mods`). Возвращает
/// (проблемы сборки, проблемы со слоем, моды слоя) — бустер подключается, только если слой ничего не добавил.
pub fn verify_with_layer(dir: &Path, layer: &Path, info: &PackInfo) -> Res<(Vec<Issue>, Vec<Issue>, Vec<ContentItem>)> {
    let base = entries(dir, ContentKind::Mods)?;
    let extra = if layer.join("mods").is_dir() { entries(layer, ContentKind::Mods)? } else { Vec::new() };
    let pack: Vec<&Entry> = base.iter().filter(|e| e.item.enabled).collect();
    let alone = verify_entries(&pack, info);
    let mut all = pack.clone();
    all.extend(extra.iter().filter(|e| e.item.enabled));
    let with = verify_entries(&all, info);
    Ok((alone, with, extra.into_iter().map(|e| e.item).collect()))
}

/// Проверка по готовым метаданным (корпус реальных сборок от сессии «Сборки»):
/// `{"mods": [{"file": "x.jar", "meta": <формат кэша content-cache.json>}]}`.
pub fn verify_corpus(pack: &Value, info: &PackInfo) -> Res<Vec<Issue>> {
    let mods = pack.get("mods").and_then(Value::as_array).ok_or("В корпусе нет списка mods.")?;
    let entries: Vec<Entry> = mods
        .iter()
        .filter(|m| m.get("enabled").and_then(Value::as_bool).unwrap_or(true))
        .filter_map(|m| {
            let file = m.get("file")?.as_str()?.to_string();
            let mut meta: Meta = serde_json::from_value(m.get("meta").cloned().unwrap_or_default()).ok()?;
            // В корпусе признак локатора лежит рядом с meta.
            meta.locator |= m.get("locator").and_then(Value::as_bool).unwrap_or(false);
            let item = ContentItem {
                name: meta.name.clone().unwrap_or_else(|| file.trim_end_matches(".jar").to_string()),
                file,
                version: meta.version.clone(),
                mod_id: meta.ids.first().cloned(),
                enabled: true,
                size_bytes: 0,
                loaders: meta.loaders.clone(),
                depends: Vec::new(),
                icon: None,
            };
            Some(Entry { item, meta })
        })
        .collect();
    let on: Vec<&Entry> = entries.iter().collect();
    Ok(verify_entries(&on, info))
}

/// Правило точности (ТЗ волны 3): fatal — только то, на чём загрузчик гарантированно остановится по своим
/// правилам (FML Forge/NeoForge, Fabric Loader). Всё сомнительное — warning «Может не запуститься».
fn verify_entries(on: &[&Entry], info: &PackInfo) -> Vec<Issue> {
    // Библиотека FML (FMLModType: LIBRARY/GAMELIBRARY): для Forge/NeoForge это не мод — ни id, ни требований.
    if matches!(info.loader.as_str(), "forge" | "neoforge") && on.iter().any(|e| e.meta.fml_library) {
        let adjusted: Vec<Entry> = on
            .iter()
            .map(|e| {
                let mut e = (*e).clone();
                if e.meta.fml_library {
                    // Свои требования библиотеки FML не читает, но вложенные jar (jarjar) грузит: Kotlin for Forge —
                    // LIBRARY, а сам мод kotlinforforge лежит внутри (kffmod). Поэтому что jar даёт (id, версии) —
                    // оставляем, а требования, несовместимости и версии загрузчика/игры — убираем.
                    let m = std::mem::take(&mut e.meta);
                    e.meta = Meta { ids: m.ids, name: m.name, version: m.version, loaders: m.loaders, provides: m.provides, versions: m.versions, by_loader: m.by_loader, ..Meta::default() };
                }
                e
            })
            .collect();
        let refs: Vec<&Entry> = adjusted.iter().collect();
        return verify_entries(&refs, info);
    }
    // Forge ≤ 1.12.2 читает только mcmod.info (и @Mod в коде), а META-INF/mods.toml — нет: требования из mods.toml
    // (например, minecraft [1.17.1,) у мультиверсионного EntityCulling) для такой сборки не основание для проблем.
    if !info.loader.is_empty() && !crate::runtime::version::mc_at_least(&info.minecraft, 13) {
        let modern = |e: &Entry| e.meta.mcmod.is_some() || (!e.meta.legacy && e.meta.loaders.iter().any(|l| l == "forge" || l == "neoforge"));
        if on.iter().any(|e| modern(e)) {
            let adjusted: Vec<Entry> = on
                .iter()
                .map(|e| {
                    let mut e = (*e).clone();
                    if let Some(legacy) = e.meta.mcmod.take() {
                        e.meta = *legacy;
                    } else if modern(&e) {
                        e.meta.deps.clear();
                        e.meta.breaks.clear();
                        e.meta.mod_loader = None;
                        e.meta.loader_version = None;
                        e.meta.legacy = true;
                    }
                    e
                })
                .collect();
            let refs: Vec<&Entry> = adjusted.iter().collect();
            return verify_entries_inner(&refs, info);
        }
    }
    verify_entries_inner(on, info)
}

fn verify_entries_inner(on: &[&Entry], info: &PackInfo) -> Vec<Issue> {
    let mut issues = Vec::new();
    let loader = info.loader.as_str();
    if loader.is_empty() {
        if !on.is_empty() {
            // Чистый Minecraft папку mods не читает: игра запустится, но без модов.
            issues.push(Issue::new(
                "warning",
                "wrong-loader",
                on.iter().map(|e| e.item.name.clone()).collect(),
                "В сборке без загрузчика (чистый Minecraft) моды не загрузятся. Создай сборку с Fabric, Forge, NeoForge или Quilt.".into(),
            ));
        }
        return issues;
    }
    let family = loader;
    let mc = info.minecraft.as_str();
    let legacy_mc = !crate::runtime::version::mc_at_least(mc, 13);
    // Мосты: Sinytra Connector запускает моды Fabric на Forge/NeoForge (modId connector у NeoForge 2.x,
    // connectormod у Forge 1.0.0-beta.4x, Automatic-Module-Name org.sinytra.connector; узнаём и по имени файла),
    // Kilt — моды Forge на Fabric.
    let bridged = |kind: &str| {
        on.iter().any(|e| {
            e.meta.bridge.as_deref() == Some(kind)
                || e.meta.ids.iter().chain(e.meta.provides.iter()).any(|i| is_bridge_id(i) == Some(kind))
        })
    };
    let connector = bridged("connector")
        || on.iter().any(|e| {
            let file = e.item.file.to_ascii_lowercase();
            file.starts_with("connector-") || file.starts_with("api-connector-")
        });
    let kilt = bridged("kilt");
    // Jar без описания мода, который сам подаёт моды загрузчику (Vortex): зависимости статически не закрыть.
    let hidden_locator: Option<String> = on.iter().find(|e| e.meta.locator && e.meta.ids.is_empty()).map(|e| e.item.file.clone());

    // Кто что предоставляет и с какой версией.
    let mut providers: HashMap<String, Vec<(usize, Option<String>)>> = HashMap::new();
    for (i, e) in on.iter().enumerate() {
        for id in &e.meta.ids {
            providers.entry(id.clone()).or_default().push((i, e.meta.version_of(id, family)));
        }
        for id in &e.meta.provides {
            providers.entry(id.clone()).or_default().push((i, e.meta.versions.get(id).cloned()));
        }
    }
    let kff_present = providers.contains_key("kotlinforforge") || on.iter().any(|e| e.item.file.to_ascii_lowercase().contains("kotlinforforge"));

    let mut missing: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut forge_on_neo = Vec::new();
    let mut opaque = Vec::new();
    let mut connector_mods: Vec<usize> = Vec::new();
    for (i, e) in on.iter().enumerate() {
        let name = e.item.name.clone();
        let loaders = &e.meta.loaders;
        if e.meta.ids.is_empty() {
            opaque.push(e.item.file.clone());
            continue;
        }
        // Загрузчик мода.
        let has = |l: &str| loaders.iter().any(|x| x == l);
        // NeoForge до 1.20.4 читает тот же META-INF/mods.toml, что и Forge.
        let neo_reads_mods_toml = matches!(crate::runtime::version::mc_tuple(mc), Some((1, b, p)) if (b, p) < (20, 5));
        let fits = match family {
            "fabric" => has("fabric"),
            "quilt" => has("quilt") || has("fabric"),
            "forge" => has("forge"),
            "neoforge" if neo_reads_mods_toml => has("neoforge") || has("forge"),
            "neoforge" => has("neoforge"),
            _ => true,
        };
        // OptiFine (jar с mods.toml) в Fabric грузит OptiFabric (optifine.rs) — это не «мод для Forge».
        let via_optifabric = matches!(family, "fabric" | "quilt") && e.meta.ids.iter().any(|id| id == "optifine");
        if !fits && !via_optifabric {
            let made_for = loaders.iter().map(|l| loader_title(l)).collect::<Vec<_>>().join("/");
            // Мосты запускают моды чужого загрузчика — тогда это риск, а не запрет.
            let via_connector = connector && matches!(family, "forge" | "neoforge") && (has("fabric") || has("quilt"));
            let via_kilt = kilt && matches!(family, "fabric" | "quilt") && (has("forge") || has("neoforge"));
            if via_connector || via_kilt {
                // Работает через Connector: не шумим отдельной строкой на каждый мод, требования проверяем ниже.
                connector_mods.push(i);
            } else {
                // Загрузчик просто не загрузит такой jar (Forge и Fabric пропускают чужие моды), игра стартует без него.
                issues.push(Issue::new(
                    "warning",
                    "wrong-loader",
                    vec![name.clone()],
                    format!("{name} — мод для {made_for}, а сборка на {}: он не загрузится. Если от него ничего не зависит, игра запустится без него.", loader_title(family)),
                ));
            }
            if !connector_mods.contains(&i) {
                continue;
            }
        }
        // Мод с mods.toml в сборке NeoForge 1.20.1: если он сам не требует neoforge — это мод для Forge.
        if family == "neoforge" && mc == "1.20.1" && !has("neoforge") && !connector_mods.contains(&i)
            && !pick_reqs(&e.meta, "forge").iter().any(|r| r.id == "neoforge")
        {
            forge_on_neo.push(name.clone());
        }
        // Мод эпохи mcmod.info (Forge ≤ 1.12.2).
        if e.meta.legacy {
            let mod_mc = e.meta.mc_hint.as_deref().and_then(crate::runtime::version::mc_tuple);
            let pack_mc = crate::runtime::version::mc_tuple(mc);
            let wrong = crate::runtime::version::mc_at_least(mc, 13)
                || matches!((mod_mc, pack_mc), (Some(a), Some(b)) if (a.0, a.1) != (b.0, b.1));
            if wrong {
                issues.push(Issue::new(
                    "warning",
                    "wrong-minecraft",
                    vec![name.clone()],
                    format!("{name} сделан для Minecraft {}, а сборка на {mc}.", e.meta.mc_hint.clone().unwrap_or_else(|| "1.12.2 или старше".into())),
                ));
                continue;
            }
        }
        // modLoader/loaderVersion из mods.toml.
        match e.meta.mod_loader.as_deref() {
            Some("kotlinforforge") if !kff_present => {
                missing.entry("kotlinforforge".into()).or_default().push(name.clone());
            }
            Some("javafml") if family == "forge" => {
                if let Some(range) = e.meta.loader_version.as_deref().filter(|r| !r.is_empty()) {
                    if crate::compat::maven_ok(range, &crate::compat::forge_fml(&info.loader_version)) == Some(false) {
                        issues.push(Issue::new(
                            "fatal",
                            "loader-version",
                            vec![name.clone()],
                            format!("{name} требует Forge {range}, а в сборке Forge {}.", info.loader_version),
                        ));
                    }
                }
            }
            _ => {}
        }
        // Требования.
        let bridge_mod = connector_mods.contains(&i);
        let req_family = match (bridge_mod, family) {
            (true, "forge" | "neoforge") => "fabric",
            (true, _) => "forge",
            _ => family,
        };
        let reqs: Vec<&Req> = pick_reqs(&e.meta, req_family);
        let own: BTreeSet<&String> = e.meta.ids.iter().chain(e.meta.provides.iter()).collect();
        for req in reqs {
            if own.contains(&req.id) {
                continue;
            }
            // Мост сам предоставляет модам их загрузчик: Connector — Fabric Loader, Kilt — Forge.
            if bridge_mod && matches!(req.id.as_str(), "fabricloader" | "fabric-loader" | "quilt_loader" | "forge" | "neoforge" | "fml" | "javafml") {
                continue;
            }
            if let Some(versions) = builtin_versions(&req.id, info) {
                if req.ranges.is_empty() || versions.is_empty() {
                    continue;
                }
                let results: Vec<Option<bool>> = versions.iter().map(|v| crate::compat::range_ok(&req.ranges, req.maven, v)).collect();
                if results.contains(&Some(true)) {
                    continue;
                }
                if results.iter().all(|r| *r == Some(false)) {
                    let (kind, what, have) = match req.id.as_str() {
                        "minecraft" => ("wrong-minecraft", "Minecraft".to_string(), mc.to_string()),
                        "java" => ("java-version", "Java".to_string(), info.java_major.to_string()),
                        other => ("loader-version", loader_title(other).to_string(), info.loader_version.clone()),
                    };
                    issues.push(Issue::new("fatal", kind, vec![name.clone()], format!("{name} требует {what} {}, а в сборке {have}.", ranges_text(req))));
                } else {
                    issues.push(Issue::new("warning", "unknown-version", vec![name.clone()], format!("Не удалось разобрать требование {name} к {} ({}).", req.id, ranges_text(req))));
                }
                continue;
            }
            if matches!(req.id.as_str(), "forge" | "neoforge" | "fabricloader" | "fabric-loader" | "quilt_loader") {
                issues.push(Issue::new(
                    "fatal",
                    "wrong-loader",
                    vec![name.clone()],
                    format!("{name} требует загрузчик {}, а сборка на {}.", loader_title(req.id.as_str()), loader_title(family)),
                ));
                continue;
            }
            if is_builtin(&req.id) || (req.id == "mixinextras" && family != "forge") {
                continue;
            }
            let Some(found) = providers.get(&req.id) else {
                missing.entry(req.id.clone()).or_default().push(name.clone());
                continue;
            };
            let found: Vec<&(usize, Option<String>)> = found.iter().filter(|(j, _)| *j != i).collect();
            if found.is_empty() || req.ranges.is_empty() {
                continue;
            }
            let results: Vec<Option<bool>> = found
                .iter()
                .map(|(_, v)| v.as_deref().and_then(|v| crate::compat::range_ok(&req.ranges, req.maven, v)))
                .collect();
            if results.contains(&Some(true)) {
                continue;
            }
            let provider = &on[found[0].0].item.name;
            let have = found[0].1.clone().unwrap_or_else(|| "неизвестна".into());
            if results.iter().all(|r| *r == Some(false)) {
                issues.push(Issue::new(
                    "fatal",
                    "dependency-version",
                    vec![name.clone(), provider.clone()],
                    format!("{name} требует {provider} версии {}, а в сборке {have}.", ranges_text(req)),
                ));
            } else if req.ranges.iter().any(|r| !matches!(r.trim(), "" | "*")) {
                issues.push(Issue::new(
                    "warning",
                    "unknown-version",
                    vec![name.clone(), provider.clone()],
                    format!("Не удалось сверить версию {provider} ({have}) с требованием {name}: {}.", ranges_text(req)),
                ));
            }
        }
    }
    for (id, by) in missing {
        let what = if id == "kotlinforforge" { "Kotlin for Forge".to_string() } else { id.clone() };
        // Нужный мод, похоже, лежит в jar, описание которого прочитать не удалось (имя файла = modId).
        if let Some(file) = opaque.iter().find(|f| file_names_mod(f, &id)) {
            issues.push(Issue::new(
                "warning",
                "missing-dependency",
                by.clone(),
                format!("{} нужен мод {what}; похоже, это {file}, но прочитать его описание не удалось. Может не запуститься — проверь в игре.", by.join(", ")),
            ));
            continue;
        }
        if let Some(file) = &hidden_locator {
            // Правило корпуса §6: jar-службы ModLauncher подают загрузчику закрытые моды в рантайме.
            issues.push(Issue::new(
                "warning",
                "missing-dependency",
                by.clone(),
                format!("{} нужен мод {what}; в сборке есть {file}, который подаёт моды загрузчику сам. Может не запуститься — проверь в игре.", by.join(", ")),
            ));
            continue;
        }
        issues.push(Issue::new("fatal", "missing-dependency", by.clone(), format!("Не хватает мода {what}: он нужен {}.", by.join(", "))));
    }

    // Несовместимости.
    let mut seen = BTreeSet::new();
    for (i, e) in on.iter().enumerate() {
        for rule in &e.meta.breaks {
            let Some(idx) = providers.get(&rule.id) else { continue };
            for (j, version) in idx {
                if *j == i {
                    continue;
                }
                let other = on[*j];
                let pair = if e.item.name <= other.item.name {
                    (e.item.name.clone(), other.item.name.clone())
                } else {
                    (other.item.name.clone(), e.item.name.clone())
                };
                if !seen.insert(pair) {
                    continue;
                }
                match rule.matches(version.as_deref()) {
                    Some(true) if rule.soft => issues.push(Issue::new("warning", "conflict", vec![e.item.name.clone(), other.item.name.clone()], format!("{} предупреждает, что с {} может работать плохо.", e.item.name, other.item.name))),
                    Some(true) if rule.soft_maven() => issues.push(Issue::new("warning", "breaks", vec![e.item.name.clone(), other.item.name.clone()], format!("{} объявляет несовместимость с {} (версия указана нестрого — проверь в игре).", e.item.name, other.item.name))),
                    Some(true) => issues.push(Issue::new("fatal", "breaks", vec![e.item.name.clone(), other.item.name.clone()], format!("{} не работает вместе с {}. Выключи один из них.", e.item.name, other.item.name))),
                    None => issues.push(Issue::new("warning", "unknown-version", vec![e.item.name.clone(), other.item.name.clone()], format!("{} несовместим с некоторыми версиями {}; версию проверить не удалось.", e.item.name, other.item.name))),
                    Some(false) => {}
                }
            }
        }
    }

    // Дубли modId.
    let mut by_id: BTreeMap<&String, Vec<&Entry>> = BTreeMap::new();
    for e in on {
        for id in &e.meta.ids {
            by_id.entry(id).or_default().push(e);
        }
    }
    // FML (UniqueModListBuilder): из файлов с одинаковым ПЕРВЫМ modId остаётся новейший, а если после этого
    // один modId объявляют два файла (не первым) — «Duplicate mods found», игра не стартует.
    let mut hard_dups: BTreeSet<String> = BTreeSet::new();
    if matches!(family, "forge" | "neoforge") {
        let mut kept: BTreeMap<&String, &Entry> = BTreeMap::new();
        for (i, e) in on.iter().enumerate() {
            if connector_mods.contains(&i) || !e.meta.loaders.iter().any(|l| l == "forge" || l == "neoforge") {
                continue;
            }
            let Some(first) = e.meta.ids.first() else { continue };
            let newer = kept.get(first).is_none_or(|k| {
                let (a, b) = (e.meta.version_of(first, family), k.meta.version_of(first, family));
                crate::compat::maven_cmp(a.as_deref().unwrap_or("0"), b.as_deref().unwrap_or("0")) == std::cmp::Ordering::Greater
            });
            if newer {
                kept.insert(first, e);
            }
        }
        let mut count: BTreeMap<&String, usize> = BTreeMap::new();
        for e in kept.values() {
            // Нераскрытые шаблоны (${mod_id}) загрузчик как modId не примет — не считаем.
            for id in e.meta.ids.iter().filter(|id| clean_id(id).as_deref() == Some(id.as_str())) {
                *count.entry(id).or_default() += 1;
            }
        }
        hard_dups = count.into_iter().filter(|(_, n)| *n > 1).map(|(id, _)| id.clone()).collect();
    }
    for (id, list) in by_id {
        if list.len() < 2 {
            continue;
        }
        let names: Vec<String> = list.iter().map(|e| e.item.file.clone()).collect();
        let same_mod = list.iter().all(|e| e.item.name == list[0].item.name);
        // L11 (скрин 13): шаблонный id («examplemod») или разные моды эпохи mcmod.info с одним id — не дубль:
        // Forge 1.12.2 берёт modid из кода (@Mod), а mcmod.info часто не переименован. Удалять «старую копию»
        // тут значит удалить другой мод.
        if crate::fixcheck::placeholder_id(id) || (!same_mod && list.iter().all(|e| e.meta.legacy)) {
            continue;
        }
        // FML (Forge/NeoForge, UniqueModListBuilder) при дублях modId оставляет новейший файл — игра стартует;
        // Fabric Loader на дублях останавливается.
        let severity = if matches!(family, "forge" | "neoforge") && !hard_dups.contains(id) { "warning" } else { "fatal" };
        let detail = if same_mod {
            format!("Мод «{id}» лежит в сборке дважды: {}. Убери старую копию.", names.join(", "))
        } else if severity == "warning" {
            format!("Два разных файла объявляют modId «{id}»: {}. Загрузчик оставит только новейший — второй мод не заработает.", names.join(", "))
        } else {
            format!("Два разных файла объявляют один и тот же modId «{id}»: {}. Оставь один.", names.join(", "))
        };
        issues.push(Issue::new(severity, "duplicate", names, detail));
    }

    if !forge_on_neo.is_empty() {
        issues.push(Issue::new(
            "info",
            "forge-on-neoforge",
            forge_on_neo,
            "Моды для Forge в сборке NeoForge 1.20.1 обычно работают, но не все.".into(),
        ));
    }
    if !opaque.is_empty() {
        issues.push(Issue::new("info", "no-metadata", opaque, "У этих jar нет описания мода (библиотеки или языковые модули) — проверить их нельзя.".into()));
    }
    // Где правила загрузчика не дают уверенности — максимум «Может не запуститься»:
    // моды через Sinytra Connector, моды эпохи mcmod.info и вся ветка 1.12.2 и старше (зависимости там в коде мода).
    let soft: BTreeSet<String> = on
        .iter()
        .enumerate()
        .filter(|(i, e)| legacy_mc || e.meta.legacy || connector_mods.contains(i))
        .map(|(_, e)| e.item.name.clone())
        .collect();
    for issue in &mut issues {
        let owned = match issue.kind.as_str() {
            "missing-dependency" => !issue.mods.is_empty() && issue.mods.iter().all(|m| soft.contains(m)),
            _ => issue.mods.first().is_some_and(|m| soft.contains(m)),
        };
        if issue.severity == "fatal" && owned {
            issue.severity = "warning".into();
            issue.detail.push_str(" Может не запуститься — проверь в игре.");
        }
    }
    issues.extend(known_breaks(on, family));
    issues.sort_by_key(|i| match i.severity.as_str() {
        "fatal" => 0,
        "warning" => 1,
        _ => 2,
    });
    issues
}

/// Известные несовместимости, которые моды не объявляют сами. 30.11 (обращение №5, Roman4ik): Create 6 на Fabric вызывает
/// API Sodium 0.6 — с Sodium 0.5.x игра падает при входе в любой мир (NoClassDefFoundError …sodium/api/texture/SpriteUtil).
fn known_breaks(on: &[&Entry], loader: &str) -> Vec<Issue> {
    let find = |id: &str| on.iter().find(|e| e.meta.ids.iter().any(|i| i == id)).map(|e| (e.item.name.clone(), e.meta.version.clone().unwrap_or_default()));
    let major = |v: &str| v.split(|c: char| !c.is_ascii_digit()).find(|p| !p.is_empty()).and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
    let mut out = Vec::new();
    if matches!(loader, "fabric" | "quilt") {
        if let (Some((create, cv)), Some((sodium, sv))) = (find("create"), find("sodium")) {
            let sodium_core = sv.split('+').next().unwrap_or("");
            if major(&cv) >= 6 && !sodium_core.is_empty() && crate::compat::maven_cmp(sodium_core, "0.6") == std::cmp::Ordering::Less {
                out.push(Issue::new(
                    "fatal",
                    "known-conflict",
                    vec![create, sodium],
                    format!("Create 6 нужен Sodium 0.6 или новее, а в сборке Sodium {sodium_core} — игра упадёт при входе в мир. Обнови Sodium до 0.6 (а Indium убери: Sodium 0.6 он не нужен)."),
                ));
            }
        }
    }
    out
}
/// Имя jar начинается с modId: «vortex_stages-forge-1.20.1-1.9.9.jar» ↔ «vortex_stages».
fn file_names_mod(file: &str, id: &str) -> bool {
    let norm = |x: &str| x.to_ascii_lowercase().replace(['-', ' ', '.'], "_");
    let (file, id) = (norm(file), norm(id));
    file.strip_prefix(&id).is_some_and(|rest| rest.is_empty() || rest.starts_with('_') || rest.starts_with('['))
}

fn pick_reqs<'a>(meta: &'a Meta, family: &str) -> Vec<&'a Req> {
    for loader in family_order(family) {
        if let Some(d) = meta.deps.iter().find(|d| d.loader == *loader) {
            return d.reqs.iter().collect();
        }
    }
    Vec::new()
}

/// Удаляет файл (и включённый, и `.disabled`).
pub fn remove(dir: &Path, kind: ContentKind, file: &str) -> Res<()> {
    let base = checked_name(file)?;
    let folder = content_folder(dir, kind)?;
    let mut removed = false;
    for path in [folder.join(&base), folder.join(format!("{base}{DISABLED}"))] {
        let Ok(meta) = fs::symlink_metadata(&path) else { continue };
        if util::is_link(&meta) {
            return Err(format!("«{base}» — это ссылка на другую папку, лаунчер её не трогает."));
        }
        if !kind.accepts(&base, meta.is_dir()) {
            return Err(format!("«{base}» не относится к папке {}.", kind.folder()));
        }
        let result = if meta.is_dir() {
            if kind == ContentKind::Mods {
                continue;
            }
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };
        result.map_err(|e| format!("Не удалось удалить «{base}» ({e}). Возможно, игра ещё запущена."))?;
        removed = true;
    }
    if removed { Ok(()) } else { Err(format!("Не нашёл «{base}» в папке {}.", kind.folder())) }
}

/// Копирует файлы в папку сборки. Для модов проверяет, что jar — архив с описанием мода.
/// Если файл с таким именем уже есть, заменяет его (выключенный остаётся выключенным).
pub fn add_files(dir: &Path, kind: ContentKind, paths: &[PathBuf]) -> Res<Vec<ContentItem>> {
    let folder = dir.join(kind.folder());
    if fs::symlink_metadata(&folder).is_err() {
        fs::create_dir_all(&folder).map_err(|e| format!("Не удалось создать папку {} ({e}).", kind.folder()))?;
    }
    let folder = content_folder(dir, kind)?;

    let mut plan = Vec::new();
    for path in paths {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_string)
            .ok_or_else(|| format!("Странное имя файла: {}.", path.display()))?;
        if !util::real_file(path) {
            return Err(format!("Файл «{name}» не найден (или это ссылка)."));
        }
        if !util::valid_file_name(&name) || !name.to_ascii_lowercase().ends_with(kind.extension()) {
            return Err(match kind {
                ContentKind::Mods => format!("«{name}» — не мод: нужен файл .jar."),
                _ => format!("«{name}» — не пак: нужен архив .zip."),
            });
        }
        validate_archive(path, &name, kind)?;
        if !plan.iter().any(|(_, n): &(&PathBuf, String)| n.eq_ignore_ascii_case(&name)) {
            plan.push((path, name));
        }
    }

    for (path, name) in &plan {
        let on = folder.join(name);
        let off = folder.join(format!("{name}{DISABLED}"));
        let target = if !present(&on)? && present(&off)? { off } else { on };
        if same_file(path, &target) {
            continue;
        }
        let temp = folder.join(format!(".{name}.{}.part", std::process::id()));
        let copied = fs::copy(path, &temp).and_then(|_| fs::rename(&temp, &target));
        if let Err(e) = copied {
            let _ = fs::remove_file(&temp);
            return Err(format!("Не удалось скопировать «{name}» ({e})."));
        }
    }
    let names: BTreeSet<String> = plan.into_iter().map(|(_, n)| n).collect();
    Ok(list(dir, kind)?.into_iter().filter(|i| names.contains(&i.file)).collect())
}

/// Для краш-доктора: выключить мод без проверок зависимостей.
pub fn disable(dir: &Path, file: &str) -> Res<()> {
    toggle(dir, ContentKind::Mods, file, false, true).map(|_| ())
}

/// Откат действия краш-доктора: включить мод обратно.
pub fn enable(dir: &Path, file: &str) -> Res<()> {
    toggle(dir, ContentKind::Mods, file, true, true).map(|_| ())
}

/// Сравнение версий модов «примерно по semver»: числа — как числа, `1.0-beta` < `1.0`.
pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let split = |v: &str| -> (Vec<String>, bool) {
        let v = v.trim().trim_start_matches(['v', 'V']);
        let v = v.split('+').next().unwrap_or_default();
        let (core, pre) = match v.split_once('-') {
            Some((c, p)) => (c, !p.is_empty()),
            None => (v, false),
        };
        (core.split(['.', '_']).map(str::to_string).collect(), pre)
    };
    let (pa, pre_a) = split(a);
    let (pb, pre_b) = split(b);
    for i in 0..pa.len().max(pb.len()) {
        let x = pa.get(i).map(String::as_str).unwrap_or("0");
        let y = pb.get(i).map(String::as_str).unwrap_or("0");
        let ord = match (x.parse::<u64>(), y.parse::<u64>()) {
            (Ok(x), Ok(y)) => x.cmp(&y),
            (Ok(_), Err(_)) => Ordering::Greater,
            (Err(_), Ok(_)) => Ordering::Less,
            _ => x.cmp(y),
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    match (pre_a, pre_b) {
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        _ => Ordering::Equal,
    }
}

/// Встроенные id, которые предоставляет сама игра или загрузчик — их не считаем зависимостями.
/// `fabric` и `fabric-api` — настоящий мод Fabric API, они сюда НЕ входят.
/// `mixinextras` — встроен не везде (нет в Forge 1.20.1), см. `builtin_for`.
pub fn is_builtin(id: &str) -> bool {
    matches!(
        id,
        "minecraft"
            | "java"
            | "fabricloader"
            | "fabric-loader"
            | "forge"
            | "neoforge"
            | "fml"
            | "javafml"
            | "lowcodefml"
            | "mcp"
            | "quilt_loader"
    )
}

// ---------------------------------------------------------------------------------------------
// Сканирование папки и кэш
// ---------------------------------------------------------------------------------------------

#[derive(Clone)]
struct Entry {
    item: ContentItem,
    meta: Meta,
}

impl Entry {
    /// Что этот файл «предоставляет»: свои id, provides и id вложенных jar.
    fn provided(&self) -> Vec<String> {
        self.meta.ids.iter().chain(self.meta.provides.iter()).cloned().collect()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct Meta {
    ids: Vec<String>,
    name: Option<String>,
    version: Option<String>,
    loaders: Vec<String>,
    deps: Vec<Deps>,
    breaks: Vec<Break>,
    provides: Vec<String>,
    icon: Option<String>,
    /// Версии того, что jar предоставляет через provides и вложенные jar: id → версия.
    versions: BTreeMap<String, String>,
    /// mods.toml: `modLoader` (javafml, kotlinforforge, lowcodefml) и `loaderVersion`.
    mod_loader: Option<String>,
    loader_version: Option<String>,
    /// Только mcmod.info (Forge ≤ 1.12.2) и его `mcversion`.
    legacy: bool,
    mc_hint: Option<String>,
    /// Версия мода в описании каждого загрузчика (у мультизагрузочных jar они бывают разные:
    /// Pehkui — mods.toml 3.8.2+1.20.1-forge, fabric.mod.json 0.0.0+forge).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    by_loader: BTreeMap<String, String>,
    /// Jar отдаёт загрузчику моды в рантайме (службы IModLocator / IModFileCandidateLocator / IDependencyLocator).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    locator: bool,
    /// Мост для модов чужого загрузчика: "connector" (Fabric на Forge/NeoForge) или "kilt" (Forge на Fabric).
    #[serde(skip_serializing_if = "Option::is_none")]
    bridge: Option<String>,
    /// Мультиверсионный jar с mods.toml и mcmod.info: описание для Forge ≤ 1.12.2 (тот читает только mcmod.info).
    #[serde(skip_serializing_if = "Option::is_none")]
    mcmod: Option<Box<Meta>>,
    /// MANIFEST `FMLModType: LIBRARY` / `GAMELIBRARY`: Forge и NeoForge грузят такой jar библиотекой и его
    /// mods.toml не читают (VaultPatcher 1.5.3 в All of Aeronautics требует там NeoForge 21.9, а игра на 21.1 идёт).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    fml_library: bool,
}

impl Meta {
    /// Версия, с которой jar предоставляет `id` загрузчику `family`: сначала версия этого id
    /// (у дополнительных [[mods]] и provides она своя), потом версия из описания загрузчика сборки.
    fn version_of(&self, id: &str, family: &str) -> Option<String> {
        if let Some(v) = self.versions.get(id) {
            return Some(v.clone());
        }
        if !self.ids.iter().any(|i| i == id) {
            return None;
        }
        family_order(family).iter().find_map(|l| self.by_loader.get(*l).cloned()).or_else(|| self.version.clone())
    }
}

/// Какие описания читает загрузчик сборки, по порядку.
fn family_order(family: &str) -> &'static [&'static str] {
    match family {
        "quilt" => &["quilt", "fabric"],
        "fabric" => &["fabric", "quilt"],
        "neoforge" => &["neoforge", "forge"],
        _ => &["forge", "neoforge"],
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct Deps {
    loader: String,
    /// Обязательные id без встроенных (minecraft, java, загрузчик) — для списка «нужно» в интерфейсе.
    ids: Vec<String>,
    /// Все обязательные требования с диапазонами, включая встроенные id.
    reqs: Vec<Req>,
}

/// Обязательная зависимость с диапазоном версий.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct Req {
    id: String,
    /// Fabric/Quilt — предикаты (любой подходит); Forge/NeoForge — диапазон Maven. Пусто — любая версия.
    ranges: Vec<String>,
    maven: bool,
}

/// Объявленная несовместимость: `breaks`/`conflicts` (Fabric, Quilt) или `type="incompatible"` (Forge).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct Break {
    id: String,
    /// Fabric: список предикатов (любой подходит), пусто — любая версия. Forge: диапазоны Maven.
    ranges: Vec<String>,
    maven: bool,
    /// `conflicts` у Fabric — только предупреждение.
    soft: bool,
}

impl Break {
    /// `Some(true)` — версия попадает под запрет; `None` — не смогли понять (не сообщаем).
    fn matches(&self, version: Option<&str>) -> Option<bool> {
        if self.ranges.is_empty() {
            return Some(true);
        }
        let mut unknown = false;
        for range in &self.ranges {
            let any = if self.maven { maven_any(range) } else { fabric_any(range) };
            if any {
                return Some(true);
            }
            let Some(version) = version else {
                unknown = true;
                continue;
            };
            let hit = if self.maven { maven_matches(range, version) } else { fabric_matches(range, version) };
            match hit {
                Some(true) => return Some(true),
                Some(false) => {}
                None => unknown = true,
            }
        }
        if unknown { None } else { Some(false) }
    }

    /// Forge `incompatible` с голой версией без скобок: по Maven такой диапазон допускает любую версию,
    /// но авторы обычно имели в виду конкретную — блокировать по нему не будем, только предупредим.
    fn soft_maven(&self) -> bool {
        self.maven && !self.ranges.is_empty() && self.ranges.iter().all(|r| crate::compat::maven_soft(r))
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Cache {
    version: u32,
    entries: BTreeMap<String, Cached>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Cached {
    size: u64,
    mtime: u64,
    meta: Meta,
}

fn cache_path(dir: &Path) -> PathBuf {
    dir.join(".vorda").join("content-cache.json")
}

/// Сборку удалили, пока шёл разбор (pack-test 07.12): atomic_write создал бы `.vorda` заново — «призрак» папки
/// удалённой сборки. Папки нет — кэш не пишем.
fn save_cache(dir: &Path, cache: &Cache) -> bool {
    if !dir.is_dir() {
        return false;
    }
    serde_json::to_vec(cache).ok().is_some_and(|bytes| util::atomic_write(&cache_path(dir), &bytes).is_ok())
}

fn load_cache(dir: &Path) -> Cache {
    match util::read_json::<Cache>(&cache_path(dir), CACHE_LIMIT) {
        Ok(Some(cache)) if cache.version == CACHE_VERSION => cache,
        _ => Cache { version: CACHE_VERSION, entries: BTreeMap::new() },
    }
}

fn entries(dir: &Path, kind: ContentKind) -> Res<Vec<Entry>> {
    let folder = dir.join(kind.folder());
    if fs::symlink_metadata(&folder).is_err() {
        return Ok(Vec::new());
    }
    let folder = content_folder(dir, kind)?;
    let read = fs::read_dir(&folder).map_err(|e| format!("Не удалось прочитать папку {} ({e}).", kind.folder()))?;

    let mut cache = load_cache(dir);
    let prefix = format!("{}/", kind.folder());
    let mut fresh: BTreeMap<String, Cached> = BTreeMap::new();
    let mut dirty = false;
    let mut out = Vec::new();

    for entry in read.flatten() {
        let Ok(name) = entry.file_name().into_string() else { continue };
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else { continue };
        if util::is_link(&meta) || !(meta.is_file() || meta.is_dir()) {
            continue;
        }
        let (base, enabled) = match strip_disabled(&name) {
            Some(base) => (base.to_string(), false),
            None => (name.clone(), true),
        };
        if !util::valid_file_name(&base) || base.starts_with('.') || !kind.accepts(&base, meta.is_dir()) {
            continue;
        }
        let size = if meta.is_dir() { util::dir_size(&path) } else { meta.len() };
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        let parsed = if meta.is_dir() {
            folder_pack_meta(&path, kind)
        } else {
            let key = format!("{prefix}{base}");
            match cache.entries.get(&key) {
                Some(c) if c.size == size && c.mtime == mtime && mtime != 0 => {
                    fresh.insert(key, c.clone());
                    c.meta.clone()
                }
                _ => {
                    let parsed = match kind {
                        ContentKind::Mods => mod_meta(&path),
                        _ => zip_pack_meta(&path, kind),
                    };
                    if mtime != 0 {
                        fresh.insert(key, Cached { size, mtime, meta: parsed.clone() });
                        dirty = true;
                    }
                    parsed
                }
            }
        };

        let fallback = base.strip_suffix(kind.extension()).filter(|_| !meta.is_dir()).unwrap_or(&base).to_string();
        let item = ContentItem {
            file: base.clone(),
            name: parsed.name.clone().filter(|n| !n.is_empty()).unwrap_or(fallback),
            version: parsed.version.clone(),
            mod_id: parsed.ids.first().cloned(),
            enabled,
            size_bytes: size,
            loaders: parsed.loaders.clone(),
            depends: Vec::new(),
            icon: parsed.icon.clone(),
        };
        out.push(Entry { item, meta: parsed });
    }

    // Записи этого вида, которых больше нет в папке, выкидываем из кэша.
    let stale = cache.entries.keys().any(|k| k.starts_with(&prefix) && !fresh.contains_key(k));
    if dirty || stale {
        cache.entries.retain(|k, _| !k.starts_with(&prefix));
        cache.entries.extend(fresh);
        cache.version = CACHE_VERSION;
        save_cache(dir, &cache);
    }

    if kind == ContentKind::Mods {
        let family = manifest_family(dir).unwrap_or_else(|| pack_loader(&out));
        for e in &mut out {
            let own: BTreeSet<String> = e.provided().into_iter().collect();
            let mut deps: Vec<String> = Vec::new();
            for id in pick_deps(&e.meta, family) {
                if !builtin_for(id, family) && !own.contains(id) && !deps.contains(id) {
                    deps.push(id.clone());
                }
            }
            e.item.depends = deps;
        }
    }

    out.sort_by(|a, b| {
        a.item
            .name
            .to_lowercase()
            .cmp(&b.item.name.to_lowercase())
            .then_with(|| a.item.file.cmp(&b.item.file))
            .then_with(|| b.item.enabled.cmp(&a.item.enabled))
    });
    Ok(out)
}

/// Загрузчик сборки из её описания (vorda-instance.json) — главный источник; голосование модами — запасной.
fn manifest_family(dir: &Path) -> Option<&'static str> {
    let manifest: Value = util::read_json(&dir.join("vorda-instance.json"), 512 * 1024).ok().flatten()?;
    let spec = manifest.get("loader")?.as_str()?;
    match spec.split('-').next()? {
        "fabric" => Some("fabric"),
        "quilt" => Some("quilt"),
        "forge" => Some("forge"),
        "neoforge" => Some("neoforge"),
        _ => None,
    }
}

/// Встроенное для этого загрузчика: MixinExtras есть в Fabric Loader 0.15+, Quilt и NeoForge, но не в Forge 1.20.1.
fn builtin_for(id: &str, family: &str) -> bool {
    is_builtin(id) || (id == "mixinextras" && family != "forge")
}

/// Загрузчик сборки по большинству модов: «fabric»/«quilt» или «forge»/«neoforge».
/// Нужен, чтобы у мультизагрузочных jar брать зависимости нужного загрузчика.
fn pack_loader(entries: &[Entry]) -> &'static str {
    let mut votes: HashMap<&str, usize> = HashMap::new();
    for e in entries {
        if let [only] = e.meta.loaders.as_slice() {
            *votes.entry(only.as_str()).or_default() += 1;
        }
    }
    let n = |k: &str| votes.get(k).copied().unwrap_or(0);
    if n("fabric") + n("quilt") >= n("forge") + n("neoforge") {
        if n("quilt") > 0 { "quilt" } else { "fabric" }
    } else if n("neoforge") > n("forge") {
        "neoforge"
    } else {
        "forge"
    }
}

fn pick_deps<'a>(meta: &'a Meta, family: &str) -> Vec<&'a String> {
    let order: &[&str] = match family {
        "quilt" => &["quilt", "fabric", "neoforge", "forge"],
        "fabric" => &["fabric", "quilt", "neoforge", "forge"],
        "neoforge" => &["neoforge", "forge", "fabric", "quilt"],
        _ => &["forge", "neoforge", "fabric", "quilt"],
    };
    for loader in order {
        if let Some(d) = meta.deps.iter().find(|d| d.loader == *loader) {
            return d.ids.iter().collect();
        }
    }
    meta.deps.first().map(|d| d.ids.iter().collect()).unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------
// Разбор jar
// ---------------------------------------------------------------------------------------------

fn mod_meta(path: &Path) -> Meta {
    let Ok(file) = fs::File::open(path) else { return Meta::default() };
    let Ok(mut zip) = zip::ZipArchive::new(file) else { return Meta::default() };
    let mut budget = NESTED_MAX;
    archive_meta(&mut zip, 0, &mut budget)
}

fn archive_meta<R: Read + Seek>(zip: &mut zip::ZipArchive<R>, depth: usize, budget: &mut usize) -> Meta {
    let mut meta = Meta::default();
    let mut icons: Vec<String> = Vec::new();

    if let Some(json) = read_entry(zip, "fabric.mod.json", ENTRY_LIMIT).and_then(|b| parse_json(&b)) {
        fabric_meta(&json, &mut meta, &mut icons);
    }
    if let Some(json) = read_entry(zip, "quilt.mod.json", ENTRY_LIMIT).and_then(|b| parse_json(&b)) {
        quilt_meta(&json, &mut meta, &mut icons);
    }
    let mut jar_version: Option<Option<String>> = None;
    for (file, label) in [("META-INF/neoforge.mods.toml", "neoforge"), ("META-INF/mods.toml", "forge")] {
        if let Some(bytes) = read_entry(zip, file, ENTRY_LIMIT) {
            let text = String::from_utf8_lossy(util::strip_bom(&bytes)).into_owned();
            // Мод Fabric, которому Connector дописал mods.toml-заглушку (`[properties] "connector:placeholder" = true`
            // + зависимость connectormod): это не описание Forge (корпус §14, Antique Atlas и Surveyor в Maledictom).
            if meta.loaders.iter().any(|l| l == "fabric" || l == "quilt") && connector_placeholder(&text) {
                continue;
            }
            let version = jar_version.get_or_insert_with(|| manifest_version(zip)).clone();
            forge_meta(&text, label, version.as_deref(), &mut meta, &mut icons);
        }
    }
    if let Some(bytes) = read_entry(zip, "mcmod.info", ENTRY_LIMIT) {
        if meta.ids.is_empty() {
            mcmod_meta(&bytes, &mut meta, &mut icons);
        } else {
            // EntityCulling 1.6.3 и подобные: для 1.12.2 — mcmod.info, для новых — mods.toml (корпус «Сборок»).
            let mut legacy = Meta::default();
            mcmod_meta(&bytes, &mut legacy, &mut Vec::new());
            if !legacy.ids.is_empty() {
                meta.mcmod = Some(Box::new(legacy));
            }
        }
    }
    meta.locator = zip.file_names().any(|n| {
        n.strip_prefix("META-INF/services/").is_some_and(|svc| {
            ["IModLocator", "IModFileCandidateLocator", "IDependencyLocator"].iter().any(|s| svc.ends_with(&format!(".locating.{s}")))
        })
    });
    meta.fml_library = manifest_value(zip, "FMLModType").is_some_and(|t| t.eq_ignore_ascii_case("LIBRARY") || t.eq_ignore_ascii_case("GAMELIBRARY"));
    if manifest_value(zip, "Automatic-Module-Name").as_deref() == Some("org.sinytra.connector") {
        meta.bridge = Some("connector".into());
    }
    // Версии из описаний самого jar — вложенные jar их не перекрывают.
    let own_versions = meta.versions.clone();

    if depth == 0 {
        for path in icons {
            let path = path.trim_start_matches(['/', '.']).trim_start_matches('/').to_string();
            if let Some(icon) = read_entry(zip, &path, ICON_LIMIT).and_then(|b| png_data_url(&b)) {
                meta.icon = Some(icon);
                break;
            }
        }
    }

    if depth < NESTED_DEPTH {
        let nested: Vec<String> = zip
            .file_names()
            .filter(|n| {
                (n.starts_with("META-INF/jars/") || n.starts_with("META-INF/jarjar/"))
                    && n.to_ascii_lowercase().ends_with(".jar")
            })
            .map(str::to_string)
            .collect();
        let mut first_mod: Option<Meta> = None;
        let mut bridge_mod: Option<Meta> = None;
        for name in nested {
            if *budget == 0 {
                break;
            }
            *budget -= 1;
            let Some(bytes) = read_entry(zip, &name, NESTED_LIMIT) else { continue };
            let Ok(mut inner) = zip::ZipArchive::new(Cursor::new(bytes)) else { continue };
            let inner = archive_meta(&mut inner, depth + 1, budget);
            if first_mod.is_none() && !inner.ids.is_empty() && !inner.loaders.is_empty() {
                first_mod = Some(inner.clone());
            }
            if bridge_mod.is_none() && inner.ids.iter().any(|i| is_bridge_id(i).is_some()) {
                bridge_mod = Some(inner.clone());
            }
            if let Some(v) = &inner.version {
                for id in &inner.ids {
                    meta.versions.entry(id.clone()).or_insert_with(|| v.clone());
                }
            }
            for (id, v) in inner.versions {
                meta.versions.entry(id).or_insert(v);
            }
            for id in inner.ids.into_iter().chain(inner.provides) {
                push_unique(&mut meta.provides, id);
            }
        }
        // Наверху описания нет, а внутри есть мод (так устроен Sinytra Connector) — jar и есть этот мод.
        if meta.ids.is_empty() {
            // Sinytra Connector (Forge): вложенный connectormod может лежать не первым.
            if let Some(inner) = bridge_mod.or(first_mod) {
                meta.ids = inner.ids;
                meta.name = meta.name.take().or(inner.name);
                meta.version = meta.version.take().or(inner.version);
                meta.by_loader = inner.by_loader;
                meta.loaders = inner.loaders;
                meta.deps = inner.deps;
                meta.breaks = inner.breaks;
                meta.mod_loader = inner.mod_loader;
                meta.loader_version = inner.loader_version;
                meta.bridge = meta.bridge.take().or(inner.bridge);
            }
        }
    }

    let own = meta.ids.clone();
    meta.provides.retain(|p| !own.contains(p));
    for id in &own {
        match own_versions.get(id) {
            Some(v) => {
                meta.versions.insert(id.clone(), v.clone());
            }
            None => {
                meta.versions.remove(id);
            }
        }
    }
    if meta.bridge.is_none() {
        meta.bridge = own.iter().find_map(|i| is_bridge_id(i)).map(str::to_string);
    }
    meta
}

fn connector_placeholder(text: &str) -> bool {
    match toml::from_str::<toml::Table>(text) {
        Ok(table) => table.get("properties").and_then(|p| p.get("connector:placeholder")).and_then(|v| v.as_bool()) == Some(true),
        Err(_) => text.lines().any(|l| {
            let l: String = l.chars().filter(|c| !c.is_whitespace()).collect();
            l.starts_with("\"connector:placeholder\"=true")
        }),
    }
}

/// modId мостов: Sinytra Connector (NeoForge 2.x — «connector», Forge 1.0.0-beta.4x — «connectormod») и Kilt.
fn is_bridge_id(id: &str) -> Option<&'static str> {
    match id {
        "connector" | "connectormod" => Some("connector"),
        "kilt" => Some("kilt"),
        _ => None,
    }
}

fn read_entry<R: Read + Seek>(zip: &mut zip::ZipArchive<R>, name: &str, limit: u64) -> Option<Vec<u8>> {
    let file = zip.by_name(name).ok()?;
    if file.size() > limit || file.is_dir() {
        return None;
    }
    let mut bytes = Vec::with_capacity(file.size() as usize);
    file.take(limit + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= limit).then_some(bytes)
}

fn parse_json(bytes: &[u8]) -> Option<Value> {
    let bytes = util::strip_bom(bytes);
    serde_json::from_slice(bytes).ok().or_else(|| {
        // Бывают управляющие символы (табуляции, переводы строк) внутри строк — уберём их.
        let text: String = String::from_utf8_lossy(bytes).chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        serde_json::from_str(&text).ok()
    })
}

fn clean_id(id: &str) -> Option<String> {
    // Quilt допускает «maven.group:modid» — берём только modid.
    let id = id.rsplit(':').next().unwrap_or(id).trim().to_ascii_lowercase();
    let ok = !id.is_empty()
        && id.len() <= 64
        && !id.contains("${")
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b));
    ok.then_some(id)
}

fn clean_value(value: Option<&str>, max: usize) -> Option<String> {
    let value = util::clean_text(value?, max).replace('\n', " ");
    (!value.is_empty() && !value.contains("${")).then_some(value)
}

fn push_unique(list: &mut Vec<String>, value: String) {
    if !list.contains(&value) {
        list.push(value);
    }
}

fn add_loader(meta: &mut Meta, loader: &str) {
    push_unique(&mut meta.loaders, loader.to_string());
}

fn add_id(meta: &mut Meta, id: Option<&str>) {
    if let Some(id) = id.and_then(clean_id) {
        push_unique(&mut meta.ids, id);
    }
}

fn add_deps(meta: &mut Meta, loader: &str, ids: Vec<String>) {
    if let Some(d) = meta.deps.iter_mut().find(|d| d.loader == loader) {
        for id in ids {
            push_unique(&mut d.ids, id);
        }
    } else {
        meta.deps.push(Deps { loader: loader.to_string(), ids, reqs: Vec::new() });
    }
}

/// Требования с диапазонами (включая minecraft/java/загрузчик). Список id для интерфейса — без встроенных.
fn add_reqs(meta: &mut Meta, loader: &str, reqs: Vec<Req>) {
    let ids: Vec<String> = reqs.iter().map(|r| r.id.clone()).filter(|id| !is_builtin(id)).collect();
    add_deps(meta, loader, ids);
    if let Some(d) = meta.deps.iter_mut().find(|d| d.loader == loader) {
        for r in reqs {
            if !d.reqs.iter().any(|x| x.id == r.id) {
                d.reqs.push(r);
            }
        }
    }
}

/// Строка или массив строк (предикаты версий).
fn string_list(value: &Value) -> Vec<String> {
    match value {
        Value::String(s) => vec![s.clone()],
        Value::Array(a) => a.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        _ => Vec::new(),
    }
}

fn icon_paths(value: Option<&Value>, icons: &mut Vec<String>) {
    match value {
        Some(Value::String(s)) => icons.push(s.clone()),
        Some(Value::Object(map)) => {
            // {"16": "...", "128": "..."} — сначала крупные, PNG > 64 КБ отпадут сами.
            let mut sized: Vec<(u32, &str)> = map
                .iter()
                .filter_map(|(k, v)| Some((k.parse().unwrap_or(0), v.as_str()?)))
                .collect();
            sized.sort_by_key(|s| std::cmp::Reverse(s.0));
            icons.extend(sized.into_iter().map(|(_, p)| p.to_string()));
        }
        _ => {}
    }
}

fn fabric_meta(json: &Value, meta: &mut Meta, icons: &mut Vec<String>) {
    add_loader(meta, "fabric");
    add_id(meta, json.get("id").and_then(Value::as_str));
    meta.name = meta.name.take().or_else(|| clean_value(json.get("name").and_then(Value::as_str), 120));
    if let Some(v) = clean_value(json.get("version").and_then(Value::as_str), 64) {
        meta.by_loader.insert("fabric".into(), v);
    }
    meta.version = meta.version.take().or_else(|| clean_value(json.get("version").and_then(Value::as_str), 64));
    if let Some(list) = json.get("provides").and_then(Value::as_array) {
        for id in list.iter().filter_map(Value::as_str).filter_map(clean_id) {
            push_unique(&mut meta.provides, id);
        }
    }
    if let (Some(version), list) = (meta.by_loader.get("fabric").cloned(), meta.provides.clone()) {
        for id in list {
            meta.versions.entry(id).or_insert_with(|| version.clone());
        }
    }
    let mut reqs = Vec::new();
    // schemaVersion 0 называл это «requires». Значение — предикат или массив предикатов («любой из»).
    for key in ["depends", "requires"] {
        if let Some(map) = json.get(key).and_then(Value::as_object) {
            for (k, v) in map {
                if let Some(id) = clean_id(k) {
                    reqs.push(Req { id, ranges: string_list(v), maven: false });
                }
            }
        }
    }
    add_reqs(meta, "fabric", reqs);
    for (key, soft) in [("breaks", false), ("conflicts", true)] {
        if let Some(map) = json.get(key).and_then(Value::as_object) {
            for (id, v) in map {
                if let Some(id) = clean_id(id) {
                    let ranges = string_list(v);
                    meta.breaks.push(Break { id, ranges, maven: false, soft });
                }
            }
        }
    }
    icon_paths(json.get("icon"), icons);
}

/// Quilt `versions`: строка, массив («любой из»), `{any: […]}` или `{all: […]}`. «Все сразу» из нескольких
/// условий списком «любой из» не выразить — берём, только если условие одно, иначе не проверяем (любая версия).
fn quilt_versions(value: &Value) -> Vec<String> {
    match value {
        Value::Object(o) => match (o.get("any"), o.get("all")) {
            (Some(any), _) => any.as_array().into_iter().flatten().flat_map(quilt_versions).collect(),
            (None, Some(Value::Array(all))) if all.len() == 1 => quilt_versions(&all[0]),
            _ => Vec::new(),
        },
        other => string_list(other),
    }
}

fn quilt_meta(json: &Value, meta: &mut Meta, icons: &mut Vec<String>) {
    let Some(ql) = json.get("quilt_loader") else { return };
    add_loader(meta, "quilt");
    add_id(meta, ql.get("id").and_then(Value::as_str));
    let md = ql.get("metadata");
    meta.name = meta.name.take().or_else(|| clean_value(md.and_then(|m| m.get("name")).and_then(Value::as_str), 120));
    if let Some(v) = clean_value(ql.get("version").and_then(Value::as_str), 64) {
        meta.by_loader.insert("quilt".into(), v);
    }
    meta.version = meta.version.take().or_else(|| clean_value(ql.get("version").and_then(Value::as_str), 64));
    let id_of = |v: &Value| -> Option<String> {
        match v {
            Value::String(s) => clean_id(s),
            Value::Object(o) => clean_id(o.get("id")?.as_str()?),
            _ => None,
        }
    };
    if let Some(list) = ql.get("provides").and_then(Value::as_array) {
        for id in list.iter().filter_map(id_of) {
            push_unique(&mut meta.provides, id);
        }
    }
    let mut reqs = Vec::new();
    for dep in ql.get("depends").and_then(Value::as_array).into_iter().flatten() {
        // Вложенный массив — «любой из»: такое не выразить списком обязательных, пропускаем.
        let optional = dep.get("optional").and_then(Value::as_bool).unwrap_or(false) || dep.get("unless").is_some();
        if !optional {
            if let Some(id) = id_of(dep) {
                // versions: строка, массив («любой из») или объект {any/all} — последний не разбираем (любая версия).
                let ranges = dep.get("versions").map(quilt_versions).unwrap_or_default();
                reqs.push(Req { id, ranges, maven: false });
            }
        }
    }
    add_reqs(meta, "quilt", reqs);
    for b in ql.get("breaks").and_then(Value::as_array).into_iter().flatten() {
        if let Some(id) = id_of(b) {
            let ranges = b.get("versions").map(quilt_versions).unwrap_or_default();
            meta.breaks.push(Break { id, ranges, maven: false, soft: false });
        }
    }
    icon_paths(md.and_then(|m| m.get("icon")), icons);
}

fn manifest_version<R: Read + Seek>(zip: &mut zip::ZipArchive<R>) -> Option<String> {
    manifest_value(zip, "Implementation-Version")
}

/// Значение из главной секции MANIFEST.MF (до первой пустой строки).
fn manifest_value<R: Read + Seek>(zip: &mut zip::ZipArchive<R>, key: &str) -> Option<String> {
    let bytes = read_entry(zip, "META-INF/MANIFEST.MF", ENTRY_LIMIT)?;
    let text = String::from_utf8_lossy(&bytes);
    text.lines().take_while(|l| !l.trim().is_empty()).find_map(|line| {
        let (k, v) = line.split_once(':')?;
        k.trim().eq_ignore_ascii_case(key).then(|| v.trim().to_string()).filter(|v| !v.is_empty())
    })
}

fn forge_meta(text: &str, label: &str, jar_version: Option<&str>, meta: &mut Meta, icons: &mut Vec<String>) {
    let version_of = |v: Option<&str>| -> Option<String> {
        let v = v?.trim();
        let v = if v.contains("${file.jarVersion}") { v.replace("${file.jarVersion}", jar_version?) } else { v.to_string() };
        clean_value(Some(&v), 64)
    };
    let Ok(table) = toml::from_str::<toml::Table>(text) else {
        // Битый TOML: хотя бы modId/displayName/version из секций [[mods]] построчно.
        forge_fallback(text, label, meta, &version_of);
        return;
    };
    let mut ids_here = Vec::new();
    for m in table.get("mods").and_then(|v| v.as_array()).into_iter().flatten() {
        let Some(id) = m.get("modId").and_then(|v| v.as_str()).and_then(clean_id) else { continue };
        push_unique(&mut meta.ids, id.clone());
        let version = version_of(m.get("version").and_then(|v| v.as_str()));
        if ids_here.is_empty() {
            if let Some(v) = &version {
                meta.by_loader.insert(label.to_string(), v.clone());
            }
        } else if let Some(v) = &version {
            // Второй и следующие [[mods]] (Embeddium 1.19.2: embeddium 0.3.18.1 и rubidium 0.6.x) — версия своя.
            meta.versions.insert(id.clone(), v.clone());
        }
        ids_here.push(id);
        if meta.name.is_none() {
            meta.name = clean_value(m.get("displayName").and_then(|v| v.as_str()), 120);
        }
        if meta.version.is_none() {
            meta.version = version;
        }
        if let Some(logo) = m.get("logoFile").and_then(|v| v.as_str()) {
            icons.push(logo.to_string());
        }
    }
    if let Some(logo) = table.get("logoFile").and_then(|v| v.as_str()) {
        icons.push(logo.to_string());
    }
    if meta.mod_loader.is_none() {
        meta.mod_loader = table.get("modLoader").and_then(|v| v.as_str()).map(|s| s.trim().to_ascii_lowercase());
        meta.loader_version = table.get("loaderVersion").and_then(|v| v.as_str()).map(|s| s.trim().to_string());
    }

    // Загрузчик определяется ИМЕНЕМ файла, а не зависимостями: META-INF/mods.toml читают Forge и NeoForge до 1.20.4,
    // META-INF/neoforge.mods.toml — NeoForge 20.5+. Необязательная зависимость на neoforge у мультизагрузочных
    // jar (Terralith, Packet Fixer) не делает mods.toml «нефорджевым».
    let mut reqs: Vec<Req> = Vec::new();
    if let Some(groups) = table.get("dependencies").and_then(|v| v.as_table()) {
        // FML читает только [[dependencies.<modId>]] объявленных модов: блок шаблона MDK
        // (dependencies.examplemod при modId="regen_controll") загрузчик пропускает целиком.
        for (group, list) in groups {
            if !clean_id(group).is_some_and(|g| ids_here.contains(&g)) {
                continue;
            }
            for dep in list.as_array().into_iter().flatten() {
                let Some(id) = dep.get("modId").and_then(|v| v.as_str()).and_then(clean_id) else { continue };
                let kind = dep.get("type").and_then(|v| v.as_str()).map(str::to_ascii_lowercase);
                let side = dep.get("side").and_then(|v| v.as_str()).unwrap_or("BOTH");
                if kind.as_deref() == Some("incompatible") {
                    let range = dep.get("versionRange").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    meta.breaks.push(Break { id, ranges: vec![range], maven: true, soft: false });
                    continue;
                }
                let required = match (&kind, dep.get("mandatory").and_then(|v| v.as_bool())) {
                    (Some(k), _) => k == "required",
                    (None, Some(m)) => m,
                    // У NeoForge тип по умолчанию — required; старый Forge без mandatory такой файл не примет.
                    (None, None) => label == "neoforge",
                };
                if required && !side.eq_ignore_ascii_case("SERVER") && !ids_here.contains(&id) {
                    let range = dep.get("versionRange").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                    reqs.push(Req { id, ranges: if range.is_empty() { Vec::new() } else { vec![range] }, maven: true });
                }
            }
        }
    }
    if !ids_here.is_empty() || !reqs.is_empty() {
        add_loader(meta, label);
        add_reqs(meta, label, reqs);
    }
}

/// Зависимость из битого mods.toml, собранная построчно: (modId, type, mandatory, versionRange, side).
type TomlDep = (Option<String>, Option<String>, Option<bool>, String, String);

fn forge_fallback(text: &str, label: &str, meta: &mut Meta, version_of: &dyn Fn(Option<&str>) -> Option<String>) {
    let mut section = String::new();
    let mut found = false;
    // Текущая зависимость в секции [[dependencies.x]]: (id, тип, mandatory, versionRange, side).
    let mut dep: Option<TomlDep> = None;
    let mut reqs = Vec::new();
    let finish = |dep: &mut Option<TomlDep>, reqs: &mut Vec<Req>| {
        if let Some((Some(id), kind, mandatory, range, side)) = dep.take() {
            let required = match (kind.as_deref(), mandatory) {
                (Some(k), _) => k == "required",
                (None, Some(m)) => m,
                (None, None) => label == "neoforge",
            };
            if required && !side.eq_ignore_ascii_case("SERVER") {
                reqs.push(Req { id, ranges: if range.is_empty() { Vec::new() } else { vec![range] }, maven: true });
            }
        }
    };
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            finish(&mut dep, &mut reqs);
            section = line.trim_matches(['[', ']', ' ']).to_string();
            if let Some(group) = section.strip_prefix("dependencies.") {
                if clean_id(group).is_some_and(|g| meta.ids.contains(&g)) {
                    dep = Some((None, None, None, String::new(), "BOTH".into()));
                }
            }
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let value = value.split(" #").next().unwrap_or(value).trim().trim_matches(['"', '\'']);
        if section.is_empty() {
            match key.trim() {
                "modLoader" if meta.mod_loader.is_none() => meta.mod_loader = Some(value.to_ascii_lowercase()),
                "loaderVersion" if meta.loader_version.is_none() => meta.loader_version = Some(value.to_string()),
                _ => {}
            }
            continue;
        }
        if let Some(d) = dep.as_mut() {
            match key.trim() {
                "modId" => d.0 = clean_id(value),
                "type" => d.1 = Some(value.to_ascii_lowercase()),
                "mandatory" => d.2 = Some(value == "true"),
                "versionRange" => d.3 = value.to_string(),
                "side" => d.4 = value.to_string(),
                _ => {}
            }
            continue;
        }
        if section != "mods" {
            continue;
        }
        match key.trim() {
            "modId" => {
                if let Some(id) = clean_id(value) {
                    push_unique(&mut meta.ids, id);
                    found = true;
                }
            }
            "displayName" if meta.name.is_none() => meta.name = clean_value(Some(value), 120),
            "version" if !meta.by_loader.contains_key(label) => {
                if let Some(v) = version_of(Some(value)) {
                    meta.by_loader.insert(label.to_string(), v.clone());
                    meta.version.get_or_insert(v);
                }
            }
            _ => {}
        }
    }
    finish(&mut dep, &mut reqs);
    if found {
        add_loader(meta, label);
        let own = meta.ids.clone();
        reqs.retain(|r| !own.contains(&r.id));
        add_reqs(meta, label, reqs);
    }
}

fn mcmod_meta(bytes: &[u8], meta: &mut Meta, icons: &mut Vec<String>) {
    let list = match parse_json(bytes) {
        Some(Value::Array(a)) => a,
        Some(Value::Object(o)) => o.get("modList").and_then(Value::as_array).cloned().unwrap_or_default(),
        _ => {
            // Битый JSON: ищем «"modid": "x"» вручную.
            let text = String::from_utf8_lossy(bytes);
            let mut rest = text.as_ref();
            while let Some(i) = rest.find("\"modid\"") {
                rest = &rest[i + 7..];
                let after = rest.trim_start().strip_prefix(':').map(str::trim_start);
                if let Some(value) = after.and_then(|a| a.strip_prefix('"')).and_then(|a| a.split('"').next()) {
                    add_id(meta, Some(value));
                }
            }
            if !meta.ids.is_empty() {
                add_loader(meta, "forge");
            }
            return;
        }
    };
    meta.legacy = true;
    let mut reqs = Vec::new();
    for m in &list {
        if meta.mc_hint.is_none() {
            meta.mc_hint = clean_value(m.get("mcversion").and_then(Value::as_str), 20);
        }
        for key in ["requiredMods", "dependencies"] {
            for dep in m.get(key).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                // «Forge@[14.23,)», «baubles», «required-after:x»
                let dep = dep.rsplit(':').next().unwrap_or(dep);
                let (id, range) = dep.split_once('@').unwrap_or((dep, ""));
                if let Some(id) = clean_id(id) {
                    if key == "requiredMods" || dep.starts_with("required") {
                        reqs.push(Req { id, ranges: if range.is_empty() { Vec::new() } else { vec![range.to_string()] }, maven: true });
                    }
                }
            }
        }
        add_id(meta, m.get("modid").and_then(Value::as_str));
        if meta.name.is_none() {
            meta.name = clean_value(m.get("name").and_then(Value::as_str), 120);
        }
        if meta.version.is_none() {
            meta.version = clean_value(m.get("version").and_then(Value::as_str), 64);
        }
        if let Some(logo) = m.get("logoFile").and_then(Value::as_str).filter(|s| !s.is_empty()) {
            icons.push(logo.to_string());
        }
    }
    if !meta.ids.is_empty() {
        add_loader(meta, "forge");
        let own = meta.ids.clone();
        reqs.retain(|r| !own.contains(&r.id));
        add_reqs(meta, "forge", reqs);
    }
}

/// Метаданные пака-архива: иконка `pack.png` у ресурспаков.
fn zip_pack_meta(path: &Path, kind: ContentKind) -> Meta {
    let mut meta = Meta::default();
    if kind == ContentKind::Resourcepacks {
        if let Ok(mut zip) = fs::File::open(path).map_err(|_| ()).and_then(|f| zip::ZipArchive::new(f).map_err(|_| ())) {
            meta.icon = read_entry(&mut zip, "pack.png", ICON_LIMIT).and_then(|b| png_data_url(&b));
        }
    }
    meta
}

fn folder_pack_meta(path: &Path, kind: ContentKind) -> Meta {
    let mut meta = Meta::default();
    if kind == ContentKind::Resourcepacks {
        let png = path.join("pack.png");
        if util::real_file(&png) {
            meta.icon = util::read_limited(&png, ICON_LIMIT).ok().flatten().and_then(|b| png_data_url(&b));
        }
    }
    meta
}

pub(crate) fn png_data_url(bytes: &[u8]) -> Option<String> {
    let png = bytes.len() as u64 <= ICON_LIMIT && bytes.starts_with(b"\x89PNG\r\n\x1a\n");
    png.then(|| format!("data:image/png;base64,{}", base64(bytes)))
}

fn base64(bytes: &[u8]) -> String {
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
// Диапазоны версий (только для breaks/incompatible: при сомнении — «не знаем», без ложных конфликтов)
// ---------------------------------------------------------------------------------------------

fn fabric_any(pred: &str) -> bool {
    matches!(pred.trim(), "" | "*" | "x" | "X")
}

/// Предикат Fabric: `>=1.2 <2`, `~1.2`, `^1.2.3`, `1.20.x`, `=1.0`. `None` — не разобрали.
fn fabric_matches(pred: &str, version: &str) -> Option<bool> {
    crate::compat::fabric_ok(&[pred.to_string()], version)
}

fn maven_any(range: &str) -> bool {
    let r = range.trim();
    r.is_empty() || r == "*" || !(r.starts_with('[') || r.starts_with('('))
}

/// Диапазон Maven: `[1.0,2.0)`, `[1.0,)`, `(,1.0]`, несколько через запятую. `None` — не разобрали.
fn maven_matches(range: &str, version: &str) -> Option<bool> {
    crate::compat::maven_ok(range, version)
}

// ---------------------------------------------------------------------------------------------
// Файловые помощники
// ---------------------------------------------------------------------------------------------

fn strip_disabled(name: &str) -> Option<&str> {
    let cut = name.len().checked_sub(DISABLED.len())?;
    (name.is_char_boundary(cut) && name[cut..].eq_ignore_ascii_case(DISABLED)).then(|| &name[..cut])
}

fn checked_name(file: &str) -> Res<String> {
    let file = file.trim();
    let base = strip_disabled(file).unwrap_or(file);
    if !util::valid_file_name(file) || !util::valid_file_name(base) || base.starts_with('.') {
        return Err("Недопустимое имя файла.".into());
    }
    Ok(base.to_string())
}

fn content_folder(dir: &Path, kind: ContentKind) -> Res<PathBuf> {
    let folder = dir.join(kind.folder());
    match fs::symlink_metadata(&folder) {
        Ok(m) if util::is_link(&m) => {
            Err(format!("Папка {} — это ссылка на другое место, лаунчер её не трогает.", kind.folder()))
        }
        Ok(m) if m.is_dir() => Ok(folder),
        Ok(_) => Err(format!("{} — не папка.", kind.folder())),
        Err(_) => Err(format!("В сборке нет папки {}.", kind.folder())),
    }
}

/// Есть ли файл или папка; ссылки — ошибка (их не трогаем).
fn present(path: &Path) -> Res<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) if util::is_link(&m) => Err(format!(
            "«{}» — это ссылка, лаунчер её не трогает.",
            path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
        )),
        Ok(_) => Ok(true),
        Err(_) => Ok(false),
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn validate_archive(path: &Path, name: &str, kind: ContentKind) -> Res<()> {
    let broken = || format!("«{name}» — повреждённый архив, его не получится загрузить.");
    let file = fs::File::open(path).map_err(|e| format!("Не удалось открыть «{name}» ({e})."))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| broken())?;
    match kind {
        ContentKind::Mods => {
            const META: [&str; 5] =
                ["fabric.mod.json", "quilt.mod.json", "META-INF/neoforge.mods.toml", "META-INF/mods.toml", "mcmod.info"];
            if !META.iter().any(|m| zip.by_name(m).is_ok()) {
                return Err(format!(
                    "«{name}» не похож на мод: внутри нет описания (fabric.mod.json, mods.toml и т. п.). \
                     Возможно, это библиотека или плагин для сервера."
                ));
            }
        }
        ContentKind::Resourcepacks => {
            if zip.by_name("pack.mcmeta").is_err() {
                return Err(format!("«{name}» не похож на ресурспак: в корне архива нет pack.mcmeta."));
            }
        }
        ContentKind::Shaderpacks => {
            if !zip.file_names().any(|n| n.starts_with("shaders/")) {
                return Err(format!("«{name}» не похож на шейдерпак: в корне архива нет папки shaders."));
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Тесты
// ---------------------------------------------------------------------------------------------

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    pub fn jar(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in entries {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    pub fn fabric_jar(id: &str, name: &str, version: &str, depends: &[&str], extra: &str) -> Vec<u8> {
        let deps: Vec<String> = depends.iter().map(|d| format!("\"{d}\": \"*\"")).collect();
        let json = format!(
            r#"{{"schemaVersion":1,"id":"{id}","version":"{version}","name":"{name}","depends":{{"fabricloader":">=0.14","minecraft":"1.20.1",{}}}{extra}}}"#,
            deps.join(",")
        );
        let json = json.replace(",}", "}");
        jar(&[("fabric.mod.json", json.as_bytes())])
    }

    fn write(dir: &Path, rel: &str, bytes: &[u8]) {
        let path = dir.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

    fn info(mc: &str, loader: &str, lv: &str, java: u32) -> PackInfo {
        PackInfo { minecraft: mc.into(), loader: loader.into(), loader_version: lv.into(), java_major: java }
    }

    fn toml_jar(file: &str, text: &str) -> Vec<u8> {
        jar(&[(file, text.as_bytes())])
    }

    fn kinds(issues: &[Issue]) -> Vec<(String, String)> {
        issues.iter().map(|i| (i.severity.clone(), i.kind.clone())).collect()
    }

    #[test]
    fn create6_with_sodium05_is_fatal_and_sodium06_is_fine() {
        // 30.11, обращение №5 (Roman4ik): «Строительство, Уют и ферма» — Create 6 и Sodium 0.5.11, вылет при входе в мир
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        write(d, "mods/create.jar", &fabric_jar("create", "Create", "6.0.8.0+build.1744-mc1.20.1", &[], ""));
        write(d, "mods/sodium.jar", &fabric_jar("sodium", "Sodium", "0.5.11+mc1.20.1", &[], ""));
        let issues = verify(d, &info("1.20.1", "fabric", "0.16.10", 17)).unwrap();
        let hit = issues.iter().find(|i| i.kind == "known-conflict").expect("Create 6 + Sodium 0.5 — несовместимы");
        assert_eq!(hit.severity, "fatal");
        assert!(hit.detail.contains("Sodium 0.5.11"), "{}", hit.detail);
        // Новое имя файла: кэш разбора jar ключуется путём, размером и временем, а версии 0.5.11/0.6.13 одной длины.
        fs::remove_file(d.join("mods/sodium.jar")).unwrap();
        write(d, "mods/sodium-06.jar", &fabric_jar("sodium", "Sodium", "0.6.13+mc1.20.1", &[], ""));
        assert!(!verify(d, &info("1.20.1", "fabric", "0.16.10", 17)).unwrap().iter().any(|i| i.kind == "known-conflict"), "Sodium 0.6 — можно");
        fs::remove_file(d.join("mods/create.jar")).unwrap();
        fs::remove_file(d.join("mods/sodium-06.jar")).unwrap();
        write(d, "mods/create-05.jar", &fabric_jar("create", "Create", "0.5.1-j-build.1631+mc1.20.1", &[], ""));
        write(d, "mods/sodium-05.jar", &fabric_jar("sodium", "Sodium", "0.5.11+mc1.20.1", &[], ""));
        assert!(!verify(d, &info("1.20.1", "fabric", "0.16.10", 17)).unwrap().iter().any(|i| i.kind == "known-conflict"), "старый Create 0.5 с Sodium 0.5 — можно");
    }

    #[test]
    fn verify_vaultpatcher_on_neoforge_21_1_is_fatal() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        // Настоящий случай из сборки «All of Aeronautics» (packs/audit.json).
        let toml = r#"modLoader="javafml"
loaderVersion="[1,)"
license="MIT"
[[mods]]
modId="vaultpatcher"
version="1.5.3-fix"
displayName="VaultPatcher"
[[dependencies.vaultpatcher]]
modId="neoforge"
type="required"
versionRange="[21.9.0,)"
side="BOTH"
[[dependencies.vaultpatcher]]
modId="minecraft"
type="required"
versionRange="[1.21.9,)"
side="BOTH"
"#;
        write(d, "mods/vaultpatcher-all-1.5.3-fix.jar", &toml_jar("META-INF/neoforge.mods.toml", toml));
        let ok = r#"modLoader="javafml"
loaderVersion="[1,)"
[[mods]]
modId="goodmod"
version="1.0"
[[dependencies.goodmod]]
modId="neoforge"
type="required"
versionRange="[21.0.100,)"
[[dependencies.goodmod]]
modId="minecraft"
type="required"
versionRange="[1.21,1.21.1)"
"#;
        // [1.21,1.21.1) не включает 1.21.1, но VersionSupportMatrix FML засчитывает 1.21.
        write(d, "mods/good.jar", &toml_jar("META-INF/neoforge.mods.toml", ok));
        let issues = verify(d, &info("1.21.1", "neoforge", "21.1.248", 21)).unwrap();
        assert_eq!(verdict(&issues), "fatal");
        let k = kinds(&issues);
        assert!(k.contains(&("fatal".into(), "wrong-minecraft".into())), "{issues:?}");
        assert!(k.contains(&("fatal".into(), "loader-version".into())), "{issues:?}");
        assert!(issues.iter().all(|i| !i.mods.contains(&"goodmod".to_string())), "{issues:?}");
    }

    #[test]
    fn fml_library_jar_is_not_checked_as_a_mod() {
        // Пак-тест 07.12, All of Aeronautics: VaultPatcher 1.5.3 (MANIFEST FMLModType: LIBRARY) требует в своём
        // neoforge.mods.toml NeoForge 21.9 и Minecraft 1.21.9, но NeoForge этот toml не читает — игра доходит до меню.
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let toml = "modLoader=\"javafml\"\nloaderVersion=\"[1,)\"\n[[mods]]\nmodId=\"vaultpatcher\"\nversion=\"1.5.3-fix\"\n[[dependencies.vaultpatcher]]\nmodId=\"neoforge\"\ntype=\"required\"\nversionRange=\"[21.9.0,)\"\n[[dependencies.vaultpatcher]]\nmodId=\"minecraft\"\ntype=\"required\"\nversionRange=\"[1.21.9,)\"\n";
        let manifest = "Manifest-Version: 1.0\r\nFMLModType: LIBRARY\r\n\r\n";
        write(d, "mods/vaultpatcher-all-1.5.3-fix.jar", &jar(&[("META-INF/MANIFEST.MF", manifest.as_bytes()), ("META-INF/neoforge.mods.toml", toml.as_bytes())]));
        let issues = verify(d, &info("1.21.1", "neoforge", "21.1.248", 21)).unwrap();
        assert!(issues.iter().all(|i| i.severity != "fatal" && i.kind != "wrong-minecraft" && i.kind != "loader-version"), "{issues:?}");
        // Без пометки LIBRARY — по-прежнему «не запустится».
        write(d, "mods/vaultpatcher-all-1.5.3-fix.jar", &toml_jar("META-INF/neoforge.mods.toml", toml));
        assert_eq!(verdict(&verify(d, &info("1.21.1", "neoforge", "21.1.248", 21)).unwrap()), "fatal");
    }

    #[test]
    fn big_nested_mod_is_still_read() {
        // Пак-тест 07.12: create-aeronautics-bundled несёт сам мод aeronautics вложенным jar на 25 МБ —
        // при пределе 16 МБ он пропускался, и проверка писала «нет мода aeronautics».
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let inner_toml = "modLoader=\"javafml\"\nloaderVersion=\"[1,)\"\n[[mods]]\nmodId=\"aeronautics\"\nversion=\"1.3.2\"\n";
        let filler = vec![7u8; 20 * 1024 * 1024];
        let inner = jar(&[("META-INF/neoforge.mods.toml", inner_toml.as_bytes()), ("assets/big.bin", filler.as_slice())]);
        let outer_toml = "modLoader=\"javafml\"\nloaderVersion=\"[1,)\"\n[[mods]]\nmodId=\"aeronautics_bundled\"\nversion=\"1.3.2\"\n";
        write(d, "mods/create-aeronautics-bundled.jar", &jar(&[("META-INF/neoforge.mods.toml", outer_toml.as_bytes()), ("META-INF/jarjar/aeronautics.jar", inner.as_slice())]));
        let addon = "modLoader=\"javafml\"\nloaderVersion=\"[1,)\"\n[[mods]]\nmodId=\"addon\"\nversion=\"1.0\"\n[[dependencies.addon]]\nmodId=\"aeronautics\"\ntype=\"required\"\nversionRange=\"[1.3,)\"\n";
        write(d, "mods/addon.jar", &toml_jar("META-INF/neoforge.mods.toml", addon));
        let issues = verify(d, &info("1.21.1", "neoforge", "21.1.248", 21)).unwrap();
        assert!(issues.iter().all(|i| i.kind != "missing-dependency"), "{issues:?}");
    }

    #[test]
    fn verify_maledictom_with_ffapi_is_compatible() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        // Forge 1.20.1 + Sinytra Connector + Forgified Fabric API: fabric_api 0.92.2+1.11.12+1.20.1.
        write(d, "mods/connector.jar", &toml_jar("META-INF/mods.toml", "modLoader=\"javafml\"\nloaderVersion=\"[47,)\"\n[[mods]]\nmodId=\"connector\"\nversion=\"1.0.0-beta.46\"\n"));
        write(d, "mods/ffapi.jar", &toml_jar("META-INF/mods.toml", "modLoader=\"javafml\"\nloaderVersion=\"[47,)\"\n[[mods]]\nmodId=\"fabric_api\"\nversion=\"0.92.2+1.11.12+1.20.1\"\n"));
        let json = r#"{"schemaVersion":1,"id":"maledictom","version":"1.0","name":"Maledictom","depends":{"fabric_api":">=0.92.2+1.20.1","minecraft":"1.20.1","fabricloader":">=0.14"}}"#;
        write(d, "mods/maledictom.jar", &jar(&[("fabric.mod.json", json.as_bytes())]));
        let issues = verify(d, &info("1.20.1", "forge", "47.4.16", 17)).unwrap();
        assert!(issues.iter().all(|i| i.severity != "fatal"), "{issues:?}");
        assert!(!issues.iter().any(|i| i.kind == "dependency-version"), "{issues:?}");
    }

    #[test]
    fn verify_duplicates_versions_loaders_and_java() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        // Curios и cclayer объявляют один modId — fatal; две версии одного мода на Forge — warning.
        write(d, "mods/curios.jar", &toml_jar("META-INF/mods.toml", "[[mods]]\nmodId=\"curios\"\nversion=\"5.14.1\"\ndisplayName=\"Curios API\"\n"));
        write(d, "mods/cclayer.jar", &toml_jar("META-INF/mods.toml", "[[mods]]\nmodId=\"curios\"\nversion=\"1.0\"\ndisplayName=\"CCLayer\"\n"));
        write(d, "mods/holdmyitems-1.0.4.jar", &toml_jar("META-INF/mods.toml", "[[mods]]\nmodId=\"holdmyitems\"\nversion=\"1.0.4\"\ndisplayName=\"Hold My Items\"\n"));
        write(d, "mods/holdmyitems-1.1.0.jar", &toml_jar("META-INF/mods.toml", "[[mods]]\nmodId=\"holdmyitems\"\nversion=\"1.1.0\"\ndisplayName=\"Hold My Items\"\n"));
        // Нужна новая версия Forge.
        write(d, "mods/newforge.jar", &toml_jar("META-INF/mods.toml", "modLoader=\"javafml\"\nloaderVersion=\"[48,)\"\n[[mods]]\nmodId=\"newforge\"\nversion=\"1\"\n"));
        // Kotlin for Forge отсутствует.
        write(d, "mods/kotlinmod.jar", &toml_jar("META-INF/mods.toml", "modLoader=\"kotlinforforge\"\nloaderVersion=\"[4,)\"\n[[mods]]\nmodId=\"kotlinmod\"\nversion=\"1\"\n"));
        // Мод эпохи 1.12.2 и мод Fabric в сборке Forge 1.20.1.
        write(d, "mods/old.jar", &jar(&[("mcmod.info", br#"[{"modid":"oldmod","name":"Old","version":"1.0","mcversion":"1.12.2"}]"#)]));
        write(d, "mods/fab.jar", &fabric_jar("fabonly", "Fab Only", "1.0", &[], ""));
        // Мягкий incompatible «1.2» — предупреждение, не блок.
        write(d, "mods/softinc.jar", &toml_jar("META-INF/mods.toml", "[[mods]]\nmodId=\"softinc\"\nversion=\"1\"\n[[dependencies.softinc]]\nmodId=\"holdmyitems\"\ntype=\"incompatible\"\nversionRange=\"1.2\"\n"));
        let issues = verify(d, &info("1.20.1", "forge", "47.4.16", 17)).unwrap();
        let k = kinds(&issues);
        let has = |sev: &str, kind: &str| k.contains(&(sev.into(), kind.into()));
        // FML оставит новейший файл — дубли на Forge не блокируют запуск.
        assert!(!has("fatal", "duplicate") && has("warning", "duplicate"), "{issues:?}");
        assert!(has("fatal", "loader-version"), "{issues:?}");
        assert!(issues.iter().any(|i| i.kind == "missing-dependency" && i.detail.contains("Kotlin for Forge") && i.severity == "fatal"), "{issues:?}");
        // Мод 1.12.2 и мод Fabric Forge просто не загрузит — это не остановка игры.
        assert!(has("warning", "wrong-minecraft") && !has("fatal", "wrong-minecraft"), "{issues:?}");
        assert!(has("warning", "wrong-loader") && !has("fatal", "wrong-loader"), "{issues:?}");
        assert_eq!(issues.iter().filter(|i| i.kind == "breaks").count(), 1, "{issues:?}");
        assert!(has("warning", "breaks"), "{issues:?}");
        assert!(!issues.iter().any(|i| i.kind == "breaks" && i.severity == "fatal"), "{issues:?}");
        assert_eq!(issues[0].severity, "fatal");
    }

    #[test]
    fn verify_fabric_ranges_java_and_conflicts() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        write(d, "mods/sodium.jar", &fabric_jar("sodium", "Sodium", "0.5.8+mc1.20.1", &[], ""));
        let needy = r#"{"schemaVersion":1,"id":"needy","version":"1.0","name":"Needy","depends":{"sodium":">=0.6","java":">=21","minecraft":"1.20.x","absent":"*"},"conflicts":{"sodium":"*"}}"#;
        write(d, "mods/needy.jar", &jar(&[("fabric.mod.json", needy.as_bytes())]));
        let issues = verify(d, &info("1.20.1", "fabric", "0.16.10", 17)).unwrap();
        let k = kinds(&issues);
        assert!(k.contains(&("fatal".into(), "dependency-version".into())), "{issues:?}");
        assert!(k.contains(&("fatal".into(), "java-version".into())), "{issues:?}");
        assert!(k.contains(&("fatal".into(), "missing-dependency".into())), "{issues:?}");
        assert!(k.contains(&("warning".into(), "conflict".into())), "{issues:?}");
        assert!(!k.contains(&("fatal".into(), "wrong-minecraft".into())), "{issues:?}");
        // Та же сборка на Java 21 без лишних требований — только предупреждение о конфликте.
        fs::remove_file(d.join("mods/needy.jar")).unwrap();
        write(d, "mods/fine.jar", &fabric_jar("fine", "Fine", "1.0", &["sodium"], ""));
        let issues = verify(d, &info("1.20.1", "fabric", "0.16.10", 21)).unwrap();
        assert_eq!(verdict(&issues), "ok", "{issues:?}");
        // Мод требует Fabric Loader новее, чем в сборке.
        let issues = verify(d, &info("1.20.1", "fabric", "0.13.3", 17)).unwrap();
        assert!(kinds(&issues).contains(&("fatal".into(), "loader-version".into())), "{issues:?}");
    }

    #[test]
    fn verify_vanilla_and_unknown_versions() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        write(d, "mods/a.jar", &fabric_jar("a", "A", "1.0", &[], ""));
        let issues = verify(d, &info("1.20.1", "", "", 17)).unwrap();
        assert_eq!(verdict(&issues), "warning");
        // Версия провайдера не разобрана — предупреждение, а не молчаливое «совместимо».
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        write(d, "mods/lib.jar", &toml_jar("META-INF/mods.toml", "[[mods]]\nmodId=\"lib\"\nversion=\"${file.jarVersion}\"\n"));
        write(d, "mods/user.jar", &toml_jar("META-INF/mods.toml", "[[mods]]\nmodId=\"user\"\nversion=\"1\"\n[[dependencies.user]]\nmodId=\"lib\"\nmandatory=true\nversionRange=\"[2.0,)\"\nside=\"BOTH\"\n"));
        let issues = verify(d, &info("1.20.1", "forge", "47.4.16", 17)).unwrap();
        assert_eq!(verdict(&issues), "warning", "{issues:?}");
        assert!(kinds(&issues).contains(&("warning".into(), "unknown-version".into())));
        // Mixinextras не встроен в Forge 1.20.1.
        write(d, "mods/mx.jar", &toml_jar("META-INF/mods.toml", "[[mods]]\nmodId=\"mxuser\"\nversion=\"1\"\n[[dependencies.mxuser]]\nmodId=\"mixinextras\"\nmandatory=true\nversionRange=\"[0.2,)\"\nside=\"BOTH\"\n"));
        let issues = verify(d, &info("1.20.1", "forge", "47.4.16", 17)).unwrap();
        assert!(issues.iter().any(|i| i.kind == "missing-dependency" && i.detail.contains("mixinextras")), "{issues:?}");
        let issues = verify(d, &info("1.20.1", "neoforge", "47.1.106", 17)).unwrap();
        assert!(!issues.iter().any(|i| i.detail.contains("mixinextras")), "{issues:?}");
    }

    #[test]
    fn wave3_connector_wrapper_and_fabric_mods_on_forge() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        // Sinytra Connector: наверху описания нет, мод — во вложенном jar (META-INF/jarjar).
        let inner = toml_jar("META-INF/mods.toml", "modLoader=\"javafml\"\nloaderVersion=\"[47,)\"\n[[mods]]\nmodId=\"connector\"\nversion=\"1.0.0-beta.46+1.20.1\"\ndisplayName=\"Sinytra Connector\"\n");
        write(d, "mods/Connector-1.0.0-beta.46+1.20.1.jar", &jar(&[("META-INF/jarjar/connector-mod.jar", &inner)]));
        // Archers (RPG Series) — мод Fabric, его зависимость в сборке есть только для Fabric через FFAPI.
        let archers = r#"{"schemaVersion":1,"id":"archers","version":"2.0.2+1.20.1","name":"Archers (RPG Series)","depends":{"fabric-api":">=0.89","spell_engine":">=0.13","minecraft":"1.20.1"}}"#;
        write(d, "mods/archers.jar", &jar(&[("fabric.mod.json", archers.as_bytes())]));
        let items = list(d, ContentKind::Mods).unwrap();
        let connector = items.iter().find(|i| i.file.starts_with("Connector")).unwrap();
        assert_eq!(connector.mod_id.as_deref(), Some("connector"));
        let issues = verify(d, &info("1.20.1", "forge", "47.4.1", 17)).unwrap();
        // Ни строки «без описания мода», ни fatal «для другого загрузчика»; недостающее — только предупреждение.
        assert!(!issues.iter().any(|i| i.kind == "no-metadata"), "{issues:?}");
        assert!(issues.iter().all(|i| i.severity != "fatal"), "{issues:?}");
        assert!(issues.iter().any(|i| i.kind == "missing-dependency" && i.severity == "warning"), "{issues:?}");
    }

    #[test]
    fn wave3_legacy_and_multiloader_jars() {
        // 1.12.2: зависимости mcmod.info ненадёжны — максимум предупреждение.
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        write(d, "mods/old.jar", &jar(&[("mcmod.info", br#"[{"modid":"lycanites","name":"Lycanites","version":"2.0","mcversion":"1.12.2","requiredMods":["absentlib"]}]"#)]));
        let issues = verify(d, &info("1.12.2", "forge", "14.23.5.2860", 8)).unwrap();
        assert!(issues.iter().all(|i| i.severity != "fatal"), "{issues:?}");
        // Мультизагрузочный jar (fabric.mod.json + mods.toml, как у Packet Fixer) подходит Forge.
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let fabric = r#"{"schemaVersion":1,"id":"packetfixer","version":"1.4.2","name":"Packet Fixer","depends":{"fabricloader":">=0.14"}}"#;
        let toml = "modLoader=\"javafml\"\nloaderVersion=\"[1,)\"\n[[mods]]\nmodId=\"packetfixer\"\nversion=\"1.4.2\"\n[[dependencies.packetfixer]]\nmodId=\"minecraft\"\nmandatory=true\nversionRange=\"[1.20,1.21)\"\nside=\"BOTH\"\n";
        write(d, "mods/packetfixer-1.4.2.jar", &jar(&[("fabric.mod.json", fabric.as_bytes()), ("META-INF/mods.toml", toml.as_bytes())]));
        let issues = verify(d, &info("1.20.1", "forge", "47.4.1", 17)).unwrap();
        assert_eq!(verdict(&issues), "ok", "{issues:?}");
        // Дубль modId на Fabric Loader — остановка.
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        write(d, "mods/a.jar", &fabric_jar("same", "A", "1.0", &[], ""));
        write(d, "mods/b.jar", &fabric_jar("same", "B", "2.0", &[], ""));
        let issues = verify(d, &info("1.20.1", "fabric", "0.16.10", 17)).unwrap();
        assert!(issues.iter().any(|i| i.kind == "duplicate" && i.severity == "fatal"), "{issues:?}");
    }

    #[test]
    fn opaque_jar_names() {
        assert!(file_names_mod("vortex_stages-forge-1.20.1-1.9.9.jar", "vortex_stages"));
        assert!(file_names_mod("vortex-forge-1.20.1-2.3.2.jar", "vortex"));
        assert!(!file_names_mod("vortexocean-1.0.9.jar", "vortex"));
        assert!(file_names_mod("Kotlin-For-Forge-4.11.jar", "kotlin-for-forge"));
    }

    #[test]
    fn corpus_format_matches_the_cache() {
        let pack = serde_json::json!({"mods": [
            {"file": "vaultpatcher-all-1.5.3-fix.jar", "meta": {"ids": ["vaultpatcher"], "name": "VaultPatcher", "version": "1.5.3-fix", "loaders": ["neoforge"],
             "deps": [{"loader": "neoforge", "ids": [], "reqs": [{"id": "neoforge", "ranges": ["[21.9.0,)"], "maven": true}]}]}}
        ]});
        let issues = verify_corpus(&pack, &info("1.21.1", "neoforge", "21.1.248", 21)).unwrap();
        assert_eq!(verdict(&issues), "fatal", "{issues:?}");
    }

    /// Корпус реальных сборок от сессии «Сборки»: `packs/corpus/*.json` = {pack, minecraft, loader, loaderVersion, java, expected, mods}.
    /// Всё, что у владельца запустилось, — 0 fatal. Нет папки — тест ничего не делает.
    #[test]
    fn corpus_of_real_packs() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("packs").join("corpus");
        let Ok(files) = fs::read_dir(&dir) else { return };
        let mut wrong = Vec::new();
        for file in files.filter_map(Result::ok).filter(|f| f.path().extension().is_some_and(|e| e == "json")) {
            let pack: Value = serde_json::from_slice(&fs::read(file.path()).unwrap()).unwrap();
            if !pack["mods"].is_array() {
                continue; // index.json и прочие служебные файлы
            }
            let pi = info(
                pack["minecraft"].as_str().unwrap_or_default(),
                pack["loader"].as_str().unwrap_or_default(),
                pack["loaderVersion"].as_str().unwrap_or_default(),
                pack["java"].as_u64().unwrap_or(17) as u32,
            );
            let issues = verify_corpus(&pack, &pi).unwrap();
            let got = verdict(&issues);
            let expected = pack["expected"].as_str().unwrap_or("not-fatal");
            let ok = match expected {
                "fatal" => got == "fatal",
                _ => got != "fatal",
            };
            if !ok {
                wrong.push(format!("{}: ожидалось {expected}, получено {got}: {:?}", pack["pack"], issues.iter().filter(|i| i.severity == "fatal").collect::<Vec<_>>()));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Ошибки экстрактора из packs/corpus/README.md §1–6, §10 — каждая на минимальном jar.
    #[test]
    fn extractor_bugs_from_the_corpus() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let forge = |id: &str, v: &str, deps: &str| format!("modLoader=\"javafml\"\nloaderVersion=\"[47,)\"\n[[mods]]\nmodId=\"{id}\"\nversion=\"{v}\"\n{deps}");
        // §2: mods.toml с НЕобязательной зависимостью на neoforge остаётся Forge (Terralith).
        let terralith = forge("terralith", "2.5.4", "[[dependencies.terralith]]\nmodId=\"neoforge\"\nmandatory=false\nversionRange=\"[20,)\"\n");
        write(d, "mods/Terralith.jar", &jar(&[("META-INF/mods.toml", terralith.as_bytes()), ("fabric.mod.json", br#"{"schemaVersion":1,"id":"terralith","version":"2.5.4"}"#)]));
        // §3: версия — из описания загрузчика сборки (Pehkui), §5: 1.6.9a > 1.6.9.
        let pehkui = forge("pehkui", "3.8.2+1.20.1-forge", "");
        write(d, "mods/Pehkui.jar", &jar(&[("fabric.mod.json", br#"{"schemaVersion":1,"id":"pehkui","version":"0.0.0+forge"}"#), ("META-INF/mods.toml", pehkui.as_bytes())]));
        let origins = forge("originsplus", "1.0", "[[dependencies.originsplus]]\nmodId=\"pehkui\"\nmandatory=true\nversionRange=\"[3.4.0,)\"\n[[dependencies.originsplus]]\nmodId=\"oculus\"\nmandatory=true\nversionRange=\"[1.6.9,)\"\n[[dependencies.originsplus]]\nmodId=\"rubidium\"\nmandatory=true\nversionRange=\"[0.6.2c,)\"\n");
        write(d, "mods/origins.jar", &toml_jar("META-INF/mods.toml", &origins));
        write(d, "mods/oculus.jar", &toml_jar("META-INF/mods.toml", &forge("oculus", "1.6.9a", "")));
        // §4: второй [[mods]] со своей версией (Embeddium + rubidium).
        write(d, "mods/embeddium.jar", &toml_jar("META-INF/mods.toml", &format!("{}[[mods]]\nmodId=\"rubidium\"\nversion=\"0.6.5\"\n", forge("embeddium", "0.3.18.1", ""))));
        // §1: Connector Forge — пустой верх, вложенный connectormod лежит НЕ первым; мод Fabric через него.
        let lib = toml_jar("META-INF/mods.toml", &forge("somelib", "1.0", ""));
        let cmod = toml_jar("META-INF/mods.toml", &forge("connectormod", "1.0.0-beta.46+1.20.1", ""));
        write(d, "mods/Connector-1.0.0-beta.46+1.20.1.jar", &jar(&[
            ("META-INF/MANIFEST.MF", b"Manifest-Version: 1.0\nAutomatic-Module-Name: org.sinytra.connector\n"),
            ("META-INF/jarjar/a-lib.jar", &lib),
            ("META-INF/jarjar/Connector-mod.jar", &cmod),
        ]));
        write(d, "mods/archers.jar", &fabric_jar("archers", "Archers", "2.0", &[], ""));
        // Шаблон MDK: зависимости под чужим modId FML не читает.
        write(d, "mods/80.jar", &toml_jar("META-INF/mods.toml", &forge("regen", "1.0", "[[dependencies.examplemod]]\nmodId=\"minecraft\"\nmandatory=true\nversionRange=\"[1.18.1,1.19)\"\n")));
        // §14: мод Fabric с mods.toml-заглушкой Connector — это мод Fabric, а не Forge.
        let placeholder = "modLoader=\"javafml\"\nloaderVersion=\"[47,)\"\n[properties]\n\"connector:placeholder\" = true\n[[mods]]\nmodId=\"antique_atlas\"\nversion=\"2.0\"\n[[dependencies.antique_atlas]]\nmodId=\"connectormod\"\nmandatory=true\nversionRange=\"*\"\n";
        write(d, "mods/antique-atlas.jar", &jar(&[("fabric.mod.json", br#"{"schemaVersion":1,"id":"antique_atlas","version":"2.0"}"#), ("META-INF/mods.toml", placeholder.as_bytes())]));
        // §6 (Vortex): jar-служба IModLocator без описания мода — недостающая зависимость лишь warning.
        write(d, "mods/vortex-forge.jar", &jar(&[("META-INF/services/net.minecraftforge.forgespi.locating.IModLocator", b"x.Y\n")]));
        write(d, "mods/needs-vortex.jar", &toml_jar("META-INF/mods.toml", &forge("vx", "1.0", "[[dependencies.vx]]\nmodId=\"vortex_core\"\nmandatory=true\nversionRange=\"[1,)\"\n")));

        let all = entries(d, ContentKind::Mods).unwrap();
        let by = |f: &str| &all.iter().find(|e| e.item.file == f).unwrap().meta;
        assert_eq!(by("Terralith.jar").loaders, vec!["fabric".to_string(), "forge".to_string()]);
        assert_eq!(by("Pehkui.jar").version_of("pehkui", "forge").as_deref(), Some("3.8.2+1.20.1-forge"));
        assert_eq!(by("Pehkui.jar").version_of("pehkui", "fabric").as_deref(), Some("0.0.0+forge"));
        assert_eq!(by("embeddium.jar").version_of("rubidium", "forge").as_deref(), Some("0.6.5"));
        assert_eq!(by("Connector-1.0.0-beta.46+1.20.1.jar").ids, vec!["connectormod".to_string()]);
        assert_eq!(by("Connector-1.0.0-beta.46+1.20.1.jar").bridge.as_deref(), Some("connector"));
        assert!(by("80.jar").deps.iter().all(|d| d.reqs.is_empty()));
        assert!(by("vortex-forge.jar").locator);
        assert_eq!(by("antique-atlas.jar").loaders, vec!["fabric".to_string()]);

        let issues = verify(d, &info("1.20.1", "forge", "47.4.10", 17)).unwrap();
        assert!(issues.iter().all(|i| i.severity != "fatal"), "{issues:#?}");
        assert!(issues.iter().any(|i| i.kind == "missing-dependency" && i.severity == "warning"));
        assert!(!issues.iter().any(|i| i.kind == "wrong-loader" && i.mods.iter().any(|m| m == "Archers" || m == "terralith")));
        // Без Connector мод Fabric — «не загрузится» (warning), а не fatal.
        fs::remove_file(d.join("mods/Connector-1.0.0-beta.46+1.20.1.jar")).unwrap();
        let issues = verify(d, &info("1.20.1", "forge", "47.4.10", 17)).unwrap();
        assert!(issues.iter().any(|i| i.kind == "wrong-loader" && i.severity == "warning" && i.mods == ["Archers"]));
    }

    /// Forge 1.12.2 не читает mods.toml: мультиверсионный EntityCulling (mods.toml: minecraft [1.17.1,), forge [35,);
    /// mcmod.info — для 1.12.2) не даёт проблем в сборке 1.12.2. Quilt: versions вида {any: […]}.
    #[test]
    fn legacy_forge_ignores_mods_toml_and_quilt_any() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let toml = "modLoader=\"javafml\"\nloaderVersion=\"[35,)\"\n[[mods]]\nmodId=\"entityculling\"\nversion=\"1.6.3\"\n[[dependencies.entityculling]]\nmodId=\"minecraft\"\nmandatory=true\nversionRange=\"[1.17.1,)\"\n";
        let mcmod = r#"[{"modid":"entityculling","name":"EntityCulling","version":"1.6.3","mcversion":"1.12.2"}]"#;
        write(d, "mods/entityculling-1.6.3.jar", &jar(&[("META-INF/mods.toml", toml.as_bytes()), ("mcmod.info", mcmod.as_bytes())]));
        let issues = verify(d, &info("1.12.2", "forge", "14.23.5.2860", 8)).unwrap();
        assert!(issues.iter().all(|i| i.kind != "wrong-minecraft" && i.kind != "loader-version"), "{issues:#?}");
        // На новой Forge тот же jar читается по mods.toml.
        let issues = verify(d, &info("1.16.5", "forge", "36.2.39", 8)).unwrap();
        assert!(issues.iter().any(|i| i.kind == "wrong-minecraft"), "{issues:#?}");
        assert_eq!(quilt_versions(&serde_json::json!({"any": [">=1.0", "~0.9"]})), vec![">=1.0".to_string(), "~0.9".to_string()]);
        assert_eq!(quilt_versions(&serde_json::json!({"all": [">=1.0", "<2"]})), Vec::<String>::new());
        assert_eq!(quilt_versions(&serde_json::json!({"all": [">=1.0"]})), vec![">=1.0".to_string()]);
    }

    /// Kilt: моды Forge в сборке Fabric — риск (warning), их зависимость на forge закрывает Kilt.
    #[test]
    fn kilt_bridges_forge_mods_on_fabric() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        write(d, "mods/Kilt-20.1.17.jar", &fabric_jar("kilt", "Kilt", "20.1.17", &[], r#","provides":["forge"]"#));
        let cata = "modLoader=\"javafml\"\nloaderVersion=\"[47,)\"\n[[mods]]\nmodId=\"cataclysm\"\nversion=\"3.16\"\n[[dependencies.cataclysm]]\nmodId=\"forge\"\nmandatory=true\nversionRange=\"[47,)\"\n[[dependencies.cataclysm]]\nmodId=\"lionfishapi\"\nmandatory=true\nversionRange=\"[2.4,)\"\n";
        write(d, "mods/cataclysm.jar", &toml_jar("META-INF/mods.toml", cata));
        let issues = verify(d, &info("1.20.1", "fabric", "0.18.4", 17)).unwrap();
        assert!(issues.iter().all(|i| i.severity != "fatal"), "{issues:#?}");
        // Недостающий lionfishapi — warning с пометкой «проверь в игре», не про загрузчик Forge.
        assert!(issues.iter().any(|i| i.kind == "missing-dependency" && i.detail.contains("lionfishapi")));
        assert!(!issues.iter().any(|i| i.kind == "wrong-loader"));
    }

    /// Jar из сырого описания корпуса (`packs/corpus/raw/<pack>.json`): ключи — файлы внутри jar,
    /// `nested` — вложенные jar по своему `path`, службы ModLauncher — из записи корпуса.
    fn raw_jar(desc: &Value, services: &[String]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        if let Some(map) = desc.as_object() {
            for (key, value) in map {
                if matches!(key.as_str(), "file" | "path" | "sha1" | "size" | "nested" | "unread") {
                    continue;
                }
                let Some(text) = value.as_str() else { continue };
                zip.start_file(key.as_str(), SimpleFileOptions::default()).unwrap();
                zip.write_all(text.as_bytes()).unwrap();
            }
            for svc in services {
                zip.start_file(format!("META-INF/services/{svc}"), SimpleFileOptions::default()).unwrap();
                zip.write_all(b"x.Impl\n").unwrap();
            }
            for inner in map.get("nested").and_then(Value::as_array).into_iter().flatten() {
                let Some(path) = inner.get("path").and_then(Value::as_str) else { continue };
                zip.start_file(path, SimpleFileOptions::default()).unwrap();
                zip.write_all(&raw_jar(inner, &[])).unwrap();
            }
        }
        zip.finish().unwrap().into_inner()
    }

    /// Сквозная проверка ЭКСТРАКТОРА: из сырых описаний собираются настоящие jar, по ним работают
    /// `archive_meta` и `verify` — как на ПК игрока. Ожидание — из `packs/corpus/<pack>.json`
    /// (сборки из pending/ только печатаются).
    #[test]
    fn corpus_raw_jars_end_to_end() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("packs").join("corpus");
        let Ok(files) = fs::read_dir(root.join("raw")) else { return };
        let mut wrong = Vec::new();
        for file in files.filter_map(Result::ok) {
            let name = file.file_name().to_string_lossy().to_string();
            if name.starts_with('_') || !name.ends_with(".json") {
                continue;
            }
            let (pack_path, pending) = if root.join(&name).exists() { (root.join(&name), false) } else { (root.join("pending").join(&name), true) };
            let Ok(bytes) = fs::read(&pack_path) else { continue };
            let pack: Value = serde_json::from_slice(&bytes).unwrap();
            let raw: Value = serde_json::from_slice(&fs::read(file.path()).unwrap()).unwrap();
            let corpus_mods: HashMap<String, &Value> = pack["mods"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|m| Some((m.get("file")?.as_str()?.to_string(), m)))
                .collect();
            let dir = tempfile::tempdir().unwrap();
            let mut meta_diff = Vec::new();
            for desc in raw["jars"].as_array().into_iter().flatten() {
                let Some(jar_name) = desc.get("file").and_then(Value::as_str) else { continue };
                let entry = corpus_mods.get(jar_name);
                if entry.is_some_and(|m| m.get("enabled").and_then(Value::as_bool) == Some(false)) {
                    continue;
                }
                let services: Vec<String> = entry
                    .and_then(|m| m.get("services"))
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                    .unwrap_or_default();
                let bytes = raw_jar(desc, &services);
                // Экстрактор против эталона: modId и загрузчики.
                if let Some(reference) = entry.and_then(|m| m.get("meta")) {
                    let got = archive_meta(&mut zip::ZipArchive::new(Cursor::new(bytes.clone())).unwrap(), 0, &mut NESTED_MAX.clone());
                    let want: Meta = serde_json::from_value(reference.clone()).unwrap_or_default();
                    let mut a = got.loaders.clone();
                    let mut b = want.loaders.clone();
                    a.sort();
                    b.sort();
                    if got.ids != want.ids || (!want.ids.is_empty() && a != b) {
                        meta_diff.push(format!("{jar_name}: ids {:?}/{:?} loaders {a:?}/{b:?}", got.ids, want.ids));
                    }
                }
                write(dir.path(), &format!("mods/{jar_name}"), &bytes);
            }
            let pi = info(
                pack["minecraft"].as_str().unwrap_or_default(),
                pack["loader"].as_str().unwrap_or_default(),
                pack["loaderVersion"].as_str().unwrap_or_default(),
                pack["java"].as_u64().unwrap_or(17) as u32,
            );
            let issues = verify(dir.path(), &pi).unwrap();
            let got = verdict(&issues);
            let expected = pack["expected"].as_str().unwrap_or("not-fatal");
            let fatal: Vec<&Issue> = issues.iter().filter(|i| i.severity == "fatal").collect();
            let ok = if expected == "fatal" { got == "fatal" } else { got != "fatal" };
            let report = format!("{name}: ожидалось {expected}, получено {got}: {fatal:#?}\nрасхождения meta: {meta_diff:#?}");
            if pending {
                eprintln!("[pending] {report}");
            } else if !ok {
                wrong.push(report);
            } else if !meta_diff.is_empty() {
                eprintln!("[meta] {name}: {meta_diff:#?}");
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
    }

    #[test]
    fn lists_fabric_mods_with_icons_and_disabled() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let sodium = jar(&[
            (
                "fabric.mod.json",
                br#"{"schemaVersion":1,"id":"sodium","version":"0.5.3+mc1.20.1","name":"Sodium","icon":"assets/sodium/icon.png","depends":{"minecraft":"1.20.1","fabricloader":">=0.12.0"},"breaks":{"optifabric":"*","iris":"<1.6.0"}}"#,
            ),
            ("assets/sodium/icon.png", PNG),
        ]);
        write(d, "mods/sodium-fabric-0.5.3.jar", &sodium);
        write(d, "mods/zoomify.jar.disabled", &fabric_jar("zoomify", "Zoomify", "2.11", &["yet_another_config_lib_v3"], ""));
        write(d, "mods/readme.txt", b"x");
        let items = list(d, ContentKind::Mods).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "Sodium");
        assert_eq!(items[0].mod_id.as_deref(), Some("sodium"));
        assert_eq!(items[0].version.as_deref(), Some("0.5.3+mc1.20.1"));
        assert_eq!(items[0].loaders, vec!["fabric"]);
        assert!(items[0].depends.is_empty(), "minecraft/fabricloader — встроенные");
        assert!(items[0].icon.as_deref().unwrap().starts_with("data:image/png;base64,iVBORw0KGgo"));
        assert_eq!(items[1].file, "zoomify.jar");
        assert!(!items[1].enabled);
        assert_eq!(items[1].depends, vec!["yet_another_config_lib_v3"]);
        // Кэш создан и повторный список даёт то же самое.
        assert!(d.join(".vorda/content-cache.json").exists());
        assert_eq!(list(d, ContentKind::Mods).unwrap(), items);
        // Повреждённый кэш не мешает.
        fs::write(d.join(".vorda/content-cache.json"), b"{broken").unwrap();
        assert_eq!(list(d, ContentKind::Mods).unwrap(), items);
    }

    #[test]
    fn cache_is_not_written_into_a_deleted_pack() {
        // pack-test 07.12: разбор модов закончился после «Удалить» — atomic_write создавал `.vorda` в удалённой сборке.
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().join("pack");
        fs::create_dir_all(&d).unwrap();
        let cache = load_cache(&d);
        assert!(save_cache(&d, &cache));
        assert!(cache_path(&d).is_file());
        fs::remove_dir_all(&d).unwrap();
        assert!(!save_cache(&d, &cache));
        assert!(!d.exists(), "папка удалённой сборки не возрождается");
    }

    #[test]
    fn forge_toml_with_jar_version_and_side() {
        let toml = br#"
modLoader="javafml"
loaderVersion="[47,)"
license="MIT"
[[mods]]
modId="create"
version="${file.jarVersion}"
displayName="Create"
logoFile="logo.png"
[[dependencies.create]]
    modId="forge"
    mandatory=true
    versionRange="[47.1.3,)"
    ordering="NONE"
    side="BOTH"
[[dependencies.create]]
    modId="flywheel"
    mandatory=true
    versionRange="[0.6.10,0.6.11)"
    ordering="AFTER"
    side="CLIENT"
[[dependencies.create]]
    modId="servercore"
    mandatory=true
    versionRange="*"
    ordering="NONE"
    side="SERVER"
[[dependencies.create]]
    modId="jei"
    mandatory=false
    versionRange="*"
    ordering="NONE"
    side="BOTH"
[[dependencies.create]]
    modId="optifine"
    type="incompatible"
    versionRange="[1.0,)"
    side="CLIENT"
"#;
        let manifest = b"Manifest-Version: 1.0\r\nImplementation-Version: 0.5.1.f\r\n";
        let bytes = jar(&[("META-INF/mods.toml", toml), ("META-INF/MANIFEST.MF", manifest), ("logo.png", PNG)]);
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "mods/create-1.20.1-0.5.1.f.jar", &bytes);
        let items = list(dir.path(), ContentKind::Mods).unwrap();
        let create = &items[0];
        assert_eq!(create.mod_id.as_deref(), Some("create"));
        assert_eq!(create.version.as_deref(), Some("0.5.1.f"));
        assert_eq!(create.loaders, vec!["forge"]);
        assert_eq!(create.depends, vec!["flywheel"]);
        assert!(create.icon.is_some());
        let report = check(dir.path()).unwrap();
        assert_eq!(report.missing, vec![Missing { mod_id: "flywheel".into(), required_by: vec!["Create".into()] }]);
    }

    #[test]
    fn neoforge_default_required_and_broken_toml_fallback() {
        let neo = br#"
modLoader="javafml"
loaderVersion="[2,)"
[[mods]]
modId="sophisticatedbackpacks"
displayName="Sophisticated Backpacks"
version="3.20.5"
[[dependencies.sophisticatedbackpacks]]
modId="neoforge"
type="required"
versionRange="[21.0,)"
[[dependencies.sophisticatedbackpacks]]
modId="sophisticatedcore"
versionRange="[1.0,)"
[[dependencies.sophisticatedbackpacks]]
modId="curios"
type="optional"
"#;
        let broken = b"[[mods]]\nmodId=\"brokenmod\" # comment\ndisplayName=\"Broken Mod\"\nversion=\"1.0\nthis is = = not toml\n[[dependencies.brokenmod]]\nmodId=\"forge\"\n";
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "mods/sb.jar", &jar(&[("META-INF/neoforge.mods.toml", neo)]));
        write(dir.path(), "mods/broken.jar", &jar(&[("META-INF/mods.toml", broken)]));
        let items = list(dir.path(), ContentKind::Mods).unwrap();
        let broken = items.iter().find(|i| i.file == "broken.jar").unwrap();
        assert_eq!(broken.mod_id.as_deref(), Some("brokenmod"));
        assert_eq!(broken.name, "Broken Mod");
        let sb = items.iter().find(|i| i.file == "sb.jar").unwrap();
        assert_eq!(sb.loaders, vec!["neoforge"]);
        assert_eq!(sb.depends, vec!["sophisticatedcore"]);
    }

    #[test]
    fn quilt_and_mcmod_info() {
        let quilt = br#"{"schema_version":1,"quilt_loader":{"group":"org.quiltmc","id":"qmod","version":"1.2.0","metadata":{"name":"Q Mod"},"provides":[{"id":"qmod_api"}],"depends":["quilt_loader",{"id":"qsl","versions":">=6"},{"id":"modmenu","optional":true},["a","b"]]}}"#;
        let mcmod = br#"{"modListVersion":2,"modList":[{"modid":"oldmod","name":"Old Mod","version":"1.7.10-2.0","requiredMods":["Forge"]}]}"#;
        let garbage = b"[{\"modid\": \"weird\", \"name\": \"Weird\",, }]";
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "mods/q.jar", &jar(&[("quilt.mod.json", quilt)]));
        write(dir.path(), "mods/old.jar", &jar(&[("mcmod.info", mcmod)]));
        write(dir.path(), "mods/weird.jar", &jar(&[("mcmod.info", garbage)]));
        let items = list(dir.path(), ContentKind::Mods).unwrap();
        let q = items.iter().find(|i| i.file == "q.jar").unwrap();
        assert_eq!((q.name.as_str(), q.depends.clone()), ("Q Mod", vec!["qsl".to_string()]));
        let old = items.iter().find(|i| i.file == "old.jar").unwrap();
        assert_eq!((old.mod_id.as_deref(), old.version.as_deref()), (Some("oldmod"), Some("1.7.10-2.0")));
        assert!(old.depends.is_empty());
        assert_eq!(items.iter().find(|i| i.file == "weird.jar").unwrap().mod_id.as_deref(), Some("weird"));
    }

    #[test]
    fn jar_in_jar_provides_ids() {
        let inner = fabric_jar("fabric-api-base", "Fabric API Base", "0.4.31", &[], "");
        let api = jar(&[
            (
                "fabric.mod.json",
                br#"{"schemaVersion":1,"id":"fabric-api","version":"0.92.2","name":"Fabric API","provides":["fabric"],"jars":[{"file":"META-INF/jars/fabric-api-base-0.4.31.jar"}]}"#,
            ),
            ("META-INF/jars/fabric-api-base-0.4.31.jar", &inner),
        ]);
        let forge_inner = jar(&[("META-INF/mods.toml", b"[[mods]]\nmodId=\"mixinsquared\"\nversion=\"0.1\"\n")]);
        let carrier = jar(&[
            ("META-INF/mods.toml", b"[[mods]]\nmodId=\"carrier\"\nversion=\"1\"\n" as &[u8]),
            ("META-INF/jarjar/mixinsquared.jar", &forge_inner),
        ]);
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "mods/fabric-api.jar", &api);
        write(dir.path(), "mods/carrier.jar", &carrier);
        write(dir.path(), "mods/a.jar", &fabric_jar("a", "A", "1", &["fabric", "fabric-api-base", "mixinsquared"], ""));
        let report = check(dir.path()).unwrap();
        assert!(report.missing.is_empty(), "{report:?}");
    }

    #[test]
    fn toggle_checks_dependencies() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        write(d, "mods/fabric-api.jar", &fabric_jar("fabric-api", "Fabric API", "0.92", &[], r#","provides":["fabric"]"#));
        write(d, "mods/sodium-extra.jar", &fabric_jar("sodium-extra", "Sodium Extra", "0.5", &["fabric", "sodium"], ""));
        write(d, "mods/sodium.jar.disabled", &fabric_jar("sodium", "Sodium", "0.5.3", &[], ""));

        // Выключить Fabric API нельзя: на нём держится Sodium Extra.
        let r = toggle(d, ContentKind::Mods, "fabric-api.jar", false, false).unwrap();
        assert_eq!(r, ToggleResult { ok: false, enabled: true, breaks: vec!["Sodium Extra".into()], needs: vec![] });
        assert!(d.join("mods/fabric-api.jar").exists());
        // С force — можно.
        let r = toggle(d, ContentKind::Mods, "fabric-api.jar", false, true).unwrap();
        assert!(r.ok && !r.enabled && d.join("mods/fabric-api.jar.disabled").exists());
        // Включить Sodium Extra без Fabric API и Sodium нельзя.
        disable(d, "sodium-extra.jar").unwrap();
        let r = toggle(d, ContentKind::Mods, "sodium-extra.jar", true, false).unwrap();
        assert!(!r.ok);
        assert_eq!(r.needs, vec!["fabric".to_string(), "sodium".to_string()]);
        enable(d, "fabric-api.jar").unwrap();
        enable(d, "sodium.jar").unwrap();
        assert!(toggle(d, ContentKind::Mods, "sodium-extra.jar", true, false).unwrap().ok);
        // Повтор — без ошибок.
        assert!(toggle(d, ContentKind::Mods, "sodium-extra.jar", true, false).unwrap().ok);
        // Пути и чужие имена не принимаются.
        assert!(toggle(d, ContentKind::Mods, "../x.jar", true, false).is_err());
        assert!(toggle(d, ContentKind::Mods, "nope.jar", true, false).is_err());
    }

    #[test]
    fn report_conflicts_and_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        write(d, "mods/sodium.jar", &fabric_jar("sodium", "Sodium", "0.5.3", &[], r#","breaks":{"iris":"<1.6.0","optifabric":"*"}"#));
        write(d, "mods/iris-new.jar", &fabric_jar("iris", "Iris", "1.6.11", &[], ""));
        write(d, "mods/iris-old.jar", &fabric_jar("iris", "Iris", "1.5.2", &[], ""));
        write(d, "mods/optifabric.jar.disabled", &fabric_jar("optifabric", "OptiFabric", "1.13", &[], ""));
        let report = check(d).unwrap();
        assert_eq!(report.duplicates, vec![Duplicate { mod_id: "iris".into(), files: vec!["iris-new.jar".into(), "iris-old.jar".into()] }]);
        assert_eq!(report.conflicts.len(), 1, "{report:?}");
        assert_eq!((report.conflicts[0].a.as_str(), report.conflicts[0].b.as_str()), ("Sodium", "Iris"));
    }

    #[test]
    fn version_ranges() {
        use std::cmp::Ordering::*;
        assert_eq!(compare_versions("1.10", "1.9"), Greater);
        assert_eq!(compare_versions("1.0-beta", "1.0"), Less);
        assert_eq!(compare_versions("0.5.3+mc1.20.1", "0.5.3"), Equal);
        assert_eq!(fabric_matches("<1.6.0", "1.5.2"), Some(true));
        assert_eq!(fabric_matches(">=1.0 <2", "2.1"), Some(false));
        assert_eq!(fabric_matches("1.20.x", "1.20.4"), Some(true));
        assert_eq!(fabric_matches("~1.2", "1.3.0"), Some(false));
        assert_eq!(fabric_matches("^1.2.3", "1.9"), Some(true));
        assert_eq!(fabric_matches("<1", "beta"), None);
        assert_eq!(maven_matches("[1.0,2.0)", "1.5"), Some(true));
        assert_eq!(maven_matches("[1.0,2.0)", "2.0"), Some(false));
        assert_eq!(maven_matches("(,1.0],[3,)", "3.1"), Some(true));
        assert!(maven_any("*") && maven_any("1.0"));
    }

    #[test]
    fn remove_and_add_files() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let src = tempfile::tempdir().unwrap();
        let good = src.path().join("good-1.0.jar");
        fs::write(&good, fabric_jar("good", "Good", "1.0", &[], "")).unwrap();
        let lib = src.path().join("library.jar");
        fs::write(&lib, jar(&[("com/x/A.class", b"\xca\xfe")])).unwrap();
        let txt = src.path().join("notes.zip");
        fs::write(&txt, b"not a zip").unwrap();

        let added = add_files(d, ContentKind::Mods, std::slice::from_ref(&good)).unwrap();
        assert_eq!(added.len(), 1);
        assert_eq!(added[0].mod_id.as_deref(), Some("good"));
        assert!(add_files(d, ContentKind::Mods, &[lib]).unwrap_err().contains("не похож на мод"));
        assert!(add_files(d, ContentKind::Resourcepacks, &[txt]).unwrap_err().contains("повреждённый"));

        // Выключенный остаётся выключенным при повторном добавлении.
        disable(d, "good-1.0.jar").unwrap();
        add_files(d, ContentKind::Mods, std::slice::from_ref(&good)).unwrap();
        assert!(d.join("mods/good-1.0.jar.disabled").exists() && !d.join("mods/good-1.0.jar").exists());

        remove(d, ContentKind::Mods, "good-1.0.jar").unwrap();
        assert!(!d.join("mods/good-1.0.jar.disabled").exists());
        assert!(remove(d, ContentKind::Mods, "good-1.0.jar").is_err());

        let pack = src.path().join("Faithful.zip");
        fs::write(&pack, jar(&[("pack.mcmeta", b"{\"pack\":{\"pack_format\":15}}"), ("pack.png", PNG)])).unwrap();
        let items = add_files(d, ContentKind::Resourcepacks, &[pack]).unwrap();
        assert_eq!(items[0].name, "Faithful");
        assert!(items[0].icon.is_some());
        let shader = src.path().join("BSL.zip");
        fs::write(&shader, jar(&[("shaders/composite.fsh", b"void main(){}")])).unwrap();
        add_files(d, ContentKind::Shaderpacks, &[shader]).unwrap();
        toggle(d, ContentKind::Shaderpacks, "BSL.zip", false, false).unwrap();
        let s = list(d, ContentKind::Shaderpacks).unwrap();
        assert_eq!((s[0].file.as_str(), s[0].enabled), ("BSL.zip", false));
    }

    #[test]
    fn base64_matches_reference() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }
}
