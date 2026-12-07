//! Студия · квесты: свои картинки (PNG) для квестов, глав и достижений.
//!
//! Картинка ложится текстурой `vorda_studio:textures/icons/<имя>.png`:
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
pub fn check_png(b: &[u8]) -> Result<(u32, u32), String> {
    if b.len() > MAX_BYTES {
        return Err("Картинка больше 512 КБ — уменьшите её.".into());
    }
    if b.len() < 33 || &b[..8] != b"\x89PNG\r\n\x1a\n" || &b[12..16] != b"IHDR" {
        return Err("Это не PNG. Сохраните картинку в формате PNG.".into());
    }
    let w = u32::from_be_bytes([b[16], b[17], b[18], b[19]]);
    let h = u32::from_be_bytes([b[20], b[21], b[22], b[23]]);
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

pub fn texture(file: &str) -> String {
    format!("{NS}:textures/icons/{file}.png")
}

/// Путь картинки в сборке по текстуре `vorda_studio:textures/icons/x.png` (для показа в Студии).
pub fn files_of(texture: &str) -> Option<[String; 2]> {
    let path = texture.strip_prefix(&format!("{NS}:"))?;
    if !path.starts_with("textures/icons/")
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
    let rel = format!("textures/icons/{file}.png");
    if kubejs {
        return vec![(format!("kubejs/assets/{NS}/{rel}"), Some(png.to_vec()))];
    }
    let mut out = vec![
        (format!("resourcepacks/{PACK}/assets/{NS}/{rel}"), Some(png.to_vec())),
        (format!("resourcepacks/{PACK}/pack.mcmeta"), Some(mcmeta(minecraft).into_bytes())),
    ];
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
    fn checks_pictures() {
        assert_eq!(check_png(&png(64, 64)), Ok((64, 64)));
        assert!(check_png(&png(64, 32)).unwrap_err().contains("квадратная"));
        assert!(check_png(&png(8, 8)).is_err() && check_png(&png(1024, 1024)).is_err());
        assert!(check_png(b"GIF89a.....................................").unwrap_err().contains("не PNG"));
    }

    #[test]
    fn plans_files_and_options() {
        let p = png(32, 32);
        let name = file_name("Новый мельник!", &p);
        assert!(name.starts_with("novyy_melnik_") || name.starts_with("novyi_melnik_"), "{name}");
        assert_eq!(texture("x"), "vorda_studio:textures/icons/x.png");
        let k = plan(true, "1.20.1", "x", &p, None);
        assert_eq!(k.len(), 1);
        assert_eq!(k[0].0, "kubejs/assets/vorda_studio/textures/icons/x.png");
        let r = plan(false, "1.20.1", "x", &p, Some("lang:ru_ru\r\nresourcePacks:[\"vanilla\",\"fabric\"]\r\n"));
        let opts = String::from_utf8(r[2].1.clone().unwrap()).unwrap();
        assert_eq!(opts, "lang:ru_ru\r\nresourcePacks:[\"vanilla\",\"fabric\",\"file/vorda_studio_icons\"]\r\n");
        assert!(options_with_pack(Some(&opts)).is_none(), "второй раз не дописывает");
        assert_eq!(options_with_pack(None).unwrap(), "resourcePacks:[\"vanilla\",\"file/vorda_studio_icons\"]\n");
        assert!(String::from_utf8(r[1].1.clone().unwrap()).unwrap().contains("\"pack_format\": 15"));
        assert!(mcmeta("1.21.1").contains("\"supported_formats\": [34, 999]"));
        assert!(mcmeta("26.1").contains("min_format"));
        assert_eq!(files_of("vorda_studio:textures/icons/x.png").unwrap()[1], "resourcepacks/vorda_studio_icons/assets/vorda_studio/textures/icons/x.png");
        assert!(files_of("vorda_studio:textures/../../x.png").is_none() && files_of("minecraft:textures/icons/x.png").is_none());
    }
}
