//! «Смотреть друга» (docs/features/watch.md). Видео ядро не трогает: захват, кодирование и WebRTC — в WebView2,
//! сигналинг — сайт. Здесь только то, что нужно игре и лестнице качества:
//! - `config/vorda-watch.json` для VORDA Nexus: чип «Тебя смотрят: N», тосты реакций, скрытие чужих ников.
//!   Пишет только лаунчер, мод читает раз в секунду; поле `until` (now + 6 с) — если лаунчер пропал, чип гаснет сам.
//! - `.vorda/watch-fps.txt` — FPS игры, его пишет Nexus во время показа (правило «не больше 3–5 % FPS»).
//! - «слабый ли ПК»: тогда показ только по запросу и одному зрителю.

use crate::util::{self, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

pub const OVERLAY_FILE: &str = "vorda-watch.json";
pub const FPS_FILE: &str = "watch-fps.txt";
/// Коды реакций — договорённость с Nexus (мод рисует свои иконки: цветных эмодзи шрифт Minecraft не умеет).
pub const REACTIONS: [&str; 6] = ["fire", "lol", "wow", "clap", "heart", "skull"];
const TTL_MS: u64 = 6_000;
const MAX_REACTIONS: usize = 10;
const MAX_VIEWERS: u32 = 5;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Overlay {
    pub slug: String,
    pub viewers: u32,
    #[serde(default)]
    pub hide_names: bool,
    #[serde(default)]
    pub reactions: Vec<Reaction>,
}

#[derive(Debug, Deserialize)]
pub struct Reaction {
    pub id: String,
    pub nick: String,
    pub code: String,
}

/// Ник и id — только печатные символы без кодов форматирования Minecraft (§), с ограничением длины.
fn clean(text: &str, max: usize) -> String {
    text.chars().filter(|c| !c.is_control() && *c != '§' && *c != '\u{202e}').take(max).collect::<String>().trim().to_string()
}

/// Содержимое файла для Nexus; `None` — зрителей нет, файл нужно удалить.
pub fn overlay_json(o: &Overlay, now_ms: u64) -> Option<Value> {
    if o.viewers == 0 {
        return None;
    }
    let reactions: Vec<Value> = o
        .reactions
        .iter()
        .filter(|r| REACTIONS.contains(&r.code.as_str()))
        .filter_map(|r| {
            let (id, nick) = (clean(&r.id, 32), clean(&r.nick, 16));
            (!id.is_empty() && !nick.is_empty()).then(|| json!({"id": id, "nick": nick, "code": r.code}))
        })
        .rev()
        .take(MAX_REACTIONS)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    Some(json!({
        "version": 1,
        "until": util::iso_from_ms(now_ms + TTL_MS),
        "viewers": o.viewers.min(MAX_VIEWERS),
        "hideNames": o.hide_names,
        "reactions": reactions,
    }))
}

/// Записать или удалить `config/vorda-watch.json` в папке сборки.
pub fn write_overlay(dir: &Path, o: &Overlay) -> Res<()> {
    if !util::real_dir(dir) {
        return Err("Папка сборки недоступна.".into());
    }
    let config = dir.join("config");
    let path = config.join(OVERLAY_FILE);
    match overlay_json(o, util::time_ms()) {
        None => {
            let _ = std::fs::remove_file(&path);
            Ok(())
        }
        Some(value) => {
            std::fs::create_dir_all(&config).map_err(|_| "Папка config сборки недоступна.")?;
            if !util::real_dir(&config) {
                return Err("Папка config сборки ссылается на другое место.".into());
            }
            util::write_json(&path, &value)
        }
    }
}

/// FPS игры из `.vorda/watch-fps.txt` (одно число). Старше 5 с или мусор — `None`.
pub fn read_fps(dir: &Path) -> Option<f64> {
    let path = dir.join(".vorda").join(FPS_FILE);
    if !util::real_file(&path) {
        return None;
    }
    let meta = std::fs::metadata(&path).ok()?;
    if meta.len() > 64 || meta.modified().ok()?.elapsed().map_or(true, |age| age.as_millis() > 5_000) {
        return None;
    }
    let fps: f64 = std::fs::read_to_string(&path).ok()?.trim().parse().ok()?;
    (fps.is_finite() && (1.0..=2000.0).contains(&fps)).then_some(fps)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub weak: bool,
    pub ram_mb: Option<u64>,
    pub gpu: Option<String>,
}

/// Видеокарта без аппаратного кодирования видео (программный рендер, «Базовый видеоадаптер»).
pub fn software_gpu(name: &str) -> bool {
    let n = name.to_lowercase();
    n.trim().is_empty() || ["basic render", "basic display", "базовый", "llvmpipe", "swiftshader", "softpipe", "warp"].iter().any(|s| n.contains(s))
}

/// Слабый ПК для показа: слабый по общим правилам ядра (мало ОЗУ, < 4 потоков) или нет аппаратного кодирования.
pub fn device() -> Device {
    let info = crate::system::info();
    Device { weak: info.weak || software_gpu(&info.gpu_name), ram_mb: Some(info.ram_mb), gpu: Some(info.gpu_name).filter(|g| !g.is_empty()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlay(viewers: u32, reactions: Vec<(&str, &str, &str)>) -> Overlay {
        Overlay {
            slug: "pack".into(),
            viewers,
            hide_names: true,
            reactions: reactions.into_iter().map(|(id, nick, code)| Reaction { id: id.into(), nick: nick.into(), code: code.into() }).collect(),
        }
    }

    #[test]
    fn overlay_has_ttl_and_only_known_codes() {
        let v = overlay_json(&overlay(2, vec![("r1", "Vanya", "fire"), ("r2", "Kot", "poop"), ("r3", "§cRed\u{7}", "heart")]), 1_000).unwrap();
        assert_eq!(v["viewers"], 2);
        assert_eq!(v["hideNames"], true);
        assert_eq!(v["until"], util::iso_from_ms(7_000));
        assert_eq!(v["reactions"], json!([{"id": "r1", "nick": "Vanya", "code": "fire"}, {"id": "r3", "nick": "cRed", "code": "heart"}]));
    }

    #[test]
    fn no_viewers_means_no_file_and_limits_hold() {
        assert!(overlay_json(&overlay(0, vec![]), 0).is_none());
        let many: Vec<_> = (0..30).map(|_| ("r", "nick_that_is_way_too_long_for_mc", "clap")).collect();
        let v = overlay_json(&overlay(99, many), 0).unwrap();
        assert_eq!(v["viewers"], MAX_VIEWERS);
        assert_eq!(v["reactions"].as_array().unwrap().len(), MAX_REACTIONS);
        assert_eq!(v["reactions"][0]["nick"].as_str().unwrap().chars().count(), 16);
    }

    #[test]
    fn writes_and_removes_file_and_reads_fresh_fps() {
        let dir = std::env::temp_dir().join(format!("vorda-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        write_overlay(&dir, &overlay(1, vec![("r1", "Vanya", "wow")])).unwrap();
        let path = dir.join("config").join(OVERLAY_FILE);
        assert!(path.exists());
        write_overlay(&dir, &overlay(0, vec![])).unwrap();
        assert!(!path.exists());

        assert_eq!(read_fps(&dir), None);
        std::fs::create_dir_all(dir.join(".vorda")).unwrap();
        std::fs::write(dir.join(".vorda").join(FPS_FILE), "143.5\n").unwrap();
        assert_eq!(read_fps(&dir), Some(143.5));
        std::fs::write(dir.join(".vorda").join(FPS_FILE), "NaN").unwrap();
        assert_eq!(read_fps(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn launcher_may_reach_only_watch_signaling_routes() {
        use crate::account::route_allowed;
        for (m, r) in [("GET", "watch/prefs"), ("PUT", "watch/prefs"), ("GET", "watch/friends"), ("GET", "watch/inbox"), ("POST", "watch/sessions"), ("DELETE", "watch/sessions"), ("GET", "watch/sessions/0b7c-41"), ("DELETE", "watch/sessions/0b7c-41"), ("POST", "watch/sessions/0b7c-41/signal"), ("POST", "watch/sessions/0b7c-41/poll"), ("POST", "watch/sessions/0b7c-41/live"), ("POST", "watch/sessions/0b7c-41/answer")] {
            assert!(route_allowed(m, r), "{m} {r}");
        }
        for (m, r) in [("GET", "watch/sessions/x/poll"), ("POST", "watch/sessions/%2e%2e/signal"), ("POST", "watch/sessions/x/video"), ("GET", "watch"), ("POST", "watch/admin")] {
            assert!(!route_allowed(m, r), "{m} {r}");
        }
    }

    #[test]
    fn minimized_launcher_stays_alive_while_watch_is_allowed() {
        use crate::sleep::{Machine, Reason, State};
        let mut m = Machine::new(true);
        m.minimized = true;
        m.game = true;
        assert_eq!(m.target(false).state, State::Asleep, "без показа — как раньше: приостановка");
        m.keep_awake = true;
        let t = m.target(false);
        assert_eq!((t.state, t.reason), (State::Dozing, Reason::Game), "показ разрешён — только дрёма, WebView работает");
        m.minimized = false;
        assert_eq!(m.target(false).state, State::Awake);
    }

    #[test]
    fn software_gpus_are_weak() {
        assert!(software_gpu("Microsoft Basic Render Driver"));
        assert!(software_gpu("llvmpipe (LLVM 15.0.7, 256 bits)"));
        assert!(software_gpu(""));
        assert!(!software_gpu("NVIDIA GeForce RTX 3060"));
        assert!(!software_gpu("AMD Radeon RX 6600"));
    }
}
