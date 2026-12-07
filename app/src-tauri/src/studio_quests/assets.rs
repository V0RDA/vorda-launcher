//! Студия · квесты: файлы ресурсов сборки, как их видит игра, для холста и предпросмотра «Как в игре».
//!
//! Порядок от сильного к слабому, как у Minecraft: включённые ресурспаки (`resourcePacks` в options.txt,
//! последний — сверху) → KubeJS (`kubejs/assets`) → ресурспак Студии → JAR модов → JAR игры.
//! Ничего не вшивается в лаунчер и никуда не отправляется: всё читается из папки сборки.
//!
//! Что можно попросить (`studio_quests_icons`):
//! - `tex:<ns>:item/x` или `tex:<ns>:textures/x.png` — текстура (PNG);
//! - `asset:<ns>:<путь>.<png|json|txt|mcmeta>` — любой такой файл из `assets/<ns>/` (шрифт, lang, тема);
//! - `assets:<ns>:<путь>.<json|txt>` — все слои файла, от слабого к сильному (тема FTB складывается из всех).
//!
//! Без zip: архивы читает склейка через [`Source`].

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

/// Больше не отдаём (data URL через мост).
pub const MAX_BYTES: u64 = 4 << 20;

/// Источник ресурсов: папка ресурспака/KubeJS или архив.
pub trait Source {
    /// `rel` — путь от корня пака: `assets/<ns>/…`
    fn read(&mut self, rel: &str) -> Option<Vec<u8>>;
    /// Есть ли в источнике это пространство имён (быстрый отсев JAR); по умолчанию — неизвестно, значит да.
    fn has_ns(&self, _ns: &str) -> bool {
        true
    }
}

/// Папка с `assets/` внутри (ресурспак-папка, корень KubeJS).
pub struct DirSrc(pub PathBuf);

