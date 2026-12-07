//! Установка сборок (BRIDGE §6): VORDA mrpack, Modrinth, CurseForge (через прокси сайта), файл с диска.
//! Каждый файл сверяется по SHA-1; если CurseForge не отдаёт файл, тот же файл (тот же SHA-1) берётся с Modrinth.
//! Сборка собирается во временной папке и публикуется переименованием — оборванная установка не оставляет полусборку.
use crate::account::Accounts;
use crate::catalog::Catalog;
use crate::library::{self, BlockedFile};
use crate::net::{self, Expect, Item};
use crate::runtime::Layout;
use crate::util::{self, Cancel, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", rename_all_fields = "camelCase")]
pub enum Source {
    Catalog { id: String },
    Curseforge { project_id: u64, file_id: Option<u64> },
    Modrinth { project_id: String, version_id: Option<String> },
    File { path: String },
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub job_id: String,
    pub title: String,
    pub slug: Option<String>,
    pub catalog_id: Option<String>,
    pub stage: String,
    pub done: u64,
    pub total: u64,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub file: Option<String>,
    pub speed_bps: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Done {
    pub job_id: String,
    pub ok: bool,
    pub slug: Option<String>,
    pub catalog_id: Option<String>,
    pub error: Option<String>,
    pub canceled: bool,
    pub blocked: Vec<BlockedFile>,
    pub substituted: usize,
    /// Сбой загрузки (хост и адрес) — для автоотчёта.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<crate::net::Failure>,
    /// Часть файлов скачана через зеркало VORDA.
    pub via_mirror: bool,
    /// Проверка совместимости модов после установки.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verify: Option<Value>,
}

/// Идущие установки.
#[derive(Clone, Default)]
pub struct Jobs(Arc<Mutex<HashMap<String, (Cancel, Progress)>>>);

impl Jobs {
    pub fn list(&self) -> Vec<Progress> {
        self.0.lock().map(|m| m.values().map(|(_, p)| p.clone()).collect()).unwrap_or_default()
    }
    pub fn cancel(&self, job: &str) -> bool {
        self.0.lock().ok().and_then(|m| m.get(job).map(|(c, _)| c.cancel())).is_some()
    }
    /// Регистрирует задачу; ключ дедупликации — источник (одну сборку не ставим дважды одновременно).
    pub fn start(&self, job: &str, title: &str, catalog_id: Option<String>) -> Res<Cancel> {
        let mut map = self.0.lock().map_err(|_| "Список загрузок недоступен.")?;
        if map.contains_key(job) {
            return Err("Эта сборка уже скачивается.".into());
        }
        if map.len() >= 3 {
            return Err("Одновременно можно ставить до трёх сборок. Дождись окончания одной из них.".into());
        }
        let cancel = Cancel::new();
        let progress = Progress { job_id: job.into(), title: title.into(), catalog_id, stage: "info".into(), ..Progress::default() };
        map.insert(job.into(), (cancel.clone(), progress));
        Ok(cancel)
    }
    pub fn update(&self, progress: &Progress) {
        if let Ok(mut map) = self.0.lock() {
            if let Some(slot) = map.get_mut(&progress.job_id) {
                slot.1 = progress.clone();
            }
        }
    }
    pub fn finish(&self, job: &str) {
        if let Ok(mut map) = self.0.lock() {
            map.remove(job);
        }
    }
}

/// Отправка прогресса с ограничением частоты и расчётом скорости.
#[derive(Clone)]
pub struct Reporter {
    base: Arc<Mutex<Progress>>,
    send: Arc<dyn Fn(&Progress) + Send + Sync>,
    last: Arc<AtomicU64>,
    started: u64,
}

impl Reporter {
    pub fn new(progress: Progress, send: impl Fn(&Progress) + Send + Sync + 'static) -> Self {
        Self { base: Arc::new(Mutex::new(progress)), send: Arc::new(send), last: Arc::new(AtomicU64::new(0)), started: util::time_ms() }
    }
    pub fn set(&self, change: impl FnOnce(&mut Progress), force: bool) {
        let Ok(mut p) = self.base.lock() else { return };
        change(&mut p);
        let now = util::time_ms();
        let elapsed = now.saturating_sub(self.started).max(1);
        p.speed_bps = p.bytes_done * 1000 / elapsed;
        if force || now.saturating_sub(self.last.load(Ordering::Relaxed)) >= 200 {
            self.last.store(now, Ordering::Relaxed);
            (self.send)(&p);
        }
    }
    pub fn stage(&self, stage: &str, done: u64, total: u64) {
        self.set(|p| {
            p.stage = stage.into();
            p.done = done;
            p.total = total;
        }, true);
    }
    pub fn snapshot(&self) -> Progress {
        self.base.lock().map(|p| p.clone()).unwrap_or_default()
    }
}

/// Файл сборки для скачивания.
#[derive(Clone, Debug)]
struct Remote {
    path: PathBuf,
    rel: String,
    urls: Vec<String>,
    sha1: String,
    sha256: Option<String>,
    size: u64,
}

/// Что получилось после разбора архива.
struct Plan {
    name: String,
    minecraft: String,
    loader: Option<String>,
    files: Vec<Remote>,
    overrides: Vec<(String, PathBuf)>,
    blocked: Vec<BlockedFile>,
    substituted: usize,
    manifest: Map<String, Value>,
    index_name: &'static str,
    index_bytes: Vec<u8>,
}

const FOLDERS: &[(u64, &str)] = &[(12, "resourcepacks"), (6552, "shaderpacks"), (6945, "datapacks"), (17, "saves")];

fn folder_for(class_id: Option<u64>) -> &'static str {
    class_id.and_then(|c| FOLDERS.iter().find(|(id, _)| *id == c).map(|(_, f)| *f)).unwrap_or("mods")
}

type Overrides = Vec<(String, PathBuf)>;
type Zip = zip::ZipArchive<std::io::BufReader<std::fs::File>>;

fn open_zip(path: &Path) -> Res<Zip> {
    let file = std::fs::File::open(path).map_err(|_| "Не удалось открыть архив сборки.")?;
    zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(|_| "Архив сборки повреждён.".into())
}

fn read_zip_entry(archive: &mut Zip, name: &str, limit: u64) -> Option<Vec<u8>> {
    let mut entry = archive.by_name(name).ok()?;
    let mut bytes = Vec::new();
    (&mut entry).take(limit + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= limit).then_some(bytes)
}

/// Служебные места сборки, куда файлы сборки писать нельзя: `.vorda` (настройки, Java, link-host.json — иначе сборка
/// сама включила бы «друзей без лицензии» или свою Java) и описание сборки. Сравнение — как у Windows: без регистра,
/// без хвостовых точек и пробелов; короткие имена 8.3 (`VORDA~1`) тоже отказ (аудит безопасности п. 6).
fn reserved_pack_path(path: &Path) -> bool {
    let Some(first) = path.components().next() else { return true };
    let first = first.as_os_str().to_string_lossy().to_ascii_lowercase();
    let first = first.trim_end_matches(['.', ' ']);
    first == ".vorda" || first == library::MANIFEST || short_name(first)
}

/// «VORDA~1», «VORDA-~12.JSO» — короткое имя 8.3 может указывать на любую папку.
fn short_name(name: &str) -> bool {
    name.split('.').next().unwrap_or_default().rsplit_once('~').is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Записи-оверрайды архива: (имя в архиве, путь внутри сборки).
fn override_entries(archive: &mut Zip, prefixes: &[&str]) -> Res<Vec<(String, PathBuf)>> {
    let mut out = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|_| "Архив сборки повреждён.")?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().to_string();
        let Some(rest) = prefixes.iter().find_map(|p| name.strip_prefix(p)) else { continue };
        let relative = util::safe_relative(rest).ok_or_else(|| format!("В архиве недопустимый путь: {name}"))?;
        if reserved_pack_path(&relative) {
            continue;
        }
        out.push((name, relative));
    }
    if out.len() > 60_000 {
        return Err("В архиве слишком много файлов.".into());
    }
    Ok(out)
}

