//! Платформенные части ядра: Windows и Linux (macOS пока не поддерживается: ветки `Os::MacOs` — только
//! чтобы таблицы были полными, нативного кода под него нет).
//!
//! Правило: всё, что зависит от ОС, живёт здесь, а файлы ядра только вызывают `crate::platform::…`.
//! Чистые функции принимают ОС и архитектуру параметром, поэтому их тесты на Windows покрывают и Linux.
pub mod java;
pub mod paths;
pub mod process;
pub mod webview;

#[cfg(any(not(windows), test))]
pub mod secrets;
// sysinfo нужен и в обычной сборке под Windows: выбор видеокарты для игры (L12, game.rs/system.rs).
pub mod sysinfo;
#[cfg(any(not(windows), test))]
pub mod gl;
pub mod clipboard;
#[cfg(any(not(windows), test))]
pub mod mounts;
#[cfg(not(windows))]
pub mod disks;
#[cfg(not(windows))]
pub mod open;

/// Семейство ОС (так же, как его называет Mojang в правилах профиля версии).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    Windows,
    MacOs,
    Linux,
}

/// Архитектура процессора, под которую собран лаунчер.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arch {
    X86,
    X86_64,
    Arm64,
}

pub const OS: Os = if cfg!(windows) {
    Os::Windows
} else if cfg!(target_os = "macos") {
    Os::MacOs
} else {
    Os::Linux
};

pub const ARCH: Arch = if cfg!(target_arch = "aarch64") {
    Arch::Arm64
} else if cfg!(target_pointer_width = "64") {
    Arch::X86_64
} else {
    Arch::X86
};

impl Os {
    /// Имя ОС в правилах (`rules[].os.name`) и ключ `natives` профиля версии Mojang.
    pub const fn mojang(self) -> &'static str {
        match self {
            Os::Windows => "windows",
            Os::MacOs => "osx",
            Os::Linux => "linux",
        }
    }

    /// Разделитель classpath для `java -cp`.
    pub const fn classpath_separator(self) -> &'static str {
        match self {
            Os::Windows => ";",
            Os::MacOs | Os::Linux => ":",
        }
    }

    /// Как игроку называть файловый менеджер.
    pub const fn file_manager(self) -> &'static str {
        match self {
            Os::Windows => "Проводник",
            Os::MacOs => "Finder",
            Os::Linux => "файловый менеджер",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Os::Windows => "Windows",
            Os::MacOs => "macOS",
            Os::Linux => "Linux",
        }
    }
}

impl Arch {
    /// Подходит ли правило с `os.arch` (Mojang пишет `x86` для 32 бит, редко `x86_64`/`arm64`/`aarch64`).
    pub fn matches_rule(self, rule: &str) -> bool {
        match self {
            Arch::X86 => rule == "x86",
            Arch::X86_64 => matches!(rule, "x86_64" | "amd64"),
            Arch::Arm64 => matches!(rule, "arm64" | "aarch64"),
        }
    }

    /// Подстановка `${arch}` в ключе `natives` («natives-windows-${arch}» → 64/32).
    pub const fn natives_bits(self) -> &'static str {
        match self {
            Arch::X86 => "32",
            Arch::X86_64 | Arch::Arm64 => "64",
        }
    }
}

/// Классификатор нативной библиотеки для ОС из словаря `natives` профиля версии.
pub fn native_classifier(natives: &std::collections::BTreeMap<String, String>, os: Os, arch: Arch) -> Option<String> {
    let template = natives.get(os.mojang())?;
    Some(template.replace("${arch}", arch.natives_bits()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn mojang_names_and_separators() {
        assert_eq!(Os::Windows.mojang(), "windows");
        assert_eq!(Os::MacOs.mojang(), "osx");
        assert_eq!(Os::Linux.mojang(), "linux");
        assert_eq!(Os::Windows.classpath_separator(), ";");
        assert_eq!(Os::MacOs.classpath_separator(), ":");
        assert_eq!(Os::Linux.classpath_separator(), ":");
        let here = if cfg!(windows) { Os::Windows } else if cfg!(target_os = "macos") { Os::MacOs } else { Os::Linux };
        assert_eq!(OS, here, "OS совпадает с системой, на которой собрано ядро (CI — Windows и Linux)");
    }

    #[test]
    fn arch_rules() {
        assert!(Arch::X86_64.matches_rule("x86_64"));
        assert!(!Arch::X86_64.matches_rule("x86"));
        assert!(Arch::X86.matches_rule("x86"));
        assert!(Arch::Arm64.matches_rule("arm64"));
        assert!(!Arch::Arm64.matches_rule("x86"));
    }

    #[test]
    fn natives_per_os() {
        let natives = BTreeMap::from([
            ("windows".to_string(), "natives-windows-${arch}".to_string()),
            ("osx".to_string(), "natives-osx".to_string()),
            ("linux".to_string(), "natives-linux".to_string()),
        ]);
        assert_eq!(native_classifier(&natives, Os::Windows, Arch::X86_64).as_deref(), Some("natives-windows-64"));
        assert_eq!(native_classifier(&natives, Os::Windows, Arch::X86).as_deref(), Some("natives-windows-32"));
        assert_eq!(native_classifier(&natives, Os::MacOs, Arch::Arm64).as_deref(), Some("natives-osx"));
        assert_eq!(native_classifier(&natives, Os::Linux, Arch::X86_64).as_deref(), Some("natives-linux"));
        let only_windows = BTreeMap::from([("windows".to_string(), "natives-windows".to_string())]);
        assert_eq!(native_classifier(&only_windows, Os::Linux, Arch::X86_64), None);
    }
}
