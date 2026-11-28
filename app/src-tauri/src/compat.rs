//! Версии и диапазоны версий модов — по образцу загрузчиков (эталон: `packs/tools/analyze_lib.mjs`,
//! `mavencmp.mjs` сессии «Сборки»).
//! - Forge/NeoForge: `versionRange` — диапазоны Maven, версии сравниваются как Maven `ComparableVersion`.
//! - Fabric/Quilt: предикаты (`>=1.2 <2`, `~1.2`, `^1.2`, `1.20.x`, массив = «любой из»), версии — semver
//!   (часть после `+` не участвует, хвост после `-` — пререлиз).
//!
//! Все проверки возвращают `Option<bool>`: `None` — диапазон или версию разобрать не удалось. Такое
//! не превращается в «совместимо» молча: проверка сборки выдаёт предупреждение `unknown-version`.
use std::cmp::Ordering;

// ---------- Maven ComparableVersion ----------

#[derive(Clone, Debug)]
enum Item {
    Int(u128),
    Str(String),
    List(Vec<Item>),
}

/// Квалификаторы Maven по порядку; неизвестные — после известных, по алфавиту.
/// a/b/m — алиасы alpha/beta/milestone только перед цифрой (`1.0a1`); это решает `parse_maven`.
/// Одиночное `a` (`1.6.9a`) — неизвестный квалификатор, он БОЛЬШЕ релиза.
fn qualifier_rank(s: &str) -> String {
    let s = match s {
        "ga" | "final" | "release" => "",
        "cr" => "rc",
        other => other,
    };
    const ORDER: [&str; 7] = ["alpha", "beta", "milestone", "rc", "snapshot", "", "sp"];
    match ORDER.iter().position(|q| *q == s) {
        Some(i) => i.to_string(),
        None => format!("{}-{s}", ORDER.len()),
    }
}

fn parse_maven(version: &str) -> Item {
    // Every «-» opens a nested list, and normalize/cmp/drop recurse over them: a mods.toml with a 100 000-character
    // version overflowed the stack (security audit 19.11, L-M3). No real version is longer than 128 characters.
    let v: String = version.chars().take(128).collect::<String>().to_ascii_lowercase();
    // Стек вложенных списков: индекс 0 — корень.
    let mut stack: Vec<Vec<Item>> = vec![Vec::new()];
    let mut buf = String::new();
    let mut digits = false;
    fn flush(stack: &mut [Vec<Item>], buf: &mut String, digits: bool) {
        if buf.is_empty() {
            return;
        }
        let item = if digits { Item::Int(buf.parse().unwrap_or(u128::MAX)) } else { Item::Str(std::mem::take(buf)) };
        buf.clear();
        if let Some(top) = stack.last_mut() {
            top.push(item);
        }
    }
    let open = |stack: &mut Vec<Vec<Item>>| stack.push(Vec::new());
    for c in v.chars() {
        match c {
            '.' => {
                if buf.is_empty() {
                    stack.last_mut().unwrap().push(Item::Int(0));
                } else {
                    flush(&mut stack, &mut buf, digits);
                }
            }
            '-' => {
                if buf.is_empty() {
                    stack.last_mut().unwrap().push(Item::Int(0));
                } else {
                    flush(&mut stack, &mut buf, digits);
                }
                open(&mut stack);
            }
            c if c.is_ascii_digit() => {
                if !digits && !buf.is_empty() {
                    // Maven StringItem(followedByDigit): a/b/m перед цифрой — alpha/beta/milestone.
                    let alias = match buf.as_str() {
                        "a" => Some("alpha"),
                        "b" => Some("beta"),
                        "m" => Some("milestone"),
                        _ => None,
                    };
                    if let Some(alias) = alias {
                        buf = alias.to_string();
                    }
                    flush(&mut stack, &mut buf, digits);
                    open(&mut stack);
                }
                digits = true;
                buf.push(c);
            }
            c => {
                if digits && !buf.is_empty() {
                    flush(&mut stack, &mut buf, digits);
                    open(&mut stack);
                }
                digits = false;
                buf.push(c);
            }
        }
    }
    flush(&mut stack, &mut buf, digits);
    while stack.len() > 1 {
        let list = stack.pop().unwrap();
        stack.last_mut().unwrap().push(Item::List(list));
    }
    normalize(Item::List(stack.pop().unwrap()))
}

fn is_null(item: &Item) -> bool {
    match item {
        Item::Int(n) => *n == 0,
        Item::Str(s) => qualifier_rank(s) == qualifier_rank(""),
        Item::List(l) => l.iter().all(is_null),
    }
}