/// Разрешённые адреса файлов mrpack: CDN Modrinth, GitHub, CurseForge; для сборок VORDA — свой сайт
/// только в виде `/packs/files/<sha256>.<ext>`, где sha256 совпадает с хэшем файла.
fn mrpack_url(raw: &str, sha256: Option<&str>, vorda: bool) -> Option<String> {
    let url = url::Url::parse(raw).ok()?;
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() || url.port().is_some() || url.fragment().is_some() {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    if host == "playvorda.ru" {
        let ok = vorda
            && url.query().is_none()
            && url
                .path()
                .strip_prefix("/packs/files/")
                .and_then(|p| p.split_once('.'))
                .is_some_and(|(digest, ext)| Some(digest) == sha256 && matches!(ext, "jar" | "zip" | "bin"));
        return ok.then(|| url.to_string());
    }
    let allowed = host == "cdn.modrinth.com"
        || host == "github.com"
        || host == "raw.githubusercontent.com"
        || host == "objects.githubusercontent.com"
        || host == "release-assets.githubusercontent.com"
        || host == "gitlab.com"
        || host == "forgecdn.net"
        || host.ends_with(".forgecdn.net");
    allowed.then(|| url.to_string())
}

fn loader_from_deps(deps: &Map<String, Value>) -> Option<String> {
    for (key, name) in [("neoforge", "neoforge"), ("forge", "forge"), ("fabric-loader", "fabric"), ("quilt-loader", "quilt")] {
        if let Some(v) = deps.get(key).and_then(Value::as_str) {
            return Some(format!("{name}-{v}"));
        }
    }
    None
}

/// Разбор .mrpack (Modrinth и VORDA).
fn plan_mrpack(archive: &mut Zip, vorda_site: bool) -> Res<Plan> {
    let index_bytes = read_zip_entry(archive, "modrinth.index.json", 16 * 1024 * 1024).ok_or("Это не сборка Modrinth: в архиве нет modrinth.index.json.")?;
    let index: Value = serde_json::from_slice(util::strip_bom(&index_bytes)).map_err(|_| "modrinth.index.json повреждён.")?;
    if index["formatVersion"] != 1 || !index["files"].is_array() {
        return Err("Неподдерживаемый формат сборки Modrinth.".into());
    }
    let deps = index["dependencies"].as_object().cloned().unwrap_or_default();
    let minecraft = deps.get("minecraft").and_then(Value::as_str).filter(|v| crate::runtime::version::valid_version_id(v)).ok_or("В сборке не указана версия Minecraft.")?.to_string();
    let vorda = index["vorda"].as_object().filter(|_| vorda_site).cloned();
    let mut files = Vec::new();
    let mut skipped = 0;
    let mut seen = std::collections::HashSet::new();
    for f in index["files"].as_array().into_iter().flatten() {
        if f["env"]["client"] == "unsupported" {
            continue;
        }
        let rel = f["path"].as_str().unwrap_or_default();
        let sha1 = f["hashes"]["sha1"].as_str().unwrap_or_default().to_ascii_lowercase();
        let sha256 = f["hashes"]["sha256"].as_str().map(str::to_ascii_lowercase).filter(|h| util::is_hex(h, 64));
        let Some(path) = util::safe_relative(rel).filter(|p| util::is_hex(&sha1, 40) && !reserved_pack_path(p)) else {
            skipped += 1;
            continue;
        };
        if !seen.insert(path.clone()) {
            continue;
        }
        let urls: Vec<String> = f["downloads"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter_map(|u| mrpack_url(u, sha256.as_deref(), vorda.is_some()))
            .collect();
        if urls.is_empty() {
            skipped += 1;
            continue;
        }
        files.push(Remote { rel: rel.replace('\\', "/"), path, urls, sha1, sha256, size: f["fileSize"].as_u64().unwrap_or(0) });
    }
    if skipped > 0 && vorda.as_ref().is_some_and(|v| v.get("distribution").and_then(Value::as_str) == Some("exact-files")) {
        return Err("В сборке есть недоступные или неподтверждённые файлы. Установка остановлена.".into());
    }
    let overrides = override_entries(archive, &["overrides/", "client-overrides/"])?;
    let mut manifest = Map::new();
    let name = util::clean_text(index["name"].as_str().unwrap_or("Сборка"), 80);
    manifest.insert("version".into(), json!(util::clean_text(index["versionId"].as_str().unwrap_or_default(), 40)));
    let mut blocked = Vec::new();
    if let Some(v) = &vorda {
        for (key, max) in [("author", 60), ("translation", 60), ("catalogId", 60)] {
            if let Some(text) = v.get(key).and_then(Value::as_str) {
                manifest.insert(key.into(), json!(util::clean_text(text, max)));
            }
        }
        if let Some(version) = v.get("version").and_then(Value::as_str) {
            manifest.insert("version".into(), json!(util::clean_text(version, 40)));
        }
        if let Some(release) = v.get("releaseId").and_then(Value::as_str).filter(|r| r.len() <= 64 && r.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.+-".contains(&b))) {
            manifest.insert("releaseId".into(), json!(release));
        }
        if let Some(logo) = v.get("logo").and_then(Value::as_str).filter(|l| l.starts_with('/') && !l.starts_with("//")) {
            manifest.insert("logo".into(), json!(format!("{}{logo}", net::SITE)));
        }
        if v.get("localization").is_some_and(|l| l["language"] == "ru_ru") {
            let status = v["localization"]["status"].as_str().filter(|s| matches!(*s, "partial-audited" | "complete" | "author-provided")).unwrap_or("partial-audited");
            manifest.insert("localization".into(), json!({"language": "ru_ru", "status": status}));
        }
        for b in v.get("blocked").and_then(Value::as_array).into_iter().flatten().take(40) {
            let file_name = b["fileName"].as_str().unwrap_or_default();
            let website = b["website"].as_str().unwrap_or_default();
            if util::valid_file_name(file_name) && website.starts_with("https://www.curseforge.com/") {
                blocked.push(BlockedFile {
                    name: util::clean_text(b["name"].as_str().unwrap_or(file_name), 80),
                    file_name: file_name.into(),
                    website: Some(website.into()),
                    folder: "mods".into(),
                    sha1: b["sha1"].as_str().filter(|s| util::is_hex(s, 40)).map(str::to_owned),
                });
            }
        }
    }
    Ok(Plan {
        name,
        minecraft,
        loader: loader_from_deps(&deps),
        files,
        overrides,
        blocked,
        substituted: 0,
        manifest,
        index_name: "modrinth.index.json",
        index_bytes,
    })
}

/// Разбор архива CurseForge (manifest.json) с поиском файлов через прокси сайта.
async fn plan_curseforge(archive_path: &Path, accounts: &Accounts, cancel: &Cancel, report: &Reporter) -> Res<Plan> {
    let (manifest_bytes, overrides) = {
        let path = archive_path.to_path_buf();
        tokio::task::spawn_blocking(move || -> Res<(Vec<u8>, Overrides)> {
            let mut archive = open_zip(&path)?;
            let bytes = read_zip_entry(&mut archive, "manifest.json", 8 * 1024 * 1024).ok_or("Это не сборка CurseForge: в архиве нет manifest.json.")?;
            let manifest: Value = serde_json::from_slice(util::strip_bom(&bytes)).map_err(|_| "manifest.json повреждён.")?;
            let folder = manifest["overrides"].as_str().unwrap_or("overrides").trim_end_matches('/').to_string();
            let folder = if util::safe_relative(&folder).is_some() { folder } else { "overrides".into() };
            let overrides = override_entries(&mut archive, &[&format!("{folder}/")])?;
            Ok((bytes, overrides))
        })
        .await
        .map_err(|_| "Разбор архива прервался.")??
    };
    let manifest: Value = serde_json::from_slice(util::strip_bom(&manifest_bytes)).map_err(|_| "manifest.json повреждён.")?;
    let minecraft = manifest["minecraft"]["version"].as_str().filter(|v| crate::runtime::version::valid_version_id(v)).ok_or("В сборке не указана версия Minecraft.")?.to_string();
    let loaders = manifest["minecraft"]["modLoaders"].as_array().cloned().unwrap_or_default();
    let loader = loaders.iter().find(|l| l["primary"] == true).or(loaders.first()).and_then(|l| l["id"].as_str()).map(str::to_owned);
    let entries: Vec<(u64, u64, bool)> = manifest["files"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| Some((f["projectID"].as_u64()?, f["fileID"].as_u64()?, f["required"].as_bool().unwrap_or(true))))
        .filter(|(_, _, required)| *required)
        .collect();
    if entries.len() > 5000 {
        return Err("В сборке слишком много модов.".into());
    }
    report.stage("resolve", 0, entries.len() as u64);
    let mut files_info: HashMap<u64, Value> = HashMap::new();
    for chunk in entries.chunks(200) {
        cancel.check()?;
        let ids = chunk.iter().map(|(_, f, _)| f.to_string()).collect::<Vec<_>>().join(",");
        let reply = accounts.site_get(&format!("cf/files?ids={ids}")).await?;
        for f in reply["files"].as_array().into_iter().flatten() {
            if let Some(id) = f["id"].as_u64() {
                files_info.insert(id, f.clone());
            }
        }
    }
    let mut projects: HashMap<u64, Value> = HashMap::new();
    let project_ids: Vec<u64> = {
        let mut ids: Vec<u64> = entries.iter().map(|(p, _, _)| *p).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    };
    for chunk in project_ids.chunks(200) {
        cancel.check()?;
        let ids = chunk.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
        let reply = accounts.site_get(&format!("cf/mods?ids={ids}")).await?;
        for m in reply["mods"].as_array().into_iter().flatten() {
            if let Some(id) = m["id"].as_u64() {
                projects.insert(id, m.clone());
            }
        }
    }
    // Закрытые для сторонних лаунчеров файлы ищем на Modrinth по SHA-1.
    let closed: Vec<String> = files_info
        .values()
        .filter(|f| f["downloadUrl"].is_null())
        .filter_map(|f| f["sha1"].as_str().filter(|s| util::is_hex(s, 40)).map(str::to_owned))
        .collect();
    let twins = modrinth_by_sha1(&closed, cancel).await.unwrap_or_default();
    let mut files = Vec::new();
    let mut blocked = Vec::new();
    let mut substituted = 0;
    let mut seen = std::collections::HashSet::new();
    for (project_id, file_id, _) in &entries {
        let Some(info) = files_info.get(file_id) else {
            // CurseForge не отдал даже описание файла — пробуем тот же мод на Modrinth по названию проекта.
            if let Some(project) = projects.get(project_id) {
                let folder = folder_for(project["classId"].as_u64());
                if let Some(twin) = modrinth_by_project(project, folder, &minecraft, loader.as_deref(), cancel).await {
                    let rel = format!("{folder}/{}", twin.file_name);
                    if let Some(path) = util::safe_relative(&rel).filter(|p| !reserved_pack_path(p)) {
                        substituted += 1;
                        if seen.insert(path.clone()) {
                            files.push(Remote { path, rel, urls: vec![twin.url], sha1: twin.sha1, sha256: None, size: twin.size });
                        }
                        continue;
                    }
                }
            }
            blocked.push(BlockedFile {
                name: format!("Файл {file_id}"),
                file_name: format!("{file_id}.jar"),
                website: Some(format!("https://www.curseforge.com/projects/{project_id}")),
                folder: "mods".into(),
                sha1: None,
            });
            continue;
        };
        let project = projects.get(project_id);
        let folder = folder_for(project.and_then(|p| p["classId"].as_u64()));
        let file_name = info["fileName"].as_str().unwrap_or_default().to_string();
        let sha1 = info["sha1"].as_str().map(str::to_ascii_lowercase).filter(|s| util::is_hex(s, 40));
        if !util::valid_file_name(&file_name) {
            continue;
        }
        let rel = format!("{folder}/{file_name}");
        let mut urls = Vec::new();
        if let Some(url) = info["downloadUrl"].as_str().and_then(|u| mrpack_url(u, None, false)) {
            urls.push(url);
        }
        if let Some(twin) = sha1.as_ref().and_then(|s| twins.get(s)) {
            if urls.is_empty() {
                substituted += 1;
            }
            urls.push(twin.clone());
        }
        let Some(sha1) = sha1.filter(|_| !urls.is_empty()) else {
            // Автор запретил раздачу, а точной копии файла на Modrinth нет: ставим тот же мод с Modrinth
            // под эту версию игры и загрузчик. Игроку ничего не нужно скачивать руками.
            let twin = match project {
                Some(p) => modrinth_by_project(p, folder, &minecraft, loader.as_deref(), cancel).await,
                None => None,
            };
            if let Some(twin) = twin {
                let rel = format!("{folder}/{}", twin.file_name);
                if let Some(path) = util::safe_relative(&rel).filter(|p| !reserved_pack_path(p)) {
                    substituted += 1;
                    if seen.insert(path.clone()) {
                        files.push(Remote { path, rel, urls: vec![twin.url], sha1: twin.sha1, sha256: None, size: twin.size });
                    }
                    continue;
                }
            }
            blocked.push(BlockedFile {
                name: util::clean_text(project.and_then(|p| p["name"].as_str()).unwrap_or(&file_name), 80),
                file_name: file_name.clone(),
                website: project.and_then(|p| p["website"].as_str()).filter(|w| w.starts_with("https://")).map(str::to_owned),
                folder: folder.into(),
                sha1: info["sha1"].as_str().map(str::to_owned),
            });
            continue;
        };
        if folder == "saves" {
            // Миры из CurseForge — zip-архивы; распакуются после загрузки.
        }
        let path = util::safe_relative(&rel).filter(|p| !reserved_pack_path(p)).ok_or("Недопустимое имя файла мода.")?;
        if seen.insert(path.clone()) {
            files.push(Remote { path, rel, urls, sha1, sha256: None, size: info["size"].as_u64().unwrap_or(0) });
        }
    }
    let name = util::clean_text(manifest["name"].as_str().unwrap_or("Сборка CurseForge"), 80);
    let mut extra = Map::new();
    extra.insert("version".into(), json!(util::clean_text(manifest["version"].as_str().unwrap_or_default(), 40)));
    extra.insert("author".into(), json!(util::clean_text(manifest["author"].as_str().unwrap_or_default(), 60)));
    Ok(Plan {
        name,
        minecraft,
        loader,
        files,
        overrides,
        blocked,
        substituted,
        manifest: extra,
        index_name: "manifest.json",
        index_bytes: manifest_bytes,
    })
}

/// SHA-1 → прямой адрес файла на Modrinth (без ключа, напрямую в API Modrinth).
async fn modrinth_by_sha1(hashes: &[String], cancel: &Cancel) -> Res<HashMap<String, String>> {
    let mut out = HashMap::new();
    for chunk in hashes.chunks(100) {
        cancel.check()?;
        let response = net::client()
            .post("https://api.modrinth.com/v2/version_files")
            .json(&json!({"hashes": chunk, "algorithm": "sha1"}))
            .send()
            .await
            .map_err(|_| net::OFFLINE.to_string())?;
        if !response.status().is_success() {
            continue;
        }
        let data: Value = response.json().await.unwrap_or_default();
        for (hash, version) in data.as_object().into_iter().flatten() {
            let file = version["files"].as_array().into_iter().flatten().find(|f| f["hashes"]["sha1"].as_str() == Some(hash.as_str()));
            if let Some(url) = file.and_then(|f| f["url"].as_str()).and_then(|u| mrpack_url(u, None, false)) {
                out.insert(hash.clone(), url);
            }
        }
    }
    Ok(out)
}

/// Файл мода на Modrinth, найденный по проекту CurseForge (замена файлу, закрытому для лаунчеров).
struct Twin {
    url: String,
    sha1: String,
    file_name: String,
    size: u64,
}

/// Буквы и цифры в нижнем регистре: «Cloth Config API» и «cloth-config-api» совпадут.
fn same_name(a: &str) -> String {
    a.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// «forge-47.2.0» → «forge»; Modrinth знает загрузчики под теми же именами.
fn loader_kind(loader: Option<&str>) -> Option<&'static str> {
    let id = loader?.split('-').next()?.to_ascii_lowercase();
    ["forge", "neoforge", "fabric", "quilt"].into_iter().find(|k| *k == id)
}

/// Какой проект из поиска Modrinth — тот же мод, что на CurseForge. Слаг и название на Modrinth может занять кто
/// угодно (аудит 24.11, I24-1: чужой проект «Some Mod» с вредным jar встал бы всем игрокам вместо закрытого мода
/// CurseForge, а SHA-1 сверялся бы с его же файлом). Поэтому нужно и точное совпадение слага или названия, и тот же
/// автор: владелец проекта на Modrinth — один из авторов на CurseForge. Нет авторов — не подставляем ничего.
fn twin_hit<'a>(hits: &'a [Value], project: &Value) -> Option<&'a Value> {
    let wanted = same_name(project["name"].as_str().unwrap_or_default());
    let slug = project["slug"].as_str().unwrap_or_default();
    let authors: Vec<String> = project["authors"].as_array().into_iter().flatten().filter_map(Value::as_str).map(same_name).filter(|a| !a.is_empty()).collect();
    if wanted.is_empty() || authors.is_empty() {
        return None;
    }
    hits.iter().find(|h| {
        let named = h["slug"].as_str().is_some_and(|s| !slug.is_empty() && s.eq_ignore_ascii_case(slug)) || h["title"].as_str().is_some_and(|t| same_name(t) == wanted);
        named && h["author"].as_str().is_some_and(|a| authors.contains(&same_name(a)))
    })
}

