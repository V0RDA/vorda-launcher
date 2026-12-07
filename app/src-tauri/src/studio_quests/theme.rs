//! Студия · квесты: оформление книги — тема FTB Quests (`assets/ftbquests/ftb_quests_theme.txt`).
//!
//! FTB Quests 2001 (1.20.1) читает этот файл из всех ресурспаков по порядку (`getResourceStack` в `ThemeLoader`),
//! позднее перекрывает раннее. Поэтому Студии хватает своего файла только с изменёнными свойствами: фон книги,
//! цвета линий зависимостей и рамок квестов. Он лежит рядом со своими картинками: `kubejs/assets/ftbquests/…`
//! или ресурспак `vorda_studio_icons`. Чужие строки в нём (если автор правил руками) сохраняются.
//! Без zip и tauri.

use std::collections::BTreeMap;

/// Что правит Студия, и как это стоит в теме мода по умолчанию (ftb-quests 2001.4.22).
pub const KEYS: &[(&str, &str)] = &[
    ("background", "ftblibrary:textures/gui/background_squares.png; color=#DCFFFFFF; tile_size=64"),
    ("dependency_line_completed_color", "#64DC64"),
    ("dependency_line_uncompleted_color", "#B4CCA3A3"),
    ("dependency_line_thickness", "0.17"),
    ("quest_not_started_color", "#96FFFFFF"),
    ("quest_started_color", "#C800FFFF"),
    ("quest_completed_color", "#C856FF56"),
    ("quest_locked_color", "#FF999999"),
];

const HEAD: &str = "// VORDA Студия: оформление книги квестов. Здесь только изменённое, остальное берётся из темы FTB Quests.";

pub fn rel(kubejs: bool) -> String {
    if kubejs {
        "kubejs/assets/ftbquests/ftb_quests_theme.txt".into()
    } else {
        format!("resourcepacks/{}/assets/ftbquests/ftb_quests_theme.txt", super::icons::PACK)
    }
}

/// Разделы файла: (селектор, строки). Строки до первого селектора — с пустым селектором.
fn sections(text: &str) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = vec![(String::new(), Vec::new())];
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') && t.ends_with(']') {
            out.push((t.to_string(), Vec::new()));
        } else {
            out.last_mut().unwrap().1.push(line.to_string());
        }
    }
    out
}

fn key_of(line: &str) -> Option<&str> {
    let t = line.trim();
    if t.starts_with("//") || t.starts_with('#') {
        return None;
    }
    let (k, _) = t.split_once(':')?;
    let k = k.trim();
    (!k.is_empty() && k.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')).then_some(k)
}

/// Свойства раздела `[*]` своего файла: ключ → значение (только те, что правит Студия).
pub fn read(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (sel, lines) in sections(text) {
        if sel != "[*]" {
            continue;
        }
        for l in lines {
            if let Some(k) = key_of(&l) {
                if KEYS.iter().any(|(x, _)| *x == k) {
                    let v = l.trim()[k.len() + 1..].trim().to_string();
                    out.insert(k.to_string(), v);
                }
            }
        }
    }
    out
}

fn color(v: &str) -> bool {
    let h = v.strip_prefix('#').unwrap_or("");
    matches!(h.len(), 6 | 8) && h.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Путь текстуры `ns:textures/….png` (или спрайт `ns:block/…`): только безопасные символы.
pub fn texture_ok(v: &str) -> bool {
    let Some((ns, p)) = v.split_once(':') else { return false };
    !ns.is_empty()
        && !p.is_empty()
        && v.len() <= 200
        && !p.contains("..")
        && ns.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b))
        && p.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_./-".contains(&b))
}

/// Значение свойства годится для FTB (и не ломает файл).
pub fn valid(key: &str, v: &str) -> bool {
    if v.contains(['\n', '\r', '[', ']', '{', '}']) {
        return false;
    }
    match key {
        "background" => {
            let mut parts = v.split(';').map(str::trim);
            let tex = parts.next().unwrap_or("");
            texture_ok(tex)
                && tex.ends_with(".png")
                && parts.all(|p| match p.split_once('=') {
                    Some(("color", c)) => color(c),
                    Some(("tile_size", n)) => n.parse::<u32>().is_ok_and(|n| (4..=1024).contains(&n)),
                    _ => false,
                })
        }
        "dependency_line_thickness" => v.parse::<f64>().is_ok_and(|x| (0.02..=1.0).contains(&x)),
        k if k.ends_with("_color") => color(v),
        _ => false,
    }
}

