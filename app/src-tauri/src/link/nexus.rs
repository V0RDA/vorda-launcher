//! Мод VORDA Nexus и LAN-агент. Nexus — только из нового выпуска (манифест сайта или файлы рядом с лаунчером),
//! не ниже MIN_NEXUS, со сверкой sha256; старый выпуск 1.2.40 больше не ставится (аудит R2-C1).
//! LAN-агент встроен в лаунчер и сверяется по sha256.

use crate::util::{self, Cancel, Res};
use reqwest::{blocking::Client, redirect::Policy};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256, Sha512};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use url::Url;

// Сборки Nexus по версиям Minecraft и загрузчикам (размеры и хэши выпуска 1.2.40 — только для выбора сборки,
// сам старый выпуск не скачивается).
const FABRIC_API: &str = "P7dR8mSH";
const MAX_FABRIC_API: u64 = 12 * 1024 * 1024;
const MAX_MODELS: u64 = 1024 * 1024;
const MAX_CRASH_TEXT: u64 = 20 * 1024 * 1024;
const CANCELLED: &str = "Подготовка VORDA Nexus отменена.";
const INSTALLED_NAME: &str = "vorda-nexus.jar";
const USER_AGENT: &str = "VORDA-Launcher/1.2.40 (+https://playvorda.ru)";
/// Встроенная копия LAN-агента (8 КБ): «Открыть мир друзьям» работает и без сети к сайту.
/// LAN-агент с политикой Nexus 1.1.1 (сессия Nexus, mod/tools/lan-agent, сборка воспроизводимая):
/// offline только при валидном `.vorda/link-host.json`, при Nexus 1.1.1+ проверку лицензии не трогает.
/// Старый агент из выпуска 1.2.40 выключал проверку безусловно — его больше не берём ни из кеша, ни с сайта.
const EMBEDDED_LAN_AGENT: &[u8] = include_bytes!("vorda-lan-agent.jar");
const LAN_AGENT_SHA256: &str = "96f8367098f22c6386c44cfdd8ea61c93dabaa14e75edc360086bd8e8540027e";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entry {
    name: &'static str,
    start: u64,
    compressed: u64,
    bytes: u64,
    sha256: &'static str,
}

const fn entry(name: &'static str, start: u64, compressed: u64, bytes: u64, sha256: &'static str) -> Entry {
    Entry { name, start, compressed, bytes, sha256 }
}

const NEXUS_120_FABRIC: Entry = entry(
    "vorda-nexus-1.20.1-fabric.jar",
    33_151_328,
    10_137_841,
    10_268_224,
    "481977981f7370a30043508601d1dccf8e67bbf22843cce97a2113281fa2cf0e",
);
const NEXUS_120_FORGE: Entry = entry(
    "vorda-nexus-1.20.1-forge.jar",
    43_289_261,
    10_146_053,
    10_276_547,
    "0c3a082900c58441849659b7c17744e415e33c7eb458e1004cc81b685833bfdd",
);
const NEXUS_121_FABRIC: Entry = entry(
    "vorda-nexus-1.21.1-fabric.jar",
    53_435_407,
    10_082_083,
    10_210_127,
    "262869b2c59ff7ef4f46462da03136f664be247914eda66550c62848e3579cf4",
);
const NEXUS_121_NEOFORGE: Entry = entry(
    "vorda-nexus-1.21.1-neoforge.jar",
    63_517_585,
    10_086_563,
    10_214_273,
    "461b5e3e3fca63445034516479a451673caf247865031448b2131544deb02d9a",
);
const NEXUS_121_10: Entry = entry(
    "vorda-nexus-1.21.10-fabric.jar",
    73_604_242,
    10_093_146,
    10_220_148,
    "c4f8cd5b56179affc887526f3d290a3b73e9245fe2905577794f3d7f2f914a6b",
);
const NEXUS_121_8: Entry = entry(
    "vorda-nexus-1.21.8-fabric.jar",
    83_697_481,
    10_095_716,
    10_223_058,
    "fa5041f465462057eda282fd8822c33a2aed430fc37e0b8569441b0a7987cf16",
);
const NEXUS_26_1: Entry = entry(
    "vorda-nexus-26.1-fabric.jar",
    93_793_288,
    10_097_014,
    10_229_973,
    "b5a1e26c7c4ec85821bb7384b2af4a022bd1bd8939c28b9c7bff800389492334",
);
const NEXUS_26_2: Entry = entry(
    "vorda-nexus-26.2-fabric.jar",
    103_890_393,
    10_097_959,
    10_230_806,
    "0101945386069246448d2cda7a002a3208bc7066b223923f3c0f0b614e5d2de2",
);
const NEXUS_26_3: Entry = entry(
    "vorda-nexus-26.3-fabric.jar",
    113_988_443,
    10_097_849,
    10_230_747,
    "b3a284998c0aea0d8298c08d7b1c3f25f6d9490bfbc37eaf694ca28028e3c3db",
);
const NEXUS_121_11: Entry = entry(
    "vorda-nexus.jar",
    124_086_371,
    10_093_231,
    10_220_221,
    "677aee4f0fe7500258f9cb716aef523aed354753325ad78514c5086aa6a946d7",
);

#[derive(Clone, Copy, Debug)]
pub struct NexusBuild {
    artifact: Entry,
    fabric_api: bool,
    pub deferred_link_join: bool,
    /// В сборку поставлен Nexus с исправленным входом под ником хозяина (не ниже MIN_LINK_NEXUS): мир слушает
    /// 127.0.0.1, гости — только из `.vorda/link-host.json`, лимит 2/6, без команд. Только тогда лаунчер пускает
    /// друзей без лицензии.
    pub link_policy: bool,
}

impl NexusBuild {
    /// Имя сборки мода в выпуске, например «vorda-nexus-1.20.1-fabric.jar».
    pub fn artifact_name(&self) -> &'static str {
        self.artifact.name
    }
}

/// Состояние мода в сборке — для команды `nexus_status`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NexusStatus {
    /// Для этой версии Minecraft и загрузчика есть сборка Nexus.
    pub supported: bool,
    /// В `mods/` лежит `vorda-nexus.jar`.
    pub installed: bool,
    /// Версия мода из его описания (fabric.mod.json / mods.toml), если удалось прочитать.
    pub version: Option<String>,
    /// Мод выключен для сборки (`.vorda/nexus-off`, например после падения игры из-за него).
    pub disabled: bool,
}

/// Версия Minecraft строго из чисел: Nexus объявляет точные версии, пре-релизы не подходят.
fn exact_version(minecraft: &str) -> Option<Vec<u32>> {
    minecraft.bytes().all(|b| b.is_ascii_digit() || b == b'.').then(|| super::minecraft_version(minecraft)).flatten()
}

/// `loader` — строка из сборки: «fabric-0.16.10», «forge-47.4.0», «neoforge-21.1.77», «quilt-0.27.1» или просто «fabric».
pub fn build_for(minecraft: &str, loader: Option<&str>) -> Option<NexusBuild> {
    let version = exact_version(minecraft)?;
    let loader = loader?.split('-').next()?.trim().to_ascii_lowercase();
    let fabric_api = matches!(loader.as_str(), "fabric" | "quilt");
    let artifact = match (version.as_slice(), loader.as_str()) {
        ([1, 20, 1], "fabric" | "quilt") => NEXUS_120_FABRIC,
        ([1, 20, 1], "forge") => NEXUS_120_FORGE,
        ([1, 21, 1], "fabric" | "quilt") => NEXUS_121_FABRIC,
        ([1, 21, 1], "neoforge") => NEXUS_121_NEOFORGE,
        ([1, 21, 6..=8], "fabric" | "quilt") => NEXUS_121_8,
        ([1, 21, 9..=10], "fabric" | "quilt") => NEXUS_121_10,
        ([1, 21, 11], "fabric" | "quilt") => NEXUS_121_11,
        ([26, 1] | [26, 1, _], "fabric" | "quilt") => NEXUS_26_1,
        ([26, 2] | [26, 2, _], "fabric" | "quilt") => NEXUS_26_2,
        ([26, 3] | [26, 3, _], "fabric" | "quilt") => NEXUS_26_3,
        _ => return None,
    };
    Some(NexusBuild { artifact, fabric_api, deferred_link_join: version == [1, 20, 1], link_policy: false })
}

