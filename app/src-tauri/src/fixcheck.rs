//! Проверка плана «Исправить с VORDA AI» до показа игроку (dry-run, OWNER 22.11 п. L11).
//!
//! Контракт «предложение = выполнимо»: интерфейс получает план от VORDA AI, отдаёт его сюда, и игрок видит
//! только шаги, которые ядро действительно выполнит. Невыполнимые выкидываются с честной причиной и следующим
//! шагом, а поправимые — исправляются: файл мода ищется по имени, `.disabled`, mod id и «основе» имени
//! (без версии), недостающая библиотека, которую требует журнал игры, но не метаданные модов, — разрешается
//! с объяснением, выключенная библиотека — включается вместо повторной установки.
//!
//! Те же правила использует исполнитель (`packtools::validate_plan`, `run_step`) и кнопка чата
//! «Поставить зависимость» (`maintenance::install_dependency`) — проверка и исполнение не расходятся.
use crate::content::{self, ContentItem};
use crate::packtools::{config_path, edit_config_if, Plan, Step};
use crate::util;
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::Path;

// ---------------------------------------------------------------------------------------------
// id модов: одно написание на всех сторонах (сайт, ядро, журнал)
// ---------------------------------------------------------------------------------------------

/// Каноническое написание modId: нижний регистр, «-» → «_», известные синонимы — к одному id.
/// Журнал Fabric пишет `cloth-config`, Forge — `cloth_config`, старые моды Fabric требуют `fabric`
/// (так раньше назывался Fabric API), Sinytra Connector ставит его как `fabric_api`.
pub fn canon_id(id: &str) -> String {
    let s = id.trim().rsplit(':').next().unwrap_or("").trim().to_ascii_lowercase().replace('-', "_");
    match s.as_str() {
        "fabric" | "fabricapi" | "forgified_fabric_api" => "fabric_api".into(),
        "cloth_config2" | "cloth_config3" | "clothconfig" | "cloth_config_api" => "cloth_config".into(),
        "architectury_api" => "architectury".into(),
        "geckolib3" | "geckolib4" => "geckolib".into(),
        "moonlight_lib" => "moonlight".into(),
        "ftb_library" => "ftblibrary".into(),
        "yet_another_config_lib" | "yet_another_config_lib_v3" => "yacl".into(),
        _ => s,
    }
}

/// Проект Modrinth для недостающей библиотеки: у большинства модов slug = modId с дефисами,
/// но у части популярных библиотек он другой (Forge-версия Fabric API — отдельный проект).
pub fn modrinth_slug(mod_id: &str, loader: &str) -> String {
    let id = canon_id(mod_id);
    let forgeish = matches!(loader, "forge" | "neoforge");
    match id.as_str() {
        "fabric_api" if forgeish => "forgified-fabric-api".into(),
        "fabric_api" => "fabric-api".into(),
        "architectury" => "architectury-api".into(),
        "yacl" => "yacl".into(),
        "ftblibrary" if forgeish => "ftb-library-forge".into(),
        "ftblibrary" => "ftb-library-fabric".into(),
        _ => id.replace('_', "-"),
    }
}

/// Нераскрытый шаблон из примера мода (MDK): такие id объявляют десятки разных модов эпохи 1.12.2,
/// и одинаковый `examplemod` у двух файлов — не дубль, а лень автора (скрин владельца 13: PlayerBosses
/// и GalacticraftTweaker).
pub fn placeholder_id(id: &str) -> bool {
    matches!(
        canon_id(id).as_str(),
        "examplemod" | "example_mod" | "examplemodid" | "modid" | "mod_id" | "yourmodid" | "your_mod_id" | "mymod" | "mymodid" | "tutorialmod" | "templatemod" | "modtemplate" | "testmod" | "example"
    )
}

// ---------------------------------------------------------------------------------------------
// Файл мода: найти по имени, .disabled, mod id или основе имени
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolved {
    Found { file: String, enabled: bool },
    Gone,
    Ambiguous(Vec<String>),
}

/// «playerbosses-1.12.2-1.1.0.jar» → «playerbosses»: буквы до первой цифры, без разделителей.
fn stem(file: &str) -> String {
    let base = file.to_ascii_lowercase();
    let base = base.trim_end_matches(".disabled").trim_end_matches(".jar");
    base.chars().take_while(|c| !c.is_ascii_digit()).filter(|c| c.is_ascii_alphanumeric()).collect()
}

