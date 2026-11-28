//! Каталог Mojang: список версий, профиль версии, клиент, библиотеки, ресурсы, конфиг логов.
use super::version::{self, Features, Resolved, VersionJson};
use super::{Phase, Reporter};
use crate::net::{self, Expect, Item};
use crate::util::{self, Cancel, Res};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Mutex;

pub const MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Clone, Debug, Deserialize)]
pub struct Manifest {
    pub latest: Latest,
    pub versions: Vec<ManifestVersion>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Latest {
    pub release: String,
    pub snapshot: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestVersion {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub release_time: Option<String>,
}

/// Список версий кэшируется в памяти на 10 минут и на диске (на случай, если Mojang недоступен).
pub async fn manifest(minecraft: &Path, cancel: Option<&Cancel>) -> Res<Manifest> {
    static CACHE: Mutex<Option<(u64, Arc<Manifest>)>> = Mutex::const_new(None);
    let mut cache = CACHE.lock().await;
    if let Some((at, manifest)) = cache.as_ref() {
        if util::time_ms().saturating_sub(*at) < 600_000 {
            return Ok((**manifest).clone());
        }
    }
    let file = minecraft.join("version_manifest_v2.json");
    let fresh = match net::get_bytes(MANIFEST, 16 * 1024 * 1024, cancel).await {
        Ok(bytes) => {
            let parsed: Manifest = serde_json::from_slice(&bytes).map_err(|_| "Каталог Minecraft прислал неверные данные.")?;
            let _ = util::atomic_write(&file, &bytes);
            parsed
        }
        Err(error) => match util::read_json::<Manifest>(&file, 16 * 1024 * 1024) {
            Ok(Some(saved)) => saved,
            _ => return Err(format!("Не удалось получить список версий Minecraft. {error}")),
        },
    };
    *cache = Some((util::time_ms(), Arc::new(fresh.clone())));
    Ok(fresh)
}

/// Скачивает профиль ванильной версии (с проверкой SHA-1 из каталога), если его ещё нет или он испорчен.
pub async fn ensure_version_json(minecraft: &Path, id: &str, cancel: &Cancel) -> Res<VersionJson> {
    if !version::valid_version_id(id) {
        return Err("Недопустимая версия Minecraft.".into());
    }
    let path = version::version_path(minecraft, id);
    if let Ok(existing) = version::read_version(minecraft, id) {
        if existing.downloads.as_ref().is_some_and(|d| d.client.is_some()) || existing.inherits_from.is_some() {
            return Ok(existing);
        }
    }
    let list = manifest(minecraft, Some(cancel)).await?;
    let entry = list
        .versions
        .iter()
        .find(|v| v.id == id)
        .ok_or_else(|| format!("Minecraft {id} нет в каталоге Mojang."))?;
    let expect = Expect { sha1: entry.sha1.clone(), ..Expect::default() };
    net::download(&entry.url, &path, &expect, cancel, &|_| {}).await?;
    version::read_version(minecraft, id)
}

/// Индекс ресурсов.
#[derive(Deserialize)]
struct AssetIndex {
    objects: BTreeMap<String, AssetObject>,
    #[serde(default)]
    map_to_resources: bool,
    #[serde(default, rename = "virtual")]
    is_virtual: bool,
}

#[derive(Deserialize)]
struct AssetObject {
    hash: String,
    size: u64,
}

/// Все загрузки для профиля: клиент, библиотеки (с нативными), конфиг логов. Ресурсы — отдельно.
pub fn file_items(minecraft: &Path, resolved: &Resolved) -> Res<Vec<Item>> {
    let mut items = Vec::new();
    let libraries = minecraft.join("libraries");
    if let Some(client) = &resolved.client {
        let jar = minecraft.join("versions").join(&resolved.jar_id).join(format!("{}.jar", resolved.jar_id));
        items.push(Item {
            urls: vec![client.url.clone()],
            dest: jar,
            expect: Expect { sha1: client.sha1.clone(), size: client.size, sha256: None },
            label: format!("Minecraft {}", resolved.jar_id),
        });
    }
    for library in &resolved.libraries {
        for file in [library.artifact(), library.native()].into_iter().flatten() {
            let Some(url) = file.url.clone() else { continue }; // локальные (из установщика Forge) кладутся отдельно
            let dest = libraries.join(&file.path);
            // Без хэша и размера (старый Forge кладёт свой jar из установщика) — доверяем уже лежащему файлу.
            if file.sha1.is_none() && file.size.is_none() && std::fs::metadata(&dest).is_ok_and(|m| m.is_file() && m.len() > 0) {
                continue;
            }
            let label = file.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let mut urls = vec![url.clone()];
            // Старые библиотеки Forge (scala, typesafe) — запасное зеркало Maven Central.
            if !url.contains("mojang.com") && !url.contains("minecraft.net") {
                urls.push(format!("https://repo1.maven.org/maven2/{}", file.path.to_string_lossy().replace('\\', "/")));
            }
            items.push(Item {
                urls,
                dest,
                expect: Expect { sha1: file.sha1.clone(), size: file.size, sha256: None },
                label,
            });
        }
    }
    if let Some(logging) = &resolved.logging {
        if util::valid_file_name(&logging.file.id) {
            items.push(Item {
                urls: vec![logging.file.url.clone()],
                dest: minecraft.join("assets").join("log_configs").join(&logging.file.id),
                expect: Expect { sha1: Some(logging.file.sha1.clone()), size: logging.file.size, sha256: None },
                label: logging.file.id.clone(),
            });
        }
    }
    // Одна и та же библиотека может прийти дважды (родитель и ребёнок с одинаковым путём).
    let mut seen = std::collections::HashSet::new();
    items.retain(|item| seen.insert(item.dest.clone()));
    Ok(items)
}

/// Скачивает ресурсы игры; для старых версий раскладывает их в virtual/legacy или resources.
pub async fn ensure_assets(
    minecraft: &Path,
    game_dir: &Path,
    resolved: &Resolved,
    cancel: &Cancel,
    report: &Reporter,
) -> Res<()> {
    let Some(index) = &resolved.asset_index else { return Ok(()) };
    if !util::valid_file_name(&index.id) {
        return Err("Неверный индекс ресурсов Minecraft.".into());
    }
    let assets = minecraft.join("assets");
    let index_path = assets.join("indexes").join(format!("{}.json", index.id));
    net::download(&index.url, &index_path, &Expect::sha1(&index.sha1), cancel, &|_| {}).await?;
    let parsed: AssetIndex = util::read_json(&index_path, 32 * 1024 * 1024)?.ok_or("Индекс ресурсов не найден.")?;
    if parsed.objects.len() > 100_000 {
        return Err("Индекс ресурсов слишком большой.".into());
    }
    let objects = assets.join("objects");
    // Проверяем только размер (как официальный лаунчер при запуске) — SHA-1 сверяется при загрузке.
    let check = {
        let objects = objects.clone();
        let list: Vec<(String, u64)> = parsed.objects.values().map(|o| (o.hash.clone(), o.size)).collect();
        tokio::task::spawn_blocking(move || {
            list.into_iter()
                .filter(|(hash, size)| {
                    !util::is_hex(hash, 40)
                        || std::fs::metadata(objects.join(&hash[..2]).join(hash)).map(|m| m.len() != *size).unwrap_or(true)
                })
                .collect::<Vec<_>>()
        })
        .await
        .map_err(|_| "Проверка ресурсов прервалась.")?
    };
    if check.iter().any(|(hash, _)| !util::is_hex(hash, 40)) {
        return Err("Повреждён индекс ресурсов Minecraft.".into());
    }
    if !check.is_empty() {
        let total_bytes: u64 = check.iter().map(|(_, s)| *s).sum();
        let items: Vec<Item> = check
            .into_iter()
            .map(|(hash, size)| Item {
                urls: vec![format!("https://resources.download.minecraft.net/{}/{hash}", &hash[..2])],
                dest: objects.join(&hash[..2]).join(&hash),
                expect: Expect { sha1: Some(hash.clone()), size: Some(size), sha256: None },
                label: hash,
            })
            .collect();
        let report = report.clone();
        net::download_all(items, 16, cancel, Arc::new(move |done, total, bytes, _| {
            report.step(Phase::Assets, done as u64, total as u64, bytes, total_bytes);
        }))
        .await?;
    }
    if let Some(target) = mapped_dir(&assets, game_dir, &index.id, &parsed) {
        let list: Vec<(PathBuf, PathBuf, u64)> = parsed
            .objects
            .iter()
            .filter_map(|(name, o)| {
                let relative = util::safe_relative(name)?;
                Some((objects.join(&o.hash[..2]).join(&o.hash), target.join(relative), o.size))
            })
            .collect();
        tokio::task::spawn_blocking(move || {
            for (from, to, size) in list {
                if std::fs::metadata(&to).is_ok_and(|m| m.len() == size) {
                    continue;
                }
                if let Some(parent) = to.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                std::fs::copy(&from, &to).map_err(|e| format!("Не удалось разложить ресурсы ({e})."))?;
            }
            Ok::<(), String>(())
        })
        .await
        .map_err(|_| "Раскладка ресурсов прервалась.")??;
    }
    Ok(())
}

/// Куда старые версии ждут разложенные копии ресурсов: pre-1.6 — `<сборка>/resources`, legacy — `assets/virtual/legacy`.
fn mapped_dir(assets: &Path, game_dir: &Path, index_id: &str, parsed: &AssetIndex) -> Option<PathBuf> {
    if parsed.map_to_resources {
        Some(game_dir.join("resources"))
    } else if parsed.is_virtual {
        Some(assets.join("virtual").join(index_id))
    } else {
        None
    }
}

/// Итог проверки ресурсов игры перед запуском (L18). Звуки и музыка — это `.ogg` из индекса ресурсов, они лежат
/// в общей папке `minecraft/assets` для всех сборок: если их нет, тихо во всех сборках сразу.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AssetCheck {
    pub index_id: String,
    /// Индекс скачан и совпадает с SHA-1 из профиля версии.
    pub index_ok: bool,
    pub total: usize,
    pub missing: usize,
    /// Из них — звуки и музыка (`.ogg`).
    pub sounds_missing: usize,
}

impl AssetCheck {
    pub fn ok(&self) -> bool {
        self.index_ok && self.missing == 0
    }
}

/// Проверка ресурсов без сети: индекс на месте и не испорчен, у каждого объекта верный размер (как у официального
/// лаунчера при запуске), для старых версий — ещё и разложенные копии. Профиль без индекса проверять нечего.
pub fn check_assets(minecraft: &Path, game_dir: &Path, resolved: &Resolved) -> AssetCheck {
    let Some(index) = &resolved.asset_index else { return AssetCheck { index_ok: true, ..AssetCheck::default() } };
    let mut out = AssetCheck { index_id: index.id.clone(), ..AssetCheck::default() };
    if !util::valid_file_name(&index.id) {
        return out;
    }
    let assets = minecraft.join("assets");
    let index_path = assets.join("indexes").join(format!("{}.json", index.id));
    if !net::matches(&index_path, &Expect::sha1(&index.sha1)) {
        return out;
    }
    let Ok(Some(parsed)) = util::read_json::<AssetIndex>(&index_path, 32 * 1024 * 1024) else { return out };
    out.index_ok = true;
    let objects = assets.join("objects");
    let mapped = mapped_dir(&assets, game_dir, &index.id, &parsed);
    let sized = |path: PathBuf, size: u64| std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() == size);
    for (name, object) in &parsed.objects {
        out.total += 1;
        let present = util::is_hex(&object.hash, 40)
            && sized(objects.join(&object.hash[..2]).join(&object.hash), object.size)
            && mapped.as_ref().is_none_or(|dir| util::safe_relative(name).is_none_or(|relative| sized(dir.join(relative), object.size)));
        if !present {
            out.missing += 1;
            if name.ends_with(".ogg") {
                out.sounds_missing += 1;
            }
        }
    }
    out
}

