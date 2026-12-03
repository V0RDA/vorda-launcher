//! «Отправить команде» в карточке вылета (29.11, владелец: «стабильность — очень важно»). До этого VORDA 2.0 не
//! присылал команде ни одного отчёта: маршрут `support/crash-report` был в белом списке, но его никто не звал, и в
//! панели («Сбои лаунчера») были видны только вылеты старого лаунчера 1.2.x.
//!
//! Здесь собирается тело запроса в формате сайта (`site/lib/crash-diagnostics.mjs → cleanCrashReport`): причина из
//! разбора ядра, сборка, версии, код выхода и до четырёх файлов (отчёт о краше / hs_err, хвосты `latest.log` и
//! `vorda-launch.log`). Тексты проходят `redact_log` здесь и `redactCrashFile` на сайте. Отправляет интерфейс — только
//! по кнопке игрока.

use std::path::Path;

use serde_json::{json, Value};

use crate::util;

/// Весь запрос — не больше 512 КБ (`account.rs`), поэтому у каждого файла свой потолок.
const CRASH_FILE_MAX: u64 = 180 * 1024;
const LATEST_MAX: u64 = 180 * 1024;
const LAUNCH_MAX: u64 = 60 * 1024;

/// Причина для сайта (его фиксированный список) из id первой находки разбора (`crash::Diagnosis::id`).
pub fn reason_of(id: &str, loader: &str, kind: &str) -> &'static str {
    match id {
        "memory" | "native-memory" | "heap-reserve" => "memory",
        "java-version" => "java-version",
        "missing-dependency" | "missing-library" => "missing-mod",
        "conflict" | "duplicate" | "wrong-loader" | "wrong-minecraft" | "loader-version" | "optifine" | "mixin" | "mod-error" => "mod-conflict",
        "driver" | "opengl" => "graphics",
        "native-crash" => "java-crash",
        _ if kind == "jvm" => "java-crash",
        _ if loader.starts_with("forge") || loader.starts_with("neoforge") => if id.is_empty() { "unknown" } else { "mod-loading" },
        _ => "unknown",
    }
}

/// Случайный UUID v4 (id отчёта на сайте).
fn uuid4() -> Option<String> {
    let mut b = [0u8; 16];
    crate::game_bridge::fill_random(&mut b).ok()?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    Some(format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32]))
}

