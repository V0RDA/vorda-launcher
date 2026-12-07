//! Проверка: диагностика без запуска и пробный запуск.
//!
//! Диагностика = готовая проверка совместимости (`library::verify_pack` → content.rs: зависимости, версии,
//! загрузчик, Java, дубли, несовместимости) + то, что важно именно для выпуска: лицензии для площадок, OptiFine,
//! тяжёлые файлы, выключенные моды, пропущенные файлы описи.
//!
//! Пробный запуск. Для автора — обычный запуск игры из лаунчера; после закрытия Студия читает журнал
//! (`logs/latest.log`) и отчёт о вылете (`.vorda/last-crash.json`) и записывает итог: дошла ли игра до главного
//! меню, за сколько, на какой версии лаунчера и для какого состава сборки (отпечаток). Признак меню — тот же, что
//! у game.rs и теста 400 сборок: «Sound engine started» (Forge 1.7–1.12: «successfully loaded N mods»).
//! «Проверено VORDA» этим НЕ выдаётся: значок даёт только стенд команды (`verified.json`, см. записку).
use super::inventory::Inventory;
use crate::content::Issue;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// fatal | warning | info
    pub severity: String,
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub mods: Vec<String>,
    /// Что предложить в интерфейсе: mods (вкладка «Моды»), export (таблица прав), none.
    pub action: String,
}

const BIG_MOD: u64 = 64 * 1024 * 1024;

fn title_of(kind: &str) -> &'static str {
    match kind {
        "missing-dependency" => "Не хватает мода",
        "breaks" => "Моды несовместимы",
        "conflict" => "Моды плохо работают вместе",
        "duplicate" => "Один мод лежит дважды",
        "wrong-loader" => "Мод для другого загрузчика",
        "minecraft-version" | "java-version" => "Не та версия",
        "unknown-version" => "Версию проверить не удалось",
        "no-metadata" => "Файлы без описания",
        _ => "Совместимость",
    }
}

/// Замечания проверки совместимости → строки диагностики.
pub fn from_issues(issues: &[Issue]) -> Vec<Finding> {
    issues
        .iter()
        .map(|i| Finding { severity: i.severity.clone(), kind: i.kind.clone(), title: title_of(&i.kind).into(), detail: i.detail.clone(), mods: i.mods.clone(), action: if i.severity == "info" { "none" } else { "mods" }.into() })
        .collect()
}

/// Замечания выпуска: OptiFine, тяжёлые моды, лицензии, пропущенное в описи, выключенные моды.
pub fn release_findings(dir: &Path, inv: &Inventory, disabled: usize) -> Vec<Finding> {
    let mut out = Vec::new();
    let f = |severity: &str, kind: &str, title: &str, detail: String, mods: Vec<String>, action: &str| Finding { severity: severity.into(), kind: kind.into(), title: title.into(), detail, mods, action: action.into() };
    let optifine: Vec<String> = inv.mods.iter().filter(|m| super::export::is_optifine(&m.file)).map(|m| m.file.clone()).collect();
    if !optifine.is_empty() {
        out.push(f("warning", "optifine", "OptiFine нельзя раздавать", "Автор OptiFine запрещает выкладывать его в сборках. Для выпуска замени на Sodium/Embeddium и Iris/Oculus — или игроки поставят его сами.".into(), optifine, "mods"));
    }
    let big: Vec<String> = inv.mods.iter().filter(|m| m.size > BIG_MOD).map(|m| format!("{} — {} МБ", m.name, m.size / 1024 / 1024)).collect();
    if !big.is_empty() {
        out.push(f("info", "big", "Тяжёлые моды", "Игроки будут дольше скачивать сборку. Проверь, все ли нужны.".into(), big, "mods"));
    }
    let (mut closed, mut unknown, mut cf_only) = (Vec::new(), Vec::new(), Vec::new());
    for m in &inv.mods {
        if super::inventory::ours(&m.file) || super::export::is_optifine(&m.file) {
            continue;
        }
        match super::license::classify(super::license::read(&dir.join("mods").join(&m.file)).as_deref()) {
            super::license::Class::Closed if curseforge_only(m) => cf_only.push(m.name.clone()),
            super::license::Class::Closed => closed.push(m.name.clone()),
            super::license::Class::Unknown => unknown.push(m.name.clone()),
            super::license::Class::Open => {}
        }
    }
    if !cf_only.is_empty() {
        out.push(f("warning", "curseforge-only", "На Modrinth эту сборку не выпустить", "Эти моды есть только на CurseForge, а лицензия запрещает класть их в архив. Выпускай для CurseForge — там они пойдут ссылками. Для Modrinth их пришлось бы убрать или заменить.".into(), cf_only, "export"));
    }
    if !closed.is_empty() {
        out.push(f("info", "license-closed", "Моды с закрытой лицензией", "Для Modrinth и CurseForge они пойдут только ссылкой на площадку. Если файла там нет — выпустить его внутри архива нельзя. Подробно — в «Экспорт».".into(), closed, "export"));
    }
    if !unknown.is_empty() {
        out.push(f("info", "license-unknown", "У модов не указана лицензия", "Пока файл есть на Modrinth/CurseForge — это не мешает. Если нет — нужен ответ автора мода.".into(), unknown, "export"));
    }
    if disabled > 0 {
        out.push(f("info", "disabled", "Выключенные моды в выпуск не идут", format!("Выключено модов: {disabled}. Если они нужны — включи."), vec![], "mods"));
    }
    if !inv.skipped.is_empty() {
        out.push(f("info", "skipped", "Не все файлы попадут в выпуск", "Слишком большие, ссылки на другие папки или нечитаемые.".into(), inv.skipped.iter().take(20).cloned().collect(), "none"));
    }
    out
}

