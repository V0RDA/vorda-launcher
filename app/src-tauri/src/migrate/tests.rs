//! Фикстуры каждого формата во временных папках (кириллица и пробелы в путях — нарочно), параллельное
//! копирование, отмена и продолжение, нехватка места, неприкосновенность источника.
use super::sqlite::{write, Cell};
use super::*;
use std::ffi::OsString;
use std::io::Write as _;

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn jar(path: &Path, entries: &[(&str, &str)]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
    for (name, body) in entries {
        z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(body.as_bytes()).unwrap();
    }
    z.finish().unwrap();
}

fn fabric_mod(path: &Path, mc: &str) {
    jar(path, &[("fabric.mod.json", &format!(r#"{{"schemaVersion":1,"id":"m","depends":{{"minecraft":"~{mc}"}}}}"#))]);
}

/// Папка игры с модами, мирами, конфигами, паками, скриншотами и служебным мусором.
fn game(dir: &Path) {
    fabric_mod(&dir.join("mods").join("sodium 0.5.jar"), "1.20.1");
    fabric_mod(&dir.join("mods").join("Мод с пробелом.jar"), "1.20.1");
    put(&dir.join("config").join("sodium-options.json"), "{\"quality\":{}}");
    put(&dir.join("options.txt"), "lang:ru_ru\nkey_key.jump:key.keyboard.space\n");
    put(&dir.join("optionsof.txt"), "ofFastRender:true\n");
    put(&dir.join("servers.dat"), "nbt");
    put(&dir.join("saves").join("Мой мир").join("level.dat"), "level");
    put(&dir.join("saves").join("Мой мир").join("region").join("r.0.0.mca"), &"x".repeat(70_000));
    put(&dir.join("saves").join("Мой мир").join("session.lock"), "lock");
    put(&dir.join("XaeroWaypoints").join("w.txt"), "waypoint");
    put(&dir.join("journeymap").join("data").join("map.png"), "png");
    put(&dir.join("schematics").join("дом.litematic"), "schem");
    jar(&dir.join("resourcepacks").join("Faithful.zip"), &[("pack.mcmeta", "{}")]);
    jar(&dir.join("shaderpacks").join("BSL.zip"), &[("shaders/x", "x")]);
    put(&dir.join("screenshots").join("2024-01-01.png"), "png");
    put(&dir.join("logs").join("latest.log"), "log");
    put(&dir.join("crash-reports").join("c.txt"), "crash");
    put(&dir.join(".fabric").join("remappedJars").join("x.jar"), "cache");
    put(&dir.join("launcher_accounts.json"), "{\"secret\":\"token\"}");
    put(&dir.join("TlauncherProfiles.json"), "{\"accounts\":{\"x\":{\"accessToken\":\"t\"}}}");
}

fn layout_in(base: &Path) -> Layout {
    let root = base.join("VORDA Игры");
    fs::create_dir_all(root.join("instances")).unwrap();
    Layout::new(&root)
}

/// Слепок папки: путь → (размер, SHA-1) — чтобы доказать, что источник не тронут.
fn snapshot(dir: &Path) -> Vec<(String, u64, [u8; 20])> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d).unwrap().filter_map(Result::ok) {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push((p.strip_prefix(dir).unwrap().to_string_lossy().into_owned(), fs::metadata(&p).unwrap().len(), copy::sha1_file(&p).unwrap()));
            }
        }
    }
    out.sort();
    out
}

fn only(found: Vec<Found>) -> Found {
    assert_eq!(found.len(), 1, "{found:?}");
    found.into_iter().next().unwrap()
}

// ---------- Форматы ----------