pub fn resolve_in(items: &[ContentItem], wanted: &str, mod_id: Option<&str>) -> Resolved {
    let base = {
        let w = wanted.trim();
        if w.to_ascii_lowercase().ends_with(".disabled") { &w[..w.len() - ".disabled".len()] } else { w }
    };
    let found = |m: &ContentItem| Resolved::Found { file: m.file.clone(), enabled: m.enabled };
    if let Some(m) = items.iter().find(|m| m.file == base).or_else(|| items.iter().find(|m| m.file.eq_ignore_ascii_case(base))) {
        return found(m);
    }
    let pick = |list: Vec<&ContentItem>| match list.len() {
        0 => None,
        1 => Some(found(list[0])),
        _ => Some(Resolved::Ambiguous(list.iter().map(|m| m.file.clone()).collect())),
    };
    if let Some(id) = mod_id.filter(|id| !id.is_empty() && !placeholder_id(id)) {
        let want = canon_id(id);
        if let Some(r) = pick(items.iter().filter(|m| m.mod_id.as_deref().is_some_and(|x| canon_id(x) == want)).collect()) {
            return r;
        }
    }
    let s = stem(base);
    if s.len() >= 4 {
        if let Some(r) = pick(items.iter().filter(|m| stem(&m.file) == s).collect()) {
            return r;
        }
    }
    Resolved::Gone
}

pub fn resolve_file(dir: &Path, wanted: &str, mod_id: Option<&str>) -> Resolved {
    resolve_in(&content::mods_index(dir).unwrap_or_default(), wanted, mod_id)
}

// ---------------------------------------------------------------------------------------------
// Недостающая библиотека: метаданные модов или журнал игры
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DepVerdict {
    /// Её требуют включённые моды сборки (метаданные), а её нет.
    Missing { required_by: Vec<String> },
    /// По метаданным не нужна, но журнал игры прямо называет её недостающей — строка журнала.
    FromLog { evidence: String },
    /// Уже стоит и включена.
    Present { file: String },
    /// Есть, но выключена игроком.
    Disabled { file: String },
    /// Ни моды, ни журнал её не требуют.
    NotNeeded,
}

/// Пакеты классов → modId библиотеки: «NoClassDefFoundError: me/shedaniel/clothconfig2/…» значит Cloth Config.
const PACKAGES: &[(&str, &str)] = &[
    ("me.shedaniel.clothconfig", "cloth_config"),
    ("me.shedaniel.autoconfig", "cloth_config"),
    ("net.fabricmc.fabric.api", "fabric_api"),
    ("dev.architectury", "architectury"),
    ("software.bernie.geckolib", "geckolib"),
    ("top.theillusivec4.curios", "curios"),
    ("net.mehvahdjukaar.moonlight", "moonlight"),
    ("dev.emi.emi", "emi"),
    ("mezz.jei", "jei"),
    ("dev.ftb.mods.ftblibrary", "ftblibrary"),
    ("dev.kosmx.playeranim", "playeranimator"),
    ("com.terraformersmc.modmenu", "modmenu"),
    ("dev.isxander.yacl", "yacl"),
    ("com.teamresourceful.resourcefullib", "resourcefullib"),
    ("org.violetmoon.zeta", "zeta"),
    ("vazkii.patchouli", "patchouli"),
    ("com.tterrag.registrate", "registrate"),
    ("io.github.fabricators_of_create.porting_lib", "porting_lib"),
];

