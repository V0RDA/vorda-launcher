//! Облачные сохранения миров VORDA+ (docs/features/cloud-worlds.md, сайт — site/lib/cloud/worlds.mjs).
//!
//! Мир режется на части: каждый файл — по 4 МБ, каждая часть сжимается zlib; `h` — SHA-256 сжатых байтов, `z` — их
//! размер, `s` — размер исходной части. Сайт по составу (`files`) отвечает, каких частей у него нет, и даёт короткие
//! подписанные ссылки прямо в хранилище (S3 в РФ). Лаунчер кладёт только недостающие части — изменения после игры, а
//! не весь мир. Оборвалась связь — следующий запуск продолжает ту же копию (сайт узнаёт её по составу).
//!
//! Места на диске облако не тратит: части не кэшируются, а пересобираются из файлов мира в момент загрузки (и
//! сверяются с хешем — если игра успела переписать файл, загрузка откладывается). Кэшируется только индекс
//! «файл, размер, время изменения → части» (`.vorda/cloud/<мир>.json`), чтобы не пережимать весь мир каждый раз.
//!
//! Пока игра пишет мир (`session.lock` заблокирован), ничего не грузится и не восстанавливается.
//!
//! Включается только в сборке с `VORDA_CLOUD=1` (как Музей — `VORDA_MUSEUM`): без него команды отвечают «нет такой
//! функции», маршруты `worlds/*` закрыты в белом списке `vorda_api`.
use crate::util::{self, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

pub const ENABLED: bool = match option_env!("VORDA_CLOUD") {
    Some(v) => v.len() == 1 && v.as_bytes()[0] == b'1',
    None => false,
};
pub const PART_RAW: u64 = 4 * 1024 * 1024;
const MAX_FILES: usize = 8000;
const URL_BATCH: usize = 200;
const DONE_BATCH: usize = 32;
const BUSY: &str = "Игра ещё пишет этот мир — сохраню в облако, когда выйдешь из игры.";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub h: String,
    pub z: u64,
    pub s: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    pub p: String,
    pub size: u64,
    pub parts: Vec<Part>,
}

/// Индекс для повторных проходов: файл не менялся (размер и время те же) — части берутся отсюда.
#[derive(Default, Serialize, Deserialize)]
pub struct Index {
    #[serde(default)]
    files: BTreeMap<String, (u64, u64, Vec<Part>)>,
}

/// Что лаунчер помнит о мире: от какой копии облака он начинал и какой состав тогда был.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncState {
    pub world_id: Option<String>,
    pub base: Option<String>,
    pub digest: Option<String>,
    pub synced_at: Option<String>,
}

fn hex(d: &[u8]) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

fn cloud_dir(instance: &Path) -> PathBuf {
    instance.join(".vorda").join("cloud")
}

fn world_dir(instance: &Path, folder: &str) -> Res<PathBuf> {
    if !util::valid_file_name(folder) {
        return Err("Мир не найден.".into());
    }
    let w = instance.join("saves").join(folder);
    if !util::real_dir(&w) || !w.join("level.dat").is_file() {
        return Err("Мир не найден — возможно, его удалили.".into());
    }
    Ok(w)
}

pub fn state_of(instance: &Path, folder: &str) -> SyncState {
    util::read_json(&cloud_dir(instance).join(format!("{folder}.state.json")), 16 * 1024).ok().flatten().unwrap_or_default()
}

pub fn save_state(instance: &Path, folder: &str, s: &SyncState) -> Res<()> {
    fs::create_dir_all(cloud_dir(instance)).map_err(|_| "Не удалось записать состояние облака.")?;
    util::write_json(&cloud_dir(instance).join(format!("{folder}.state.json")), s)
}

/// Игра держит `session.lock` открытым и заблокированным, пока мир открыт.
pub fn world_busy(world: &Path) -> bool {
    let lock = world.join("session.lock");
    let Ok(f) = fs::OpenOptions::new().read(true).write(true).open(&lock) else {
        // Нет файла — мир не открыт; есть, но не открывается (Windows: занят другим процессом) — открыт.
        return lock.exists();
    };
    match f.try_lock() {
        Ok(()) => {
            let _ = f.unlock();
            false
        }
        Err(_) => true,
    }
}

/// Путь внутри мира в том виде, что принимает сайт (`a/b/c`, без `..`, дисков и session.lock).
pub fn clean_rel(rel: &str) -> Option<String> {
    let rel = rel.replace('\\', "/");
    if rel.is_empty() || rel.len() > 240 || rel.starts_with('/') || rel.eq_ignore_ascii_case("session.lock") {
        return None;
    }
    let segs: Vec<&str> = rel.split('/').collect();
    let bad = |s: &&str| s.is_empty() || s.len() > 120 || *s == "." || *s == ".." || s.ends_with('.') || s.ends_with(' ') || s.chars().any(|c| c.is_control() || "<>:\"|?*".contains(c));
    if segs.len() > 12 || segs.iter().any(bad) {
        return None;
    }
    Some(rel)
}

