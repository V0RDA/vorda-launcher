//! Профиль версии Minecraft (versions/<id>/<id>.json): разбор, наследование `inheritsFrom`, правила, библиотеки.
use crate::util::{self, Res};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionJson {
    pub id: String,
    #[serde(default)]
    pub inherits_from: Option<String>,
    #[serde(default)]
    pub main_class: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub assets: Option<String>,
    #[serde(default)]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default)]
    pub downloads: Option<Downloads>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(default)]
    pub arguments: Option<Arguments>,
    #[serde(default)]
    pub minecraft_arguments: Option<String>,
    #[serde(default)]
    pub java_version: Option<JavaVersion>,
    #[serde(default)]
    pub logging: Option<Logging>,
    /// Имя jar-файла, если отличается от id (встречается у сторонних профилей).
    #[serde(default)]
    pub jar: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetIndexRef {
    pub id: String,
    pub url: String,
    pub sha1: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub total_size: u64,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Downloads {
    pub client: Option<FileRef>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct FileRef {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersion {
    #[serde(default)]
    pub component: Option<String>,
    #[serde(default)]
    pub major_version: Option<u32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Logging {
    pub client: Option<LogClient>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct LogClient {
    pub argument: String,
    pub file: LogFile,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct LogFile {
    pub id: String,
    pub url: String,
    pub sha1: String,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Argument>,
    #[serde(default)]
    pub jvm: Vec<Argument>,
}

/// Аргумент: строка или `{rules, value: строка|массив}`.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum Argument {
    Plain(String),
    Ruled {
        #[serde(default)]
        rules: Vec<Rule>,
        value: ArgValue,
    },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum ArgValue {
    One(String),
    Many(Vec<String>),
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Rule {
    pub action: String,
    #[serde(default)]
    pub os: Option<RuleOs>,
    #[serde(default)]
    pub features: Option<BTreeMap<String, bool>>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct RuleOs {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub arch: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Library {
    pub name: String,
    #[serde(default)]
    pub downloads: Option<LibraryDownloads>,
    /// Базовый адрес Maven (Fabric, Quilt, старый Forge).
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub rules: Option<Vec<Rule>>,
    #[serde(default)]
    pub natives: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub extract: Option<Extract>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    /// Старый Forge: допустимые SHA-1.
    #[serde(default)]
    pub checksums: Option<Vec<String>>,
    /// Старый Forge: `clientreq: false` — библиотека только для сервера.
    #[serde(default)]
    pub clientreq: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct LibraryDownloads {
    #[serde(default)]
    pub artifact: Option<FileRef>,
    #[serde(default)]
    pub classifiers: Option<BTreeMap<String, FileRef>>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Extract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

/// Включённые «фичи» правил: быстрый вход на сервер/в мир.
#[derive(Clone, Copy, Debug, Default)]
pub struct Features {
    pub quick_play_multiplayer: bool,
    pub quick_play_singleplayer: bool,
}

impl Rule {
    fn matches(&self, features: Features) -> bool {
        if let Some(os) = &self.os {
            // Имя ОС текущей платформы: `windows` / `linux` (`osx` — macOS).
            if os.name.as_deref().is_some_and(|name| name != crate::platform::OS.mojang()) {
                return false;
            }
            if let Some(arch) = os.arch.as_deref() {
                if !crate::platform::ARCH.matches_rule(arch) {
                    return false;
                }
            }
        }
        if let Some(wanted) = &self.features {
            for (name, value) in wanted {
                let have = match name.as_str() {
                    "is_quick_play_multiplayer" => features.quick_play_multiplayer,
                    "is_quick_play_singleplayer" => features.quick_play_singleplayer,
                    _ => false, // демо, своё разрешение, quick play realms — не используем
                };
                if have != *value {
                    return false;
                }
            }
        }
        true
    }
}

/// Правила Mojang: без правил — разрешено; иначе последнее подходящее правило решает.
pub fn allowed(rules: Option<&[Rule]>, features: Features) -> bool {
    let Some(rules) = rules.filter(|r| !r.is_empty()) else { return true };
    let mut result = false;
    for rule in rules {
        if rule.matches(features) {
            result = rule.action == "allow";
        }
    }
    result
}

impl Argument {
    pub fn values(&self, features: Features) -> Vec<&str> {
        match self {
            Argument::Plain(text) => vec![text.as_str()],
            Argument::Ruled { rules, value } => {
                if !allowed(Some(rules), features) {
                    return Vec::new();
                }
                match value {
                    ArgValue::One(text) => vec![text.as_str()],
                    ArgValue::Many(list) => list.iter().map(String::as_str).collect(),
                }
            }
        }
    }
}

/// Координаты Maven → относительный путь: `g.r.p:art:ver[:cls][@ext]`.
pub fn maven_path(name: &str) -> Option<PathBuf> {
    let (coords, ext) = name.split_once('@').unwrap_or((name, "jar"));
    let parts: Vec<&str> = coords.split(':').collect();
    if !(3..=4).contains(&parts.len()) || parts.iter().any(|p| p.is_empty()) {
        return None;
    }
    let (group, artifact, version) = (parts[0], parts[1], parts[2]);
    let file = match parts.get(3) {
        Some(classifier) => format!("{artifact}-{version}-{classifier}.{ext}"),
        None => format!("{artifact}-{version}.{ext}"),
    };
    let relative = format!("{}/{artifact}/{version}/{file}", group.replace('.', "/"));
    util::safe_relative(&relative)
}

/// Ключ библиотеки без версии: для удаления дублей при наследовании (`group:artifact[:classifier]`).
pub fn library_key(name: &str) -> String {
    let coords = name.split('@').next().unwrap_or(name);
    let parts: Vec<&str> = coords.split(':').collect();
    match parts.as_slice() {
        [g, a, _v, c] => format!("{g}:{a}:{c}"),
        [g, a, ..] => format!("{g}:{a}"),
        _ => coords.to_string(),
    }
}

/// Что скачать для библиотеки (основной jar).
#[derive(Clone, Debug, PartialEq)]
pub struct LibFile {
    pub path: PathBuf,
    pub url: Option<String>,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

impl Library {
    pub fn applies(&self, features: Features) -> bool {
        allowed(self.rules.as_deref(), features)
    }

    /// Классификатор нативных файлов текущей ОС (`natives-windows-64`, `natives-linux`).
    pub fn native_classifier(&self) -> Option<String> {
        crate::platform::native_classifier(self.natives.as_ref()?, crate::platform::OS, crate::platform::ARCH)
    }

    /// Основной артефакт (jar для classpath). Нет — у «чисто нативных» библиотек LWJGL 2.
    pub fn artifact(&self) -> Option<LibFile> {
        if let Some(artifact) = self.downloads.as_ref().and_then(|d| d.artifact.as_ref()) {
            let path = artifact.path.as_deref().and_then(util::safe_relative).or_else(|| maven_path(&self.name))?;
            return Some(LibFile {
                path,
                url: Some(artifact.url.clone()).filter(|u| !u.is_empty()),
                sha1: artifact.sha1.clone(),
                size: artifact.size,
            });
        }
        if self.downloads.as_ref().is_some_and(|d| d.classifiers.is_some()) && self.natives.is_some() {
            return None;
        }
        let path = maven_path(&self.name)?;
        let base = self.url.clone().unwrap_or_else(|| "https://libraries.minecraft.net/".into());
        let base = if base.ends_with('/') { base } else { format!("{base}/") };
        let url = format!("{base}{}", path.to_string_lossy().replace('\\', "/"));
        Some(LibFile {
            path,
            url: Some(url),
            sha1: self.sha1.clone().or_else(|| self.checksums.as_ref().and_then(|c| c.first().cloned())),
            size: self.size,
        })
    }

    /// Нативный jar текущей ОС (LWJGL 2 / LWJGL 3 до 1.19), если есть.
    pub fn native(&self) -> Option<LibFile> {
        let classifier = self.native_classifier()?;
        if let Some(file) = self.downloads.as_ref().and_then(|d| d.classifiers.as_ref()).and_then(|c| c.get(&classifier)) {
            let path = file.path.as_deref().and_then(util::safe_relative)?;
            return Some(LibFile { path, url: Some(file.url.clone()), sha1: file.sha1.clone(), size: file.size });
        }
        let path = maven_path(&format!("{}:{classifier}", self.name))?;
        let base = self.url.clone().unwrap_or_else(|| "https://libraries.minecraft.net/".into());
        let base = if base.ends_with('/') { base } else { format!("{base}/") };
        Some(LibFile { url: Some(format!("{base}{}", path.to_string_lossy().replace('\\', "/"))), path, sha1: None, size: None })
    }
}

/// Профиль после слияния с родителем.
#[derive(Clone, Debug, Default)]
pub struct Resolved {
    /// id запускаемой версии (например `1.20.1-forge-47.2.0`).
    pub id: String,
    /// id базовой ванильной версии, чей jar запускаем.
    pub jar_id: String,
    pub main_class: String,
    pub kind: String,
    pub asset_index: Option<AssetIndexRef>,
    pub assets: String,
    pub client: Option<FileRef>,
    pub libraries: Vec<Library>,
    pub game_args: Vec<Argument>,
    pub jvm_args: Vec<Argument>,
    pub legacy_args: Option<String>,
    pub java: JavaVersion,
    pub logging: Option<LogClient>,
}

pub fn version_path(minecraft: &Path, id: &str) -> PathBuf {
    minecraft.join("versions").join(id).join(format!("{id}.json"))
}

pub fn read_version(minecraft: &Path, id: &str) -> Res<VersionJson> {
    if !valid_version_id(id) {
        return Err("Недопустимый идентификатор версии Minecraft.".into());
    }
    util::read_json::<VersionJson>(&version_path(minecraft, id), 8 * 1024 * 1024)?
        .ok_or_else(|| format!("Профиль версии {id} не найден."))
}

pub fn valid_version_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 100
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-+ ".contains(&b))
        && !id.starts_with('.')
        && !id.ends_with(['.', ' '])
}

/// Сливает цепочку наследования (не глубже 5). Библиотеки ребёнка идут первыми и вытесняют
/// одноимённые библиотеки родителя (иначе у Fabric и Forge на classpath окажутся две версии ASM).
pub fn resolve(minecraft: &Path, id: &str) -> Res<Resolved> {
    let mut chain = vec![read_version(minecraft, id)?];
    while let Some(parent) = chain.last().and_then(|v| v.inherits_from.clone()) {
        if chain.len() >= 5 || chain.iter().any(|v| v.id == parent) {
            return Err("Профиль версии ссылается сам на себя.".into());
        }
        chain.push(read_version(minecraft, &parent)?);
    }
    Ok(merge(chain))
}

/// Слияние уже прочитанной цепочки: [ребёнок, родитель, дед…].
pub fn merge(chain: Vec<VersionJson>) -> Resolved {
    let mut out = Resolved { id: chain[0].id.clone(), ..Resolved::default() };
    let mut seen = HashSet::new();
    // Сначала самые «верхние» поля ребёнка, затем недостающие — от родителей.
    for version in &chain {
        if out.main_class.is_empty() {
            out.main_class = version.main_class.clone().unwrap_or_default();
        }
        if out.kind.is_empty() {
            out.kind = version.kind.clone().unwrap_or_default();
        }
        if out.asset_index.is_none() {
            out.asset_index = version.asset_index.clone();
        }
        if out.assets.is_empty() {
            out.assets = version.assets.clone().unwrap_or_default();
        }
        if out.client.is_none() {
            if let Some(client) = version.downloads.as_ref().and_then(|d| d.client.clone()) {
                out.client = Some(client);
                // `jar` names the folder the client jar goes to: an absolute path or «..» from a loader profile would
                // write it anywhere (security audit 19.11, L-M5).
                out.jar_id = version.jar.clone().filter(|j| valid_version_id(j)).unwrap_or_else(|| version.id.clone());
            }
        }
        if out.java.component.is_none() && out.java.major_version.is_none() {
            if let Some(java) = &version.java_version {
                out.java = java.clone();
            }
        }
        if out.logging.is_none() {
            out.logging = version.logging.as_ref().and_then(|l| l.client.clone());
        }
        if out.legacy_args.is_none() && version.arguments.is_none() {
            out.legacy_args = version.minecraft_arguments.clone();
        }
        for library in &version.libraries {
            // Правила проверяем до удаления дублей: в 1.12.2 одна и та же библиотека LWJGL указана дважды —
            // для macOS и для остальных систем; иначе выжила бы чужая.
            if !library.applies(Features::default()) || library.clientreq == Some(false) {
                continue;
            }
            // Нативные части одной библиотеки — отдельные ключи, чтобы не потерять их.
            let key = format!("{}#{}", library_key(&library.name), library.native_classifier().unwrap_or_default());
            if seen.insert(key) {
                out.libraries.push(library.clone());
            }
        }
    }
    // Аргументы: у ребёнка с `arguments` они добавляются к родительским (так делает официальный лаунчер),
    // у старого формата `minecraftArguments` ребёнка заменяет родительский целиком.
    for version in chain.iter().rev() {
        if let Some(args) = &version.arguments {
            out.jvm_args.extend(args.jvm.iter().cloned());
            out.game_args.extend(args.game.iter().cloned());
        }
    }
    if out.legacy_args.is_some() && !out.game_args.is_empty() {
        // Смешанная цепочка (старый Forge поверх нового профиля не встречается, но не дублируем аргументы).
        out.legacy_args = None;
    }
    if out.jar_id.is_empty() {
        out.jar_id = chain.last().map(|v| v.id.clone()).unwrap_or_default();
    }
    out
}

/// Номер версии Minecraft для сравнения: 1.20.1 → (1,20,1); 26.1 → (26,1,0).
pub fn mc_tuple(version: &str) -> Option<(u32, u32, u32)> {
    let mut parts = version.split(['.', '-', ' ']).map(|p| p.parse::<u32>());
    let a = parts.next()?.ok()?;
    let b = parts.next().and_then(Result::ok).unwrap_or(0);
    let c = parts.next().and_then(Result::ok).unwrap_or(0);
    Some((a, b, c))
}

/// `version` не старше 1.`minor` (26.x и новее — всегда да).
pub fn mc_at_least(version: &str, minor: u32) -> bool {
    match mc_tuple(version) {
        Some((major, _, _)) if major >= 26 => true,
        Some((1, b, _)) => b >= minor,
        _ => false,
    }
}

/// Значение JSON → строка, для полей, которые бывают числом.
pub fn scalar(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned).or_else(|| value.as_u64().map(|n| n.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn version(value: Value) -> VersionJson {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn maven_paths() {
        assert_eq!(maven_path("org.ow2.asm:asm:9.6").unwrap(), PathBuf::from("org/ow2/asm/asm/9.6/asm-9.6.jar"));
        assert_eq!(
            maven_path("de.oceanlabs.mcp:mcp_config:1.20.1-2023:mappings@txt").unwrap(),
            PathBuf::from("de/oceanlabs/mcp/mcp_config/1.20.1-2023/mcp_config-1.20.1-2023-mappings.txt")
        );
        assert!(maven_path("bad").is_none());
        assert!(maven_path("a:..:1").is_none());
        assert_eq!(library_key("org.lwjgl:lwjgl:3.3.1:natives-windows"), "org.lwjgl:lwjgl:natives-windows");
    }

    #[test]
    fn rules_follow_the_last_match() {
        let rules: Vec<Rule> = serde_json::from_value(json!([{"action":"allow"},{"action":"disallow","os":{"name":"osx"}}])).unwrap();
        assert!(allowed(Some(&rules), Features::default()));
        let only_mac: Vec<Rule> = serde_json::from_value(json!([{"action":"allow","os":{"name":"osx"}}])).unwrap();
        assert!(!allowed(Some(&only_mac), Features::default()));
        let x86: Vec<Rule> = serde_json::from_value(json!([{"action":"allow","os":{"arch":"x86"}}])).unwrap();
        assert!(!allowed(Some(&x86), Features::default()));
        let quick: Vec<Rule> = serde_json::from_value(json!([{"action":"allow","features":{"is_quick_play_multiplayer":true}}])).unwrap();
        assert!(!allowed(Some(&quick), Features::default()));
        assert!(allowed(Some(&quick), Features { quick_play_multiplayer: true, ..Features::default() }));
    }

    #[test]
    fn merge_prefers_child_libraries_and_appends_arguments() {
        let child = version(json!({
            "id": "fabric-loader-0.16.10-1.20.1", "inheritsFrom": "1.20.1",
            "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
            "arguments": {"game": [], "jvm": ["-DFabricMcEmu= net.minecraft.client.main.Main "]},
            "libraries": [{"name": "org.ow2.asm:asm:9.7", "url": "https://maven.fabricmc.net/"}]
        }));
        let parent = version(json!({
            "id": "1.20.1", "mainClass": "net.minecraft.client.main.Main", "type": "release",
            "assetIndex": {"id": "5", "url": "https://piston-meta.mojang.com/x/5.json", "sha1": "a", "size": 1, "totalSize": 2},
            "downloads": {"client": {"url": "https://piston-data.mojang.com/c.jar", "sha1": "b", "size": 3}},
            "javaVersion": {"component": "java-runtime-gamma", "majorVersion": 17},
            "arguments": {"game": ["--username", "${auth_player_name}"], "jvm": ["-cp", "${classpath}"]},
            "libraries": [
                {"name": "org.ow2.asm:asm:9.3", "downloads": {"artifact": {"path": "org/ow2/asm/asm/9.3/asm-9.3.jar", "url": "https://libraries.minecraft.net/org/ow2/asm/asm/9.3/asm-9.3.jar", "sha1": "c", "size": 1}}},
                {"name": "org.lwjgl:lwjgl:3.3.1", "downloads": {"artifact": {"path": "org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1.jar", "url": "https://libraries.minecraft.net/l.jar", "sha1": "d", "size": 1}}}
            ]
        }));
        let merged = merge(vec![child, parent]);
        assert_eq!(merged.main_class, "net.fabricmc.loader.impl.launch.knot.KnotClient");
        assert_eq!(merged.jar_id, "1.20.1");
        assert_eq!(merged.java.major_version, Some(17));
        let names: Vec<_> = merged.libraries.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["org.ow2.asm:asm:9.7", "org.lwjgl:lwjgl:3.3.1"]);
        assert_eq!(merged.jvm_args.len(), 3);
        assert_eq!(merged.libraries[0].artifact().unwrap().url.unwrap(), "https://maven.fabricmc.net/org/ow2/asm/asm/9.7/asm-9.7.jar");
    }

    #[test]
    fn legacy_natives_resolve_for_windows() {
        // Натив текущей ОС: на Windows — natives-windows-64, на Linux — natives-linux (platform::native_classifier).
        let lib: Library = serde_json::from_value(json!({
            "name": "org.lwjgl.lwjgl:lwjgl-platform:2.9.4-nightly-20150209",
            "natives": {"linux": "natives-linux", "windows": "natives-windows-${arch}"},
            "downloads": {"classifiers": {
                "natives-windows-64": {"path": "org/lwjgl/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4-natives-windows-64.jar", "url": "https://libraries.minecraft.net/n.jar", "sha1": "e", "size": 5},
                "natives-linux": {"path": "org/lwjgl/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4-natives-linux.jar", "url": "https://libraries.minecraft.net/l.jar", "sha1": "l", "size": 5}
            }},
            "extract": {"exclude": ["META-INF/"]}
        })).unwrap();
        assert!(lib.artifact().is_none());
        assert_eq!(lib.native().unwrap().sha1.as_deref(), Some(if cfg!(windows) { "e" } else { "l" }));
    }

    #[test]
    fn versions_compare_across_the_new_scheme() {
        assert!(mc_at_least("1.20.1", 13));
        assert!(!mc_at_least("1.12.2", 13));
        assert!(mc_at_least("26.1", 20));
        assert_eq!(mc_tuple("1.21"), Some((1, 21, 0)));
        assert!(valid_version_id("1.20.1-forge-47.2.0"));
        assert!(!valid_version_id("../x"));
    }

    /// Security audit 19.11 (L-M5): a loader profile's "jar" cannot point the client jar outside versions/.
    #[test]
    fn unsafe_jar_names_are_ignored() {
        for jar in [r"C:\Users\Public\evil", r"..\..\evil", "a/b", "../x"] {
            let v: VersionJson = serde_json::from_value(serde_json::json!({"id": "1.20.1", "jar": jar, "mainClass": "x",
                "downloads": {"client": {"url": "https://piston-data.mojang.com/x.jar", "sha1": "a", "size": 1}}})).unwrap();
            assert_eq!(merge(vec![v]).jar_id, "1.20.1", "{jar}");
        }
    }
}
