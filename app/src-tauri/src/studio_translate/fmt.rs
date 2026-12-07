//! Коды форматирования внутри строки и их проверка. Тот же набор, что на сайте (site `lib/studio-translate.mjs`,
//! `tokensOf`): перевод принимается, только если в нём ровно те же коды, что в английской строке (порядок может
//! меняться по смыслу). Регулярных выражений в ядре нет — разбор руками, по байтам.
//!
//! Коды:
//! - printf: `%s`, `%d`, `%1$s`, `%.2f`, `%%`;
//! - MessageFormat: `{0}`, `{1,number}`;
//! - цвет и стиль: `§a`, `§l`, `§r` (и `&a` — только в квестах FTB, там это тоже код);
//! - переносы: настоящий `\n` и записанный двумя символами `\n` (старые .lang);
//! - теги `<b>`, `</b>`, `<br>` (до 40 символов) и макросы Patchouli `$(item)`, `$(l:path)`, `$()`, `$(br)`;
//! - вставки FTB Quests `{@pagebreak}`, `{image:…}` (до 60 символов).
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Lang,
    Quest,
    Book,
}

impl Kind {
    pub fn id(self) -> &'static str {
        match self {
            Kind::Lang => "lang",
            Kind::Quest => "quest",
            Kind::Book => "book",
        }
    }
}

fn is_style(c: char) -> bool {
    matches!(c, '0'..='9' | 'a'..='f' | 'k'..='o' | 'r' | 'A'..='F' | 'K'..='O' | 'R')
}

/// Все коды строки по порядку появления.
pub fn tokens(text: &str, kind: Kind) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let take = match c {
            '%' => printf_len(&chars[i..]),
            '{' => brace_len(&chars[i..]),
            '§' if chars.get(i + 1).copied().is_some_and(is_style) => 2,
            '&' if kind == Kind::Quest && chars.get(i + 1).copied().is_some_and(|n| matches!(n, '0'..='9' | 'a'..='f' | 'k'..='o' | 'r')) => 2,
            '\\' if chars.get(i + 1) == Some(&'n') => 2,
            '\n' => 1,
            '<' => tag_len(&chars[i..]),
            '$' if chars.get(i + 1) == Some(&'(') => macro_len(&chars[i..]),
            _ => 0,
        };
        if take > 0 {
            out.push(chars[i..i + take].iter().collect());
            i += take;
        } else {
            i += 1;
        }
    }
    out
}

/// `%[n$][флаги][ширина][.точность]буква` или `%%`.
fn printf_len(s: &[char]) -> usize {
    let mut i = 1;
    if s.get(1) == Some(&'%') {
        return 2;
    }
    // позиция n$
    let mut j = i;
    while s.get(j).is_some_and(|c| c.is_ascii_digit()) {
        j += 1;
    }
    if j > i && s.get(j) == Some(&'$') {
        i = j + 1;
    }
    while s.get(i).is_some_and(|c| "-#+ 0,(".contains(*c)) {
        i += 1;
    }
    while s.get(i).is_some_and(|c| c.is_ascii_digit()) {
        i += 1;
    }
    if s.get(i) == Some(&'.') {
        let mut k = i + 1;
        while s.get(k).is_some_and(|c| c.is_ascii_digit()) {
            k += 1;
        }
        if k > i + 1 {
            i = k;
        }
    }
    if s.get(i).is_some_and(|c| c.is_ascii_alphabetic()) { i + 1 } else { 0 }
}

/// `{0}`, `{12,number,#}` (без вложенных скобок) и вставки FTB `{@pagebreak}`, `{image:…}`.
fn brace_len(s: &[char]) -> usize {
    let close = s.iter().take(62).position(|c| *c == '}');
    let Some(end) = close else { return 0 };
    let inner = &s[1..end];
    if inner.is_empty() || inner.contains(&'{') {
        return 0;
    }
    let digits = inner.iter().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 && (digits == inner.len() || inner[digits] == ',') {
        return end + 1;
    }
    if inner[0] == '@' && inner.len() > 1 && inner[1..].iter().all(|c| c.is_ascii_alphanumeric() || *c == '_') {
        return end + 1;
    }
    if inner.starts_with(&['i', 'm', 'a', 'g', 'e', ':']) {
        return end + 1;
    }
    0
}