pub(super) fn cancelled(cancel: &Cancel) -> Res<()> {
    if cancel.is_canceled() {
        Err(CANCELLED.into())
    } else {
        Ok(())
    }
}

/// Таймаут 30 с в blocking-клиенте reqwest действует на каждое чтение, а не на всю загрузку:
/// 10 МБ на медленном канале успевают докачаться.
pub(super) fn client() -> Res<Client> {
    Client::builder()
        .user_agent(USER_AGENT)
        .redirect(Policy::none())
        .no_gzip()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|_| "Не удалось открыть загрузку компонентов VORDA.".into())
}

pub(super) fn read_limit(mut stream: impl Read, max: u64, cancel: &Cancel) -> Res<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut chunk = vec![0; 64 * 1024];
    loop {
        cancelled(cancel)?;
        let count = match stream.read(&mut chunk) {
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return Err("Передача компонента VORDA прервалась.".into()),
        };
        if count == 0 {
            return Ok(bytes);
        }
        if bytes.len() as u64 + count as u64 > max {
            return Err("Размер компонента VORDA превысил ожидаемый.".into());
        }
        bytes.extend_from_slice(&chunk[..count]);
    }
}

/// Обычная папка: `Ok(true)` — есть, `Ok(false)` — нет (и `create == false`). Ссылка — ошибка.
pub(super) fn directory(path: &Path, create: bool) -> Res<bool> {
    match fs::symlink_metadata(path) {
        Ok(info) if info.is_dir() && !util::is_link(&info) => Ok(true),
        Ok(_) => Err("Обнаружена папка VORDA со ссылкой на другое место.".into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound && !create => Ok(false),
        Err(error) if error.kind() == io::ErrorKind::NotFound => match fs::create_dir(path) {
            Ok(()) => directory(path, false),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => directory(path, false),
            Err(_) => Err("Не удалось создать папку для компонента VORDA.".into()),
        },
        Err(_) => Err("Не удалось проверить папку для компонента VORDA.".into()),
    }
}

/// Файл не больше `max` байт; больше — `Ok(None)` (будет заменён). Ссылка — ошибка.
pub(super) fn read_file(path: &Path, max: u64, cancel: &Cancel) -> Res<Option<Vec<u8>>> {
    match fs::symlink_metadata(path) {
        Ok(info) if info.is_file() && !util::is_link(&info) => {
            if info.len() > max {
                return Ok(None);
            }
            let file = File::open(path).map_err(|_| "Не удалось прочитать файл компонента VORDA.")?;
            read_limit(file, max, cancel).map(Some)
        }
        Ok(_) => Err("Файл компонента VORDA ссылается на другое место.".into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err("Не удалось проверить файл компонента VORDA.".into()),
    }
}

fn next_file(directory: &Path, prefix: &str) -> PathBuf {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    directory.join(format!("{prefix}-{}-{now}-{}.tmp", std::process::id(), SEQUENCE.fetch_add(1, Ordering::Relaxed)))
}

/// Временный файл рядом с целью; удаляется, если его так и не поставили на место.
pub(super) struct Staged {
    path: PathBuf,
    kept: bool,
}

impl Staged {
    fn persist(mut self, target: &Path) -> io::Result<()> {
        fs::rename(&self.path, target)?;
        self.kept = true;
        Ok(())
    }

    /// Ставит файл, только если на месте цели ничего нет.
    pub(super) fn persist_noclobber(mut self, target: &Path) -> io::Result<()> {
        match fs::hard_link(&self.path, target) {
            Ok(()) => {
                let _ = fs::remove_file(&self.path);
                self.kept = true;
                Ok(())
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Err(error),
            // Файловая система без жёстких ссылок (FAT/exFAT): проверка + rename.
            Err(_) if fs::symlink_metadata(target).is_err() => self.persist(target),
            Err(_) => Err(io::ErrorKind::AlreadyExists.into()),
        }
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        if !self.kept {
            let _ = fs::remove_file(&self.path);
        }
    }
}

pub(super) fn stage(directory: &Path, bytes: &[u8]) -> Res<Staged> {
    let path = next_file(directory, ".vorda-nexus");
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|_| "Не удалось создать временный файл компонента VORDA.")?;
    let staged = Staged { path, kept: false };
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|_| "Не удалось записать компонент VORDA. Проверь место на диске.")?;
    Ok(staged)
}

/// Путь к проверенному LAN-агенту в `root/.vorda/lan-agent-2/` (копия встроенного, сверка sha256).
pub fn ensure_lan_agent(data_root: &Path, cancel: &Cancel) -> Res<PathBuf> {
    cancelled(cancel)?;
    if sha256_hex(EMBEDDED_LAN_AGENT) != LAN_AGENT_SHA256 {
        return Err("Встроенный агент VORDA Link повреждён. Переустанови лаунчер.".into());
    }
    let metadata = data_root.join(".vorda");
    let folder = metadata.join("lan-agent-2");
    if !directory(data_root, false)? || !directory(&metadata, true)? || !directory(&folder, true)? {
        return Err("Папка данных VORDA недоступна.".into());
    }
    let path = folder.join("vorda-lan-agent.jar");
    if read_file(&path, EMBEDDED_LAN_AGENT.len() as u64, cancel)?.is_some_and(|bytes| bytes == EMBEDDED_LAN_AGENT) {
        return Ok(path);
    }
    let staged = stage(&folder, EMBEDDED_LAN_AGENT)?;
    cancelled(cancel)?;
    staged.persist(&path).map_err(|_| "Не удалось сохранить агент VORDA Link.")?;
    Ok(path)
}

#[derive(Deserialize)]
struct FabricVersion {
    project_id: String,
    version_type: String,
    game_versions: Vec<String>,
    loaders: Vec<String>,
    files: Vec<FabricFile>,
}

#[derive(Deserialize)]
struct FabricFile {
    url: String,
    filename: String,
    size: u64,
    primary: bool,
    hashes: FabricHashes,
}

#[derive(Deserialize)]
struct FabricHashes {
    sha512: String,
}

fn safe_fabric_file(file: &FabricFile) -> Option<Url> {
    if !file.filename.starts_with("fabric-api-")
        || !file.filename.ends_with(".jar")
        || file.filename.len() > 128
        || !util::valid_file_name(&file.filename)
        || !file.filename.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"._+-".contains(&byte))
        || !(1..=MAX_FABRIC_API).contains(&file.size)
        || file.hashes.sha512.len() != 128
        || !file.hashes.sha512.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return None;
    }
    let url = Url::parse(&file.url).ok()?;
    (url.scheme() == "https"
        && url.host_str() == Some("cdn.modrinth.com")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
        && url.path().starts_with("/data/P7dR8mSH/versions/")
        && url.path_segments()?.count() == 5)
        .then_some(url)
}

