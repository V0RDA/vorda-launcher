//! Командная строка запуска Minecraft из подготовленного профиля.
use super::mojang;
use super::version::{Features, Resolved};
use super::Layout;
use crate::util::Res;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

/// Кто играет.
#[derive(Clone, Debug)]
pub struct Auth {
    pub name: String,
    /// UUID без дефисов.
    pub uuid: String,
    pub token: String,
    /// "msa" для Microsoft, "legacy" для офлайна.
    pub user_type: String,
    pub xuid: String,
}

#[derive(Clone, Debug, Default)]
pub struct Options {
    pub heap_mb: u32,
    pub server: Option<(String, u16)>,
    pub world: Option<String>,
    /// Аргументы Java от лаунчера (агент LAN, VORDA Link) — до пользовательских.
    pub extra_jvm: Vec<String>,
    pub extra_game: Vec<String>,
    /// Аргументы Java, которые вписал игрок (уже проверены).
    pub user_jvm: String,
    /// Полный экран или окно заданного размера.
    pub fullscreen: bool,
    pub window: Option<(u32, u32)>,
}

#[derive(Clone, Debug)]
pub struct CommandLine {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    /// Переменные окружения процесса игры (поверх унаследованных).
    pub env: Vec<(String, std::ffi::OsString)>,
}

/// L18 (22.11): `PATH` игры начинается с папки нативных библиотек.
///
/// LWJGL 2 (Minecraft ≤ 1.12.2) грузит OpenAL через `LoadLibraryA`, а путь переводит в байты по `file.encoding`.
/// Мы запускаем с `-Dfile.encoding=UTF-8`, и путь с кириллицей (`C:\Users\Игорь\AppData\…` — папка по умолчанию)
/// превращается в мусор: «Could not locate OpenAL library», игра идёт без звука при громкости 100.
/// Последняя попытка LWJGL 2 — просто имя `OpenAL64.dll`, его Windows ищет по `PATH` сама, в Юникоде.
/// LWJGL 3 (1.13+) грузит по полному пути через `LoadLibraryW`, ему лишняя папка в `PATH` не мешает.
pub fn natives_path_env(natives: &Path, inherited: Option<std::ffi::OsString>) -> Option<std::ffi::OsString> {
    let mut parts = vec![natives.to_path_buf()];
    if let Some(rest) = inherited {
        parts.extend(std::env::split_paths(&rest).filter(|p| p != natives));
    }
    std::env::join_paths(parts).ok()
}

