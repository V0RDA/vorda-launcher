//! Установка модов в сборку с решением зависимостей (замена старого «конфигуратора»).
//!
//! Чем отличается от старого `installer.cjs` (`addModrinthItems`):
//! - нет предела в 80 модов (обход зависимостей до конца; защита — 1000 узлов);
//! - если обязательная зависимость не нашлась или её нельзя скачать — сборка не меняется вовсе,
//!   ответ «не хватает: X, Y» (старый код молча пропускал такие моды);
//! - моды под чужой загрузчик отклоняются; дубли отсекаются по `modId`, а не по имени файла;
//! - после копирования — офлайн-проверка метаданных всех jar (`content::check`); при недостающих
//!   зависимостях всё добавленное откатывается;
//! - не сошлось — до трёх повторов с поправкой (`install_key`): Fabric API за модули `fabric-*`, новейшая
//!   версия устаревшей библиотеки, другая версия самого мода (владелец 06.12, «M2»).
use crate::account::Accounts;
use crate::content::{self, ContentKind};
use crate::library;
use crate::net::{self, Expect, Item};
use crate::util::{self, Cancel, Res};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::Arc;

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", rename_all_fields = "camelCase")]
pub enum ModSource {
    Modrinth { project_id: String },
    Curseforge { project_id: u64 },
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModInstallResult {
    pub ok: bool,
    /// Добавленные файлы.
    pub added: Vec<String>,
    /// Уже были в сборке (совпал modId) — не ставились повторно.
    pub skipped: Vec<String>,
    /// Не нашлось или нельзя скачать (имена) — сборка не менялась.
    pub missing: Vec<String>,
    /// Моды под другой загрузчик — отклонены.
    pub wrong_loader: Vec<String>,
    pub conflicts: Vec<String>,
    pub message: String,
    /// Проблемы совместимости после пробной установки; при любом fatal всё добавленное откатывается.
    pub issues: Vec<content::Issue>,
    /// Моды сборки, обновлённые до новой версии под новый мод (прежние имена файлов).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub upgraded: Vec<String>,
    /// Что подсказать следующей попытке (`install_key`): не уходит в интерфейс.
    #[serde(skip)]
    retry: Retry,
}

#[derive(Debug, Default)]
struct Retry {
    /// Корневой мод упёрся в `breaks` или в версию зависимости — можно взять другую его версию.
    root_clash: bool,
    /// SHA-1 версии корня, которая не подошла (только Modrinth).
    root_sha1: Option<String>,
    /// Файлы модов, чья версия не устроила новые моды (`dependency-version`).
    outdated: Vec<String>,
    /// Файл → проект Modrinth для того, что ставилось в этой попытке.
    batch: HashMap<String, String>,
}

/// Сколько наборов пробуем для одного мода: добавить Fabric API за его модули, обновить библиотеку
/// под новую версию мода, взять другую версию самого мода (владелец 06.12, «M2»).
const ATTEMPTS: usize = 4;

#[derive(Debug, Default)]
struct Plan {
    /// Добавочные ключи: Fabric API за модули `fabric-*`, `mrn:<проект>` — новейшая версия библиотеки.
    extra: Vec<String>,
    /// Файлы сборки, которые меняются на новую версию (её даёт `extra`); при неудаче возвращаются.
    replace: Vec<String>,
    /// SHA-1 версий корневого мода, которые уже не подошли.
    skip_root: Vec<String>,
}

#[derive(Clone, Debug)]
struct Pick {
    key: String,
    file_name: String,
    url: String,
    sha1: String,
    size: u64,
}

/// Какие загрузчики подходят сборке: Quilt принимает моды Fabric, NeoForge 1.20.1 — моды Forge.
pub fn compatible_loaders(loader: &str, minecraft: &str) -> Vec<&'static str> {
    match loader {
        "fabric" => vec!["fabric"],
        "quilt" => vec!["quilt", "fabric"],
        "forge" => vec!["forge"],
        "neoforge" if minecraft == "1.20.1" => vec!["neoforge", "forge"],
        "neoforge" => vec!["neoforge"],
        _ => vec![],
    }
}

fn norm(id: &str) -> String {
    id.to_ascii_lowercase().replace(['-', ' '], "_")
}