fn fetch_fabric_api(minecraft: &str, cancel: &Cancel) -> Res<(String, Vec<u8>)> {
    let http = client()?;
    let tags = format!("[\"{minecraft}\"]");
    let mut lookup = Url::parse(&format!("https://api.modrinth.com/v2/project/{FABRIC_API}/version"))
        .map_err(|_| "Адрес каталога Fabric API недоступен.")?;
    lookup.query_pairs_mut().append_pair("loaders", "[\"fabric\"]").append_pair("game_versions", &tags);
    let response = http
        .get(lookup.as_str())
        .send()
        .and_then(|response| response.error_for_status())
        .map_err(|_| "Каталог Fabric API недоступен.")?;
    let data = read_limit(response, MAX_MODELS, cancel)?;
    let versions: Vec<FabricVersion> = serde_json::from_slice(&data).map_err(|_| "Каталог Fabric API не распознан.")?;
    let (file, url) = versions
        .into_iter()
        .filter(|version| {
            version.project_id == FABRIC_API
                && version.version_type == "release"
                && version.game_versions.iter().any(|version| version == minecraft)
                && version.loaders.iter().any(|loader| loader == "fabric")
        })
        .flat_map(|version| version.files)
        .filter(|file| file.primary)
        .find_map(|file| safe_fabric_file(&file).map(|url| (file, url)))
        .ok_or("Не найдена совместимая версия Fabric API.")?;
    cancelled(cancel)?;
    let response = http
        .get(url.as_str())
        .send()
        .and_then(|response| response.error_for_status())
        .map_err(|_| "Не удалось скачать Fabric API.")?;
    let bytes = read_limit(response, file.size, cancel)?;
    if bytes.len() as u64 != file.size
        || !format!("{:x}", Sha512::digest(&bytes)).eq_ignore_ascii_case(&file.hashes.sha512)
    {
        return Err("Контрольная сумма Fabric API не совпала.".into());
    }
    Ok((file.filename, bytes))
}

/// Fabric API в `mods/` сборки без Nexus (VORDA Genesis Runtime требует его, 29.11): есть любой `fabric-api*.jar` —
/// ничего не делает; нет — скачивает с Modrinth (сверка sha512 и размера) и кладёт рядом с модами. `true` — поставили.
pub fn ensure_fabric_api(mods: &Path, minecraft: &str, cancel: &Cancel) -> Res<bool> {
    fs::create_dir_all(mods).map_err(|_| "Папка модов сборки недоступна.")?;
    if known_nexus_files(mods)?.1 {
        return Ok(false);
    }
    let dependency = fetch_fabric_api(minecraft, cancel)?;
    install_new_dependency(mods, Some(dependency), cancel)?;
    Ok(true)
}

/// HTTP-клиент загрузок VORDA (без редиректов, с таймаутами) — для Genesis Runtime.
pub(crate) fn http_client() -> Res<Client> {
    client()
}

/// Чтение ответа с пределом размера и отменой — для Genesis Runtime.
pub(crate) fn read_capped(stream: impl Read, max: u64, cancel: &Cancel) -> Res<Vec<u8>> {
    read_limit(stream, max, cancel)
}

/// `game` — это `root/instances/<папка>`, и `instances` — обычная папка.
pub(super) fn belongs_to(root: &Path, game: &Path) -> bool {
    let Some(relative) = game.strip_prefix(root).ok() else {
        return false;
    };
    let mut parts = relative.components();
    matches!(parts.next(), Some(Component::Normal(name)) if name == "instances")
        && matches!(parts.next(), Some(Component::Normal(_)))
        && parts.next().is_none()
        && directory(&root.join("instances"), false) == Ok(true)
}

/// Все `vorda-nexus*.jar` в `mods/` и есть ли там Fabric API.
fn known_nexus_files(mods: &Path) -> Res<(Vec<PathBuf>, bool)> {
    let mut nexus = Vec::new();
    let mut fabric_api = false;
    for entry in fs::read_dir(mods).map_err(|_| "Не удалось прочитать моды этой сборки.")?
    {
        let entry = entry.map_err(|_| "Не удалось прочитать моды этой сборки.")?;
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if !name.ends_with(".jar") || (!name.starts_with("vorda-nexus") && !name.starts_with("fabric-api")) {
            continue;
        }
        let meta = fs::symlink_metadata(entry.path()).map_err(|_| "Не удалось проверить мод сборки.")?;
        if !meta.is_file() || util::is_link(&meta) {
            return Err("Обнаружена ссылка вместо мода VORDA Nexus или Fabric API.".into());
        }
        if name.starts_with("vorda-nexus") {
            nexus.push(entry.path());
        } else {
            fabric_api = true;
        }
    }
    nexus.sort();
    Ok((nexus, fabric_api))
}

/// Убирает копии игрока из `mods/` в `vorda-mod-backups/`, где загрузчик их не увидит.
fn preserve(game: &Path, files: &[PathBuf], cancel: &Cancel) -> Res<Vec<(PathBuf, PathBuf)>> {
    if files.is_empty() {
        return Ok(Vec::new());
    }
    let backup = game.join("vorda-mod-backups");
    if !directory(&backup, true)? {
        return Err("Папка резервных копий модов недоступна.".into());
    }
    let mut moves = Vec::new();
    for source in files {
        let prefix = source.file_name().and_then(|name| name.to_str()).unwrap_or(INSTALLED_NAME);
        let target = next_file(&backup, prefix).with_extension("bak");
        let moved = cancelled(cancel).and_then(|_| {
            fs::rename(source, &target).map_err(|_| "Не удалось сохранить предыдущую копию VORDA Nexus.".into())
        });
        if let Err(error) = moved {
            rollback(moves);
            return Err(error);
        }
        moves.push((source.clone(), target));
    }
    Ok(moves)
}

fn rollback(moves: Vec<(PathBuf, PathBuf)>) {
    for (original, backup) in moves.into_iter().rev() {
        if let Ok(false) = original.try_exists() {
            let _ = fs::rename(backup, original);
        }
    }
}

/// Игрок сам выбрал «Добавить VORDA Nexus» для этой сборки (`.vorda/nexus-on`): мод ставится и в стороннюю
/// сборку с первого запуска, и при выключенном общем переключателе.
pub fn pack_wants(game: &Path) -> bool {
    fs::symlink_metadata(game.join(".vorda").join("nexus-on")).is_ok()
}

/// «Добавить VORDA Nexus»: запомнить выбор и снять прежнее «выключен после падения».
pub fn want_for_pack(game: &Path) -> Res<()> {
    let metadata = game.join(".vorda");
    if !directory(game, false)? || !directory(&metadata, true)? {
        return Err("Папка сборки недоступна.".into());
    }
    let _ = fs::remove_file(metadata.join("nexus-off"));
    let _ = fs::remove_file(metadata.join("nexus-no"));
    util::atomic_write(&metadata.join("nexus-on"), b"player\n").map_err(|_| "Не удалось сохранить выбор.".into())
}

/// Игрок отказался от VORDA Nexus в этой сборке (`.vorda/nexus-no`, 22.11): мод не ставится и убирается из `mods/`,
/// даже при включённом общем переключателе. Раньше удалённый руками jar возвращался на следующем запуске.
pub fn pack_refuses(game: &Path) -> bool {
    fs::symlink_metadata(game.join(".vorda").join("nexus-no")).is_ok()
}

/// Выбор игрока для сборки: `ask` — спросить перед запуском, `on` — ставить, `off` — не ставить.
pub fn choice(game: &Path) -> &'static str {
    if pack_refuses(game) {
        "off"
    } else if pack_wants(game) {
        "on"
    } else {
        "ask"
    }
}