/// Тот же мод на Modrinth: ищем проект по слагу или названию CurseForge того же автора ([`twin_hit`]), берём
/// версию под эту версию игры и загрузчик. Похожий мод или тёзку другого автора не подставляем.
async fn modrinth_by_project(project: &Value, folder: &str, minecraft: &str, loader: Option<&str>, cancel: &Cancel) -> Option<Twin> {
    let kind = match folder {
        "mods" => "mod",
        "resourcepacks" => "resourcepack",
        "shaderpacks" => "shader",
        _ => return None,
    };
    let cf_name = project["name"].as_str().unwrap_or_default();
    if same_name(cf_name).is_empty() || cancel.check().is_err() {
        return None;
    }
    let loader = if kind == "mod" { Some(loader_kind(loader)?) } else { None };
    let mut facets = vec![json!([format!("project_type:{kind}")]), json!([format!("versions:{minecraft}")])];
    if let Some(l) = loader {
        facets.push(json!([format!("categories:{l}")]));
    }
    let mut search = url::Url::parse("https://api.modrinth.com/v2/search").ok()?;
    search.query_pairs_mut().append_pair("query", cf_name).append_pair("limit", "10").append_pair("facets", &json!(facets).to_string());
    let found: Value = net::get_json(search.as_str(), 1024 * 1024, Some(cancel)).await.ok()?;
    let hit = twin_hit(found["hits"].as_array()?, project)?;
    let id = hit["project_id"].as_str().filter(|s| (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric()))?;
    let mut list = url::Url::parse(&format!("https://api.modrinth.com/v2/project/{id}/version")).ok()?;
    list.query_pairs_mut().append_pair("game_versions", &json!([minecraft]).to_string());
    if let Some(l) = loader {
        list.query_pairs_mut().append_pair("loaders", &json!([l]).to_string());
    }
    let versions: Vec<Value> = net::get_json(list.as_str(), 8 * 1024 * 1024, Some(cancel)).await.ok()?;
    let version = versions.iter().find(|v| v["version_type"] == "release").or(versions.first())?;
    let files = version["files"].as_array()?;
    let file = files.iter().find(|f| f["primary"] == true).or(files.first())?;
    let file_name = file["filename"].as_str().filter(|n| util::valid_file_name(n))?.to_string();
    let sha1 = file["hashes"]["sha1"].as_str().filter(|s| util::is_hex(s, 40))?.to_ascii_lowercase();
    let url = file["url"].as_str().and_then(|u| mrpack_url(u, None, false))?;
    Some(Twin { url, sha1, file_name, size: file["size"].as_u64().unwrap_or(0) })
}