fn mtime_ms(meta: &fs::Metadata) -> u64 {
    meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Часть файла: исходные байты → zlib → (h, z, s, сжатые байты).
fn pack_part(raw: &[u8]) -> Res<(Part, Vec<u8>)> {
    let mut enc = flate2::write::ZlibEncoder::new(Vec::with_capacity(raw.len() / 2 + 64), flate2::Compression::new(6));
    enc.write_all(raw).map_err(|_| "Не удалось сжать часть мира.")?;
    let z = enc.finish().map_err(|_| "Не удалось сжать часть мира.")?;
    Ok((Part { h: hex(&Sha256::digest(&z)), z: z.len() as u64, s: raw.len() as u64 }, z))
}

fn read_part(path: &Path, n: u64, size: u64) -> Res<Vec<u8>> {
    let mut f = fs::File::open(path).map_err(|_| BUSY.to_string())?;
    let len = PART_RAW.min(size.saturating_sub(n * PART_RAW)) as usize;
    let mut buf = vec![0u8; len];
    f.seek(SeekFrom::Start(n * PART_RAW)).map_err(|_| BUSY.to_string())?;
    f.read_exact(&mut buf).map_err(|_| BUSY.to_string())?;
    Ok(buf)
}

/// Состав мира: все файлы (кроме session.lock и ссылок), части с хешами. Неизменённые файлы — из индекса.
pub fn scan(world: &Path, index: &mut Index) -> Res<Vec<FileEntry>> {
    let mut out = Vec::new();
    let mut stack = vec![world.to_path_buf()];
    let mut seen = HashSet::new();
    while let Some(dir) = stack.pop() {
        for e in fs::read_dir(&dir).map_err(|_| "Не удалось прочитать папку мира.")?.filter_map(Result::ok) {
            let p = e.path();
            let Ok(meta) = fs::symlink_metadata(&p) else { continue };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                stack.push(p);
                continue;
            }
            let rel = p.strip_prefix(world).map_err(|_| "Странный путь в папке мира.")?.to_string_lossy().replace('\\', "/");
            if rel.eq_ignore_ascii_case("session.lock") {
                continue;
            }
            let Some(rel) = clean_rel(&rel) else { continue };
            if !seen.insert(rel.to_lowercase()) {
                continue;
            }
            let (size, mt) = (meta.len(), mtime_ms(&meta));
            let parts = match index.files.get(&rel) {
                Some((s, m, parts)) if *s == size && *m == mt => parts.clone(),
                _ => {
                    let mut parts = Vec::new();
                    for n in 0..size.div_ceil(PART_RAW) {
                        parts.push(pack_part(&read_part(&p, n, size)?)?.0);
                    }
                    parts
                }
            };
            index.files.insert(rel.clone(), (size, mt, parts.clone()));
            out.push(FileEntry { p: rel, size, parts });
            if out.len() > MAX_FILES {
                return Err(format!("В мире больше {MAX_FILES} файлов — так его пока не сохранить в облако."));
            }
        }
    }
    let alive: HashSet<String> = out.iter().map(|f| f.p.clone()).collect();
    index.files.retain(|k, _| alive.contains(k));
    out.sort_by(|a, b| a.p.cmp(&b.p));
    Ok(out)
}

/// Отпечаток состава — тот же, что считает сайт: SHA-256 от JSON `[[путь, размер, [h…]], …]`.
pub fn digest(files: &[FileEntry]) -> String {
    let rows: Vec<Value> = files.iter().map(|f| json!([f.p, f.size, f.parts.iter().map(|x| x.h.clone()).collect::<Vec<_>>()])).collect();
    hex(&Sha256::digest(Value::Array(rows).to_string().as_bytes()))
}

/// Что делать с миром, зная, что было при прошлой синхронизации и что сейчас в облаке (`head`: id и digest).
#[derive(Debug, PartialEq, Eq)]
pub enum Plan {
    /// Тот же мир, что в облаке.
    UpToDate,
    /// Здесь новее — загрузить.
    Upload,
    /// В облаке новее, а здесь ничего не менялось — скачать.
    Download,
    /// Здесь ровно то, что в облаке, только состояние не знало об этом — запомнить.
    Adopt,
    /// Менялось и здесь, и на другом ПК — спросить игрока.
    Conflict,
}

pub fn plan(local: &str, state: &SyncState, head: Option<(&str, &str)>) -> Plan {
    let Some((head_id, head_digest)) = head else { return Plan::Upload };
    if head_digest == local {
        return if state.base.as_deref() == Some(head_id) { Plan::UpToDate } else { Plan::Adopt };
    }
    let unchanged_here = state.digest.as_deref() == Some(local);
    if state.base.as_deref() == Some(head_id) {
        return if unchanged_here { Plan::UpToDate } else { Plan::Upload };
    }
    if unchanged_here && state.base.is_some() {
        Plan::Download
    } else {
        Plan::Conflict
    }
}

// ------------------------------------------------------------------------------------------------ сеть

/// Сайт и хранилище. Настоящая — `Site` (вход игрока + reqwest), в тестах — подделка в памяти.
pub trait Remote: Sync {
    fn call(&self, method: &str, route: &str, body: Option<Value>) -> impl std::future::Future<Output = Res<(u16, Value)>> + Send;
    fn put(&self, url: &str, headers: &[(String, String)], bytes: Vec<u8>) -> impl std::future::Future<Output = Res<()>> + Send;
    fn get(&self, url: &str, limit: usize) -> impl std::future::Future<Output = Res<Vec<u8>>> + Send;
}

