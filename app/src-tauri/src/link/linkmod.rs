//! Мод VORDA Link — обязательный для всех сборок с загрузчиком (решение владельца 30.11.2026): сам открывает мир
//! друзьям по приглашению из лаунчера (127.0.0.1 + ретранслятор VORDA Link — без портов и окна брандмауэра), пускает
//! только приглашённых, лимит 2/6, гостям без команд. VORDA Nexus теперь только про визуал и скины.
//!
//! Где берётся: манифест сайта `https://playvorda.ru/download/link/manifest.json` (формат как у Nexus), запасной —
//! файлы рядом с лаунчером (`resources\link\SHA256SUMS.txt`), при разработке — `mod/link/dist`. Каждый jar сверяется
//! по sha256 и кладётся в `mods/vorda-link.jar`. Нет сборки под версию (ванилла, старый Forge) — мод не нужен:
//! мир открывает встроенный LAN-агент, как раньше. Упала игра из-за мода — на следующий запуск его нет (агент).

use super::nexus::{self, ManifestFile, NexusManifest};
use crate::util::{self, Cancel, Res};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};
use url::Url;

const MANIFEST_URL: &str = "https://playvorda.ru/download/link/manifest.json";
const MANIFEST_TTL_MS: u64 = 30 * 60 * 1000;
pub const INSTALLED_NAME: &str = "vorda-link.jar";
const MAX_JAR: u64 = 8 * 1024 * 1024;
/// Падение игры из-за мода (его пакет в отчёте) свежее этого — мод в этот запуск не ставится.
const CRASH_WINDOW_MS: u64 = 24 * 3600 * 1000;

/// Мод стоит в сборке: друзья входят без лицензии (link-host.json), мир слушает 127.0.0.1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkMod {
    pub version: String,
    pub source: &'static str,
}

/// Семейство сборки мода: Quilt берёт Fabric.
fn family(loader_spec: Option<&str>) -> Option<&'static str> {
    match loader_spec?.split('-').next()?.trim().to_ascii_lowercase().as_str() {
        "fabric" | "quilt" => Some("fabric"),
        "forge" => Some("forge"),
        "neoforge" => Some("neoforge"),
        _ => None,
    }
}

/// `SHA256SUMS.txt` → манифест: из имени `vorda-link-1.21.1-neoforge.jar` — версия MC и загрузчик. Сборка
/// `vorda-link-1.21.8-fabric.jar` служит 1.21.6–1.21.8 (как в mod/link/tools/manifest.cjs).
pub fn parse_sums(text: &str) -> NexusManifest {
    let mut files = Vec::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(sha), Some(file)) = (parts.next(), parts.next()) else { continue };
        let (sha, file) = (sha.to_ascii_lowercase(), file.trim_start_matches('*').to_string());
        let Some((minecraft, loader)) = file.strip_prefix("vorda-link-").and_then(|r| r.strip_suffix(".jar")).and_then(|r| r.rsplit_once('-')) else { continue };
        if !util::is_hex(&sha, 64) || !matches!(loader, "fabric" | "forge" | "neoforge") {
            continue;
        }
        let serves: Vec<String> = match minecraft {
            "1.21.3" => vec!["1.21.2".into(), "1.21.3".into()],
            "1.21.8" => vec!["1.21.6".into(), "1.21.7".into(), "1.21.8".into()],
            "1.21.10" => vec!["1.21.9".into(), "1.21.10".into()],
            v if v.starts_with("26.") && v.matches('.').count() == 1 => vec![format!("{v}.x")],
            v => vec![v.to_string()],
        };
        for mc in serves {
            files.push(ManifestFile { file: file.clone(), minecraft: mc, loader: loader.into(), size: 0, sha256: sha.clone(), url: String::new() });
        }
    }
    NexusManifest { schema_version: 1, mod_name: "vorda-link".into(), version: String::new(), files }
}

