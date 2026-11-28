//! Java от Mojang (те же сборки, что ставит официальный лаунчер): `root/java/<component>/bin/javaw.exe`
//! (на Linux — `bin/java`; ключ платформы и права/ссылки — platform::java).
use super::version::Resolved;
use super::{Phase, Reporter};
use crate::net::{self, Expect, Item};
use crate::util::{self, Cancel, Res};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const INDEX: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";
const MARKER: &str = ".vorda-java.json";

/// Какой компонент Java нужен профилю. Старые версии без `javaVersion` — Java 8 (jre-legacy).
pub fn component_for(resolved: &Resolved) -> (String, u32) {
    if let Some(component) = resolved.java.component.clone().filter(|c| valid_component(c)) {
        let major = resolved.java.major_version.unwrap_or(match component.as_str() {
            "jre-legacy" => 8,
            "java-runtime-alpha" => 16,
            "java-runtime-beta" | "java-runtime-gamma" | "java-runtime-gamma-snapshot" => 17,
            "java-runtime-delta" => 21,
            _ => 21,
        });
        return (component, major);
    }
    match resolved.java.major_version {
        Some(m) if m >= 25 => ("java-runtime-epsilon".into(), m),
        Some(m) if m >= 21 => ("java-runtime-delta".into(), m),
        Some(m) if m >= 17 => ("java-runtime-gamma".into(), m),
        Some(16) => ("java-runtime-alpha".into(), 16),
        _ => ("jre-legacy".into(), 8),
    }
}