/// Папка ресурсов для аргумента `--assetsDir` / `${game_assets}`.
pub fn assets_root(minecraft: &Path, game_dir: &Path, resolved: &Resolved) -> (PathBuf, PathBuf) {
    let assets = minecraft.join("assets");
    let id = resolved.asset_index.as_ref().map(|i| i.id.clone()).unwrap_or_else(|| resolved.assets.clone());
    let legacy = match id.as_str() {
        "pre-1.6" => game_dir.join("resources"),
        "legacy" => assets.join("virtual").join("legacy"),
        _ => assets.clone(),
    };
    (assets, legacy)
}

/// Распаковывает нативные библиотеки (LWJGL 2/3 до 1.19) в отдельную папку версии.
pub fn extract_natives(minecraft: &Path, resolved: &Resolved) -> Res<PathBuf> {
    let dir = minecraft.join("natives").join(&resolved.id);
    let marker = dir.join(".vorda-natives");
    let natives: Vec<_> = resolved
        .libraries
        .iter()
        .filter(|l| l.applies(Features::default()))
        .filter_map(|l| l.native().map(|n| (n, l.extract.clone().unwrap_or_default().exclude)))
        .collect();
    let signature = natives.iter().map(|(n, _)| n.path.to_string_lossy().into_owned()).collect::<Vec<_>>().join("|");
    // В маркере — подпись набора jar и список распакованных файлов с размерами (L18): удалённый антивирусом или руками
    // OpenAL64.dll раньше не возвращался, и игра шла без звука до «Починить».
    if natives_intact(&dir, &marker, &signature) {
        return Ok(dir);
    }
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Не удалось создать папку нативных библиотек ({e})."))?;
    let mut extracted = Vec::new();
    for (native, exclude) in natives {
        let jar = minecraft.join("libraries").join(&native.path);
        let file = std::fs::File::open(&jar).map_err(|_| format!("Нет файла {}. Нажми «Починить».", native.path.display()))?;
        let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(|_| "Повреждён архив нативных библиотек.")?;
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).map_err(|_| "Повреждён архив нативных библиотек.")?;
            let name = entry.name().to_string();
            if entry.is_dir() || name.starts_with("META-INF") || exclude.iter().any(|e| name.starts_with(e.as_str())) {
                continue;
            }
            let Some(relative) = util::safe_relative(&name) else { continue };
            let target = dir.join(&relative);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out = std::fs::File::create(&target).map_err(|e| e.to_string())?;
            let size = std::io::copy(&mut (&mut entry).take(256 * 1024 * 1024), &mut out).map_err(|e| e.to_string())?;
            extracted.push(format!("{}\t{size}", relative.to_string_lossy()));
        }
    }
    let _ = std::fs::write(&marker, format!("{signature}\n{}", extracted.join("\n")));
    Ok(dir)
}

