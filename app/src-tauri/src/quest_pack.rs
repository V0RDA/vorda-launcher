//! Закреплённая сборка задания (владелец 26.11, site/lib/quest-builds.mjs). У каждого задания недели — своя сборка,
//! одна для всех: точный набор файлов (путь, ссылка, SHA-1, размер), загрузчик с версией и сервер мира. Лаунчер ставит
//! её сам отдельным служебным экземпляром `quest-<id>` — активная сборка игрока в задании не участвует. Перед каждым
//! запуском: лишние файлы в строгих папках (mods, resourcepacks, shaderpacks, kubejs) удаляются, каждый файл манифеста
//! сверяется по размеру и SHA-1 и при расхождении скачивается заново, затем считается отпечаток **по файлам на диске**
//! и сравнивается с эталоном. Тот же отпечаток уходит с каждым отчётом мира — сайт засчитывает только его.
//! Модовый мир (Forge/NeoForge/Fabric) идёт на сервере той же сборки на 127.0.0.1, игрок не оператор.
use crate::util::{self, Res};
use serde_json::{json, Value};
use sha1::{Digest as _, Sha1};
use sha2::Sha256;
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

pub const HOSTS: &[&str] = &["cdn.modrinth.com", "maven.minecraftforge.net", "maven.neoforged.net", "meta.fabricmc.net", "playvorda.ru"];
pub const STRICT_DIRS: &[&str] = &["mods", "resourcepacks", "shaderpacks", "kubejs"];
pub const MANAGED_DIRS: &[&str] = &["config", "defaultconfigs"];
pub const SOURCE: &str = "vorda-quests";
const BAD: &str = "Сайт прислал неверную сборку задания. Обнови лаунчер или попробуй позже.";