pub struct Site(pub crate::account::Accounts);

impl Remote for Site {
    async fn call(&self, method: &str, route: &str, body: Option<Value>) -> Res<(u16, Value)> {
        let r = self.0.api(method, route, body).await?;
        Ok((r.status, r.data))
    }
    async fn put(&self, url: &str, headers: &[(String, String)], bytes: Vec<u8>) -> Res<()> {
        let mut last = String::new();
        for attempt in 0..3u64 {
            if attempt > 0 {
                tokio::time::sleep(std::time::Duration::from_millis(800 * attempt)).await;
            }
            let mut req = crate::net::client().put(url).timeout(std::time::Duration::from_secs(180)).body(bytes.clone());
            for (k, v) in headers.iter().filter(|(k, _)| !k.eq_ignore_ascii_case("content-length")) {
                req = req.header(k.as_str(), v.as_str());
            }
            match req.send().await {
                Ok(r) if r.status().is_success() => return Ok(()),
                Ok(r) if r.status().is_client_error() => return Err(format!("Облако не приняло часть мира (код {}).", r.status().as_u16())),
                Ok(r) => last = format!("код {}", r.status().as_u16()),
                Err(e) => last = crate::net::error_code(&e).to_string(),
            }
        }
        Err(format!("Не получилось отправить часть мира в облако ({last}). Продолжу при следующей попытке."))
    }
    async fn get(&self, url: &str, limit: usize) -> Res<Vec<u8>> {
        crate::net::get_bytes(url, limit, None).await
    }
}

fn err_of(status: u16, v: &Value) -> String {
    v["error"].as_str().map(str::to_owned).unwrap_or_else(|| format!("Облако ответило кодом {status}."))
}

/// Ход загрузки или восстановления для интерфейса.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub stage: &'static str,
    pub done_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "result")]
pub enum Outcome {
    UpToDate { version: Value },
    Uploaded { version: Value, sent_bytes: u64 },
    /// В облаке новее, здесь не менялось: интерфейс предлагает скачать (или качает сам, если так настроено).
    CloudNewer { cloud: Value },
    Conflict { cloud: Value, mine: Value },
    Busy { message: String },
    NeedPlus { message: String },
    Quota { message: String, used: u64, limit: u64, need: u64 },
}

pub struct Device {
    pub id: String,
    pub name: String,
}

/// Устройство: случайный id в корне данных лаунчера (один на ПК) и имя компьютера.
pub fn device(root: &Path) -> Device {
    let path = root.join(".vorda-device");
    let id = fs::read_to_string(&path).ok().map(|s| s.trim().to_string()).filter(|s| (8..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')).unwrap_or_else(|| {
        let mut h = Sha256::new();
        h.update(util::time_ms().to_le_bytes());
        h.update(format!("{:?}{}", std::thread::current().id(), std::process::id()));
        let id = format!("pc-{}", &hex(&h.finalize())[..20]);
        let _ = fs::write(&path, &id);
        id
    });
    let name = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_else(|_| "Мой ПК".into()).chars().filter(|c| !c.is_control()).take(40).collect();
    Device { id, name }
}

pub struct SyncRequest<'a> {
    pub instance: &'a Path,
    pub folder: &'a str,
    /// `<сборка>/<папка мира>` — как узнать тот же мир на другом ПК.
    pub key: String,
    pub name: String,
    pub pack: Option<Value>,
    pub device: &'a Device,
    /// `Some("mine")` — игрок выбрал «Оставить эту» в конфликте.
    pub resolve: Option<&'a str>,
    /// `showcase` — замороженная копия для Витрины (без VORDA+, без конфликтов).
    pub kind: &'a str,
}

