//! Minecraft, Java и загрузчики: подготовка версии к запуску и сборка командной строки.
//! Раскладка совместима со старым лаунчером VORDA: `root/minecraft` (versions, libraries, assets),
//! `root/java/<компонент>`, `root/instances/<slug>`, маркер `instances/<slug>/.vorda/runtime.json`.
pub mod java;
pub mod launch;
pub mod loaders;
pub mod mojang;
pub mod version;

use crate::net;
use crate::util::{self, Cancel, Res};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use version::Resolved;

#[derive(Clone, Debug)]
pub struct Layout {
    pub root: PathBuf,
    pub minecraft: PathBuf,
}

impl Layout {
    pub fn new(root: &Path) -> Self {
        Self { root: root.to_path_buf(), minecraft: root.join("minecraft") }
    }
    pub fn instances(&self) -> PathBuf {
        self.root.join("instances")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LoaderKind {
    Fabric,
    Forge,
    #[serde(rename = "neoforge")]
    NeoForge,
    Quilt,
}

impl LoaderKind {
    pub fn parse(text: &str) -> Option<Self> {
        match text.to_ascii_lowercase().as_str() {
            "fabric" => Some(Self::Fabric),
            "forge" => Some(Self::Forge),
            "neoforge" | "neoforged" => Some(Self::NeoForge),
            "quilt" => Some(Self::Quilt),
            _ => None,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Self::Fabric => "fabric",
            Self::Forge => "forge",
            Self::NeoForge => "neoforge",
            Self::Quilt => "quilt",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Fabric => "Fabric",
            Self::Forge => "Forge",
            Self::NeoForge => "NeoForge",
            Self::Quilt => "Quilt",
        }
    }
}

/// `forge-47.2.0` / `fabric` / `neoforge-21.1.77` / пусто → загрузчик и (если указана) версия.
pub fn parse_loader_spec(spec: Option<&str>) -> Res<Option<(LoaderKind, Option<String>)>> {
    let Some(spec) = spec.map(str::trim).filter(|s| !s.is_empty() && *s != "vanilla") else { return Ok(None) };
    let (kind, version) = match spec.split_once('-') {
        Some((kind, version)) => (kind, Some(version.to_string())),
        None => (spec, None),
    };
    let kind = LoaderKind::parse(kind).ok_or_else(|| format!("Неизвестный загрузчик «{kind}»."))?;
    if version.as_deref().is_some_and(|v| !version::valid_version_id(v)) {
        return Err("Недопустимая версия загрузчика.".into());
    }
    Ok(Some((kind, version)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Minecraft,
    Java,
    Loader,
    Libraries,
    Assets,
}

impl Phase {
    pub fn id(self) -> &'static str {
        match self {
            Self::Minecraft => "minecraft",
            Self::Java => "java",
            Self::Loader => "loader",
            Self::Libraries => "libraries",
            Self::Assets => "assets",
        }
    }
}

/// Отчёт о прогрессе: (этап, готово, всего, байт скачано, байт всего). Не чаще 5 раз в секунду.
#[derive(Clone)]
pub struct Reporter {
    send: Arc<dyn Fn(Phase, u64, u64, u64, u64) + Send + Sync>,
    last: Arc<AtomicU64>,
}

impl Reporter {
    pub fn new(send: impl Fn(Phase, u64, u64, u64, u64) + Send + Sync + 'static) -> Self {
        Self { send: Arc::new(send), last: Arc::new(AtomicU64::new(0)) }
    }
    pub fn silent() -> Self {
        Self::new(|_, _, _, _, _| {})
    }
    pub fn step(&self, phase: Phase, done: u64, total: u64, bytes: u64, bytes_total: u64) {
        let now = util::time_ms();
        let last = self.last.load(Ordering::Relaxed);
        if done == 0 || done >= total || now.saturating_sub(last) >= 200 {
            self.last.store(now, Ordering::Relaxed);
            (self.send)(phase, done, total, bytes, bytes_total);
        }
    }
}

#[derive(Clone, Debug)]
pub struct Prepared {
    pub version_id: String,
    pub java: PathBuf,
    pub java_component: String,
    pub java_major: u32,
    pub resolved: Resolved,
    pub loader: Option<(LoaderKind, String)>,
}

#[derive(Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
struct Marker {
    /// Старый лаунчер писал сюда `mc/loader/version`; формат сохранён.
    version_id: String,
    version: String,
    #[serde(default)]
    java_component: Option<String>,
    #[serde(default)]
    prepared_at: Option<String>,
}

pub fn marker_path(game_dir: &Path) -> PathBuf {
    game_dir.join(".vorda").join("runtime.json")
}

fn marker_key(minecraft: &str, loader: Option<&(LoaderKind, String)>) -> String {
    match loader {
        Some((kind, version)) => format!("{minecraft}/{}/{version}", kind.id()),
        None => format!("{minecraft}/vanilla/"),
    }
}

/// Лёгкая проверка для карточки Библиотеки: маркер подготовки совпадает с версией сборки.
pub fn marker_matches(game_dir: &Path, minecraft: &str, loader: Option<&(LoaderKind, String)>) -> bool {
    util::read_json::<Marker>(&marker_path(game_dir), 16 * 1024)
        .ok()
        .flatten()
        .is_some_and(|m| m.version_id == marker_key(minecraft, loader))
}

/// Сборка уже подготовлена (без сети)? Полная проверка файлов.
pub fn is_prepared(layout: &Layout, game_dir: &Path, minecraft: &str, loader: Option<&(LoaderKind, String)>) -> bool {
    quick(layout, game_dir, minecraft, loader).is_some()
}

fn quick(layout: &Layout, game_dir: &Path, minecraft: &str, loader: Option<&(LoaderKind, String)>) -> Option<Prepared> {
    let marker: Marker = util::read_json(&marker_path(game_dir), 16 * 1024).ok()??;
    if marker.version_id != marker_key(minecraft, loader) {
        return None;
    }
    let resolved = version::resolve(&layout.minecraft, &marker.version).ok()?;
    let jar = layout.minecraft.join("versions").join(&resolved.jar_id).join(format!("{}.jar", resolved.jar_id));
    if !jar.is_file() {
        return None;
    }
    let (component, major) = java::component_for(&resolved);
    if marker.java_component.as_deref().is_some_and(|c| c != component) {
        return None;
    }
    let exe = java::javaw(&layout.root, &component);
    if !exe.is_file() || !layout.root.join("java").join(&component).join(".vorda-java.json").is_file() {
        return None;
    }
    // Библиотеки: наличие файлов (хэши сверяет «Починить»), включая jar с нативными файлами (OpenAL для LWJGL 2/3.2).
    let libraries = layout.minecraft.join("libraries");
    let missing = resolved.libraries.iter().flat_map(|l| [l.artifact(), l.native()]).flatten().any(|f| !libraries.join(&f.path).is_file());
    if missing {
        return None;
    }
    // L18: ресурсы (все звуки и музыка — объекты индекса) проверяются перед каждым запуском, а не только при первой
    // подготовке. Маркер раньше верил на слово: пропавшие объекты (антивирус, ручная чистка, перенос, данные старого
    // лаунчера) оставляли игру без звука во всех сборках до «Починить». Не хватает — полная подготовка докачает только их.
    if !mojang::check_assets(&layout.minecraft, game_dir, &resolved).ok() {
        return None;
    }
    Some(Prepared {
        version_id: marker.version,
        java: exe,
        java_component: component,
        java_major: major,
        resolved,
        loader: loader.cloned(),
    })
}

/// Одна подготовка за раз: процессоры Forge и загрузки одних и тех же библиотек не должны пересекаться.
static PREPARE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Готовит Minecraft, Java и загрузчик для сборки. `full` — сверить все файлы (починка).
pub async fn prepare(
    layout: &Layout,
    game_dir: &Path,
    minecraft: &str,
    loader: Option<(LoaderKind, String)>,
    full: bool,
    cancel: &Cancel,
    report: &Reporter,
) -> Res<Prepared> {
    if !version::valid_version_id(minecraft) {
        return Err("В сборке не указана корректная версия Minecraft.".into());
    }
    let _guard = PREPARE.lock().await;
    if !full {
        if let Some(ready) = quick(layout, game_dir, minecraft, loader.as_ref()) {
            return Ok(ready);
        }
    }
    report.step(Phase::Minecraft, 0, 1, 0, 0);
    // Недоступные из сети игрока хосты сразу идут через зеркало VORDA.
    net::preflight().await;
    mojang::ensure_version_json(&layout.minecraft, minecraft, cancel).await?;
    let base = version::resolve(&layout.minecraft, minecraft)?;
    let (component, major) = java::component_for(&base);
    let java = java::ensure(&layout.root, &component, full, cancel, report).await?;
    download_files(layout, &base, cancel, report, Phase::Minecraft).await?;

    let version_id = match &loader {
        None => minecraft.to_string(),
        Some((kind @ (LoaderKind::Fabric | LoaderKind::Quilt), v)) => {
            report.step(Phase::Loader, 0, 1, 0, 0);
            loaders::install_meta(layout, *kind, minecraft, v, cancel).await?
        }
        Some((kind, v)) => {
            let console = java::java_console(&layout.root, &component);
            loaders::install_forge(layout, *kind, minecraft, v, &console, cancel, report).await?
        }
    };
    let resolved = version::resolve(&layout.minecraft, &version_id)?;
    if loader.is_some() {
        download_files(layout, &resolved, cancel, report, Phase::Libraries).await?;
    }
    mojang::ensure_assets(&layout.minecraft, game_dir, &resolved, cancel, report).await?;
    let marker = Marker {
        version_id: marker_key(minecraft, loader.as_ref()),
        version: version_id.clone(),
        java_component: Some(component.clone()),
        prepared_at: Some(util::iso_now()),
    };
    util::write_json(&marker_path(game_dir), &marker)?;
    Ok(Prepared { version_id, java, java_component: component, java_major: major, resolved, loader })
}

async fn download_files(layout: &Layout, resolved: &Resolved, cancel: &Cancel, report: &Reporter, phase: Phase) -> Res<()> {
    let items = mojang::file_items(&layout.minecraft, resolved)?;
    let total_bytes = items.iter().filter_map(|i| i.expect.size).sum();
    let report = report.clone();
    net::download_all(items, 8, cancel, Arc::new(move |done, total, bytes, _| {
        report.step(phase, done as u64, total as u64, bytes, total_bytes);
    }))
    .await
    .map(|_| ())
}

/// Сбрасывает маркер: следующий запуск сверит всё заново.
pub fn forget(game_dir: &Path) {
    let _ = std::fs::remove_file(marker_path(game_dir));
}

/// Проверка аргументов Java, которые игрок вписал сам. Запрещаем то, что запускает чужой код
/// или ломает управление памятью и classpath.
pub fn validate_jvm_args(text: &str) -> Res<()> {
    for arg in text.split_whitespace() {
        if !arg.starts_with('-') {
            return Err(format!("Аргумент Java «{arg}» должен начинаться с «-»."));
        }
        if !jvm_arg_allowed(arg) {
            return Err(format!("Аргумент «{arg}» задаётся лаунчером или небезопасен. Можно: -XX:… (настройки сборщика мусора и памяти, числа), -Xss/-Xmn, -D из короткого списка."));
        }
    }
    Ok(())
}

/// Only the arguments from `text` that pass [`jvm_arg_allowed`]: the last guard at launch for settings written before
/// the allow-list or by a modpack's own files (an instance's settings.json is not always saved through the UI).
pub fn safe_jvm_args(text: &str) -> Vec<String> {
    text.split_whitespace().filter(|a| jvm_arg_allowed(a)).map(str::to_owned).collect()
}

/// Allow-list of a player's JVM arguments (security audit 19.11, finding L-M1). A deny-list let through
/// `-Xrunjdwp:…address=*:5005` (remote debugging = code execution over the network), `-XX:VMOptionsFile=`,
/// `-Dfabric.addMods=`, `-Dorg.lwjgl.librarypath=`, `--patch-module=`, `@argfile`. Allowed:
/// - `-XX:+Name` / `-XX:-Name` — boolean VM switches (they cannot name a file or a command);
/// - `-XX:Name=<number>[k|m|g|%]` — numeric tuning; a few GC modes by word (Shenandoah);
/// - `-Xss<size>`, `-Xmn<size>`, `-Xnoclassgc`, `-Xshare:auto|off`;
/// - `-D<key>=<value>` only for keys below (none is read as a path) and a plain value (no backslash, no spaces).
///
/// `-Xmx`/`-Xms` are set by the launcher from the memory slider.
pub fn jvm_arg_allowed(arg: &str) -> bool {
    const PROPS: [&str; 16] = [
        "file.encoding", "stdout.encoding", "stderr.encoding", "sun.stdout.encoding", "sun.stderr.encoding",
        "java.net.preferIPv4Stack", "java.net.preferIPv6Addresses", "log4j2.formatMsgNoLookups", "using.aikars.flags",
        "aikars.new.flags", "fml.ignorePatchDiscrepancies", "fml.ignoreInvalidMinecraftCertificates", "fml.readTimeout",
        "fml.loginTimeout", "forge.logging.console.level", "java.awt.headless",
    ];
    const WORD_XX: [&str; 3] = ["ShenandoahGCMode", "ShenandoahGCHeuristics", "ZUncommit"];
    let name = |s: &str| !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric());
    let number = |s: &str| {
        let digits = s.strip_suffix(['k', 'K', 'm', 'M', 'g', 'G', '%']).unwrap_or(s);
        !digits.is_empty() && digits.len() <= 20 && digits.chars().all(|c| c.is_ascii_digit() || c == '.') && digits.chars().filter(|c| *c == '.').count() <= 1
    };
    let size = |s: &str| {
        let digits = s.strip_suffix(['k', 'K', 'm', 'M', 'g', 'G']).unwrap_or(s);
        !digits.is_empty() && digits.len() <= 12 && digits.chars().all(|c| c.is_ascii_digit())
    };
    if arg.len() > 200 {
        return false;
    }
    if let Some(rest) = arg.strip_prefix("-XX:") {
        if let Some(flag) = rest.strip_prefix('+').or_else(|| rest.strip_prefix('-')) {
            return name(flag);
        }
        return match rest.split_once('=') {
            Some((key, value)) if name(key) => number(value) || (WORD_XX.contains(&key) && value.len() <= 20 && value.chars().all(|c| c.is_ascii_alphabetic())),
            _ => false,
        };
    }
    if let Some(rest) = arg.strip_prefix("-D") {
        return match rest.split_once('=') {
            Some((key, value)) => PROPS.contains(&key) && value.len() <= 64 && value.chars().all(|c| c.is_ascii_alphanumeric() || "._:/-".contains(c)),
            None => false,
        };
    }
    if let Some(value) = arg.strip_prefix("-Xss").or_else(|| arg.strip_prefix("-Xmn")) {
        return size(value);
    }
    matches!(arg, "-Xnoclassgc" | "-Xshare:auto" | "-Xshare:off")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loader_specs() {
        assert_eq!(parse_loader_spec(Some("forge-47.2.0")).unwrap(), Some((LoaderKind::Forge, Some("47.2.0".into()))));
        assert_eq!(parse_loader_spec(Some("neoforge-21.1.77")).unwrap(), Some((LoaderKind::NeoForge, Some("21.1.77".into()))));
        assert_eq!(parse_loader_spec(Some("fabric")).unwrap(), Some((LoaderKind::Fabric, None)));
        assert_eq!(parse_loader_spec(Some("")).unwrap(), None);
        assert_eq!(parse_loader_spec(None).unwrap(), None);
        assert!(parse_loader_spec(Some("liteloader-1")).is_err());
        assert!(parse_loader_spec(Some("forge-../x")).is_err());
    }

    #[test]
    fn jvm_args_validation() {
        assert!(validate_jvm_args("-XX:+UseZGC -Dfile.encoding=UTF-8").is_ok());
        assert!(validate_jvm_args("").is_ok());
        for bad in ["-javaagent:x.jar", "-Xmx8G", "-XX:OnOutOfMemoryError=calc", "calc.exe", "-cp x", "-agentlib:jdwp=x", "-Dfoo=bar"] {
            assert!(validate_jvm_args(bad).is_err(), "{bad}");
        }
    }

    /// Security audit 19.11 (L-M1): every bypass of the old deny-list is refused; the flags our optimization
    /// recipes and the common Aikar/ZGC sets use still pass.
    #[test]
    fn jvm_args_allow_list_blocks_the_known_bypasses() {
        for bad in [
            "-Xrunjdwp:transport=dt_socket,server=y,address=*:5005",
            "-XX:VMOptionsFile=C:\\evil\\opts.txt",
            "-XX:Flags=.hotspotrc",
            "-XX:OnError=calc.exe",
            "-XX:ErrorFile=\\\\host\\share\\x",
            "-XX:HeapDumpPath=C:\\Windows",
            "-XX:CompileCommandFile=x",
            "-Dfabric.addMods=C:\\evil.jar",
            "-Dorg.lwjgl.librarypath=C:\\evil",
            "-Djava.library.path=C:\\evil",
            "--patch-module=java.base=evil.jar",
            "--add-opens=java.base/java.lang=ALL-UNNAMED",
            "@C:\\evil\\args.txt",
            "-Xbootclasspath/a:evil.jar",
            "-Xlog:gc:file=C:\\x.log",
            "-XX:+",
            "-XX:ShenandoahGCMode=..\\x",
            "-Xss1x",
            "-Xms4G",
            "-javaagent:a.jar",
            "-agentpath:C:\\a.dll",
        ] {
            assert!(!jvm_arg_allowed(bad), "{bad}");
            assert!(validate_jvm_args(bad).is_err(), "{bad}");
        }
        let good = "-XX:+UnlockExperimentalVMOptions -XX:+UseG1GC -XX:G1NewSizePercent=20 -XX:G1ReservePercent=20 \
                    -XX:MaxGCPauseMillis=50 -XX:G1HeapRegionSize=32M -XX:+UseZGC -XX:+ZGenerational -XX:+AlwaysPreTouch \
                    -XX:+UseStringDeduplication -XX:+ParallelRefProcEnabled -XX:-UseAdaptiveSizePolicy -XX:SurvivorRatio=32 \
                    -XX:InitiatingHeapOccupancyPercent=15 -XX:G1MixedGCLiveThresholdPercent=90 -XX:ShenandoahGCMode=iu \
                    -Xss2M -Xmn512m -Dusing.aikars.flags=https://mcflags.emc.gs -Daikars.new.flags=true -Dfile.encoding=UTF-8 -Djava.net.preferIPv4Stack=true";
        assert!(validate_jvm_args(good).is_ok(), "{:?}", good.split_whitespace().find(|a| !jvm_arg_allowed(a)));
        assert_eq!(safe_jvm_args("-XX:+UseZGC -javaagent:a.jar -Xss2M"), vec!["-XX:+UseZGC", "-Xss2M"]);
    }

    /// L18: быстрый путь по маркеру больше не верит на слово — пропавший звук из общих ресурсов
    /// или нативный jar OpenAL отправляют в полную подготовку (она докачает только недостающее).
    #[test]
    fn quick_path_rechecks_assets_and_native_jars() {
        use serde_json::json;
        use sha1::{Digest, Sha1};
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        let game = layout.instances().join("pack");
        let sound = b"OggS";
        let hash = format!("{:x}", Sha1::digest(sound));
        let object = layout.minecraft.join("assets").join("objects").join(&hash[..2]).join(&hash);
        std::fs::create_dir_all(object.parent().unwrap()).unwrap();
        std::fs::write(&object, sound).unwrap();
        let index = serde_json::to_vec(&json!({"objects": {"minecraft/sounds/music/menu/menu1.ogg": {"hash": hash, "size": 4}}})).unwrap();
        let index_path = layout.minecraft.join("assets").join("indexes").join("1.12.json");
        std::fs::create_dir_all(index_path.parent().unwrap()).unwrap();
        std::fs::write(&index_path, &index).unwrap();
        let native = "org/lwjgl/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4-natives-windows.jar";
        let profile = json!({
            "id": "1.12.2", "mainClass": "net.minecraft.client.main.Main", "assets": "1.12",
            "assetIndex": {"id": "1.12", "url": "https://piston-meta.mojang.com/1.12.json", "sha1": format!("{:x}", Sha1::digest(&index))},
            "downloads": {"client": {"url": "https://piston-data.mojang.com/c.jar", "sha1": "b", "size": 3}},
            "javaVersion": {"component": "jre-legacy", "majorVersion": 8},
            "libraries": [{"name": "org.lwjgl.lwjgl:lwjgl-platform:2.9.4", "natives": {"windows": "natives-windows", "linux": "natives-windows", "osx": "natives-windows"},
                "downloads": {"classifiers": {"natives-windows": {"path": native, "url": "https://libraries.minecraft.net/n.jar", "sha1": "c", "size": 1}}}}]
        });
        let version_dir = layout.minecraft.join("versions").join("1.12.2");
        std::fs::create_dir_all(&version_dir).unwrap();
        std::fs::write(version_dir.join("1.12.2.json"), serde_json::to_vec(&profile).unwrap()).unwrap();
        std::fs::write(version_dir.join("1.12.2.jar"), b"jar").unwrap();
        let javaw = java::javaw(&layout.root, "jre-legacy");
        std::fs::create_dir_all(javaw.parent().unwrap()).unwrap();
        std::fs::write(&javaw, b"exe").unwrap();
        std::fs::write(layout.root.join("java").join("jre-legacy").join(".vorda-java.json"), b"{}").unwrap();
        let native_jar = layout.minecraft.join("libraries").join(native);
        std::fs::create_dir_all(native_jar.parent().unwrap()).unwrap();
        std::fs::write(&native_jar, b"zip").unwrap();
        let marker = Marker { version_id: marker_key("1.12.2", None), version: "1.12.2".into(), java_component: Some("jre-legacy".into()), prepared_at: None };
        util::write_json(&marker_path(&game), &marker).unwrap();

        assert!(is_prepared(&layout, &game, "1.12.2", None));
        std::fs::remove_file(&object).unwrap();
        assert!(!is_prepared(&layout, &game, "1.12.2", None), "звук пропал — нужна докачка");
        std::fs::write(&object, sound).unwrap();
        assert!(is_prepared(&layout, &game, "1.12.2", None));
        std::fs::remove_file(&native_jar).unwrap();
        assert!(!is_prepared(&layout, &game, "1.12.2", None), "нет jar с OpenAL — нужна докачка");
    }

    #[test]
    fn marker_keys_match_the_old_launcher() {
        assert_eq!(marker_key("1.20.1", Some(&(LoaderKind::Forge, "47.2.0".into()))), "1.20.1/forge/47.2.0");
        assert_eq!(marker_key("1.20.1", None), "1.20.1/vanilla/");
    }
}

#[cfg(test)]
mod live {
    use super::*;

    /// Живой стенд VORDA Link (30.11): сборка как у игрока — Minecraft + загрузчик, мод VORDA Link с сайта,
    /// LAN-агент — и командная строка запуска в мир `e2e` в файл `launch-<имя>.json` (игру запускает сам тест-скрипт).
    /// `VORDA_TEST_ROOT=папка VORDA_E2E=1.20.1:fabric:0.16.10 cargo test --lib live_link_stand -- --ignored --nocapture`.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn live_link_stand() {
        let root = PathBuf::from(std::env::var("VORDA_TEST_ROOT").expect("VORDA_TEST_ROOT"));
        let spec = std::env::var("VORDA_E2E").unwrap_or_else(|_| "1.20.1:fabric:0.16.10".into());
        let nick = std::env::var("VORDA_E2E_NICK").unwrap_or_else(|_| "VordaHost".into());
        let parts: Vec<&str> = spec.split(':').collect();
        let (mc, kind, ver) = (parts[0], LoaderKind::parse(parts[1]).expect("loader"), parts[2].to_string());
        let layout = Layout::new(&root);
        let name = format!("{mc}-{}-{nick}", kind.id());
        let game = root.join("instances").join(&name);
        std::fs::create_dir_all(game.join("mods")).unwrap();
        let report = Reporter::new(|_, _, _, _, _| {});
        let prepared = prepare(&layout, &game, mc, Some((kind, ver.clone())), false, &Cancel::new(), &report).await.unwrap();
        let natives = mojang::extract_natives(&layout.minecraft, &prepared.resolved).unwrap();
        let (r2, g2, mc2, spec2) = (root.clone(), game.clone(), mc.to_string(), format!("{}-{ver}", kind.id()));
        let (link, agent) = tokio::task::spawn_blocking(move || {
            let link = if std::env::var("VORDA_E2E_NOMOD").is_ok() { None } else { crate::link::linkmod::ensure_for_launch(&r2, &g2, &mc2, Some(&spec2), &Cancel::new()).unwrap() };
            (link, crate::link::agent_argument(&r2, &g2, &Cancel::new()).unwrap())
        })
        .await
        .unwrap();
        println!("VORDA Link: {link:?}");
        let uuid: String = {
            use sha2::Digest;
            sha2::Sha256::digest(nick.as_bytes())[..16].iter().map(|b| format!("{b:02x}")).collect()
        };
        let auth = launch::Auth { name: nick.clone(), uuid, token: "0".into(), user_type: "legacy".into(), xuid: String::new() };
        let world = std::env::var("VORDA_E2E_WORLD").ok();
        let server = std::env::var("VORDA_E2E_SERVER").ok().and_then(|s| s.rsplit_once(':').map(|(h, p)| (h.to_string(), p.parse().unwrap())));
        let options = launch::Options { heap_mb: 2048, world, server, extra_jvm: vec![agent], window: Some((854, 480)), ..Default::default() };
        let line = launch::build(&layout, &prepared.resolved, &prepared.java, &game, &natives, &auth, &options).unwrap();
        let env: Vec<(String, String)> = line.env.iter().map(|(k, v)| (k.clone(), v.to_string_lossy().into_owned())).collect();
        let out = serde_json::json!({"program": line.program, "args": line.args, "cwd": line.cwd, "env": env});
        std::fs::write(root.join(format!("launch-{name}.json")), serde_json::to_vec_pretty(&out).unwrap()).unwrap();
        println!("{name}: готово, Java {}", prepared.java.display());
    }

    /// Живая установка загрузчиков (сеть, ~1 ГБ, игра не запускается):
    /// `VORDA_TEST_ROOT=папка cargo test --lib live_loaders -- --ignored --nocapture`.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn live_loaders() {
        let root = PathBuf::from(std::env::var("VORDA_TEST_ROOT").expect("VORDA_TEST_ROOT"));
        let layout = Layout::new(&root);
        let cases = [
            ("1.20.1", Some((LoaderKind::Forge, "47.3.0".to_string()))),
            ("1.21.1", Some((LoaderKind::NeoForge, "21.1.77".to_string()))),
            ("1.20.1", Some((LoaderKind::Fabric, "0.16.10".to_string()))),
            ("1.20.1", Some((LoaderKind::Quilt, "0.27.1".to_string()))),
        ];
        for (mc, loader) in cases {
            let name = format!("{mc}-{}", loader.as_ref().map(|(k, _)| k.id()).unwrap_or("vanilla"));
            let game = root.join("instances").join(&name);
            std::fs::create_dir_all(&game).unwrap();
            let started = std::time::Instant::now();
            let report = Reporter::new(|_, _, _, _, _| {});
            let prepared = prepare(&layout, &game, mc, loader.clone(), false, &Cancel::new(), &report).await;
            let prepared = match prepared {
                Ok(p) => p,
                Err(e) => panic!("{name}: {e}"),
            };
            let natives = mojang::extract_natives(&layout.minecraft, &prepared.resolved).unwrap();
            let auth = launch::Auth { name: "Steve".into(), uuid: "0".repeat(32), token: "0".into(), user_type: "legacy".into(), xuid: String::new() };
            let line = launch::build(&layout, &prepared.resolved, &prepared.java, &game, &natives, &auth, &launch::Options { heap_mb: 4096, ..Default::default() }).unwrap();
            println!("{name}: {} за {:?}, Java {} ({}), main {}, аргументов {}", prepared.version_id, started.elapsed(), prepared.java_major, prepared.java.display(), prepared.resolved.main_class, line.args.len());
            // Второй раз — без сети, по маркеру.
            let quick = std::time::Instant::now();
            prepare(&layout, &game, mc, loader, false, &Cancel::new(), &report).await.unwrap();
            println!("{name}: повторно {:?}", quick.elapsed());
        }
    }
}