#[derive(Clone, Debug, PartialEq)]
pub struct BuildFile {
    pub path: String,
    pub url: String,
    pub sha1: String,
    pub size: u64,
    /// client | server | both
    pub side: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Artifact {
    pub url: String,
    pub sha1: Option<String>,
    pub sha256: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Build {
    pub id: String,
    pub version: String,
    pub name: String,
    pub minecraft: String,
    pub loader: String,
    pub loader_version: String,
    pub files: Vec<BuildFile>,
    /// paper | fabric | forge | neoforge
    pub server: String,
    pub server_art: Option<Artifact>,
    pub fingerprint: String,
}

fn hex(v: &Value, len: usize) -> Option<String> {
    v.as_str().filter(|s| s.len() == len && s.bytes().all(|b| b.is_ascii_hexdigit())).map(|s| s.to_ascii_lowercase())
}

fn seg_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && s != "." && s != ".." && s.as_bytes()[0].is_ascii_alphanumeric() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
}

/// Путь файла сборки: строгая или управляемая папка, без «..», «\» и лишней вложенности (как cleanPath сайта).
pub fn path_ok(p: &str) -> bool {
    if p.len() > 200 || p.contains('\\') {
        return false;
    }
    let parts: Vec<&str> = p.split('/').collect();
    let Some((dir, rest)) = parts.split_first() else { return false };
    let strict = STRICT_DIRS.contains(dir);
    if !(strict || MANAGED_DIRS.contains(dir)) || rest.is_empty() || !rest.iter().all(|s| seg_ok(s)) {
        return false;
    }
    let deep = *dir == "kubejs" || MANAGED_DIRS.contains(dir);
    if deep { rest.len() <= 6 } else { rest.len() == 1 }
}

/// Только https, без логина и порта, хост из белого списка.
pub fn url_ok(u: &str) -> bool {
    let Some(rest) = u.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.contains('@') && !host.contains(':') && HOSTS.contains(&host) && u.len() < 600 && !u.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn version_ok(v: &str) -> bool {
    (1..=40).contains(&v.len()) && v.as_bytes()[0].is_ascii_digit() && v.bytes().all(|b| b.is_ascii_alphanumeric() || b".+-".contains(&b))
}

/// `pack.build` из файла мира → проверенная сборка. Всё, что попадёт на диск и в запуск, — по белым спискам.
pub fn parse_build(v: &Value) -> Res<Build> {
    let s = |k: &str| v[k].as_str().unwrap_or("");
    let id = s("id");
    let ok_id = (2..=41).contains(&id.len()) && id.as_bytes()[0].is_ascii_alphanumeric() && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    let loader = s("loader");
    if !ok_id || !version_ok(s("version")) || !version_ok(s("minecraft")) || !["fabric", "forge", "neoforge"].contains(&loader) || !version_ok(s("loaderVersion")) {
        return Err(BAD.into());
    }
    let list = v["files"].as_array().ok_or(BAD)?;
    if list.len() > 400 {
        return Err(BAD.into());
    }
    let mut files = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for f in list {
        let path = f["path"].as_str().filter(|p| path_ok(p)).ok_or(BAD)?;
        let url = f["url"].as_str().filter(|u| url_ok(u)).ok_or(BAD)?;
        let sha1 = hex(&f["sha1"], 40).ok_or(BAD)?;
        let size = f["size"].as_u64().filter(|n| (1..=512 * 1024 * 1024).contains(n)).ok_or(BAD)?;
        let side = match f["side"].as_str().unwrap_or("both") {
            x @ ("client" | "server" | "both") => x,
            _ => return Err(BAD.into()),
        };
        if !seen.insert(path.to_ascii_lowercase()) {
            return Err(BAD.into());
        }
        files.push(BuildFile { path: path.into(), url: url.into(), sha1, size, side: side.into() });
    }
    let server = v["server"]["kind"].as_str().unwrap_or("");
    let server_art = match server {
        "paper" => None,
        k if k == loader => {
            let a = if k == "fabric" { &v["server"]["jar"] } else { &v["server"]["installer"] };
            let url = a["url"].as_str().filter(|u| url_ok(u)).ok_or(BAD)?;
            let (sha1, sha256) = (hex(&a["sha1"], 40), hex(&a["sha256"], 64));
            if sha1.is_none() && sha256.is_none() {
                return Err(BAD.into());
            }
            Some(Artifact { url: url.into(), sha1, sha256 })
        }
        _ => return Err(BAD.into()),
    };
    let build = Build {
        id: id.into(),
        version: s("version").into(),
        name: util::clean_text(s("name"), 60),
        minecraft: s("minecraft").into(),
        loader: loader.into(),
        loader_version: s("loaderVersion").into(),
        files,
        server: server.into(),
        server_art,
        fingerprint: hex(&v["fingerprint"], 64).ok_or(BAD)?,
    };
    // Эталон должен быть отпечатком своего же манифеста — иначе сайт и лаунчер сверяют разное.
    if manifest_fingerprint(&build) != build.fingerprint {
        return Err(BAD.into());
    }
    Ok(build)
}

fn strict(path: &str) -> bool {
    STRICT_DIRS.iter().any(|d| path.split('/').next() == Some(d))
}

/// Формула отпечатка (та же у сайта, buildFingerprint): SHA-256 от «vorda-quest-build/1\n» и «путь\0sha1\n» по путям.
pub fn fingerprint(entries: &BTreeMap<String, String>) -> String {
    let mut h = Sha256::new();
    sha2::Digest::update(&mut h, b"vorda-quest-build/1\n");
    for (path, sha1) in entries {
        sha2::Digest::update(&mut h, format!("{path}\0{sha1}\n").as_bytes());
    }
    format!("{:x}", sha2::Digest::finalize(h))
}

/// Отпечаток манифеста: клиентские файлы строгих папок.
pub fn manifest_fingerprint(b: &Build) -> String {
    fingerprint(&b.files.iter().filter(|f| f.side != "server" && strict(&f.path)).map(|f| (f.path.clone(), f.sha1.clone())).collect())
}

pub fn instance_slug(b: &Build) -> String {
    format!("quest-{}", b.id)
}

pub fn loader_spec(b: &Build) -> String {
    format!("{}-{}", b.loader, b.loader_version)
}

/// Java для сервера мира: до 1.20.4 — 17, дальше — 21.
pub fn java_component(minecraft: &str) -> &'static str {
    let mut it = minecraft.split('.').map(|x| x.parse::<u32>().unwrap_or(0));
    let (a, b, c) = (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0));
    if a == 1 && (b < 20 || (b == 20 && c <= 4)) { "java-runtime-gamma" } else { "java-runtime-delta" }
}

pub fn sha1_file(path: &Path) -> Option<String> {
    let mut f = fs::File::open(path).ok()?;
    let mut h = Sha1::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => h.update(&buf[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        }
    }
    Some(format!("{:x}", h.finalize()))
}