fn site_manifest(data_root: &Path, cancel: &Cancel) -> Option<NexusManifest> {
    let cache = data_root.join(".vorda").join("link-manifest.json");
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
        let response = nexus::client().ok()?.get(MANIFEST_URL).timeout(Duration::from_secs(10)).send().ok()?;
        if !response.status().is_success() {
            return None;
        }
        let bytes = nexus::read_limit(response, 1024 * 1024, cancel).ok()?;
        let manifest: NexusManifest = serde_json::from_slice(util::strip_bom(&bytes)).ok()?;
        (manifest.schema_version == 1 && manifest.mod_name == "vorda-link" && !manifest.files.is_empty()).then_some(manifest)
    })();
    match fetched {
        Some(manifest) => {
            let _ = util::write_json(&cache, &serde_json::json!({"fetchedMs": util::time_ms(), "manifest": manifest}));
            Some(manifest)
        }
        None => saved.map(|(_, m)| m),
    }
}

fn local_manifest() -> Option<(PathBuf, NexusManifest)> {
    let mut dirs = Vec::new();
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        dirs.push(exe_dir.join("resources").join("link"));
        dirs.push(exe_dir.join("link"));
    }
    if cfg!(debug_assertions) {
        dirs.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("mod").join("link").join("dist"));
    }
    dirs.into_iter().find_map(|dir| {
        let sums = fs::read_to_string(dir.join("SHA256SUMS.txt")).ok()?;
        Some((dir.clone(), parse_sums(&sums)))
    })
}

/// Только https://playvorda.ru, сверка sha256 и размера, кэш `cache/link/<sha>.jar`.
fn fetch(data_root: &Path, file: &ManifestFile, cancel: &Cancel) -> Option<Vec<u8>> {
    let sha = file.sha256.to_ascii_lowercase();
    let cached = data_root.join("cache").join("link").join(format!("{sha}.jar"));
    if let Ok(Some(bytes)) = nexus::read_file(&cached, MAX_JAR, cancel) {
        if nexus::sha256_hex(&bytes) == sha {
            return Some(bytes);
        }
    }
    let url = if file.url.starts_with('/') && !file.url.starts_with("//") { format!("https://playvorda.ru{}", file.url) } else { file.url.clone() };
    let parsed = Url::parse(&url).ok()?;
    if parsed.scheme() != "https" || !matches!(parsed.host_str(), Some("playvorda.ru" | "www.playvorda.ru")) {
        return None;
    }
    let response = nexus::client().ok()?.get(parsed).timeout(Duration::from_secs(60)).send().ok()?;
    if !response.status().is_success() {
        return None;
    }
    let bytes = nexus::read_limit(response, MAX_JAR, cancel).ok()?;
    if nexus::sha256_hex(&bytes) != sha || (file.size > 0 && bytes.len() as u64 != file.size) {
        return None;
    }
    let _ = fs::create_dir_all(cached.parent()?);
    let _ = util::atomic_write(&cached, &bytes);
    Some(bytes)
}

struct Fresh {
    version: String,
    sha256: String,
    bytes: Vec<u8>,
    source: &'static str,
}

fn fresh_jar(data_root: &Path, minecraft: &str, loader: &str, cancel: &Cancel) -> Option<Fresh> {
    if let Some(manifest) = site_manifest(data_root, cancel) {
        if let Some(file) = nexus::pick_file(&manifest, minecraft, loader) {
            if let Some(bytes) = fetch(data_root, file, cancel) {
                return Some(Fresh { version: manifest.version.clone(), sha256: file.sha256.to_ascii_lowercase(), bytes, source: "site" });
            }
        }
    }
    let (dir, manifest) = local_manifest()?;
    let file = nexus::pick_file(&manifest, minecraft, loader)?;
    let bytes = nexus::read_file(&dir.join(&file.file), MAX_JAR, cancel).ok().flatten()?;
    (nexus::sha256_hex(&bytes) == file.sha256).then(|| Fresh { version: String::new(), sha256: file.sha256.clone(), bytes, source: "local" })
}

/// Наши копии в `mods/`: `vorda-link*.jar` (без учёта регистра), только обычные файлы.
fn our_files(mods: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(mods) else { return Vec::new() };
    entries
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            name.starts_with("vorda-link") && name.ends_with(".jar") && e.file_type().is_ok_and(|t| t.is_file())
        })
        .map(|e| e.path())
        .collect()
}