/// Сохранить мир в облако: состав → сайт → недостающие части → commit. Повторный вызов докачивает.
pub async fn sync<R: Remote>(remote: &R, req: SyncRequest<'_>, on: &(dyn Fn(Progress) + Sync)) -> Res<Outcome> {
    let world = world_dir(req.instance, req.folder)?;
    if world_busy(&world) {
        return Ok(Outcome::Busy { message: BUSY.into() });
    }
    on(Progress { stage: "scan", done_bytes: 0, total_bytes: 0 });
    let index_path = cloud_dir(req.instance).join(format!("{}.json", req.folder));
    let mut index: Index = util::read_json(&index_path, 16 * 1024 * 1024).ok().flatten().unwrap_or_default();
    let files = scan(&world, &mut index)?;
    fs::create_dir_all(cloud_dir(req.instance)).map_err(|_| "Не удалось записать индекс облака.")?;
    util::write_json(&index_path, &index)?;
    let local = digest(&files);
    let mut state = state_of(req.instance, req.folder);
    let body = json!({
        "kind": req.kind, "key": req.key, "name": req.name, "pack": req.pack, "base": state.base,
        "device": {"id": req.device.id, "name": req.device.name}, "files": files, "resolve": req.resolve,
    });
    let (status, r) = remote.call("POST", "worlds/sync", Some(body)).await?;
    match status {
        402 => return Ok(Outcome::NeedPlus { message: err_of(status, &r) }),
        413 => return Ok(Outcome::Quota { message: err_of(status, &r), used: r["used"].as_u64().unwrap_or(0), limit: r["limit"].as_u64().unwrap_or(0), need: r["need"].as_u64().unwrap_or(0) }),
        409 if r["code"] == "conflict" => {
            // Здесь не менялось с прошлой синхронизации — это не конфликт, а «в облаке новее».
            if req.resolve.is_none() && state.digest.as_deref() == Some(local.as_str()) && state.base.is_some() {
                return Ok(Outcome::CloudNewer { cloud: r["cloud"].clone() });
            }
            return Ok(Outcome::Conflict { cloud: r["cloud"].clone(), mine: r["mine"].clone() });
        }
        200 if r["upToDate"] == true => {
            state = SyncState { world_id: state.world_id, base: r["version"]["id"].as_str().map(str::to_owned), digest: Some(local), synced_at: Some(util::iso_now()) };
            save_state(req.instance, req.folder, &state)?;
            return Ok(Outcome::UpToDate { version: r["version"].clone() });
        }
        201 => {}
        _ => return Err(err_of(status, &r)),
    }
    let vid = r["version"]["id"].as_str().ok_or("Облако ответило странно.")?.to_string();
    // Где взять каждую часть: файл и номер части.
    let mut whence: HashMap<String, (String, u64, u64)> = HashMap::new();
    for f in &files {
        for (n, x) in f.parts.iter().enumerate() {
            whence.entry(x.h.clone()).or_insert((f.p.clone(), n as u64, f.size));
        }
    }
    let missing: Vec<String> = r["missing"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_owned)).collect();
    let total: u64 = r["missingBytes"].as_u64().unwrap_or(0);
    let mut urls: HashMap<String, Value> = r["urls"].as_object().map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
    let (mut sent, mut done) = (0u64, Vec::new());
    for (i, h) in missing.iter().enumerate() {
        if !urls.contains_key(h) {
            let batch: Vec<&String> = missing[i..].iter().take(URL_BATCH).collect();
            let (st, u) = remote.call("POST", &format!("worlds/versions/{vid}/urls"), Some(json!({"op": "put", "parts": batch}))).await?;
            if st != 200 {
                return Err(err_of(st, &u));
            }
            urls.extend(u["urls"].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.clone())));
        }
        let link = urls.get(h).ok_or("Облако не дало ссылку на часть мира.")?;
        let (rel, n, size) = whence.get(h).ok_or("Облако просит часть, которой нет в мире.")?;
        if world_busy(&world) {
            return Ok(Outcome::Busy { message: BUSY.into() });
        }
        let (part, z) = pack_part(&read_part(&world.join(rel), *n, *size)?)?;
        if &part.h != h {
            return Ok(Outcome::Busy { message: "Мир изменился, пока шла загрузка — сохраню ещё раз после игры.".into() });
        }
        let headers: Vec<(String, String)> = link["headers"].as_object().into_iter().flatten().filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string()))).collect();
        remote.put(link["url"].as_str().ok_or("Облако не дало ссылку на часть мира.")?, &headers, z).await?;
        sent += part.z;
        done.push(h.clone());
        if done.len() >= DONE_BATCH || i + 1 == missing.len() {
            let (st, d) = remote.call("POST", &format!("worlds/versions/{vid}/done"), Some(json!({"parts": done}))).await?;
            if st != 200 {
                return Err(err_of(st, &d));
            }
            done.clear();
        }
        on(Progress { stage: "upload", done_bytes: sent, total_bytes: total.max(sent) });
    }
    let (st, c) = remote.call("POST", &format!("worlds/versions/{vid}/commit"), Some(json!({}))).await?;
    if st != 200 {
        return Err(err_of(st, &c));
    }
    state = SyncState { world_id: r["world"]["id"].as_str().map(str::to_owned), base: Some(vid), digest: Some(local), synced_at: Some(util::iso_now()) };
    if req.kind == "cloud" {
        save_state(req.instance, req.folder, &state)?;
    }
    Ok(Outcome::Uploaded { version: c["version"].clone(), sent_bytes: sent })
}

fn inflate(z: &[u8], want: u64) -> Res<Vec<u8>> {
    let mut out = Vec::with_capacity(want as usize);
    flate2::read::ZlibDecoder::new(z).take(want + 1).read_to_end(&mut out).map_err(|_| "Часть мира повреждена.")?;
    if out.len() as u64 != want {
        return Err("Часть мира повреждена.".into());
    }
    Ok(out)
}