pub fn valid_component(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub fn java_dir(root: &Path, component: &str) -> PathBuf {
    root.join("java").join(component)
}

/// `javaw.exe` — для игры (без окна консоли), `java.exe` — для процессоров установщика Forge.
pub fn javaw(root: &Path, component: &str) -> PathBuf {
    crate::platform::java::executable(&java_dir(root, component), crate::platform::OS, false)
}

pub fn java_console(root: &Path, component: &str) -> PathBuf {
    crate::platform::java::executable(&java_dir(root, component), crate::platform::OS, true)
}

#[derive(Serialize, Deserialize, PartialEq)]
struct Marker {
    manifest_sha1: String,
    files: usize,
}

#[derive(Deserialize)]
struct RuntimeManifest {
    files: BTreeMap<String, RuntimeFile>,
}

#[derive(Deserialize)]
struct RuntimeFile {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    downloads: Option<RuntimeDownloads>,
    /// Linux: файл нужно сделать исполняемым (`bin/java`, `lib/jspawnhelper`…).
    #[serde(default)]
    executable: bool,
    /// Linux: `type: "link"` — символьная ссылка на этот путь.
    #[serde(default)]
    target: Option<String>,
}

#[derive(Deserialize)]
struct RuntimeDownloads {
    raw: RawFile,
}

#[derive(Deserialize)]
struct RawFile {
    url: String,
    sha1: String,
    size: u64,
}

/// Ставит или проверяет Java нужного компонента. `full` — сверить каждый файл (для «Починить»).
pub async fn ensure(root: &Path, component: &str, full: bool, cancel: &Cancel, report: &Reporter) -> Res<PathBuf> {
    if !valid_component(component) {
        return Err("Неизвестная версия Java.".into());
    }
    let dir = java_dir(root, component);
    let exe = javaw(root, component);
    let marker_path = dir.join(MARKER);
    let saved: Option<Marker> = util::read_json(&marker_path, 4096).ok().flatten();
    if !full && saved.is_some() && exe.is_file() {
        return Ok(exe);
    }
    report.step(Phase::Java, 0, 1, 0, 0);
    let platform = crate::platform::java::index_platform(crate::platform::OS, crate::platform::ARCH)
        .ok_or_else(|| format!("Mojang не выпускает Java для {} на этом процессоре.", crate::platform::OS.title()))?;
    let index: Value = net::get_json(INDEX, 4 * 1024 * 1024, Some(cancel)).await?;
    let target = index
        .get(platform)
        .and_then(|p| p.get(component))
        .and_then(|list| list.get(0))
        .and_then(|entry| entry.get("manifest"))
        .ok_or_else(|| format!("Mojang не выдаёт эту Java для {}.", crate::platform::OS.title()))?;
    let url = target.get("url").and_then(Value::as_str).ok_or("Mojang прислал неполное описание Java.")?;
    let sha1 = target.get("sha1").and_then(Value::as_str).ok_or("Mojang прислал неполное описание Java.")?.to_string();
    if saved.as_ref().is_some_and(|m| m.manifest_sha1 == sha1) && exe.is_file() && !full {
        return Ok(exe);
    }
    let bytes = net::get_bytes(url, 16 * 1024 * 1024, Some(cancel)).await?;
    {
        use sha1::{Digest, Sha1};
        if format!("{:x}", Sha1::digest(&bytes)) != sha1 {
            return Err("Описание Java пришло повреждённым. Повтори попытку.".into());
        }
    }
    let manifest: RuntimeManifest = serde_json::from_slice(&bytes).map_err(|_| "Описание Java повреждено.")?;
    let mut items = Vec::new();
    let mut total_bytes = 0;
    let mut executables = Vec::new();
    let mut links = Vec::new();
    for (name, file) in &manifest.files {
        let relative = util::safe_relative(name).ok_or("В описании Java есть недопустимый путь.")?;
        match file.kind.as_str() {
            "directory" => {
                std::fs::create_dir_all(dir.join(&relative)).map_err(|e| format!("Не удалось создать папку Java ({e})."))?;
            }
            "file" => {
                let raw = &file.downloads.as_ref().ok_or("Описание Java неполное.")?.raw;
                total_bytes += raw.size;
                items.push(Item {
                    urls: vec![raw.url.clone()],
                    dest: dir.join(&relative),
                    expect: Expect { sha1: Some(raw.sha1.clone()), size: Some(raw.size), sha256: None },
                    label: name.clone(),
                });
                if file.executable {
                    executables.push(dir.join(&relative));
                }
            }
            // Ссылки (Linux) — после загрузки файлов; на Windows их в манифесте нет.
            "link" if cfg!(unix) => {
                if let Some(target) = file.target.as_deref() {
                    links.push((relative, name.clone(), target.to_string()));
                }
            }
            _ => {}
        }
    }
    let count = items.len();
    let report2 = report.clone();
    net::download_all(items, 12, cancel, Arc::new(move |done, total, bytes, _| {
        report2.step(Phase::Java, done as u64, total as u64, bytes, total_bytes);
    }))
    .await?;
    for path in &executables {
        crate::platform::java::mark_executable(path).map_err(|e| format!("Не удалось сделать Java исполняемой ({e}). Нажми «Починить»."))?;
    }
    for (relative, name, target) in &links {
        crate::platform::java::make_link(&dir, relative, name, target)?;
    }
    if !exe.is_file() {
        return Err("Java установилась не полностью. Нажми «Починить».".into());
    }
    util::write_json(&marker_path, &Marker { manifest_sha1: sha1, files: count })?;
    Ok(exe)
}

/// Удаляет Java компонента (действие краш-доктора «Переустановить Java»).
pub fn remove(root: &Path, component: &str) -> Res<()> {
    if !valid_component(component) {
        return Err("Неизвестная версия Java.".into());
    }
    let dir = java_dir(root, component);
    if util::real_dir(&dir) {
        std::fs::remove_dir_all(&dir).map_err(|e| format!("Не удалось удалить Java ({e}). Закрой игру и повтори."))?;
    }
    Ok(())
}

/// Мажорная версия Java по файлу `release` или по пути (для своей Java игрока).
pub fn major_of(java: &Path) -> Option<u32> {
    let home = java.parent()?.parent()?;
    let text = std::fs::read_to_string(home.join("release")).ok()?;
    let version = text.lines().find_map(|l| l.strip_prefix("JAVA_VERSION=\""))?;
    let mut parts = version.trim_end_matches('"').split(['.', '_', '-', '+']);
    let first: u32 = parts.next()?.parse().ok()?;
    if first == 1 { parts.next()?.parse().ok() } else { Some(first) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::version::JavaVersion;

    #[test]
    fn picks_component() {
        let mut r = Resolved::default();
        assert_eq!(component_for(&r), ("jre-legacy".into(), 8));
        r.java = JavaVersion { component: Some("java-runtime-delta".into()), major_version: Some(21) };
        assert_eq!(component_for(&r), ("java-runtime-delta".into(), 21));
        r.java = JavaVersion { component: None, major_version: Some(25) };
        assert_eq!(component_for(&r).0, "java-runtime-epsilon");
        assert!(!valid_component("../x"));
    }

    #[test]
    fn reads_release_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("bin")).unwrap();
        std::fs::write(dir.path().join("release"), "IMPLEMENTOR=\"x\"\nJAVA_VERSION=\"1.8.0_51\"\n").unwrap();
        assert_eq!(major_of(&dir.path().join("bin").join("javaw.exe")), Some(8));
        std::fs::write(dir.path().join("release"), "JAVA_VERSION=\"21.0.3\"\n").unwrap();
        assert_eq!(major_of(&dir.path().join("bin").join("javaw.exe")), Some(21));
    }
}
