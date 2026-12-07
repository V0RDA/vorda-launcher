//! Поиск для Студии: по русскому и английскому названию, id, моду; с опечатками («алмзная») и с текстом, набранным
//! не в той раскладке («fkvfp» → «алмаз»). Меньше очков — лучше. Переиспользуется квестами.

/// Подготовленный запрос: варианты (как набрано и в другой раскладке) → слова.
pub struct Needle {
    variants: Vec<(Vec<String>, u32)>,
}

const EN: &str = "qwertyuiop[]asdfghjkl;'zxcvbnm,.`";
const RU: &str = "йцукенгшщзхъфывапролджэячсмитьбюё";

pub fn norm(s: &str) -> String {
    s.to_lowercase().replace('ё', "е")
}

fn swap_layout(s: &str) -> String {
    let (en, ru): (Vec<char>, Vec<char>) = (EN.chars().collect(), RU.chars().collect());
    s.chars()
        .map(|c| {
            if let Some(i) = en.iter().position(|&x| x == c) {
                ru[i]
            } else if let Some(i) = ru.iter().position(|&x| x == c) {
                en[i]
            } else {
                c
            }
        })
        .collect()
}

fn split_words(s: &str) -> Vec<String> {
    s.split(|c: char| c.is_whitespace() || ":/_.-,()«»#".contains(c)).filter(|w| !w.is_empty()).map(norm).collect()
}

/// None — пустой запрос (подходит всё).
pub fn needle(text: &str) -> Option<Needle> {
    let t = norm(text.trim());
    if t.is_empty() {
        return None;
    }
    let mut variants = vec![(split_words(&t), 0)];
    let swapped = swap_layout(&t);
    if swapped != t {
        variants.push((split_words(&norm(&swapped)), 3));
    }
    variants.retain(|v| !v.0.is_empty());
    (!variants.is_empty()).then_some(Needle { variants })
}

/// Очки совпадения (меньше — лучше) или None. `fields` — по важности: русское название, английское, id, мод…
pub fn score(n: &Needle, fields: &[&str]) -> Option<u32> {
    let prepared: Vec<(String, Vec<String>)> = fields.iter().map(|f| (norm(f), split_words(f))).collect();
    n.variants.iter().filter_map(|(tokens, extra)| score_tokens(tokens, &prepared).map(|s| s + extra)).min()
}

fn score_tokens(tokens: &[String], fields: &[(String, Vec<String>)]) -> Option<u32> {
    let mut total = 0;
    for t in tokens {
        let mut best: Option<u32> = None;
        for (fi, (whole, words)) in fields.iter().enumerate() {
            let bias = fi as u32;
            let s = if whole.starts_with(t.as_str()) {
                Some(0)
            } else if words.iter().any(|w| w.starts_with(t.as_str())) {
                Some(1)
            } else if whole.contains(t.as_str()) {
                Some(2)
            } else if t.chars().count() >= 4 {
                let limit = if t.chars().count() >= 7 { 2 } else { 1 };
                words.iter().filter_map(|w| fuzzy(t, w, limit)).min().map(|d| 5 + d)
            } else {
                None
            };
            if let Some(s) = s {
                best = Some(best.map_or(s + bias * 3, |b: u32| b.min(s + bias * 3)));
            }
        }
        total += best?;
    }
    Some(total)
}

/// Опечатка: расстояние (замена, вставка, удаление, перестановка соседних) между словом запроса и началом слова
/// названия той же длины (±1) — так «алмзн» найдёт «алмазная».
fn fuzzy(t: &str, w: &str, limit: u32) -> Option<u32> {
    let a: Vec<char> = t.chars().collect();
    let b: Vec<char> = w.chars().collect();
    if b.len() + 1 < a.len() {
        return None;
    }
    let mut best = u32::MAX;
    for len in a.len().saturating_sub(1)..=(a.len() + 1).min(b.len()) {
        best = best.min(osa(&a, &b[..len]));
    }
    (best <= limit).then_some(best)
}

fn osa(a: &[char], b: &[char]) -> u32 {
    let (n, m) = (a.len(), b.len());
    let mut d = vec![vec![0u32; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i as u32;
    }
    for j in 0..=m {
        d[0][j] = j as u32;
    }
    for i in 1..=n {
        for j in 1..=m {
            let cost = u32::from(a[i - 1] != b[j - 1]);
            let mut v = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = v;
        }
    }
    d[n][m]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(q: &str, fields: &[&str]) -> bool {
        score(&needle(q).unwrap(), fields).is_some()
    }

    #[test]
    fn finds_by_any_name_typo_and_layout() {
        let f = ["Алмазная руда", "Diamond Ore", "minecraft:diamond_ore", "Minecraft"];
        assert!(hit("алмаз", &f));
        assert!(hit("diamond", &f));
        assert!(hit("diamond_ore", &f));
        assert!(hit("алмзная", &f), "опечатка");
        assert!(hit("fkvfp", &f), "не та раскладка");
        assert!(hit("руда алмаз", &f), "слова в любом порядке");
        assert!(!hit("железо", &f));
        assert!(hit("ёлка", &["Ёлка"]));
        let pie = score(&needle("пирог").unwrap(), &["Яблочный пирог", "Apple Pie", "farmersdelight:apple_pie", "Farmer's Delight"]).unwrap();
        let other = score(&needle("пирог").unwrap(), &["Кусок торта", "Cake slice", "farmersdelight:cake_slice", "пирог-мод"]).unwrap();
        assert!(pie < other, "совпадение в названии выше, чем в моде");
        assert!(hit("farmer", &["Капуста", "Cabbage", "farmersdelight:cabbage", "Farmer's Delight"]), "по моду");
    }
}