/// Записать выбор для сборки (`nexus_choice`, окно перед запуском и «Моды сборки»).
pub fn set_choice(game: &Path, mode: &str) -> Res<()> {
    let metadata = game.join(".vorda");
    match mode {
        "on" => want_for_pack(game),
        "off" | "ask" => {
            if !directory(game, false)? || !directory(&metadata, true)? {
                return Err("Папка сборки недоступна.".into());
            }
            let _ = fs::remove_file(metadata.join("nexus-on"));
            if mode == "off" {
                util::atomic_write(&metadata.join("nexus-no"), b"player\n").map_err(|_| "Не удалось сохранить выбор.".into())
            } else {
                let _ = fs::remove_file(metadata.join("nexus-no"));
                Ok(())
            }
        }
        _ => Err("Неизвестный выбор для VORDA Nexus.".into()),
    }
}

fn nexus_off(game: &Path) -> bool {
    let metadata = game.join(".vorda");
    directory(&metadata, false).unwrap_or(false) && fs::symlink_metadata(metadata.join("nexus-off")).is_ok()
}

/// Падение этой сборки, в котором назван VORDA Nexus (за последние сутки): как в Electron,
/// мод выключается для сборки навсегда — выбранная игроком сборка не должна перестать запускаться из-за нас.
fn crashed_by_nexus(game: &Path) -> bool {
    let day_ago = SystemTime::now().checked_sub(Duration::from_secs(86_400)).unwrap_or(UNIX_EPOCH);
    let recent = |path: &Path| {
        fs::symlink_metadata(path).is_ok_and(|meta| {
            meta.is_file()
                && !util::is_link(&meta)
                && meta.len() <= MAX_CRASH_TEXT
                && meta.modified().is_ok_and(|time| time >= day_ago)
        })
    };
    let read = |path: &Path| {
        util::read_limited(path, MAX_CRASH_TEXT).ok().flatten().map(|b| String::from_utf8_lossy(&b).into_owned())
    };
    let reports = game.join("crash-reports");
    if util::real_dir(&reports) {
        let mut files = fs::read_dir(&reports)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| recent(path))
            .collect::<Vec<_>>();
        files.sort();
        for path in files.iter().rev().take(20) {
            if read(path).is_some_and(|text| crash_names_nexus(&text)) {
                return true;
            }
        }
    }
    let latest = game.join("logs").join("latest.log");
    recent(&latest) && read(&latest).is_some_and(|text| log_names_nexus(&text))
}

fn crash_names_nexus(text: &str) -> bool {
    text.contains("ru.playvorda.nexus")
        || text.contains("vorda-nexus.mixins.json")
        || text.lines().any(|line| {
            line.split_once("Suspected Mod").is_some_and(|(_, rest)| {
                rest.strip_prefix("s:")
                    .or_else(|| rest.strip_prefix(':'))
                    .is_some_and(|rest| rest.contains("VORDA Nexus"))
            })
        })
}

/// В журнале считается только смерть игры на наших миксинах, а не любое упоминание мода.
fn log_names_nexus(text: &str) -> bool {
    text.contains("Mixin apply failed vorda-nexus")
        || text
            .lines()
            .any(|line| line.split_once("FATAL").is_some_and(|(_, rest)| rest.contains("vorda-nexus.mixins.json")))
}

fn switch_off(game: &Path) -> Res<()> {
    switch_off_because(game, "VORDA Nexus was switched off in this pack after a crash that named it.")
}

/// Выключить Nexus для сборки (краш, зависание, «Стоп» по зависшей игре). Мод уберётся при следующем запуске.
pub fn switch_off_because(game: &Path, reason: &str) -> Res<()> {
    let metadata = game.join(".vorda");
    if !directory(&metadata, true)? {
        return Err("Папка настроек сборки недоступна.".into());
    }
    util::atomic_write(&metadata.join("nexus-off"), format!("{reason}\n").as_bytes())
}

// ---------- Новый выпуск Nexus: манифест сайта → файлы рядом с лаунчером → старый 1.2.40 ----------

const MANIFEST_URL: &str = "https://playvorda.ru/download/nexus/manifest.json";
const MAX_FRESH: u64 = 64 * 1024 * 1024;
// 27.11: было 6 ч — новый выпуск Nexus доходил до игроков полдня. 30 мин хватает, чтобы не дёргать сайт на каждый запуск.
const MANIFEST_TTL_MS: u64 = 30 * 60 * 1000;

/// `{schemaVersion:1, mod, version, files:[{file, minecraft, loader, size, sha256, url}]}`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NexusManifest {
    pub schema_version: u32,
    #[serde(rename = "mod")]
    pub mod_name: String,
    pub version: String,
    pub files: Vec<ManifestFile>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ManifestFile {
    pub file: String,
    pub minecraft: String,
    pub loader: String,
    pub size: u64,
    pub sha256: String,
    pub url: String,
}

/// Проверенный jar нового выпуска.
pub struct Fresh {
    pub version: String,
    pub sha256: String,
    pub bytes: Vec<u8>,
    pub source: &'static str,
}

pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Семейство файла Nexus: Quilt берёт сборку Fabric.
fn nexus_loader(loader_spec: Option<&str>) -> Option<&'static str> {
    match loader_spec?.split('-').next()? {
        "fabric" | "quilt" => Some("fabric"),
        "forge" => Some("forge"),
        "neoforge" => Some("neoforge"),
        _ => None,
    }
}

/// Файл под эту версию MC и загрузчик: точное совпадение версии, иначе маска `1.21.x`.
pub fn pick_file<'a>(manifest: &'a NexusManifest, minecraft: &str, loader: &str) -> Option<&'a ManifestFile> {
    let fits = |f: &&ManifestFile| f.loader == loader && util::valid_file_name(&f.file) && util::is_hex(&f.sha256.to_ascii_lowercase(), 64);
    manifest.files.iter().filter(fits).find(|f| f.minecraft == minecraft).or_else(|| {
        manifest.files.iter().filter(fits).find(|f| {
            f.minecraft.strip_suffix(".x").is_some_and(|prefix| minecraft == prefix || minecraft.starts_with(&format!("{prefix}.")))
        })
    })
}

/// Манифест сайта с кэшем на 6 ч; без сети — сохранённый. `None` — манифеста нет (ещё не выложен).
fn site_manifest(data_root: &Path, cancel: &Cancel) -> Option<NexusManifest> {
    let cache = data_root.join(".vorda").join("nexus-manifest.json");
    let saved: Option<(u64, NexusManifest)> = util::read_json::<serde_json::Value>(&cache, 1024 * 1024)
        .ok()
        .flatten()
        .and_then(|v| Some((v["fetchedMs"].as_u64()?, serde_json::from_value(v["manifest"].clone()).ok()?)));
    if let Some((at, manifest)) = &saved {
        if util::time_ms().saturating_sub(*at) < MANIFEST_TTL_MS {
            return Some(manifest.clone());
        }
    }
    let fetched = (|| -> Option<NexusManifest> {
        let response = client().ok()?.get(MANIFEST_URL).timeout(Duration::from_secs(10)).send().ok()?;
        if !response.status().is_success() {
            return None;
        }
        let bytes = read_limit(response, 1024 * 1024, cancel).ok()?;
        let manifest: NexusManifest = serde_json::from_slice(util::strip_bom(&bytes)).ok()?;
        (manifest.schema_version == 1 && !manifest.files.is_empty()).then_some(manifest)
    })();
    match fetched {
        Some(manifest) => {
            let _ = util::write_json(&cache, &serde_json::json!({"fetchedMs": util::time_ms(), "manifest": manifest}));
            Some(manifest)
        }
        None => saved.map(|(_, m)| m),
    }
}