/// Свежий отчёт о падении игры, в котором виден мод VORDA Link (`ru.playvorda.link`) — тогда в этот запуск без него.
fn crashed_by_link(game: &Path) -> bool {
    let Ok(entries) = fs::read_dir(game.join("crash-reports")) else { return false };
    let now = std::time::SystemTime::now();
    entries.flatten().any(|e| {
        let fresh = e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| now.duration_since(t).ok()).is_some_and(|age| (age.as_millis() as u64) < CRASH_WINDOW_MS);
        fresh && e.metadata().is_ok_and(|m| m.len() < 4 * 1024 * 1024) && fs::read_to_string(e.path()).is_ok_and(|text| text.contains("ru.playvorda.link."))
    })
}

/// Ставит мод в сборку (или убирает, если он не подходит). `Ok(Some)` — мод в `mods/vorda-link.jar`.
pub fn ensure_for_launch(data_root: &Path, game: &Path, minecraft: &str, loader_spec: Option<&str>, cancel: &Cancel) -> Res<Option<LinkMod>> {
    nexus::cancelled(cancel)?;
    if !nexus::directory(data_root, false)? || !nexus::belongs_to(data_root, game) || !nexus::directory(game, false)? {
        return Err("Папка для VORDA Link не относится к установленной сборке.".into());
    }
    let mods = game.join("mods");
    let ours = if nexus::directory(&mods, false)? { our_files(&mods) } else { Vec::new() };
    let remove_all = |files: &[PathBuf]| {
        for f in files {
            let _ = fs::remove_file(f);
        }
    };
    let fresh = family(loader_spec).filter(|_| !crashed_by_link(game)).and_then(|loader| fresh_jar(data_root, minecraft, loader, cancel));
    let Some(fresh) = fresh else {
        // Не подходит / упала с ним / нет выпуска: мод убираем, мир откроет LAN-агент (с проверкой лицензии).
        remove_all(&ours);
        return Ok(None);
    };
    if !nexus::directory(&mods, true)? {
        return Err("Папка модов сборки недоступна.".into());
    }
    let canonical = mods.join(INSTALLED_NAME);
    let current = nexus::read_file(&canonical, MAX_JAR, cancel)?.is_some_and(|bytes| nexus::sha256_hex(&bytes) == fresh.sha256);
    let others: Vec<PathBuf> = ours.into_iter().filter(|f| !f.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(INSTALLED_NAME))).collect();
    remove_all(&others);
    if !current {
        let staged = nexus::stage(&mods, &fresh.bytes)?;
        nexus::cancelled(cancel)?;
        let _ = fs::remove_file(&canonical);
        staged.persist_noclobber(&canonical).map_err(|_| "Не удалось установить мод VORDA Link.")?;
    }
    Ok(Some(LinkMod { version: fresh.version, source: fresh.source }))
}

/// 03.12: мод этой версии умеет зайти в мир друга в уже идущей игре (`.vorda/join.request`, VORDA Link 1.0.4+).
/// Версия неизвестна (мод из локальной сборки) — пробуем: не ответит — лаунчер перезапустит игру.
pub fn joins_running(version: &str) -> bool {
    if version.trim().is_empty() {
        return true;
    }
    let v: Vec<u32> = version.trim().split('.').map(|p| p.parse().unwrap_or(0)).collect();
    v.as_slice() >= [1, 0, 4].as_slice()
}