const GC: &[&str] = &[
    "-XX:+UnlockExperimentalVMOptions",
    "-XX:+UseG1GC",
    "-XX:G1NewSizePercent=20",
    "-XX:G1ReservePercent=20",
    "-XX:MaxGCPauseMillis=50",
    "-XX:G1HeapRegionSize=32M",
];

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Подстановка `${name}`; неизвестные переменные заменяются пустой строкой, как в официальном лаунчере.
pub fn substitute(template: &str, values: &BTreeMap<&str, String>) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        match after.find('}') {
            Some(end) => {
                out.push_str(values.get(&after[..end]).map(String::as_str).unwrap_or(""));
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// Classpath: библиотеки в порядке профиля (ребёнок первым), без дублей, клиент — последним.
pub fn classpath(layout: &Layout, resolved: &Resolved) -> Vec<PathBuf> {
    let libraries = layout.minecraft.join("libraries");
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for library in &resolved.libraries {
        if let Some(file) = library.artifact() {
            let path = libraries.join(&file.path);
            if seen.insert(path.clone()) {
                out.push(path);
            }
        }
    }
    let jar = layout.minecraft.join("versions").join(&resolved.jar_id).join(format!("{}.jar", resolved.jar_id));
    if seen.insert(jar.clone()) {
        out.push(jar);
    }
    out
}

pub fn build(
    layout: &Layout,
    resolved: &Resolved,
    java: &Path,
    game_dir: &Path,
    natives: &Path,
    auth: &Auth,
    options: &Options,
) -> Res<CommandLine> {
    if resolved.main_class.is_empty() {
        return Err("В профиле версии не указан главный класс.".into());
    }
    let cp = classpath(layout, resolved);
    if let Some(missing) = cp.iter().find(|p| !p.is_file()) {
        return Err(format!(
            "Не хватает файла {}. Нажми «Починить».",
            missing.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
        ));
    }
    let (assets, legacy_assets) = mojang::assets_root(&layout.minecraft, game_dir, resolved);
    let index_name = resolved.asset_index.as_ref().map(|i| i.id.clone()).unwrap_or_else(|| resolved.assets.clone());
    let features = Features {
        quick_play_multiplayer: options.server.is_some(),
        quick_play_singleplayer: options.world.is_some() && options.server.is_none(),
    };
    let server = options.server.as_ref().map(|(h, p)| format!("{h}:{p}")).unwrap_or_default();
    let values: BTreeMap<&str, String> = BTreeMap::from([
        ("auth_player_name", auth.name.clone()),
        ("auth_uuid", auth.uuid.clone()),
        ("auth_access_token", auth.token.clone()),
        ("auth_session", format!("token:{}:{}", auth.token, auth.uuid)),
        ("auth_xuid", auth.xuid.clone()),
        ("clientid", String::new()),
        ("user_type", auth.user_type.clone()),
        ("user_properties", "{}".into()),
        ("version_name", resolved.id.clone()),
        ("version_type", if resolved.kind.is_empty() { "release".into() } else { resolved.kind.clone() }),
        ("game_directory", text(game_dir)),
        ("assets_root", text(&assets)),
        ("game_assets", text(&legacy_assets)),
        ("assets_index_name", index_name),
        ("natives_directory", text(natives)),
        ("launcher_name", "VORDA".into()),
        ("launcher_version", env!("CARGO_PKG_VERSION").into()),
        ("classpath", cp.iter().map(|p| text(p)).collect::<Vec<_>>().join(crate::platform::OS.classpath_separator())),
        ("classpath_separator", crate::platform::OS.classpath_separator().into()),
        ("library_directory", text(&layout.minecraft.join("libraries"))),
        ("quickPlayMultiplayer", server.clone()),
        ("quickPlaySingleplayer", options.world.clone().unwrap_or_default()),
        ("quickPlayPath", String::new()),
        ("resolution_width", "1280".into()),
        ("resolution_height", "720".into()),
    ]);

    let heap = options.heap_mb.max(1024);
    let mut args = vec![format!("-Xms{}M", (heap / 2).min(4096)), format!("-Xmx{heap}M")];
    // Свой сборщик мусора в аргументах игрока или рецепта оптимизации — наши флаги G1 не добавляем (два GC JVM не примет).
    let own_gc = options.user_jvm.split_whitespace().chain(options.extra_jvm.iter().map(String::as_str)).any(|a| a.starts_with("-XX:+Use") && a.ends_with("GC"));
    if !own_gc {
        args.extend(GC.iter().map(|s| s.to_string()));
    }
    args.push("-Dfile.encoding=UTF-8".into());
    args.push("-Dlog4j2.formatMsgNoLookups=true".into());
    args.extend(options.extra_jvm.iter().cloned());
    // Allow-list again at launch: settings written before it or by a modpack itself (security audit 19.11, L-M1).
    args.extend(super::safe_jvm_args(&options.user_jvm));
    if let Some(logging) = &resolved.logging {
        let config = layout.minecraft.join("assets").join("log_configs").join(&logging.file.id);
        if config.is_file() {
            args.push(logging.argument.replace("${path}", &text(&config)));
        }
    }
    if resolved.jvm_args.is_empty() {
        // Старый формат профиля (≤ 1.12.2): аргументы Java задаёт лаунчер.
        args.push("-XX:HeapDumpPath=MojangTricksIntelDriversForPerformance_javaw.exe_minecraft.exe.heapdump".into());
        args.push(format!("-Djava.library.path={}", text(natives)));
        args.push("-Dminecraft.launcher.brand=VORDA".into());
        args.push(format!("-Dminecraft.launcher.version={}", env!("CARGO_PKG_VERSION")));
        args.push("-cp".into());
        args.push(values["classpath"].clone());
    } else {
        // В аргументах Java у Forge/NeoForge `${version_name}` — имя jar-клиента в ignoreList.
        let mut jvm_values = values.clone();
        jvm_values.insert("version_name", resolved.jar_id.clone());
        for argument in &resolved.jvm_args {
            for value in argument.values(features) {
                args.push(substitute(value, &jvm_values));
            }
        }
    }
    args.push(resolved.main_class.clone());

    let mut game = Vec::new();
    if let Some(legacy) = &resolved.legacy_args {
        game.extend(legacy.split_whitespace().map(|a| substitute(a, &values)));
    } else {
        for argument in &resolved.game_args {
            for value in argument.values(features) {
                game.push(substitute(value, &values));
            }
        }
    }
    // Быстрый вход: если профиль не умеет quickPlay — старые аргументы --server/--port.
    if let Some((host, port)) = &options.server {
        if !game.iter().any(|a| a == "--quickPlayMultiplayer") {
            game.extend(["--server".into(), host.clone(), "--port".into(), port.to_string()]);
        }
    }
    // Вход в одиночный мир сразу — только там, где профиль поддерживает quickPlaySingleplayer (1.20+);
    // в старых версиях игрок попадает в меню.
    if options.fullscreen {
        if !game.iter().any(|a| a == "--fullscreen") {
            game.push("--fullscreen".into());
        }
    } else if let Some((w, h)) = options.window.filter(|(w, h)| *w >= 640 && *h >= 480) {
        if !game.iter().any(|a| a == "--width") {
            game.extend(["--width".into(), w.to_string(), "--height".into(), h.to_string()]);
        }
    }
    game.extend(options.extra_game.iter().cloned());
    args.extend(game);
    let env = natives_path_env(natives, std::env::var_os("PATH")).map(|path| vec![("PATH".to_string(), path)]).unwrap_or_default();
    Ok(CommandLine { program: java.to_path_buf(), args, cwd: game_dir.to_path_buf(), env })
}

/// Строка для журнала запуска: без токена.
pub fn describe(line: &CommandLine, token: &str) -> String {
    let joined = line
        .args
        .iter()
        .map(|a| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() })
        .collect::<Vec<_>>()
        .join(" ");
    crate::util::redact(&format!("{} {joined}", line.program.display()), &[token])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::version::{merge, VersionJson};
    use serde_json::json;

    fn fixture(dir: &Path) -> (Layout, Resolved) {
        let layout = Layout::new(dir);
        let parent: VersionJson = serde_json::from_value(json!({
            "id": "1.20.1", "mainClass": "net.minecraft.client.main.Main", "type": "release",
            "assetIndex": {"id": "5", "url": "https://piston-meta.mojang.com/5.json", "sha1": "a"},
            "downloads": {"client": {"url": "https://piston-data.mojang.com/c.jar", "sha1": "b", "size": 3}},
            "arguments": {
                "game": ["--username", "${auth_player_name}", "--uuid", "${auth_uuid}", "--accessToken", "${auth_access_token}",
                         {"rules": [{"action": "allow", "features": {"is_quick_play_multiplayer": true}}], "value": ["--quickPlayMultiplayer", "${quickPlayMultiplayer}"]}],
                "jvm": ["-Djava.library.path=${natives_directory}", "-cp", "${classpath}"]
            },
            "libraries": [{"name": "a:b:1", "downloads": {"artifact": {"path": "a/b/1/b-1.jar", "url": "https://libraries.minecraft.net/a/b/1/b-1.jar", "sha1": "c", "size": 1}}}]
        })).unwrap();
        let child: VersionJson = serde_json::from_value(json!({
            "id": "1.20.1-forge-47.2.0", "inheritsFrom": "1.20.1", "mainClass": "cpw.mods.bootstraplauncher.BootstrapLauncher",
            "arguments": {"game": ["--launchTarget", "forgeclient"], "jvm": ["-DignoreList=client-extra,${version_name}.jar"]},
            "libraries": [{"name": "net.minecraftforge:fmlloader:1.20.1-47.2.0", "downloads": {"artifact": {"path": "net/minecraftforge/fmlloader/1.20.1-47.2.0/fmlloader-1.20.1-47.2.0.jar", "url": "https://maven.minecraftforge.net/x.jar", "sha1": "d", "size": 1}}}]
        })).unwrap();
        let resolved = merge(vec![child, parent]);
        for path in classpath(&layout, &resolved) {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"x").unwrap();
        }
        (layout, resolved)
    }

    #[test]
    fn builds_forge_command_with_ignore_list_and_quick_play() {
        let dir = tempfile::tempdir().unwrap();
        let (layout, resolved) = fixture(dir.path());
        let auth = Auth { name: "Steve".into(), uuid: "0".repeat(32), token: "secret-token-123".into(), user_type: "msa".into(), xuid: String::new() };
        let options = Options { heap_mb: 6144, server: Some(("mc.playvorda.ru".into(), 25565)), ..Options::default() };
        let line = build(&layout, &resolved, Path::new("C:/java/javaw.exe"), dir.path(), dir.path(), &auth, &options).unwrap();
        let args = line.args.join(" ");
        assert!(args.starts_with("-Xms3072M -Xmx6144M"));
        assert!(args.contains("-DignoreList=client-extra,1.20.1.jar"), "{args}");
        assert!(args.contains("--quickPlayMultiplayer mc.playvorda.ru:25565"));
        assert!(!args.contains("--server"));
        let cp_index = line.args.iter().position(|a| a == "-cp").unwrap();
        let cp = &line.args[cp_index + 1];
        assert!(cp.find("fmlloader").unwrap() < cp.find("b-1.jar").unwrap());
        assert!(cp.ends_with("1.20.1.jar"));
        assert!(line.args.iter().position(|a| a == "cpw.mods.bootstraplauncher.BootstrapLauncher").unwrap() > cp_index);
        assert!(!describe(&line, "secret-token-123").contains("secret-token-123"));
    }

    #[test]
    fn missing_library_asks_for_repair() {
        let dir = tempfile::tempdir().unwrap();
        let (layout, resolved) = fixture(dir.path());
        std::fs::remove_file(classpath(&layout, &resolved)[0].clone()).unwrap();
        let auth = Auth { name: "Steve".into(), uuid: "0".repeat(32), token: "0".into(), user_type: "legacy".into(), xuid: String::new() };
        let error = build(&layout, &resolved, Path::new("j"), dir.path(), dir.path(), &auth, &Options::default()).unwrap_err();
        assert!(error.contains("Починить"));
    }

    /// L18: звук. Ресурсы — в общей папке `minecraft/assets` с индексом профиля; нативные библиотеки — первыми в PATH
    /// (LWJGL 2 иначе не найдёт OpenAL по пути с кириллицей при `-Dfile.encoding=UTF-8`).
    #[test]
    fn sound_arguments_assets_and_natives_on_path() {
        let dir = tempfile::tempdir().unwrap();
        let (layout, resolved) = fixture(dir.path());
        let natives = dir.path().join("Игрок").join("natives");
        let auth = Auth { name: "Steve".into(), uuid: "0".repeat(32), token: "0".into(), user_type: "legacy".into(), xuid: String::new() };
        let line = build(&layout, &resolved, Path::new("j"), dir.path(), &natives, &auth, &Options::default()).unwrap();
        assert!(line.args.iter().any(|a| a == &format!("-Djava.library.path={}", natives.display())));
        let path = line.env.iter().find(|(k, _)| k == "PATH").map(|(_, v)| v.clone()).expect("PATH");
        assert_eq!(std::env::split_paths(&path).next().unwrap(), natives);

        // Старый формат (1.12.2): --assetsDir ${assets_root} --assetIndex ${assets_index_name}, java.library.path ставит лаунчер.
        let old: VersionJson = serde_json::from_value(json!({
            "id": "1.12.2", "mainClass": "net.minecraft.client.main.Main", "assets": "1.12",
            "assetIndex": {"id": "1.12", "url": "https://piston-meta.mojang.com/1.12.json", "sha1": "a"},
            "downloads": {"client": {"url": "https://piston-data.mojang.com/c.jar", "sha1": "b", "size": 3}},
            "minecraftArguments": "--username ${auth_player_name} --version ${version_name} --gameDir ${game_directory} --assetsDir ${assets_root} --assetIndex ${assets_index_name} --uuid ${auth_uuid}"
        })).unwrap();
        let old = merge(vec![old]);
        for path in classpath(&layout, &old) {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"x").unwrap();
        }
        let line = build(&layout, &old, Path::new("j"), dir.path(), &natives, &auth, &Options::default()).unwrap();
        let at = |flag: &str| line.args.iter().position(|a| a == flag).map(|i| line.args[i + 1].clone()).unwrap();
        assert_eq!(at("--assetsDir"), layout.minecraft.join("assets").to_string_lossy());
        assert_eq!(at("--assetIndex"), "1.12");
        assert!(line.args.iter().any(|a| a == &format!("-Djava.library.path={}", natives.display())));

        // 1.6–1.7.2 (индекс legacy, virtual): --assetsDir ${game_assets} → assets/virtual/legacy.
        let legacy: VersionJson = serde_json::from_value(json!({
            "id": "1.7.2", "mainClass": "net.minecraft.client.main.Main", "assets": "legacy",
            "assetIndex": {"id": "legacy", "url": "https://launchermeta.mojang.com/legacy.json", "sha1": "a"},
            "downloads": {"client": {"url": "https://piston-data.mojang.com/c.jar", "sha1": "b", "size": 3}},
            "minecraftArguments": "--username ${auth_player_name} --gameDir ${game_directory} --assetsDir ${game_assets}"
        })).unwrap();
        let legacy = merge(vec![legacy]);
        for path in classpath(&layout, &legacy) {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"x").unwrap();
        }
        let line = build(&layout, &legacy, Path::new("j"), dir.path(), &natives, &auth, &Options::default()).unwrap();
        let i = line.args.iter().position(|a| a == "--assetsDir").unwrap();
        assert_eq!(line.args[i + 1], layout.minecraft.join("assets").join("virtual").join("legacy").to_string_lossy());
    }

    #[test]
    fn natives_lead_the_path_once() {
        // Пути своей ОС: в Linux «:» в C:\… — разделитель PATH, join_paths такой путь не примет (CI 27.11)
        let (n, sys, tools) = if cfg!(windows) {
            (r"C:\VORDA Launcher Lab\minecraft\natives\1.12.2", r"C:\Windows\system32", r"C:\Tools")
        } else {
            ("/home/игрок/.local/share/VORDA Launcher Lab/minecraft/natives/1.12.2", "/usr/bin", "/opt/tools")
        };
        let natives = Path::new(n);
        let inherited = std::env::join_paths([Path::new(sys), natives, Path::new(tools)]).unwrap();
        let path = natives_path_env(natives, Some(inherited)).unwrap();
        let parts: Vec<_> = std::env::split_paths(&path).collect();
        assert_eq!(parts, [natives.to_path_buf(), PathBuf::from(sys), PathBuf::from(tools)]);
        assert_eq!(natives_path_env(natives, None).unwrap(), natives.as_os_str());
    }

    #[test]
    fn substitution() {
        let values = BTreeMap::from([("a", "1".to_string())]);
        assert_eq!(substitute("x${a}y${b}z", &values), "x1yz");
        assert_eq!(substitute("${a", &values), "${a");
    }
}
