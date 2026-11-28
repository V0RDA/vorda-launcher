//! Java от Mojang вне Windows: ключ платформы в индексе `all.json`, путь к `java` внутри папки Java,
//! права и ссылки из манифеста Java (на Linux файлы приходят без бита исполнения, часть — ссылками).
//! macOS пока не поддерживается (нужны `jre.bundle`, Rosetta/arm64-LWJGL для Apple Silicon) — ключа для него нет.
use super::{Arch, Os};
use std::path::{Path, PathBuf};

/// Ключ платформы в индексе Java Mojang. `None` — VORDA не берёт Java для этой пары (Linux arm64 — Mojang её
/// не выпускает; macOS — пока не поддерживается).
pub fn index_platform(os: Os, arch: Arch) -> Option<&'static str> {
    Some(match (os, arch) {
        (Os::Windows, Arch::X86) => "windows-x86",
        (Os::Windows, Arch::X86_64) => "windows-x64",
        (Os::Windows, Arch::Arm64) => "windows-arm64",
        (Os::Linux, Arch::X86_64) => "linux",
        (Os::Linux, Arch::X86) => "linux-i386",
        (Os::Linux, Arch::Arm64) | (Os::MacOs, _) => return None,
    })
}

/// Исполняемый файл в папке Java. `console` — Windows-различие `java.exe`/`javaw.exe` (без окна консоли);
/// на Linux одна `java`.
pub fn executable(dir: &Path, os: Os, console: bool) -> PathBuf {
    match os {
        Os::Windows => dir.join("bin").join(if console { "java.exe" } else { "javaw.exe" }),
        Os::MacOs | Os::Linux => dir.join("bin").join("java"),
    }
}

/// Имена файлов, которые игрок может указать как свою Java.
pub fn custom_names(os: Os) -> &'static [&'static str] {
    match os {
        Os::Windows => &["javaw.exe", "java.exe"],
        Os::MacOs | Os::Linux => &["java"],
    }
}

/// Подсказка для поля «своя Java».
pub fn custom_hint(os: Os) -> &'static str {
    match os {
        Os::Windows => "Укажи полный путь к javaw.exe.",
        Os::MacOs | Os::Linux => "Укажи полный путь к java (например, /usr/lib/jvm/…/bin/java).",
    }
}

/// Проверяет цель ссылки из манифеста Java: относительная, без выхода за папку Java.
/// `link` — путь самой ссылки относительно папки Java, `target` — её содержимое.
pub fn safe_link_target(link: &str, target: &str) -> Option<PathBuf> {
    if target.is_empty() || target.starts_with('/') || target.starts_with('\\') || target.contains(':') || target.contains('\0') {
        return None;
    }
    let mut parts: Vec<&str> = link.split('/').filter(|p| !p.is_empty()).collect();
    parts.pop()?; // сама ссылка
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    (!parts.is_empty()).then(|| parts.iter().collect())
}

/// Ставит права на исполнение (файлы манифеста с `"executable": true`). На Windows ничего не делает.
pub fn mark_executable(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(path)?.permissions();
        permissions.set_mode(permissions.mode() | 0o755);
        std::fs::set_permissions(path, permissions)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
    }
}

/// Создаёт символьную ссылку из манифеста Java (`lib/…` → соседний файл). Цель проверяется
/// `safe_link_target`; существующий файл или ссылка на месте заменяются. На Windows ссылок нет.
pub fn make_link(dir: &Path, link: &Path, link_name: &str, target: &str) -> Result<(), String> {
    safe_link_target(link_name, target).ok_or("В описании Java есть недопустимая ссылка.")?;
    let path = dir.join(link);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Не удалось создать папку Java ({e})."))?;
    }
    #[cfg(unix)]
    {
        if std::fs::symlink_metadata(&path).is_ok() {
            if std::fs::read_link(&path).is_ok_and(|t| t == Path::new(target)) {
                return Ok(());
            }
            let _ = std::fs::remove_file(&path);
        }
        std::os::unix::fs::symlink(target, &path).map_err(|e| format!("Не удалось создать ссылку Java ({e})."))
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_keys() {
        assert_eq!(index_platform(Os::Windows, Arch::X86_64), Some("windows-x64"));
        assert_eq!(index_platform(Os::Windows, Arch::X86), Some("windows-x86"));
        assert_eq!(index_platform(Os::Linux, Arch::X86_64), Some("linux"));
        assert_eq!(index_platform(Os::Linux, Arch::X86), Some("linux-i386"));
        assert_eq!(index_platform(Os::Linux, Arch::Arm64), None);
        assert_eq!(index_platform(Os::MacOs, Arch::Arm64), None);
    }

    #[test]
    fn executables() {
        let root = Path::new("java-runtime-delta");
        assert_eq!(executable(root, Os::Windows, false), root.join("bin").join("javaw.exe"));
        assert_eq!(executable(root, Os::Windows, true), root.join("bin").join("java.exe"));
        assert_eq!(executable(root, Os::Linux, false), root.join("bin").join("java"));
        assert_eq!(executable(root, Os::Linux, true), root.join("bin").join("java"));
        assert_eq!(custom_names(Os::Linux), ["java"]);
        assert_eq!(custom_names(Os::Windows), ["javaw.exe", "java.exe"]);
    }

    #[test]
    fn link_targets_stay_inside() {
        assert_eq!(
            safe_link_target("legal/java.base/LICENSE", "../../lib/LICENSE"),
            Some(PathBuf::from_iter(["lib", "LICENSE"]))
        );
        assert_eq!(safe_link_target("bin/java2", "java"), Some(PathBuf::from_iter(["bin", "java"])));
        assert_eq!(safe_link_target("lib/x", "../../../etc/passwd"), None);
        assert_eq!(safe_link_target("x", "/etc/passwd"), None);
        assert_eq!(safe_link_target("x", "C:/Windows"), None);
        assert_eq!(safe_link_target("a/x", ".."), None);
    }
}
