//! Студия · квесты: свои картинки (PNG) для квестов, глав и достижений.
//!
//! Картинка ложится текстурой `vorda_studio:textures/studio/<имя>.png` (не `textures/icons/`: эту папку KubeJS
//! вшивает в атлас блоков, и картинка не кратная 16 точкам выключает мипмапы всем блокам — проверено в игре):
//! - есть KubeJS → в `kubejs/assets/vorda_studio/…` (KubeJS сам подключает её как ресурспак, всегда включён);
//! - нет → в ресурспак `resourcepacks/vorda_studio_icons/` и он дописывается в `options.txt` (`resourcePacks`).
//!
//! FTB Quests рисует её предметом `ftbquests:custom_icon` с NBT `{Icon: "<текстура>"}` (проверено по классу
//! `CustomIconItem` в ftb-quests-fabric-2001.4.22). Без zip и tauri.

/// Пространство имён текстур Студии.
pub const NS: &str = "vorda_studio";
pub const PACK: &str = "vorda_studio_icons";
pub const MAX_BYTES: usize = 512 << 10;

/// Размер PNG из заголовка `IHDR`, с проверкой: квадрат 16–512 пикселей, не больше 512 КБ.
#[cfg_attr(not(test), allow(dead_code))]
pub fn check_png(b: &[u8]) -> Result<(u32, u32), String> {
    check_kind(b, "icon")
}

/// Проверка по виду картинки: `icon` — квадрат 16–512 (иконка квеста, главы, достижения);
/// `image` — картинка на холсте главы (логотип, декор): любая сторона 8–1024, не длиннее 16:1;
/// `tile` — плитка фона книги: квадрат 16–512. Всегда PNG до 512 КБ.
pub fn check_kind(b: &[u8], kind: &str) -> Result<(u32, u32), String> {
    if b.len() > MAX_BYTES {
        return Err("Картинка больше 512 КБ — уменьшите её.".into());
    }
    if b.len() < 33 || &b[..8] != b"\x89PNG\r\n\x1a\n" || &b[12..16] != b"IHDR" {
        return Err("Это не PNG. Сохраните картинку в формате PNG.".into());
    }
    let w = u32::from_be_bytes([b[16], b[17], b[18], b[19]]);
    let h = u32::from_be_bytes([b[20], b[21], b[22], b[23]]);
    if kind == "image" {
        if !(8..=1024).contains(&w) || !(8..=1024).contains(&h) {
            return Err(format!("Картинка {w}×{h}: каждая сторона — от 8 до 1024 точек."));
        }
        if w.max(h) > w.min(h) * 16 {
            return Err(format!("Картинка {w}×{h} слишком вытянутая."));
        }
        return Ok((w, h));
    }
    if w != h {
        return Err(format!("Картинка {w}×{h}, а нужна квадратная (например, 64×64)."));
    }
    if !(16..=512).contains(&w) {
        return Err(format!("Картинка {w}×{h}: нужна от 16×16 до 512×512."));
    }
    Ok((w, h))
}

/// Имя файла текстуры: латиница из названия + метка содержимого (новая картинка — новое имя, кэш игры не мешает).
pub fn file_name(title: &str, bytes: &[u8]) -> String {
    let mut s: String = super::book::slug(title).chars().take(32).collect();
    if s.is_empty() {
        s = "icon".into();
    }
    format!("{s}_{}", &super::book::fnv(&String::from_utf8_lossy(bytes))[..8])
}

/// Свой шрифт автора: TTF или OTF до 2 МБ. Ответ — расширение файла.
pub const FONT_MAX: usize = 2 << 20;
pub fn check_font(b: &[u8]) -> Result<&'static str, String> {
    if b.len() > FONT_MAX {
        return Err("Шрифт больше 2 МБ — возьмите файл поменьше.".into());
    }
    match b.get(..4) {
        Some([0, 1, 0, 0]) | Some(b"true") => Ok("ttf"),
        Some(b"OTTO") => Ok("otf"),
        _ => Err("Это не шрифт TTF или OTF.".into()),
    }
}