/// Выбор файла сборки на Modrinth (напрямую в API, ключ не нужен).
async fn modrinth_pack(project: &str, version: Option<&str>, cancel: &Cancel) -> Res<(String, Remote, Map<String, Value>)> {
    let valid = |s: &str| (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
    if !valid(project) || version.is_some_and(|v| !valid(v)) {
        return Err("Неверный идентификатор сборки Modrinth.".into());
    }
    let info: Value = net::get_json(&format!("https://api.modrinth.com/v2/project/{project}"), 2 * 1024 * 1024, Some(cancel)).await?;
    let versions: Vec<Value> = net::get_json(&format!("https://api.modrinth.com/v2/project/{project}/version"), 16 * 1024 * 1024, Some(cancel)).await?;
    let chosen = match version {
        Some(v) => versions.iter().find(|x| x["id"] == v),
        None => versions.iter().find(|x| x["version_type"] == "release").or(versions.first()),
    }
    .ok_or("У сборки на Modrinth нет файла для установки.")?;
    let file = chosen["files"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|f| f["filename"].as_str().is_some_and(|n| n.ends_with(".mrpack")))
        .ok_or("У сборки на Modrinth нет файла .mrpack.")?;
    let url = file["url"].as_str().and_then(|u| mrpack_url(u, None, false)).ok_or("Modrinth прислал неверную ссылку.")?;
    let sha1 = file["hashes"]["sha1"].as_str().filter(|s| util::is_hex(s, 40)).ok_or("Modrinth не прислал контрольную сумму.")?;
    let name = util::clean_text(info["title"].as_str().unwrap_or(project), 80);
    let mut extra = Map::new();
    extra.insert("projectId".into(), json!(info["id"]));
    extra.insert("fileId".into(), json!(chosen["id"]));
    extra.insert("version".into(), json!(util::clean_text(chosen["version_number"].as_str().unwrap_or_default(), 40)));
    if let Some(icon) = info["icon_url"].as_str().filter(|u| u.starts_with("https://")) {
        extra.insert("logo".into(), json!(icon));
    }
    let remote = Remote {
        path: PathBuf::from(format!("mr-{}.mrpack", chosen["id"].as_str().unwrap_or("pack"))),
        rel: String::new(),
        urls: vec![url],
        sha1: sha1.into(),
        sha256: None,
        size: file["size"].as_u64().unwrap_or(0),
    };
    Ok((name, remote, extra))
}

/// Выбор файла сборки CurseForge через прокси сайта.
async fn curseforge_pack(accounts: &Accounts, project: u64, file_id: Option<u64>) -> Res<(String, Remote, Map<String, Value>, Option<Value>)> {
    let info = accounts.site_get(&format!("cf/mod/{project}")).await?;
    let files = info["files"].as_array().cloned().unwrap_or_default();
    let main = info["mod"]["mainFileId"].as_u64();
    let mut file = match file_id {
        Some(id) => files.iter().find(|f| f["id"].as_u64() == Some(id)).cloned(),
        None => files
            .iter()
            .filter(|f| f["serverPack"] != true)
            .find(|f| f["id"].as_u64() == main)
            .or_else(|| files.iter().find(|f| f["serverPack"] != true))
            .cloned(),
    };
    if file.is_none() {
        if let Some(id) = file_id {
            file = accounts.site_get(&format!("cf/files?ids={id}")).await?["files"].get(0).cloned();
        }
    }
    let file = file.ok_or("У сборки нет файлов для установки.")?;
    let name = util::clean_text(info["mod"]["name"].as_str().unwrap_or("Сборка"), 80);
    let mut extra = Map::new();
    extra.insert("projectId".into(), json!(project));
    extra.insert("fileId".into(), file["id"].clone());
    extra.insert("version".into(), json!(util::clean_text(file["name"].as_str().unwrap_or_default(), 60)));
    if let Some(logo) = info["mod"]["logo"].as_str().filter(|u| u.starts_with("https://")) {
        extra.insert("logo".into(), json!(logo));
    }
    let Some(url) = file["downloadUrl"].as_str().and_then(|u| mrpack_url(u, None, false)) else {
        return Ok((name, Remote { path: PathBuf::new(), rel: String::new(), urls: Vec::new(), sha1: String::new(), sha256: None, size: 0 }, extra, Some(info["mod"].clone())));
    };
    let sha1 = file["sha1"].as_str().filter(|s| util::is_hex(s, 40)).ok_or("CurseForge не прислал контрольную сумму сборки.")?;
    let remote = Remote {
        path: PathBuf::from(format!("cf-{}.zip", file["id"].as_u64().unwrap_or(0))),
        rel: String::new(),
        urls: vec![url],
        sha1: sha1.into(),
        sha256: None,
        size: file["size"].as_u64().unwrap_or(0),
    };
    Ok((name, remote, extra, None))
}

pub struct Context {
    pub layout: Layout,
    pub accounts: Accounts,
    pub catalog: Arc<Catalog>,
    pub auto_russian: bool,
}

pub struct Outcome {
    pub slug: String,
    pub dir: PathBuf,
    pub blocked: Vec<BlockedFile>,
    pub substituted: usize,
    pub minecraft: String,
    pub loader: Option<String>,
    /// Проверка совместимости модов сразу после установки.
    pub verify: Option<Value>,
}

/// Полная установка. Временная папка удаляется при любой ошибке.
pub async fn install(ctx: &Context, source: Source, cancel: &Cancel, report: &Reporter) -> Res<Outcome> {
    let instances = ctx.layout.instances();
    tokio::fs::create_dir_all(&instances).await.map_err(|_| "Не удалось создать папку сборок.")?;
    let packs_cache = ctx.layout.root.join("cache").join("packs");
    report.stage("info", 0, 1);

    let mut extra = Map::new();
    let mut catalog_id = None;
    let (archive, title, is_vorda) = match source {
        Source::Catalog { id } => {
            let entry = ctx.catalog.find(&id).ok_or("Этой сборки нет в каталоге. Обнови каталог.")?;
            catalog_id = Some(id.clone());
            if let Some(cover) = entry.cover() {
                extra.insert("logo".into(), json!(cover));
            }
            if let Some(bundle) = entry.vorda_bundle() {
                let dest = packs_cache.join(format!("vorda-{}.mrpack", util::slugify(&bundle.id)));
                download_archive(&format!("{}{}", net::SITE, bundle.pack_url), &dest, Expect { sha256: Some(bundle.sha256), size: Some(bundle.bytes), sha1: None }, &bundle.name, cancel, report).await?;
                extra.insert("source".into(), json!("vorda-pack"));
                extra.insert("projectId".into(), json!(bundle.pack_url));
                (dest, bundle.name, true)
            } else if let Some(cf) = entry.cf_id() {
                let (name, remote, more, closed) = curseforge_pack(&ctx.accounts, cf, None).await?;
                extra.extend(more);
                match closed {
                    None => {
                        let dest = packs_cache.join(&remote.path);
                        download_archive(&remote.urls[0], &dest, Expect { sha1: Some(remote.sha1.clone()), size: Some(remote.size).filter(|s| *s > 0), sha256: None }, &name, cancel, report).await?;
                        extra.insert("source".into(), json!("curseforge"));
                        (dest, name, false)
                    }
                    Some(_) => {
                        let mr = entry.mr_id().ok_or("Автор запретил скачивать эту сборку через сторонние лаунчеры, а на Modrinth её нет. Скачай её на странице CurseForge.")?;
                        let (name, remote, more) = modrinth_pack(mr, None, cancel).await?;
                        extra.extend(more);
                        let dest = packs_cache.join(&remote.path);
                        download_archive(&remote.urls[0], &dest, Expect::sha1(&remote.sha1), &name, cancel, report).await?;
                        extra.insert("source".into(), json!("modrinth"));
                        (dest, name, false)
                    }
                }
            } else if let Some(mr) = entry.mr_id() {
                let (name, remote, more) = modrinth_pack(mr, None, cancel).await?;
                extra.extend(more);
                let dest = packs_cache.join(&remote.path);
                download_archive(&remote.urls[0], &dest, Expect::sha1(&remote.sha1), &name, cancel, report).await?;
                extra.insert("source".into(), json!("modrinth"));
                (dest, name, false)
            } else {
                return Err("Эту сборку нельзя поставить кнопкой: автор не разрешает скачивание сторонними лаунчерами.".into());
            }
        }
        Source::Curseforge { project_id, file_id } => {
            let (name, remote, more, closed) = curseforge_pack(&ctx.accounts, project_id, file_id).await?;
            if closed.is_some() {
                return Err("Автор запретил скачивать эту сборку через сторонние лаунчеры. Скачай её на странице CurseForge и перетащи архив в окно лаунчера.".into());
            }
            extra.extend(more);
            let dest = packs_cache.join(&remote.path);
            download_archive(&remote.urls[0], &dest, Expect::sha1(&remote.sha1), &name, cancel, report).await?;
            extra.insert("source".into(), json!("curseforge"));
            (dest, name, false)
        }
        Source::Modrinth { project_id, version_id } => {
            let (name, remote, more) = modrinth_pack(&project_id, version_id.as_deref(), cancel).await?;
            extra.extend(more);
            let dest = packs_cache.join(&remote.path);
            download_archive(&remote.urls[0], &dest, Expect::sha1(&remote.sha1), &name, cancel, report).await?;
            extra.insert("source".into(), json!("modrinth"));
            (dest, name, false)
        }
        Source::File { path } => {
            let path = PathBuf::from(path);
            let lower = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            if !path.is_absolute() || !matches!(lower.as_str(), "mrpack" | "zip") || !util::real_file(&path) {
                return Err("Перетащи файл .mrpack или .zip сборки.".into());
            }
            extra.insert("source".into(), json!("file"));
            let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Сборка".into());
            (path, name, false)
        }
    };
    report.set(|p| p.title = title.clone(), true);
    cancel.check()?;

    // Разбор архива.
    let kind = {
        let path = archive.clone();
        tokio::task::spawn_blocking(move || -> Res<bool> {
            let mut zip = open_zip(&path)?;
            let found = zip.by_name("modrinth.index.json").is_ok();
            Ok(found)
        })
        .await
        .map_err(|_| "Разбор архива прервался.")??
    };
    let mut plan = if kind {
        let path = archive.clone();
        tokio::task::spawn_blocking(move || {
            let mut zip = open_zip(&path)?;
            plan_mrpack(&mut zip, is_vorda)
        })
        .await
        .map_err(|_| "Разбор архива прервался.")??
    } else {
        plan_curseforge(&archive, &ctx.accounts, cancel, report).await?
    };
    if plan.name.is_empty() || extra.get("source") != Some(&json!("file")) {
        plan.name = title.clone();
    }
    if let Some(id) = &catalog_id {
        plan.manifest.insert("catalogId".into(), json!(id));
    }
    for (k, v) in extra {
        plan.manifest.insert(k, v);
    }

    // Временная папка рядом с сборками (тот же диск — переименование мгновенное).
    let staging = tempfile::Builder::new()
        .prefix(".vorda-install-")
        .tempdir_in(&instances)
        .map_err(|e| format!("Не удалось создать временную папку ({e})."))?;
    let payload = staging.path().join("pack");
    std::fs::create_dir_all(payload.join(".vorda")).map_err(|e| e.to_string())?;

    // Файлы сборки.
    let total_files = plan.files.len() as u64;
    let bytes_total: u64 = plan.files.iter().map(|f| f.size).sum();
    report.set(|p| {
        p.stage = "mods".into();
        p.done = 0;
        p.total = total_files;
        p.bytes_done = 0;
        p.bytes_total = bytes_total;
    }, true);
    let items: Vec<Item> = plan
        .files
        .iter()
        .map(|f| Item {
            urls: f.urls.clone(),
            dest: payload.join(&f.path),
            expect: Expect { sha1: Some(f.sha1.clone()), sha256: f.sha256.clone(), size: Some(f.size).filter(|s| *s > 0) },
            label: f.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        })
        .collect();
    let r = report.clone();
    net::download_all(items, 6, cancel, Arc::new(move |done, total, bytes, label| {
        let label = label.to_string();
        r.set(|p| {
            p.done = done as u64;
            p.total = total as u64;
            p.bytes_done = bytes;
            p.file = Some(label);
        }, done == total);
    }))
    .await?;

    // Оверрайды из архива.
    let overrides = std::mem::take(&mut plan.overrides);
    let count = overrides.len() as u64;
    report.stage("overrides", 0, count);
    let expected_overrides = {
        let (archive, payload, r, cancel) = (archive.clone(), payload.clone(), report.clone(), cancel.clone());
        tokio::task::spawn_blocking(move || -> Res<Vec<(String, String)>> {
            let mut zip = open_zip(&archive)?;
            let mut out = Vec::new();
            for (index, (name, relative)) in overrides.iter().enumerate() {
                cancel.check()?;
                let mut entry = zip.by_name(name).map_err(|_| "Архив сборки повреждён.")?;
                let target = payload.join(relative);
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let mut data = Vec::new();
                (&mut entry).take(1024 * 1024 * 1024).read_to_end(&mut data).map_err(|_| "Архив сборки повреждён.")?;
                std::fs::write(&target, &data).map_err(|e| format!("Не удалось записать {} ({e}).", relative.display()))?;
                use sha1::{Digest, Sha1};
                out.push((relative.to_string_lossy().replace('\\', "/"), format!("{:x}", Sha1::digest(&data))));
                if index % 25 == 0 {
                    r.stage("overrides", index as u64, count);
                }
            }
            Ok(out)
        })
        .await
        .map_err(|_| "Распаковка прервалась.")??
    };

    // Миры из CurseForge приходят zip-архивами в saves/ — распаковываем.
    unpack_worlds(&payload.join("saves"));

    // Описание сборки (формат старого лаунчера) и список файлов для «Проверить и починить».
    let mut manifest = plan.manifest.clone();
    manifest.insert("name".into(), json!(plan.name));
    manifest.insert("minecraft".into(), json!(plan.minecraft));
    manifest.insert("loader".into(), json!(plan.loader));
    manifest.insert("installedAt".into(), json!(util::iso_now()));
    manifest.insert("files".into(), json!(plan.files.iter().filter(|f| f.rel.starts_with("mods/")).count()));
    manifest.insert("blocked".into(), serde_json::to_value(&plan.blocked).unwrap_or_default());
    if plan.substituted > 0 {
        manifest.insert("fromModrinth".into(), json!(plan.substituted));
    }
    manifest.entry("source").or_insert(json!("modrinth"));
    let mut files: Vec<Value> = plan.files.iter().map(|f| json!({"path": f.rel, "sha1": f.sha1, "urls": f.urls, "size": f.size})).collect();
    files.extend(expected_overrides.iter().map(|(p, s)| json!({"path": p, "sha1": s, "override": true})));
    util::write_json(&payload.join(".vorda").join("files.json"), &json!({"checkedAt": util::iso_now(), "files": files}))?;
    util::atomic_write(&payload.join(".vorda").join(plan.index_name), &plan.index_bytes)?;
    if ctx.auto_russian {
        set_russian(&payload, &plan.minecraft);
    }

    let base = util::slugify(&plan.name);
    let base = if is_vorda { format!("vorda-{base}") } else { base };
    let slug = util::free_slug(&instances, &base);
    manifest.insert("slug".into(), json!(slug));
    util::write_json(&payload.join(library::MANIFEST), &manifest)?;
    // Обязательные зависимости, которых в сборке нет (закрытый файл CurseForge не нашёлся, замена с Modrinth
    // требует другую библиотеку), — с Modrinth по modId. Жалоба игрока (22.11, DeceasedCraft).
    report.stage("resolve", 0, 1);
    let (added, _) = crate::maintenance::fill_dependencies(&payload, cancel).await;
    cancel.check()?;
    if !added.is_empty() {
        manifest.insert("addedDependencies".into(), json!(added));
        util::write_json(&payload.join(library::MANIFEST), &manifest)?;
    }
    // Проверка совместимости до публикации: итог сохраняется в описание сборки (Instance.verify),
    // fatal не отменяет установку, но запуск будет остановлен с объяснением.
    let verify = {
        let (p, mc) = (payload.clone(), plan.minecraft.clone());
        tokio::task::spawn_blocking(move || library::verify_pack(&p, crate::compat::java_for(&mc))).await.ok().and_then(Result::ok)
    };
    cancel.check()?;
    let target = instances.join(&slug);
    // Антивирус или индексатор держат свежераспакованные файлы: rename папки отвечает os error 5 (тест 07.12, CF 1394075, 99 модов).
    util::retry_busy(|| std::fs::rename(&payload, &target)).map_err(|e| format!("Не удалось сохранить сборку ({e})."))?;
    drop(staging);
    // Архивы VORDA и Modrinth/CurseForge в кэше больше не нужны: файл из Библиотеки — не трогаем.
    if !matches!(manifest.get("source").and_then(Value::as_str), Some("file")) {
        let _ = std::fs::remove_file(&archive);
    }
    Ok(Outcome {
        slug,
        dir: target,
        blocked: plan.blocked,
        substituted: plan.substituted,
        minecraft: plan.minecraft,
        loader: plan.loader,
        verify,
    })
}

async fn download_archive(url: &str, dest: &Path, expect: Expect, name: &str, cancel: &Cancel, report: &Reporter) -> Res<()> {
    let total = expect.size.unwrap_or(0);
    report.set(|p| {
        p.stage = "pack".into();
        p.done = 0;
        p.total = 1;
        p.bytes_done = 0;
        p.bytes_total = total;
        p.file = Some(name.to_string());
    }, true);
    let done = Arc::new(std::sync::atomic::AtomicI64::new(0));
    let r = report.clone();
    let counter = done.clone();
    net::download(url, dest, &expect, cancel, &move |n| {
        let bytes = (counter.fetch_add(n, Ordering::Relaxed) + n).max(0) as u64;
        r.set(|p| p.bytes_done = bytes, false);
    })
    .await?;
    report.set(|p| p.done = 1, true);
    Ok(())
}

/// Код русского языка: до 1.11 — `ru_RU`, дальше — `ru_ru`.
fn russian_code(minecraft: &str) -> &'static str {
    let mut parts = minecraft.split('.').map(|p| p.parse::<u32>().ok());
    match (parts.next().flatten(), parts.next().flatten()) {
        (Some(1), Some(minor)) if minor < 11 => "ru_RU",
        _ => "ru_ru",
    }
}