/// Журналы игры для улик: `logs/latest.log` (хвост) и самый свежий `crash-reports/*.txt`.
fn game_logs(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(t) = util::read_tail(&dir.join("logs").join("latest.log"), 2 * 1024 * 1024) {
        out.push(t);
    }
    let newest = std::fs::read_dir(dir.join("crash-reports"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().to_ascii_lowercase().ends_with(".txt"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .max_by_key(|(t, _)| *t);
    if let Some(t) = newest.and_then(|(_, p)| util::read_tail(&p, 512 * 1024)) {
        out.push(t);
    }
    out
}

/// `id` встречается в строке отдельным словом (с «-» или «_»).
fn has_token(line: &str, id: &str) -> bool {
    let variants = [id.to_string(), id.replace('_', "-")];
    variants.iter().any(|v| {
        line.match_indices(v.as_str()).any(|(i, _)| {
            let before = line[..i].chars().next_back();
            let after = line[i + v.len()..].chars().next();
            let edge = |c: Option<char>| c.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'));
            edge(before) && edge(after)
        })
    })
}

/// Строка журнала, которая прямо говорит, что библиотеки `mod_id` не хватает. Чат игроков и
/// предупреждения о необязательных интеграциях (WARN) уликой не считаются (аудит AI №4).
pub fn log_evidence_in(texts: &[String], mod_id: &str) -> Option<String> {
    let id = canon_id(mod_id);
    if id.len() < 2 || content::is_builtin(&id) {
        return None;
    }
    // Синонимы для поиска в тексте: cloth_config ↔ cloth-config ↔ cloth-config2, fabric_api ↔ fabric-api.
    let mut names: Vec<String> = vec![id.clone()];
    match id.as_str() {
        "cloth_config" => names.extend(["cloth_config2".into(), "clothconfig".into()]),
        "fabric_api" => names.push("fabric".into()),
        "architectury" => names.push("architectury_api".into()),
        _ => {}
    }
    let packages: Vec<&str> = PACKAGES.iter().filter(|(_, m)| *m == id).map(|(p, _)| *p).collect();
    const MISSING: &[&str] = &["which is missing", "[missing]", "is missing", "missing mandatory", "missing or unsupported", "missing mods", "not installed", "requires", "mod id: '", "install "];
    for text in texts {
        let lines: Vec<&str> = text.lines().collect();
        for (i, raw) in lines.iter().enumerate() {
            let line = raw.to_ascii_lowercase();
            if line.contains("[chat]") || line.contains("/warn]") || line.contains("<") && line.contains("> ") {
                continue;
            }
            let class_hit = (line.contains("noclassdeffounderror") || line.contains("classnotfoundexception"))
                && packages.iter().any(|p| line.replace('/', ".").contains(p));
            // «fabric» — только в форме «… of mod 'fabric' …» / «(fabric)»: слово само по себе встречается везде.
            let named = names.iter().any(|n| {
                if n == "fabric" { line.contains("'fabric'") || line.contains("(fabric)") } else { has_token(&line, n) }
            });
            // Forge пишет «Mod ID: 'x', Requested by…, Actual version: '[MISSING]'» одной строкой, Fabric —
            // «requires … of mod 'X' (x), which is missing!»; Forge 1.12.2 — «Missing Mods:» и ниже «x : [1.0,)».
            let missing_here = MISSING.iter().any(|m| line.contains(m));
            let missing_block = (i.saturating_sub(6)..i).any(|j| lines[j].to_ascii_lowercase().contains("missing mods:"));
            if class_hit || named && (missing_here || missing_block) {
                return Some(util::clean_text(raw.trim(), 300));
            }
        }
    }
    None
}

pub fn log_evidence(dir: &Path, mod_id: &str) -> Option<String> {
    log_evidence_in(&game_logs(dir), mod_id)
}

pub fn dependency_verdict(dir: &Path, mod_id: &str) -> DepVerdict {
    let want = canon_id(mod_id);
    let items = content::mods_index(dir).unwrap_or_default();
    let provided = content::provided_by_file(dir);
    let provides = |m: &ContentItem| {
        m.mod_id.as_deref().is_some_and(|x| canon_id(x) == want) || provided.get(&m.file).is_some_and(|ids| ids.iter().any(|x| canon_id(x) == want))
    };
    if let Some(m) = items.iter().find(|m| m.enabled && provides(m)) {
        return DepVerdict::Present { file: m.file.clone() };
    }
    if let Some(m) = items.iter().find(|m| !m.enabled && provides(m)) {
        return DepVerdict::Disabled { file: m.file.clone() };
    }
    if let Ok(report) = content::check(dir) {
        if let Some(miss) = report.missing.iter().find(|m| canon_id(&m.mod_id) == want) {
            return DepVerdict::Missing { required_by: miss.required_by.clone() };
        }
    }
    match log_evidence(dir, &want) {
        Some(evidence) => DepVerdict::FromLog { evidence },
        None => DepVerdict::NotNeeded,
    }
}

/// Можно ли VORDA AI ставить этот мод: только недостающее сборке (по модам или прямо по журналу) —
/// не любой проект Modrinth (аудит AI, A1). Уже стоящий или выключенный — тоже «да»: исполнитель
/// не поставит второй раз, а включит выключенный.
pub fn dependency_allowed(dir: &Path, mod_id: &str) -> Result<DepVerdict, String> {
    match dependency_verdict(dir, mod_id) {
        DepVerdict::NotNeeded => Err(format!(
            "VORDA AI ставит только то, чего не хватает модам сборки, а «{mod_id}» ни одному моду не нужен и в журнале игры его нет. Если он нужен тебе — добавь его сам: «Содержимое» → «Добавить мод»."
        )),
        v => Ok(v),
    }
}

// ---------------------------------------------------------------------------------------------
// Проверка плана целиком
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepCheck {
    /// Номер шага в присланном плане.
    pub index: usize,
    /// Шаг выполним (возможно, исправленным).
    pub ok: bool,
    /// Что выполнит ядро: исходный или исправленный шаг; `None` — шаг выброшен.
    pub step: Option<Step>,
    /// Шаг изменён (другое имя файла, «включить» вместо «поставить»).
    pub changed: bool,
    /// Почему изменён или выброшен — по-русски, для игрока.
    pub note: String,
    /// Что делать дальше, если шаг выброшен.
    pub next: String,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanCheck {
    pub steps: Vec<StepCheck>,
    /// Сколько шагов выполнимо.
    pub runnable: usize,
}

fn keep(index: usize, step: Step, note: impl Into<String>) -> StepCheck {
    StepCheck { index, ok: true, step: Some(step), changed: false, note: note.into(), next: String::new() }
}
fn fixed(index: usize, step: Step, note: impl Into<String>) -> StepCheck {
    StepCheck { index, ok: true, step: Some(step), changed: true, note: note.into(), next: String::new() }
}
fn reject(index: usize, note: impl Into<String>, next: impl Into<String>) -> StepCheck {
    StepCheck { index, ok: false, step: None, changed: false, note: note.into(), next: next.into() }
}

/// Включённые моды, которые перестанут работать без файла `file` (никто другой не даёт нужный id).
fn dependents_of(dir: &Path, items: &[ContentItem], file: &str) -> Vec<String> {
    let provided = content::provided_by_file(dir);
    let gone: BTreeSet<String> = provided.get(file).into_iter().flatten().map(|x| canon_id(x)).collect();
    if gone.is_empty() {
        return Vec::new();
    }
    let others: BTreeSet<String> = items
        .iter()
        .filter(|m| m.enabled && m.file != file)
        .flat_map(|m| provided.get(&m.file).into_iter().flatten().map(|x| canon_id(x)).chain(m.mod_id.as_deref().map(canon_id)))
        .collect();
    items
        .iter()
        .filter(|m| m.enabled && m.file != file)
        .filter(|m| m.depends.iter().map(|d| canon_id(d)).any(|d| gone.contains(&d) && !others.contains(&d)))
        .map(|m| m.name.clone())
        .collect()
}

fn names(list: &[String]) -> String {
    match list.len() {
        0 => String::new(),
        1 => list[0].clone(),
        n if n <= 4 => format!("{} и {}", list[..n - 1].join(", "), list[n - 1]),
        n => format!("{} и ещё {}", list[..3].join(", "), n - 3),
    }
}

/// Проверяет каждый шаг плана на этой сборке, ничего не меняя.
pub fn check_plan(dir: &Path, plan: &Plan) -> PlanCheck {
    let items = content::mods_index(dir).unwrap_or_default();
    let mut out = PlanCheck::default();
    let mut touched: BTreeSet<String> = BTreeSet::new();
    let mut adding: BTreeSet<String> = BTreeSet::new();
    for (index, step) in plan.steps.iter().enumerate() {
        let check = check_step(dir, &items, index, step);
        // Один файл — один шаг: второй шаг с тем же файлом (удалить и выключить) не выполнится.
        let check = match check.step.as_ref().and_then(step_file) {
            Some(f) if !touched.insert(f.to_ascii_lowercase()) => reject(index, format!("{f} уже есть в плане выше — второй шаг с ним не нужен."), ""),
            _ => check,
        };
        let check = match check.step.as_ref() {
            Some(Step::AddDependency { mod_id: Some(m), .. }) if !adding.insert(canon_id(m)) => reject(index, format!("{m} уже ставится шагом выше."), ""),
            _ => check,
        };
        if check.ok {
            out.runnable += 1;
        }
        out.steps.push(check);
    }
    out
}

fn step_file(step: &Step) -> Option<&str> {
    match step {
        Step::RemoveMod { file } | Step::ToggleMod { file, .. } | Step::ReplaceModVersion { file, .. } => Some(file.as_str()),
        _ => None,
    }
}

fn check_step(dir: &Path, items: &[ContentItem], index: usize, step: &Step) -> StepCheck {
    let not_found = |file: &str| reject(index, format!("Файла {file} в сборке уже нет — делать с ним нечего."), "Нажми «Проверить сборку»: список модов обновится, и VORDA AI построит план заново.");
    let ambiguous = |file: &str, list: &[String]| {
        reject(index, format!("Под {file} подходят несколько файлов ({}) — угадывать не буду.", names(list)), "Открой «Содержимое» и выключи лишний файл сам — его можно включить обратно.")
    };
    match step {
        Step::RemoveMod { file } => match resolve_in(items, file, None) {
            Resolved::Found { file: real, .. } => {
                let broken = dependents_of(dir, items, &real);
                if !broken.is_empty() {
                    return reject(index, format!("Без {real} не запустятся {}. Удалять не буду.", names(&broken)), format!("Если {real} мешает — обнови его или выключи вместе с {}.", names(&broken)));
                }
                let step = Step::RemoveMod { file: real.clone() };
                if real == *file { keep(index, step, "") } else { fixed(index, step, format!("Файл называется {real}.")) }
            }
            Resolved::Gone => not_found(file),
            Resolved::Ambiguous(list) => ambiguous(file, &list),
        },
        Step::ToggleMod { file, enabled } => match resolve_in(items, file, None) {
            Resolved::Found { file: real, enabled: now } => {
                if now == *enabled {
                    return reject(index, format!("{real} уже {}.", if *enabled { "включён" } else { "выключен" }), "");
                }
                if !*enabled {
                    let broken = dependents_of(dir, items, &real);
                    if !broken.is_empty() {
                        return reject(index, format!("Без {real} не запустятся {}. Выключать не буду.", names(&broken)), format!("Если {real} мешает — обнови его или выключи вместе с {}.", names(&broken)));
                    }
                }
                let step = Step::ToggleMod { file: real.clone(), enabled: *enabled };
                if real == *file { keep(index, step, "") } else { fixed(index, step, format!("Файл называется {real}.")) }
            }
            Resolved::Gone => not_found(file),
            Resolved::Ambiguous(list) => ambiguous(file, &list),
        },
        Step::ReplaceModVersion { file, source, project_id, mod_id, version_id, file_id } => match resolve_in(items, file, mod_id.as_deref()) {
            Resolved::Found { file: real, .. } => {
                let step = Step::ReplaceModVersion { file: real.clone(), source: source.clone(), project_id: project_id.clone(), mod_id: mod_id.clone(), version_id: version_id.clone(), file_id: *file_id };
                if real == *file { keep(index, step, "") } else { fixed(index, step, format!("Файл называется {real}.")) }
            }
            Resolved::Gone => not_found(file),
            Resolved::Ambiguous(list) => ambiguous(file, &list),
        },
        Step::AddDependency { mod_id, .. } => {
            let Some(m) = mod_id.as_deref().filter(|m| !m.is_empty() && m.len() <= 64 && m.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))) else {
                return reject(index, "Не указано, какой мод ставить.", "");
            };
            match dependency_verdict(dir, m) {
                DepVerdict::Missing { required_by } => keep(index, step.clone(), if required_by.is_empty() { String::new() } else { format!("Нужен модам: {}.", names(&required_by)) }),
                DepVerdict::FromLog { evidence } => keep(index, step.clone(), format!("По описаниям модов {m} не обязателен, но журнал игры прямо на него указывает: «{evidence}».")),
                DepVerdict::Present { file } => reject(index, format!("{m} уже стоит в сборке ({file}) — ставить второй раз не нужно."), format!("Если ошибка про {m} осталась — ему нужна другая версия: обнови {file} в «Содержимом».")),
                DepVerdict::Disabled { file } => fixed(index, Step::ToggleMod { file: file.clone(), enabled: true }, format!("{m} уже есть, но выключен — включаю {file}.")),
                DepVerdict::NotNeeded => reject(
                    index,
                    format!("Ставлю только то, чего не хватает сборке, а «{m}» ни одному моду не нужен и в журнале игры его нет."),
                    "Если этот мод нужен тебе — добавь его сам: «Содержимое» → «Добавить мод».",
                ),
            }
        }
        Step::SetLoaderVersion { version } => {
            if crate::runtime::version::valid_version_id(version) {
                keep(index, step.clone(), "")
            } else {
                reject(index, format!("«{version}» — не версия загрузчика."), "Версию загрузчика можно выбрать в настройках сборки.")
            }
        }
        Step::EditConfigKey { file, key, value } => {
            let Ok(path) = config_path(dir, file) else {
                return reject(index, "Править можно только конфиги в config/ и defaultconfigs/.", "");
            };
            if !path.is_file() {
                return reject(index, format!("Конфига {file} в сборке нет — он появится после первого запуска с этим модом."), "Запусти сборку один раз и попробуй снова.");
            }
            if value.contains("://") || value.contains(['\\', '/']) || value.contains("..") {
                return reject(index, "Адреса и пути VORDA AI в конфиги не пишет.", "");
            }
            // Сухой прогон: guard видит прежнее значение и запрещает запись.
            let seen: std::cell::RefCell<Option<Option<String>>> = std::cell::RefCell::new(None);
            let guard = |before: Option<&str>| {
                *seen.borrow_mut() = Some(before.map(str::to_owned));
                false
            };
            match edit_config_if(dir, file, key, value, &guard) {
                Err(e) => reject(index, e, ""),
                Ok(_) if seen.borrow().as_ref().is_some_and(|b| b.is_none()) => reject(index, format!("В {file} нет ключа {key} — придумывать ключи не буду."), "Открой конфиг и проверь название настройки."),
                Ok(_) => keep(index, step.clone(), ""),
            }
        }
    }
}

/// Исполнитель: план с исправленными шагами (тот же порядок и число шагов — интерфейс сопоставляет
/// результаты по номеру). Выброшенный шаг остаётся как есть и честно упадёт при выполнении.
pub fn corrected(dir: &Path, plan: &Plan) -> Plan {
    let check = check_plan(dir, plan);
    let steps = plan
        .steps
        .iter()
        .zip(check.steps)
        .map(|(orig, c)| match c.step {
            Some(s) if c.ok => s,
            _ => orig.clone(),
        })
        .collect();
    Plan { schema_version: plan.schema_version, summary: plan.summary.clone(), steps }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::tests::{fabric_jar, jar};
    use serde_json::json;

    fn put(dir: &Path, rel: &str, bytes: &[u8]) {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }
    fn plan(steps: serde_json::Value) -> Plan {
        serde_json::from_value(json!({"schemaVersion": 1, "steps": steps})).unwrap()
    }
    fn legacy(modid: &str, name: &str) -> Vec<u8> {
        jar(&[("mcmod.info", format!(r#"[{{"modid":"{modid}","name":"{name}","version":"1.0","mcversion":"1.12.2"}}]"#).as_bytes())])
    }

    #[test]
    fn ids_have_one_spelling() {
        assert_eq!(canon_id("cloth-config"), "cloth_config");
        assert_eq!(canon_id("cloth-config2"), "cloth_config");
        assert_eq!(canon_id("fabric"), "fabric_api");
        assert_eq!(canon_id("Fabric-API"), "fabric_api");
        assert_eq!(canon_id("maven.group:geckolib"), "geckolib");
        assert_eq!(modrinth_slug("fabric", "fabric"), "fabric-api");
        assert_eq!(modrinth_slug("fabric_api", "forge"), "forgified-fabric-api");
        assert_eq!(modrinth_slug("cloth_config", "forge"), "cloth-config");
        assert!(placeholder_id("examplemod") && placeholder_id("ExampleMod") && !placeholder_id("playerbosses"));
    }

    /// Скрин 12/13: «Удалить файл мода playerbosses…» → os error 2. Файл ищется по имени, .disabled и основе имени.
    #[test]
    fn mod_files_are_found_by_name_disabled_and_stem() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        put(d, "mods/PlayerBosses-1.12.2-1.1.1.jar", &legacy("examplemod", "Player Bosses"));
        put(d, "mods/jei-1.20.1-15.2.jar.disabled", &fabric_jar("jei", "JEI", "15.2", &[], ""));
        put(d, "mods/sodium-0.5.jar", &fabric_jar("sodium", "Sodium", "0.5", &[], ""));
        assert_eq!(resolve_file(d, "sodium-0.5.jar", None), Resolved::Found { file: "sodium-0.5.jar".into(), enabled: true });
        assert_eq!(resolve_file(d, "jei-1.20.1-15.2.jar", None), Resolved::Found { file: "jei-1.20.1-15.2.jar".into(), enabled: false });
        assert_eq!(resolve_file(d, "jei-1.20.1-15.2.jar.disabled", None), Resolved::Found { file: "jei-1.20.1-15.2.jar".into(), enabled: false });
        assert_eq!(resolve_file(d, "playerbosses-1.12.2-1.1.0.jar", None), Resolved::Found { file: "PlayerBosses-1.12.2-1.1.1.jar".into(), enabled: true });
        assert_eq!(resolve_file(d, "SODIUM-0.5.JAR", None), Resolved::Found { file: "sodium-0.5.jar".into(), enabled: true });
        assert_eq!(resolve_file(d, "embeddium-1.0.jar", Some("sodium")), Resolved::Found { file: "sodium-0.5.jar".into(), enabled: true });
        assert_eq!(resolve_file(d, "nothing-1.0.jar", None), Resolved::Gone);
        // Шаблонный id «examplemod» не ведёт к файлу.
        assert_eq!(resolve_file(d, "x.jar", Some("examplemod")), Resolved::Gone);
    }

    /// Скрин 13 (SevTech: Ages, 1.12.2): у PlayerBosses и GalacticraftTweaker в mcmod.info «examplemod» —
    /// это не дубль, и проверка совместимости не должна предлагать удалить один из них.
    #[test]
    fn template_ids_are_not_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        put(d, "mods/playerbosses-1.12.2-1.1.0.jar", &legacy("examplemod", "Player Bosses"));
        put(d, "mods/GalacticraftTweaker-1.12.2-1.0.3.jar", &legacy("examplemod", "Galacticraft Tweaker"));
        put(d, "mods/a-1.0.jar", &legacy("samemod", "Same"));
        put(d, "mods/b-1.0.jar", &legacy("othermod", "Other"));
        assert!(content::check(d).unwrap().duplicates.is_empty());
        let info = content::PackInfo { minecraft: "1.12.2".into(), loader: "forge".into(), loader_version: "14.23.5.2860".into(), java_major: 8 };
        let issues = content::verify(d, &info).unwrap();
        assert!(!issues.iter().any(|i| i.kind == "duplicate"), "{issues:?}");
        // Настоящий дубль (тот же мод дважды) по-прежнему виден.
        put(d, "mods/Same-2.0.jar", &legacy("samemod", "Same"));
        assert!(content::verify(d, &info).unwrap().iter().any(|i| i.kind == "duplicate"));
    }

    #[test]
    fn missing_file_step_is_dropped_with_a_next_step_and_renamed_file_is_fixed() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        put(d, "mods/PlayerBosses-1.12.2-1.1.1.jar", &legacy("playerbosses", "Player Bosses"));
        let c = check_plan(d, &plan(json!([
            {"action": "remove_mod", "file": "playerbosses-1.12.2-1.1.0.jar"},
            {"action": "toggle_mod", "file": "gone-2.0.jar", "enabled": false}
        ])));
        assert_eq!(c.runnable, 1);
        assert!(c.steps[0].ok && c.steps[0].changed, "{:?}", c.steps[0]);
        assert!(matches!(&c.steps[0].step, Some(Step::RemoveMod { file }) if file == "PlayerBosses-1.12.2-1.1.1.jar"));
        assert!(!c.steps[1].ok && c.steps[1].note.contains("уже нет") && !c.steps[1].next.is_empty(), "{:?}", c.steps[1]);
    }

    /// Скрины 03/04/14: AI ставит cloth-config / fabric-api, а ядро отказывает. Теперь: уже стоит — шаг выброшен
    /// с объяснением; журнал прямо требует — разрешено с уликой; ни моды, ни журнал — честный отказ.
    #[test]
    fn dependencies_follow_metadata_or_the_game_log() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        put(d, "mods/needy.jar", &fabric_jar("needy", "Needy", "1.0", &["architectury"], ""));
        put(d, "mods/ffapi.jar", &fabric_jar("fabric_api", "Forgified Fabric API", "0.92", &[], ""));
        put(d, "mods/yacl.jar.disabled", &fabric_jar("yet_another_config_lib_v3", "YACL", "3.0", &[], ""));
        let p = plan(json!([
            {"action": "add_dependency", "modId": "architectury"},
            {"action": "add_dependency", "modId": "fabric-api"},
            {"action": "add_dependency", "modId": "cloth-config"},
            {"action": "add_dependency", "modId": "yacl"}
        ]));
        let c = check_plan(d, &p);
        assert!(c.steps[0].ok && c.steps[0].note.contains("Needy"), "{:?}", c.steps[0]);
        assert!(!c.steps[1].ok && c.steps[1].note.contains("уже стоит"), "{:?}", c.steps[1]);
        assert!(!c.steps[2].ok && c.steps[2].note.contains("ни одному моду не нужен") && c.steps[2].next.contains("Добавить мод"), "{:?}", c.steps[2]);
        assert!(c.steps[3].ok && matches!(&c.steps[3].step, Some(Step::ToggleMod { file, enabled: true }) if file == "yacl.jar"), "{:?}", c.steps[3]);
        // Журнал Forge прямо называет Cloth Config — разрешено, с цитатой.
        put(d, "logs/latest.log", b"[main/ERROR] [net.minecraftforge.fml.loading.ModSorter/LOADING]: Missing or unsupported mandatory dependencies:\n\tMod ID: 'cloth_config', Requested by: 'immersive_armors', Expected range: '[11,)', Actual version: '[MISSING]'\n");
        let c = check_plan(d, &p);
        assert!(c.steps[2].ok && c.steps[2].note.contains("журнал игры прямо на него указывает"), "{:?}", c.steps[2]);
        assert!(packtools_validate(d, &plan(json!([{"action": "add_dependency", "modId": "cloth-config"}]))).is_ok());
        assert!(packtools_validate(d, &plan(json!([{"action": "add_dependency", "modId": "x-miner"}]))).is_err());
    }

    fn packtools_validate(d: &Path, p: &Plan) -> crate::util::Res<()> {
        crate::packtools::validate_plan(d, p)
    }

    #[test]
    fn log_evidence_is_strict() {
        let t = |s: &str| vec![s.to_string()];
        assert!(log_evidence_in(&t("- Mod 'Sodium Extra' (sodium-extra) 0.5.4 requires any version of mod 'Fabric API' (fabric-api), which is missing!"), "fabric-api").is_some());
        assert!(log_evidence_in(&t("- Mod 'Old' (old) 1.0 requires any version of mod 'fabric', which is missing!"), "fabric_api").is_some());
        assert!(log_evidence_in(&t("Caused by: java.lang.NoClassDefFoundError: me/shedaniel/clothconfig2/api/ConfigBuilder"), "cloth-config").is_some());
        // Необязательная интеграция (WARN), чат и простое упоминание — не улика.
        assert!(log_evidence_in(&t("[Render thread/WARN]: ClassNotFoundException: me.shedaniel.clothconfig2.api.ConfigBuilder"), "cloth_config").is_none());
        assert!(log_evidence_in(&t("[Render thread/INFO]: [CHAT] <Steve> install cloth-config, it is missing"), "cloth_config").is_none());
        assert!(log_evidence_in(&t("[main/INFO]: Loading cloth_config 11.1.106"), "cloth_config").is_none());
        assert!(log_evidence_in(&t("Missing Mods:\n\tbaubles : [1.5.2,)\n"), "baubles").is_some());
        assert!(log_evidence_in(&t("which is missing: minecraft"), "minecraft").is_none());
    }

    #[test]
    fn removing_a_library_others_need_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        put(d, "mods/needy.jar", &fabric_jar("needy", "Needy", "1.0", &["architectury"], ""));
        put(d, "mods/arch.jar", &fabric_jar("architectury", "Architectury", "9.0", &[], ""));
        let c = check_plan(d, &plan(json!([{"action": "remove_mod", "file": "arch.jar"}, {"action": "toggle_mod", "file": "arch.jar", "enabled": false}])));
        assert!(!c.steps[0].ok && c.steps[0].note.contains("Needy"), "{:?}", c.steps[0]);
        assert!(!c.steps[1].ok);
        // Две копии: удалять одну можно — вторая остаётся.
        put(d, "mods/arch-old.jar", &fabric_jar("architectury", "Architectury", "8.0", &[], ""));
        assert!(check_plan(d, &plan(json!([{"action": "remove_mod", "file": "arch-old.jar"}]))).steps[0].ok);
    }

    #[test]
    fn config_edits_are_dry_run() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        put(d, "config/m.toml", b"[client]\nfps = 60\n");
        let c = check_plan(d, &plan(json!([
            {"action": "edit_config_key", "file": "config/m.toml", "key": "client.fps", "value": "30"},
            {"action": "edit_config_key", "file": "config/m.toml", "key": "client.nope", "value": "1"},
            {"action": "edit_config_key", "file": "config/none.toml", "key": "a", "value": "1"}
        ])));
        assert_eq!(c.steps.iter().map(|s| s.ok).collect::<Vec<_>>(), vec![true, false, false]);
        assert_eq!(std::fs::read_to_string(d.join("config/m.toml")).unwrap(), "[client]\nfps = 60\n", "сухой прогон ничего не пишет");
    }

    #[test]
    fn same_file_twice_and_same_dependency_twice_are_collapsed() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        put(d, "mods/a.jar", &fabric_jar("a", "A", "1.0", &["b"], ""));
        put(d, "mods/c.jar", &fabric_jar("c", "C", "1.0", &[], ""));
        let c = check_plan(d, &plan(json!([
            {"action": "toggle_mod", "file": "c.jar", "enabled": false},
            {"action": "remove_mod", "file": "c.jar"},
            {"action": "add_dependency", "modId": "b"},
            {"action": "add_dependency", "modId": "B"}
        ])));
        assert_eq!(c.steps.iter().map(|s| s.ok).collect::<Vec<_>>(), vec![true, false, true, false]);
        assert_eq!(c.runnable, 2);
        let fixed = corrected(d, &plan(json!([{"action": "remove_mod", "file": "C.JAR"}])));
        assert!(matches!(&fixed.steps[0], Step::RemoveMod { file } if file == "c.jar"));
    }
}