/// Маркер совпадает с набором jar, и каждый распакованный файл на месте и своего размера.
fn natives_intact(dir: &Path, marker: &Path, signature: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(marker) else { return false };
    let mut lines = text.split('\n');
    if lines.next() != Some(signature) {
        return false;
    }
    let files: Vec<&str> = lines.filter(|l| !l.is_empty()).collect();
    if files.is_empty() && !signature.is_empty() {
        return false; // маркер старого формата — распакуем заново
    }
    files.iter().all(|line| {
        let Some((name, size)) = line.rsplit_once('\t') else { return false };
        let (Some(relative), Ok(size)) = (util::safe_relative(name), size.parse::<u64>()) else { return false };
        std::fs::metadata(dir.join(relative)).is_ok_and(|m| m.is_file() && m.len() == size)
    })
}

use std::io::Read as _;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::version::{merge, VersionJson};
    use serde_json::{json, Value};

    /// Индекс ресурсов с двумя объектами (звук и иконка) — как у Mojang: `objects/<2 знака>/<sha1>`.
    fn assets_fixture(minecraft: &Path, extra: Value) -> (Resolved, Vec<(String, PathBuf)>) {
        let hash = |data: &[u8]| {
            use sha1::{Digest, Sha1};
            format!("{:x}", Sha1::digest(data))
        };
        let mut objects = serde_json::Map::new();
        let mut files = Vec::new();
        let entries: [(&str, &[u8]); 2] = [("minecraft/sounds/ambient/cave/cave1.ogg", b"OggS fake sound"), ("icons/icon_16x16.png", b"png")];
        for (name, data) in entries {
            let h = hash(data);
            let path = minecraft.join("assets").join("objects").join(&h[..2]).join(&h);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, data).unwrap();
            objects.insert(name.into(), json!({"hash": h, "size": data.len()}));
            files.push((name.to_string(), path));
        }
        let mut index = json!({ "objects": objects });
        index.as_object_mut().unwrap().extend(extra.as_object().cloned().unwrap_or_default());
        let text = serde_json::to_vec(&index).unwrap();
        let index_path = minecraft.join("assets").join("indexes").join("5.json");
        std::fs::create_dir_all(index_path.parent().unwrap()).unwrap();
        std::fs::write(&index_path, &text).unwrap();
        let version: VersionJson = serde_json::from_value(json!({
            "id": "1.20.1", "mainClass": "net.minecraft.client.main.Main",
            "assetIndex": {"id": "5", "url": "https://piston-meta.mojang.com/v1/packages/x/5.json", "sha1": hash(&text)}
        }))
        .unwrap();
        (merge(vec![version]), files)
    }

    /// L18: проверка ресурсов перед запуском находит пропавший звук и испорченный индекс без сети.
    #[test]
    fn asset_check_finds_missing_sounds() {
        let dir = tempfile::tempdir().unwrap();
        let (minecraft, game) = (dir.path().join("minecraft"), dir.path().join("pack"));
        let (resolved, files) = assets_fixture(&minecraft, json!({}));
        let check = check_assets(&minecraft, &game, &resolved);
        assert_eq!(check, AssetCheck { index_id: "5".into(), index_ok: true, total: 2, missing: 0, sounds_missing: 0 });
        assert!(check.ok());

        // Звук пропал (антивирус, ручная чистка) — тихо во всех сборках: проверка это видит.
        std::fs::remove_file(&files[0].1).unwrap();
        let check = check_assets(&minecraft, &game, &resolved);
        assert!(!check.ok());
        assert_eq!((check.missing, check.sounds_missing), (1, 1));

        // Недокачанный файл (размер не тот) — тоже не годится.
        std::fs::write(&files[0].1, b"Ogg").unwrap();
        assert_eq!(check_assets(&minecraft, &game, &resolved).sounds_missing, 1);

        // Индекс испорчен или пропал — игра не найдёт ни одного звука.
        let index = minecraft.join("assets").join("indexes").join("5.json");
        std::fs::write(&index, b"{}").unwrap();
        assert!(!check_assets(&minecraft, &game, &resolved).index_ok);
        std::fs::remove_file(&index).unwrap();
        assert!(!check_assets(&minecraft, &game, &resolved).ok());

        // Профиль без индекса (очень старые сторонние) — проверять нечего.
        let bare = merge(vec![serde_json::from_value(json!({"id": "x", "mainClass": "m"})).unwrap()]);
        assert!(check_assets(&minecraft, &game, &bare).ok());
    }

    /// 1.6–1.7.2 (`virtual`) и до 1.6 (`map_to_resources`): игра читает разложенные копии, а не objects.
    #[test]
    fn asset_check_covers_virtual_and_resources_layouts() {
        let dir = tempfile::tempdir().unwrap();
        let (minecraft, game) = (dir.path().join("minecraft"), dir.path().join("pack"));
        for (flag, base) in [("virtual", minecraft.join("assets").join("virtual").join("5")), ("map_to_resources", game.join("resources"))] {
            let (resolved, files) = assets_fixture(&minecraft, json!({ flag: true }));
            assert_eq!(check_assets(&minecraft, &game, &resolved).missing, 2, "{flag}: копий ещё нет");
            for (name, from) in &files {
                let to = base.join(name);
                std::fs::create_dir_all(to.parent().unwrap()).unwrap();
                std::fs::copy(from, to).unwrap();
            }
            assert!(check_assets(&minecraft, &game, &resolved).ok(), "{flag}");
            std::fs::remove_file(base.join(&files[0].0)).unwrap();
            assert_eq!(check_assets(&minecraft, &game, &resolved).sounds_missing, 1, "{flag}");
            let _ = std::fs::remove_dir_all(&base);
        }
    }

    /// L18: OpenAL из нативных jar (LWJGL 2) распаковывается заново, если его удалили после прошлого запуска.
    #[test]
    fn natives_come_back_when_openal_is_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let minecraft = dir.path().join("minecraft");
        let path = "org/lwjgl/lwjgl/lwjgl-platform/2.9.4-nightly-20150209/lwjgl-platform-2.9.4-nightly-20150209-natives-windows.jar";
        let linux = "org/lwjgl/lwjgl/lwjgl-platform/2.9.4-nightly-20150209/lwjgl-platform-2.9.4-nightly-20150209-natives-linux.jar";
        let jar = crate::content::tests::jar(&[("META-INF/MANIFEST.MF", b"x"), ("OpenAL64.dll", b"openal"), ("lwjgl64.dll", b"lwjgl!")]);
        for p in [path, linux] {
            let file = minecraft.join("libraries").join(p);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, &jar).unwrap();
        }
        let version: VersionJson = serde_json::from_value(json!({
            "id": "1.12.2", "mainClass": "net.minecraft.client.main.Main",
            "libraries": [{
                "name": "org.lwjgl.lwjgl:lwjgl-platform:2.9.4-nightly-20150209",
                "natives": {"linux": "natives-linux", "windows": "natives-windows"},
                "extract": {"exclude": ["META-INF/"]},
                "downloads": {"classifiers": {
                    "natives-windows": {"path": path, "url": "https://libraries.minecraft.net/w.jar", "sha1": "a", "size": 1},
                    "natives-linux": {"path": linux, "url": "https://libraries.minecraft.net/l.jar", "sha1": "b", "size": 1}
                }}
            }]
        }))
        .unwrap();
        let resolved = merge(vec![version]);
        let natives = extract_natives(&minecraft, &resolved).unwrap();
        let openal = natives.join("OpenAL64.dll");
        assert_eq!(std::fs::read(&openal).unwrap(), b"openal");
        assert!(!natives.join("META-INF").exists());
        // Второй запуск — по маркеру, без распаковки.
        std::fs::write(natives.join("extra.txt"), b"keep").unwrap();
        extract_natives(&minecraft, &resolved).unwrap();
        assert!(natives.join("extra.txt").exists());
        // OpenAL удалён — распаковывается заново.
        std::fs::remove_file(&openal).unwrap();
        extract_natives(&minecraft, &resolved).unwrap();
        assert_eq!(std::fs::read(&openal).unwrap(), b"openal");
        // Маркер старого формата (только подпись) — тоже распаковка заново.
        let marker = natives.join(".vorda-natives");
        let first = std::fs::read_to_string(&marker).unwrap().lines().next().unwrap().to_string();
        std::fs::write(&marker, &first).unwrap();
        std::fs::remove_file(&openal).unwrap();
        extract_natives(&minecraft, &resolved).unwrap();
        assert!(openal.is_file());
    }
}