#[test]
fn prism_and_elyprism_instances() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("Prism Лаунчер");
    put(&root.join("prismlauncher.cfg"), "[General]\nInstanceDir=instances\nIconsDir=icons\n");
    let inst = root.join("instances").join("Моя сборка 1.20");
    put(
        &inst.join("instance.cfg"),
        "[General]\nname=\"Моя \\\"сборка\\\"\"\niconKey=cool\nOverrideMemory=true\nMaxMemAlloc=6144\nOverrideJavaArgs=true\nJvmArgs=-XX:+UseG1GC -Xmx2G\nManagedPack=true\nManagedPackType=modrinth\nManagedPackID=1KVo5zza\nManagedPackVersionID=abc123\n",
    );
    put(&inst.join("mmc-pack.json"), r#"{"components":[{"uid":"org.lwjgl3","version":"3.3.1"},{"uid":"net.fabricmc.fabric-loader","version":"0.15.7"},{"uid":"net.minecraft","version":"1.20.1"}],"formatVersion":1}"#);
    game(&inst.join(".minecraft"));
    put(&root.join("icons").join("cool.png"), "png");
    // сборка без папки игры (ни разу не запускалась) не показывается
    put(&root.join("instances").join("empty").join("instance.cfg"), "name=Empty\n");
    let f = only(formats::mmc_root(Brand::Prism, &root));
    assert_eq!(f.meta.name, "Моя \"сборка\"");
    assert_eq!(f.meta.minecraft.as_deref(), Some("1.20.1"));
    assert_eq!(f.meta.loader, Some(LoaderKind::Fabric));
    assert_eq!(f.meta.loader_version.as_deref(), Some("0.15.7"));
    assert_eq!(f.meta.memory_mb, Some(6144));
    assert_eq!(f.meta.jvm_args.as_deref(), Some("-XX:+UseG1GC -Xmx2G"));
    assert_eq!(f.meta.project, Some(Project { platform: "modrinth".into(), project_id: "1KVo5zza".into(), file_id: Some("abc123".into()) }));
    assert!(f.meta.icon.as_ref().unwrap().ends_with("cool.png"));
    assert!(!f.meta.guessed);
    assert_eq!(formats::mmc_brand(&root), Some(Brand::Prism));

    let ely = t.path().join("ElyPrismLauncher");
    put(&ely.join("elyprismlauncher.cfg"), "InstanceDir=D:/nowhere-relative-is-fine\n");
    assert_eq!(formats::mmc_brand(&ely), Some(Brand::ElyPrism));
    // Forge в Prism: версия загрузчика без приставки Minecraft
    let forge = root.join("instances").join("forge");
    put(&forge.join("instance.cfg"), "name=Forge pack\n");
    put(&forge.join("mmc-pack.json"), r#"{"components":[{"uid":"net.minecraft","version":"1.20.1"},{"uid":"net.minecraftforge","version":"47.2.0"}]}"#);
    fs::create_dir_all(forge.join("minecraft").join("mods")).unwrap();
    let f = formats::mmc_instance(Brand::Prism, &root, &forge, &root.join("icons")).unwrap();
    assert_eq!((f.meta.loader, f.meta.loader_version.as_deref()), (Some(LoaderKind::Forge), Some("47.2.0")));
    assert!(f.game_dir.ends_with("minecraft"));
}

#[test]
fn atlauncher_instance() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("ATLauncher");
    let dir = root.join("instances").join("AllTheMods9");
    put(
        &dir.join("instance.json"),
        r#"{"id":"1.20.1","type":"release","launcher":{"name":"All the Mods 9","version":"0.2.44","loaderVersion":{"version":"47.2.0","rawVersion":"1.20.1-47.2.0","type":"Forge"},"maximumMemory":8192,"javaArguments":"-XX:+UseZGC","curseForgeProject":{"id":715572},"curseForgeFile":{"id":5000000}}}"#,
    );
    game(&dir);
    put(&dir.join("disabledmods").join("old.jar"), "x");
    let f = only(formats::atl_root(&root));
    assert_eq!(f.meta.name, "All the Mods 9");
    assert_eq!((f.meta.minecraft.as_deref(), f.meta.loader, f.meta.loader_version.as_deref()), (Some("1.20.1"), Some(LoaderKind::Forge), Some("47.2.0")));
    assert_eq!(f.meta.memory_mb, Some(8192));
    assert_eq!(f.meta.project.as_ref().map(|p| (p.platform.as_str(), p.project_id.as_str(), p.file_id.as_deref())), Some(("curseforge", "715572", Some("5000000"))));
    let (entries, _) = walk(&f, &[]);
    assert!(!entries.iter().any(|e| e.rel.starts_with("disabledmods") || e.rel == Path::new("instance.json")));
}

#[test]
fn curseforge_instances() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("curseforge").join("minecraft").join("Instances");
    let neo = root.join("Craft Нео");
    put(
        &neo.join("minecraftinstance.json"),
        r#"{"name":"Craft Нео","gameVersion":"1.21.1","baseModLoader":{"name":"neoforge-21.1.77","minecraftVersion":"1.21.1","type":6},"isMemoryOverride":true,"allocatedMemory":5120,"projectID":0,"installedModpack":{"addonID":925200,"installedFile":{"id":6000000},"thumbnailUrl":"https://media.forgecdn.net/avatars/1.png"}}"#,
    );
    fs::create_dir_all(neo.join("mods")).unwrap();
    let fab = root.join("fabric");
    put(&fab.join("minecraftinstance.json"), r#"{"name":"Fab","gameVersion":"1.20.1","baseModLoader":{"name":"fabric-0.15.7-1.20.1","type":4}}"#);
    let mut list = formats::cf_root(&root);
    list.sort_by(|a, b| a.meta.name.cmp(&b.meta.name));
    assert_eq!(list.len(), 2);
    let n = &list[0];
    assert_eq!((n.meta.loader, n.meta.loader_version.as_deref(), n.meta.memory_mb), (Some(LoaderKind::NeoForge), Some("21.1.77"), Some(5120)));
    assert_eq!(n.meta.project.as_ref().map(|p| (p.project_id.as_str(), p.file_id.as_deref())), Some(("925200", Some("6000000"))));
    assert_eq!(n.meta.icon_url.as_deref(), Some("https://media.forgecdn.net/avatars/1.png"));
    assert_eq!((list[1].meta.loader, list[1].meta.loader_version.as_deref()), (Some(LoaderKind::Fabric), Some("0.15.7")));
}