/// Файл на диске совпадает с манифестом (обычный файл, не ссылка, размер и SHA-1).
pub fn file_matches(dir: &Path, f: &BuildFile) -> bool {
    let p = dir.join(&f.path);
    fs::symlink_metadata(&p).is_ok_and(|m| m.is_file() && !util::is_link(&m) && m.len() == f.size) && sha1_file(&p).as_deref() == Some(f.sha1.as_str())
}

/// Что лежит в строгих папках: относительный путь → обычный ли это файл. Ссылки и папки (кроме kubejs) — «лишнее».
fn walk(dir: &Path, rel: &str, depth: usize, out: &mut Vec<(String, bool)>) {
    let Ok(list) = fs::read_dir(dir.join(rel)) else { return };
    for e in list.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let key = format!("{rel}/{name}");
        let Ok(meta) = fs::symlink_metadata(e.path()) else { continue };
        if meta.is_dir() && !util::is_link(&meta) && rel.starts_with("kubejs") && depth < 6 {
            out.push((key.clone(), false));
            walk(dir, &key, depth + 1, out);
        } else {
            out.push((key, meta.is_file() && !util::is_link(&meta)));
        }
    }
}

/// Приводит строгие папки экземпляра к манифесту: всё, чего в нём нет, удаляется. Возвращает, что удалено.
pub fn remove_extras(dir: &Path, files: &[BuildFile]) -> Vec<String> {
    let want: std::collections::HashSet<String> = files.iter().map(|f| f.path.clone()).collect();
    let dirs_wanted: std::collections::HashSet<String> = files
        .iter()
        .flat_map(|f| {
            let parts: Vec<&str> = f.path.split('/').collect();
            (2..parts.len()).map(move |n| parts[..n].join("/"))
        })
        .collect();
    let mut removed = Vec::new();
    for d in STRICT_DIRS {
        let mut found = Vec::new();
        walk(dir, d, 0, &mut found);
        // глубже — раньше: папку kubejs удаляем после её файлов
        found.sort_by_key(|(k, _)| std::cmp::Reverse(k.matches('/').count()));
        for (key, is_file) in found {
            let keep = if is_file { want.contains(&key) } else { dirs_wanted.contains(&key) };
            if keep {
                continue;
            }
            let p = dir.join(&key);
            let gone = match fs::symlink_metadata(&p) {
                Ok(m) if m.is_dir() && !util::is_link(&m) => fs::remove_dir_all(&p).is_ok(),
                Ok(m) if m.is_dir() => fs::remove_dir(&p).is_ok() || fs::remove_file(&p).is_ok(),
                Ok(_) => fs::remove_file(&p).is_ok(),
                Err(_) => true,
            };
            if gone {
                removed.push(key);
            }
        }
    }
    removed
}

/// Отпечаток экземпляра по тому, что реально лежит в строгих папках (SHA-1 каждого файла). Лишний файл или ссылка
/// тоже попадают в него — значит, отпечаток не совпадёт с эталоном. `None` — файл не читается.
pub fn disk_fingerprint(dir: &Path) -> Option<String> {
    let mut entries = BTreeMap::new();
    for d in STRICT_DIRS {
        let mut found = Vec::new();
        walk(dir, d, 0, &mut found);
        for (key, is_file) in found {
            if is_file {
                entries.insert(key.clone(), sha1_file(&dir.join(&key))?);
            } else if !d.starts_with("kubejs") || fs::symlink_metadata(dir.join(&key)).is_ok_and(|m| util::is_link(&m)) {
                // ссылка или папка в mods/resourcepacks/shaderpacks — то, чего нет в манифесте
                entries.insert(key, "link-or-dir".into());
            }
        }
    }
    Some(fingerprint(&entries))
}

/// Описание служебного экземпляра: имя, источник, версия игры и загрузчик; FPS-бустер и Nexus выключены —
/// в задании работают только файлы манифеста.
pub fn write_instance(dir: &Path, b: &Build) -> Res<()> {
    fs::create_dir_all(dir.join(".vorda")).map_err(|_| "Не удалось создать сборку задания.")?;
    // 28.11: при первом запуске описания ещё нет — создаём его (update_manifest требовал готовое и падал
    // «Описание сборки не найдено»). Повреждённое описание служебного экземпляра тоже пишем заново.
    let mut m = crate::library::read_manifest(dir).unwrap_or_default();
    m.insert("name".into(), json!(format!("Задания · {}", b.name)));
    m.insert("source".into(), json!(SOURCE));
    m.insert("minecraft".into(), json!(b.minecraft));
    m.insert("loader".into(), json!(loader_spec(b)));
    m.insert("questBuild".into(), json!({"id": b.id, "version": b.version, "fingerprint": b.fingerprint}));
    m.entry("createdAt").or_insert_with(|| json!(util::iso_now()));
    crate::library::write_manifest(dir, &m)?;
    crate::library::save_settings(dir, &json!({"boost": "off"}))?;
    crate::link::nexus::set_choice(dir, "off")?;
    Ok(())
}