/// `<b>`, `</b>`, `<br/>`, `<color=red>` — латиница в начале, до 40 символов, без `<` внутри.
fn tag_len(s: &[char]) -> usize {
    let start = if s.get(1) == Some(&'/') { 2 } else { 1 };
    if !s.get(start).is_some_and(|c| c.is_ascii_alphabetic()) {
        return 0;
    }
    for (k, c) in s.iter().enumerate().skip(start).take(41) {
        match c {
            '>' => return k + 1,
            '<' | '\n' => return 0,
            _ => {}
        }
    }
    0
}

/// `$(…)` Patchouli, до 40 символов внутри.
fn macro_len(s: &[char]) -> usize {
    for (k, c) in s.iter().enumerate().skip(2).take(41) {
        match c {
            ')' => return k + 1,
            '(' | '\n' => return 0,
            _ => {}
        }
    }
    0
}

/// В переводе ровно те же коды, что в оригинале (как мультимножество).
pub fn same_codes(en: &str, ru: &str, kind: Kind) -> bool {
    let mut a = tokens(en, kind);
    let mut b = tokens(ru, kind);
    a.sort();
    b.sort();
    a == b
}

/// Что потерялось и что лишнее — для подсказки в редакторе: «нет {0}», «лишний %s».
pub fn codes_problem(en: &str, ru: &str, kind: Kind) -> Option<String> {
    let mut missing = tokens(en, kind);
    let mut extra = Vec::new();
    for t in tokens(ru, kind) {
        if let Some(i) = missing.iter().position(|m| *m == t) {
            missing.remove(i);
        } else {
            extra.push(t);
        }
    }
    let show = |t: &String| t.replace('\n', "↵");
    match (missing.first(), extra.first()) {
        (None, None) => None,
        (Some(m), _) => Some(format!("нет {}", show(m))),
        (None, Some(x)) => Some(format!("лишний {}", show(x))),
    }
}

/// Строки, которые не переводят: без букв или голый идентификатор (`minecraft:stone`, `gui.x.y`). Как на сайте.
pub fn untranslatable(text: &str) -> bool {
    let t = text.trim();
    let mut run = 0;
    let mut has_word = false;
    for c in t.chars() {
        if c.is_ascii_alphabetic() {
            run += 1;
            if run >= 2 {
                has_word = true;
                break;
            }
        } else {
            run = 0;
        }
    }
    if !has_word {
        return true;
    }
    t.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_.:-".contains(c))
}

/// Первые 20 шестнадцатеричных цифр SHA-256 английского текста — ключ общего кэша на сайте (`langHash`).
pub fn hash(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    digest.iter().take(10).map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_cover_every_code_family() {
        let t = tokens("§6Mana§r: %s / %1$d %.2f%% {0} {1,number} \\n\n<b>x</b> $(item)y$() {@pagebreak} &a", Kind::Lang);
        assert_eq!(t, vec!["§6", "§r", "%s", "%1$d", "%.2f", "%%", "{0}", "{1,number}", "\\n", "\n", "<b>", "</b>", "$(item)", "$()", "{@pagebreak}"]);
        assert_eq!(tokens("Use &aGreen", Kind::Quest), vec!["&a"], "& — код только в квестах");
        assert!(tokens("R&D for {player}", Kind::Lang).is_empty(), "R&D вне квестов и {{player}} — не коды");
        // «100% sure» — это «% s» (флаг пробел), как и в регулярке сайта: обе стороны считают одинаково
        assert_eq!(tokens("100% sure", Kind::Lang), vec!["% s"]);
    }

    #[test]
    fn codes_must_survive_in_any_order() {
        assert!(same_codes("Summons a {0} for {1} seconds", "На {1} с призывает {0}", Kind::Lang));
        assert!(!same_codes("Summons a {0} for {1} seconds", "Призывает на {1} секунд", Kind::Lang));
        assert_eq!(codes_problem("Summons a {0} for {1}", "Призывает на {1}", Kind::Lang).as_deref(), Some("нет {0}"));
        assert_eq!(codes_problem("Energy", "Энергия %s", Kind::Lang).as_deref(), Some("лишний %s"));
        assert!(same_codes("Line one\nLine two", "Строка один\nСтрока два", Kind::Book));
        assert!(!same_codes("Line one\nLine two", "Строка один и два", Kind::Book));
    }

    #[test]
    fn untranslatable_and_hash_match_the_site() {
        assert!(untranslatable("123 / 456"));
        assert!(untranslatable("minecraft:stone"));
        assert!(untranslatable("gui.create.goggles"));
        assert!(!untranslatable("Iron Ingot"));
        // langHash("Iron Ingot") на сайте: sha256 → первые 10 байт
        assert_eq!(hash("Iron Ingot").len(), 20);
        assert_eq!(hash("a"), "ca978112ca1bbdcafac2");
    }
}