/// Моды, которых заведомо нет на Modrinth: FTB (Quests, Library, Teams, Chunks, Ultimine…) выкладывает их только на
/// CurseForge, лицензия закрытая. Проверено на двух сборках 07.12 (docs/reports/studio-test, пункт 9).
pub fn curseforge_only(m: &super::inventory::ModEntry) -> bool {
    let id = m.mod_id.as_deref().unwrap_or("").to_ascii_lowercase();
    let file = m.file.to_ascii_lowercase();
    id.starts_with("ftb") || file.starts_with("ftb-") || file.starts_with("ftb_")
}

pub fn verdict(findings: &[Finding]) -> &'static str {
    if findings.iter().any(|f| f.severity == "fatal") {
        "fatal"
    } else if findings.iter().any(|f| f.severity == "warning") {
        "warning"
    } else {
        "ok"
    }
}

// ---------------------------------------------------------------------------------------------
// Пробный запуск
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Trial {
    pub at: String,
    pub launcher: String,
    pub fingerprint: String,
    /// author — запуск автора на его ПК; bench — стенд команды (Mesa, путь теста 400 сборок).
    pub kind: String,
    pub reached_menu: bool,
    pub seconds_to_menu: Option<u64>,
    pub crashed: bool,
    pub crash_title: Option<String>,
    pub mods: usize,
    /// Видеокарта/OpenGL из журнала («GL info», «Backend library») — чтобы было понятно, на чём проверяли.
    pub renderer: Option<String>,
}

/// Время строки журнала Minecraft `[12:34:56]` или `[12:34:56.789]` в секундах от полуночи.
fn line_time(line: &str) -> Option<u64> {
    let start = line.find('[')? + 1;
    let t = line.get(start..start + 8)?;
    let mut p = t.split(':');
    let (h, m, s) = (p.next()?.parse::<u64>().ok()?, p.next()?.parse::<u64>().ok()?, p.next()?.parse::<u64>().ok()?);
    (h < 24 && m < 60 && s < 61).then_some(h * 3600 + m * 60 + s)
}

pub fn menu_line(line: &str) -> bool {
    line.contains("Sound engine started") || line.contains("successfully loaded") && line.contains("mods")
}

#[derive(Debug, Default, PartialEq)]
pub struct LogFacts {
    pub reached_menu: bool,
    pub seconds_to_menu: Option<u64>,
    pub renderer: Option<String>,
}

/// Разбор журнала игры: дошла ли до меню и за сколько (от первой строки журнала).
pub fn read_log(text: &str) -> LogFacts {
    let mut facts = LogFacts::default();
    let first = text.lines().find_map(line_time);
    for line in text.lines() {
        if facts.renderer.is_none() {
            for key in ["Backend library: ", "OpenGL Renderer: ", "GL_RENDERER: "] {
                if let Some(i) = line.find(key) {
                    facts.renderer = Some(line[i + key.len()..].trim().chars().take(120).collect());
                }
            }
        }
        if !facts.reached_menu && menu_line(line) {
            facts.reached_menu = true;
            if let (Some(a), Some(b)) = (first, line_time(line)) {
                facts.seconds_to_menu = Some(if b >= a { b - a } else { b + 86_400 - a });
            }
        }
    }
    facts
}