/// Файлы, которых нет или которые не совпали (для загрузки). `side` — client для игры, server для сервера мира.
pub fn missing(dir: &Path, b: &Build, for_server: bool) -> Vec<BuildFile> {
    b.files.iter().filter(|f| if for_server { f.side != "client" } else { f.side != "server" }).filter(|f| !file_matches(dir, f)).cloned().collect()
}

pub fn side_files(b: &Build, for_server: bool) -> Vec<BuildFile> {
    b.files.iter().filter(|f| if for_server { f.side != "client" } else { f.side != "server" }).cloned().collect()
}

/// Аргументы запуска сервера мира (после java и памяти). Forge/NeoForge — файл аргументов установщика.
pub fn server_args(b: &Build) -> Vec<String> {
    let file = if cfg!(windows) { "win_args.txt" } else { "unix_args.txt" };
    let mut a = match b.server.as_str() {
        "forge" => vec![format!("@libraries/net/minecraftforge/forge/{}-{}/{file}", b.minecraft, b.loader_version)],
        "neoforge" => vec![format!("@libraries/net/neoforged/neoforge/{}/{file}", b.loader_version)],
        _ => vec!["-jar".into(), "fabric-server.jar".into()],
    };
    a.extend(["--nogui".to_string(), "--universe".into(), "worlds".into()]);
    a
}

/// Установщик Forge/NeoForge уже развернул сервер в этой папке?
pub fn server_installed(dir: &Path, b: &Build) -> bool {
    match b.server.as_str() {
        "forge" | "neoforge" => fs::read_to_string(dir.join(".vorda-installed")).is_ok_and(|t| t.trim() == loader_spec(b)) && dir.join(server_args(b)[0].trim_start_matches('@')).is_file(),
        "fabric" => dir.join("fabric-server.jar").is_file(),
        _ => true,
    }
}

/// Папка сервера мира модовой сборки (своя на каждую версию сборки).
pub fn server_dir(data_root: &Path, b: &Build) -> PathBuf {
    data_root.join("quest-server").join("packs").join(format!("{}-{}", b.id, b.version))
}