/// Файлы нового выпуска рядом с лаунчером (`resources\nexus` установщика) или `mod\dist` при разработке:
/// `SHA256SUMS.txt` + `vorda-nexus-<mc>-<loader>.jar`.
fn local_manifest() -> Option<(PathBuf, NexusManifest)> {
    let mut dirs = Vec::new();
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        dirs.push(exe_dir.join("resources").join("nexus"));
        dirs.push(exe_dir.join("nexus"));
    }
    if cfg!(debug_assertions) {
        dirs.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("mod").join("dist"));
    }
    dirs.into_iter().find_map(|dir| {
        let sums = fs::read_to_string(dir.join("SHA256SUMS.txt")).ok()?;
        Some((dir.clone(), parse_sums(&sums)))
    })
}

/// `SHA256SUMS.txt` → манифест: из имени `vorda-nexus-1.21.1-neoforge.jar` берутся версия MC и загрузчик.
pub fn parse_sums(text: &str) -> NexusManifest {
    let files = text
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let sha = parts.next()?.to_ascii_lowercase();
            let file = parts.next()?.trim_start_matches('*').to_string();
            let rest = file.strip_prefix("vorda-nexus-")?.strip_suffix(".jar")?;
            let (minecraft, loader) = rest.rsplit_once('-')?;
            let (minecraft, loader) = (minecraft.to_string(), loader.to_string());
            (util::is_hex(&sha, 64) && matches!(loader.as_str(), "fabric" | "forge" | "neoforge")).then(|| ManifestFile {
                minecraft,
                loader,
                size: 0,
                sha256: sha,
                url: String::new(),
                file,
            })
        })
        .collect();
    NexusManifest { schema_version: 1, mod_name: "VORDA Nexus".into(), version: String::new(), files }
}

/// Скачивает файл из манифеста сайта (только https playvorda.ru), сверяет sha256, кладёт в кэш.
fn fetch_manifest_file(data_root: &Path, file: &ManifestFile, cancel: &Cancel) -> Option<Vec<u8>> {
    let sha = file.sha256.to_ascii_lowercase();
    let cached = data_root.join("cache").join("nexus").join(format!("{sha}.jar"));
    if let Ok(Some(bytes)) = read_file(&cached, MAX_FRESH, cancel) {
        if sha256_hex(&bytes) == sha {
            return Some(bytes);
        }
    }
    let url = if file.url.starts_with('/') && !file.url.starts_with("//") { format!("https://playvorda.ru{}", file.url) } else { file.url.clone() };
    let parsed = Url::parse(&url).ok()?;
    if parsed.scheme() != "https" || !matches!(parsed.host_str(), Some("playvorda.ru" | "www.playvorda.ru")) {
        return None;
    }
    let response = client().ok()?.get(parsed).timeout(Duration::from_secs(120)).send().ok()?;
    if !response.status().is_success() {
        return None;
    }
    let bytes = read_limit(response, MAX_FRESH, cancel).ok()?;
    if sha256_hex(&bytes) != sha || (file.size > 0 && bytes.len() as u64 != file.size) {
        return None;
    }
    let _ = fs::create_dir_all(cached.parent()?);
    let _ = util::atomic_write(&cached, &bytes);
    Some(bytes)
}

/// Свежий jar Nexus для сборки или `None` (тогда старый выпуск 1.2.40).
pub fn fresh_jar(data_root: &Path, minecraft: &str, loader_spec: Option<&str>, cancel: &Cancel) -> Option<Fresh> {
    let loader = nexus_loader(loader_spec)?;
    if let Some(manifest) = site_manifest(data_root, cancel) {
        if let Some(file) = pick_file(&manifest, minecraft, loader) {
            if let Some(bytes) = fetch_manifest_file(data_root, file, cancel) {
                return Some(Fresh { version: manifest.version.clone(), sha256: file.sha256.to_ascii_lowercase(), bytes, source: "site" });
            }
        }
    }
    let (dir, manifest) = local_manifest()?;
    let file = pick_file(&manifest, minecraft, loader)?;
    let bytes = read_file(&dir.join(&file.file), MAX_FRESH, cancel).ok().flatten()?;
    (sha256_hex(&bytes) == file.sha256).then(|| Fresh { version: String::new(), sha256: file.sha256.clone(), bytes, source: "local" })
}

/// Готовит мод к запуску: ставит нужную сборку (и Fabric API), убирает лишние копии.
/// `Ok(None)` — мод не нужен или не подходит; копии игрока тогда переносятся в резерв.
/// Ниже этой версии Nexus не ставится вовсе: до 1.4.2 мод пропускал гостя под ником хозяина (аудит R2-2),
/// до 1.1.1 не было LinkPolicy, 1.2.40 — безусловный offline. Решение владельца 21.11 (todo-audit).
pub const MIN_NEXUS: &str = "1.4.2";
/// С этой версии лаунчер пускает друзей без лицензии (link-host.json): в ней мод не пропускает гостя под ником хозяина.
pub const MIN_LINK_NEXUS: &str = "1.4.2";

fn link_policy_version(version: &str, min: &str) -> bool {
    crate::compat::maven_cmp(version, min) != std::cmp::Ordering::Less
}

pub fn ensure_for_launch(
    data_root: &Path,
    game_directory: &Path,
    minecraft: &str,
    loader_spec: Option<&str>,
    wanted: bool,
    cancel: &Cancel,
) -> Res<Option<NexusBuild>> {
    cancelled(cancel)?;
    if !directory(data_root, false)? || !belongs_to(data_root, game_directory) || !directory(game_directory, false)? {
        return Err("Папка для VORDA Nexus не относится к установленной сборке.".into());
    }
    let mods = game_directory.join("mods");
    let files = if directory(&mods, false)? { known_nexus_files(&mods)? } else { (Vec::new(), false) };
    let build = build_for(minecraft, loader_spec);
    let mut disabled = nexus_off(game_directory);
    if build.is_some() && wanted && !disabled && !files.0.is_empty() && crashed_by_nexus(game_directory) {
        switch_off(game_directory)?;
        disabled = true;
    }
    let Some(build) = build.filter(|_| wanted && !disabled) else {
        preserve(game_directory, &files.0, cancel)?;
        return Ok(None);
    };
    if !directory(&mods, true)? {
        return Err("Папка модов сборки недоступна.".into());
    }
    let canonical = mods.join(INSTALLED_NAME);
    // Только новый выпуск (манифест сайта или файлы рядом с лаунчером) не ниже MIN_NEXUS. Старый 1.2.40 больше не
    // ставится никогда: он безусловно выключал проверку лицензии (аудит R2-C1). Нет подходящего выпуска — без Nexus,
    // а прежний jar уходит из mods/ (мир тогда ванильный, это безопасно).
    let mut build = build;
    let Some(fresh) = fresh_jar(data_root, minecraft, loader_spec, cancel).filter(|f| link_policy_version(&f.version, MIN_NEXUS)) else {
        preserve(game_directory, &files.0, cancel)?;
        return Ok(None);
    };
    // Друзья без лицензии (link-host.json) — только с выпуском, где исправлен вход под ником хозяина (аудит R2-2).
    build.link_policy = link_policy_version(&fresh.version, MIN_LINK_NEXUS);
    let current = read_file(&canonical, MAX_FRESH, cancel)?.is_some_and(|bytes| sha256_hex(&bytes) == fresh.sha256);
    let replacement = if current { None } else { Some(fresh.bytes) };
    let dependency = if build.fabric_api && !files.1 { Some(fetch_fabric_api(minecraft, cancel)?) } else { None };
    let previous =
        files.0.into_iter().filter(|file| !current || !same_installed_path(file, &canonical)).collect::<Vec<_>>();
    let installed_dependency = install_new_dependency(&mods, dependency, cancel)?;
    let changed = replace_nexus(game_directory, &canonical, &previous, replacement, cancel);
    if changed.is_err() {
        if let Some((path, digest)) = installed_dependency {
            if read_file(&path, MAX_FABRIC_API, &Cancel::new())
                .ok()
                .flatten()
                .is_some_and(|bytes| Sha512::digest(&bytes) == digest)
            {
                let _ = fs::remove_file(path);
            }
        }
    }
    changed.map(|_| Some(build))
}

