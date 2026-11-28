//! Загрузчики модов с первой установки: Fabric, Quilt (мета-API), Forge и NeoForge (установщик + процессоры).
use super::version::{self, maven_path, VersionJson};
use super::{Layout, LoaderKind, Phase, Reporter};
use crate::net::{self, Expect, Item};
use crate::util::{self, Cancel, Res};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Новейшая стабильная версия загрузчика для этой версии Minecraft (или None, если её нет).
pub async fn latest(kind: LoaderKind, minecraft: &str) -> Res<Option<String>> {
    if !version::valid_version_id(minecraft) {
        return Err("Недопустимая версия Minecraft.".into());
    }
    match kind {
        LoaderKind::Fabric | LoaderKind::Quilt => {
            let url = if kind == LoaderKind::Fabric {
                format!("https://meta.fabricmc.net/v2/versions/loader/{minecraft}")
            } else {
                format!("https://meta.quiltmc.org/v3/versions/loader/{minecraft}")
            };
            let list: Vec<Value> = match net::get_json(&url, 8 * 1024 * 1024, None).await {
                Ok(list) => list,
                Err(e) if e.contains("HTTP 404") || e.contains("HTTP 400") => return Ok(None),
                Err(e) => return Err(e),
            };
            let version_of = |v: &Value| v["loader"]["version"].as_str().map(str::to_owned);
            let stable = list.iter().find(|v| {
                v["loader"]["stable"].as_bool().unwrap_or_else(|| {
                    let text = v["loader"]["version"].as_str().unwrap_or_default().to_ascii_lowercase();
                    !text.contains("beta") && !text.contains("pre") && !text.contains("rc")
                })
            });
            Ok(stable.or(list.first()).and_then(version_of))
        }
        LoaderKind::Forge => {
            let promos: Value =
                net::get_json("https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json", 2 * 1024 * 1024, None).await?;
            let pick = |suffix: &str| promos["promos"][format!("{minecraft}-{suffix}")].as_str().map(str::to_owned);
            Ok(pick("recommended").or_else(|| pick("latest")))
        }
        LoaderKind::NeoForge => {
            if minecraft == "1.20.1" {
                return Ok(Some("47.1.106".into()));
            }
            let list: Value = net::get_json(
                "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge",
                4 * 1024 * 1024,
                None,
            )
            .await?;
            let prefix = neoforge_prefix(minecraft);
            Ok(list["versions"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .rfind(|v| v.starts_with(&prefix) && !v.contains("beta") && !v.contains("alpha"))
                .map(str::to_owned))
        }
    }
}

// ---------- Список версий загрузчика (выбор версии игроком) ----------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderVersion {
    pub id: String,
    pub recommended: bool,
    pub latest: bool,
    pub stable: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionList {
    pub versions: Vec<LoaderVersion>,
    pub source: String,
    pub fetched_at: String,
    #[serde(default)]
    fetched_ms: u64,
}

const LIST_TTL_MS: u64 = 6 * 3600 * 1000;

fn unstable(v: &str) -> bool {
    let v = v.to_ascii_lowercase();
    ["beta", "alpha", "pre", "rc", "snapshot"].iter().any(|w| v.contains(w))
}

/// Пометить «новейшую» (первую) и «рекомендуемую» (заданную или первую стабильную).
fn mark(mut list: Vec<LoaderVersion>, recommended: Option<&str>) -> Vec<LoaderVersion> {
    if let Some(first) = list.first_mut() {
        first.latest = true;
    }
    let rec = recommended.and_then(|r| list.iter().position(|v| v.id == r)).or_else(|| list.iter().position(|v| v.stable));
    if let Some(i) = rec {
        list[i].recommended = true;
    }
    list
}

fn entry(id: &str, stable: bool) -> LoaderVersion {
    LoaderVersion { id: id.to_string(), recommended: false, latest: false, stable }
}

/// Fabric (`meta.fabricmc.net/v2/versions/loader/{mc}`): массив, новые первыми, есть флаг stable.
pub fn parse_fabric(json: &Value) -> Vec<LoaderVersion> {
    let list = json
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let id = v["loader"]["version"].as_str()?;
            let stable = v["loader"]["stable"].as_bool().unwrap_or_else(|| !unstable(id));
            Some(entry(id, stable))
        })
        .collect();
    mark(list, None)
}

/// Quilt (`meta.quiltmc.org/v3/versions/loader/{mc}`): флага stable нет — по виду версии.
pub fn parse_quilt(json: &Value) -> Vec<LoaderVersion> {
    let list = json
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["loader"]["version"].as_str().map(|id| entry(id, !unstable(id))))
        .collect();
    mark(list, None)
}

