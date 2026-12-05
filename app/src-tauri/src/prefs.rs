//! Настройки лаунчера (BRIDGE §2). Хранятся в `preferences.json` папки приложения.
//! Сохранение принимает частичный патч: ползунок шлёт одно поле, остальное остаётся.
use crate::util::{self, Res};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Preferences {
    pub memory_mode: String,
    pub memory_mb: u32,
    pub java_mode: String,
    pub java_path: String,
    pub jvm_args: String,
    pub game_tuning: String,
    pub minimize_on_launch: bool,
    pub vorda_mod: bool,
    pub auto_russian: bool,
    pub auto_open_world: bool,
    pub link_default: bool,
    pub accent: String,
    pub graphics: String,
    pub motion: String,
    pub window_size: String,
    pub key_hints: bool,
    pub clock: bool,
    pub card_effects: bool,
    pub sounds: bool,
    pub sound_volume: u8,
    pub music: bool,
    pub music_volume: u8,
    pub do_not_disturb: bool,
    pub sleep: bool,
    pub share_activity: bool,
    pub usage_stats: bool,
    pub beta_channel: bool,
    pub onboarding_done: bool,
    pub favorite_themes: Vec<String>,
    pub last_played: String,
    /// Окно игры: "window" (размер ниже) или "fullscreen".
    pub game_window: String,
    pub game_width: u32,
    pub game_height: u32,
    /// FPS-бустер на все сборки (волна 4).
    pub boost: bool,
    /// L12: перед запуском просить Windows запускать javaw.exe на дискретной видеокарте (HKCU, без прав администратора).
    pub discrete_gpu: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            memory_mode: "auto".into(),
            memory_mb: 4096,
            java_mode: "auto".into(),
            java_path: String::new(),
            jvm_args: String::new(),
            game_tuning: "off".into(),
            minimize_on_launch: true,
            vorda_mod: true,
            auto_russian: true,
            auto_open_world: false,
            link_default: true,
            accent: "copper".into(),
            graphics: "auto".into(),
            motion: "system".into(),
            window_size: "1390x930".into(),
            key_hints: false,
            clock: true,
            card_effects: true,
            sounds: true,
            sound_volume: 70,
            music: true,
            music_volume: 40,
            do_not_disturb: false,
            sleep: true,
            share_activity: true,
            // Политика конфиденциальности: обезличенная статистика — «если Пользователь не отключил её в настройках».
            usage_stats: true,
            beta_channel: false,
            onboarding_done: false,
            favorite_themes: Vec::new(),
            last_played: String::new(),
            game_window: "window".into(),
            game_width: 1600,
            game_height: 900,
            boost: false,
            discrete_gpu: true,
        }
    }
}

pub const WINDOW_SIZES: &[&str] = &["1280x720", "1366x768", "1390x930", "1440x900", "1920x1080"];
pub const THEMES: &[&str] = &["rpg", "technology", "survival", "performance", "cozy", "horror", "skyblock", "pokemon", "other"];

fn one_of(value: &str, allowed: &[&str], field: &str) -> Res<()> {
    if allowed.contains(&value) { Ok(()) } else { Err(format!("Недопустимое значение настройки «{field}».")) }
}

/// Проверяет и нормализует настройки. Числа приводятся к диапазону, строки — к списку допустимых.
pub fn validate(mut p: Preferences) -> Res<Preferences> {
    one_of(&p.memory_mode, &["auto", "manual"], "память")?;
    p.memory_mb = (p.memory_mb.clamp(1024, 32768) / 256) * 256;
    one_of(&p.java_mode, &["auto", "custom"], "Java")?;
    p.java_path = p.java_path.trim().to_string();
    if p.java_mode == "custom" {
        let path = Path::new(&p.java_path);
        let name = path.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        if !path.is_absolute() || !matches!(name.as_str(), "javaw.exe" | "java.exe" | "java") {
            return Err(crate::platform::java::custom_hint(crate::platform::OS).into());
        }
        // Java from a network share would run another computer's code (security audit 19.11).
        if !crate::util::local_disk_path(path) {
            return Err("Java должна лежать на диске этого компьютера, не в сетевой папке.".into());
        }
    } else {
        p.java_path.clear();
    }
    if p.jvm_args.chars().count() > 1000 || p.jvm_args.contains(['\n', '\r', '\0']) {
        return Err("Аргументы Java: одна строка до 1000 знаков.".into());
    }
    crate::runtime::validate_jvm_args(&p.jvm_args)?;
    one_of(&p.game_tuning, &["off", "auto", "weak"], "автонастройка")?;
    one_of(&p.accent, &["copper", "patina", "amethyst", "frost"], "акцент")?;
    one_of(&p.graphics, &["auto", "beautiful", "balanced", "lite"], "графика")?;
    one_of(&p.motion, &["system", "full", "reduced"], "движение")?;
    one_of(&p.window_size, WINDOW_SIZES, "размер окна")?;
    one_of(&p.game_window, &["window", "fullscreen"], "окно игры")?;
    p.game_width = p.game_width.clamp(640, 7680);
    p.game_height = p.game_height.clamp(480, 4320);
    p.sound_volume = p.sound_volume.min(100);
    p.music_volume = p.music_volume.min(100);
    p.favorite_themes.retain(|theme| THEMES.contains(&theme.as_str()));
    p.favorite_themes.dedup();
    p.favorite_themes.truncate(6);
    if !p.last_played.is_empty() && !util::valid_slug(&p.last_played) {
        p.last_played.clear();
    }
    Ok(p)
}