/// Файлы «настроек по умолчанию» модов, которые при первом запуске (или каждый раз) переписывают options.txt
/// своим `lang:` — Default Options, YOSBR, Default Settings. Жалоба игрока (22.11): русский не включался.
const DEFAULT_OPTIONS: &[&str] = &["config/defaultoptions/options.txt", "config/yosbr/options.txt", "config/defaultsettings/options.txt"];

/// `lang:` в тексте options.txt → `code`. `only_english`: менять только английский (выбор игрока не трогаем).
fn with_lang(text: &str, code: &str, only_english: bool) -> Option<String> {
    let current = text.lines().find_map(|l| l.strip_prefix("lang:")).map(str::trim);
    match current {
        Some(c) if c.eq_ignore_ascii_case(code) => return None,
        Some(c) if only_english && !c.to_ascii_lowercase().starts_with("en_") => return None,
        _ => {}
    }
    let mut next: String = text.lines().filter(|l| !l.starts_with("lang:")).map(|l| format!("{l}\n")).collect();
    next.push_str(&format!("lang:{code}\n"));
    Some(next)
}

/// Русский язык игры в сборке — надёжно, перед установкой и каждым запуском:
/// - в файлах модов «настроек по умолчанию» (они сбрасывали язык в английский) язык сборки → русский;
/// - в options.txt: первый раз — русский вместо английского автора сборки; дальше — только если строки `lang:`
///   нет вовсе. Игрок выбрал в игре другой язык — так и останется (метка `.vorda/lang-ru`).
pub fn set_russian(dir: &Path, minecraft: &str) {
    let code = russian_code(minecraft);
    for rel in DEFAULT_OPTIONS {
        let path = dir.join(rel);
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        if let Some(next) = with_lang(&text, code, false) {
            let _ = std::fs::write(&path, next);
        }
    }
    let marker = dir.join(".vorda").join("lang-ru");
    let first = !marker.exists();
    let path = dir.join("options.txt");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let has_lang = text.lines().any(|l| l.starts_with("lang:"));
    if first || !has_lang {
        if let Some(next) = with_lang(&text, code, true) {
            let _ = std::fs::write(&path, next);
        }
    }
    if first {
        let _ = std::fs::create_dir_all(dir.join(".vorda"));
        let _ = std::fs::write(marker, b"1");
    }
}