/// Как Maven `normalize()`: хвостовые «нули» (0, "", final…) отбрасываются.
fn normalize(item: Item) -> Item {
    match item {
        Item::List(list) => {
            let mut list: Vec<Item> = list.into_iter().map(normalize).collect();
            while list.last().is_some_and(|i| is_null(i) && !matches!(i, Item::List(_))) {
                list.pop();
            }
            Item::List(list)
        }
        other => other,
    }
}

fn cmp_item(a: Option<&Item>, b: Option<&Item>) -> Ordering {
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(b)) => cmp_item(Some(b), None).reverse(),
        (Some(a), None) => match a {
            Item::Int(n) => if *n == 0 { Ordering::Equal } else { Ordering::Greater },
            Item::Str(s) => qualifier_rank(s).cmp(&qualifier_rank("")),
            Item::List(l) => l.first().map_or(Ordering::Equal, |f| cmp_item(Some(f), None)),
        },
        (Some(Item::Int(x)), Some(Item::Int(y))) => x.cmp(y),
        (Some(Item::Int(_)), Some(_)) => Ordering::Greater,
        (Some(Item::Str(_)), Some(Item::Int(_))) => Ordering::Less,
        (Some(Item::Str(x)), Some(Item::Str(y))) => qualifier_rank(x).cmp(&qualifier_rank(y)),
        (Some(Item::Str(_)), Some(Item::List(_))) => Ordering::Less,
        (Some(Item::List(_)), Some(Item::Int(_))) => Ordering::Less,
        (Some(Item::List(_)), Some(Item::Str(_))) => Ordering::Greater,
        (Some(Item::List(x)), Some(Item::List(y))) => {
            for i in 0..x.len().max(y.len()) {
                let r = cmp_item(x.get(i), y.get(i));
                if r != Ordering::Equal {
                    return r;
                }
            }
            Ordering::Equal
        }
    }
}

/// Сравнение версий как Maven `ComparableVersion` (так сравнивают Forge и NeoForge):
/// `1.0-1` > `1.0`, `1.0-beta` < `1.0`, `47.4.16` > `47.4.10`.
pub fn maven_cmp(a: &str, b: &str) -> Ordering {
    let (a, b) = (strip_build(a), strip_build(b));
    cmp_item(Some(&parse_maven(&a)), Some(&parse_maven(&b)))
}

/// Часть после `+` — метаданные сборки, в сравнении не участвуют.
fn strip_build(v: &str) -> String {
    v.trim().split('+').next().unwrap_or_default().to_string()
}

/// Версия мода, пригодная для сравнения: без «v», без префикса `mcX.Y.Z-`, без подстановок `${…}`.
pub fn clean_version(v: &str) -> Option<String> {
    let mut v = v.trim().trim_start_matches(['v', 'V']).to_string();
    if v.contains("${") || v.is_empty() {
        return None;
    }
    // «mc1.20.1-0.5.8» → «0.5.8».
    if let Some(rest) = v.strip_prefix("mc").or_else(|| v.strip_prefix("MC")) {
        if let Some((mc, tail)) = rest.split_once('-') {
            if mc.starts_with(|c: char| c.is_ascii_digit()) && tail.starts_with(|c: char| c.is_ascii_digit()) {
                v = tail.to_string();
            }
        }
    }
    v.starts_with(|c: char| c.is_ascii_digit()).then_some(v)
}

/// Диапазон Maven. Голая версия без скобок (`1.2`) — «мягкая рекомендация»: по Maven она допускает любую версию.
/// `None` — диапазон с ошибкой (лишние запятые, незакрытые скобки) или версию не понять.
pub fn maven_ok(range: &str, version: &str) -> Option<bool> {
    let range: String = range.chars().filter(|c| !c.is_whitespace()).collect();
    if range.is_empty() || range == "*" {
        return Some(true);
    }
    if !range.starts_with(['[', '(']) {
        return Some(true);
    }
    let version = clean_version(version)?;
    let mut rest = range.as_str();
    let mut any = false;
    while !rest.is_empty() {
        let open = rest.chars().next()?;
        if open != '[' && open != '(' {
            return None;
        }
        let end = rest.find([']', ')'])?;
        let close = rest[end..].chars().next()?;
        let body = &rest[1..end];
        rest = rest[end + 1..].trim_start_matches(',');
        let parts: Vec<&str> = body.split(',').collect();
        let hit = match parts.as_slice() {
            [exact] => {
                if open != '[' || close != ']' || exact.is_empty() {
                    return None;
                }
                maven_cmp(&version, exact) == Ordering::Equal
            }
            [lo, hi] => {
                let lo_ok = lo.is_empty() || {
                    let o = maven_cmp(&version, lo);
                    o == Ordering::Greater || (o == Ordering::Equal && open == '[')
                };
                let hi_ok = hi.is_empty() || {
                    let o = maven_cmp(&version, hi);
                    o == Ordering::Less || (o == Ordering::Equal && close == ']')
                };
                lo_ok && hi_ok
            }
            _ => return None,
        };
        any |= hit;
    }
    Some(any)
}

