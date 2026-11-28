//! Папки VORDA на каждой ОС.
//!
//! «Профиль» — папка, где по умолчанию лежат игровые данные (сборки, Minecraft, Java) и указатель
//! `game-storage.json` на выбранный диск. На Windows это профиль старого лаунчера (`%APPDATA%\VORDA Launcher Lab`),
//! общий для обоих лаунчеров. На macOS и Linux старого лаунчера не было, папка новая:
//! - macOS: `~/Library/Application Support/VORDA Launcher Lab`;
//! - Linux: `$XDG_DATA_HOME/VORDA Launcher Lab` (обычно `~/.local/share/…`) — игровые данные по XDG
//!   относятся к данным, а не к настройкам (`~/.config`).
//!
//! Настройки и аккаунты нового лаунчера Tauri сам кладёт в `app_data_dir`:
//! `%APPDATA%\ru.playvorda.launcher`, `~/Library/Application Support/ru.playvorda.launcher`,
//! `~/.local/share/ru.playvorda.launcher`.
use super::Os;
use std::ffi::OsString;
use std::path::PathBuf;

pub const PROFILE_NAME: &str = "VORDA Launcher Lab";

/// Папка профиля по переменным окружения (чистая функция — для тестов любой ОС).
pub fn profile_from(os: Os, var: impl Fn(&str) -> Option<OsString>) -> Result<PathBuf, String> {
    let absolute = |value: Option<OsString>| value.map(PathBuf::from).filter(|p| p.is_absolute());
    let base = match os {
        Os::Windows => absolute(var("APPDATA")).ok_or("Нет папки APPDATA")?,
        Os::MacOs => absolute(var("HOME")).ok_or("Нет домашней папки (HOME)")?.join("Library").join("Application Support"),
        Os::Linux => match absolute(var("XDG_DATA_HOME")) {
            Some(data) => data,
            None => absolute(var("HOME")).ok_or("Нет домашней папки (HOME)")?.join(".local").join("share"),
        },
    };
    Ok(base.join(PROFILE_NAME))
}

pub fn profile() -> Result<PathBuf, String> {
    profile_from(super::OS, |name| std::env::var_os(name))
}

/// Домашняя папка пользователя (для списка мест под игровые данные на macOS/Linux).
pub fn home() -> Option<PathBuf> {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |name| pairs.iter().find(|(k, _)| *k == name).map(|(_, v)| OsString::from(v))
    }

    #[test]
    fn profile_per_os() {
        let appdata = std::env::temp_dir();
        let appdata_text = appdata.to_string_lossy().into_owned();
        assert_eq!(profile_from(Os::Windows, env(&[("APPDATA", &appdata_text)])).unwrap(), appdata.join(PROFILE_NAME));
        assert!(profile_from(Os::Windows, env(&[])).is_err());
        // Пути macOS/Linux на Windows не абсолютны — проверяем сборку пути от абсолютного корня этой ОС.
        let home = appdata.join("home");
        let home_text = home.to_string_lossy().into_owned();
        assert_eq!(
            profile_from(Os::MacOs, env(&[("HOME", &home_text)])).unwrap(),
            home.join("Library").join("Application Support").join(PROFILE_NAME)
        );
        assert_eq!(profile_from(Os::Linux, env(&[("HOME", &home_text)])).unwrap(), home.join(".local").join("share").join(PROFILE_NAME));
        let xdg = appdata.join("xdg");
        let xdg_text = xdg.to_string_lossy().into_owned();
        assert_eq!(profile_from(Os::Linux, env(&[("HOME", &home_text), ("XDG_DATA_HOME", &xdg_text)])).unwrap(), xdg.join(PROFILE_NAME));
        // Относительный XDG_DATA_HOME по спецификации игнорируется.
        assert_eq!(
            profile_from(Os::Linux, env(&[("HOME", &home_text), ("XDG_DATA_HOME", "rel")])).unwrap(),
            home.join(".local").join("share").join(PROFILE_NAME)
        );
        assert!(profile_from(Os::MacOs, env(&[("HOME", "relative")])).is_err());
        assert!(Path::new(&profile().unwrap()).ends_with(PROFILE_NAME));
    }
}
