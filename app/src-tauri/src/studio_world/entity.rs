//! Сундуки и шалкеры в 3D-правке Студии. У модели такого блока нет формы: игра рисует его «сущностью». Поэтому
//! Музей ставит коробку с текстурой частицы (у сундука — доски). Для редактора ядро отдаёт текстуру сущности 64×64
//! из того же client.jar и модов сборки (`entity/chest/*.png`, `entity/shulker/*.png`), а форму с крышкой и замком
//! по её UV строит интерфейс (`app/src/lib/studio/world/entity.ts`).
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

const MAX_PNG: usize = 64 * 1024;

/// Где искать текстуру сущности для состояния: (пространство имён, путь в `assets/<ns>/textures/…png` без `.png`).
/// Половинки двойного сундука (`type=left|right`) — свои текстуры `_left`/`_right`.
pub fn candidates(state: &str) -> Vec<(String, String)> {
    let (id, props) = state.split_once('[').map(|(a, b)| (a, b.trim_end_matches(']'))).unwrap_or((state, ""));
    let Some((ns, name)) = id.split_once(':') else { return Vec::new() };
    let half = props.split(',').find_map(|kv| kv.strip_prefix("type=")).filter(|t| *t == "left" || *t == "right").map(|t| format!("_{t}")).unwrap_or_default();
    let mut out: Vec<String> = Vec::new();
    if ns == "minecraft" {
        match name {
            "chest" => out.push(format!("chest/normal{half}")),
            "trapped_chest" => out.push(format!("chest/trapped{half}")),
            "ender_chest" => out.push("chest/ender".into()),
            "shulker_box" => out.push("shulker/shulker".into()),
            n => {
                if let Some(c) = n.strip_suffix("_shulker_box") {
                    out.push(format!("shulker/shulker_{c}"));
                }
            }
        }
    } else if name.ends_with("chest") {
        // сундуки модов: чаще всего entity/chest/<имя> или entity/chest/<имя без _chest>
        out.push(format!("chest/{name}{half}"));
        let short = name.trim_end_matches("chest").trim_end_matches('_');
        if !short.is_empty() {
            out.push(format!("chest/{short}{half}"));
        }
        out.push(format!("{name}{half}"));
    } else if name.ends_with("shulker_box") {
        out.push(format!("shulker/{}", name.trim_end_matches("_box")));
    }
    out.into_iter().map(|p| (ns.to_string(), format!("entity/{p}"))).collect()
}

/// PNG 64×64 — раскладка сущности сундука и шалкера (ширина и высота из IHDR).
pub fn is_entity_png(b: &[u8]) -> bool {
    let be = |o: usize| u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    b.len() > 24 && b.len() <= MAX_PNG && b.starts_with(b"\x89PNG\r\n\x1a\n") && &b[12..16] == b"IHDR" && be(16) == 64 && be(20) == 64
}

/// Дописать в вид палитры (museum::Look как JSON) текстуры сущностей: `blocks[i].entity` = номер в `textures`.
/// `read(ns, путь)` — файл из jar игры или мода. Возвращает, у скольких состояний нашлась своя текстура.
pub fn add_entity_looks(look: &mut Value, palette: &[String], read: &mut dyn FnMut(&str, &str) -> Option<Vec<u8>>, b64: fn(&[u8]) -> String) -> usize {
    let mut seen: HashMap<String, Option<usize>> = HashMap::new();
    let mut n = 0;
    for (i, s) in palette.iter().enumerate() {
        for (ns, path) in candidates(s) {
            let key = format!("{ns}:{path}");
            let tex = match seen.get(&key) {
                Some(t) => *t,
                None => {
                    let t = read(&ns, &format!("textures/{path}.png")).filter(|b| is_entity_png(b)).and_then(|b| {
                        let arr = look.get_mut("textures")?.as_array_mut()?;
                        arr.push(Value::String(format!("data:image/png;base64,{}", b64(&b))));
                        Some(arr.len() - 1)
                    });
                    seen.insert(key, t);
                    t
                }
            };
            if let Some(t) = tex {
                if let Some(b) = look.get_mut("blocks").and_then(|b| b.get_mut(i)).and_then(Value::as_object_mut) {
                    b.insert("entity".into(), t.into());
                    n += 1;
                }
                break;
            }
        }
    }
    n
}