/// Скачать копию (`files` — состав, `link` — маршрут ссылок) во временную папку и проверить каждую часть.
pub async fn fetch<R: Remote>(remote: &R, files: &[FileEntry], urls_route: &str, into: &Path, on: &(dyn Fn(Progress) + Sync)) -> Res<()> {
    let total: u64 = files.iter().map(|f| f.size).sum();
    let all: Vec<String> = files.iter().flat_map(|f| f.parts.iter().map(|x| x.h.clone())).collect::<HashSet<_>>().into_iter().collect();
    let mut urls: HashMap<String, String> = HashMap::new();
    for batch in all.chunks(URL_BATCH) {
        let (st, u) = remote.call("POST", urls_route, Some(json!({"op": "get", "parts": batch}))).await?;
        if st != 200 {
            return Err(err_of(st, &u));
        }
        urls.extend(u["urls"].as_object().into_iter().flatten().filter_map(|(k, v)| v["url"].as_str().map(|s| (k.clone(), s.to_string()))));
    }
    let mut got = 0u64;
    for f in files {
        let rel = clean_rel(&f.p).ok_or("Странный путь в копии мира.")?;
        let path = into.join(&rel);
        fs::create_dir_all(path.parent().unwrap_or(into)).map_err(|_| "Не удалось создать папку мира. Хватает ли места на диске?")?;
        let mut out = fs::File::create(&path).map_err(|_| "Не удалось записать мир. Хватает ли места на диске?")?;
        for x in &f.parts {
            let url = urls.get(&x.h).ok_or("Облако не дало ссылку на часть мира.")?;
            let z = remote.get(url, x.z as usize + 1).await?;
            if z.len() as u64 != x.z || hex(&Sha256::digest(&z)) != x.h {
                return Err("Часть мира пришла повреждённой — попробуй ещё раз.".into());
            }
            out.write_all(&inflate(&z, x.s)?).map_err(|_| "Не удалось записать мир. Хватает ли места на диске?")?;
            got += x.s;
            on(Progress { stage: "download", done_bytes: got, total_bytes: total });
        }
        if out.metadata().map(|m| m.len()).unwrap_or(0) != f.size {
            return Err("Файл мира собрался не того размера.".into());
        }
    }
    Ok(())
}

fn parse_files(v: &Value) -> Res<Vec<FileEntry>> {
    serde_json::from_value(v.clone()).map_err(|_| "Облако прислало странный состав мира.".to_string())
}

/// Восстановить копию из облака: в `saves/<folder>` (прежний мир — снимком Машины времени) или новым миром рядом.
pub async fn restore<R: Remote>(remote: &R, instance: &Path, folder: &str, version: &str, as_new: Option<&str>, on: &(dyn Fn(Progress) + Sync)) -> Res<String> {
    if !(8..=64).contains(&version.len()) || !version.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        return Err("Копия не найдена.".into());
    }
    let target_name = match as_new {
        Some(n) => {
            let n = util::clean_text(n, 60);
            if !util::valid_file_name(&n) || instance.join("saves").join(&n).exists() {
                return Err("Мир с таким именем уже есть — выбери другое.".into());
            }
            n
        }
        None if util::valid_file_name(folder) => folder.to_string(),
        None => return Err("Мир не найден.".into()),
    };
    let target = instance.join("saves").join(&target_name);
    if target.exists() && world_busy(&target) {
        return Err(BUSY.replace("сохраню в облако", "восстановлю"));
    }
    let (st, v) = remote.call("GET", &format!("worlds/versions/{version}"), None).await?;
    if st != 200 {
        return Err(err_of(st, &v));
    }
    let files = parse_files(&v["filesList"])?;
    let tmp = instance.join("saves").join(format!(".{target_name}.cloud-{}", util::time_ms()));
    let result = fetch(remote, &files, &format!("worlds/versions/{version}/urls"), &tmp, on).await;
    if let Err(e) = result {
        let _ = fs::remove_dir_all(&tmp);
        return Err(e);
    }
    if target.exists() {
        // Прежний мир — в Машину времени: вернуться можно всегда.
        crate::maintenance::create(instance, "world", Some(&target_name), Some("Перед загрузкой из облака"), true, &util::Cancel::new())?;
        fs::remove_dir_all(&target).map_err(|_| "Не удалось заменить мир — закрой игру и попробуй снова.")?;
    }
    fs::rename(&tmp, &target).map_err(|_| "Не удалось поставить мир на место.")?;
    if as_new.is_none() {
        let mut index = Index::default();
        let local = digest(&scan(&target, &mut index)?);
        let _ = util::write_json(&cloud_dir(instance).join(format!("{target_name}.json")), &index);
        let mut s = state_of(instance, &target_name);
        s.base = Some(version.to_string());
        s.digest = Some(local);
        s.synced_at = Some(util::iso_now());
        save_state(instance, &target_name, &s)?;
    }
    Ok(target_name)
}