/// Итог пробного запуска по файлам сборки после закрытия игры. `since_ms` — когда нажали «Пробный запуск»:
/// журнал и отчёт о вылете старше — не наши.
pub fn trial_from_files(dir: &Path, since_ms: u64, inv: &Inventory, launcher: &str) -> Result<Trial, String> {
    let log = dir.join("logs").join("latest.log");
    let fresh = |p: &Path| std::fs::metadata(p).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).is_some_and(|d| d.as_millis() as u64 + 2_000 >= since_ms);
    if !fresh(&log) {
        return Err("Журнал игры не найден: похоже, игра не запускалась после «Пробного запуска».".into());
    }
    let text = crate::util::read_tail(&log, 8 * 1024 * 1024).unwrap_or_default();
    let facts = read_log(&text);
    let crash_file = dir.join(".vorda").join("last-crash.json");
    let crash: Option<Value> = if fresh(&crash_file) { crate::util::read_json(&crash_file, 4 * 1024 * 1024).ok().flatten() } else { None };
    Ok(Trial {
        at: crate::util::iso_now(),
        launcher: launcher.into(),
        fingerprint: inv.fingerprint(),
        kind: "author".into(),
        reached_menu: facts.reached_menu,
        seconds_to_menu: facts.seconds_to_menu,
        crashed: crash.is_some(),
        crash_title: crash.as_ref().and_then(|c| c["title"].as_str()).map(|t| t.chars().take(160).collect()),
        mods: inv.mods.len(),
        renderer: facts.renderer,
    })
}

// ---------------------------------------------------------------------------------------------
// «Проверено VORDA»
// ---------------------------------------------------------------------------------------------

/// Запись стенда команды: кладёт обвязка теста сборок (tools/pack-test) в `.vorda/studio/verified.json`
/// после прогона ЭТОЙ версии на стенде (Mesa, до главного меню, журнал). Позже то же поле приедет из каталога.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Verified {
    pub at: String,
    pub launcher: String,
    pub fingerprint: String,
    pub version: Option<String>,
    /// mesa — программный OpenGL на стенде; позже — реальные видеокарты.
    pub bench: String,
}

/// verified — значок действует для текущего состава; stale — был, но сборку меняли; none — не было.
pub fn badge(verified: Option<&Verified>, fingerprint: &str) -> &'static str {
    match verified {
        Some(v) if v.fingerprint == fingerprint => "verified",
        Some(_) => "stale",
        None => "none",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_menu_and_time() {
        let log = "[10:00:01] [main/INFO]: Loading Minecraft 1.20.1 with Fabric Loader 0.16.9\n[10:00:05] [Render thread/INFO]: Backend library: LWJGL version 3.3.1\n[10:01:49] [Render thread/INFO]: Sound engine started\n";
        let f = read_log(log);
        assert!(f.reached_menu);
        assert_eq!(f.seconds_to_menu, Some(108));
        assert_eq!(f.renderer.as_deref(), Some("LWJGL version 3.3.1"));
        assert!(!read_log("[23:59:50] start\n[00:00:10] crash").reached_menu);
        assert_eq!(read_log("[23:59:50] a\n[00:00:10] Sound engine started").seconds_to_menu, Some(20));
        assert!(menu_line("[FML]: Forge Mod Loader has successfully loaded 112 mods"));
    }

    #[test]
    fn badge_follows_fingerprint() {
        let v = Verified { at: "2026-12-05T10:00:00Z".into(), launcher: "2.0.22".into(), fingerprint: "abc".into(), version: Some("1.2.0".into()), bench: "mesa".into() };
        assert_eq!(badge(Some(&v), "abc"), "verified");
        assert_eq!(badge(Some(&v), "def"), "stale");
        assert_eq!(badge(None, "abc"), "none");
    }

    #[test]
    fn trial_needs_fresh_log() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("logs")).unwrap();
        std::fs::write(dir.path().join("logs/latest.log"), "[10:00:00] x\n[10:00:30] Sound engine started\n").unwrap();
        let inv = Inventory::default();
        let t = trial_from_files(dir.path(), 0, &inv, "2.0.24").unwrap();
        assert!(t.reached_menu && !t.crashed && t.seconds_to_menu == Some(30));
        assert!(trial_from_files(dir.path(), crate::util::time_ms() + 60_000, &inv, "2.0.24").is_err());
    }

    #[test]
    fn ftb_is_curseforge_only() {
        let m = |id: &str, file: &str| super::super::inventory::ModEntry { file: file.into(), name: id.into(), mod_id: Some(id.into()), ..Default::default() };
        assert!(curseforge_only(&m("ftbquests", "ftb-quests-fabric-2001.4.22.jar")));
        assert!(curseforge_only(&m("ftblibrary", "ftb-library-fabric-2001.2.13.jar")));
        assert!(!curseforge_only(&m("jade", "Jade-1.20.1-fabric-11.13.3.jar")));
    }

    #[test]
    fn findings_from_issues_keep_severity() {
        let issues = vec![Issue { severity: "fatal".into(), kind: "missing-dependency".into(), mods: vec!["Mod Menu".into()], detail: "Не хватает мода cloth-config".into() }];
        let f = from_issues(&issues);
        assert_eq!((f[0].title.as_str(), f[0].action.as_str()), ("Не хватает мода", "mods"));
        assert_eq!(verdict(&f), "fatal");
    }
}
