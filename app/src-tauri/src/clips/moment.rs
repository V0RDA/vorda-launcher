//! `moment.json` от мода Nexus (контракт — `docs/features/clips.md` §6) и подпись ролика по-русски.
//! Файл приходит из папки сборки, то есть из чужих данных: всё проверяется строго, лишнее обрезается.
use crate::util::{self, Res};
use serde::{Deserialize, Serialize};

pub const KINDS: &[&str] = &["boss", "rare_kill", "death", "find", "advancement", "record", "manual"];
const MAX_FILES: usize = 64;
const MAX_TRACK: usize = 4800;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub value: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Video {
    pub files: Vec<String>,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// Секунды от начала первого сегмента до события.
    pub event: f32,
    /// Длина записи, секунды (если мод не прислал — по числу сегментов × 2 с).
    #[serde(default)]
    pub duration: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Moment {
    pub version: u32,
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub at: String,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub fight_ms: u64,
    #[serde(default)]
    pub height: f32,
    #[serde(default)]
    pub cause: String,
    #[serde(default)]
    pub item: String,
    #[serde(default)]
    pub advancement: String,
    #[serde(default)]
    pub record: Option<Record>,
    pub video: Video,
    /// `[t, x, y]` — точка фокуса, доли кадра.
    #[serde(default)]
    pub focus: Vec<[f32; 3]>,
    /// `[t, x, y, w, h]` — ники других игроков, доли кадра.
    #[serde(default)]
    pub tags: Vec<[f32; 5]>,
    #[serde(default)]
    pub minecraft: String,
    #[serde(default)]
    pub dimension: String,
}

/// Имя папки и id момента: `[a-z0-9_-]`, до 64 знаков.
pub fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_') && !id.starts_with('-')
}

/// Имя сегмента: `seg_000.ts` … `seg_999.ts`.
pub fn valid_segment(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() == 10 && name.starts_with("seg_") && name.ends_with(".ts") && b[4..7].iter().all(u8::is_ascii_digit)
}

/// `minecraft:warden`, `mymod:big_boss` — пусто тоже можно.
fn resource_id(s: &str) -> bool {
    s.is_empty() || (s.len() <= 96 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-.:/".contains(&b)))
}

fn frac(v: f32) -> f32 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.5 }
}

impl Moment {
    /// Разбор и проверка; на выходе — нормализованный момент (доли зажаты в 0..1, тексты обрезаны).
    pub fn parse(bytes: &[u8]) -> Res<Moment> {
        let mut m: Moment = serde_json::from_slice(util::strip_bom(bytes)).map_err(|_| "Файл момента повреждён.")?;
        if m.version != 1 {
            return Err("Неизвестная версия файла момента.".into());
        }
        if !valid_id(&m.id) {
            return Err("Неверный id момента.".into());
        }
        if !KINDS.contains(&m.kind.as_str()) {
            return Err("Неизвестный тип момента.".into());
        }
        if util::ms_from_iso(&m.at).is_none() {
            return Err("Неверное время момента.".into());
        }
        if !resource_id(&m.subject) || !resource_id(&m.item) || !resource_id(&m.dimension) {
            return Err("Неверный id сущности или предмета.".into());
        }
        let v = &mut m.video;
        if v.files.is_empty() || v.files.len() > MAX_FILES || !v.files.iter().all(|f| valid_segment(f)) {
            return Err("Неверный список видеофайлов момента.".into());
        }
        if !(160..=3840).contains(&v.width) || !(160..=2160).contains(&v.height) || !(10..=60).contains(&v.fps) {
            return Err("Неверные параметры видео момента.".into());
        }
        if !(v.duration.is_finite() && v.duration > 0.0) {
            v.duration = v.files.len() as f32 * 2.0;
        }
        v.duration = v.duration.min(130.0);
        if !v.event.is_finite() || v.event < 0.0 || v.event > v.duration {
            return Err("Время события вне записи.".into());
        }
        if m.focus.len() > MAX_TRACK || m.tags.len() > MAX_TRACK {
            return Err("Слишком длинная дорожка момента.".into());
        }
        m.focus.retain(|f| f[0].is_finite());
        for f in &mut m.focus {
            f[1] = frac(f[1]);
            f[2] = frac(f[2]);
        }
        m.tags.retain(|t| t.iter().all(|v| v.is_finite()) && t[3] > 0.0 && t[4] > 0.0);
        for t in &mut m.tags {
            for v in t[1..].iter_mut() {
                *v = v.clamp(0.0, 1.0);
            }
        }
        m.cause = util::clean_text(&m.cause, 24);
        m.advancement = util::clean_text(&m.advancement, 64);
        m.minecraft = util::clean_text(&m.minecraft, 16);
        if !m.height.is_finite() || m.height < 0.0 {
            m.height = 0.0;
        }
        if let Some(r) = &mut m.record {
            r.name = util::clean_text(&r.name, 32);
            r.value = util::clean_text(&r.value, 16);
        }
        Ok(m)
    }
}

