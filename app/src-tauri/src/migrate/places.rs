//! Где другие лаунчеры хранят сборки — по умолчанию на Windows и Linux (Flatpak и портативные — тоже).
//! Чистая функция от ОС и переменных окружения (как `platform::paths`), поэтому тесты на Windows
//! проверяют и пути Linux. macOS пока не поддерживается лаунчером — список для неё пустой.
use super::Brand;
use crate::platform::Os;
use std::ffi::OsString;
use std::path::PathBuf;

/// (лаунчер, корень его данных). Порядок важен: при совпадении папок остаётся первый.
pub fn candidates(os: Os, var: impl Fn(&str) -> Option<OsString>) -> Vec<(Brand, PathBuf)> {
    let abs = |name: &str| var(name).map(PathBuf::from).filter(|p| p.is_absolute());
    let mut out: Vec<(Brand, PathBuf)> = Vec::new();
    match os {
        Os::Windows => {
            let (Some(appdata), Some(home)) = (abs("APPDATA"), abs("USERPROFILE")) else { return out };
            let local = abs("LOCALAPPDATA").unwrap_or_else(|| home.join("AppData").join("Local"));
            for (brand, name) in [
                (Brand::Prism, "PrismLauncher"),
                (Brand::ElyPrism, "ElyPrismLauncher"),
                (Brand::Fjord, "FjordLauncher"),
                (Brand::PollyMc, "PollyMC"),
                (Brand::PolyMc, "PolyMC"),
            ] {
                out.push((brand, appdata.join(name)));
            }
            // Портативные: установщик Prism кладёт программу в %LOCALAPPDATA%\Programs, портативную — куда угодно;
            // MultiMC вообще только портативный.
            out.push((Brand::Prism, local.join("Programs").join("PrismLauncher")));
            out.push((Brand::ElyPrism, local.join("Programs").join("ElyPrismLauncher")));
            out.push((Brand::Prism, home.join("scoop").join("persist").join("prismlauncher")));
            out.push((Brand::MultiMc, home.join("scoop").join("persist").join("multimc")));
            for place in ["", "Desktop", "Downloads", "Documents", "Games"] {
                let base = if place.is_empty() { home.clone() } else { home.join(place) };
                for name in ["MultiMC", "PrismLauncher", "UltimMC"] {
                    let brand = if name == "PrismLauncher" { Brand::Prism } else { Brand::MultiMc };
                    out.push((brand, base.join(name)));
                }
            }
            for drive in ["C:\\", "D:\\"] {
                out.push((Brand::MultiMc, PathBuf::from(drive).join("MultiMC")));
                out.push((Brand::Prism, PathBuf::from(drive).join("PrismLauncher")));
            }
            out.push((Brand::AtLauncher, appdata.join("ATLauncher")));
            out.push((Brand::AtLauncher, home.join("ATLauncher")));
            out.push((Brand::GdLauncher, appdata.join("gdlauncher_carbon").join("data")));
            out.push((Brand::GdLauncher, appdata.join("gdlauncher_next")));
            out.push((Brand::Modrinth, appdata.join("ModrinthApp")));
            out.push((Brand::Modrinth, appdata.join("com.modrinth.theseus")));
            out.push((Brand::CurseForge, home.join("curseforge").join("minecraft").join("Instances")));
            out.push((Brand::CurseForge, home.join("Documents").join("Curse").join("Minecraft").join("Instances")));
            out.push((Brand::Official, appdata.join(".minecraft")));
        }
        Os::Linux => {
            let Some(home) = abs("HOME") else { return out };
            let data = abs("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local").join("share"));
            let config = abs("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
            let flatpak = |id: &str, rest: &str| home.join(".var").join("app").join(id).join(rest);
            for (brand, name) in [
                (Brand::Prism, "PrismLauncher"),
                (Brand::ElyPrism, "ElyPrismLauncher"),
                (Brand::Fjord, "FjordLauncher"),
                (Brand::PollyMc, "PollyMC"),
                (Brand::PolyMc, "PolyMC"),
                (Brand::MultiMc, "multimc"),
            ] {
                out.push((brand, data.join(name)));
            }
            out.push((Brand::Prism, flatpak("org.prismlauncher.PrismLauncher", "data/PrismLauncher")));
            out.push((Brand::PolyMc, flatpak("org.polymc.PolyMC", "data/PolyMC")));
            out.push((Brand::PollyMc, flatpak("org.fn2006.PollyMC", "data/PollyMC")));
            out.push((Brand::MultiMc, home.join("MultiMC")));
            out.push((Brand::MultiMc, home.join(".multimc")));
            out.push((Brand::AtLauncher, data.join("atlauncher")));
            out.push((Brand::AtLauncher, flatpak("com.atlauncher.ATLauncher", "data/atlauncher")));
            out.push((Brand::AtLauncher, home.join("ATLauncher")));
            out.push((Brand::GdLauncher, data.join("gdlauncher_carbon").join("data")));
            out.push((Brand::GdLauncher, config.join("gdlauncher_carbon").join("data")));
            out.push((Brand::GdLauncher, config.join("gdlauncher_next")));
            out.push((Brand::Modrinth, data.join("ModrinthApp")));
            out.push((Brand::Modrinth, data.join("com.modrinth.theseus")));
            out.push((Brand::Modrinth, flatpak("com.modrinth.ModrinthApp", "data/ModrinthApp")));
            out.push((Brand::CurseForge, home.join("curseforge").join("minecraft").join("Instances")));
            out.push((Brand::Official, home.join(".minecraft")));
            out.push((Brand::Official, flatpak("com.mojang.Minecraft", ".minecraft")));
        }
        Os::MacOs => {}
    }
    out
}

/// Папки с настройками TLauncher и Legacy Launcher (там `*.properties` с `minecraft.gamedir`).
pub fn tlauncher_configs(os: Os, var: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let abs = |name: &str| var(name).map(PathBuf::from).filter(|p| p.is_absolute());
    let base = match os {
        Os::Windows => abs("APPDATA"),
        Os::Linux => abs("HOME"),
        Os::MacOs => None,
    };
    let Some(base) = base else { return Vec::new() };
    vec![base.join(".tlauncher"), base.join(".tlauncher").join("legacy"), base.join(".legacylauncher"), base.join(".minecraft")]
}