/// Forge: версии `{mc}-{v}[-ветка]` из maven-metadata.xml и рекомендуемая/новейшая из promotions_slim.json.
pub fn parse_forge(xml: &str, promos: &Value, minecraft: &str) -> Vec<LoaderVersion> {
    let prefix = format!("{minecraft}-");
    let mut ids: Vec<String> = xml
        .split("<version>")
        .skip(1)
        .filter_map(|c| c.split("</version>").next())
        .filter_map(|v| v.strip_prefix(&prefix))
        .map(|rest| rest.split('-').next().unwrap_or(rest).to_string())
        .collect();
    ids.sort_by(|a, b| crate::compat::maven_cmp(b, a));
    ids.dedup();
    let recommended = promos["promos"][format!("{minecraft}-recommended")].as_str();
    let mut list = mark(ids.iter().map(|id| entry(id, true)).collect(), recommended);
    // «latest» у Forge — из promotions, если есть (порядок maven-metadata иногда не совпадает с ним).
    if let Some(latest) = promos["promos"][format!("{minecraft}-latest")].as_str() {
        for v in &mut list {
            v.latest = v.id == latest;
        }
    }
    list
}

/// NeoForge: версии из maven API по префиксу (`1.21.1` → `21.1.`); для 1.20.1 — артефакт `forge` (`1.20.1-47.1.x`).
pub fn parse_neoforge(json: &Value, minecraft: &str) -> Vec<LoaderVersion> {
    let all = json["versions"].as_array().cloned().unwrap_or_default();
    let mut ids: Vec<String> = if minecraft == "1.20.1" {
        all.iter().filter_map(Value::as_str).filter_map(|v| v.strip_prefix("1.20.1-")).map(str::to_owned).collect()
    } else {
        let prefix = neoforge_prefix(minecraft);
        all.iter().filter_map(Value::as_str).filter(|v| v.starts_with(&prefix)).map(str::to_owned).collect()
    };
    ids.sort_by(|a, b| crate::compat::maven_cmp(b, a));
    ids.dedup();
    mark(ids.iter().map(|id| entry(id, !unstable(id))).collect(), None)
}

async fn fetch_list(kind: LoaderKind, minecraft: &str) -> Res<Vec<LoaderVersion>> {
    match kind {
        LoaderKind::Fabric => {
            let json: Value = net::get_json(&format!("https://meta.fabricmc.net/v2/versions/loader/{minecraft}"), 8 * 1024 * 1024, None).await?;
            Ok(parse_fabric(&json))
        }
        LoaderKind::Quilt => {
            let json: Value = net::get_json(&format!("https://meta.quiltmc.org/v3/versions/loader/{minecraft}"), 8 * 1024 * 1024, None).await?;
            Ok(parse_quilt(&json))
        }
        LoaderKind::Forge => {
            let xml = net::get_bytes("https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml", 8 * 1024 * 1024, None).await?;
            let promos: Value = net::get_json("https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json", 2 * 1024 * 1024, None)
                .await
                .unwrap_or_default();
            Ok(parse_forge(&String::from_utf8_lossy(&xml), &promos, minecraft))
        }
        LoaderKind::NeoForge => {
            let artifact = if minecraft == "1.20.1" { "forge" } else { "neoforge" };
            let json: Value = net::get_json(&format!("https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/{artifact}"), 4 * 1024 * 1024, None).await?;
            Ok(parse_neoforge(&json, minecraft))
        }
    }
}

/// Список версий загрузчика с дисковым кэшем (6 ч). Без сети — из кэша любой давности.
pub async fn version_list(cache: &Path, kind: LoaderKind, minecraft: &str) -> Res<VersionList> {
    if !version::valid_version_id(minecraft) {
        return Err("Недопустимая версия Minecraft.".into());
    }
    let file = cache.join("loader-versions").join(format!("{}-{}.json", kind.id(), util::slugify(minecraft)));
    let saved: Option<VersionList> = util::read_json(&file, 4 * 1024 * 1024).ok().flatten();
    if let Some(saved) = &saved {
        if util::time_ms().saturating_sub(saved.fetched_ms) < LIST_TTL_MS {
            return Ok(VersionList { source: "cache".into(), ..saved.clone() });
        }
    }
    match fetch_list(kind, minecraft).await {
        Ok(versions) => {
            let now = util::time_ms();
            let list = VersionList { versions, source: "network".into(), fetched_at: util::iso_from_ms(now), fetched_ms: now };
            let _ = util::write_json(&file, &list);
            Ok(list)
        }
        Err(e) => match saved {
            Some(saved) => Ok(VersionList { source: "cache".into(), ..saved }),
            None => Err(e),
        },
    }
}