/// Имя сущности в винительном падеже: «победил Вардена».
fn creature(id: &str) -> Option<&'static str> {
    Some(match id.strip_prefix("minecraft:").unwrap_or(id) {
        "warden" => "Вардена",
        "wither" => "Иссушителя",
        "ender_dragon" => "Эндер-дракона",
        "elder_guardian" => "древнего стража",
        "ravager" => "разорителя",
        "evoker" => "вызывателя",
        "piglin_brute" => "брута пиглинов",
        "breeze" => "вихря",
        "shulker" => "шалкера",
        "ghast" => "гаста",
        _ => return None,
    })
}

/// Творительный падеж: «в бою с Варденом».
fn creature_with(id: &str) -> Option<&'static str> {
    Some(match id.strip_prefix("minecraft:").unwrap_or(id) {
        "warden" => "Варденом",
        "wither" => "Иссушителем",
        "ender_dragon" => "Эндер-драконом",
        "elder_guardian" => "древним стражем",
        _ => return None,
    })
}

/// 84000 → «1:24».
pub fn mmss(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

fn blocks(n: u32) -> &'static str {
    match (n % 10, n % 100) {
        (1, r) if r != 11 => "блок",
        (2..=4, r) if !(12..=14).contains(&r) => "блока",
        _ => "блоков",
    }
}

/// Подпись ролика: короткая, по-русски, без ников и названий миров.
pub fn caption(m: &Moment) -> String {
    match m.kind.as_str() {
        "boss" => {
            let who = creature(&m.subject).unwrap_or("босса");
            if m.fight_ms >= 3000 && m.fight_ms < 3_600_000 {
                format!("Победил {who} за {}", mmss(m.fight_ms))
            } else {
                format!("Победил {who}!")
            }
        }
        "rare_kill" => match creature(&m.subject) {
            Some(who) => format!("Уложил {who}"),
            None => "Редкий трофей".into(),
        },
        "death" => match m.cause.as_str() {
            "fall" if m.height >= 1.0 => {
                let h = m.height.round() as u32;
                format!("Эпично: упал с {h} {}", blocks(h))
            }
            "boss" => match creature_with(&m.subject) {
                Some(who) => format!("Пал в бою с {who}"),
                None => "Пал в бою с боссом".into(),
            },
            "lava" => "Эпично: нырнул в лаву".into(),
            "void" => "Улетел в пустоту".into(),
            "burst" => "Не пережил и секунды".into(),
            _ => "Эпичная смерть".into(),
        },
        "find" => match m.item.strip_prefix("minecraft:").unwrap_or(&m.item) {
            "diamond" | "diamond_ore" | "deepslate_diamond_ore" => "Первые алмазы!".into(),
            "ancient_debris" | "netherite_scrap" => "Первые древние обломки!".into(),
            _ => "Первая находка!".into(),
        },
        "advancement" if !m.advancement.is_empty() => format!("Испытание: «{}»", m.advancement),
        "advancement" => "Редкое достижение!".into(),
        "record" => match &m.record {
            Some(r) if !r.name.is_empty() && !r.value.is_empty() => format!("Рекорд: {} — {}", r.name, r.value),
            _ => "Новый рекорд!".into(),
        },
        _ => "Момент".into(),
    }
}

