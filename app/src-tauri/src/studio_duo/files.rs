//! Файлы, которые ходят между участниками: только данные модулей. Исполняемого, jar и скриптов прислать нельзя —
//! ни гостю, ни хозяину. Проверка по содержимому (сигнатура), а не по расширению.

use super::schema::Module;

pub const CHUNK: usize = 64 * 1024;

/// Расширения, которых не бывает внутри шаблона мира, — их кладут только моды и скрипты.
const FORBIDDEN: &[&str] = &["jar", "class", "js", "ts", "zs", "exe", "dll", "so", "dylib", "bat", "cmd", "ps1", "sh", "vbs", "msi", "scr", "com", "py", "lua", "jsm", "mjs", "cjs", "lnk"];

pub struct Rule {
    pub dir: &'static str,
    pub kinds: &'static [Kind],
    pub max: u64,
    /// Шлёт только хозяин (гость принимает).
    pub host_only: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Png,
    Ogg,
    WorldSource,
}

/// Куда и что можно класть по модулю. Путь файла — относительный внутри `dir` сборки, только имя файла.
pub fn rule(m: Module) -> Option<Rule> {
    Some(match m {
        Module::Quests => Rule { dir: "kubejs/assets/vorda_studio/textures/studio", kinds: &[Kind::Png], max: 512 * 1024, host_only: false },
        Module::Publish => Rule { dir: ".vorda/studio/publish/menu", kinds: &[Kind::Png, Kind::Ogg], max: 8 * 1024 * 1024, host_only: false },
        Module::World => Rule { dir: "vorda-studio/world", kinds: &[Kind::WorldSource], max: 64 * 1024 * 1024, host_only: true },
        Module::Recipes | Module::Translate => return None,
    })
}

fn ext(name: &str) -> String {
    name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

/// Имя файла: буквы, цифры, `_-.`, без папок и `..`, одно расширение из разрешённых.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 96 && !name.starts_with('.') && !name.contains("..") && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

/// Проверка файла перед записью. Ok — что это за файл.
pub fn check(m: Module, name: &str, bytes: &[u8], from_host: bool) -> Result<Kind, String> {
    let r = rule(m).ok_or_else(|| format!("В модуле «{}» файлы не передаются.", m.title()))?;
    if r.host_only && !from_host {
        return Err("Этот файл присылает только хозяин сборки.".into());
    }
    if !valid_name(name) {
        return Err("Недопустимое имя файла.".into());
    }
    if bytes.len() as u64 > r.max {
        return Err(format!("Файл больше {} МБ — передай его иначе (например, облаком).", (r.max / 1024 / 1024).max(1)));
    }
    let e = ext(name);
    for k in r.kinds {
        let ok = match k {
            Kind::Png => e == "png" && png_ok(bytes),
            Kind::Ogg => e == "ogg" && bytes.starts_with(b"OggS"),
            Kind::WorldSource => match e.as_str() {
                "zip" => zip_ok(bytes).is_ok(),
                "nbt" | "schem" | "schematic" | "litematic" => bytes.starts_with(&[0x1f, 0x8b]) || bytes.first() == Some(&0x0a),
                "vsw" => bytes.len() >= 4,
                _ => false,
            },
        };
        if ok {
            return Ok(*k);
        }
    }
    if e == "zip" {
        if let Err(why) = zip_ok(bytes) {
            return Err(why);
        }
    }
    Err("Файл не того вида: здесь можно только картинки PNG, музыку OGG или карту.".into())
}

fn png_ok(b: &[u8]) -> bool {
    if b.len() < 24 || !b.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) || &b[12..16] != b"IHDR" {
        return false;
    }
    let w = u32::from_be_bytes([b[16], b[17], b[18], b[19]]);
    let h = u32::from_be_bytes([b[20], b[21], b[22], b[23]]);
    (1..=4096).contains(&w) && (1..=4096).contains(&h)
}

/// Шаблон мира: ни одного запрещённого расширения, пути без `..` и абсолютных, разумный распакованный размер.
pub fn zip_ok(bytes: &[u8]) -> Result<(), String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| "Архив карты не читается.".to_string())?;
    if z.len() > 200_000 {
        return Err("В архиве карты слишком много файлов.".into());
    }
    let mut total: u64 = 0;
    for i in 0..z.len() {
        let f = z.by_index_raw(i).map_err(|_| "Архив карты повреждён.".to_string())?;
        let name = f.name().replace('\\', "/");
        if name.starts_with('/') || name.split('/').any(|p| p == "..") || name.contains(':') {
            return Err("В архиве карты есть пути вне папки мира.".into());
        }
        let e = ext(name.rsplit('/').next().unwrap_or(""));
        if FORBIDDEN.contains(&e.as_str()) {
            return Err(format!("В архиве карты есть «{}» — исполняемые файлы и скрипты передавать нельзя.", name.chars().take(80).collect::<String>()));
        }
        total = total.saturating_add(f.size());
    }
    if total > 4 * 1024 * 1024 * 1024 {
        return Err("Архив карты распаковывается больше чем в 4 ГБ.".into());
    }
    Ok(())
}