/// Имя файла, которое сайт примет (`public/shared/crash-files.cjs → filenames`).
pub fn site_name_ok(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    if n == "latest.log" || n == "vorda-launch.log" {
        return true;
    }
    if let Some(rest) = n.strip_prefix("hs_err_pid").and_then(|r| r.strip_suffix(".log")) {
        return !rest.is_empty() && rest.bytes().all(|c| c.is_ascii_digit());
    }
    if let Some(rest) = n.strip_prefix("crash-").and_then(|r| r.strip_suffix(".txt")) {
        for end in ["client", "server", "fml"] {
            if let Some(stamp) = rest.strip_suffix(end) {
                return !stamp.is_empty() && stamp.bytes().all(|c| c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-'));
            }
        }
    }
    false
}

fn text_file(path: &Path, max: u64) -> Option<(String, String)> {
    let name = path.file_name()?.to_string_lossy().to_string();
    if !site_name_ok(&name) || !util::real_file(path) {
        return None;
    }
    let text = util::read_tail(path, max)?;
    let text = crate::redact::redact_log(&text).replace('\u{0}', "");
    (!text.trim().is_empty()).then_some((name, text))
}

/// Свежий файл краша сборки (отчёт `crash-reports/*.txt` или `hs_err_pid*.log`) не старше `since_ms`.
fn crash_file(dir: &Path, since_ms: u64) -> Option<std::path::PathBuf> {
    crate::crash::find_crash(dir, since_ms, 1, false).and_then(|f| f.path).filter(|p| {
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        site_name_ok(&name)
    })
}

/// Тело `POST support/crash-report` по сохранённому разбору (`.vorda/last-crash.json`). `None` — вылета нет.
pub fn payload(dir: &Path, slug: &str, launcher_version: &str) -> Option<Value> {
    let report: Value = util::read_json(&dir.join(".vorda").join("last-crash.json"), 2 * 1024 * 1024).ok().flatten()?;
    let at_ms = report["at"].as_str().and_then(util::ms_from_iso).unwrap_or(0);
    let loader_full = report["loader"].as_str().unwrap_or_default().to_ascii_lowercase();
    let (loader, loader_version) = match loader_full.split_once('-') {
        Some((l, v)) => (l.to_string(), v.to_string()),
        None => (loader_full.clone(), String::new()),
    };
    let top = &report["diagnoses"][0];
    let reason = reason_of(top["id"].as_str().unwrap_or_default(), &loader_full, report["kind"].as_str().unwrap_or_default());

    let mut files: Vec<Value> = Vec::new();
    if let Some((name, text)) = crash_file(dir, at_ms.saturating_sub(10 * 60 * 1000)).and_then(|p| text_file(&p, CRASH_FILE_MAX)) {
        files.push(json!({"name": name, "text": text}));
    }
    for (rel, max) in [("latest.log", LATEST_MAX), ("vorda-launch.log", LAUNCH_MAX)] {
        if let Some((name, text)) = text_file(&dir.join("logs").join(rel), max) {
            files.push(json!({"name": name, "text": text}));
        }
    }
    files.truncate(4);

    let fresh = at_ms > 0 && util::time_ms().saturating_sub(at_ms) < 2 * 86_400_000;
    let explain = top["explain"].as_str().unwrap_or_default();
    let title = report["title"].as_str().unwrap_or("Игра вылетела");
    let message: String = format!("{title}. {explain}").chars().take(1400).collect();
    let pack: String = report["name"].as_str().unwrap_or(slug).chars().take(90).collect();
    let pack_id = slug.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) && !slug.is_empty() && slug.len() <= 64;
    Some(json!({
        "id": uuid4()?,
        "kind": "game",
        "reason": reason,
        "pack": pack,
        "packId": if pack_id { slug } else { "" },
        "minecraft": report["minecraft"].as_str().unwrap_or_default(),
        "loader": loader,
        "loaderVersion": loader_version,
        "modCount": crate::library::count_mods(dir),
        "launcherVersion": launcher_version,
        "exitCode": report["code"].as_i64().filter(|c| c.unsigned_abs() <= 0xffff_ffff),
        "occurredAt": if fresh { report["at"].clone() } else { Value::Null },
        "message": message,
        "files": files,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reasons_match_the_site_list() {
        assert_eq!(reason_of("memory", "", "crash"), "memory");
        assert_eq!(reason_of("mixin", "fabric-0.16", "crash"), "mod-conflict");
        assert_eq!(reason_of("missing-dependency", "", "crash"), "missing-mod");
        assert_eq!(reason_of("opengl", "", "crash"), "graphics");
        assert_eq!(reason_of("", "", "jvm"), "java-crash");
        assert_eq!(reason_of("something", "forge-47.4.0", "crash"), "mod-loading");
        assert_eq!(reason_of("", "fabric-0.16", "log"), "unknown");
    }

    #[test]
    fn only_names_the_site_accepts() {
        for ok in ["latest.log", "vorda-launch.log", "hs_err_pid1234.log", "crash-2026-11-29_18.00.01-client.txt", "crash-2026-11-29_18.00.01-fml.txt"] {
            assert!(site_name_ok(ok), "{ok}");
        }
        for bad in ["debug.log", "hs_err_pid.log", "crash-..txt", "crash-x-client.txt", "../latest.log"] {
            assert!(!site_name_ok(bad), "{bad}");
        }
    }

    #[test]
    fn payload_from_saved_crash() {
        let d = std::env::temp_dir().join(format!("vorda-crash-send-{}", util::time_ms()));
        std::fs::create_dir_all(d.join(".vorda")).unwrap();
        std::fs::create_dir_all(d.join("logs")).unwrap();
        std::fs::create_dir_all(d.join("crash-reports")).unwrap();
        std::fs::write(d.join("crash-reports/crash-2026-11-29_18.00.01-client.txt"), "---- Minecraft Crash Report ----\nboom").unwrap();
        std::fs::write(d.join("logs/latest.log"), "[main/INFO] hello").unwrap();
        let report = json!({"name": "Моя сборка", "kind": "crash", "code": -1, "title": "Мод сломал игру", "at": util::iso_now(),
            "minecraft": "1.20.1", "loader": "forge-47.4.0", "diagnoses": [{"id": "mixin", "explain": "Мод X"}]});
        std::fs::write(d.join(".vorda/last-crash.json"), report.to_string()).unwrap();
        let p = payload(&d, "my-pack", "2.0.3").unwrap();
        assert_eq!(p["reason"], "mod-conflict");
        assert_eq!(p["loader"], "forge");
        assert_eq!(p["loaderVersion"], "47.4.0");
        assert_eq!(p["packId"], "my-pack");
        assert_eq!(p["id"].as_str().unwrap().len(), 36);
        let names: Vec<&str> = p["files"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect();
        assert_eq!(names, vec!["crash-2026-11-29_18.00.01-client.txt", "latest.log"]);
        assert!(payload(&d.join("nope"), "x", "2.0.3").is_none());
        let _ = std::fs::remove_dir_all(&d);
    }
}