/// Диапазон Maven без скобок — «мягкий» (для несовместимостей это повод для предупреждения, а не блокировки).
pub fn maven_soft(range: &str) -> bool {
    let r = range.trim();
    !r.is_empty() && r != "*" && !r.starts_with(['[', '('])
}

// ---------- Fabric semver ----------

/// Сравнение версий Fabric: semver, `+сборка` не учитывается, хвост после первого `-` — пререлиз.
pub fn fabric_cmp(a: &str, b: &str) -> Ordering {
    let split = |v: &str| {
        let v = strip_build(v);
        match v.split_once('-') {
            Some((core, pre)) => (core.to_string(), Some(pre.to_string())),
            None => (v, None),
        }
    };
    let (ca, pa) = split(a);
    let (cb, pb) = split(b);
    let num = |s: &str| s.parse::<u128>().ok();
    let (xa, xb): (Vec<&str>, Vec<&str>) = (ca.split('.').collect(), cb.split('.').collect());
    for i in 0..xa.len().max(xb.len()) {
        let x = xa.get(i).copied().unwrap_or("0");
        let y = xb.get(i).copied().unwrap_or("0");
        let o = match (num(x), num(y)) {
            (Some(x), Some(y)) => x.cmp(&y),
            _ => x.cmp(y),
        };
        if o != Ordering::Equal {
            return o;
        }
    }
    match (pa, pb) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(pa), Some(pb)) => {
            let (ya, yb): (Vec<&str>, Vec<&str>) = (pa.split('.').collect(), pb.split('.').collect());
            for i in 0..ya.len().max(yb.len()) {
                let (Some(x), Some(y)) = (ya.get(i), yb.get(i)) else {
                    return if ya.len() < yb.len() { Ordering::Less } else { Ordering::Greater };
                };
                let o = match (num(x), num(y)) {
                    (Some(x), Some(y)) => x.cmp(&y),
                    (Some(_), None) => Ordering::Less,
                    (None, Some(_)) => Ordering::Greater,
                    (None, None) => x.cmp(y),
                };
                if o != Ordering::Equal {
                    return o;
                }
            }
            Ordering::Equal
        }
    }
}

/// Один предикат Fabric (`>=1.2 <2`, `~1.2`, `^1.2`, `1.20.x`, `*`).
fn fabric_predicate(pred: &str, version: &str) -> Option<bool> {
    let pred = pred.trim();
    if pred.is_empty() || pred == "*" {
        return Some(true);
    }
    for term in pred.split_whitespace() {
        let (op, v) = [">=", "<=", ">", "<", "=", "~", "^"]
            .iter()
            .find_map(|op| term.strip_prefix(op).map(|rest| (*op, rest)))
            .unwrap_or(("=", term));
        if v == "*" || v.eq_ignore_ascii_case("x") {
            continue;
        }
        if !v.starts_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        // 1.20.x: совпадение по указанным частям.
        if let Some(pos) = v.split('.').position(|p| matches!(p, "x" | "X" | "*")) {
            let want: Vec<&str> = v.split('.').take(pos).collect();
            let core = strip_build(version);
            let have: Vec<&str> = core.split(['.', '-']).collect();
            let prefix = have.iter().take(want.len()).copied().collect::<Vec<_>>().join(".");
            if op == "=" {
                if fabric_cmp(&prefix, &want.join(".")) != Ordering::Equal {
                    return Some(false);
                }
                continue;
            }
        }
        let o = fabric_cmp(version, v);
        let ok = match op {
            ">=" => o != Ordering::Less,
            "<=" => o != Ordering::Greater,
            ">" => o == Ordering::Greater,
            "<" => o == Ordering::Less,
            "=" => o == Ordering::Equal,
            "~" | "^" => {
                let parts: Vec<u128> = strip_build(v).split(['.', '-']).map_while(|p| p.parse().ok()).collect();
                let upper = match (op, parts.as_slice()) {
                    // ^ — та же мажорная версия (Fabric не делает исключения для 0.x).
                    ("^", [major, ..]) => format!("{}", major + 1),
                    ("~", [major, minor, ..]) => format!("{major}.{}", minor + 1),
                    ("~", [major]) => format!("{}", major + 1),
                    _ => return None,
                };
                o != Ordering::Less && fabric_cmp(version, &upper) == Ordering::Less
            }
            _ => return None,
        };
        if !ok {
            return Some(false);
        }
    }
    Some(true)
}