/// Существует ли эта версия загрузчика для этой версии Minecraft. `Err` — нет связи (проверить не удалось).
pub async fn exists_in(cache: &Path, kind: LoaderKind, minecraft: &str, loader: &str) -> Res<bool> {
    let short = loader.strip_prefix(&format!("{minecraft}-")).unwrap_or(loader);
    let list = version_list(cache, kind, minecraft).await?;
    Ok(list.versions.iter().any(|v| v.id == short))
}

/// Существует ли эта версия загрузчика для этой версии Minecraft. `Err` — нет связи (проверить не удалось).
pub async fn exists(kind: LoaderKind, minecraft: &str, loader: &str) -> Res<bool> {
    if !version::valid_version_id(minecraft) || !version::valid_version_id(loader) {
        return Ok(false);
    }
    match kind {
        LoaderKind::Fabric | LoaderKind::Quilt => {
            let url = if kind == LoaderKind::Fabric {
                format!("https://meta.fabricmc.net/v2/versions/loader/{minecraft}/{loader}")
            } else {
                format!("https://meta.quiltmc.org/v3/versions/loader/{minecraft}/{loader}")
            };
            match net::get_bytes(&url, 4 * 1024 * 1024, None).await {
                Ok(bytes) => Ok(!bytes.is_empty() && bytes != b"null" && !String::from_utf8_lossy(&bytes).contains("no loader version found")),
                Err(e) if e.contains("HTTP 404") || e.contains("HTTP 400") => Ok(false),
                Err(e) => Err(e),
            }
        }
        LoaderKind::Forge => {
            let xml = net::get_bytes("https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml", 8 * 1024 * 1024, None).await?;
            let short = loader.strip_prefix(&format!("{minecraft}-")).unwrap_or(loader);
            Ok(forge_listed(&String::from_utf8_lossy(&xml), minecraft, short))
        }
        LoaderKind::NeoForge => {
            if minecraft == "1.20.1" {
                let v = loader.strip_prefix("1.20.1-").unwrap_or(loader);
                return Ok(v.starts_with("47."));
            }
            if !loader.starts_with(&neoforge_prefix(minecraft)) {
                return Ok(false);
            }
            let list: Value = net::get_json("https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge", 4 * 1024 * 1024, None).await?;
            Ok(list["versions"].as_array().into_iter().flatten().any(|v| v.as_str() == Some(loader)))
        }
    }
}

/// Есть ли `{mc}-{версия}` (или с хвостом ветки, как у 1.7.10) в maven-metadata.xml Forge.
pub fn forge_listed(xml: &str, minecraft: &str, short: &str) -> bool {
    let wanted = format!("{minecraft}-{short}");
    xml.split("<version>")
        .skip(1)
        .filter_map(|c| c.split("</version>").next())
        .any(|v| v == wanted || v.strip_prefix(&wanted).is_some_and(|rest| rest.starts_with('-')))
}

/// NeoForge нумеруется по Minecraft: 1.21.1 → 21.1.x, 1.21 → 21.0.x, 26.1 → 26.1.x.
pub fn neoforge_prefix(minecraft: &str) -> String {
    let parts: Vec<&str> = minecraft.split('.').collect();
    if parts.first() == Some(&"1") {
        format!("{}.{}.", parts.get(1).unwrap_or(&"0"), parts.get(2).unwrap_or(&"0"))
    } else {
        format!("{minecraft}.")
    }
}

/// Ставит профиль Fabric/Quilt. Возвращает id версии.
pub async fn install_meta(layout: &Layout, kind: LoaderKind, minecraft: &str, loader: &str, cancel: &Cancel) -> Res<String> {
    if !version::valid_version_id(loader) {
        return Err("Недопустимая версия загрузчика.".into());
    }
    let url = match kind {
        LoaderKind::Fabric => format!("https://meta.fabricmc.net/v2/versions/loader/{minecraft}/{loader}/profile/json"),
        LoaderKind::Quilt => format!("https://meta.quiltmc.org/v3/versions/loader/{minecraft}/{loader}/profile/json"),
        _ => return Err("Этот загрузчик ставится установщиком.".into()),
    };
    let bytes = net::get_bytes(&url, 4 * 1024 * 1024, Some(cancel)).await.map_err(|e| {
        format!("{} {loader} для Minecraft {minecraft} не найден. {e}", kind.title())
    })?;
    let profile: VersionJson = serde_json::from_slice(&bytes).map_err(|_| format!("{} прислал неверный профиль.", kind.title()))?;
    if !version::valid_version_id(&profile.id) || profile.inherits_from.as_deref() != Some(minecraft) {
        return Err(format!("{} прислал профиль для другой версии.", kind.title()));
    }
    util::atomic_write(&version::version_path(&layout.minecraft, &profile.id), &bytes)?;
    Ok(profile.id)
}