#[cfg(test)]
pub(crate) fn sample() -> Moment {
    Moment {
        version: 1,
        id: "20261120-184502-boss".into(),
        kind: "boss".into(),
        at: "2026-11-20T18:45:02Z".into(),
        subject: "minecraft:warden".into(),
        fight_ms: 84_000,
        video: Video { files: (0..12).map(|i| format!("seg_{i:03}.ts")).collect(), width: 1280, height: 720, fps: 30, event: 19.6, duration: 24.0 },
        focus: vec![[0.0, 0.5, 0.5], [10.0, 0.7, 0.5], [19.6, 0.3, 0.5]],
        tags: vec![[3.2, 0.61, 0.18, 0.07, 0.03]],
        minecraft: "1.21.11".into(),
        dimension: "minecraft:overworld".into(),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(f: impl FnOnce(&mut Moment)) -> Moment {
        let mut m = sample();
        f(&mut m);
        m
    }

    #[test]
    fn captions_read_like_a_human_wrote_them() {
        assert_eq!(caption(&sample()), "Победил Вардена за 1:24");
        assert_eq!(caption(&with(|m| m.fight_ms = 0)), "Победил Вардена!");
        assert_eq!(caption(&with(|m| m.subject = "cataclysm:ignis".into())), "Победил босса за 1:24");
        assert_eq!(caption(&with(|m| { m.kind = "rare_kill".into(); m.subject = "minecraft:ravager".into() })), "Уложил разорителя");
        assert_eq!(caption(&with(|m| { m.kind = "death".into(); m.cause = "fall".into(); m.height = 47.2 })), "Эпично: упал с 47 блоков");
        assert_eq!(caption(&with(|m| { m.kind = "death".into(); m.cause = "fall".into(); m.height = 21.0 })), "Эпично: упал с 21 блок");
        assert_eq!(caption(&with(|m| { m.kind = "death".into(); m.cause = "fall".into(); m.height = 23.0 })), "Эпично: упал с 23 блока");
        assert_eq!(caption(&with(|m| { m.kind = "death".into(); m.cause = "fall".into(); m.height = 112.0 })), "Эпично: упал с 112 блоков");
        assert_eq!(caption(&with(|m| { m.kind = "death".into(); m.cause = "boss".into() })), "Пал в бою с Варденом");
        assert_eq!(caption(&with(|m| { m.kind = "find".into(); m.item = "minecraft:diamond".into() })), "Первые алмазы!");
        assert_eq!(caption(&with(|m| { m.kind = "find".into(); m.item = "minecraft:ancient_debris".into() })), "Первые древние обломки!");
        assert_eq!(caption(&with(|m| { m.kind = "advancement".into(); m.advancement = "Как мы сюда попали?".into() })), "Испытание: «Как мы сюда попали?»");
        assert_eq!(caption(&with(|m| { m.kind = "record".into(); m.record = Some(Record { name: "Паркур".into(), value: "0:42".into() }) })), "Рекорд: Паркур — 0:42");
        assert_eq!(caption(&with(|m| m.kind = "manual".into())), "Момент");
    }

    #[test]
    fn parse_accepts_the_contract_example_and_normalizes() {
        let mut m = sample();
        m.focus.push([20.0, 7.0, -3.0]);
        m.advancement = "\u{7}очень длинное название достижения, которое не влезет в подпись ролика никак, совсем никак".into();
        let parsed = Moment::parse(&serde_json::to_vec(&m).unwrap()).unwrap();
        assert_eq!(parsed.focus.last().unwrap()[1..], [1.0, 0.0]);
        assert!(parsed.advancement.chars().count() <= 64 && !parsed.advancement.contains('\u{7}'));
        let text = r#"{"version":1,"id":"a-1","type":"manual","at":"2026-11-20T18:45:02Z","video":{"files":["seg_000.ts"],"width":1280,"height":720,"fps":30,"event":1.5}}"#;
        let m = Moment::parse(text.as_bytes()).unwrap();
        assert_eq!(m.video.duration, 2.0);
    }

    #[test]
    fn parse_rejects_hostile_files() {
        let bad = [
            with(|m| m.version = 2),
            with(|m| m.id = "../evil".into()),
            with(|m| m.id = "A".into()),
            with(|m| m.kind = "rm".into()),
            with(|m| m.at = "вчера".into()),
            with(|m| m.subject = "minecraft:warden\"; drop".into()),
            with(|m| m.video.files = vec!["..\\seg_000.ts".into()]),
            with(|m| m.video.files = vec!["seg_000.exe".into()]),
            with(|m| m.video.files = vec![]),
            with(|m| m.video.files = (0..65).map(|i| format!("seg_{i:03}.ts")).collect()),
            with(|m| m.video.width = 100_000),
            with(|m| m.video.fps = 1000),
            with(|m| m.video.event = 99.0),
            with(|m| m.focus = vec![[0.0, 0.5, 0.5]; MAX_TRACK + 1]),
        ];
        for m in bad {
            assert!(Moment::parse(&serde_json::to_vec(&m).unwrap()).is_err(), "{m:?}");
        }
        assert!(Moment::parse(b"not json").is_err());
    }

    #[test]
    fn ids_and_segments() {
        assert!(valid_id("20261120-184502-boss"));
        for bad in ["", "-x", "a/b", "a.b", "Ab", &"x".repeat(65)] {
            assert!(!valid_id(bad), "{bad}");
        }
        assert!(valid_segment("seg_007.ts"));
        for bad in ["seg_7.ts", "seg_0071.ts", "seg_abc.ts", "xeg_000.ts", "seg_000.mp4"] {
            assert!(!valid_segment(bad), "{bad}");
        }
    }
}