/// Шрифт для текста квестов (`"font": "vorda_studio:<имя>"` в JSON-строке): сам файл и `font/<имя>.json`
/// с провайдером `ttf` (Minecraft 1.16+). Ответ — id шрифта и что записать.
pub fn font_plan(kubejs: bool, minecraft: &str, title: &str, bytes: &[u8], ext: &str, options: Option<&str>) -> (String, Vec<(String, Option<Vec<u8>>)>) {
    let name = file_name(title, bytes);
    let shift = font_shift(bytes);
    let def = format!(
        "{{
  \"providers\": [
    {{ \"type\": \"ttf\", \"file\": \"{NS}:{name}.{ext}\", \"shift\": [0.0, {shift:.2}], \"size\": 11.0, \"oversample\": 4.0 }}
  ]
}}
"
    );
    let mut w = plan_asset(kubejs, minecraft, &format!("{NS}/font/{name}.{ext}"), Some(bytes.to_vec()), options);
    w.extend(plan_asset(kubejs, minecraft, &format!("{NS}/font/{name}.json"), Some(def.into_bytes()), None).into_iter().filter(|(p, _)| p.ends_with(".json")));
    (format!("{NS}:{name}"), w)
}

/// Сдвиг вниз, чтобы строка своего шрифта (размер 11) совпала со строкой шрифта игры (7 точек от верха).
/// В игре 1.20.1 замерено: строка TTF = подъём × 11 / (подъём + спуск) − 3 + 2 × shift. Подъём и спуск — из hhea.
pub fn font_shift(b: &[u8]) -> f32 {
    let u16at = |o: usize| b.get(o..o + 2).map(|x| u16::from_be_bytes([x[0], x[1]]));
    let u32at = |o: usize| b.get(o..o + 4).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]));
    let hhea = (0..u16at(4).unwrap_or(0) as usize).find_map(|i| {
        let r = 12 + i * 16;
        (b.get(r..r + 4) == Some(b"hhea")).then(|| u32at(r + 8)).flatten()
    });
    let Some(h) = hhea.map(|h| h as usize) else { return 0.75 };
    let (Some(asc), Some(desc)) = (u16at(h + 4).map(|v| v as i16 as f32), u16at(h + 6).map(|v| v as i16 as f32)) else { return 0.75 };
    if asc <= 0.0 || asc - desc <= 0.0 {
        return 0.75;
    }
    let up = asc * 11.0 / (asc - desc);
    (((10.0 - up) / 2.0) * 4.0).round().clamp(-8.0, 12.0) / 4.0
}

/// Папка новых картинок; `icons` — так клали раньше, такие пути по-прежнему читаются.
pub const DIR: &str = "textures/studio";

pub fn texture(file: &str) -> String {
    format!("{NS}:{DIR}/{file}.png")
}

/// Путь картинки в сборке по текстуре `vorda_studio:textures/studio/x.png` (или старой `textures/icons/x.png`).
pub fn files_of(texture: &str) -> Option<[String; 2]> {
    let path = texture.strip_prefix(&format!("{NS}:"))?;
    if !(path.starts_with("textures/studio/") || path.starts_with("textures/icons/"))
        || !path.ends_with(".png")
        || path.contains("..")
        || !path.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_/.-".contains(&b))
    {
        return None;
    }
    Some([
        format!("kubejs/assets/{NS}/{path}"),
        format!("resourcepacks/{PACK}/assets/{NS}/{path}"),
    ])
}

/// Что записать: картинка, а без KubeJS — ещё `pack.mcmeta` и `options.txt` с включённым паком.
pub fn plan(kubejs: bool, minecraft: &str, file: &str, png: &[u8], options: Option<&str>) -> Vec<(String, Option<Vec<u8>>)> {
    plan_asset(kubejs, minecraft, &format!("{NS}/{DIR}/{file}.png"), Some(png.to_vec()), options)
}