impl Source for DirSrc {
    fn read(&mut self, rel: &str) -> Option<Vec<u8>> {
        let p = self.0.join(rel);
        if fs::metadata(&p).ok()?.len() > MAX_BYTES {
            return None;
        }
        fs::read(p).ok()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Want {
    pub id: String,
    pub ns: String,
    /// путь внутри `assets/<ns>/`
    pub rel: String,
    pub mime: &'static str,
    /// все слои (тема), а не первый найденный
    pub all: bool,
}

fn mime_of(p: &str) -> Option<&'static str> {
    Some(match p.rsplit_once('.')?.1 {
        "png" => "image/png",
        "json" | "mcmeta" => "application/json",
        "txt" => "text/plain",
        _ => return None,
    })
}

/// Разбор запроса; чужое и опасное — None.
pub fn parse(id: &str) -> Option<Want> {
    let (all, path) = if let Some(p) = id.strip_prefix("tex:") {
        if !super::theme::texture_ok(p) {
            return None;
        }
        let (ns, p) = p.split_once(':')?;
        let rel = if p.starts_with("textures/") && p.ends_with(".png") { p.to_string() } else { format!("textures/{p}.png") };
        return Some(Want { id: id.into(), ns: ns.into(), rel, mime: "image/png", all: false });
    } else if let Some(p) = id.strip_prefix("assets:") {
        (true, p)
    } else if let Some(p) = id.strip_prefix("asset:") {
        (false, p)
    } else {
        return None;
    };
    if !super::theme::texture_ok(path) {
        return None;
    }
    let (ns, rel) = path.split_once(':')?;
    let mime = mime_of(rel)?;
    if all && mime == "image/png" {
        return None;
    }
    Some(Want { id: id.into(), ns: ns.into(), rel: rel.into(), mime, all })
}

/// Включённые ресурспаки из options.txt (`resourcePacks:["vanilla","file/x.zip"]`) — имена файлов в
/// `resourcepacks/`, от слабого к сильному.
pub fn enabled_packs(options: &str) -> Vec<String> {
    let Some(line) = options.lines().find_map(|l| l.strip_prefix("resourcePacks:")) else { return vec![] };
    let mut out = Vec::new();
    let mut rest = line.trim();
    while let Some(a) = rest.find('"') {
        let tail = &rest[a + 1..];
        let Some(b) = tail.find('"') else { break };
        if let Some(name) = tail[..b].strip_prefix("file/") {
            if !name.is_empty() && !name.contains("..") && !name.contains(['/', '\\']) {
                out.push(name.to_string());
            }
        }
        rest = &tail[b + 1..];
    }
    out
}

/// Найденное: id → (mime, байты). Для `all` байты — JSON-массив строк (слои от слабого к сильному).
/// `sources` — от сильного к слабому.
pub fn resolve(sources: &mut [Box<dyn Source + '_>], wants: &[Want]) -> BTreeMap<String, (&'static str, Vec<u8>)> {
    let mut out = BTreeMap::new();
    for w in wants {
        let rel = format!("assets/{}/{}", w.ns, w.rel);
        if w.all {
            let mut layers: Vec<String> = Vec::new();
            for s in sources.iter_mut() {
                if s.has_ns(&w.ns) {
                    if let Some(b) = s.read(&rel) {
                        layers.push(String::from_utf8_lossy(&b).into_owned());
                    }
                }
            }
            layers.reverse();
            let json = super::json::write(&super::snbt::Node::list(layers.iter().map(|l| super::snbt::Node::str(l)).collect()));
            out.insert(w.id.clone(), ("application/json", json.into_bytes()));
            continue;
        }
        for s in sources.iter_mut() {
            if !s.has_ns(&w.ns) {
                continue;
            }
            if let Some(b) = s.read(&rel) {
                out.insert(w.id.clone(), (w.mime, b));
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod t {
    use super::*;

    struct Mem(Vec<(&'static str, &'static str)>);
    impl Source for Mem {
        fn read(&mut self, rel: &str) -> Option<Vec<u8>> {
            self.0.iter().find(|(p, _)| *p == rel).map(|(_, b)| b.as_bytes().to_vec())
        }
    }

    #[test]
    fn parse_ids() {
        assert_eq!(parse("tex:minecraft:item/wheat").unwrap().rel, "textures/item/wheat.png");
        assert_eq!(parse("tex:ftbquests:textures/gui/pin.png").unwrap().rel, "textures/gui/pin.png");
        let a = parse("asset:minecraft:font/include/default.json").unwrap();
        assert_eq!((a.rel.as_str(), a.mime, a.all), ("font/include/default.json", "application/json", false));
        assert!(parse("assets:ftbquests:ftb_quests_theme.txt").unwrap().all);
        assert!(parse("assets:minecraft:textures/x.png").is_none());
        assert!(parse("asset:minecraft:../../x.json").is_none());
        assert!(parse("asset:minecraft:x.class").is_none());
        assert!(parse("minecraft:stone").is_none());
    }

    #[test]
    fn packs_from_options() {
        let o = "version:3465\nresourcePacks:[\"vanilla\",\"fabric\",\"file/Fresh.zip\",\"file/vorda_studio_icons\",\"file/../evil\"]\nlang:ru_ru\n";
        assert_eq!(enabled_packs(o), ["Fresh.zip", "vorda_studio_icons"]);
        assert!(enabled_packs("lang:ru_ru").is_empty());
    }

    #[test]
    fn first_wins_and_layers_go_weak_to_strong() {
        let mut s: Vec<Box<dyn Source>> = vec![
            Box::new(Mem(vec![("assets/ftbquests/ftb_quests_theme.txt", "[*]\nbackground: a")])),
            Box::new(Mem(vec![])),
            Box::new(Mem(vec![("assets/ftbquests/ftb_quests_theme.txt", "[*]\nbackground: mod"), ("assets/ftbquests/lang/ru_ru.json", "{}")])),
        ];
        let w = [parse("assets:ftbquests:ftb_quests_theme.txt").unwrap(), parse("asset:ftbquests:ftb_quests_theme.txt").unwrap(), parse("asset:ftbquests:lang/ru_ru.json").unwrap(), parse("asset:x:y.json").unwrap()];
        let r = resolve(&mut s, &w);
        let all = String::from_utf8(r["assets:ftbquests:ftb_quests_theme.txt"].1.clone()).unwrap();
        assert!(all.find("mod").unwrap() < all.find("background: a").unwrap(), "{all}");
        assert_eq!(r["asset:ftbquests:ftb_quests_theme.txt"], ("text/plain", b"[*]\nbackground: a".to_vec()));
        assert_eq!(r["asset:ftbquests:lang/ru_ru.json"].0, "application/json");
        assert!(!r.contains_key("asset:x:y.json"));
    }
}