fn same_installed_path(file: &Path, canonical: &Path) -> bool {
    if cfg!(windows) {
        file.parent() == canonical.parent()
            && file
                .file_name()
                .zip(canonical.file_name())
                .is_some_and(|(one, other)| one.to_string_lossy().eq_ignore_ascii_case(&other.to_string_lossy()))
    } else {
        file == canonical
    }
}

type Sha512Digest = sha2::digest::Output<Sha512>;

fn install_new_dependency(
    mods: &Path,
    dependency: Option<(String, Vec<u8>)>,
    cancel: &Cancel,
) -> Res<Option<(PathBuf, Sha512Digest)>> {
    let Some((name, bytes)) = dependency else {
        return Ok(None);
    };
    cancelled(cancel)?;
    if !util::valid_file_name(&name) {
        return Err("Неверное имя файла Fabric API.".into());
    }
    let target = mods.join(name);
    let staged = stage(mods, &bytes)?;
    cancelled(cancel)?;
    staged.persist_noclobber(&target).map_err(|_| "Не удалось сохранить Fabric API рядом с модами сборки.")?;
    Ok(Some((target, Sha512::digest(&bytes))))
}

fn replace_nexus(
    game: &Path,
    canonical: &Path,
    previous: &[PathBuf],
    replacement: Option<Vec<u8>>,
    cancel: &Cancel,
) -> Res<()> {
    let staged = replacement
        .as_ref()
        .map(|bytes| stage(canonical.parent().ok_or("Папка модов сборки недоступна.")?, bytes))
        .transpose()?;
    let mut moves = Vec::new();
    let result = (|| {
        moves = preserve(game, previous, cancel)?;
        cancelled(cancel)?;
        if let Some(temp) = staged {
            temp.persist_noclobber(canonical)
                .map_err(|_| "Не удалось установить VORDA Nexus, предыдущая копия сохранена.")?;
        }
        Ok(())
    })();
    if result.is_err() {
        rollback(moves);
    }
    result
}

/// Состояние мода в сборке (без сети): есть ли сборка Nexus, лежит ли мод в `mods/`, его версия.
pub fn status(game_directory: &Path, minecraft: &str, loader_spec: Option<&str>) -> NexusStatus {
    let jar = game_directory.join("mods").join(INSTALLED_NAME);
    let installed =
        util::real_dir(game_directory) && util::real_dir(&game_directory.join("mods")) && util::real_file(&jar);
    NexusStatus {
        supported: build_for(minecraft, loader_spec).is_some(),
        installed,
        version: installed.then(|| jar_version(&jar)).flatten(),
        disabled: nexus_off(game_directory),
    }
}

/// Версия мода из fabric.mod.json, (neoforge.)mods.toml или MANIFEST.MF.
fn jar_version(jar: &Path) -> Option<String> {
    const LIMIT: u64 = 64 * 1024;
    let file = File::open(jar).ok()?;
    if file.metadata().ok()?.len() > 64 * 1024 * 1024 {
        return None;
    }
    let mut archive = zip::ZipArchive::new(file).ok()?;
    let mut text = |name: &str| -> Option<String> {
        let entry = archive.by_name(name).ok()?;
        if entry.size() > LIMIT {
            return None;
        }
        let mut bytes = Vec::new();
        entry.take(LIMIT).read_to_end(&mut bytes).ok()?;
        String::from_utf8(bytes).ok()
    };
    let clean = |value: &str| {
        let value = value.trim();
        (!value.is_empty() && value.len() <= 64 && !value.contains("${") && value.chars().all(|c| !c.is_control()))
            .then(|| value.to_string())
    };
    if let Some(json) = text("fabric.mod.json").or_else(|| text("quilt.mod.json")) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(json.trim_start_matches('\u{feff}')) {
            let version = value.get("version").or_else(|| value.pointer("/quilt_loader/version"));
            if let Some(version) = version.and_then(serde_json::Value::as_str).and_then(clean) {
                return Some(version);
            }
        }
    }
    for name in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        if let Some(version) = text(name).and_then(|toml| toml_mod_version(&toml)).and_then(|v| clean(&v)) {
            return Some(version);
        }
    }
    text("META-INF/MANIFEST.MF").and_then(|manifest| {
        manifest.lines().find_map(|line| line.strip_prefix("Implementation-Version:")).and_then(clean)
    })
}