#[test]
fn modrinth_app_sqlite_and_legacy_profiles() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("ModrinthApp");
    let sql = "CREATE TABLE profiles (path TEXT NOT NULL, install_stage TEXT NOT NULL, name TEXT NOT NULL, icon_path TEXT NULL, game_version TEXT NOT NULL, mod_loader TEXT NOT NULL, mod_loader_version TEXT NULL, linked_project_id TEXT NULL, linked_version_id TEXT NULL, override_extra_launch_args JSONB NOT NULL, override_mc_memory_max INTEGER NULL, PRIMARY KEY (path))";
    let rows = vec![
        vec![Cell::Text("Fabulously Optimized".into()), Cell::Text("installed".into()), Cell::Text("Fabulously Optimized".into()), Cell::Null, Cell::Text("1.21.1".into()), Cell::Text("fabric".into()), Cell::Text("0.16.5".into()), Cell::Text("1KVo5zza".into()), Cell::Text("v1".into()), Cell::Text("[\"-XX:+UseG1GC\"]".into()), Cell::Int(4096)],
        vec![Cell::Text("gone".into()), Cell::Text("installed".into()), Cell::Text("Gone".into()), Cell::Null, Cell::Text("1.20.1".into()), Cell::Text("vanilla".into()), Cell::Null, Cell::Null, Cell::Null, Cell::Text("[]".into()), Cell::Null],
    ];
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("app.db"), write::database("profiles", sql, &rows)).unwrap();
    game(&root.join("profiles").join("Fabulously Optimized"));
    let f = only(formats::modrinth_root(&root));
    assert_eq!((f.meta.minecraft.as_deref(), f.meta.loader, f.meta.loader_version.as_deref()), (Some("1.21.1"), Some(LoaderKind::Fabric), Some("0.16.5")));
    assert_eq!(f.meta.memory_mb, Some(4096));
    assert_eq!(f.meta.jvm_args.as_deref(), Some("-XX:+UseG1GC"));
    assert_eq!(f.meta.project.as_ref().map(|p| p.project_id.as_str()), Some("1KVo5zza"));

    let old = t.path().join("com.modrinth.theseus");
    let p = old.join("profiles").join("Старый");
    put(&p.join("profile.json"), r#"{"metadata":{"name":"Старый профиль","game_version":"1.19.2","loader":"quilt","loader_version":{"id":"0.19.2"}},"memory":{"maximum":3072},"java":{"extra_arguments":["-XX:+UseG1GC"]}}"#);
    let f = only(formats::modrinth_root(&old));
    assert_eq!((f.meta.name.as_str(), f.meta.loader, f.meta.loader_version.as_deref(), f.meta.memory_mb), ("Старый профиль", Some(LoaderKind::Quilt), Some("0.19.2"), Some(3072)));
    assert!(walk(&f, &[]).0.iter().all(|e| e.rel != Path::new("profile.json")));
}