/// Мир с Витрины Музея: состав и ссылки — от работы `museum/media/<id>/world`; ставится новым миром в сборку.
pub async fn fetch_showcase<R: Remote>(remote: &R, instance: &Path, media_id: &str, name: &str, on: &(dyn Fn(Progress) + Sync)) -> Res<String> {
    if media_id.len() != 22 || !media_id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return Err("Работа не найдена.".into());
    }
    let (st, v) = remote.call("GET", &format!("museum/media/{media_id}/world"), None).await?;
    if st != 200 {
        return Err(err_of(st, &v));
    }
    let files = parse_files(&v["files"])?;
    let base = util::clean_text(name, 50);
    let base = if util::valid_file_name(&base) { base } else { "Мир с Витрины".to_string() };
    let mut folder = base.clone();
    let mut n = 2;
    while instance.join("saves").join(&folder).exists() {
        folder = format!("{base} ({n})");
        n += 1;
    }
    fs::create_dir_all(instance.join("saves")).map_err(|_| "Не удалось создать папку миров.")?;
    let tmp = instance.join("saves").join(format!(".{folder}.museum-{}", util::time_ms()));
    // Ссылки на части — POST museum/media/<id>/world/urls {parts} (op сайт там не читает).
    if let Err(e) = fetch(remote, &files, &format!("museum/media/{media_id}/world/urls"), &tmp, on).await {
        let _ = fs::remove_dir_all(&tmp);
        return Err(e);
    }
    fs::rename(&tmp, instance.join("saves").join(&folder)).map_err(|_| "Не удалось поставить мир на место.")?;
    Ok(folder)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vorda-cloud-{name}-{}-{}", std::process::id(), util::time_ms()));
        fs::create_dir_all(&d).unwrap();
        d
    }
    fn make_world(root: &Path, folder: &str) -> PathBuf {
        let w = root.join("saves").join(folder);
        fs::create_dir_all(w.join("region")).unwrap();
        fs::write(w.join("level.dat"), b"level-1").unwrap();
        fs::write(w.join("session.lock"), b"x").unwrap();
        let big: Vec<u8> = (0..(PART_RAW as usize + 5000)).map(|i| (i * 31 % 251) as u8).collect();
        fs::write(w.join("region").join("r.0.0.mca"), big).unwrap();
        w
    }

    #[test]
    fn scan_splits_files_and_reuses_index() {
        let root = tmp("scan");
        let w = make_world(&root, "Остров");
        let mut index = Index::default();
        let a = scan(&w, &mut index).unwrap();
        assert_eq!(a.iter().map(|f| f.p.as_str()).collect::<Vec<_>>(), ["level.dat", "region/r.0.0.mca"]);
        assert_eq!(a[1].parts.len(), 2);
        assert_eq!(a[1].parts[1].s, 5000);
        assert!(!a.iter().any(|f| f.p == "session.lock"));
        // Второй проход: индекс тот же — результат тот же; поменяли файл — поменялись его части.
        let b = scan(&w, &mut index).unwrap();
        assert_eq!(a, b);
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(w.join("level.dat"), b"level-2").unwrap();
        let c = scan(&w, &mut index).unwrap();
        assert_ne!(a[0].parts, c[0].parts);
        assert_eq!(a[1].parts, c[1].parts);
        assert_ne!(digest(&a), digest(&c));
        let _ = fs::remove_dir_all(root);
    }

    /// Тот же отпечаток, что у сайта (lib/cloud/worlds.mjs: sha256(JSON.stringify([[p,size,[h…]]])).
    #[test]
    fn digest_matches_site() {
        let f = vec![
            FileEntry { p: "level.dat".into(), size: 3, parts: vec![Part { h: "a".repeat(64), z: 11, s: 3 }] },
            FileEntry { p: "region/Мир.mca".into(), size: 5, parts: vec![Part { h: "b".repeat(64), z: 9, s: 5 }] },
        ];
        // node -e 'sha256(JSON.stringify([["level.dat",3,["a…"]],["region/Мир.mca",5,["b…"]]]))'
        assert_eq!(digest(&f), "44f7548c24d31aa15fee70d4122e27c98a71cfa320f3ce0bfebd9149ac59dd19");
    }

    /// Маршруты сайта открыты лаунчеру только в сборке с VORDA_CLOUD; id копий — UUID.
    #[test]
    fn site_routes_follow_the_flag() {
        use crate::account::route_allowed;
        let v = "0f8e2c1a-1b2c-4d3e-8f90-a1b2c3d4e5f6";
        for (m, r) in [("GET", "worlds".to_string()), ("POST", "worlds/sync".into()), ("POST", format!("worlds/versions/{v}/commit")), ("PUT", format!("worlds/versions/{v}"))] {
            assert_eq!(route_allowed(m, &r), ENABLED, "{m} {r}");
        }
        assert!(!route_allowed("POST", "worlds/versions/../commit"));
        assert!(!route_allowed("POST", "worlds/versions/not-a-uuid/commit"));
        assert!(!route_allowed("DELETE", "worlds/sync"));
    }

    #[test]
    fn paths_are_strict() {
        for bad in ["../x", "/abs", "a/../b", "C:/x", "session.lock", "a/b.", "x?y"] {
            assert_eq!(clean_rel(bad), None, "{bad}");
        }
        assert_eq!(clean_rel("region\\r.0.0.mca").as_deref(), Some("region/r.0.0.mca"));
        assert_eq!(clean_rel("DIM-1/region/r.0.0.mca").as_deref(), Some("DIM-1/region/r.0.0.mca"));
    }

    #[test]
    fn plan_covers_two_pcs() {
        let s = |base: Option<&str>, d: Option<&str>| SyncState { base: base.map(str::to_owned), digest: d.map(str::to_owned), ..Default::default() };
        assert_eq!(plan("L", &s(None, None), None), Plan::Upload);
        assert_eq!(plan("L", &s(Some("v1"), Some("L")), Some(("v1", "L"))), Plan::UpToDate);
        assert_eq!(plan("L2", &s(Some("v1"), Some("L")), Some(("v1", "L"))), Plan::Upload);
        assert_eq!(plan("L", &s(Some("v1"), Some("L")), Some(("v2", "C"))), Plan::Download);
        assert_eq!(plan("L2", &s(Some("v1"), Some("L")), Some(("v2", "C"))), Plan::Conflict);
        assert_eq!(plan("C", &s(Some("v1"), Some("L")), Some(("v2", "C"))), Plan::Adopt);
        assert_eq!(plan("L", &s(None, None), Some(("v2", "C"))), Plan::Conflict, "новый ПК с другим миром под тем же именем");
    }

    #[test]
    fn busy_while_game_holds_lock() {
        let root = tmp("busy");
        let w = make_world(&root, "Шахты");
        assert!(!world_busy(&w));
        let f = fs::OpenOptions::new().read(true).write(true).open(w.join("session.lock")).unwrap();
        f.lock().unwrap();
        assert!(world_busy(&w));
        f.unlock().unwrap();
        drop(f);
        assert!(!world_busy(&w));
        let _ = fs::remove_dir_all(root);
    }

    /// Подделка сайта и хранилища: та же логика «каких частей нет», докачка, commit, восстановление.
    #[derive(Default)]
    struct Fake {
        blobs: Mutex<HashMap<String, Vec<u8>>>,
        versions: Mutex<Vec<(String, Vec<FileEntry>, String)>>,
        open: Mutex<Option<(String, Vec<FileEntry>, String)>>,
        fail_put_after: Mutex<Option<usize>>,
        puts: Mutex<usize>,
    }
    impl Remote for Fake {
        async fn call(&self, method: &str, route: &str, body: Option<Value>) -> Res<(u16, Value)> {
            let body = body.unwrap_or(Value::Null);
            match (method, route) {
                ("POST", "worlds/sync") => {
                    let files: Vec<FileEntry> = serde_json::from_value(body["files"].clone()).unwrap();
                    let d = digest(&files);
                    let head = self.versions.lock().unwrap().last().cloned();
                    if let Some((id, _, hd)) = &head {
                        if *hd == d {
                            return Ok((200, json!({"upToDate": true, "version": {"id": id}})));
                        }
                        if body["base"].as_str() != Some(id) && body["resolve"] != "mine" {
                            return Ok((409, json!({"code": "conflict", "cloud": {"id": id}, "mine": {}})));
                        }
                    }
                    let mut open = self.open.lock().unwrap();
                    let vid = match &*open {
                        Some((id, _, od)) if *od == d => id.clone(),
                        _ => format!("{:032x}", util::time_ms() as u128 + self.versions.lock().unwrap().len() as u128 * 7),
                    };
                    *open = Some((vid.clone(), files.clone(), d));
                    let have = self.blobs.lock().unwrap();
                    let missing: Vec<String> = files.iter().flat_map(|f| f.parts.iter()).filter(|x| !have.contains_key(&x.h)).map(|x| x.h.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
                    let urls: serde_json::Map<String, Value> = missing.iter().map(|h| (h.clone(), json!({"url": format!("mem://{h}"), "headers": {"Content-Length": "1"}}))).collect();
                    Ok((201, json!({"version": {"id": vid}, "world": {"id": "w1"}, "missing": missing, "urls": urls})))
                }
                ("POST", r) if r.ends_with("/done") => Ok((200, json!({"ok": true}))),
                ("POST", r) if r.ends_with("/commit") => {
                    let (id, files, d) = self.open.lock().unwrap().take().unwrap();
                    let have = self.blobs.lock().unwrap();
                    if files.iter().flat_map(|f| f.parts.iter()).any(|x| !have.contains_key(&x.h)) {
                        return Ok((409, json!({"error": "missing"})));
                    }
                    self.versions.lock().unwrap().push((id.clone(), files, d));
                    Ok((200, json!({"version": {"id": id}})))
                }
                ("POST", r) if r.ends_with("/urls") => {
                    let urls: serde_json::Map<String, Value> = body["parts"].as_array().unwrap().iter().map(|h| (h.as_str().unwrap().to_string(), json!({"url": format!("mem://{}", h.as_str().unwrap())}))).collect();
                    Ok((200, json!({"urls": urls})))
                }
                ("GET", r) if r.starts_with("worlds/versions/") => {
                    let id = r.rsplit('/').next().unwrap();
                    let v = self.versions.lock().unwrap().iter().find(|v| v.0 == id).cloned().unwrap();
                    Ok((200, json!({"id": id, "filesList": v.1})))
                }
                _ => Ok((404, json!({"error": "нет"}))),
            }
        }
        async fn put(&self, url: &str, _h: &[(String, String)], bytes: Vec<u8>) -> Res<()> {
            let mut puts = self.puts.lock().unwrap();
            if self.fail_put_after.lock().unwrap().is_some_and(|n| *puts >= n) {
                return Err("связь оборвалась".into());
            }
            *puts += 1;
            let h = url.trim_start_matches("mem://").to_string();
            assert_eq!(hex(&Sha256::digest(&bytes)), h, "часть совпадает со своим хешем");
            self.blobs.lock().unwrap().insert(h, bytes);
            Ok(())
        }
        async fn get(&self, url: &str, _limit: usize) -> Res<Vec<u8>> {
            Ok(self.blobs.lock().unwrap().get(url.trim_start_matches("mem://")).cloned().ok_or("нет")?)
        }
    }

    fn req<'a>(root: &'a Path, folder: &'a str, dev: &'a Device, resolve: Option<&'a str>) -> SyncRequest<'a> {
        SyncRequest { instance: root, folder, key: format!("Pack/{folder}"), name: folder.into(), pack: None, device: dev, resolve, kind: "cloud" }
    }

    #[tokio::test]
    async fn upload_resume_restore_and_conflict() {
        let root = tmp("sync");
        let w = make_world(&root, "Остров");
        let dev = Device { id: "pc-test-0001".into(), name: "Дом".into() };
        let fake = Fake::default();
        let quiet = |_: Progress| {};
        // Обрыв после первой части → ошибка; следующий запуск докачивает ту же копию.
        *fake.fail_put_after.lock().unwrap() = Some(1);
        assert!(sync(&fake, req(&root, "Остров", &dev, None), &quiet).await.is_err());
        *fake.fail_put_after.lock().unwrap() = None;
        let up = sync(&fake, req(&root, "Остров", &dev, None), &quiet).await.unwrap();
        let Outcome::Uploaded { version, .. } = up else { panic!("{up:?}") };
        let v1 = version["id"].as_str().unwrap().to_string();
        assert!(matches!(sync(&fake, req(&root, "Остров", &dev, None), &quiet).await.unwrap(), Outcome::UpToDate { .. }));
        // Изменили только level.dat → уходит одна часть.
        fs::write(w.join("level.dat"), b"level-2").unwrap();
        *fake.puts.lock().unwrap() = 0;
        assert!(matches!(sync(&fake, req(&root, "Остров", &dev, None), &quiet).await.unwrap(), Outcome::Uploaded { .. }));
        assert_eq!(*fake.puts.lock().unwrap(), 1);
        // Второй ПК начал с v1 и поменял мир — конфликт; «Оставить эту» — загрузка поверх.
        let mut st = state_of(&root, "Остров");
        st.base = Some(v1.clone());
        save_state(&root, "Остров", &st).unwrap();
        fs::write(w.join("level.dat"), b"level-other-pc").unwrap();
        assert!(matches!(sync(&fake, req(&root, "Остров", &dev, None), &quiet).await.unwrap(), Outcome::Conflict { .. }));
        assert!(matches!(sync(&fake, req(&root, "Остров", &dev, Some("mine")), &quiet).await.unwrap(), Outcome::Uploaded { .. }));
        // Восстановление v1 отдельным миром: байты те же, исходный мир не тронут.
        let name = restore(&fake, &root, "Остров", &v1, Some("Остров (копия)"), &quiet).await.unwrap();
        let copy = root.join("saves").join(&name);
        assert_eq!(fs::read(copy.join("level.dat")).unwrap(), b"level-1");
        assert_eq!(fs::read(copy.join("region/r.0.0.mca")).unwrap(), fs::read(w.join("region/r.0.0.mca")).unwrap());
        // Восстановление поверх: прежний мир — снимком Машины времени.
        restore(&fake, &root, "Остров", &v1, None, &quiet).await.unwrap();
        assert_eq!(fs::read(w.join("level.dat")).unwrap(), b"level-1");
        assert!(crate::maintenance::list(&root).iter().any(|s| s.label == "Перед загрузкой из облака"));
        assert_eq!(state_of(&root, "Остров").base.as_deref(), Some(v1.as_str()));
        let _ = fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn waits_while_game_writes() {
        let root = tmp("wait");
        let w = make_world(&root, "Мир");
        let f = fs::OpenOptions::new().read(true).write(true).open(w.join("session.lock")).unwrap();
        f.lock().unwrap();
        let dev = Device { id: "pc-test-0002".into(), name: "Дом".into() };
        let out = sync(&Fake::default(), req(&root, "Мир", &dev, None), &|_| {}).await.unwrap();
        assert!(matches!(out, Outcome::Busy { .. }));
        f.unlock().unwrap();
        let _ = fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn broken_part_is_rejected_on_download() {
        let root = tmp("bad");
        make_world(&root, "Мир");
        let dev = Device { id: "pc-test-0003".into(), name: "Дом".into() };
        let fake = Fake::default();
        let Outcome::Uploaded { version, .. } = sync(&fake, req(&root, "Мир", &dev, None), &|_| {}).await.unwrap() else { panic!() };
        for v in fake.blobs.lock().unwrap().values_mut() {
            v[3] ^= 0xff;
        }
        let r = restore(&fake, &root, "Мир", version["id"].as_str().unwrap(), Some("Мир 2"), &|_| {}).await;
        assert!(r.unwrap_err().contains("повреждённой"));
        assert!(!root.join("saves").join("Мир 2").exists(), "недокачанный мир убран");
        let _ = fs::remove_dir_all(root);
    }
}