/// Любой файл ассетов (`<ns>/<путь>` внутри `assets/`): в KubeJS или в ресурспак Студии. None — удалить файл.
pub fn plan_asset(kubejs: bool, minecraft: &str, rel: &str, bytes: Option<Vec<u8>>, options: Option<&str>) -> Vec<(String, Option<Vec<u8>>)> {
    if kubejs {
        return vec![(format!("kubejs/assets/{rel}"), bytes)];
    }
    let remove = bytes.is_none();
    let mut out = vec![(format!("resourcepacks/{PACK}/assets/{rel}"), bytes)];
    if remove {
        return out;
    }
    out.push((format!("resourcepacks/{PACK}/pack.mcmeta"), Some(mcmeta(minecraft).into_bytes())));
    if let Some(t) = options_with_pack(options) {
        out.push(("options.txt".into(), Some(t.into_bytes())));
    }
    out
}

/// `options.txt` с паком в `resourcePacks` (в конце — выше остальных). None — уже включён.
pub fn options_with_pack(text: Option<&str>) -> Option<String> {
    let entry = format!("\"file/{PACK}\"");
    let text = text.unwrap_or("");
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    match lines.iter().position(|l| l.starts_with("resourcePacks:")) {
        Some(i) => {
            let l = &lines[i];
            if l.contains(&entry) {
                return None;
            }
            let inner = l["resourcePacks:".len()..].trim();
            let inner = inner.strip_prefix('[').and_then(|s| s.strip_suffix(']')).unwrap_or("").trim();
            lines[i] = if inner.is_empty() {
                format!("resourcePacks:[\"vanilla\",{entry}]")
            } else {
                format!("resourcePacks:[{inner},{entry}]")
            };
        }
        None => lines.push(format!("resourcePacks:[\"vanilla\",{entry}]")),
    }
    let mut out = lines.join(nl);
    out.push_str(nl);
    Some(out)
}

/// Версия Minecraft → (major, minor, patch): `1.20.1` → (1, 20, 1), `26.1` → (26, 1, 0).
fn ver(mc: &str) -> (u32, u32, u32) {
    let mut it = mc.split(['.', '-']).map(|p| p.parse::<u32>().unwrap_or(0));
    (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0))
}

/// `pack_format` ресурспака по версии игры.
pub fn resource_format(mc: &str) -> u32 {
    let v = ver(mc);
    let table: &[((u32, u32, u32), u32)] = &[
        ((1, 21, 11), 75),
        ((1, 21, 9), 69),
        ((1, 21, 7), 64),
        ((1, 21, 6), 63),
        ((1, 21, 5), 55),
        ((1, 21, 4), 46),
        ((1, 21, 2), 42),
        ((1, 21, 0), 34),
        ((1, 20, 5), 32),
        ((1, 20, 3), 22),
        ((1, 20, 2), 18),
        ((1, 20, 0), 15),
        ((1, 19, 4), 13),
        ((1, 19, 3), 12),
        ((1, 19, 0), 9),
        ((1, 18, 0), 8),
        ((1, 17, 0), 7),
        ((1, 16, 2), 6),
        ((1, 15, 0), 5),
        ((1, 13, 0), 4),
    ];
    table.iter().find(|(min, _)| v >= *min).map(|t| t.1).unwrap_or(3)
}