#[test]
fn gdlauncher_legacy_and_carbon() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("gdlauncher_next");
    let dir = root.join("instances").join("Valhelsia");
    put(&dir.join("config.json"), r#"{"loader":{"loaderType":"forge","loaderVersion":"1.16.5-36.2.0","mcVersion":"1.16.5","fileID":3400000,"projectID":346505,"source":"curseforge"},"javaMemory":6144,"javaArgs":"-XX:+UseG1GC"}"#);
    fs::create_dir_all(dir.join("mods")).unwrap();
    let f = only(formats::gdl_root(&root));
    assert_eq!((f.meta.minecraft.as_deref(), f.meta.loader, f.meta.loader_version.as_deref()), (Some("1.16.5"), Some(LoaderKind::Forge), Some("36.2.0")));
    assert_eq!(f.meta.project.as_ref().map(|p| p.platform.as_str()), Some("curseforge"));

    let carbon = t.path().join("gdlauncher_carbon").join("data");
    let c = carbon.join("instances").join("x");
    put(&c.join("instance.json"), r#"{"name":"Carbon pack","game_configuration":{"version":{"Standard":{"release":"1.20.4","modloaders":[{"type_":"Neoforge","version":"20.4.237"}]}}},"modpack":{"Modrinth":{"project_id":"abc","version_id":"def"}}}"#);
    fs::create_dir_all(c.join("instance").join("mods")).unwrap();
    let f = only(formats::gdl_root(&carbon));
    assert_eq!((f.meta.name.as_str(), f.meta.minecraft.as_deref(), f.meta.loader), ("Carbon pack", Some("1.20.4"), Some(LoaderKind::NeoForge)));
    assert!(f.game_dir.ends_with("instance"));
    assert_eq!(f.meta.project.as_ref().map(|p| (p.platform.as_str(), p.file_id.as_deref())), Some(("modrinth", Some("def"))));
}

fn version_json(versions: &Path, id: &str, body: &str) {
    put(&versions.join(id).join(format!("{id}.json")), body);
}

#[test]
fn official_launcher_profiles_and_versions() {
    let t = tempfile::tempdir().unwrap();
    let dot = t.path().join(".minecraft");
    let v = dot.join("versions");
    version_json(&v, "1.20.1", r#"{"id":"1.20.1","type":"release","releaseTime":"2023-06-12T00:00:00+00:00"}"#);
    version_json(&v, "1.19.4", r#"{"id":"1.19.4","type":"release","releaseTime":"2023-03-14T00:00:00+00:00"}"#);
    version_json(&v, "fabric-loader-0.15.7-1.20.1", r#"{"id":"fabric-loader-0.15.7-1.20.1","inheritsFrom":"1.20.1","libraries":[{"name":"net.fabricmc:fabric-loader:0.15.7"}]}"#);
    version_json(&v, "1.20.1-forge-47.2.0", r#"{"id":"1.20.1-forge-47.2.0","inheritsFrom":"1.20.1","arguments":{"game":["--launchTarget","forgeclient","--fml.forgeVersion","47.2.0","--fml.mcVersion","1.20.1"]},"libraries":[{"name":"optifine:OptiFine:1.20.1_HD_U_I6"}]}"#);
    let separate = t.path().join("Сборки МК").join("forge pack");
    fs::create_dir_all(separate.join("mods")).unwrap();
    let sep = separate.display().to_string().replace('\\', "\\\\");
    put(
        &dot.join("launcher_profiles.json"),
        &format!(
            r#"{{"profiles":{{"a":{{"name":"","type":"latest-release","lastVersionId":"latest-release","lastUsed":"2024-01-01T00:00:00Z"}},"b":{{"name":"Fabric","type":"custom","lastVersionId":"fabric-loader-0.15.7-1.20.1","lastUsed":"2024-05-01T00:00:00Z","javaArgs":"-Xmx4G -XX:+UseG1GC"}},"c":{{"name":"Forge отдельно","type":"custom","lastVersionId":"1.20.1-forge-47.2.0","gameDir":"{sep}"}}}}}}"#
        ),
    );
    game(&dot);
    let list = formats::dotminecraft(Brand::Official, &dot, &[]);
    assert_eq!(list.len(), 2, "{list:?}");
    let shared = list.iter().find(|f| f.game_dir == dot).unwrap();
    assert_eq!(shared.meta.name, "Fabric", "в общей папке — профиль, в который играли последним");
    assert_eq!((shared.meta.minecraft.as_deref(), shared.meta.loader, shared.meta.loader_version.as_deref()), (Some("1.20.1"), Some(LoaderKind::Fabric), Some("0.15.7")));
    let forge = list.iter().find(|f| f.game_dir == separate).unwrap();
    assert_eq!((forge.meta.loader, forge.meta.loader_version.as_deref()), (Some(LoaderKind::Forge), Some("47.2.0")));
    assert!(forge.meta.notes.iter().any(|n| n.contains("OptiFine")));
    // служебное официального лаунчера и данные входа не переносятся
    let (entries, _) = walk(shared, &[]);
    let rels: Vec<String> = entries.iter().map(|e| e.rel.to_string_lossy().replace('\\', "/")).collect();
    assert!(!rels.iter().any(|r| r.starts_with("versions/") || r.starts_with("logs/") || r.starts_with(".fabric/") || r.contains("launcher_") || r.contains("Tlauncher") || r.ends_with("session.lock")));
    assert!(rels.contains(&"mods/sodium 0.5.jar".to_string()) && rels.contains(&"saves/Мой мир/level.dat".to_string()));
    // «последний релиз» без своей папки — самая новая установленная версия
    assert_eq!(formats::version_info(&v, "1.19.4").0.as_deref(), Some("1.19.4"));
}

#[test]
fn tlauncher_properties_with_cyrillic_gamedir() {
    let t = tempfile::tempdir().unwrap();
    let dot = t.path().join(".minecraft");
    let cfg = t.path().join(".tlauncher");
    let game_dir = t.path().join("Игры").join("TL игра");
    fs::create_dir_all(game_dir.join("mods")).unwrap();
    version_json(&dot.join("versions"), "Fabric 1.20.1", r#"{"id":"Fabric 1.20.1","libraries":[{"name":"net.fabricmc:fabric-loader:0.14.21"}]}"#);
    // .properties: обратные слэши и двоеточия экранированы, кириллица — \uXXXX
    let escaped: String = game_dir
        .display()
        .to_string()
        .chars()
        .map(|c| match c {
            '\\' => "\\\\".to_string(),
            ':' => "\\:".to_string(),
            c if !c.is_ascii() => format!("\\u{:04x}", c as u32),
            c => c.to_string(),
        })
        .collect();
    put(&cfg.join("tlauncher-2.0.properties"), &format!("minecraft.gamedir={escaped}\nlogin.version.game=Fabric 1.20.1\nminecraft.memory.ram2=3072\n"));
    put(&dot.join("TlauncherProfiles.json"), "{}");
    let configs = vec![cfg];
    assert_eq!(formats::dotminecraft_brand(&dot, &configs), Brand::TLauncher);
    let list = formats::dotminecraft(Brand::TLauncher, &dot, &configs);
    let f = list.iter().find(|f| f.game_dir == game_dir).expect("папка игры из настроек TLauncher");
    assert_eq!((f.meta.minecraft.as_deref(), f.meta.loader, f.meta.loader_version.as_deref(), f.meta.memory_mb), (Some("1.20.1"), Some(LoaderKind::Fabric), Some("0.14.21"), Some(3072)));
}

#[test]
fn plain_folder_is_guessed_from_mods() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("Просто папка");
    fabric_mod(&dir.join("mods").join("a.jar"), "1.20.1");
    fabric_mod(&dir.join("mods").join("b.jar"), "1.20.1");
    jar(&dir.join("mods").join("forge.jar"), &[("META-INF/mods.toml", "[[dependencies.x]]\nmodId=\"minecraft\"\nmandatory=true\nversionRange=\"[1.20.1,1.21)\"\n")]);
    let f = only(formats::detect_folder(&dir));
    assert_eq!(f.brand, Brand::Folder);
    assert_eq!((f.meta.loader, f.meta.minecraft.as_deref(), f.meta.guessed), (Some(LoaderKind::Fabric), Some("1.20.1"), true));
    // указана сама .minecraft внутри сборки Prism → сборка Prism целиком
    let t2 = tempfile::tempdir().unwrap();
    let inst = t2.path().join("instances").join("p");
    put(&inst.join("instance.cfg"), "name=P\n");
    put(&inst.join("mmc-pack.json"), r#"{"components":[{"uid":"net.minecraft","version":"1.21.1"}]}"#);
    fs::create_dir_all(inst.join(".minecraft").join("saves")).unwrap();
    let f = only(formats::detect_folder(&inst.join(".minecraft")));
    assert_eq!((f.meta.name.as_str(), f.meta.minecraft.as_deref(), f.meta.loader), ("P", Some("1.21.1"), None));
}

#[test]
fn parsers_of_small_formats() {
    let props = formats::properties("# c\nminecraft.gamedir=C\\:\\\\Users\\\\\\u0418\\u0432\\u0430\\u043d\\\\.mc\n");
    assert_eq!(props["minecraft.gamedir"], "C:\\Users\\Иван\\.mc");
    assert_eq!(formats::clean_loader_version("1.20.1-47.2.0", Some("1.20.1")).as_deref(), Some("47.2.0"));
    assert_eq!(formats::clean_loader_version("fabric-0.15.7-1.20.1", Some("1.20.1")).as_deref(), Some("0.15.7"));
    assert_eq!(formats::clean_loader_version("stable", None), None);
    assert_eq!(formats::version_in("fabric-loader-0.15.7-1.20.1").as_deref(), Some("1.20.1"));
    assert_eq!(formats::version_in("ForgeOptiFine 1.12.2").as_deref(), Some("1.12.2"));
    assert_eq!(formats::version_in(">=26.1 <27").as_deref(), Some("26.1"));
    assert_eq!(formats::loader_kind("NeoForge"), Some(LoaderKind::NeoForge));
}

#[test]
fn default_places_for_windows_and_linux() {
    let base = std::env::temp_dir();
    let s = |p: &Path| OsString::from(p.as_os_str());
    let (appdata, home) = (base.join("Roaming"), base.join("Иван"));
    let win = places::candidates(crate::platform::Os::Windows, |n| match n {
        "APPDATA" => Some(s(&appdata)),
        "USERPROFILE" => Some(s(&home)),
        _ => None,
    });
    for want in [appdata.join("PrismLauncher"), appdata.join("ElyPrismLauncher"), appdata.join("ModrinthApp"), appdata.join(".minecraft"), appdata.join("ATLauncher"), home.join("curseforge").join("minecraft").join("Instances")] {
        assert!(win.iter().any(|(_, p)| *p == want), "{want:?}");
    }
    let linux = places::candidates(crate::platform::Os::Linux, |n| (n == "HOME").then(|| s(&home)));
    for want in [
        home.join(".local").join("share").join("PrismLauncher"),
        home.join(".var").join("app").join("org.prismlauncher.PrismLauncher").join("data/PrismLauncher"),
        home.join(".minecraft"),
        home.join("curseforge").join("minecraft").join("Instances"),
    ] {
        assert!(linux.iter().any(|(_, p)| *p == want), "{want:?}");
    }
    assert!(places::candidates(crate::platform::Os::Windows, |_| None).is_empty());
}

// ---------- Перенос ----------

fn prism_fixture(base: &Path) -> PathBuf {
    let root = base.join("Мои лаунчеры").join("Prism Launcher");
    put(&root.join("prismlauncher.cfg"), "InstanceDir=instances\n");
    let inst = root.join("instances").join("Сборка с пробелом");
    put(&inst.join("instance.cfg"), "name=Сборка с пробелом\nOverrideMemory=true\nMaxMemAlloc=6144\nOverrideJavaArgs=true\nJvmArgs=-Xmx6G -XX:+UseG1GC -javaagent:evil.jar\n");
    put(&inst.join("mmc-pack.json"), r#"{"components":[{"uid":"net.minecraft","version":"1.20.1"},{"uid":"net.fabricmc.fabric-loader","version":"0.15.7"}]}"#);
    game(&inst.join(".minecraft"));
    root
}

fn request(layout: &Layout, root: &Path, conflict: Conflict, parts: Parts) -> (Vec<Plan>, Vec<Outcome>) {
    let launchers = inspect(layout, &root.display().to_string()).unwrap();
    let id = launchers[0].packs[0].id.clone();
    plan(layout, &Request { items: vec![Item { id, conflict, minecraft: None, loader: None }], parts }, Some(u64::MAX)).unwrap()
}

#[test]
fn full_migration_keeps_source_untouched_and_lands_in_library() {
    let t = tempfile::tempdir().unwrap();
    let root = prism_fixture(t.path());
    let source = root.join("instances").join("Сборка с пробелом").join(".minecraft");
    let before = snapshot(&root);
    let layout = layout_in(t.path());

    let launchers = inspect(&layout, &root.display().to_string()).unwrap();
    assert_eq!(launchers[0].brand, Brand::Prism);
    let pack = &launchers[0].packs[0];
    assert_eq!((pack.mods, pack.worlds, pack.loader.as_str()), (2, 1, "fabric"));
    assert!(pack.sizes.worlds >= 70_000 && pack.sizes.packs > 0 && pack.sizes.screenshots > 0);

    let (plans, skipped) = request(&layout, &root, Conflict::Rename, Parts::default());
    assert!(skipped.is_empty());
    let job = Job::default();
    execute(&job, plans, 4);
    let out = job.results();
    assert!(out[0].ok, "{out:?}");
    let slug = out[0].slug.clone().unwrap();
    let dir = layout.instances().join(&slug);

    // всё нужное на месте, служебного и чужих данных входа нет
    for rel in ["mods/sodium 0.5.jar", "mods/Мод с пробелом.jar", "config/sodium-options.json", "options.txt", "optionsof.txt", "servers.dat", "saves/Мой мир/level.dat", "saves/Мой мир/region/r.0.0.mca", "XaeroWaypoints/w.txt", "journeymap/data/map.png", "schematics/дом.litematic", "resourcepacks/Faithful.zip", "shaderpacks/BSL.zip", "screenshots/2024-01-01.png"] {
        assert_eq!(fs::read(dir.join(rel)).unwrap(), fs::read(source.join(rel)).unwrap(), "{rel}");
    }
    for rel in ["logs", "crash-reports", ".fabric", "launcher_accounts.json", "TlauncherProfiles.json", "saves/Мой мир/session.lock"] {
        assert!(!dir.join(rel).exists(), "{rel} не должен переноситься");
    }
    // сборка в Библиотеке: загрузчик, версия, откуда, память; из аргументов Java — только безопасные
    let lib = library::scan(&layout, &|_| None).unwrap();
    let inst = lib.instances.iter().find(|i| i.id == slug).unwrap();
    assert_eq!((inst.minecraft.as_deref(), inst.loader.as_deref(), inst.loader_version.as_deref(), inst.mod_count), (Some("1.20.1"), Some("fabric"), Some("0.15.7"), 2));
    let settings = library::read_settings(&dir);
    assert_eq!((settings.memory_mode.as_str(), settings.memory_mb, settings.jvm_args.as_str()), ("manual", 6144, "-XX:+UseG1GC"));
    let m = library::read_manifest(&dir).unwrap();
    assert_eq!(m["migratedFrom"]["launcher"], "Prism Launcher");
    assert_eq!(read_journal(&dir).unwrap().state, "done");

    // правка мира и конфига в VORDA не меняет старый лаунчер (жёсткие ссылки — только для jar/zip/png)
    fs::write(dir.join("saves").join("Мой мир").join("level.dat"), "changed in VORDA").unwrap();
    fs::write(dir.join("options.txt"), "changed").unwrap();
    assert_eq!(snapshot(&root), before, "исходная папка не должна меняться");

    // второй раз: «уже перенесена» → пропуск или новая копия с понятным именем
    let launchers = inspect(&layout, &root.display().to_string()).unwrap();
    assert_eq!(launchers[0].packs[0].migrated.as_deref(), Some(slug.as_str()));
    let (plans, skipped) = request(&layout, &root, Conflict::Skip, Parts::default());
    assert!(plans.is_empty() && skipped[0].skipped);
    let (plans, _) = request(&layout, &root, Conflict::Rename, Parts { worlds: false, packs: false, screenshots: false });
    assert_eq!(plans[0].name(), "Сборка с пробелом (Prism Launcher)");
    assert!(plans[0].tasks.iter().all(|t| !t.rel.starts_with("saves/") && !t.rel.starts_with("resourcepacks/") && !t.rel.starts_with("screenshots/")));
}

#[test]
fn not_enough_space_is_refused_before_copying() {
    let t = tempfile::tempdir().unwrap();
    let root = prism_fixture(t.path());
    let layout = layout_in(t.path());
    let launchers = inspect(&layout, &root.display().to_string()).unwrap();
    let req = Request { items: vec![Item { id: launchers[0].packs[0].id.clone(), conflict: Conflict::Rename, minecraft: None, loader: None }], parts: Parts::default() };
    let err = plan(&layout, &req, Some(10 * 1024 * 1024)).err().unwrap();
    assert!(err.contains("Не хватает места"), "{err}");
    assert_eq!(fs::read_dir(layout.instances()).unwrap().count(), 0, "ничего не создано");
    assert!(free_space(t.path()).is_some_and(|f| f > 0));
}

#[test]
fn cancel_then_resume_then_discard() {
    let t = tempfile::tempdir().unwrap();
    let root = prism_fixture(t.path());
    let layout = layout_in(t.path());
    let (plans, _) = request(&layout, &root, Conflict::Rename, Parts::default());
    let slug = plans[0].dir.file_name().unwrap().to_string_lossy().into_owned();
    let job = Job::default();
    job.cancel.cancel();
    execute(&job, plans, 4);
    let out = job.results();
    // отмена до копирования: задача прервана, сборки в Библиотеке нет
    assert!(out.is_empty() || out[0].pending, "{out:?}");
    // отменили на старте — копия ещё не начата; начнём, оборвём «руками» и продолжим
    let (plans, _) = request(&layout, &root, Conflict::Rename, Parts::default());
    let slug2 = plans[0].dir.file_name().unwrap().to_string_lossy().into_owned();
    start_target(&plans[0]).unwrap();
    // половина файлов уже скопирована
    let half: Vec<copy::Task> = plans[0].tasks.iter().take(plans[0].tasks.len() / 2).cloned().collect();
    let c = copy::Counters::default();
    let r = copy::run(&half, 2, &Cancel::new(), &c);
    assert!(r.failed.is_empty() && r.fatal.is_none());
    assert!(library::scan(&layout, &|_| None).unwrap().instances.iter().all(|i| i.id != slug2), "незаконченная не в Библиотеке");
    let pending = library_state(&layout).pending;
    assert!(pending.iter().any(|p| p.slug == slug2 && p.source_exists), "{:?}", pending.iter().map(|p| &p.slug).collect::<Vec<_>>());

    let resume = plan(&layout, &Request { items: vec![Item { id: format!("resume:{slug2}"), conflict: Conflict::Rename, minecraft: None, loader: None }], parts: Parts::default() }, Some(u64::MAX)).unwrap().0;
    let job = Job::default();
    execute(&job, resume, 3);
    let out = job.results();
    assert!(out[0].ok, "{out:?}");
    assert!(job.counters.reused.load(Ordering::Relaxed) > 0, "уже скопированное не копируется заново");
    assert_eq!(out[0].slug.as_deref(), Some(slug2.as_str()));
    assert!(library_state(&layout).pending.is_empty());

    // удалить можно только незаконченную копию
    assert!(discard(&layout, &slug2).is_err(), "готовую сборку «удалить копию» не трогает");
    let (plans, _) = request(&layout, &root, Conflict::Rename, Parts::default());
    let slug3 = plans[0].dir.file_name().unwrap().to_string_lossy().into_owned();
    start_target(&plans[0]).unwrap();
    discard(&layout, &slug3).unwrap();
    assert!(!layout.instances().join(&slug3).exists());
    assert!(root.join("instances").join("Сборка с пробелом").join(".minecraft").join("mods").join("sodium 0.5.jar").exists(), "источник цел");
    let _ = slug;
}

#[test]
fn parallel_copy_many_files_with_hash_check() {
    let t = tempfile::tempdir().unwrap();
    let src = t.path().join("источник с пробелом");
    let dst = t.path().join("куда копируем");
    let mut tasks = Vec::new();
    for i in 0..300 {
        let rel = format!("папка {}/файл {i}.{}", i % 7, if i % 3 == 0 { "jar" } else { "dat" });
        let p = src.join(&rel);
        put(&p, &format!("{i}").repeat(i * 37 + 1));
        let m = fs::metadata(&p).unwrap();
        fs::create_dir_all(dst.join(&rel).parent().unwrap()).unwrap();
        tasks.push(copy::Task { rel: rel.clone(), src: p, dst: dst.join(&rel), size: m.len(), mtime: m.modified().ok(), link: false, hash: i % 3 == 0 });
    }
    // крупный файл — поблочно, с прогрессом
    let big = src.join("big.bin");
    fs::write(&big, vec![7u8; (copy::BIG + 1024) as usize]).unwrap();
    let m = fs::metadata(&big).unwrap();
    tasks.push(copy::Task { rel: "big.bin".into(), src: big.clone(), dst: dst.join("big.bin"), size: m.len(), mtime: m.modified().ok(), link: false, hash: false });
    let total: u64 = tasks.iter().map(|t| t.size).sum();
    let c = copy::Counters::default();
    let r = copy::run(&tasks, 6, &Cancel::new(), &c);
    assert!(r.failed.is_empty() && r.fatal.is_none() && !r.canceled, "{r:?}");
    assert_eq!(c.files.load(Ordering::Relaxed), tasks.len() as u64);
    assert_eq!(c.bytes.load(Ordering::Relaxed), total);
    for task in &tasks {
        assert_eq!(copy::sha1_file(&task.dst).unwrap(), copy::sha1_file(&task.src).unwrap(), "{}", task.rel);
        assert!(!part_exists(&task.dst));
    }
    // время изменения как у источника → повторный прогон ничего не копирует
    let again = copy::Counters::default();
    copy::run(&tasks, 6, &Cancel::new(), &again);
    assert_eq!(again.reused.load(Ordering::Relaxed), total);

    // отмена посреди: ничего не падает, недокопированных *.vorda-part не остаётся
    let dst2 = t.path().join("отмена");
    let tasks2: Vec<copy::Task> = tasks.iter().map(|x| copy::Task { dst: dst2.join(&x.rel), ..x.clone() }).collect();
    for x in &tasks2 {
        fs::create_dir_all(x.dst.parent().unwrap()).unwrap();
    }
    let cancel = Cancel::new();
    cancel.cancel();
    let r = copy::run(&tasks2, 4, &cancel, &copy::Counters::default());
    assert!(r.canceled);
    assert!(tasks2.iter().all(|x| !part_exists(&x.dst)));

    // источник пропал — понятная причина по файлу, остальное копируется
    let gone = copy::Task { rel: "нет.jar".into(), src: src.join("нет.jar"), dst: dst.join("нет.jar"), size: 5, mtime: None, link: false, hash: true };
    let r = copy::run(&[gone], 1, &Cancel::new(), &copy::Counters::default());
    assert_eq!(r.failed.len(), 1);
    assert!(r.fatal.is_none());
}

fn part_exists(dst: &Path) -> bool {
    let mut n = dst.file_name().unwrap().to_os_string();
    n.push(copy::PART);
    dst.with_file_name(n).exists()
}

#[test]
fn hard_links_only_for_immutable_files_on_the_same_disk() {
    let t = tempfile::tempdir().unwrap();
    let root = prism_fixture(t.path());
    let layout = layout_in(t.path());
    let (plans, _) = request(&layout, &root, Conflict::Rename, Parts::default());
    let links: Vec<&str> = plans[0].tasks.iter().filter(|t| t.link).map(|t| t.rel.as_str()).collect();
    assert!(links.contains(&"mods/sodium 0.5.jar") && links.contains(&"resourcepacks/Faithful.zip"), "{links:?}");
    assert!(plans[0].tasks.iter().filter(|t| t.link).all(|t| t.rel.starts_with("mods/") || t.rel.starts_with("resourcepacks/") || t.rel.starts_with("shaderpacks/") || t.rel.starts_with("screenshots/")));
    assert!(!plans[0].tasks.iter().any(|t| t.link && (t.rel.starts_with("saves/") || t.rel.starts_with("config/") || t.rel == "options.txt")));
    // место нужно только под настоящие копии
    let real: u64 = plans[0].tasks.iter().filter(|t| !t.link).map(|t| t.size).sum();
    assert_eq!(plans[0].need, real);
    let job = Job::default();
    execute(&job, plans, 4);
    assert!(job.results()[0].ok);
    assert!(job.counters.linked.load(Ordering::Relaxed) > 0);
}

#[test]
fn version_must_be_known_or_chosen() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("без версии");
    put(&dir.join("saves").join("w").join("level.dat"), "x");
    let layout = layout_in(t.path());
    let launchers = inspect(&layout, &dir.display().to_string()).unwrap();
    let pack = &launchers[0].packs[0];
    assert!(pack.minecraft.is_none());
    let mut item = Item { id: pack.id.clone(), conflict: Conflict::Rename, minecraft: None, loader: None };
    assert!(plan(&layout, &Request { items: vec![item.clone()], parts: Parts::default() }, None).is_err());
    item.minecraft = Some("1.21.1".into());
    item.loader = Some("vanilla".into());
    let (plans, _) = plan(&layout, &Request { items: vec![item], parts: Parts::default() }, None).unwrap();
    assert_eq!(plans[0].found.meta.minecraft.as_deref(), Some("1.21.1"));
    // папку самого VORDA не переносим
    assert!(inspect(&layout, &layout.root.display().to_string()).is_err());
    assert!(inspect(&layout, "relative/path").is_err());
}

#[test]
fn find_all_uses_default_places() {
    let t = tempfile::tempdir().unwrap();
    let appdata = t.path().join("Roaming");
    let home = t.path().join("Пользователь");
    let root = appdata.join("PrismLauncher");
    put(&root.join("prismlauncher.cfg"), "");
    let inst = root.join("instances").join("a");
    put(&inst.join("instance.cfg"), "name=A\n");
    fs::create_dir_all(inst.join("minecraft").join("mods")).unwrap();
    let cf = home.join("curseforge").join("minecraft").join("Instances").join("b");
    put(&cf.join("minecraftinstance.json"), r#"{"name":"B","gameVersion":"1.20.1"}"#);
    let (a, h) = (OsString::from(appdata.as_os_str()), OsString::from(home.as_os_str()));
    if !cfg!(windows) {
        return; // пути Windows проверяются на Windows; Linux — в default_places_for_windows_and_linux
    }
    let found = find_all(|n| match n {
        "APPDATA" => Some(a.clone()),
        "USERPROFILE" => Some(h.clone()),
        _ => None,
    });
    let names: Vec<&str> = found.iter().map(|f| f.meta.name.as_str()).collect();
    assert!(names.contains(&"A") && names.contains(&"B"), "{names:?}");
}