/// Новый текст своего файла. `values` — что задал автор (пустое значение = как у мода). None — файл не нужен
/// (ничего не задано и чужих строк нет).
pub fn render(old: Option<&str>, values: &BTreeMap<String, String>) -> Result<Option<String>, String> {
    for (k, v) in values {
        if !KEYS.iter().any(|(x, _)| x == k) {
            return Err(format!("Студия не знает свойство темы «{k}»."));
        }
        if !v.is_empty() && !valid(k, v) {
            return Err(format!("Неверное значение темы {k}: «{v}»."));
        }
    }
    let nl = if old.is_some_and(|t| t.contains("\r\n")) { "\r\n" } else { "\n" };
    let mut secs = sections(old.unwrap_or(""));
    if !secs.iter().any(|(s, _)| s == "[*]") {
        secs.push(("[*]".into(), Vec::new()));
    }
    let mut foreign = false;
    for (sel, lines) in secs.iter_mut() {
        if sel.is_empty() {
            lines.retain(|l| !l.trim().is_empty() && l.trim() != HEAD);
            foreign |= !lines.is_empty();
            continue;
        }
        if sel != "[*]" {
            foreign |= lines.iter().any(|l| key_of(l).is_some());
            continue;
        }
        lines.retain(|l| !l.trim().is_empty() && !key_of(l).is_some_and(|k| KEYS.iter().any(|(x, _)| *x == k)));
        foreign |= lines.iter().any(|l| key_of(l).is_some());
        for (k, _) in KEYS {
            if let Some(v) = values.get(*k).filter(|v| !v.is_empty()) {
                lines.push(format!("{k}: {v}"));
            }
        }
    }
    let ours = values.values().any(|v| !v.is_empty());
    if !ours && !foreign {
        return Ok(None);
    }
    let mut out = vec![HEAD.to_string()];
    for (sel, lines) in secs {
        if sel.is_empty() {
            out.extend(lines);
            continue;
        }
        if lines.is_empty() {
            continue;
        }
        out.push(String::new());
        out.push(sel);
        out.extend(lines);
    }
    let mut text = out.join(nl);
    text.push_str(nl);
    Ok(Some(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(p: &[(&str, &str)]) -> BTreeMap<String, String> {
        p.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn writes_only_changed_and_keeps_foreign_lines() {
        let t = render(None, &m(&[("background", "vorda_studio:textures/icons/night_1a2b3c4d.png; color=#FFFFFFFF; tile_size=32"), ("dependency_line_completed_color", "#FFC44D")]))
            .unwrap()
            .unwrap();
        assert!(t.contains("[*]\nbackground: vorda_studio:textures/icons/night_1a2b3c4d.png; color=#FFFFFFFF; tile_size=32\ndependency_line_completed_color: #FFC44D\n"), "{t}");
        let back = read(&t);
        assert_eq!(back.get("dependency_line_completed_color").map(String::as_str), Some("#FFC44D"));
        // автор дописал своё — остаётся; наше свойство убрали — строки нет
        let hand = format!("{t}text_color: #EEEEEE\n\n[chapter]\nbackground: x:y.png\n");
        let t2 = render(Some(&hand), &m(&[("dependency_line_completed_color", "")])).unwrap().unwrap();
        assert!(t2.contains("text_color: #EEEEEE") && t2.contains("[chapter]\nbackground: x:y.png"), "{t2}");
        assert!(!t2.contains("dependency_line_completed_color") && !t2.contains("night_1a2b3c4d"), "{t2}");
        // всё убрали и своего нет — файл не нужен
        assert_eq!(render(Some(&t), &m(&[("background", "")])).unwrap(), None);
    }

    #[test]
    fn rejects_bad_values() {
        assert!(render(None, &m(&[("background", "x:../../a.png")])).is_err());
        assert!(render(None, &m(&[("quest_completed_color", "red")])).is_err());
        assert!(render(None, &m(&[("dependency_line_thickness", "5")])).is_err());
        assert!(render(None, &m(&[("background", "a:b.png; color=#FFF\n[*]")])).is_err());
        assert!(render(None, &m(&[("wiki_url", "http://x")])).is_err());
        assert!(valid("background", "minecraft:textures/block/deepslate_tiles.png; tile_size=32"));
        assert!(valid("dependency_line_thickness", "0.3"));
    }
}