/// Список предикатов Fabric/Quilt: подходит любой. Пустой список — любая версия.
pub fn fabric_ok(preds: &[String], version: &str) -> Option<bool> {
    if preds.is_empty() || preds.iter().any(|p| matches!(p.trim(), "" | "*")) {
        return Some(true);
    }
    let version = clean_version(version)?;
    let mut unknown = false;
    for p in preds {
        match fabric_predicate(p, &version) {
            Some(true) => return Some(true),
            Some(false) => {}
            None => unknown = true,
        }
    }
    if unknown { None } else { Some(false) }
}

/// Проверка диапазона в любом стиле.
pub fn range_ok(ranges: &[String], maven: bool, version: &str) -> Option<bool> {
    if maven {
        let mut unknown = false;
        if ranges.is_empty() {
            return Some(true);
        }
        for r in ranges {
            match maven_ok(r, version) {
                Some(true) => return Some(true),
                Some(false) => {}
                None => unknown = true,
            }
        }
        if unknown { None } else { Some(false) }
    } else {
        fabric_ok(ranges, version)
    }
}

/// Версии, против которых проверяется диапазон. NeoForge FML 4.0.x (VersionSupportMatrix): на 1.21.1
/// диапазоны `minecraft` засчитывают и 1.21, а `neoforge` — и 21.0.166.
pub fn support_matrix(id: &str, actual: &str, minecraft: &str, loader: &str) -> Vec<String> {
    let mut out = vec![actual.to_string()];
    if loader == "neoforge" && minecraft == "1.21.1" {
        match id {
            "minecraft" => out.push("1.21".into()),
            "neoforge" => out.push("21.0.166".into()),
            _ => {}
        }
    }
    out
}

/// Какая Java нужна этой версии Minecraft (как в профилях Mojang).
pub fn java_for(minecraft: &str) -> u32 {
    use crate::runtime::version::{mc_at_least, mc_tuple};
    // Minecraft 26.x требует Java 25 (javaVersion.majorVersion в манифесте Mojang; ядро и так ставит её — runtime/java.rs,
    // java-runtime-epsilon). 27.11: здесь было 21 — проверка совместимости отклоняла Fabric API и почти все моды 26.x
    // («требует Java >=25, а в сборке 21»), хотя игра запустилась бы на Java 25.
    if mc_tuple(minecraft).is_some_and(|(a, _, _)| a >= 26) {
        25
    } else if mc_tuple(minecraft).is_some_and(|(a, b, c)| a == 1 && (b > 20 || (b == 20 && c >= 5))) {
        21
    } else if mc_at_least(minecraft, 18) {
        17
    } else if mc_at_least(minecraft, 17) {
        16
    } else {
        8
    }
}

