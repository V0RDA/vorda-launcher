//! Опись сборки для версий: моды (с хэшами) и файлы, которые уходят в выпуск (конфиги, скрипты, ресурспаки).
//! По двум описям считается «что поменялось», черновик списка изменений и подсказка номера версии.
use crate::content::{self, ContentKind};
use crate::util::{self, Res};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Папки сборки, которые уходят в выпуск как есть (оверрайды). Миры, журналы, скриншоты, карты (XaeroWaypoints,
/// journeymap) и служебное `.vorda` — личное, в выпуск не идёт.
pub const SHIP_ROOTS: &[&str] = &[
    "config",
    "defaultconfigs",
    "kubejs",
    "scripts",
    "resourcepacks",
    "shaderpacks",
    "global_packs",
    "openloader",
    "datapacks",
    "patchouli_books",
    // Студия: карта автора («Мир и спавн», studio_world.rs: config.json, source.vsw, template.zip) — без неё
    // «Играть сразу в мир автора» у игрока не работает. Свой мир игрока (`saves`, `.vorda/studio-world.json`) не идёт.
    "vorda-studio",
];
/// Предел одного файла оверрайдов и всех вместе (защита от случайно попавших архивов миров).
pub const FILE_LIMIT: u64 = 64 * 1024 * 1024;
pub const TOTAL_LIMIT: u64 = 1024 * 1024 * 1024;
const FILES_MAX: usize = 20_000;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModEntry {
    pub file: String,
    pub name: String,
    pub mod_id: Option<String>,
    pub version: Option<String>,
    pub sha1: String,
    pub size: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    /// Путь от папки сборки через `/`.
    pub path: String,
    pub sha1: String,
    pub size: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Inventory {
    pub minecraft: String,
    pub loader: String,
    pub mods: Vec<ModEntry>,
    pub files: Vec<FileEntry>,
    /// Что пропущено (слишком большое, ссылка, лишнее) — показываем автору.
    #[serde(default)]
    pub skipped: Vec<String>,
}

impl Inventory {
    /// Отпечаток состава: меняется, если поменялся хоть один мод или файл выпуска. По нему значок «Проверено VORDA»
    /// и пробный запуск относятся к конкретной версии.
    pub fn fingerprint(&self) -> String {
        let mut h = Sha256::new();
        h.update(format!("{}|{}\n", self.minecraft, self.loader));
        let mut mods: Vec<&str> = self.mods.iter().map(|m| m.sha1.as_str()).collect();
        mods.sort_unstable();
        for m in mods {
            h.update(m);
            h.update("\n");
        }
        for f in &self.files {
            h.update(format!("{}={}\n", f.path, f.sha1));
        }
        format!("{:x}", h.finalize())[..16].to_string()
    }

    pub fn mods_bytes(&self) -> u64 {
        self.mods.iter().map(|m| m.size).sum()
    }

    pub fn files_bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

/// Служебные jar лаунчера (Nexus, Link, бустер) — не часть сборки автора.
pub fn ours(file: &str) -> bool {
    crate::replicate::ours(file) && !file.to_ascii_lowercase().starts_with("optifine_")
}

/// Опись включённых модов и файлов выпуска.
pub fn take(dir: &Path, minecraft: &str, loader: &str) -> Res<Inventory> {
    let mut inv = Inventory { minecraft: minecraft.into(), loader: loader.into(), ..Default::default() };
    for item in content::list(dir, ContentKind::Mods)? {
        if !item.enabled || ours(&item.file) {
            continue;
        }
        let path = dir.join("mods").join(&item.file);
        let Some(sha1) = util::sha1_file(&path) else {
            inv.skipped.push(format!("mods/{} — не читается", item.file));
            continue;
        };
        inv.mods.push(ModEntry { file: item.file, name: item.name, mod_id: item.mod_id, version: item.version, sha1, size: item.size_bytes });
    }
    inv.mods.sort_by(|a, b| a.file.to_lowercase().cmp(&b.file.to_lowercase()));
    let mut total = 0u64;
    for root in SHIP_ROOTS {
        walk(dir, root, &mut inv, &mut total)?;
    }
    inv.files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(inv)
}

fn walk(dir: &Path, rel: &str, inv: &mut Inventory, total: &mut u64) -> Res<()> {
    let path = dir.join(rel);
    let Ok(meta) = fs::symlink_metadata(&path) else { return Ok(()) };
    if util::is_link(&meta) {
        inv.skipped.push(format!("{rel} — ссылка на другое место"));
        return Ok(());
    }
    if meta.is_dir() {
        if personal_use(&path, true) {
            inv.skipped.push(format!("{rel} — личный пак (метка {MARK}: personal-use), в выпуск не идёт"));
            return Ok(());
        }
        let mut names: Vec<String> = fs::read_dir(&path).map_err(|e| format!("Не удалось прочитать {rel}: {e}"))?.filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        for name in names {
            if skip_name(&name) {
                continue;
            }
            walk(dir, &format!("{rel}/{name}"), inv, total)?;
        }
        return Ok(());
    }
    if !meta.is_file() {
        return Ok(());
    }
    if rel.to_ascii_lowercase().ends_with(".zip") && personal_use(&path, false) {
        inv.skipped.push(format!("{rel} — личный пак (метка {MARK}: personal-use), в выпуск не идёт"));
        return Ok(());
    }
    if meta.len() > FILE_LIMIT {
        inv.skipped.push(format!("{rel} — больше 64 МБ"));
        return Ok(());
    }
    if *total + meta.len() > TOTAL_LIMIT || inv.files.len() >= FILES_MAX {
        inv.skipped.push(format!("{rel} — выпуск и так больше 1 ГБ"));
        return Ok(());
    }
    let Some(sha1) = util::sha1_file(&path) else {
        inv.skipped.push(format!("{rel} — не читается"));
        return Ok(());
    };
    *total += meta.len();
    inv.files.push(FileEntry { path: rel.to_string(), sha1, size: meta.len() });
    Ok(())
}

/// Метка Студии на паке. `license: "personal-use"` ставит «Перевод» (studio_translate.rs) на свой ресурспак
/// `vorda_studio_ru`: тексты модов принадлежат их авторам, такой пак нельзя класть ни в выпуск, ни в личную копию
/// (docs/handoff/studio-translate.md, п. 3). Узнаём по метке, а не по имени папки — переименование не поможет.
pub const MARK: &str = "vorda-studio.json";

fn personal_mark(bytes: &[u8]) -> bool {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(bytes);
    serde_json::from_slice::<serde_json::Value>(bytes)
        .ok()
        .and_then(|v| v.get("license").and_then(|l| l.as_str()).map(|l| l.trim().eq_ignore_ascii_case("personal-use")))
        .unwrap_or(false)
}

/// Папка или zip-пак с меткой `personal-use` в корне.
pub fn personal_use(path: &Path, is_dir: bool) -> bool {
    if is_dir {
        return matches!(util::read_limited(&path.join(MARK), 256 * 1024), Ok(Some(b)) if personal_mark(&b));
    }
    let Ok(file) = fs::File::open(path) else { return false };
    let Ok(mut zip) = zip::ZipArchive::new(file) else { return false };
    let Ok(entry) = zip.by_name(MARK) else { return false };
    if entry.size() > 256 * 1024 {
        return false;
    }
    let mut buf = Vec::new();
    use std::io::Read;
    entry.take(256 * 1024).read_to_end(&mut buf).is_ok() && personal_mark(&buf)
}

/// Мусор, который в выпуск не идёт: выключенное, резервные копии, журналы, системные файлы.
pub fn skip_name(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    l.ends_with(".disabled") || l.ends_with(".bak") || l.ends_with(".old") || l.ends_with(".log") || l.ends_with(".tmp") || l == "desktop.ini" || l == "thumbs.db" || l == ".ds_store" || l.starts_with("._")
}

// ---------------------------------------------------------------------------------------------
// Разница двух описей
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModChange {
    pub name: String,
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Changes {
    pub added: Vec<ModChange>,
    pub removed: Vec<ModChange>,
    pub updated: Vec<ModChange>,
    pub files_added: Vec<String>,
    pub files_removed: Vec<String>,
    pub files_changed: Vec<String>,
    /// Сменилась версия Minecraft или загрузчик.
    pub base: Option<String>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.updated.is_empty() && self.files_added.is_empty() && self.files_removed.is_empty() && self.files_changed.is_empty() && self.base.is_none()
    }
}

/// Ключ мода для сравнения версий: modId, а без него — имя файла без версии.
fn mod_key(m: &ModEntry) -> String {
    match &m.mod_id {
        Some(id) if !id.is_empty() => format!("id:{id}"),
        _ => format!("file:{}", file_stem_without_version(&m.file)),
    }
}

/// «jei-1.20.1-forge-15.3.0.jar» → «jei-forge»: убираем всё, что начинается с цифры.
pub fn file_stem_without_version(file: &str) -> String {
    let stem = file.strip_suffix(".jar").unwrap_or(file).to_ascii_lowercase();
    stem.split(['-', '_', '+', ' '])
        .filter(|part| !part.is_empty() && !part.starts_with(|c: char| c.is_ascii_digit() || c == 'v' && part[1..].starts_with(|d: char| d.is_ascii_digit())) && !matches!(*part, "mc" | "fabric" | "forge" | "neoforge" | "quilt"))
        .collect::<Vec<_>>()
        .join("-")
}

pub fn diff(old: &Inventory, new: &Inventory) -> Changes {
    let mut changes = Changes::default();
    if old.minecraft != new.minecraft || old.loader != new.loader {
        changes.base = Some(format!("{} {} → {} {}", old.loader, old.minecraft, new.loader, new.minecraft).trim().to_string());
    }
    let index = |inv: &Inventory| -> BTreeMap<String, ModEntry> { inv.mods.iter().map(|m| (mod_key(m), m.clone())).collect() };
    let (before, after) = (index(old), index(new));
    for (key, m) in &after {
        match before.get(key) {
            None => changes.added.push(ModChange { name: m.name.clone(), from: None, to: m.version.clone() }),
            Some(o) if o.sha1 != m.sha1 => changes.updated.push(ModChange { name: m.name.clone(), from: o.version.clone().or_else(|| Some(o.file.clone())), to: m.version.clone().or_else(|| Some(m.file.clone())) }),
            _ => {}
        }
    }
    for (key, m) in &before {
        if !after.contains_key(key) {
            changes.removed.push(ModChange { name: m.name.clone(), from: m.version.clone(), to: None });
        }
    }
    let files = |inv: &Inventory| -> BTreeMap<String, String> { inv.files.iter().map(|f| (f.path.clone(), f.sha1.clone())).collect() };
    let (fb, fa) = (files(old), files(new));
    for (path, sha) in &fa {
        match fb.get(path) {
            None => changes.files_added.push(path.clone()),
            Some(o) if o != sha => changes.files_changed.push(path.clone()),
            _ => {}
        }
    }
    changes.files_removed = fb.keys().filter(|p| !fa.contains_key(*p)).cloned().collect();
    for list in [&mut changes.added, &mut changes.removed, &mut changes.updated] {
        list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    }
    changes
}

// ---------------------------------------------------------------------------------------------
// Номер версии и черновик списка изменений
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VersionHint {
    pub patch: String,
    pub minor: String,
    pub major: String,
    /// patch | minor | major — что советуем.
    pub suggest: String,
    pub why: String,
}

fn parse_semver(v: &str) -> (u64, u64, u64) {
    let mut parts = v.trim().trim_start_matches(['v', 'V']).split(['.', '-', '+']).map(|p| p.parse::<u64>().ok());
    (parts.next().flatten().unwrap_or(1), parts.next().flatten().unwrap_or(0), parts.next().flatten().unwrap_or(0))
}

/// Подсказка номера: убрали моды или сменили Minecraft — миры могут сломаться (major); добавили — minor;
/// только обновления и конфиги — patch. Первая версия — 1.0.0.
pub fn version_hint(previous: Option<&str>, changes: &Changes) -> VersionHint {
    let (a, b, c) = previous.map(parse_semver).unwrap_or((0, 9, 0));
    let patch = format!("{a}.{b}.{}", c + 1);
    let minor = format!("{a}.{}.0", b + 1);
    let major = format!("{}.0.0", a + 1);
    let (suggest, why) = if previous.is_none() {
        ("major", "Первая версия сборки.".to_string())
    } else if changes.base.is_some() {
        ("major", "Сменились Minecraft или загрузчик — старые миры могут не открыться.".to_string())
    } else if !changes.removed.is_empty() {
        ("major", format!("Убраны моды ({}): их блоки и предметы пропадут из старых миров.", changes.removed.len()))
    } else if !changes.added.is_empty() {
        ("minor", format!("Добавлены моды ({}).", changes.added.len()))
    } else {
        ("patch", "Обновления модов и настроек — старые миры откроются.".to_string())
    };
    VersionHint { patch, minor, major: if previous.is_none() { "1.0.0".into() } else { major }, suggest: suggest.into(), why }
}

fn names(list: &[ModChange], limit: usize, with_versions: bool) -> String {
    let mut parts: Vec<String> = list
        .iter()
        .take(limit)
        .map(|m| match (with_versions, &m.from, &m.to) {
            (true, Some(f), Some(t)) => format!("{} {f} → {t}", m.name),
            _ => m.name.clone(),
        })
        .collect();
    if list.len() > limit {
        parts.push(format!("и ещё {}", list.len() - limit));
    }
    parts.join(", ")
}

/// Черновик «Что нового» по-русски. Автор правит его словами — это только заготовка.
/// Категория файла сборки для «Что нового» (как в интерфейсе, logic.ts → fileCategory).
pub fn file_category(path: &str) -> &'static str {
    match path.split('/').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "config" => "Настройки модов",
        "defaultconfigs" => "Настройки модов для новых миров",
        "kubejs" => "Скрипты KubeJS",
        "scripts" => "Скрипты CraftTweaker",
        "resourcepacks" => "Наборы ресурсов",
        "shaderpacks" => "Шейдеры",
        "datapacks" => "Наборы данных",
        "global_packs" => "Наборы данных для всех миров",
        _ => "Прочие файлы",
    }
}

pub fn changelog(version: &str, changes: &Changes) -> String {
    let mut out = vec![format!("Что нового в {version}")];
    if let Some(base) = &changes.base {
        out.push(format!("• Сборка переехала: {base}."));
    }
    if !changes.added.is_empty() {
        out.push(format!("• Добавлено: {}.", names(&changes.added, 8, false)));
    }
    if !changes.removed.is_empty() {
        out.push(format!("• Убрано: {}.", names(&changes.removed, 8, false)));
    }
    if !changes.updated.is_empty() {
        out.push(format!("• Обновлено: {}.", names(&changes.updated, 6, true)));
    }
    // Файлы — по категориям, человеческими словами: «Настройки модов: изменено 2, добавлен 1.»
    let mut cats: BTreeMap<&'static str, [usize; 3]> = BTreeMap::new();
    for (i, list) in [&changes.files_added, &changes.files_changed, &changes.files_removed].into_iter().enumerate() {
        for p in list {
            cats.entry(file_category(p)).or_default()[i] += 1;
        }
    }
    for (cat, [added, changed, removed]) in cats {
        let mut parts = Vec::new();
        if changed > 0 {
            parts.push(format!("изменено {changed}"));
        }
        if added > 0 {
            parts.push(format!("добавлено {added}"));
        }
        if removed > 0 {
            parts.push(format!("убрано {removed}"));
        }
        out.push(format!("• {cat}: {}.", parts.join(", ")));
    }
    if out.len() == 1 {
        out.push("• Без изменений в модах и настройках.".into());
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(file: &str, id: &str, v: &str, sha: &str) -> ModEntry {
        ModEntry { file: file.into(), name: id.to_uppercase(), mod_id: Some(id.into()), version: Some(v.into()), sha1: sha.into(), size: 10 }
    }

    #[test]
    fn diff_finds_added_removed_updated_and_configs() {
        let old = Inventory {
            minecraft: "1.20.1".into(),
            loader: "forge".into(),
            mods: vec![m("create-0.5.1e.jar", "create", "0.5.1e", "a"), m("journeymap.jar", "journeymap", "5.9", "b")],
            files: vec![FileEntry { path: "config/create-common.toml".into(), sha1: "1".into(), size: 1 }],
            skipped: vec![],
        };
        let mut new = old.clone();
        new.mods = vec![m("create-0.5.1f.jar", "create", "0.5.1f", "c"), m("xaero.jar", "xaeroworldmap", "1.0", "d")];
        new.files[0].sha1 = "2".into();
        let d = diff(&old, &new);
        assert_eq!(d.added.len(), 1);
        assert_eq!(d.removed[0].name, "JOURNEYMAP");
        assert_eq!(d.updated[0].from.as_deref(), Some("0.5.1e"));
        assert_eq!(d.files_changed, vec!["config/create-common.toml"]);
        assert_ne!(old.fingerprint(), new.fingerprint());
        let hint = version_hint(Some("1.2.0"), &d);
        assert_eq!(hint.suggest, "major", "убрали мод — миры могут сломаться");
        assert_eq!(hint.major, "2.0.0");
        let text = changelog("2.0.0", &d);
        assert!(text.contains("Убрано: JOURNEYMAP"), "{text}");
        assert!(text.contains("• Настройки модов: изменено 1."), "{text}");
        assert!(text.contains("CREATE 0.5.1e → 0.5.1f"), "{text}");
    }

    #[test]
    fn version_hint_patch_and_first() {
        let empty = Changes::default();
        assert_eq!(version_hint(Some("1.2.3"), &empty).suggest, "patch");
        assert_eq!(version_hint(Some("1.2.3"), &empty).patch, "1.2.4");
        let first = version_hint(None, &empty);
        assert_eq!((first.suggest.as_str(), first.major.as_str()), ("major", "1.0.0"));
    }

    #[test]
    fn fingerprint_ignores_mod_order() {
        let a = Inventory { mods: vec![m("a.jar", "a", "1", "x"), m("b.jar", "b", "1", "y")], ..Default::default() };
        let b = Inventory { mods: vec![m("b.jar", "b", "1", "y"), m("a.jar", "a", "1", "x")], ..Default::default() };
        assert_eq!(a.fingerprint(), b.fingerprint());
    }

    #[test]
    fn stems_without_versions() {
        assert_eq!(file_stem_without_version("jei-1.20.1-forge-15.3.0.10.jar"), "jei");
        assert_eq!(file_stem_without_version("BetterTitleScreen_v1.4.jar"), "bettertitlescreen");
        assert!(skip_name("options.txt.bak") && skip_name("x.zip.disabled") && !skip_name("create-common.toml"));
    }

    #[test]
    fn take_collects_ship_roots_only() {
        let dir = tempfile::tempdir().unwrap();
        for (p, body) in [("config/a.toml", "x=1"), ("kubejs/server_scripts/s.js", "//"), ("saves/w/level.dat", "nbt"), ("logs/latest.log", "log"), ("config/old.toml.bak", "x"), ("vorda-studio/world/config.json", "{}"), (".vorda/studio-world.json", "{}")] {
            let path = dir.path().join(p);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, body).unwrap();
        }
        fs::create_dir_all(dir.path().join("mods")).unwrap();
        let inv = take(dir.path(), "1.20.1", "forge").unwrap();
        let paths: Vec<&str> = inv.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, vec!["config/a.toml", "kubejs/server_scripts/s.js", "vorda-studio/world/config.json"]);
    }

    #[test]
    fn take_skips_personal_use_packs_by_mark_not_by_name() {
        use std::io::Write;
        let dir = tempfile::tempdir().unwrap();
        let put = |p: &str, body: &str| {
            let path = dir.path().join(p);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, body).unwrap();
        };
        // Пак перевода, переименованный автором, — всё равно личный
        put("resourcepacks/my_ru/vorda-studio.json", r#"{"generator":"VORDA Студия · Перевод","license":"personal-use"}"#);
        put("resourcepacks/my_ru/assets/create/lang/ru_ru.json", "{}");
        // Метка без personal-use (например, от другого модуля) не мешает
        put("resourcepacks/vorda_studio_menu/vorda-studio.json", r#"{"license":"author"}"#);
        put("resourcepacks/vorda_studio_menu/pack.mcmeta", "{}");
        // Служебное состояние перевода лежит в .vorda — его опись и так не видит
        put(".vorda/studio-translate/work.json", "{}");
        // Zip-пак с меткой
        let zip_path = dir.path().join("resourcepacks/ru_zip.zip");
        let mut z = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
        z.start_file("vorda-studio.json", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(br#"{"license":"Personal-Use"}"#).unwrap();
        z.start_file("pack.mcmeta", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b"{}").unwrap();
        z.finish().unwrap();
        fs::create_dir_all(dir.path().join("mods")).unwrap();
        let inv = take(dir.path(), "1.20.1", "forge").unwrap();
        let paths: Vec<&str> = inv.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, vec!["resourcepacks/vorda_studio_menu/pack.mcmeta", "resourcepacks/vorda_studio_menu/vorda-studio.json"]);
        assert_eq!(inv.skipped.iter().filter(|s| s.contains("personal-use")).count(), 2, "{:?}", inv.skipped);
    }
}