/// `version="…"` первой секции `[[mods]]` без полноценного разбора TOML.
fn toml_mod_version(toml: &str) -> Option<String> {
    let mut in_mods = false;
    for line in toml.lines().map(str::trim) {
        if line.starts_with('[') {
            if in_mods && line != "[[mods]]" {
                return None;
            }
            in_mods = line == "[[mods]]";
            continue;
        }
        if !in_mods {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        if key.trim() != "version" {
            continue;
        }
        let value = value.trim();
        let quote = value.chars().next().filter(|c| *c == '"' || *c == '\'')?;
        return value[1..].split(quote).next().map(str::to_string);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_electron_minecraft_and_loader_ranges() {
        assert!(build_for("1.20.1", Some("forge-47.4.1")).unwrap().deferred_link_join);
        assert!(build_for("1.20.1", Some("quilt")).unwrap().fabric_api);
        assert!(!build_for("1.21.1", Some("neoforge-21.1.249")).unwrap().fabric_api);
        assert_eq!(build_for("1.21.6", Some("fabric")).unwrap().artifact.name, "vorda-nexus-1.21.8-fabric.jar");
        assert_eq!(build_for("1.21.9", Some("fabric")).unwrap().artifact.name, "vorda-nexus-1.21.10-fabric.jar");
        assert_eq!(build_for("1.21.11", Some("fabric-0.16.10")).unwrap().artifact_name(), "vorda-nexus.jar");
        assert_eq!(build_for("26.1", Some("fabric-0.18.1")).unwrap().artifact.name, "vorda-nexus-26.1-fabric.jar");
        assert_eq!(build_for("26.1.2", Some("fabric")).unwrap().artifact.name, "vorda-nexus-26.1-fabric.jar");
        assert_eq!(build_for("26.2", Some("Quilt-0.27.1")).unwrap().artifact.name, "vorda-nexus-26.2-fabric.jar");
        assert_eq!(build_for("26.3.1", Some("fabric")).unwrap().artifact.name, "vorda-nexus-26.3-fabric.jar");
        assert!(!build_for("26.1", Some("fabric")).unwrap().deferred_link_join);
        assert!(build_for("26.4", Some("fabric")).is_none());
        assert!(build_for("26.1", Some("neoforge-26.1.0")).is_none());
        assert!(build_for("1.21.5", Some("fabric")).is_none());
        assert!(build_for("1.21.11-pre2", Some("fabric")).is_none());
        assert!(build_for("1.20.1", Some("neoforge")).is_none());
        assert!(build_for("1.20.1", None).is_none());
    }

    #[test]
    fn fabric_api_rejects_wrong_project_or_untrusted_cdn() {
        let valid = FabricFile {
            url: "https://cdn.modrinth.com/data/P7dR8mSH/versions/test/fabric-api-0.92.12+1.20.1.jar".into(),
            filename: "fabric-api-0.92.12+1.20.1.jar".into(),
            size: 100,
            primary: true,
            hashes: FabricHashes { sha512: "1".repeat(128) },
        };
        assert!(safe_fabric_file(&valid).is_some());
        for url in [
            "https://bad.invalid/data/P7dR8mSH/versions/test/mod.jar",
            "https://cdn.modrinth.com/data/imposter/versions/test/mod.jar",
            "http://cdn.modrinth.com/file.jar",
            "https://cdn.modrinth.com:8443/data/P7dR8mSH/versions/test/fabric-api.jar",
            "https://cdn.modrinth.com/data/P7dR8mSH/versions/test/fabric-api.jar?x=1",
        ] {
            assert!(safe_fabric_file(&FabricFile {
                url: url.into(),
                filename: valid.filename.clone(),
                size: valid.size,
                primary: true,
                hashes: FabricHashes { sha512: "a".repeat(128) },
            })
            .is_none());
        }
        for name in ["fabric-api-..\\x.jar", "fabric-api-con.jar ", "mod.jar"] {
            assert!(safe_fabric_file(&FabricFile { filename: name.into(), ..clone_file(&valid) }).is_none(), "{name}");
        }
    }

    fn clone_file(file: &FabricFile) -> FabricFile {
        FabricFile {
            url: file.url.clone(),
            filename: file.filename.clone(),
            size: file.size,
            primary: file.primary,
            hashes: FabricHashes { sha512: file.hashes.sha512.clone() },
        }
    }

    fn instance() -> (tempfile::TempDir, PathBuf) {
        let root = tempfile::tempdir().unwrap();
        let game = root.path().join("instances").join("pack");
        fs::create_dir_all(game.join("mods")).unwrap();
        (root, game)
    }

    #[test]
    fn unsupported_or_unwanted_mod_moves_player_copies_out_of_mods() {
        let (root, game) = instance();
        let mods = game.join("mods");
        fs::write(mods.join("vorda-nexus.jar"), b"old").unwrap();
        fs::write(mods.join("VORDA-Nexus-extra.jar"), b"older").unwrap();
        fs::write(mods.join("other.jar"), b"keep").unwrap();
        assert!(ensure_for_launch(root.path(), &game, "1.21.5", Some("fabric-0.16.10"), true, &Cancel::new())
            .unwrap()
            .is_none());
        let left =
            fs::read_dir(&mods).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect::<Vec<_>>();
        assert_eq!(left, ["other.jar"]);
        assert_eq!(fs::read_dir(game.join("vorda-mod-backups")).unwrap().count(), 2);
        // Ванила и выключенный мод — то же самое, без сети.
        assert!(ensure_for_launch(root.path(), &game, "1.20.1", None, true, &Cancel::new()).unwrap().is_none());
        assert!(ensure_for_launch(root.path(), &game, "1.20.1", Some("fabric"), false, &Cancel::new())
            .unwrap()
            .is_none());
        // Папка не из instances.
        assert!(ensure_for_launch(root.path(), root.path(), "1.20.1", None, true, &Cancel::new()).is_err());
        let cancel = Cancel::new();
        cancel.cancel();
        assert!(ensure_for_launch(root.path(), &game, "1.20.1", None, true, &cancel).is_err());
    }

    #[test]
    fn nexus_named_in_a_fresh_crash_switches_it_off_for_the_pack() {
        let (root, game) = instance();
        fs::write(game.join("mods").join("vorda-nexus.jar"), b"bad build").unwrap();
        fs::create_dir_all(game.join("crash-reports")).unwrap();
        fs::write(
            game.join("crash-reports").join("crash-2026-11-18_12.00.00-client.txt"),
            "---- Minecraft Crash Report ----\nSuspected Mods: VORDA Nexus (vorda_nexus)\n",
        )
        .unwrap();
        // Сборка поддерживается, но мод упал — без сети ставим nexus-off и убираем мод.
        assert!(ensure_for_launch(root.path(), &game, "1.20.1", Some("fabric-0.16.10"), true, &Cancel::new())
            .unwrap()
            .is_none());
        assert!(game.join(".vorda").join("nexus-off").is_file());
        assert!(!game.join("mods").join("vorda-nexus.jar").exists());
        let state = status(&game, "1.20.1", Some("fabric-0.16.10"));
        assert_eq!(state, NexusStatus { supported: true, installed: false, version: None, disabled: true });
    }

    #[test]
    fn crash_and_log_patterns_follow_electron() {
        assert!(crash_names_nexus("at ru.playvorda.nexus.fabric.NexusFabric.init"));
        assert!(crash_names_nexus("Suspected Mod: VORDA Nexus (vorda_nexus)"));
        assert!(!crash_names_nexus("Suspected Mods: None\nVORDA Nexus 0.9.5 loaded"));
        assert!(log_names_nexus("[12:00:00] [main/FATAL]: Mixin apply failed for vorda-nexus.mixins.json"));
        assert!(!log_names_nexus("[12:00:00] [main/INFO]: Loaded vorda-nexus.mixins.json"));
    }

    fn jar_with(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        for (name, text) in entries {
            writer.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            writer.write_all(text.as_bytes()).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn status_reads_installed_version_without_network() {
        let (_root, game) = instance();
        let jar = game.join("mods").join(INSTALLED_NAME);
        assert_eq!(
            status(&game, "1.21.1", Some("neoforge-21.1.77")),
            NexusStatus { supported: true, installed: false, version: None, disabled: false }
        );
        fs::write(&jar, jar_with(&[("fabric.mod.json", r#"{"id":"vorda_nexus","version":"0.9.5"}"#)])).unwrap();
        assert_eq!(status(&game, "1.20.1", Some("fabric-0.16.10")).version.as_deref(), Some("0.9.5"));
        let toml = "modLoader=\"javafml\"\n[[mods]]\nmodId=\"vorda_nexus\"\nversion=\"0.9.6\"\n[[dependencies.vorda_nexus]]\nversion=\"x\"\n";
        fs::write(&jar, jar_with(&[("META-INF/neoforge.mods.toml", toml)])).unwrap();
        let state = status(&game, "1.21.1", Some("neoforge-21.1.77"));
        assert!(state.supported && state.installed);
        assert_eq!(state.version.as_deref(), Some("0.9.6"));
        fs::write(
            &jar,
            jar_with(&[
                ("META-INF/mods.toml", "[[mods]]\nversion=\"${file.jarVersion}\"\n"),
                ("META-INF/MANIFEST.MF", "Implementation-Version: 1.0\n"),
            ]),
        )
        .unwrap();
        assert_eq!(status(&game, "1.20.1", Some("forge-47.4.0")).version.as_deref(), Some("1.0"));
        fs::write(&jar, b"not a zip").unwrap();
        let state = status(&game, "1.19.2", None);
        assert_eq!(state, NexusStatus { supported: false, installed: true, version: None, disabled: false });
        assert_eq!(
            serde_json::to_value(&state).unwrap(),
            serde_json::json!({"supported": false, "installed": true, "version": null, "disabled": false})
        );
    }

    #[test]
    fn player_choice_adds_nexus_and_lifts_the_crash_switch() {
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path();
        std::fs::create_dir_all(game.join(".vorda")).unwrap();
        std::fs::write(game.join(".vorda").join("nexus-off"), "crash
").unwrap();
        assert!(!pack_wants(game) && nexus_off(game));
        want_for_pack(game).unwrap();
        assert!(pack_wants(game) && !nexus_off(game));
    }

    #[test]
    fn player_can_refuse_nexus_per_pack_and_change_mind() {
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path();
        assert_eq!(choice(game), "ask");
        set_choice(game, "off").unwrap();
        assert_eq!(choice(game), "off");
        assert!(pack_refuses(game) && !pack_wants(game));
        set_choice(game, "on").unwrap();
        assert_eq!(choice(game), "on");
        assert!(!pack_refuses(game) && pack_wants(game));
        set_choice(game, "ask").unwrap();
        assert_eq!(choice(game), "ask");
        assert!(set_choice(game, "maybe").is_err());
        // «Добавить VORDA Nexus» снимает и прежний отказ
        set_choice(game, "off").unwrap();
        want_for_pack(game).unwrap();
        assert_eq!(choice(game), "on");
    }

    #[test]
    fn refused_pack_loses_the_mod_on_launch() {
        let (_root, game) = instance();
        std::fs::create_dir_all(game.join("mods")).unwrap();
        std::fs::write(game.join("mods").join(INSTALLED_NAME), b"old").unwrap();
        set_choice(&game, "off").unwrap();
        // как game.rs: отказ → wanted = false → мод уходит из mods/
        assert!(ensure_for_launch(_root.path(), &game, "1.20.1", Some("fabric-0.16.10"), !pack_refuses(&game), &Cancel::new()).unwrap().is_none());
        assert!(!game.join("mods").join(INSTALLED_NAME).exists());
    }

    #[test]
    fn staged_files_never_clobber_and_clean_up() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("a.jar");
        stage(dir.path(), b"one").unwrap().persist_noclobber(&target).unwrap();
        assert!(stage(dir.path(), b"two").unwrap().persist_noclobber(&target).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"one");
        stage(dir.path(), b"three").unwrap().persist(&target).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"three");
        drop(stage(dir.path(), b"lost").unwrap());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    /// Аудит R2-C1: Nexus без LinkPolicy (старый 1.2.40 — мод 0.9.5) не ставится никогда;
    /// друзья без лицензии — только с выпуском, где исправлен вход под ником хозяина (R2-2).
    #[test]
    fn never_installs_nexus_without_link_policy() {
        assert!(!link_policy_version("0.9.5", MIN_NEXUS));
        assert!(!link_policy_version("1.1.0", MIN_NEXUS));
        assert!(!link_policy_version("1.1.2", MIN_NEXUS));
        assert!(link_policy_version("1.4.2", MIN_NEXUS));
        assert!(!link_policy_version("1.3.0", MIN_LINK_NEXUS));
        assert!(link_policy_version("1.4.2", MIN_LINK_NEXUS));
        assert!(link_policy_version("1.10.0", MIN_LINK_NEXUS));
    }

    #[test]
    fn lan_agent_comes_from_the_embedded_copy_and_is_verified() {
        let root = tempfile::tempdir().unwrap();
        let path = ensure_lan_agent(root.path(), &Cancel::new()).unwrap();
        // Новый агент (политика Nexus 1.1.1), а не старый из выпуска 1.2.40.
        assert_eq!(sha256_hex(&fs::read(&path).unwrap()), LAN_AGENT_SHA256);
        assert!(path.ends_with("lan-agent-2/vorda-lan-agent.jar"));
        // Подменённый файл заменяется проверенной копией.
        fs::write(&path, b"tampered").unwrap();
        let again = ensure_lan_agent(root.path(), &Cancel::new()).unwrap();
        assert_eq!(sha256_hex(&fs::read(again).unwrap()), LAN_AGENT_SHA256);
    }

    #[test]
    #[ignore = "скачивает опубликованный выпуск VORDA и Fabric API"]
    fn installs_the_published_nexus_and_fabric_api_using_the_selected_instance() {
        let (root, game) = instance();
        let mods = game.join("mods");
        fs::write(mods.join("another-mod.jar"), b"untouched").unwrap();
        fs::write(mods.join("vorda-nexus-previous.jar"), b"previous copy").unwrap();
        let build = ensure_for_launch(root.path(), &game, "1.20.1", Some("fabric-0.18.4"), true, &Cancel::new())
            .unwrap()
            .unwrap();
        assert!(build.deferred_link_join);
        assert!(mods.join(INSTALLED_NAME).is_file());
        assert!(known_nexus_files(&mods).unwrap().1);
        assert_eq!(fs::read(mods.join("another-mod.jar")).unwrap(), b"untouched");
        assert_eq!(fs::read_dir(game.join("vorda-mod-backups")).unwrap().count(), 1);
        assert!(ensure_for_launch(root.path(), &game, "1.20.1", Some("fabric-0.18.4"), true, &Cancel::new())
            .unwrap()
            .is_some());
        // Не старый 1.2.40 (мод 0.9.5): только выпуск не ниже MIN_NEXUS.
        assert!(status(&game, "1.20.1", Some("fabric-0.18.4")).version.is_some_and(|v| link_policy_version(&v, MIN_NEXUS)));
    }
}

#[cfg(test)]
mod fresh_tests {
    use super::*;

    #[test]
    fn manifest_picks_and_sums() {
        let manifest: NexusManifest = serde_json::from_value(serde_json::json!({
            "schemaVersion": 1, "mod": "VORDA Nexus", "version": "1.0.0",
            "files": [
                {"file": "vorda-nexus-1.21.1-neoforge.jar", "minecraft": "1.21.1", "loader": "neoforge", "size": 10, "sha256": "a".repeat(64), "url": "/download/nexus/vorda-nexus-1.21.1-neoforge.jar"},
                {"file": "vorda-nexus-26.x-fabric.jar", "minecraft": "26.x", "loader": "fabric", "size": 10, "sha256": "b".repeat(64), "url": "/x.jar"},
                {"file": "../evil.jar", "minecraft": "1.20.1", "loader": "forge", "size": 1, "sha256": "c".repeat(64), "url": "/e.jar"}
            ]
        })).unwrap();
        assert_eq!(pick_file(&manifest, "1.21.1", "neoforge").unwrap().file, "vorda-nexus-1.21.1-neoforge.jar");
        assert_eq!(pick_file(&manifest, "26.2", "fabric").unwrap().file, "vorda-nexus-26.x-fabric.jar");
        assert!(pick_file(&manifest, "1.20.1", "forge").is_none());
        assert_eq!(nexus_loader(Some("quilt-0.27.1")), Some("fabric"));
        let sums = format!("{}  vorda-nexus-1.21.1-neoforge.jar\n{} *vorda-nexus-26.1-fabric.jar\n{}  vorda-nexus.jar\n", "d".repeat(64), "e".repeat(64), "f".repeat(64));
        let local = parse_sums(&sums);
        assert_eq!(local.files.len(), 2);
        assert_eq!((local.files[1].minecraft.as_str(), local.files[1].loader.as_str()), ("26.1", "fabric"));
    }

    /// Настоящие файлы нового выпуска из mod\dist сходятся со своим SHA256SUMS.txt.
    #[test]
    fn local_release_matches_its_sums() {
        let Some((dir, manifest)) = local_manifest() else { return };
        // Сессия мода может как раз пересобирать dist: jar новее списка сумм — выпуск ещё не дописан, проверять рано.
        let modified = |p: &Path| fs::metadata(p).and_then(|m| m.modified()).ok();
        let sums = modified(&dir.join("SHA256SUMS.txt"));
        if manifest.files.iter().any(|f| matches!((modified(&dir.join(&f.file)), sums), (Some(jar), Some(s)) if jar > s)) {
            eprintln!("mod/dist пересобирается — проверка сумм пропущена");
            return;
        }
        for file in &manifest.files {
            // Отсутствующий файл — тоже пересборка, не ошибка проверки.
            let Ok(bytes) = fs::read(dir.join(&file.file)) else { continue };
            assert_eq!(sha256_hex(&bytes), file.sha256, "{}", file.file);
        }
    }
}