/// Forge: версия FML (`loaderVersion` у `javafml`) — это мажорная версия Forge (47.4.16 → 47).
pub fn forge_fml(loader_version: &str) -> String {
    loader_version.split('.').next().unwrap_or(loader_version).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maven_order_matches_comparable_version() {
        assert_eq!(maven_cmp("47.4.16", "47.4.10"), Ordering::Greater);
        assert_eq!(maven_cmp("1.0-1", "1.0"), Ordering::Greater);
        assert_eq!(maven_cmp("1.0-beta", "1.0"), Ordering::Less);
        assert_eq!(maven_cmp("1.0", "1.0.0"), Ordering::Equal);
        assert_eq!(maven_cmp("1.0-rc1", "1.0-beta2"), Ordering::Greater);
        assert_eq!(maven_cmp("1.0.final", "1.0"), Ordering::Equal);
        assert_eq!(maven_cmp("21.1.248", "21.9.0"), Ordering::Less);
        assert_eq!(maven_cmp("1.21.1", "1.21.9"), Ordering::Less);
        // a/b/m — алиасы только перед цифрой (Maven StringItem followedByDigit; эталон packs/tools/mavencmp.mjs).
        assert_eq!(maven_cmp("1.6.9a", "1.6.9"), Ordering::Greater);
        assert_eq!(maven_cmp("1.0.12a", "1.0.12"), Ordering::Greater);
        assert_eq!(maven_cmp("1.0a1", "1.0"), Ordering::Less);
        assert_eq!(maven_cmp("1.0a1", "1.0-alpha-1"), Ordering::Equal);
        assert_eq!(maven_cmp("1.0b2", "1.0a3"), Ordering::Greater);
        assert_eq!(maven_cmp("1.0m1", "1.0-rc1"), Ordering::Less);
        assert_eq!(maven_ok("[1.6.9,)", "1.6.9a"), Some(true));
        assert_eq!(maven_ok("[0.6.2c,)", "0.6.5"), Some(true));
    }

    #[test]
    fn maven_ranges() {
        assert_eq!(maven_ok("[21.9.0,)", "21.1.248"), Some(false));
        assert_eq!(maven_ok("[1.21.9,)", "1.21.1"), Some(false));
        assert_eq!(maven_ok("[47,)", "47.4.16"), Some(true));
        assert_eq!(maven_ok("[1.20,1.21)", "1.20.1"), Some(true));
        assert_eq!(maven_ok("(,1.0],[1.2,)", "1.1"), Some(false));
        assert_eq!(maven_ok("(,1.0],[1.2,)", "1.5"), Some(true));
        assert_eq!(maven_ok("[1.0]", "1.0"), Some(true));
        assert_eq!(maven_ok("*", "anything"), Some(true));
        assert_eq!(maven_ok("1.2", "0.1"), Some(true));
        assert!(maven_soft("1.2") && !maven_soft("[1.2,)"));
        assert_eq!(maven_ok("[1.0,2.0,3.0)", "1.5"), None);
        assert_eq!(maven_ok("[1.0,", "1.5"), None);
        assert_eq!(maven_ok("[1.0,)", "${file.jarVersion}"), None);
    }

    /// Security audit 19.11 (L-M3): a version made of 100 000 «-» separated parts must not overflow the stack.
    #[test]
    fn huge_versions_do_not_overflow_the_stack() {
        let evil = "1-".repeat(100_000);
        let order = std::thread::Builder::new()
            .stack_size(1 << 20)
            .spawn(move || (maven_cmp(&evil, "1.0"), maven_ok(&format!("[{evil},)"), "1.0")))
            .unwrap()
            .join()
            .expect("version comparison must not overflow the stack");
        assert_eq!(order.0, Ordering::Greater);
        assert_eq!(maven_cmp("47.4.16", "47.4.10"), Ordering::Greater);
    }

    #[test]
    fn fabric_predicates() {
        let p = |s: &str| vec![s.to_string()];
        assert_eq!(fabric_ok(&p(">=0.92.2+1.20.1"), "0.92.2+1.11.12+1.20.1"), Some(true)); // Maledictom + FFAPI
        assert_eq!(fabric_ok(&p("^0.4"), "0.9.0"), Some(true));
        assert_eq!(fabric_ok(&p("^0.4"), "1.0.0"), Some(false));
        assert_eq!(fabric_ok(&p("~1.2"), "1.2.9"), Some(true));
        assert_eq!(fabric_ok(&p("~1.2"), "1.3.0"), Some(false));
        assert_eq!(fabric_ok(&p("1.20.x"), "1.20.1"), Some(true));
        assert_eq!(fabric_ok(&p("1.20.x"), "1.21"), Some(false));
        assert_eq!(fabric_ok(&p(">=1.20 <1.21"), "1.20.4"), Some(true));
        assert_eq!(fabric_ok(&["1.19.2".to_string(), "1.20.1".to_string()], "1.20.1"), Some(true));
        assert_eq!(fabric_ok(&p(">=0.15.0"), "0.14.21"), Some(false));
        assert_eq!(fabric_ok(&p(">=1.0.0-beta.1"), "1.0.0-alpha.3"), Some(false));
        assert_eq!(fabric_ok(&p(">=1.0"), "mc1.20.1-1.2.3"), Some(true));
        assert_eq!(fabric_ok(&p(">=foo"), "1.0"), None);
        assert_eq!(fabric_ok(&[], "1.0"), Some(true));
    }

    #[test]
    fn matrix_and_java() {
        assert_eq!(support_matrix("minecraft", "1.21.1", "1.21.1", "neoforge"), vec!["1.21.1", "1.21"]);
        assert_eq!(support_matrix("minecraft", "1.20.1", "1.20.1", "forge"), vec!["1.20.1"]);
        assert_eq!(java_for("1.21.1"), 21);
        assert_eq!(java_for("1.20.4"), 17);
        assert_eq!(java_for("1.20.5"), 21);
        assert_eq!(java_for("1.12.2"), 8);
        assert_eq!(java_for("26.1"), 25);
        assert_eq!(java_for("26.3"), 25);
        assert_eq!(forge_fml("47.4.16"), "47");
        assert_eq!(clean_version("mc1.20.1-0.5.8").as_deref(), Some("0.5.8"));
    }
}