pub struct Store {
    path: PathBuf,
    current: Mutex<Option<Preferences>>,
}

impl Store {
    pub fn new(path: PathBuf) -> Self {
        Self { path, current: Mutex::new(None) }
    }

    /// Читает с диска один раз; повреждённый файл не ломает запуск — берутся значения по умолчанию.
    pub fn get(&self) -> Preferences {
        let mut slot = self.current.lock().unwrap_or_else(|e| e.into_inner());
        if slot.is_none() {
            *slot = Some(load(&self.path));
        }
        slot.clone().unwrap_or_default()
    }

    /// Применяет частичный патч (объект с полями Preferences) и сохраняет.
    pub fn patch(&self, patch: &Value) -> Res<Preferences> {
        let Some(fields) = patch.as_object() else { return Err("Настройки должны быть объектом.".into()) };
        let mut slot = self.current.lock().unwrap_or_else(|e| e.into_inner());
        let base = slot.clone().unwrap_or_else(|| load(&self.path));
        let mut merged = serde_json::to_value(&base).map_err(|_| "Не удалось подготовить настройки.")?;
        let known = merged.as_object().map(|o| o.keys().cloned().collect::<Vec<_>>()).unwrap_or_default();
        for (key, value) in fields {
            if !known.contains(key) {
                return Err(format!("Неизвестная настройка «{key}»."));
            }
            merged[key] = value.clone();
        }
        let next: Preferences = serde_json::from_value(merged).map_err(|_| "Неверный тип значения настройки.")?;
        let next = validate(next)?;
        util::write_json(&self.path, &next)?;
        *slot = Some(next.clone());
        Ok(next)
    }

    pub fn reset(&self) -> Res<Preferences> {
        let mut slot = self.current.lock().unwrap_or_else(|e| e.into_inner());
        let fresh = Preferences { onboarding_done: slot.as_ref().is_some_and(|p| p.onboarding_done), ..Preferences::default() };
        util::write_json(&self.path, &fresh)?;
        *slot = Some(fresh.clone());
        Ok(fresh)
    }
}

fn load(path: &Path) -> Preferences {
    util::read_json::<Preferences>(path, 64 * 1024)
        .ok()
        .flatten()
        .and_then(|p| validate(p).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn patch_merges_validates_and_persists() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("p.json"));
        assert_eq!(store.get(), Preferences::default());
        let next = store.patch(&json!({"memoryMb": 6100, "soundVolume": 250, "accent": "patina"})).unwrap();
        assert_eq!(next.memory_mb, 5888);
        assert_eq!(next.sound_volume, 100);
        assert_eq!(next.accent, "patina");
        assert!(store.patch(&json!({"accent": "pink"})).is_err());
        assert!(store.patch(&json!({"nope": 1})).is_err());
        assert!(store.patch(&json!({"memoryMb": "много"})).is_err());
        let reread = Store::new(dir.path().join("p.json"));
        assert_eq!(reread.get().accent, "patina");
    }

    #[test]
    fn broken_file_falls_back_to_defaults() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("p.json"), b"{broken").unwrap();
        assert_eq!(Store::new(dir.path().join("p.json")).get(), Preferences::default());
    }

    #[test]
    fn custom_java_requires_an_absolute_java_exe() {
        let java = if cfg!(windows) { r"C:\Java\bin\javaw.exe" } else { "/usr/lib/jvm/java-21/bin/java" };
        let ok = Preferences { java_mode: "custom".into(), java_path: java.into(), ..Preferences::default() };
        assert!(validate(ok).is_ok());
        let bad = Preferences { java_mode: "custom".into(), java_path: "calc.exe".into(), ..Preferences::default() };
        assert!(validate(bad).is_err());
        let themes = Preferences { favorite_themes: vec!["rpg".into(), "rpg".into(), "evil".into()], ..Preferences::default() };
        assert_eq!(validate(themes).unwrap().favorite_themes, vec!["rpg".to_string()]);
    }
}
