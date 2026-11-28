//! Minecraft 1.7.10 + Forge 10.13.4.1614 (OWNER-22-11, L24): старый установщик с `versionInfo`, библиотеки
//! scala/typesafe с `checksums`, LWJGL 2 с нативами, Java 8, ресурсы по индексу 1.7.10.
//!
//! Фикстуры — настоящие файлы (22.11.2026): `install_profile.json` из
//! `maven.minecraftforge.net/.../forge-1.7.10-10.13.4.1614-1.7.10-installer.jar` и профиль 1.7.10 из манифеста Mojang.
//! Живая подготовка без запуска игры: `VORDA_TEST_ROOT=папка cargo test --test legacy_1710 -- --ignored --nocapture`.

use serde_json::Value;
use std::path::{Path, PathBuf};
use vorda_core::runtime::version::{self, Library, VersionJson};

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("legacy-1.7.10").join(name);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn forge_profile() -> VersionJson {
    let profile = fixture("forge-10.13.4.1614-install_profile.json");
    serde_json::from_value(profile["versionInfo"].clone()).expect("versionInfo читается как профиль версии")
}

fn vanilla() -> VersionJson {
    serde_json::from_value(fixture("1.7.10.json")).unwrap()
}

#[test]
fn old_installer_profile_is_the_version_profile() {
    let profile = fixture("forge-10.13.4.1614-install_profile.json");
    // Ветка «старый формат» в loaders::install_forge: есть install.path/filePath и versionInfo.
    assert_eq!(profile["install"]["path"], "net.minecraftforge:forge:1.7.10-10.13.4.1614-1.7.10");
    assert_eq!(profile["install"]["filePath"], "forge-1.7.10-10.13.4.1614-1.7.10-universal.jar");
    let id = profile["versionInfo"]["id"].as_str().unwrap();
    assert_eq!(id, "1.7.10-Forge10.13.4.1614-1.7.10");
    assert!(version::valid_version_id(id));
    assert_eq!(version::maven_path("net.minecraftforge:forge:1.7.10-10.13.4.1614-1.7.10").unwrap(), PathBuf::from("net/minecraftforge/forge/1.7.10-10.13.4.1614-1.7.10/forge-1.7.10-10.13.4.1614-1.7.10.jar"));
    assert_eq!(forge_profile().inherits_from.as_deref(), Some("1.7.10"));
}

#[test]
fn forge_on_1_7_10_merges_with_vanilla() {
    let resolved = version::merge(vec![forge_profile(), vanilla()]);
    assert_eq!(resolved.id, "1.7.10-Forge10.13.4.1614-1.7.10");
    assert_eq!(resolved.main_class, "net.minecraft.launchwrapper.Launch");
    // Старые аргументы одной строкой, с твикером FML и индексом ресурсов
    let args = resolved.legacy_args.as_deref().expect("minecraftArguments");
    assert!(args.contains("--tweakClass cpw.mods.fml.common.launcher.FMLTweaker"));
    assert!(args.contains("--assetIndex ${assets_index_name}"));
    // Java 8 — из профиля Mojang (у Forge своей нет)
    assert_eq!(resolved.java.major_version, Some(8));
    assert_eq!(resolved.java.component.as_deref(), Some("jre-legacy"));
    assert_eq!(resolved.assets, "1.7.10");
    assert_eq!(resolved.asset_index.as_ref().map(|a| a.id.as_str()), Some("1.7.10"));
    // Клиент — ванильный jar 1.7.10
    assert_eq!(resolved.jar_id, "1.7.10");
    assert!(resolved.client.is_some());
}

fn lib<'a>(libs: &'a [Library], name: &str) -> &'a Library {
    libs.iter().find(|l| l.name == name).unwrap_or_else(|| panic!("нет {name}"))
}

#[test]
fn scala_and_typesafe_come_from_forge_maven_with_first_checksum() {
    let resolved = version::merge(vec![forge_profile(), vanilla()]);
    // Проверено 22.11: у всех scala/typesafe из профиля скачанный jar совпадает с первой суммой из checksums.
    for (name, sha) in [
        ("org.scala-lang:scala-library:2.11.1", "0e11da23da3eabab9f4777b9220e60d44c1aab6a"),
        ("org.scala-lang:scala-compiler:2.11.1", "56ea2e6c025e0821f28d73ca271218b8dd04926a"),
        ("com.typesafe:config:1.2.1", "f771f71fdae3df231bcd54d5ca2d57f0bf93f467"),
        ("com.typesafe.akka:akka-actor_2.11:2.3.3", "ed62e9fc709ca0f2ff1a3220daa8b70a2870078e"),
    ] {
        let a = lib(&resolved.libraries, name).artifact().unwrap();
        assert!(a.url.as_deref().unwrap().starts_with("https://maven.minecraftforge.net/"), "{name}: {:?}", a.url);
        assert_eq!(a.sha1.as_deref(), Some(sha), "{name}");
    }
    // Без checksums (плагины scala) — без проверки суммы, но с адресом Forge
    let cont = lib(&resolved.libraries, "org.scala-lang.plugins:scala-continuations-library_2.11:1.0.2").artifact().unwrap();
    assert!(cont.sha1.is_none() && cont.url.unwrap().ends_with("scala-continuations-library_2.11-1.0.2.jar"));
    // Без url — libraries.minecraft.net
    let lw = lib(&resolved.libraries, "net.minecraft:launchwrapper:1.12").artifact().unwrap();
    assert_eq!(lw.url.as_deref(), Some("https://libraries.minecraft.net/net/minecraft/launchwrapper/1.12/launchwrapper-1.12.jar"));
    // Forge новее ванили: guava 17 из профиля Forge, а не 15 от Mojang — одна библиотека, без дублей
    let guava: Vec<_> = resolved.libraries.iter().filter(|l| l.name.starts_with("com.google.guava:guava:")).collect();
    assert_eq!(guava.len(), 1);
    assert_eq!(guava[0].name, "com.google.guava:guava:17.0");
}