/// Без сети: подходит ли сборке мод и стоит ли он (для интерфейса).
pub fn supported(minecraft: &str, loader_spec: Option<&str>) -> bool {
    let Some(loader) = family(loader_spec) else { return false };
    let v = super::minecraft_version(minecraft).unwrap_or_default();
    match (v.as_slice(), loader) {
        ([1, 20, 1], "fabric" | "forge") | ([1, 21, 1], "fabric" | "neoforge") => true,
        ([1, 21, 2..=11], "fabric") => true,
        ([26, 1..=3, ..], "fabric") => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_join_into_running_game_needs_1_0_4() {
        assert!(!joins_running("1.0.3") && !joins_running("1.0.2") && !joins_running("1.0"));
        assert!(joins_running("1.0.4") && joins_running("1.0.10") && joins_running("1.1.0") && joins_running("2.0"));
        assert!(joins_running(""), "версия неизвестна (локальная сборка) — пробуем");
    }

    #[test]
    fn sums_cover_every_game_version_of_a_build() {
        let sha = "a".repeat(64);
        let m = parse_sums(&format!("{sha}  vorda-link-1.21.8-fabric.jar\n{sha} *vorda-link-1.21.1-neoforge.jar\n{sha}  vorda-link-26.2-fabric.jar\nzz  vorda-link-1.20.1-forge.jar\n{sha}  vorda-nexus-1.20.1-forge.jar\n"));
        assert!(nexus::pick_file(&m, "1.21.7", "fabric").is_some());
        assert!(nexus::pick_file(&m, "1.21.1", "neoforge").is_some());
        assert!(nexus::pick_file(&m, "26.2.1", "fabric").is_some(), "маска 26.2.x");
        assert!(nexus::pick_file(&m, "1.20.1", "forge").is_none(), "битая сумма и чужой мод не берутся");
        assert!(nexus::pick_file(&m, "1.21.1", "fabric").is_none());
    }

    #[test]
    fn families_and_support() {
        assert_eq!(family(Some("quilt-0.27.1")), Some("fabric"));
        assert_eq!(family(Some("neoforge-21.1.249")), Some("neoforge"));
        assert_eq!(family(None), None);
        assert!(supported("1.21.1", Some("neoforge-21.1.249")));
        assert!(supported("1.21.4", Some("fabric")));
        assert!(supported("26.3", Some("fabric")));
        assert!(!supported("1.21.4", Some("neoforge")));
        assert!(!supported("1.16.5", Some("forge-36.2.39")));
        assert!(!supported("1.21.1", None));
    }

    /// Живая проверка выкладки: манифест https://playvorda.ru/download/link/manifest.json → jar в mods/ со сверкой sha256.
    #[test]
    #[ignore = "скачивает опубликованный VORDA Link"]
    fn installs_the_published_mod_from_the_site() {
        let root = tempfile::tempdir().unwrap();
        let game = root.path().join("instances").join("avaloria");
        fs::create_dir_all(game.join("mods")).unwrap();
        for (mc, loader) in [("1.21.1", "neoforge-21.1.249"), ("1.20.1", "forge-47.4.0"), ("1.21.4", "fabric-0.16.10"), ("26.3", "quilt-0.29.0")] {
            let m = ensure_for_launch(root.path(), &game, mc, Some(loader), &Cancel::new()).unwrap().expect(mc);
            assert_eq!(m.source, "site");
            assert!(!m.version.is_empty());
            let jar = fs::read(game.join("mods").join(INSTALLED_NAME)).unwrap();
            let name = format!("vorda-link-{}-{}.jar", if mc == "26.3" { "26.3" } else { mc }, if loader.starts_with("quilt") { "fabric" } else { loader.split('-').next().unwrap() });
            let sums = reqwest::blocking::get("https://playvorda.ru/download/link/1.0.0/SHA256SUMS.txt").unwrap().text().unwrap();
            assert!(sums.lines().any(|l| l.starts_with(&nexus::sha256_hex(&jar)) && l.ends_with(&name)), "{mc}: {name}");
            eprintln!("{mc} {loader}: {name} ok");
        }
        // ванилла: мода нет, наш jar убран
        assert!(ensure_for_launch(root.path(), &game, "1.21.1", None, &Cancel::new()).unwrap().is_none());
        assert!(!game.join("mods").join(INSTALLED_NAME).exists());
    }

    #[test]
    fn installs_replaces_and_removes_only_our_jars() {
        let root = tempfile::tempdir().unwrap();
        let game = root.path().join("instances").join("pack");
        fs::create_dir_all(game.join("mods")).unwrap();
        fs::write(game.join("mods").join("vorda-link-old.jar"), b"old").unwrap();
        fs::write(game.join("mods").join("sodium.jar"), b"keep").unwrap();
        // Сборки под ванильный мир нет — наши копии убираются, чужие моды на месте.
        assert_eq!(ensure_for_launch(root.path(), &game, "1.21.1", None, &Cancel::new()).unwrap(), None);
        assert!(!game.join("mods").join("vorda-link-old.jar").exists());
        assert!(game.join("mods").join("sodium.jar").exists());
    }
}