#[derive(Deserialize)]
struct InstallProfile {
    #[serde(default)]
    json: Option<String>,
    #[serde(default)]
    minecraft: Option<String>,
    #[serde(default)]
    data: BTreeMap<String, SidedValue>,
    #[serde(default)]
    processors: Vec<Processor>,
    #[serde(default)]
    libraries: Vec<version::Library>,
    // Старый формат (Forge ≤ 1.12.2 до сборки 2851).
    #[serde(default)]
    install: Option<LegacyInstall>,
    #[serde(default, rename = "versionInfo")]
    version_info: Option<Value>,
}

#[derive(Deserialize)]
struct SidedValue {
    #[serde(default)]
    client: Option<String>,
}

#[derive(Deserialize)]
struct Processor {
    jar: String,
    #[serde(default)]
    classpath: Vec<String>,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    outputs: BTreeMap<String, String>,
    #[serde(default)]
    sides: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacyInstall {
    path: String,
    file_path: String,
}

/// Адрес установщика Forge/NeoForge.
async fn installer_url(kind: LoaderKind, minecraft: &str, loader: &str, cancel: &Cancel) -> Res<(String, String)> {
    match kind {
        LoaderKind::Forge => {
            let full = forge_full_version(minecraft, loader, cancel).await?;
            Ok((format!("https://maven.minecraftforge.net/net/minecraftforge/forge/{full}/forge-{full}-installer.jar"), format!("forge-{full}")))
        }
        LoaderKind::NeoForge if minecraft == "1.20.1" => {
            let v = loader.strip_prefix("1.20.1-").unwrap_or(loader);
            Ok((
                format!("https://maven.neoforged.net/releases/net/neoforged/forge/1.20.1-{v}/forge-1.20.1-{v}-installer.jar"),
                format!("neoforge-1.20.1-{v}"),
            ))
        }
        LoaderKind::NeoForge => Ok((
            format!("https://maven.neoforged.net/releases/net/neoforged/neoforge/{loader}/neoforge-{loader}-installer.jar"),
            format!("neoforge-{loader}"),
        )),
        _ => Err("Этот загрузчик ставится без установщика.".into()),
    }
}

/// Полная версия Forge в Maven: у старых веток есть хвост (`1.7.10-10.13.4.1614-1.7.10`).
async fn forge_full_version(minecraft: &str, loader: &str, cancel: &Cancel) -> Res<String> {
    let short = loader.strip_prefix(&format!("{minecraft}-")).unwrap_or(loader);
    let wanted = format!("{minecraft}-{short}");
    let xml = net::get_bytes("https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml", 8 * 1024 * 1024, Some(cancel)).await;
    let Ok(xml) = xml else {
        return if super::version::valid_version_id(&wanted) { Ok(wanted) } else { Err(format!("Forge {short} для Minecraft {minecraft} не найден.")) };
    };
    pick_forge_full(&String::from_utf8_lossy(&xml), minecraft, short).ok_or_else(|| format!("Forge {short} для Minecraft {minecraft} не найден."))
}

/// The full Forge version from maven-metadata.xml. It becomes a file name, a URL and a folder that is later deleted
/// (`{name}-data`), so only a plain version id is accepted (security audit 19.11, L-M5): a metadata entry like
/// `1.7.10-10.13.4.1614-a\..\..\x` led out of the launcher's folder.
fn pick_forge_full(xml: &str, minecraft: &str, short: &str) -> Option<String> {
    let wanted = format!("{minecraft}-{short}");
    let versions: Vec<&str> = xml.split("<version>").skip(1).filter_map(|chunk| chunk.split("</version>").next()).collect();
    let found = if versions.contains(&wanted.as_str()) {
        Some(wanted.clone())
    } else {
        versions.into_iter().find(|v| v.strip_prefix(&wanted).is_some_and(|rest| rest.starts_with('-'))).map(str::to_owned)
    };
    found.filter(|v| super::version::valid_version_id(v))
}

fn read_entry(archive: &mut zip::ZipArchive<std::io::BufReader<std::fs::File>>, name: &str, limit: u64) -> Res<Vec<u8>> {
    let mut entry = archive.by_name(name.trim_start_matches('/')).map_err(|_| format!("В установщике нет {name}."))?;
    let mut bytes = Vec::new();
    (&mut entry).take(limit + 1).read_to_end(&mut bytes).map_err(|_| "Установщик повреждён.")?;
    if bytes.len() as u64 > limit {
        return Err("Установщик повреждён.".into());
    }
    Ok(bytes)
}

fn extract_entry(archive: &mut zip::ZipArchive<std::io::BufReader<std::fs::File>>, name: &str, dest: &Path) -> Res<bool> {
    let Ok(mut entry) = archive.by_name(name.trim_start_matches('/')) else { return Ok(false) };
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let temp = dest.with_extension("vorda-part");
    let mut out = std::fs::File::create(&temp).map_err(|e| format!("Не удалось записать {} ({e}).", dest.display()))?;
    std::io::copy(&mut (&mut entry).take(1024 * 1024 * 1024), &mut out).map_err(|_| "Установщик повреждён.")?;
    drop(out);
    std::fs::rename(&temp, dest).map_err(|e| format!("Не удалось записать {} ({e}).", dest.display()))?;
    Ok(true)
}

/// Ставит Forge или NeoForge. Ванильная версия уже должна быть скачана (клиент нужен процессорам).
pub async fn install_forge(
    layout: &Layout,
    kind: LoaderKind,
    minecraft: &str,
    loader: &str,
    java_console: &Path,
    cancel: &Cancel,
    report: &Reporter,
) -> Res<String> {
    if !version::valid_version_id(loader) {
        return Err("Недопустимая версия загрузчика.".into());
    }
    report.step(Phase::Loader, 0, 1, 0, 0);
    let (url, name) = installer_url(kind, minecraft, loader, cancel).await?;
    let installer = layout.root.join("cache").join("installers").join(format!("{name}-installer.jar"));
    let sha1 = net::get_bytes(&format!("{url}.sha1"), 128, Some(cancel))
        .await
        .ok()
        .map(|b| String::from_utf8_lossy(&b).trim().to_ascii_lowercase())
        .filter(|s| util::is_hex(s, 40));
    // Установщик NeoForge/Forge — 5–20 МБ. Раньше качался без прогресса: экран стоял на «0» по минуте и больше,
    // а игроки писали «загрузка застыла» (обращение 26.11, NeoForge 1.21.1). Размер — из HEAD, байты — по ходу.
    let size = net::client().head(&url).timeout(std::time::Duration::from_secs(5)).send().await.ok().and_then(|r| r.content_length()).unwrap_or(0);
    let got = std::sync::atomic::AtomicI64::new(0);
    let sent = std::sync::atomic::AtomicU64::new(0);
    let on_bytes = |n: i64| {
        let bytes = (got.fetch_add(n, std::sync::atomic::Ordering::Relaxed) + n).max(0) as u64;
        // `done = 0` Reporter пропускает без ограничения частоты — ограничиваем сами: не чаще 5 раз в секунду
        let now = util::time_ms();
        if now.saturating_sub(sent.load(std::sync::atomic::Ordering::Relaxed)) >= 200 {
            sent.store(now, std::sync::atomic::Ordering::Relaxed);
            report.step(Phase::Loader, 0, 1, bytes, size.max(bytes));
        }
    };
    net::download(&url, &installer, &Expect { sha1, ..Expect::default() }, cancel, &on_bytes)
        .await
        .map_err(|e| format!("Не удалось скачать установщик {} {loader}. {e}", kind.title()))?;

    let file = std::fs::File::open(&installer).map_err(|_| "Не удалось открыть установщик.")?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(|_| "Установщик повреждён — удалю и скачаю заново при следующей попытке.")
        .inspect_err(|_| { let _ = std::fs::remove_file(&installer); })?;
    let profile: InstallProfile = serde_json::from_slice(&read_entry(&mut archive, "install_profile.json", 4 * 1024 * 1024)?)
        .map_err(|_| "В установщике повреждён install_profile.json.")?;
    let libraries_dir = layout.minecraft.join("libraries");

    // Старый формат: профиль версии внутри, универсальный jar лежит в корне установщика.
    if let (Some(install), Some(info)) = (&profile.install, &profile.version_info) {
        let id = info["id"].as_str().filter(|id| version::valid_version_id(id)).ok_or("Установщик Forge повреждён.")?.to_string();
        let jar = maven_path(&install.path).ok_or("Установщик Forge повреждён.")?;
        if !extract_entry(&mut archive, &install.file_path, &libraries_dir.join(&jar))? {
            return Err("В установщике Forge нет основного файла.".into());
        }
        let bytes = serde_json::to_vec_pretty(info).map_err(|_| "Установщик Forge повреждён.")?;
        util::atomic_write(&version::version_path(&layout.minecraft, &id), &bytes)?;
        return Ok(id);
    }

    let json_name = profile.json.clone().unwrap_or_else(|| "/version.json".into());
    let version_bytes = read_entry(&mut archive, &json_name, 4 * 1024 * 1024)?;
    let version: VersionJson = serde_json::from_slice(&version_bytes).map_err(|_| "В установщике повреждён профиль версии.")?;
    if !version::valid_version_id(&version.id) {
        return Err("Установщик прислал неверный id версии.".into());
    }
    if profile.minecraft.as_deref().is_some_and(|mc| mc != minecraft) {
        return Err(format!("Этот {} предназначен для другой версии Minecraft.", kind.title()));
    }

    // Библиотеки установщика и профиля: без адреса — лежат внутри установщика (maven/…) или появятся после процессоров.
    let mut items = Vec::new();
    for library in profile.libraries.iter().chain(version.libraries.iter()) {
        let Some(file) = library.artifact() else { continue };
        let dest = libraries_dir.join(&file.path);
        match file.url.filter(|u| !u.is_empty()) {
            Some(url) => items.push(Item {
                urls: vec![url],
                dest,
                expect: Expect { sha1: file.sha1.clone(), size: file.size, sha256: None },
                label: file.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            }),
            None => {
                let inside = format!("maven/{}", file.path.to_string_lossy().replace('\\', "/"));
                let matches = file.sha1.as_ref().is_some_and(|s| util::sha1_file(&dest).as_deref() == Some(s.as_str()));
                if !matches {
                    extract_entry(&mut archive, &inside, &dest)?;
                }
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    items.retain(|i| seen.insert(i.dest.clone()));
    let total = items.len() as u64;
    let report2 = report.clone();
    net::download_all(items, 8, cancel, Arc::new(move |done, _, bytes, _| report2.step(Phase::Loader, done as u64, total, bytes, 0)))
        .await?;

    // Данные процессоров.
    let data_dir = layout.root.join("cache").join("installers").join(format!("{name}-data"));
    let mut data: BTreeMap<String, String> = BTreeMap::new();
    for (key, value) in &profile.data {
        let Some(raw) = value.client.as_deref() else { continue };
        let resolved = if let Some(coords) = raw.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            path_text(&libraries_dir.join(maven_path(coords).ok_or("Установщик повреждён.")?))
        } else if let Some(literal) = raw.strip_prefix('\'').and_then(|r| r.strip_suffix('\'')) {
            literal.to_string()
        } else if raw.starts_with('/') {
            let relative = util::safe_relative(raw.trim_start_matches('/')).ok_or("Установщик повреждён.")?;
            let dest = data_dir.join(relative);
            if !extract_entry(&mut archive, raw, &dest)? {
                return Err(format!("В установщике нет {raw}."));
            }
            path_text(&dest)
        } else {
            raw.to_string()
        };
        data.insert(key.clone(), resolved);
    }
    drop(archive);
    let client_jar = layout.minecraft.join("versions").join(minecraft).join(format!("{minecraft}.jar"));
    data.insert("SIDE".into(), "client".into());
    data.insert("MINECRAFT_JAR".into(), path_text(&client_jar));
    data.insert("MINECRAFT_VERSION".into(), minecraft.into());
    data.insert("ROOT".into(), path_text(&layout.minecraft));
    data.insert("INSTALLER".into(), path_text(&installer));
    data.insert("LIBRARY_DIR".into(), path_text(&libraries_dir));

    let processors: Vec<&Processor> =
        profile.processors.iter().filter(|p| p.sides.as_ref().is_none_or(|s| s.iter().any(|x| x == "client"))).collect();
    let log_path = layout.root.join("cache").join("installers").join(format!("{name}.log"));
    for (index, processor) in processors.iter().enumerate() {
        cancel.check()?;
        report.step(Phase::Loader, index as u64, processors.len() as u64, 0, 0);
        run_processor(processor, &data, &libraries_dir, java_console, &layout.minecraft, &log_path, cancel).await?;
    }
    util::atomic_write(&version::version_path(&layout.minecraft, &version.id), &version_bytes)?;
    let _ = std::fs::remove_dir_all(&data_dir);
    Ok(version.id)
}

fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Подставляет `{KEY}` и `[coords]` в аргумент процессора.
fn substitute(arg: &str, data: &BTreeMap<String, String>, libraries: &Path) -> Res<String> {
    if let Some(coords) = arg.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
        return Ok(path_text(&libraries.join(maven_path(coords).ok_or("Установщик повреждён.")?)));
    }
    let mut out = String::new();
    let mut rest = arg;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('}') else {
            out.push_str(&rest[start..]);
            rest = "";
            break;
        };
        let key = &after[..end];
        let value = data.get(key).ok_or_else(|| format!("Установщику не хватает данных {key}."))?;
        out.push_str(value);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn main_class(jar: &Path) -> Res<String> {
    let file = std::fs::File::open(jar).map_err(|_| format!("Нет файла {}.", jar.display()))?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(|_| "Файл процессора повреждён.")?;
    let manifest = read_entry(&mut archive, "META-INF/MANIFEST.MF", 1024 * 1024)?;
    String::from_utf8_lossy(&manifest)
        .lines()
        .find_map(|l| l.strip_prefix("Main-Class:"))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "У процессора установщика нет Main-Class.".into())
}

async fn run_processor(
    processor: &Processor,
    data: &BTreeMap<String, String>,
    libraries: &Path,
    java: &Path,
    cwd: &Path,
    log_path: &Path,
    cancel: &Cancel,
) -> Res<()> {
    // Выходы уже на месте с верными хэшами — процессор не нужен (повторная установка, «Починить»).
    let mut outputs = Vec::new();
    for (key, sha) in &processor.outputs {
        let path = PathBuf::from(substitute(key, data, libraries)?);
        let sha = substitute(sha, data, libraries)?.trim_matches('\'').to_ascii_lowercase();
        outputs.push((path, sha));
    }
    if !outputs.is_empty() && outputs.iter().all(|(p, s)| util::sha1_file(p).as_deref() == Some(s.as_str())) {
        return Ok(());
    }
    let jar = libraries.join(maven_path(&processor.jar).ok_or("Установщик повреждён.")?);
    let main = main_class(&jar)?;
    let mut classpath = vec![path_text(&jar)];
    for coords in &processor.classpath {
        classpath.push(path_text(&libraries.join(maven_path(coords).ok_or("Установщик повреждён.")?)));
    }
    let args = processor.args.iter().map(|a| substitute(a, data, libraries)).collect::<Res<Vec<_>>>()?;
    let log = std::fs::OpenOptions::new().create(true).append(true).open(log_path).map_err(|e| e.to_string())?;
    let mut command = tokio::process::Command::new(java);
    command
        .current_dir(cwd)
        .arg("-cp")
        .arg(classpath.join(crate::platform::OS.classpath_separator()))
        .arg(&main)
        .args(&args)
        .stdin(std::process::Stdio::null())
        .stdout(log.try_clone().map_err(|e| e.to_string())?)
        .stderr(log)
        .kill_on_drop(true);
    for key in ["JAVA_TOOL_OPTIONS", "_JAVA_OPTIONS", "JDK_JAVA_OPTIONS", "CLASSPATH"].iter().chain(crate::platform::process::foreign_env()) {
        command.env_remove(key);
    }
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut child = command.spawn().map_err(|_| "Не удалось запустить Java для установки загрузчика.")?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(900);
    let status = loop {
        if cancel.is_canceled() {
            let _ = child.kill().await;
            return Err(util::CANCELED.into());
        }
        if std::time::Instant::now() > deadline {
            let _ = child.kill().await;
            return Err("Установка загрузчика зависла и остановлена.".into());
        }
        match tokio::time::timeout(std::time::Duration::from_millis(500), child.wait()).await {
            Ok(status) => break status.map_err(|_| "Установщик загрузчика прервался.")?,
            Err(_) => continue,
        }
    };
    if !status.success() {
        let tail = util::read_tail(log_path, 2000).unwrap_or_default();
        let short = main.rsplit('.').next().unwrap_or(&main);
        return Err(format!("Шаг установки загрузчика ({short}) завершился с ошибкой. Подробности — в журнале установщика.\n{}", tail.lines().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n")));
    }
    for (path, sha) in &outputs {
        if util::sha1_file(path).as_deref() != Some(sha.as_str()) {
            return Err("Загрузчик собрался с ошибкой (не совпала контрольная сумма). Нажми «Починить».".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neoforge_numbers() {
        assert_eq!(neoforge_prefix("1.21.1"), "21.1.");
        assert_eq!(neoforge_prefix("1.21"), "21.0.");
        assert_eq!(neoforge_prefix("26.1"), "26.1.");
    }

    #[test]
    fn version_lists_from_fixtures() {
        let fabric = serde_json::json!([
            {"loader": {"version": "0.16.10", "stable": true}},
            {"loader": {"version": "0.16.11-beta.1", "stable": false}},
            {"loader": {"version": "0.15.11", "stable": true}}
        ]);
        let list = parse_fabric(&fabric);
        assert_eq!(list.len(), 3);
        assert!(list[0].latest && list[0].recommended && list[0].stable);
        assert!(!list[1].stable && !list[1].recommended);

        let quilt = serde_json::json!([{"loader": {"version": "0.28.0-beta.1"}}, {"loader": {"version": "0.27.1"}}]);
        let list = parse_quilt(&quilt);
        assert!(list[0].latest && !list[0].stable && list[1].recommended);

        let xml = "<versions><version>1.20.1-47.2.0</version><version>1.20.1-47.4.16</version><version>1.20.1-47.4.10</version><version>1.19.2-43.3.0</version><version>1.7.10-10.13.4.1614-1.7.10</version></versions>";
        let promos = serde_json::json!({"promos": {"1.20.1-recommended": "47.4.10", "1.20.1-latest": "47.4.16"}});
        let list = parse_forge(xml, &promos, "1.20.1");
        assert_eq!(list.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(), ["47.4.16", "47.4.10", "47.2.0"]);
        assert!(list[0].latest && list[1].recommended && !list[0].recommended);
        assert_eq!(parse_forge(xml, &serde_json::json!({}), "1.7.10")[0].id, "10.13.4.1614");

        let neo = serde_json::json!({"versions": ["21.0.167", "21.1.77", "21.1.248", "21.1.249-beta", "21.10.3"]});
        let list = parse_neoforge(&neo, "1.21.1");
        assert_eq!(list.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(), ["21.1.249-beta", "21.1.248", "21.1.77"]);
        assert!(list[0].latest && !list[0].stable && list[1].recommended);
        let old = serde_json::json!({"versions": ["1.20.1-47.1.106", "1.20.1-47.1.3"]});
        assert_eq!(parse_neoforge(&old, "1.20.1")[0].id, "47.1.106");
    }

    #[tokio::test]
    async fn version_list_uses_disk_cache() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("loader-versions").join("fabric-1.20.1.json");
        let now = util::time_ms();
        util::write_json(&file, &VersionList { versions: vec![entry("0.16.10", true)], source: "network".into(), fetched_at: util::iso_from_ms(now), fetched_ms: now }).unwrap();
        let list = version_list(dir.path(), LoaderKind::Fabric, "1.20.1").await.unwrap();
        assert_eq!(list.source, "cache");
        assert!(exists_in(dir.path(), LoaderKind::Fabric, "1.20.1", "0.16.10").await.unwrap());
        assert!(!exists_in(dir.path(), LoaderKind::Fabric, "1.20.1", "9.9.9").await.unwrap());
    }

    #[test]
    fn forge_versions_must_exist_for_this_minecraft() {
        let xml = "<versions><version>1.20.1-47.2.0</version><version>1.7.10-10.13.4.1614-1.7.10</version></versions>";
        assert!(forge_listed(xml, "1.20.1", "47.2.0"));
        assert!(forge_listed(xml, "1.7.10", "10.13.4.1614"));
        assert!(!forge_listed(xml, "1.21.1", "47.2.0"));
        assert!(!forge_listed(xml, "1.20.1", "47.2"));
    }

    #[test]
    fn processor_arguments() {
        let libs = Path::new("L");
        let data = BTreeMap::from([("SIDE".to_string(), "client".to_string()), ("ROOT".to_string(), "R".to_string())]);
        assert_eq!(substitute("{SIDE}", &data, libs).unwrap(), "client");
        assert_eq!(substitute("--root={ROOT}/x", &data, libs).unwrap(), "--root=R/x");
        assert_eq!(substitute("plain", &data, libs).unwrap(), "plain");
        assert!(substitute("{MISSING}", &data, libs).is_err());
        assert_eq!(PathBuf::from(substitute("[a.b:c:1]", &data, libs).unwrap()), libs.join("a/b/c/1/c-1.jar"));
    }

    /// Security audit 19.11 (L-M5): a Forge version from maven-metadata.xml is a file and folder name; one with
    /// path separators is refused, a normal one (with the old «-1.7.10» tail) is found.
    #[test]
    fn forge_versions_from_metadata_cannot_escape() {
        let xml = r"<version>1.7.10-10.13.4.1614-a\..\..\..\x</version><version>1.20.1-47.2.0</version><version>1.7.2-10.12.2.1161-mc172</version>";
        assert_eq!(pick_forge_full(xml, "1.7.10", "10.13.4.1614"), None);
        assert_eq!(pick_forge_full(xml, "1.20.1", "47.2.0").as_deref(), Some("1.20.1-47.2.0"));
        assert_eq!(pick_forge_full(xml, "1.7.2", "10.12.2.1161").as_deref(), Some("1.7.2-10.12.2.1161-mc172"));
    }
}