/// Файл `assets/<ns>/<path>` из client.jar (minecraft) или из jar модов сборки (до 3000 файлов в mods).
pub fn read_asset(client_jar: &Path, mods: &Path, ns: &str, path: &str) -> Option<Vec<u8>> {
    let name = format!("assets/{ns}/{path}");
    let from = |jar: &Path| -> Option<Vec<u8>> {
        let mut z = zip::ZipArchive::new(std::fs::File::open(jar).ok()?).ok()?;
        let f = z.by_name(&name).ok()?;
        if f.size() as usize > MAX_PNG {
            return None;
        }
        let mut out = Vec::new();
        f.take(MAX_PNG as u64 + 1).read_to_end(&mut out).ok()?;
        Some(out)
    };
    if ns == "minecraft" {
        return from(client_jar);
    }
    let rd = std::fs::read_dir(mods).ok()?;
    rd.flatten()
        .take(3000)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()) && e.file_name().to_string_lossy().to_ascii_lowercase().ends_with(".jar"))
        .find_map(|e| from(&e.path()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        b.extend(w.to_be_bytes());
        b.extend(h.to_be_bytes());
        b.extend([8, 6, 0, 0, 0]);
        b
    }

    #[test]
    fn chest_halves_and_shulkers_find_their_entity_texture() {
        assert_eq!(candidates("minecraft:chest[facing=west,type=single,waterlogged=false]"), vec![("minecraft".into(), "entity/chest/normal".into())]);
        assert_eq!(candidates("minecraft:chest[facing=north,type=left]")[0].1, "entity/chest/normal_left");
        assert_eq!(candidates("minecraft:trapped_chest[type=right]")[0].1, "entity/chest/trapped_right");
        assert_eq!(candidates("minecraft:ender_chest[facing=east]")[0].1, "entity/chest/ender");
        assert_eq!(candidates("minecraft:red_shulker_box[facing=up]")[0].1, "entity/shulker/shulker_red");
        assert_eq!(candidates("minecraft:barrel[facing=up]"), Vec::<(String, String)>::new());
        let m = candidates("ironchest:iron_chest[facing=north]");
        assert_eq!(m.iter().map(|c| c.1.as_str()).collect::<Vec<_>>(), ["entity/chest/iron_chest", "entity/chest/iron", "entity/iron_chest"]);
        assert!(m.iter().all(|c| c.0 == "ironchest"));
    }

    #[test]
    fn only_64px_png_is_taken_and_shared_between_states() {
        assert!(is_entity_png(&png(64, 64)));
        assert!(!is_entity_png(&png(16, 16)));
        assert!(!is_entity_png(b"GIF89a"));
        let mut look = serde_json::json!({ "textures": ["data:image/png;base64,AA=="], "blocks": [{"kind":"air"}, {"kind":"model"}, {"kind":"model"}, {"kind":"model"}] });
        let pal: Vec<String> = ["minecraft:air", "minecraft:chest[facing=north,type=single]", "minecraft:chest[facing=south,type=single]", "minecraft:stone"].map(String::from).to_vec();
        let mut calls = 0;
        let mut read = |ns: &str, p: &str| -> Option<Vec<u8>> {
            calls += 1;
            (ns == "minecraft" && p == "textures/entity/chest/normal.png").then(|| png(64, 64))
        };
        let n = add_entity_looks(&mut look, &pal, &mut read, |_| "X".into());
        assert_eq!(n, 2);
        assert_eq!(calls, 1, "одна текстура на оба сундука");
        assert_eq!(look["textures"].as_array().unwrap().len(), 2);
        assert_eq!(look["blocks"][1]["entity"], 1);
        assert_eq!(look["blocks"][2]["entity"], 1);
        assert!(look["blocks"][3].get("entity").is_none());
    }
}