pub fn mcmeta(mc: &str) -> String {
    let pf = resource_format(mc);
    let range = if pf >= 65 {
        format!(",\n    \"min_format\": {pf},\n    \"max_format\": 999")
    } else if pf >= 18 {
        format!(",\n    \"supported_formats\": [{pf}, 999]")
    } else {
        String::new()
    };
    format!("{{\n  \"pack\": {{\n    \"pack_format\": {pf}{range},\n    \"description\": \"VORDA Студия: свои иконки квестов и достижений\"\n  }}\n}}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        b.extend(w.to_be_bytes());
        b.extend(h.to_be_bytes());
        b.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
        b
    }

    #[test]
    fn author_font() {
        assert_eq!(check_font(b"\x00\x01\x00\x00rest"), Ok("ttf"));
        assert_eq!(check_font(b"OTTOrest"), Ok("otf"));
        assert!(check_font(b"\x89PNG").is_err());
        let (id, w) = font_plan(true, "1.20.1", "Руны", b"\x00\x01\x00\x00", "ttf", None);
        assert!(id.starts_with("vorda_studio:"), "{id}");
        let name = id.split(':').nth(1).unwrap();
        assert_eq!(w.len(), 2);
        assert_eq!(w[0].0, format!("kubejs/assets/vorda_studio/font/{name}.ttf"));
        let json = String::from_utf8(w[1].1.clone().unwrap()).unwrap();
        assert!(json.contains(&format!("\"file\": \"vorda_studio:{name}.ttf\"")), "{json}");
        assert!(json.contains("\"type\": \"ttf\""), "{json}");
        assert!(json.contains("\"size\": 11.0"), "{json}");
        // Comic Sans: hhea 2257 / -597 → подъём 8,7 точки → сдвиг 0,75 (строка на 7,2)
        let mut comic = vec![0u8, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
        comic.extend_from_slice(&[b'h', b'h', b'e', b'a', 0, 0, 0, 0, 0, 0, 0, 0x1c, 0, 0, 0, 0x10]);
        comic.extend_from_slice(&[0, 1, 0, 0, 0x08, 0xd1, 0xfd, 0xab]);
        assert_eq!(font_shift(&comic), 0.75);
        assert_eq!(font_shift(b"junk"), 0.75);
        // без KubeJS — в ресурспак Студии, пак включается
        let (_, w) = font_plan(false, "1.20.1", "x", b"OTTO", "otf", Some("resourcePacks:[\"vanilla\"]"));
        assert!(w.iter().any(|(p, _)| p == "options.txt") && w.iter().any(|(p, _)| p.ends_with(".json")));
    }

    #[test]
    fn checks_pictures() {
        assert_eq!(check_png(&png(64, 64)), Ok((64, 64)));
        assert!(check_png(&png(64, 32)).unwrap_err().contains("квадратная"));
        assert_eq!(check_kind(&png(256, 64), "image"), Ok((256, 64)));
        assert!(check_kind(&png(1024, 32), "image").unwrap_err().contains("вытянутая"));
        assert!(check_kind(&png(2048, 512), "image").is_err());
        assert!(check_kind(&png(64, 32), "tile").is_err());
        assert!(check_png(&png(8, 8)).is_err() && check_png(&png(1024, 1024)).is_err());
        assert!(check_png(b"GIF89a.....................................").unwrap_err().contains("не PNG"));
    }

    #[test]
    fn plans_files_and_options() {
        let p = png(32, 32);
        let name = file_name("Новый мельник!", &p);
        assert!(name.starts_with("novyy_melnik_") || name.starts_with("novyi_melnik_"), "{name}");
        assert_eq!(texture("x"), "vorda_studio:textures/studio/x.png");
        let k = plan(true, "1.20.1", "x", &p, None);
        assert_eq!(k.len(), 1);
        assert_eq!(k[0].0, "kubejs/assets/vorda_studio/textures/studio/x.png");
        let r = plan(false, "1.20.1", "x", &p, Some("lang:ru_ru\r\nresourcePacks:[\"vanilla\",\"fabric\"]\r\n"));
        let opts = String::from_utf8(r[2].1.clone().unwrap()).unwrap();
        assert_eq!(opts, "lang:ru_ru\r\nresourcePacks:[\"vanilla\",\"fabric\",\"file/vorda_studio_icons\"]\r\n");
        assert!(options_with_pack(Some(&opts)).is_none(), "второй раз не дописывает");
        assert_eq!(options_with_pack(None).unwrap(), "resourcePacks:[\"vanilla\",\"file/vorda_studio_icons\"]\n");
        assert!(String::from_utf8(r[1].1.clone().unwrap()).unwrap().contains("\"pack_format\": 15"));
        assert!(mcmeta("1.21.1").contains("\"supported_formats\": [34, 999]"));
        assert!(mcmeta("26.1").contains("min_format"));
        assert_eq!(files_of("vorda_studio:textures/icons/x.png").unwrap()[1], "resourcepacks/vorda_studio_icons/assets/vorda_studio/textures/icons/x.png");
        assert_eq!(files_of("vorda_studio:textures/studio/x.png").unwrap()[0], "kubejs/assets/vorda_studio/textures/studio/x.png");
        assert!(files_of("vorda_studio:textures/block/x.png").is_none());
        assert!(files_of("vorda_studio:textures/../../x.png").is_none() && files_of("minecraft:textures/icons/x.png").is_none());
    }
}