#[test]
fn lwjgl2_natives_resolve_for_this_os() {
    let resolved = version::merge(vec![forge_profile(), vanilla()]);
    let platform = lib(&resolved.libraries, "org.lwjgl.lwjgl:lwjgl-platform:2.9.1");
    let native = platform.native().expect("натив LWJGL 2 для текущей ОС");
    let path = native.path.to_string_lossy().replace('\\', "/");
    assert!(path.starts_with("org/lwjgl/lwjgl/lwjgl-platform/2.9.1/lwjgl-platform-2.9.1-natives-"), "{path}");
    assert!(native.url.as_deref().unwrap().starts_with("https://libraries.minecraft.net/"));
    assert!(platform.extract.as_ref().is_some_and(|e| e.exclude.iter().any(|x| x == "META-INF/")));
}

/// Настоящая подготовка 1.7.10 + Forge (сеть, ~300 МБ: клиент, ресурсы, Java 8, библиотеки) без запуска игры.
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn live_prepare_forge_1_7_10() {
    use vorda_core::runtime::{self, launch, mojang, LoaderKind, Layout, Reporter};
    let root = PathBuf::from(std::env::var("VORDA_TEST_ROOT").expect("VORDA_TEST_ROOT"));
    let layout = Layout::new(&root);
    let game = root.join("instances").join("1.7.10-forge");
    std::fs::create_dir_all(&game).unwrap();
    let report = Reporter::new(|_, _, _, _, _| {});
    let cancel = vorda_core::util::Cancel::new();
    let prepared = runtime::prepare(&layout, &game, "1.7.10", Some((LoaderKind::Forge, "10.13.4.1614".into())), false, &cancel, &report).await.unwrap_or_else(|e| panic!("1.7.10 Forge: {e}"));
    println!("версия {}, Java {} ({}), main {}", prepared.version_id, prepared.java_major, prepared.java.display(), prepared.resolved.main_class);
    assert_eq!(prepared.version_id, "1.7.10-Forge10.13.4.1614-1.7.10");
    assert_eq!(prepared.java_major, 8);
    for l in &prepared.resolved.libraries {
        if let Some(a) = l.artifact() {
            assert!(layout.minecraft.join("libraries").join(&a.path).is_file(), "не скачана {}", l.name);
        }
    }
    let natives = mojang::extract_natives(&layout.minecraft, &prepared.resolved).unwrap();
    let dlls: Vec<String> = std::fs::read_dir(&natives).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    println!("нативы: {dlls:?}");
    assert!(dlls.iter().any(|n| n.starts_with("lwjgl")), "LWJGL 2 распакован");
    let auth = launch::Auth { name: "Steve".into(), uuid: "0".repeat(32), token: "0".into(), user_type: "legacy".into(), xuid: String::new() };
    let line = launch::build(&layout, &prepared.resolved, &prepared.java, &game, &natives, &auth, &launch::Options { heap_mb: 3072, ..Default::default() }).unwrap();
    let joined = line.args.join(" ");
    assert!(joined.contains("net.minecraft.launchwrapper.Launch"));
    assert!(joined.contains("--tweakClass cpw.mods.fml.common.launcher.FMLTweaker"));
    assert!(joined.contains("--assetIndex 1.7.10"), "{joined}");
    println!("аргументов {}", line.args.len());
}

/// Список версий для 1.7.10 с настоящих Maven/meta: Forge есть (рекомендуемая 10.13.4.1614), Fabric и NeoForge — нет.
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn live_loader_lists_for_1_7_10() {
    use vorda_core::runtime::{loaders, LoaderKind};
    let cache = std::env::temp_dir().join("vorda-1710-lists");
    let forge = loaders::version_list(&cache, LoaderKind::Forge, "1.7.10").await.unwrap();
    let rec = forge.versions.iter().find(|v| v.recommended).map(|v| v.id.clone());
    println!("Forge 1.7.10: {} версий, рекомендуемая {rec:?}", forge.versions.len());
    assert_eq!(rec.as_deref(), Some("10.13.4.1614"));
    for kind in [LoaderKind::Fabric, LoaderKind::NeoForge] {
        let list = loaders::version_list(&cache, kind, "1.7.10").await.map(|l| l.versions.len()).unwrap_or(0);
        assert_eq!(list, 0, "{kind:?} для 1.7.10 быть не должно");
    }
}