/// Версия проекта под сборку. `newest` — новейшая любого канала (обновление библиотеки под новый мод), иначе
/// сначала новейший релиз. Версии, чей файл уже не подошёл сборке (`skip`, SHA-1), пропускаются — тогда
/// следующая по свежести.
async fn modrinth_pick(project: &str, minecraft: &str, loaders: &[&str], newest: bool, skip: &[String], cancel: &Cancel) -> Res<Option<(Pick, Vec<String>)>> {
    let valid = |s: &str| (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
    if !valid(project) {
        return Ok(None);
    }
    let loaders_json = format!("[{}]", loaders.iter().map(|l| format!("%22{l}%22")).collect::<Vec<_>>().join(","));
    let url = format!("https://api.modrinth.com/v2/project/{project}/version?loaders={loaders_json}&game_versions=%5B%22{minecraft}%22%5D");
    let versions: Vec<Value> = match net::get_json(&url, 16 * 1024 * 1024, Some(cancel)).await {
        Ok(v) => v,
        Err(e) if e.contains("HTTP 404") => return Ok(None),
        Err(e) => return Err(e),
    };
    let key = format!("mr:{project}");
    Ok(preferred(&versions, newest).into_iter().filter_map(|v| from_version(v, &key)).find(|(p, _)| !skip.contains(&p.sha1)))
}

/// Порядок версий (Modrinth отдаёт их от новых к старым): новейший релиз первым (если не `newest`), дальше все по свежести.
fn preferred(versions: &[Value], newest: bool) -> Vec<&Value> {
    let first = if newest { None } else { versions.iter().position(|v| v["version_type"] == "release") };
    first.map(|i| &versions[i]).into_iter().chain(versions.iter().enumerate().filter(|(i, _)| Some(*i) != first).map(|(_, v)| v)).collect()
}

/// Modrinth-проект Fabric API.
const FABRIC_API: &str = "P7dR8mSH";

/// Проект, который даёт недостающий modId, если его нет в сборке. Модули Fabric API (`fabric-command-api-v2`,
/// `fabric-api-base`, …), `fabric-api` и старое `fabric` — это Fabric API: Emotecraft и Player Animation Library
/// требуют модули, а не сам Fabric API, и на Modrinth его не указывают (владелец 06.12, «M2»).
/// Только Fabric и Quilt: на Forge/NeoForge эти id даёт Forgified Fabric API под Connector.
pub fn provider_of(mod_id: &str, loader: &str) -> Option<String> {
    if !matches!(loader, "fabric" | "quilt") {
        return None;
    }
    let id = mod_id.trim().to_ascii_lowercase().replace('_', "-");
    (crate::fixcheck::canon_id(&id) == "fabric_api" || fabric_api_module(&id)).then(|| format!("mr:{FABRIC_API}"))
}

/// Модуль Fabric API: `fabric-<имя>-v<N>`, `fabric-api-base`, `fabric-renderer-indigo`. Похожие id чужих модов — нет.
fn fabric_api_module(id: &str) -> bool {
    let Some(rest) = id.strip_prefix("fabric-") else { return false };
    if matches!(rest, "loader" | "permissions-api-v0" | "language-kotlin" | "language-scala" | "language-groovy") {
        return false;
    }
    matches!(rest, "api-base" | "renderer-indigo")
        || rest.rsplit_once("-v").is_some_and(|(name, n)| !name.is_empty() && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Закреплённая версия (`version_id` в зависимостях Modrinth): ставим ровно её, если она подходит сборке.
async fn modrinth_pinned(version_id: &str, minecraft: &str, loaders: &[&str], cancel: &Cancel) -> Res<Option<(Pick, Vec<String>)>> {
    let valid = (1..=64).contains(&version_id.len()) && version_id.bytes().all(|b| b.is_ascii_alphanumeric());
    if !valid {
        return Ok(None);
    }
    let version: Value = match net::get_json(&format!("https://api.modrinth.com/v2/version/{version_id}"), 4 * 1024 * 1024, Some(cancel)).await {
        Ok(v) => v,
        Err(e) if e.contains("HTTP 404") => return Ok(None),
        Err(e) => return Err(e),
    };
    let fits_mc = version["game_versions"].as_array().into_iter().flatten().any(|v| v.as_str() == Some(minecraft));
    let fits_loader = version["loaders"].as_array().into_iter().flatten().any(|l| l.as_str().is_some_and(|l| loaders.contains(&l)));
    let project = version["project_id"].as_str().unwrap_or(version_id).to_string();
    if !fits_mc || !fits_loader {
        return Ok(None);
    }
    Ok(from_version(&version, &format!("mr:{project}")))
}

fn from_version(version: &Value, key: &str) -> Option<(Pick, Vec<String>)> {
    let file = version["files"].as_array().into_iter().flatten().find(|f| f["primary"] == true).or_else(|| version["files"].get(0))?;
    let (Some(name), Some(sha1), Some(url)) = (
        file["filename"].as_str().filter(|n| util::valid_file_name(n) && n.to_ascii_lowercase().ends_with(".jar")),
        file["hashes"]["sha1"].as_str().filter(|s| util::is_hex(s, 40)),
        file["url"].as_str(),
    ) else {
        return None;
    };
    // Зависимость может быть указана только версией (version_id) — тогда это закреплённая версия.
    let deps = version["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["dependency_type"] == "required")
        .filter_map(|d| match (d["version_id"].as_str(), d["project_id"].as_str()) {
            (Some(v), _) => Some(format!("mrv:{v}")),
            (None, Some(p)) => Some(format!("mr:{p}")),
            _ => None,
        })
        .collect();
    Some((Pick { key: key.to_string(), file_name: name.into(), url: url.into(), sha1: sha1.into(), size: file["size"].as_u64().unwrap_or(0) }, deps))
}

async fn curseforge_pick(accounts: &Accounts, project: u64, minecraft: &str, loader: &str) -> Res<Option<(Pick, Vec<String>)>> {
    let mut files = Vec::new();
    for l in compatible_loaders(loader, minecraft) {
        let reply = accounts.site_get(&format!("cf/modfiles/{project}?version={minecraft}&loader={l}")).await?;
        files = reply["files"].as_array().cloned().unwrap_or_default();
        if !files.is_empty() {
            break;
        }
    }
    let mut candidates: Vec<&Value> = files.iter().filter(|f| f["serverPack"] != true).collect();
    candidates.sort_by(|a, b| {
        let rank = |f: &Value| f["releaseType"].as_u64().unwrap_or(3);
        rank(a).cmp(&rank(b)).then(b["date"].as_str().unwrap_or("").cmp(a["date"].as_str().unwrap_or("")))
    });
    let Some(file) = candidates.first() else { return Ok(None) };
    let (Some(name), Some(sha1)) = (
        file["fileName"].as_str().filter(|n| util::valid_file_name(n) && n.to_ascii_lowercase().ends_with(".jar")),
        file["sha1"].as_str().filter(|s| util::is_hex(s, 40)),
    ) else {
        return Ok(None);
    };
    // Автор запретил раздачу — ищем тот же файл на Modrinth по SHA-1.
    let url = match file["downloadUrl"].as_str() {
        Some(u) => u.to_string(),
        None => {
            let response = net::client()
                .get(format!("https://api.modrinth.com/v2/version_file/{sha1}?algorithm=sha1"))
                .send()
                .await
                .map_err(|_| net::OFFLINE.to_string())?;
            if !response.status().is_success() {
                return Ok(None);
            }
            let v: Value = response.json().await.unwrap_or_default();
            match v["files"].as_array().into_iter().flatten().find(|f| f["hashes"]["sha1"] == sha1).and_then(|f| f["url"].as_str()) {
                Some(u) => u.to_string(),
                None => return Ok(None),
            }
        }
    };
    let deps = file["required"].as_array().into_iter().flatten().filter_map(Value::as_u64).map(|id| format!("cf:{id}")).collect();
    Ok(Some((Pick { key: format!("cf:{project}"), file_name: name.into(), url, sha1: sha1.into(), size: file["size"].as_u64().unwrap_or(0) }, deps)))
}

/// Проект Modrinth, которому принадлежит этот jar (по SHA-1 файла). `None` — не нашли или нет сети.
pub async fn modrinth_project_of(path: &Path, cancel: &Cancel) -> Option<String> {
    let p = path.to_path_buf();
    let sha1 = tokio::task::spawn_blocking(move || util::sha1_file(&p)).await.ok()??;
    let v: Value = net::get_json(&format!("https://api.modrinth.com/v2/version_file/{sha1}?algorithm=sha1"), 4 * 1024 * 1024, Some(cancel)).await.ok()?;
    v["project_id"].as_str().filter(|id| id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric())).map(str::to_string)
}

/// Имена проектов для сообщений «не хватает: …».
async fn names(accounts: &Accounts, keys: &[String]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mr: Vec<&str> = keys.iter().filter_map(|k| k.strip_prefix("mr:")).collect();
    if !mr.is_empty() {
        let ids = format!("[{}]", mr.iter().map(|i| format!("%22{i}%22")).collect::<Vec<_>>().join(","));
        if let Ok(list) = net::get_json::<Vec<Value>>(&format!("https://api.modrinth.com/v2/projects?ids={ids}"), 4 * 1024 * 1024, None).await {
            for p in list {
                if let (Some(id), Some(title)) = (p["id"].as_str(), p["title"].as_str()) {
                    out.insert(format!("mr:{id}"), util::clean_text(title, 80));
                    if let Some(slug) = p["slug"].as_str() {
                        out.insert(format!("slug:{id}"), slug.to_string());
                    }
                }
            }
        }
    }
    let cf: Vec<&str> = keys.iter().filter_map(|k| k.strip_prefix("cf:")).collect();
    if !cf.is_empty() {
        if let Ok(reply) = accounts.site_get(&format!("cf/mods?ids={}", cf.join(","))).await {
            for m in reply["mods"].as_array().into_iter().flatten() {
                if let (Some(id), Some(name)) = (m["id"].as_u64(), m["name"].as_str()) {
                    out.insert(format!("cf:{id}"), util::clean_text(name, 80));
                    if let Some(slug) = m["slug"].as_str() {
                        out.insert(format!("slug:{id}"), slug.to_string());
                    }
                }
            }
        }
    }
    out
}

/// Ставит мод и все его обязательные зависимости в сборку.
pub async fn install(dir: &Path, source: ModSource, accounts: &Accounts, cancel: &Cancel) -> Res<ModInstallResult> {
    let root = match &source {
        ModSource::Modrinth { project_id } => format!("mr:{project_id}"),
        ModSource::Curseforge { project_id } => format!("cf:{project_id}"),
    };
    install_key(dir, root, accounts, cancel).await
}

/// Ставит ровно эту версию Modrinth (замена версии мода в плане VORDA AI) со всеми зависимостями.
pub async fn install_pinned(dir: &Path, version_id: &str, accounts: &Accounts, cancel: &Cancel) -> Res<ModInstallResult> {
    install_key(dir, format!("mrv:{version_id}"), accounts, cancel).await
}

/// Ставит мод; если не сошлось — ещё до трёх попыток с поправленным набором (каждая атомарна: при fatal
/// сборка возвращается как была). Порядок: недостающие модули Fabric API → обновить устаревшую библиотеку →
/// другая версия самого мода (Poly+ 2.2 запрещён OneConfig «polyplus <2.3.0», Poly+ 2.6 требует OneConfig ≥1.11).
async fn install_key(dir: &Path, root: String, accounts: &Accounts, cancel: &Cancel) -> Res<ModInstallResult> {
    let mut plan = Plan::default();
    let mut result = attempt(dir, &root, &plan, accounts, cancel).await?;
    let loader = {
        let manifest = library::read_manifest(dir)?;
        crate::runtime::parse_loader_spec(manifest.get("loader").and_then(Value::as_str)).ok().flatten().map(|(k, _)| k.id().to_string()).unwrap_or_default()
    };
    for _ in 1..ATTEMPTS {
        if result.ok || result.issues.is_empty() {
            break;
        }
        cancel.check()?;
        if !next_plan(&mut plan, &mut result, dir, &loader, cancel).await {
            break;
        }
        // Повтор не удался по сети — честнее вернуть причину первой попытки.
        match attempt(dir, &root, &plan, accounts, cancel).await {
            Ok(next) => result = next,
            Err(_) => break,
        }
    }
    Ok(result)
}

/// Поправка набора по итогу неудачной попытки; `false` — поправить нечего.
async fn next_plan(plan: &mut Plan, result: &mut ModInstallResult, dir: &Path, loader: &str, cancel: &Cancel) -> bool {
    let mut changed = false;
    for key in result.missing.iter().filter_map(|id| provider_of(id, loader)) {
        if !plan.extra.contains(&key) {
            plan.extra.push(key);
            changed = true;
        }
    }
    if changed {
        return true;
    }
    for file in std::mem::take(&mut result.retry.outdated) {
        let in_batch = result.retry.batch.get(&file).cloned();
        let project = match &in_batch {
            Some(p) => Some(p.clone()),
            None => modrinth_project_of(&dir.join("mods").join(&file), cancel).await,
        };
        let Some(project) = project else { continue };
        let key = format!("mrn:{project}");
        if plan.extra.contains(&key) {
            continue;
        }
        if in_batch.is_none() {
            plan.replace.push(file);
        }
        plan.extra.push(key);
        changed = true;
    }
    if changed {
        return true;
    }
    match result.retry.root_sha1.take() {
        Some(sha1) if result.retry.root_clash && !plan.skip_root.contains(&sha1) => {
            plan.skip_root.push(sha1);
            true
        }
        _ => false,
    }
}

async fn attempt(dir: &Path, root: &str, plan: &Plan, accounts: &Accounts, cancel: &Cancel) -> Res<ModInstallResult> {
    let root = root.to_string();
    let manifest = library::read_manifest(dir)?;
    let minecraft = manifest.get("minecraft").and_then(Value::as_str).ok_or("В сборке не указана версия Minecraft.")?.to_string();
    let loader = crate::runtime::parse_loader_spec(manifest.get("loader").and_then(Value::as_str))?
        .map(|(k, _)| k.id())
        .ok_or("В ванильную сборку моды не ставятся — создай сборку с Fabric, Forge, NeoForge или Quilt.")?;
    let loaders = compatible_loaders(loader, &minecraft);

    // Что уже есть в сборке (по modId) — повторно не ставим.
    let existing: Vec<content::ContentItem> = {
        let d = dir.to_path_buf();
        tokio::task::spawn_blocking(move || content::mods_index(&d)).await.map_err(|_| "Проверка модов прервалась.")??
    };
    let present: HashSet<String> = existing.iter().filter_map(|i| i.mod_id.as_deref().map(norm)).collect();

    // Обновления и Fabric API — раньше зависимостей корня: при одном проекте в наборе остаётся первый выбранный файл.
    let mut queue: VecDeque<String> = std::iter::once(root.clone()).chain(plan.extra.iter().cloned()).collect();
    let mut seen = HashSet::new();
    let mut picks: Vec<Pick> = Vec::new();
    let mut missing_keys = Vec::new();
    while let Some(key) = queue.pop_front() {
        cancel.check()?;
        if !seen.insert(key.clone()) {
            continue;
        }
        if seen.len() > 1000 {
            return Err("Слишком длинная цепочка зависимостей.".into());
        }
        let picked = if let Some(v) = key.strip_prefix("mrv:") {
            modrinth_pinned(v, &minecraft, &loaders, cancel).await?
        } else if let Some(id) = key.strip_prefix("mrn:") {
            modrinth_pick(id, &minecraft, &loaders, true, &[], cancel).await?
        } else if let Some(id) = key.strip_prefix("mr:") {
            let skip: &[String] = if key == root { &plan.skip_root } else { &[] };
            modrinth_pick(id, &minecraft, &loaders, false, skip, cancel).await?
        } else if let Some(id) = key.strip_prefix("cf:").and_then(|i| i.parse::<u64>().ok()) {
            curseforge_pick(accounts, id, &minecraft, loader).await?
        } else {
            None
        };
        match picked {
            Some((pick, deps)) => {
                for dep in deps {
                    if !seen.contains(&dep) {
                        queue.push_back(dep);
                    }
                }
                // Один проект — один файл (закреплённая версия и «новейшая» могли прийти обе).
                if !picks.iter().any(|p: &Pick| p.key == pick.key) {
                    picks.push(pick);
                }
            }
            None => missing_keys.push(key),
        }
    }
    // Закреплённая версия: корень — это проект первой выбранной версии.
    let root = if root.starts_with("mrv:") { picks.first().map(|p| p.key.clone()).unwrap_or(root) } else { root };
    let all_keys: Vec<String> = picks.iter().map(|p| p.key.clone()).chain(missing_keys.iter().cloned()).collect();
    let titles = names(accounts, &all_keys).await;
    let title = |key: &String| titles.get(key).cloned().unwrap_or_else(|| key.split(':').nth(1).unwrap_or(key).to_string());
    let mut result = ModInstallResult::default();

    if !missing_keys.is_empty() {
        result.missing = missing_keys.iter().map(title).collect();
        result.message = format!(
            "Не хватает: {}. Для Minecraft {minecraft} ({loader}) их нет или автор запретил скачивание — сборка не изменена.",
            result.missing.join(", ")
        );
        return Ok(result);
    }

    // Уже стоящие в сборке зависимости (по slug ≈ modId) пропускаем; корневой мод и обновления ставим всегда.
    let upgrades: HashSet<String> = plan.extra.iter().filter_map(|k| k.strip_prefix("mrn:")).map(|p| format!("mr:{p}")).collect();
    let mut to_get = Vec::new();
    for pick in picks {
        let id = pick.key.split(':').nth(1).unwrap_or_default();
        let slug = titles.get(&format!("slug:{id}")).map(|s| norm(s));
        if pick.key != root && !upgrades.contains(&pick.key) && slug.is_some_and(|s| present.contains(&s)) {
            result.skipped.push(title(&pick.key));
            continue;
        }
        to_get.push(pick);
    }

    // Скачиваем во временную папку и копируем через content::add_files (там же проверка, что это мод).
    let staging = dir.join(".vorda").join(format!("staging-{}", util::time_ms()));
    let items: Vec<Item> = to_get
        .iter()
        .map(|p| Item {
            urls: vec![p.url.clone()],
            dest: staging.join(&p.file_name),
            expect: Expect { sha1: Some(p.sha1.clone()), size: Some(p.size).filter(|s| *s > 0), sha256: None },
            label: p.file_name.clone(),
        })
        .collect();
    let downloaded = net::download_all(items, 6, cancel, Arc::new(|_, _, _, _| {})).await;
    if let Err(e) = downloaded {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }
    let paths: Vec<_> = to_get.iter().map(|p| staging.join(&p.file_name)).collect();
    let root_file = to_get.iter().find(|p| p.key == root).map(|p| p.file_name.clone());
    let root_sha1 = to_get.iter().find(|p| p.key == root && root.starts_with("mr:")).map(|p| p.sha1.clone());
    let batch: HashMap<String, String> = to_get.iter().filter_map(|p| Some((p.file_name.clone(), p.key.strip_prefix("mr:")?.to_string()))).collect();
    let d = dir.to_path_buf();
    let loader_owned = loader.to_string();
    let mc = minecraft.clone();
    let replace = plan.replace.clone();
    let outcome = tokio::task::spawn_blocking(move || -> Res<ModInstallResult> {
        let result = place(&d, &paths, &loader_owned, &mc, &present, root_file.as_deref(), &replace);
        let _ = std::fs::remove_dir_all(staging);
        result
    })
    .await
    .map_err(|_| "Установка мода прервалась.")??;
    result.added = outcome.added;
    result.skipped.extend(outcome.skipped);
    result.wrong_loader = outcome.wrong_loader;
    result.missing = outcome.missing;
    result.conflicts = outcome.conflicts;
    result.issues = outcome.issues;
    result.ok = outcome.ok;
    result.upgraded = outcome.upgraded;
    result.retry = Retry { root_sha1, batch, ..outcome.retry };
    result.message = if !outcome.message.is_empty() {
        outcome.message
    } else if !result.missing.is_empty() {
        format!("Не хватает: {} — добавленное откатено, сборка не изменена.", result.missing.join(", "))
    } else if result.added.is_empty() {
        "Ничего не добавлено: всё нужное уже есть в сборке.".into()
    } else if !result.upgraded.is_empty() {
        format!("Добавлено модов: {}. Обновлены под новый мод: {}.", result.added.len(), result.upgraded.join(", "))
    } else {
        format!("Добавлено модов: {}.", result.added.len())
    };
    Ok(result)
}

/// Копирует моды в сборку, отсеивает чужой загрузчик и дубли, проверяет совместимость; при любом fatal — откат.
/// Файлы, имя которых уже есть в сборке, не перезаписываются (иначе откат удалил бы прежний мод игрока).
/// `replace` — файлы сборки, которые меняются на новые версии из `paths`: они отходят в сторону на время
/// проверки и возвращаются на место, если с новыми модами сборка не сходится.
pub fn place(dir: &Path, paths: &[std::path::PathBuf], loader: &str, minecraft: &str, present: &HashSet<String>, root_file: Option<&str>, replace: &[String]) -> Res<ModInstallResult> {
    if loader.is_empty() {
        return Err("В ванильную сборку моды не ставятся — создай сборку с Fabric, Forge, NeoForge или Quilt.".into());
    }
    let mods = dir.join("mods");
    let backup = dir.join(".vorda").join(format!("replaced-{}", util::time_ms()));
    let mut present = present.clone();
    let mut moved: Vec<(String, String)> = Vec::new();
    if !replace.is_empty() {
        let index = content::mods_index(dir)?;
        for file in replace {
            let Some(item) = index.iter().find(|i| &i.file == file && i.enabled) else { continue };
            if !util::valid_file_name(file) || std::fs::create_dir_all(&backup).is_err() {
                continue;
            }
            if std::fs::rename(mods.join(file), backup.join(file)).is_ok() {
                if let Some(id) = item.mod_id.as_deref() {
                    present.remove(&norm(id));
                }
                moved.push((file.clone(), item.name.clone()));
            }
        }
    }
    let outcome = place_checked(dir, paths, loader, minecraft, &present, root_file);
    let keep_new = matches!(&outcome, Ok(r) if r.ok);
    let mut restored = true;
    if !keep_new {
        for (file, _) in &moved {
            restored &= std::fs::rename(backup.join(file), mods.join(file)).is_ok();
        }
    }
    // Не вернулся прежний файл — папку не удаляем: мод игрока не должен пропасть.
    if restored {
        let _ = std::fs::remove_dir_all(&backup);
    }
    let mut result = outcome?;
    if keep_new {
        result.upgraded = moved.into_iter().map(|(_, name)| name).collect();
    }
    Ok(result)
}

fn place_checked(dir: &Path, paths: &[std::path::PathBuf], loader: &str, minecraft: &str, present: &HashSet<String>, root_file: Option<&str>) -> Res<ModInstallResult> {
    let mut result = ModInstallResult::default();
    let mods = dir.join("mods");
    let taken = |name: &str| mods.join(name).exists() || mods.join(format!("{name}.disabled")).exists();
    let mut fresh = Vec::new();
    for path in paths {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if taken(&name) {
            result.skipped.push(name);
        } else {
            fresh.push(path.clone());
        }
    }
    let added = if fresh.is_empty() { Vec::new() } else { content::add_files(dir, ContentKind::Mods, &fresh)? };
    let fits = compatible_loaders(loader, minecraft);
    let mut kept = Vec::new();
    let mut root_rejected = false;
    for item in added {
        // jar без описания под загрузчик (пустой список) — тоже не мод для этой сборки.
        let wrong = item.loaders.is_empty() || !item.loaders.iter().any(|l| fits.contains(&l.as_str()));
        let duplicate = item.mod_id.as_deref().map(norm).is_some_and(|id| present.contains(&id));
        if wrong {
            let _ = content::remove(dir, ContentKind::Mods, &item.file);
            if root_file == Some(item.file.as_str()) {
                root_rejected = true;
            }
            result.wrong_loader.push(item.name.clone());
        } else if duplicate {
            let _ = content::remove(dir, ContentKind::Mods, &item.file);
            result.skipped.push(item.name.clone());
        } else {
            kept.push(item);
        }
    }
    let rollback = |kept: &[content::ContentItem]| {
        for item in kept {
            let _ = content::remove(dir, ContentKind::Mods, &item.file);
        }
    };
    if root_rejected {
        rollback(&kept);
        result.message = format!("{} — мод не для этой сборки ({loader}, Minecraft {minecraft}). Ничего не поставлено.", result.wrong_loader.join(", "));
        return Ok(result);
    }
    // Полная проверка сборки с новыми модами.
    let manifest = library::read_manifest(dir)?;
    let lv = crate::runtime::parse_loader_spec(manifest.get("loader").and_then(Value::as_str)).ok().flatten().and_then(|(_, v)| v).unwrap_or_default();
    let info = content::PackInfo { minecraft: minecraft.into(), loader: loader.into(), loader_version: lv, java_major: crate::compat::java_for(minecraft) };
    let issues = content::verify(dir, &info)?;
    let ours: HashSet<String> = kept.iter().map(|i| i.name.clone()).chain(kept.iter().map(|i| i.file.clone())).collect();
    let mine: Vec<content::Issue> = issues.into_iter().filter(|i| i.mods.iter().any(|m| ours.contains(m))).collect();
    if mine.iter().any(|i| i.severity == "fatal") {
        rollback(&kept);
        // Подсказки следующей попытке: корень упёрся в чужой запрет или версию зависимости; чья версия не устроила.
        let root_name = root_file.and_then(|f| kept.iter().find(|i| i.file == f)).map(|i| i.name.clone());
        let fatal = || mine.iter().filter(|i| i.severity == "fatal");
        result.retry.root_clash = root_name.as_ref().is_some_and(|r| fatal().any(|i| matches!(i.kind.as_str(), "breaks" | "dependency-version") && i.mods.contains(r)));
        let mut pack: Option<Vec<content::ContentItem>> = None;
        // Устаревший — тот, чья версия не устроила: поставщик зависимости или мод под чужим запретом `breaks`
        // (Poly+ зависимостью EmoteCraft Oneclient Compat). Корень сюда не входит — для него другая версия корня.
        let outdated = fatal().filter_map(|i| match (i.kind.as_str(), i.mods.as_slice()) {
            ("dependency-version", [needs, provider]) if ours.contains(needs) => Some(provider),
            ("breaks", [_, broken]) => Some(broken),
            _ => None,
        });
        for provider in outdated.filter(|p| Some(*p) != root_name.as_ref()) {
            let file = match kept.iter().find(|k| &k.name == provider) {
                Some(k) => Some(k.file.clone()),
                None => pack.get_or_insert_with(|| content::mods_index(dir).unwrap_or_default()).iter().find(|p| &p.name == provider && p.enabled).map(|p| p.file.clone()),
            };
            if let Some(file) = file.filter(|f| !result.retry.outdated.contains(f)) {
                result.retry.outdated.push(file);
            }
        }
        result.missing = mine
            .iter()
            .filter(|i| i.kind == "missing-dependency")
            .filter_map(|i| i.detail.strip_prefix("Не хватает мода ").and_then(|d| d.split(':').next()).map(str::to_owned))
            .collect();
        result.conflicts = mine.iter().filter(|i| i.kind == "breaks" || i.kind == "duplicate").map(|i| i.detail.clone()).collect();
        result.message = format!(
            "Сборка не изменена: {}",
            mine.iter().filter(|i| i.severity == "fatal").map(|i| i.detail.clone()).collect::<Vec<_>>().join(" ")
        );
        result.issues = mine;
        return Ok(result);
    }
    result.conflicts = mine.iter().filter(|i| i.kind == "conflict" || i.kind == "breaks").map(|i| i.detail.clone()).collect();
    result.issues = mine;
    result.ok = !kept.is_empty();
    result.added = kept.into_iter().map(|i| i.file).collect();
    Ok(result)
}

/// Проверка перетащенных вручную модов: чужой загрузчик → убрать и сказать какой.
pub fn reject_foreign(dir: &Path, items: Vec<content::ContentItem>) -> Res<Vec<content::ContentItem>> {
    let manifest = library::read_manifest(dir)?;
    let minecraft = manifest.get("minecraft").and_then(Value::as_str).unwrap_or_default().to_string();
    let Some((kind, _)) = crate::runtime::parse_loader_spec(manifest.get("loader").and_then(Value::as_str))? else {
        for item in &items {
            let _ = content::remove(dir, ContentKind::Mods, &item.file);
        }
        return Err("Это сборка без загрузчика (чистый Minecraft) — моды в ней не загрузятся. Создай сборку с Fabric, Forge, NeoForge или Quilt.".into());
    };
    let fits = compatible_loaders(kind.id(), &minecraft);
    let (good, bad): (Vec<_>, Vec<_>) = items.into_iter().partition(|i| !i.loaders.is_empty() && i.loaders.iter().any(|l| fits.contains(&l.as_str())));
    if bad.is_empty() {
        return Ok(good);
    }
    for item in &bad {
        let _ = content::remove(dir, ContentKind::Mods, &item.file);
    }
    Err(format!(
        "{} — мод для другого загрузчика, а сборка на {}. Возьми версию под {}.",
        bad.iter().map(|i| i.name.clone()).collect::<Vec<_>>().join(", "),
        kind.title(),
        kind.title()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn jar(path: &Path, fabric_json: &str) {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        zip.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(fabric_json.as_bytes()).unwrap();
        zip.finish().unwrap();
    }

    fn forge_jar(path: &Path, id: &str) {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        zip.start_file("META-INF/mods.toml", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(format!("modLoader=\"javafml\"\nloaderVersion=\"[47,)\"\n[[mods]]\nmodId=\"{id}\"\nversion=\"1.0\"\ndisplayName=\"{id}\"\n").as_bytes()).unwrap();
        zip.finish().unwrap();
    }

    fn pack(loader: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("p");
        std::fs::create_dir_all(dir.join("mods")).unwrap();
        std::fs::write(dir.join(library::MANIFEST), format!(r#"{{"name":"P","minecraft":"1.20.1","loader":"{loader}"}}"#)).unwrap();
        (tmp, dir)
    }

    #[test]
    fn loaders_that_fit() {
        assert_eq!(compatible_loaders("quilt", "1.20.1"), vec!["quilt", "fabric"]);
        assert_eq!(compatible_loaders("neoforge", "1.20.1"), vec!["neoforge", "forge"]);
        assert_eq!(compatible_loaders("neoforge", "1.21.1"), vec!["neoforge"]);
    }

    #[test]
    fn place_rejects_foreign_loader_and_rolls_back_missing_deps() {
        let (tmp, dir) = pack("fabric-0.16.10");
        let incoming = tmp.path().join("in");
        std::fs::create_dir_all(&incoming).unwrap();
        jar(&incoming.join("good.jar"), r#"{"schemaVersion":1,"id":"good","version":"1.0","name":"Good"}"#);
        jar(&incoming.join("needy.jar"), r#"{"schemaVersion":1,"id":"needy","version":"1.0","name":"Needy","depends":{"absent_lib":"*"}}"#);
        forge_jar(&incoming.join("forgeonly.jar"), "forgeonly");
        let paths = vec![incoming.join("good.jar"), incoming.join("forgeonly.jar")];
        let result = place(&dir, &paths, "fabric", "1.20.1", &HashSet::new(), None, &[]).unwrap();
        assert_eq!(result.added, vec!["good.jar".to_string()]);
        assert_eq!(result.wrong_loader.len(), 1);
        assert!(!dir.join("mods").join("forgeonly.jar").exists());
        // Мод без своей зависимости — откат, сборка не меняется.
        let result = place(&dir, &[incoming.join("needy.jar")], "fabric", "1.20.1", &HashSet::new(), None, &[]).unwrap();
        assert_eq!(result.missing, vec!["absent_lib".to_string()]);
        assert!(!result.ok && result.issues.iter().any(|i| i.severity == "fatal"));
        assert!(!dir.join("mods").join("needy.jar").exists());
        // Дубль по modId — не ставится второй раз.
        let present = HashSet::from(["good".to_string()]);
        std::fs::copy(incoming.join("good.jar"), incoming.join("good-copy.jar")).unwrap();
        let result = place(&dir, &[incoming.join("good-copy.jar")], "fabric", "1.20.1", &present, None, &[]).unwrap();
        assert!(result.added.is_empty() && result.skipped.len() == 1);
    }

    #[test]
    fn hard_breaks_duplicates_root_rejection_and_existing_names() {
        let (tmp, dir) = pack("fabric-0.16.10");
        let incoming = tmp.path().join("in");
        std::fs::create_dir_all(&incoming).unwrap();
        // Уже стоящий мод игрока с тем же именем файла не перезаписывается и не удаляется откатом.
        jar(&dir.join("mods").join("same.jar"), r#"{"schemaVersion":1,"id":"mine","version":"1.0","name":"Mine"}"#);
        jar(&incoming.join("same.jar"), r#"{"schemaVersion":1,"id":"theirs","version":"2.0","name":"Theirs"}"#);
        let result = place(&dir, &[incoming.join("same.jar")], "fabric", "1.20.1", &HashSet::new(), None, &[]).unwrap();
        assert_eq!(result.skipped, vec!["same.jar".to_string()]);
        assert!(dir.join("mods").join("same.jar").exists());
        // Жёсткий breaks с модом сборки — откат, ok=false.
        jar(&incoming.join("breaker.jar"), r#"{"schemaVersion":1,"id":"breaker","version":"1.0","name":"Breaker","breaks":{"mine":"*"}}"#);
        let result = place(&dir, &[incoming.join("breaker.jar")], "fabric", "1.20.1", &HashSet::new(), None, &[]).unwrap();
        assert!(!result.ok && result.issues.iter().any(|i| i.kind == "breaks" && i.severity == "fatal"), "{result:?}");
        assert!(!dir.join("mods").join("breaker.jar").exists());
        // Второй файл с тем же modId другого мода — дубль, откат.
        jar(&incoming.join("clone.jar"), r#"{"schemaVersion":1,"id":"mine","version":"3.0","name":"Clone"}"#);
        let result = place(&dir, &[incoming.join("clone.jar")], "fabric", "1.20.1", &HashSet::new(), None, &[]).unwrap();
        assert!(!result.ok && result.issues.iter().any(|i| i.kind == "duplicate"), "{result:?}");
        assert!(!dir.join("mods").join("clone.jar").exists());
        // Корневой мод не для этого загрузчика — его зависимость тоже не ставится.
        forge_jar(&incoming.join("root.jar"), "rootmod");
        jar(&incoming.join("dep.jar"), r#"{"schemaVersion":1,"id":"dep","version":"1.0","name":"Dep"}"#);
        let result = place(&dir, &[incoming.join("root.jar"), incoming.join("dep.jar")], "fabric", "1.20.1", &HashSet::new(), Some("root.jar"), &[]).unwrap();
        assert!(!result.ok && result.added.is_empty(), "{result:?}");
        assert!(!dir.join("mods").join("dep.jar").exists());
        // Ванильная сборка модов не принимает.
        assert!(place(&dir, &[incoming.join("dep.jar")], "", "1.20.1", &HashSet::new(), None, &[]).is_err());
    }

    fn pack_mc(minecraft: &str, loader: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("p");
        std::fs::create_dir_all(dir.join("mods")).unwrap();
        std::fs::create_dir_all(tmp.path().join("in")).unwrap();
        std::fs::write(dir.join(library::MANIFEST), format!(r#"{{"name":"P","minecraft":"{minecraft}","loader":"{loader}"}}"#)).unwrap();
        (tmp, dir)
    }

    #[test]
    fn fabric_api_modules_resolve_to_fabric_api() {
        let fapi = Some(format!("mr:{FABRIC_API}"));
        for id in ["fabric-command-api-v2", "fabric-api-base", "fabric_networking_api_v1", "fabric-renderer-indigo", "fabric", "fabric-api", "fabric_api"] {
            assert_eq!(provider_of(id, "fabric"), fapi, "{id}");
            assert_eq!(provider_of(id, "quilt"), fapi, "{id}");
        }
        // Чужие моды с похожим именем и Forge (там это Forgified Fabric API под Connector) — не Fabric API.
        for id in ["fabric-language-kotlin", "fabric-permissions-api-v0", "fabricloader", "fabric-loader", "emotecraft", "fabric-", "fabric-v2"] {
            assert_eq!(provider_of(id, "fabric"), None, "{id}");
        }
        assert_eq!(provider_of("fabric-command-api-v2", "forge"), None);
        assert_eq!(provider_of("fabric-command-api-v2", "neoforge"), None);
    }

    #[test]
    fn release_first_then_newest_versions() {
        let vs: Vec<Value> = serde_json::from_str(r#"[{"id":"a","version_type":"beta"},{"id":"b","version_type":"release"},{"id":"c","version_type":"alpha"}]"#).unwrap();
        let ids = |newest| preferred(&vs, newest).iter().map(|v| v["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(ids(false), ["b", "a", "c"]);
        assert_eq!(ids(true), ["a", "b", "c"]);
    }

    /// Владелец 06.12, «M2» (Minecraft 26.3 Fabric): Emotecraft и Player Animation Library требуют модули
    /// Fabric API (fabric-command-api-v2 …), а сам Fabric API на Modrinth не указывают. Без него — откат с
    /// недостающими модулями, которые `provider_of` сводит к Fabric API; с ним (вложенные jar) — встаёт.
    /// EBTE раньше Emotecraft: ждёт (`waits_for_dependency`) и встаёт после.
    #[test]
    fn emotecraft_without_fabric_api_gets_it_and_cart_order_does_not_matter() {
        let (tmp, dir) = pack_mc("1.20.1", "fabric-0.16.10");
        let incoming = tmp.path().join("in");
        let module = |id: &str, v: &str| fabric_mod(id, v, "{}");
        let fapi = crate::content::tests::jar(&[
            ("fabric.mod.json", br#"{"schemaVersion":1,"id":"fabric-api","version":"0.169.0+26.3","name":"Fabric API","jars":[{"file":"META-INF/jars/fabric-command-api-v2-3.1.5+12f409e25d.jar"},{"file":"META-INF/jars/fabric-resource-loader-v1-1.0.0+aa.jar"}]}"#),
            ("META-INF/jars/fabric-command-api-v2-3.1.5+12f409e25d.jar", &module("fabric-command-api-v2", "3.1.5+12f409e25d")),
            ("META-INF/jars/fabric-resource-loader-v1-1.0.0+aa.jar", &module("fabric-resource-loader-v1", "1.0.0+aa")),
        ]);
        std::fs::write(incoming.join("fabric-api-0.169.0+26.3.jar"), fapi).unwrap();
        std::fs::write(incoming.join("pal.jar"), fabric_mod("player_animation_library", "1.2.10+mc.26.3", r#"{"fabric-resource-loader-v1":"*","fabric-command-api-v2":"*"}"#)).unwrap();
        std::fs::write(incoming.join("emotecraft.jar"), fabric_mod("emotecraft", "3.5.0-b.build.179", r#"{"fabric-command-api-v2":"*","player_animation_library":">=1.2.7+mc.26.3"}"#)).unwrap();
        std::fs::write(incoming.join("ebte.jar"), fabric_mod("ebte", "1.0.0", r#"{"emotecraft":"*"}"#)).unwrap();
        let at = |n: &str| incoming.join(n);

        // EBTE первым в корзине: Emotecraft ещё нет — откат, но такой мод ждёт и повторяется после остальных.
        let r = place(&dir, &[at("ebte.jar")], "fabric", "1.20.1", &HashSet::new(), Some("ebte.jar"), &[]).unwrap();
        assert!(!r.ok && r.missing == ["emotecraft"], "{r:?}");
        assert!(crate::content_catalog::waits_for_dependency(&r));
        assert!(!dir.join("mods/ebte.jar").exists());

        // Emotecraft + PAL без Fabric API: откат, не хватает только модулей Fabric API.
        let r = place(&dir, &[at("emotecraft.jar"), at("pal.jar")], "fabric", "1.20.1", &HashSet::new(), Some("emotecraft.jar"), &[]).unwrap();
        assert!(!r.ok && !r.missing.is_empty(), "{r:?}");
        assert!(r.missing.iter().all(|id| provider_of(id, "fabric") == Some(format!("mr:{FABRIC_API}"))), "{r:?}");
        assert!(!dir.join("mods/emotecraft.jar").exists() && !dir.join("mods/pal.jar").exists());

        // Следующая попытка с Fabric API — встаёт целиком.
        let r = place(&dir, &[at("emotecraft.jar"), at("pal.jar"), at("fabric-api-0.169.0+26.3.jar")], "fabric", "1.20.1", &HashSet::new(), Some("emotecraft.jar"), &[]).unwrap();
        assert!(r.ok && r.added.len() == 3, "{r:?}");

        // Повтор EBTE после остальных — встаёт.
        let r = place(&dir, &[at("ebte.jar")], "fabric", "1.20.1", &HashSet::new(), Some("ebte.jar"), &[]).unwrap();
        assert!(r.ok, "{r:?}");

        // Мод с по-настоящему недостающей зависимостью по-прежнему откатывается целиком.
        std::fs::write(incoming.join("needy.jar"), fabric_mod("needy", "1.0", r#"{"absent_lib":"*"}"#)).unwrap();
        let r = place(&dir, &[at("needy.jar")], "fabric", "1.20.1", &HashSet::new(), Some("needy.jar"), &[]).unwrap();
        assert!(!r.ok && r.missing == ["absent_lib"] && provider_of("absent_lib", "fabric").is_none());
        assert!(!dir.join("mods/needy.jar").exists());
    }

    fn fabric_mod(id: &str, version: &str, depends: &str) -> Vec<u8> {
        fabric_mod_x(id, id, version, depends, "")
    }

    fn fabric_mod_x(id: &str, name: &str, version: &str, depends: &str, extra: &str) -> Vec<u8> {
        let json = format!(r#"{{"schemaVersion":1,"id":"{id}","version":"{version}","name":"{name}","depends":{depends}{extra}}}"#);
        crate::content::tests::jar(&[("fabric.mod.json", json.as_bytes())])
    }

    /// «OneConfig не работает вместе с PolyPlus» (владелец 06.12): OneConfig 1.11.0 запрещает `polyplus <2.3.0`,
    /// Poly+ 2.6.1 требует `oneconfigv1 >=1.11.0`. Старая версия Poly+ — корень упёрся в запрет (берём другую);
    /// новая при OneConfig 1.10.3 — тот устарел: обновляется, а при неудаче возвращается на место.
    #[test]
    fn polyplus_with_old_oneconfig_upgrades_it_or_restores_it() {
        let (tmp, dir) = pack_mc("1.20.1", "fabric-0.16.10");
        let incoming = tmp.path().join("in");
        let oneconfig = |v: &str| fabric_mod_x("oneconfig", "OneConfig", v, "{}", r#","provides":["oneconfigv1","oneconfigbootstrap"],"breaks":{"polydium":"<1.2.0","polyplus":"<2.3.0"}"#);
        std::fs::write(dir.join("mods/OneConfig-26.3-fabric-1.10.3.jar"), oneconfig("1.10.3")).unwrap();
        std::fs::write(incoming.join("OneConfig-26.3-fabric-1.11.0.jar"), oneconfig("1.11.0")).unwrap();
        std::fs::write(incoming.join("polyplus-2.2.0.jar"), fabric_mod_x("polyplus", "PolyPlus", "2.2.0", r#"{"oneconfigv1":">=1.9.0"}"#, "")).unwrap();
        std::fs::write(incoming.join("polyplus-2.6.1+26.3.jar"), fabric_mod_x("polyplus", "PolyPlus", "2.6.1", r#"{"oneconfigv1":">=1.11.0"}"#, "")).unwrap();
        std::fs::write(incoming.join("polyplus-9.jar"), fabric_mod_x("polyplus", "PolyPlus", "9.0.0", r#"{"oneconfigv1":">=9"}"#, "")).unwrap();
        let at = |n: &str| incoming.join(n);
        let present = HashSet::from(["oneconfig".to_string()]);

        // Старый Poly+ запрещён OneConfig — корень упёрся в breaks: следующей попыткой берётся другая его версия.
        let r = place(&dir, &[at("polyplus-2.2.0.jar")], "fabric", "1.20.1", &present, Some("polyplus-2.2.0.jar"), &[]).unwrap();
        assert!(!r.ok && r.retry.root_clash && r.retry.outdated.is_empty() && r.issues.iter().any(|i| i.kind == "breaks"), "{r:?}");
        // Тот же старый Poly+ зависимостью другого мода (EmoteCraft Oneclient Compat) — устарел он, а не корень.
        std::fs::write(incoming.join("compat.jar"), fabric_mod_x("emotecraft_oneclient_compat", "EmoteCraft Oneclient Compat", "1.0", r#"{"polyplus":"*"}"#, "")).unwrap();
        let r = place(&dir, &[at("compat.jar"), at("polyplus-2.2.0.jar")], "fabric", "1.20.1", &present, Some("compat.jar"), &[]).unwrap();
        assert!(!r.ok && !r.retry.root_clash && r.retry.outdated == ["polyplus-2.2.0.jar"], "{r:?}");
        assert!(!dir.join("mods/compat.jar").exists());
        // Новый Poly+ запретом не задет; ему мал OneConfig 1.10.3 — тот помечен устаревшим.
        let r = place(&dir, &[at("polyplus-2.6.1+26.3.jar")], "fabric", "1.20.1", &present, Some("polyplus-2.6.1+26.3.jar"), &[]).unwrap();
        assert!(!r.ok && !r.issues.iter().any(|i| i.kind == "breaks"), "{r:?}");
        assert_eq!(r.retry.outdated, ["OneConfig-26.3-fabric-1.10.3.jar"]);

        // Обновление, которое не помогает: новый OneConfig убран, прежний вернулся.
        let r = place(&dir, &[at("OneConfig-26.3-fabric-1.11.0.jar"), at("polyplus-9.jar")], "fabric", "1.20.1", &present, Some("polyplus-9.jar"), &["OneConfig-26.3-fabric-1.10.3.jar".into()]).unwrap();
        assert!(!r.ok && r.upgraded.is_empty(), "{r:?}");
        assert!(dir.join("mods/OneConfig-26.3-fabric-1.10.3.jar").exists());
        assert!(!dir.join("mods/OneConfig-26.3-fabric-1.11.0.jar").exists() && !dir.join("mods/polyplus-9.jar").exists());

        // Обновление OneConfig 1.10.3 → 1.11.0 вместе с Poly+ 2.6.1 — встаёт, прежний файл убран.
        let r = place(&dir, &[at("OneConfig-26.3-fabric-1.11.0.jar"), at("polyplus-2.6.1+26.3.jar")], "fabric", "1.20.1", &present, Some("polyplus-2.6.1+26.3.jar"), &["OneConfig-26.3-fabric-1.10.3.jar".into()]).unwrap();
        assert!(r.ok && r.upgraded == ["OneConfig"], "{r:?}");
        assert!(!dir.join("mods/OneConfig-26.3-fabric-1.10.3.jar").exists());
        assert!(dir.join("mods/OneConfig-26.3-fabric-1.11.0.jar").exists() && dir.join("mods/polyplus-2.6.1+26.3.jar").exists());
        assert!(!dir.join(".vorda").read_dir().unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with("replaced-")));
    }

    /// Настоящие jar сборки «M2» (Minecraft 26.3 Fabric): `VORDA_M2_MODS=<папка>` — иначе тест ничего не делает.
    /// Emotecraft и PAL раньше Fabric API → не хватает только модулей Fabric API; с ним всё встаёт, запрет
    /// OneConfig на Poly+ не срабатывает.
    #[test]
    fn real_m2_jars() {
        let Ok(src) = std::env::var("VORDA_M2_MODS") else { return };
        let (tmp, dir) = pack_mc("26.3", "fabric-0.19.5");
        let jars: Vec<std::path::PathBuf> = std::fs::read_dir(&src).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "jar")).collect();
        let named = |prefix: &str| jars.iter().find(|p| p.file_name().unwrap().to_string_lossy().to_ascii_lowercase().starts_with(prefix)).unwrap().clone();
        let _ = tmp;
        let (emote, pal, fapi) = (named("emotecraft"), named("playeranimation"), named("fabric-api"));
        let r = place(&dir, &[emote.clone(), pal.clone()], "fabric", "26.3", &HashSet::new(), None, &[]).unwrap();
        assert!(!r.ok && !r.missing.is_empty() && r.missing.iter().all(|id| provider_of(id, "fabric").is_some()), "{r:?}");
        let r = place(&dir, &[emote, pal, fapi], "fabric", "26.3", &HashSet::new(), None, &[]).unwrap();
        assert!(r.ok, "{r:?}");
        let rest: Vec<_> = ["fabric-language-kotlin", "polycompose", "oneconfig", "mossylib"].iter().map(|p| named(p)).collect();
        let r = place(&dir, &rest, "fabric", "26.3", &HashSet::new(), None, &[]).unwrap();
        assert!(r.ok, "{r:?}");
        let r = place(&dir, &[named("polyplus")], "fabric", "26.3", &HashSet::new(), None, &[]).unwrap();
        assert!(r.ok && !r.issues.iter().any(|i| i.kind == "breaks"), "{r:?}");
        let fatal: Vec<_> = content::verify(&dir, &content::PackInfo { minecraft: "26.3".into(), loader: "fabric".into(), loader_version: "0.19.5".into(), java_major: 25 }).unwrap().into_iter().filter(|i| i.severity == "fatal").collect();
        assert!(fatal.is_empty(), "{fatal:?}");
    }

    #[test]
    fn manual_drop_of_a_forge_mod_into_fabric_pack_is_refused() {
        let (tmp, dir) = pack("fabric-0.16.10");
        let incoming = tmp.path().join("forge.jar");
        forge_jar(&incoming, "forgeonly");
        let items = content::add_files(&dir, ContentKind::Mods, &[incoming]).unwrap();
        let error = reject_foreign(&dir, items).unwrap_err();
        assert!(error.contains("другого загрузчика"), "{error}");
        assert!(!dir.join("mods").join("forge.jar").exists());
    }
}