fn unpack_worlds(saves: &Path) {
    let Ok(entries) = std::fs::read_dir(saves) else { return };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.extension().is_none_or(|e| !e.eq_ignore_ascii_case("zip")) {
            continue;
        }
        let Ok(mut zip) = open_zip(&path) else { continue };
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let target = saves.join(util::slugify(&stem));
        let mut ok = true;
        for index in 0..zip.len() {
            let Ok(mut file) = zip.by_index(index) else { ok = false; break };
            if file.is_dir() {
                continue;
            }
            let Some(relative) = util::safe_relative(file.name()) else { continue };
            let dest = target.join(relative);
            if let Some(parent) = dest.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let Ok(mut out) = std::fs::File::create(&dest) else { ok = false; break };
            if std::io::copy(&mut (&mut file).take(4 * 1024 * 1024 * 1024), &mut out).is_err() {
                ok = false;
                break;
            }
        }
        if ok {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Сверка установленных файлов с `.vorda/files.json` (BRIDGE `pack_verify`).
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyReport {
    pub ok: bool,
    pub checked: usize,
    pub missing: Vec<String>,
    pub changed: Vec<String>,
    pub extra: Vec<String>,
    pub runtime_ok: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ExpectedFile {
    pub path: String,
    pub sha1: Option<String>,
    #[serde(default)]
    pub urls: Vec<String>,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub r#override: bool,
}

pub fn expected_files(dir: &Path) -> Vec<ExpectedFile> {
    let value: Value = util::read_json(&dir.join(".vorda").join("files.json"), 64 * 1024 * 1024).ok().flatten().unwrap_or_default();
    value["files"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| serde_json::from_value::<ExpectedFile>(f.clone()).ok())
        .filter(|f| util::safe_relative(&f.path).is_some())
        .collect()
}

/// Проверка: пропавшие и изменённые файлы (оверрайды-конфиги игрок мог менять сам — их не считаем испорченными).
pub fn verify(dir: &Path, cancel: &Cancel) -> Res<VerifyReport> {
    let expected = expected_files(dir);
    let mut report = VerifyReport::default();
    let mut known = std::collections::HashSet::new();
    for file in &expected {
        cancel.check()?;
        let path = dir.join(util::safe_relative(&file.path).unwrap_or_default());
        known.insert(file.path.to_ascii_lowercase());
        report.checked += 1;
        let disabled = PathBuf::from(format!("{}.disabled", path.display()));
        let actual = if path.is_file() { path } else if disabled.is_file() { disabled } else {
            report.missing.push(file.path.clone());
            continue;
        };
        if file.r#override {
            continue;
        }
        if let Some(sha) = &file.sha1 {
            if util::sha1_file(&actual).as_deref() != Some(sha.as_str()) {
                report.changed.push(file.path.clone());
            }
        }
    }
    if let Ok(entries) = std::fs::read_dir(dir.join("mods")) {
        for entry in entries.filter_map(Result::ok) {
            let name = entry.file_name().to_string_lossy().into_owned();
            let rel = format!("mods/{}", name.trim_end_matches(".disabled"));
            if name.ends_with(".jar") && !known.contains(&rel.to_ascii_lowercase()) && name != "vorda-nexus.jar" && !of_file(&name) {
                report.extra.push(rel);
            }
        }
    }
    report.ok = report.missing.is_empty() && report.changed.is_empty();
    Ok(report)
}

/// OptiFine, включённый игроком (optifine.rs), — не «лишний» файл сборки.
fn of_file(name: &str) -> bool {
    name.to_ascii_lowercase().starts_with("optifine_")
}

/// Докачивает пропавшие и испорченные файлы сборки (оверрайды восстановить нельзя — архива уже нет).
pub async fn repair_files(dir: &Path, cancel: &Cancel, progress: Arc<dyn Fn(usize, usize) + Send + Sync>) -> Res<usize> {
    let report = {
        let (dir, cancel) = (dir.to_path_buf(), cancel.clone());
        tokio::task::spawn_blocking(move || verify(&dir, &cancel)).await.map_err(|_| "Проверка прервалась.")??
    };
    let broken: Vec<String> = report.missing.iter().chain(report.changed.iter()).cloned().collect();
    let expected: HashMap<String, ExpectedFile> = expected_files(dir).into_iter().map(|f| (f.path.clone(), f)).collect();
    let items: Vec<Item> = broken
        .iter()
        .filter_map(|p| expected.get(p))
        .filter(|f| !f.urls.is_empty() && f.sha1.is_some())
        .map(|f| {
            let path = dir.join(util::safe_relative(&f.path).unwrap_or_default());
            let disabled = PathBuf::from(format!("{}.disabled", path.display()));
            Item {
                urls: f.urls.clone(),
                dest: if disabled.is_file() { disabled } else { path },
                expect: Expect { sha1: f.sha1.clone(), size: Some(f.size).filter(|s| *s > 0), sha256: None },
                label: f.path.clone(),
            }
        })
        .collect();
    let count = items.len();
    net::download_all(items, 6, cancel, Arc::new(move |done, total, _, _| progress(done, total))).await?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_curseforge_files_match_modrinth_by_exact_name_only() {
        assert_eq!(same_name("Cloth Config API"), same_name("cloth-config-api"));
        assert_eq!(same_name("Kotlin for Forge"), "kotlinforforge");
        assert_ne!(same_name("Create"), same_name("Create: Steam 'n' Rails"));
        assert_eq!(loader_kind(Some("forge-47.2.0")), Some("forge"));
        assert_eq!(loader_kind(Some("neoforge-21.1.77")), Some("neoforge"));
        assert_eq!(loader_kind(Some("fabric-0.16.9")), Some("fabric"));
        assert_eq!(loader_kind(Some("liteloader-1")), None);
        assert_eq!(loader_kind(None), None);
    }

    #[test]
    fn modrinth_twin_needs_the_same_author() {
        // Аудит 24.11 (I24-1): тёзка на Modrinth от другого автора не встаёт вместо закрытого мода CurseForge.
        let cf = json!({"name": "Some Mod", "slug": "some-mod", "authors": ["RealDev", "Helper"]});
        let squatter = json!({"project_id": "EVIL", "slug": "some-mod", "title": "Some Mod", "author": "attacker"});
        let real = json!({"project_id": "GOOD", "slug": "some-mod-fabric", "title": "Some Mod", "author": "realdev"});
        let other = json!({"project_id": "SIM", "slug": "some-mod-plus", "title": "Some Mod Plus", "author": "RealDev"});
        assert!(twin_hit(std::slice::from_ref(&squatter), &cf).is_none(), "тот же слаг и название, но другой автор");
        assert_eq!(twin_hit(&[squatter.clone(), other.clone(), real.clone()], &cf).unwrap()["project_id"], "GOOD");
        assert!(twin_hit(&[other], &cf).is_none(), "автор тот же, но мод другой");
        // Без авторов на CurseForge (прокси не прислал) — не подставляем ничего.
        assert!(twin_hit(std::slice::from_ref(&real), &json!({"name": "Some Mod", "slug": "some-mod"})).is_none());
        assert!(twin_hit(&[real], &json!({"name": "", "authors": ["RealDev"]})).is_none());
    }

    #[test]
    fn pack_files_never_reach_the_service_folder() {
        for bad in [".vorda/link-host.json", ".VORDA/settings.json", ".vorda./x", ".vorda /x", "VORDA~1/link-host.json", "vorda-instance.json", "VORDA-~12.JSO"] {
            assert!(reserved_pack_path(&util::safe_relative(bad).unwrap_or_else(|| PathBuf::from(bad))), "{bad}");
        }
        for ok in ["mods/a.jar", "config/vorda.toml", "options.txt", "config/x~y.json"] {
            assert!(!reserved_pack_path(&util::safe_relative(ok).unwrap()), "{ok}");
        }
    }
    use std::io::Write;

    fn mrpack(dir: &Path, index: Value, extra: &[(&str, &[u8])]) -> PathBuf {
        let path = dir.join("pack.mrpack");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("modrinth.index.json", options).unwrap();
        zip.write_all(&serde_json::to_vec(&index).unwrap()).unwrap();
        for (name, data) in extra {
            zip.start_file(*name, options).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
        path
    }

    #[test]
    fn mrpack_plan_filters_paths_hosts_and_server_files() {
        let dir = tempfile::tempdir().unwrap();
        let sha = "a".repeat(40);
        let index = json!({
            "formatVersion": 1, "name": "Test", "versionId": "1.0",
            "dependencies": {"minecraft": "1.20.1", "fabric-loader": "0.16.10"},
            "files": [
                {"path": "mods/a.jar", "hashes": {"sha1": sha}, "downloads": ["https://cdn.modrinth.com/data/a.jar"], "fileSize": 10},
                {"path": "mods/server.jar", "hashes": {"sha1": sha}, "env": {"client": "unsupported"}, "downloads": ["https://cdn.modrinth.com/s.jar"]},
                {"path": "../evil.jar", "hashes": {"sha1": sha}, "downloads": ["https://cdn.modrinth.com/e.jar"]},
                {"path": "mods/b.jar", "hashes": {"sha1": sha}, "downloads": ["https://evil.example/b.jar"]},
                {"path": "mods/c.jar", "hashes": {"sha1": sha}, "downloads": ["https://playvorda.ru/packs/files/abc.jar"]}
            ]
        });
        let path = mrpack(dir.path(), index, &[("overrides/config/x.toml", b"x=1"), ("overrides/../../evil", b"x"), ("client-overrides/options.txt", b"lang:ru_ru")]);
        let mut zip = open_zip(&path).unwrap();
        // Путь ../../evil в оверрайдах — ошибка всей установки, а не тихий пропуск.
        assert!(plan_mrpack(&mut zip, false).is_err());

        let index = json!({
            "formatVersion": 1, "name": "Test", "dependencies": {"minecraft": "1.20.1", "neoforge": "21.1.77"},
            "files": [{"path": "mods/a.jar", "hashes": {"sha1": sha}, "downloads": ["https://cdn.modrinth.com/data/a.jar", "https://evil.example/a.jar"]}]
        });
        let path = mrpack(dir.path(), index, &[("overrides/config/x.toml", b"x=1"), ("overrides/vorda-instance.json", b"{}")]);
        let mut zip = open_zip(&path).unwrap();
        let plan = plan_mrpack(&mut zip, false).unwrap();
        assert_eq!(plan.loader.as_deref(), Some("neoforge-21.1.77"));
        assert_eq!(plan.files.len(), 1);
        assert_eq!(plan.files[0].urls, vec!["https://cdn.modrinth.com/data/a.jar".to_string()]);
        assert_eq!(plan.overrides.len(), 1);
    }

    #[test]
    fn vorda_site_files_need_matching_sha256() {
        let digest = "b".repeat(64);
        assert!(mrpack_url(&format!("https://playvorda.ru/packs/files/{digest}.jar"), Some(&digest), true).is_some());
        assert!(mrpack_url(&format!("https://playvorda.ru/packs/files/{digest}.jar"), Some(&digest), false).is_none());
        assert!(mrpack_url(&format!("https://playvorda.ru/packs/files/{digest}.jar"), Some(&"c".repeat(64)), true).is_none());
        assert!(mrpack_url("https://edge.forgecdn.net/files/1/2/a.jar", None, false).is_some());
        assert!(mrpack_url("http://cdn.modrinth.com/a.jar", None, false).is_none());
    }

    #[test]
    fn verify_and_russian() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("mods")).unwrap();
        std::fs::create_dir_all(dir.path().join(".vorda")).unwrap();
        std::fs::write(dir.path().join("mods").join("a.jar"), b"hello").unwrap();
        std::fs::write(dir.path().join("mods").join("extra.jar"), b"x").unwrap();
        util::write_json(&dir.path().join(".vorda").join("files.json"), &json!({"files": [
            {"path": "mods/a.jar", "sha1": "aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d"},
            {"path": "mods/gone.jar", "sha1": "0000000000000000000000000000000000000000"},
            {"path": "config/x.toml", "sha1": "1111111111111111111111111111111111111111", "override": true}
        ]})).unwrap();
        let report = verify(dir.path(), &Cancel::new()).unwrap();
        assert_eq!(report.missing, vec!["mods/gone.jar".to_string(), "config/x.toml".to_string()]);
        assert!(report.changed.is_empty());
        assert_eq!(report.extra, vec!["mods/extra.jar".to_string()]);
        set_russian(dir.path(), "1.20.1");
        set_russian(dir.path(), "1.20.1");
        assert_eq!(std::fs::read_to_string(dir.path().join("options.txt")).unwrap(), "lang:ru_ru\n");
    }

    /// жалоба игрока (22.11): своя сборка с Default Options и `lang:en_us` автора — русский всё равно включается,
    /// а язык, который игрок потом выбрал в игре, лаунчер не перебивает.
    #[test]
    fn russian_survives_default_options_and_respects_the_player() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("config").join("defaultoptions")).unwrap();
        std::fs::create_dir_all(d.join("config").join("yosbr")).unwrap();
        std::fs::write(d.join("options.txt"), "version:3465\nlang:en_us\nfov:0.0\n").unwrap();
        std::fs::write(d.join("config/defaultoptions/options.txt"), "lang:en_us\nguiScale:2\n").unwrap();
        std::fs::write(d.join("config/yosbr/options.txt"), "renderDistance:8\n").unwrap();
        set_russian(d, "1.20.1");
        assert_eq!(std::fs::read_to_string(d.join("options.txt")).unwrap(), "version:3465\nfov:0.0\nlang:ru_ru\n");
        assert_eq!(std::fs::read_to_string(d.join("config/defaultoptions/options.txt")).unwrap(), "guiScale:2\nlang:ru_ru\n");
        assert_eq!(std::fs::read_to_string(d.join("config/yosbr/options.txt")).unwrap(), "renderDistance:8\nlang:ru_ru\n");
        // Игрок сам выбрал английский в игре — следующий запуск его не трогает.
        std::fs::write(d.join("options.txt"), "version:3465\nlang:en_us\n").unwrap();
        set_russian(d, "1.20.1");
        assert_eq!(std::fs::read_to_string(d.join("options.txt")).unwrap(), "version:3465\nlang:en_us\n");
        // Мод стёр options.txt — язык снова русский.
        std::fs::remove_file(d.join("options.txt")).unwrap();
        set_russian(d, "1.20.1");
        assert_eq!(std::fs::read_to_string(d.join("options.txt")).unwrap(), "lang:ru_ru\n");
        // Старые версии — ru_RU; украинский игрока при первой настройке не меняется.
        let old = tempfile::tempdir().unwrap();
        std::fs::write(old.path().join("options.txt"), "lang:uk_ua\n").unwrap();
        set_russian(old.path(), "1.12.2");
        assert_eq!(std::fs::read_to_string(old.path().join("options.txt")).unwrap(), "lang:uk_ua\n");
        assert_eq!(russian_code("1.7.10"), "ru_RU");
        assert_eq!(russian_code("1.21.4"), "ru_ru");
        assert_eq!(russian_code("24w14a"), "ru_ru");
    }

    #[test]
    fn sources_deserialize_from_bridge_shapes() {
        let s: Source = serde_json::from_value(json!({"kind": "curseforge", "projectId": 285109})).unwrap();
        assert!(matches!(s, Source::Curseforge { project_id: 285109, file_id: None }));
        let s: Source = serde_json::from_value(json!({"kind": "modrinth", "projectId": "abc", "versionId": "v1"})).unwrap();
        assert!(matches!(s, Source::Modrinth { .. }));
        let s: Source = serde_json::from_value(json!({"kind": "catalog", "id": "rlcraft"})).unwrap();
        assert!(matches!(s, Source::Catalog { .. }));
    }
}