/// Стартовый набор: команды консоли сервера (у игрока команд нет). Только проверенные id и количества.
pub fn starter_commands(starter: &Value, player: &str) -> Vec<String> {
    let ok_item = |s: &str| {
        let (ns, id) = s.split_once(':').unwrap_or(("", ""));
        (1..=32).contains(&ns.len()) && (1..=64).contains(&id.len()) && ns.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b)) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_./-".contains(&b))
    };
    if !crate::game_accounts::valid_name(player) {
        return Vec::new();
    }
    starter
        .as_array()
        .map(|a| {
            a.iter()
                .take(8)
                .filter_map(|x| {
                    let item = x["item"].as_str().filter(|s| ok_item(s))?;
                    let count = x["count"].as_u64().filter(|n| (1..=64).contains(n))?;
                    Some(format!("give {player} {item} {count}"))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Строка журнала сервера «<ник> joined the game».
pub fn joined_line(line: &str, player: &str) -> bool {
    line.contains(&format!("{player} joined the game"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw() -> Value {
        json!({"id":"vorda-test","version":"2026.11.26","name":"Тест","minecraft":"1.20.1","loader":"forge","loaderVersion":"47.4.0",
            "server":{"kind":"forge","installer":{"url":"https://maven.minecraftforge.net/net/minecraftforge/forge/1.20.1-47.4.0/forge-1.20.1-47.4.0-installer.jar","sha1":"b73203963ea70aee0c38dc58de1f6d16a766605b"}},
            "files":[
                {"path":"mods/a.jar","url":"https://cdn.modrinth.com/data/x/a.jar","sha1":"a9993e364706816aba3e25717850c26c9cd0d89d","size":3,"side":"both"},
                {"path":"mods/client.jar","url":"https://cdn.modrinth.com/data/x/c.jar","sha1":"86f7e437faa5a7fce15d1ddcb9eaeaea377667b8","size":1,"side":"client"},
                {"path":"mods/server.jar","url":"https://cdn.modrinth.com/data/x/s.jar","sha1":"e9d71f5ee7c92d6dc9e92ffdad17b8bd49418f98","size":1,"side":"server"},
                {"path":"config/a.toml","url":"https://cdn.modrinth.com/data/x/a.toml","sha1":"84a516841ba77a5b4648de2cd0dfcb30ea46dbb4","size":1,"side":"both"}
            ]})
    }
    fn with_fp(mut v: Value) -> Value {
        let b = Build {
            id: String::new(), version: String::new(), name: String::new(), minecraft: String::new(), loader: String::new(), loader_version: String::new(),
            files: v["files"].as_array().unwrap().iter().map(|f| BuildFile { path: f["path"].as_str().unwrap().into(), url: String::new(), sha1: f["sha1"].as_str().unwrap().into(), size: 1, side: f["side"].as_str().unwrap_or("both").into() }).collect(),
            server: String::new(), server_art: None, fingerprint: String::new(),
        };
        v["fingerprint"] = json!(manifest_fingerprint(&b));
        v
    }
    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vorda-qp-{name}-{}", util::time_ms()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn fingerprint_matches_the_site_formula() {
        // Тот же вектор, что у сайта (tests/quest-builds.test.mjs считает buildFingerprint для «VORDA Выживание»):
        // пустой набор — хеш одной строки-префикса.
        assert_eq!(fingerprint(&BTreeMap::new()), format!("{:x}", sha2::Digest::finalize(<Sha256 as sha2::Digest>::new_with_prefix(b"vorda-quest-build/1\n"))));
        let b = parse_build(&with_fp(raw())).unwrap();
        assert_eq!(b.files.len(), 4);
        // серверный мод и конфиг в отпечаток клиента не входят
        let only: BTreeMap<String, String> = [("mods/a.jar".to_string(), "a9993e364706816aba3e25717850c26c9cd0d89d".to_string()), ("mods/client.jar".into(), "86f7e437faa5a7fce15d1ddcb9eaeaea377667b8".into())].into();
        assert_eq!(b.fingerprint, fingerprint(&only));
        assert_eq!((instance_slug(&b), loader_spec(&b)), ("quest-vorda-test".into(), "forge-47.4.0".into()));
        assert_eq!(java_component("1.20.1"), "java-runtime-gamma");
        assert_eq!(java_component("1.21.11"), "java-runtime-delta");
        assert_eq!(java_component("26.3"), "java-runtime-delta");
    }

    #[test]
    fn forged_manifests_are_refused() {
        let good = with_fp(raw());
        assert!(parse_build(&good).is_ok());
        let mut fp = good.clone();
        fp["fingerprint"] = json!("0".repeat(64));
        assert!(parse_build(&fp).is_err(), "эталон не от своего манифеста");
        for (path, url) in [
            ("mods/../evil.jar", "https://cdn.modrinth.com/x.jar"),
            ("mods/sub/x.jar", "https://cdn.modrinth.com/x.jar"),
            ("mods\\x.jar", "https://cdn.modrinth.com/x.jar"),
            ("saves/x.jar", "https://cdn.modrinth.com/x.jar"),
            ("mods/x.jar", "http://cdn.modrinth.com/x.jar"),
            ("mods/x.jar", "https://evil.example/x.jar"),
            ("mods/x.jar", "https://cdn.modrinth.com.evil.example/x.jar"),
            ("mods/x.jar", "https://user@cdn.modrinth.com/x.jar"),
            ("mods/x.jar", "https://cdn.modrinth.com:8443/x.jar"),
        ] {
            let mut v = raw();
            v["files"].as_array_mut().unwrap().push(json!({"path": path, "url": url, "sha1": "a".repeat(40), "size": 1}));
            assert!(parse_build(&with_fp(v)).is_err(), "{path} {url}");
        }
        let mut dup = raw();
        dup["files"].as_array_mut().unwrap().push(json!({"path": "MODS/A.JAR", "url": "https://cdn.modrinth.com/x.jar", "sha1": "a".repeat(40), "size": 1}));
        assert!(parse_build(&with_fp(dup)).is_err());
        let mut other = raw();
        other["server"] = json!({"kind": "fabric", "jar": {"url": "https://meta.fabricmc.net/x", "sha256": "a".repeat(64)}});
        assert!(parse_build(&with_fp(other)).is_err(), "сервер другого загрузчика");
        let mut paper = raw();
        paper["server"] = json!({"kind": "paper"});
        assert!(parse_build(&with_fp(paper)).unwrap().server_art.is_none());
    }

    #[test]
    fn extras_are_removed_and_the_disk_fingerprint_catches_tampering() {
        let dir = temp("sync");
        let b = parse_build(&with_fp(raw())).unwrap();
        fs::create_dir_all(dir.join("mods")).unwrap();
        fs::create_dir_all(dir.join("resourcepacks")).unwrap();
        fs::write(dir.join("mods/a.jar"), b"abc").unwrap(); // SHA-1 «abc» = a9993e…
        fs::write(dir.join("mods/client.jar"), b"a").unwrap(); // SHA-1 «a» = 86f7e4…
        assert!(file_matches(&dir, &b.files[0]) && file_matches(&dir, &b.files[1]));
        assert_eq!(missing(&dir, &b, false).iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), vec!["config/a.toml"]);
        assert_eq!(disk_fingerprint(&dir).unwrap(), b.fingerprint);
        // игрок подложил x-ray-мод, x-ray-ресурспак и папку с модами
        fs::write(dir.join("mods/xray.jar"), b"cheat").unwrap();
        fs::write(dir.join("resourcepacks/xray.zip"), b"cheat").unwrap();
        fs::create_dir_all(dir.join("mods/1.20.1")).unwrap();
        fs::write(dir.join("mods/1.20.1/fly.jar"), b"cheat").unwrap();
        assert_ne!(disk_fingerprint(&dir).unwrap(), b.fingerprint);
        let mut removed = remove_extras(&dir, &side_files(&b, false));
        removed.sort();
        assert_eq!(removed, vec!["mods/1.20.1", "mods/xray.jar", "resourcepacks/xray.zip"]);
        assert_eq!(disk_fingerprint(&dir).unwrap(), b.fingerprint);
        // подменённый файл с тем же именем — не совпадает по хешу
        fs::write(dir.join("mods/a.jar"), b"abd").unwrap();
        assert!(!file_matches(&dir, &b.files[0]));
        assert_ne!(disk_fingerprint(&dir).unwrap(), b.fingerprint);
        // серверный мод клиенту не нужен и удаляется как лишний
        fs::write(dir.join("mods/server.jar"), b"x").unwrap();
        assert!(remove_extras(&dir, &side_files(&b, false)).contains(&"mods/server.jar".to_string()));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn fresh_instance_gets_its_manifest() {
        // баг 28.11: первый запуск задания падал «Описание сборки не найдено» — описания ещё не было
        let dir = temp("fresh").join("quest-vorda-test");
        let b = parse_build(&with_fp(raw())).unwrap();
        write_instance(&dir, &b).unwrap();
        let m = crate::library::read_manifest(&dir).unwrap();
        assert_eq!(m["source"], json!(SOURCE));
        assert_eq!(m["loader"], json!("forge-47.4.0"));
        assert_eq!(m["questBuild"]["id"], json!("vorda-test"));
        // повторный запуск сохраняет дату создания и не падает
        let created = m["createdAt"].clone();
        write_instance(&dir, &b).unwrap();
        assert_eq!(crate::library::read_manifest(&dir).unwrap()["createdAt"], created);
        let _ = fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn starter_kit_is_only_plain_give_commands() {
        let kit = json!([{"item":"explorerscompass:explorerscompass","count":1},{"item":"minecraft:bread","count":16},
            {"item":"minecraft:stone\nop Steve","count":1},{"item":"minecraft:diamond","count":640},{"item":"x","count":1}]);
        assert_eq!(starter_commands(&kit, "Steve_1"), vec!["give Steve_1 explorerscompass:explorerscompass 1", "give Steve_1 minecraft:bread 16"]);
        assert!(starter_commands(&kit, "bad name; op").is_empty());
        assert!(joined_line("[12:00:00] [Server thread/INFO]: Steve_1 joined the game", "Steve_1"));
        let b = parse_build(&with_fp(raw())).unwrap();
        let args = server_args(&b);
        assert!(args[0].starts_with("@libraries/net/minecraftforge/forge/1.20.1-47.4.0/"));
        assert_eq!(&args[1..], ["--nogui", "--universe", "worlds"]);
    }
}
