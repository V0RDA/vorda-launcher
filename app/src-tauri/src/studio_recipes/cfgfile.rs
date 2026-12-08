//! Конфиги модов для «Характеристик»: разбор с местом каждого значения в тексте и точечная замена.
//! Форматы: TOML (Forge/NeoForge 1.13+, многие Fabric), JSON и JSON5 (Fabric, cloth-config), `.cfg` Forge 1.12,
//! `.properties`. Правка меняет только байты значения: комментарии, порядок, отступы и переводы строк остаются
//! как были (после замены файл разбирается заново — отличаться должно только это значение).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Toml,
    Json,
    Cfg,
    Props,
}

impl Kind {
    pub fn of(name: &str) -> Option<Kind> {
        let n = name.to_ascii_lowercase();
        if n.ends_with(".toml") {
            Some(Kind::Toml)
        } else if n.ends_with(".json") || n.ends_with(".json5") || n.ends_with(".jsonc") {
            Some(Kind::Json)
        } else if n.ends_with(".cfg") {
            Some(Kind::Cfg)
        } else if n.ends_with(".properties") {
            Some(Kind::Props)
        } else {
            None
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Num(f64),
    Bool(bool),
    Text(String),
    /// Список: сколько элементов (списки не правим)
    List(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Путь: `section.sub.key`; в JSON — `a.b[2].c`
    pub key: String,
    pub value: Val,
    /// Значение как в файле
    pub raw: String,
    /// Байты значения в тексте
    pub span: (usize, usize),
    /// Комментарий над ключом (и в конце строки)
    pub comment: String,
    /// Допустимые пределы из комментария (`Range: 0.0 ~ 1.0`, `[range: 1 ~ 100, default: 5]`)
    pub range: Option<(f64, f64)>,
    /// Целое (`I:` в `.cfg`, число без точки)
    pub int: bool,
}

pub fn parse(kind: Kind, text: &str) -> Vec<Entry> {
    match kind {
        Kind::Toml => toml(text),
        Kind::Json => Json { s: text.as_bytes(), i: 0, out: Vec::new(), pending: String::new(), depth: 0 }.run(),
        Kind::Cfg => cfg(text),
        Kind::Props => props(text),
    }
}

/// Новое значение ключа: литерал в стиле старого. `Err` — ключа нет, значение не того типа или вне пределов.
pub fn set(kind: Kind, text: &str, key: &str, v: &Val) -> Result<String, String> {
    let all = parse(kind, text);
    let e = all.iter().find(|e| e.key == key).ok_or_else(|| format!("В файле нет настройки {key}."))?;
    let lit = literal(kind, e, v)?;
    let mut out = String::with_capacity(text.len() + lit.len());
    out.push_str(&text[..e.span.0]);
    out.push_str(&lit);
    out.push_str(&text[e.span.1..]);
    // проверка: тот же набор ключей, изменилось только это значение
    let again = parse(kind, &out);
    let same = again.len() == all.len() && again.iter().zip(&all).all(|(a, b)| a.key == b.key && (a.key == key || a.raw == b.raw));
    let got = again.iter().find(|x| x.key == key).map(|x| &x.value);
    if !same || got != Some(v) {
        return Err(format!("Не получилось точно заменить {key} — файл не тронут."));
    }
    Ok(out)
}

fn literal(kind: Kind, e: &Entry, v: &Val) -> Result<String, String> {
    match (&e.value, v) {
        (Val::Num(_), Val::Num(n)) => {
            if !n.is_finite() {
                return Err("Нужно число.".into());
            }
            if let Some((lo, hi)) = e.range {
                if *n < lo - 1e-9 || *n > hi + 1e-9 {
                    // Forge сбросит значение вне пределов на умолчание при загрузке
                    return Err(format!("{} — допустимо от {} до {}.", e.key, num(lo), num(hi)));
                }
            }
            if e.int {
                if n.fract() != 0.0 {
                    return Err(format!("{} — только целое число.", e.key));
                }
                Ok(format!("{}", *n as i64))
            } else {
                let s = num(*n);
                Ok(if s.contains('.') || s.contains('e') { s } else { format!("{s}.0") })
            }
        }
        (Val::Bool(_), Val::Bool(b)) => Ok(b.to_string()),
        // JSON-строка годится и для TOML (обычная строка в кавычках)
        (Val::Text(_), Val::Text(t)) => match kind {
            Kind::Json | Kind::Toml => Ok(serde_json::to_string(t).unwrap_or_default()),
            Kind::Cfg | Kind::Props if t.contains(['\n', '\r']) => Err("Строка в одну линию.".into()),
            Kind::Cfg | Kind::Props => Ok(t.clone()),
        },
        _ => Err(format!("{} — другой тип значения.", e.key)),
    }
}

/// Число без лишних нулей: 1.5, 10, 0.25
pub fn num(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        let s = format!("{n:.6}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn range_of(comment: &str) -> Option<(f64, f64)> {
    let low = comment.to_ascii_lowercase();
    let at = low.find("range:")?;
    let rest = &comment[at + 6..];
    let rest = rest.split(|c| c == ',' || c == ']' || c == '\n').next()?.trim();
    let f = |s: &str| -> Option<f64> {
        let s = s.trim();
        match s {
            "" => None,
            _ => s.parse::<f64>().ok().or_else(|| match s.to_ascii_lowercase().as_str() {
                "inf" | "+inf" | "infinity" => Some(f64::INFINITY),
                "-inf" | "-infinity" => Some(f64::NEG_INFINITY),
                _ => None,
            }),
        }
    };
    if let Some((a, b)) = rest.split_once('~') {
        return Some((f(a)?, f(b)?));
    }
    if let Some(a) = rest.strip_prefix('>') {
        return Some((f(a.trim_start_matches('='))?, f64::INFINITY));
    }
    if let Some(b) = rest.strip_prefix('<') {
        return Some((f64::NEG_INFINITY, f(b.trim_start_matches('='))?));
    }
    None
}

/// Скаляр TOML/properties/cfg по тексту литерала
fn scalar(raw: &str, int_hint: Option<bool>) -> (Val, bool) {
    let t = raw.trim();
    match t {
        "true" => return (Val::Bool(true), false),
        "false" => return (Val::Bool(false), false),
        _ => {}
    }
    if let Some(q) = t.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
        return (Val::Text(serde_json::from_str::<String>(&format!("\"{q}\"")).unwrap_or_else(|_| q.to_string())), false);
    }
    if let Some(q) = t.strip_prefix('\'').and_then(|x| x.strip_suffix('\'')) {
        return (Val::Text(q.to_string()), false);
    }
    let clean = t.replace('_', "");
    if let Ok(n) = clean.parse::<f64>() {
        let int = int_hint.unwrap_or(!clean.contains(['.', 'e', 'E']) && !clean.contains("inf") && !clean.contains("nan"));
        return (Val::Num(n), int);
    }
    (Val::Text(t.to_string()), false)
}

// ---------------------------------------------------------------------------------------------
// TOML (как пишет NightConfig у Forge/NeoForge): `[a.b]`, `key = value  # хвост`, многострочные массивы
// ---------------------------------------------------------------------------------------------

/// Конец значения TOML на строке (без хвостового комментария); `None` — массив не закрыт на этой строке.
fn toml_value_end(line: &str) -> (usize, i32) {
    let b = line.as_bytes();
    let (mut i, mut depth, mut q) = (0, 0i32, 0u8);
    let mut end = b.len();
    while i < b.len() {
        let c = b[i];
        if q != 0 {
            if c == b'\\' && q == b'"' {
                i += 2;
                continue;
            }
            if c == q {
                q = 0;
            }
        } else if c == b'"' || c == b'\'' {
            q = c;
        } else if c == b'[' || c == b'{' {
            depth += 1;
        } else if c == b']' || c == b'}' {
            depth -= 1;
        } else if c == b'#' {
            end = i;
            break;
        }
        i += 1;
    }
    let mut e = end;
    while e > 0 && (b[e - 1] == b' ' || b[e - 1] == b'\t' || b[e - 1] == b'\r') {
        e -= 1;
    }
    (e, depth)
}

fn toml_key(k: &str) -> String {
    // "a.b" в кавычках — один ключ; a.b без кавычек — путь (тоже через точку)
    k.trim().split('.').map(|p| p.trim().trim_matches('"').trim_matches('\'')).collect::<Vec<_>>().join(".")
}

fn toml(text: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut table = String::new();
    let mut comment: Vec<String> = Vec::new();
    let mut pos = 0;
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut li = 0;
    while li < lines.len() {
        let raw_line = lines[li];
        let start = pos;
        pos += raw_line.len();
        li += 1;
        let line = raw_line.trim_end_matches(['\n', '\r']);
        let t = line.trim_start();
        if t.is_empty() {
            continue;
        }
        if let Some(c) = t.strip_prefix('#') {
            comment.push(c.trim().to_string());
            continue;
        }
        if t.starts_with('[') {
            let inner = t.trim_start_matches('[').split(']').next().unwrap_or("");
            table = toml_key(inner);
            comment.clear();
            continue;
        }
        let Some(eq) = line.find('=') else {
            comment.clear();
            continue;
        };
        let key = toml_key(&line[..eq]);
        let full = if table.is_empty() { key } else { format!("{table}.{key}") };
        let after = &line[eq + 1..];
        let lead = after.len() - after.trim_start().len();
        let vstart = start + eq + 1 + lead;
        let (vend_rel, mut depth) = toml_value_end(&after[lead..]);
        let mut vend = vstart + vend_rel;
        let mut tail = after[lead + vend_rel..].trim().trim_start_matches('#').trim().to_string();
        // многострочный массив
        while depth > 0 && li < lines.len() {
            let next = lines[li];
            let nstart = pos;
            pos += next.len();
            li += 1;
            let nl = next.trim_end_matches(['\n', '\r']);
            let (e, d) = toml_value_end(nl);
            depth += d;
            vend = nstart + e;
            if depth <= 0 {
                tail = nl[e..].trim().trim_start_matches('#').trim().to_string();
            }
        }
        let raw = &text[vstart..vend];
        if !tail.is_empty() {
            comment.push(tail);
        }
        let c = comment.join("\n");
        let (value, int) = if raw.starts_with('[') {
            (Val::List(list_len(raw)), false)
        } else {
            scalar(raw, None)
        };
        out.push(Entry { key: full, value, raw: raw.to_string(), span: (vstart, vend), range: range_of(&c), comment: c, int });
        comment.clear();
    }
    out
}

fn list_len(raw: &str) -> usize {
    let inner = raw.trim().trim_start_matches('[').trim_end_matches(']').trim();
    if inner.is_empty() {
        0
    } else {
        inner.split(',').filter(|x| !x.trim().is_empty()).count()
    }
}

// ---------------------------------------------------------------------------------------------
// .properties
// ---------------------------------------------------------------------------------------------

fn props(text: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut comment: Vec<String> = Vec::new();
    let mut pos = 0;
    for raw_line in text.split_inclusive('\n') {
        let start = pos;
        pos += raw_line.len();
        let line = raw_line.trim_end_matches(['\n', '\r']);
        let t = line.trim_start();
        if t.is_empty() {
            comment.clear();
            continue;
        }
        if t.starts_with('#') || t.starts_with('!') {
            comment.push(t[1..].trim().to_string());
            continue;
        }
        let Some(eq) = line.find(['=', ':']) else { continue };
        let key = line[..eq].trim().to_string();
        let after = &line[eq + 1..];
        let lead = after.len() - after.trim_start().len();
        let raw = after.trim();
        let vstart = start + eq + 1 + lead;
        let c = comment.join("\n");
        let (value, int) = scalar(raw, None);
        out.push(Entry { key, value, raw: raw.to_string(), span: (vstart, vstart + raw.len()), range: range_of(&c), comment: c, int });
        comment.clear();
    }
    out
}

// ---------------------------------------------------------------------------------------------
// .cfg Forge 1.12: `category {`, `I:name=1`, `S:list <` … `>`, `# комментарии`
// ---------------------------------------------------------------------------------------------

fn cfg(text: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut path: Vec<String> = Vec::new();
    let mut comment: Vec<String> = Vec::new();
    let mut pos = 0;
    let mut in_list: Option<(String, String, usize)> = None; // ключ, комментарий, элементов
    for raw_line in text.split_inclusive('\n') {
        let start = pos;
        pos += raw_line.len();
        let line = raw_line.trim_end_matches(['\n', '\r']);
        let t = line.trim();
        if let Some((key, c, n)) = in_list.as_mut() {
            if t == ">" {
                out.push(Entry { key: key.clone(), value: Val::List(*n), raw: String::new(), span: (start, start), comment: c.clone(), range: None, int: false });
                in_list = None;
            } else if !t.is_empty() {
                *n += 1;
            }
            continue;
        }
        if t.is_empty() {
            continue;
        }
        if let Some(c) = t.strip_prefix('#') {
            let c = c.trim();
            if !c.chars().all(|x| x == '#') {
                comment.push(c.to_string());
            }
            continue;
        }
        if t == "}" {
            path.pop();
            comment.clear();
            continue;
        }
        if let Some(name) = t.strip_suffix('{') {
            path.push(name.trim().trim_matches('"').to_string());
            comment.clear();
            continue;
        }
        let b = t.as_bytes();
        if b.len() > 2 && b[1] == b':' && b"IDBSL".contains(&b[0]) {
            let ty = b[0];
            let rest = &t[2..];
            let full = |k: &str| {
                let k = k.trim().trim_matches('"');
                if path.is_empty() {
                    k.to_string()
                } else {
                    format!("{}.{k}", path.join("."))
                }
            };
            if let Some(k) = rest.strip_suffix('<') {
                in_list = Some((full(k), comment.join("\n"), 0));
                comment.clear();
                continue;
            }
            let Some(eq) = rest.find('=') else { continue };
            let key = full(&rest[..eq]);
            let val = &rest[eq + 1..];
            let raw = val.trim();
            let lead = line.len() - line.trim_start().len();
            let off = start + lead + 2 + eq + 1 + (val.len() - val.trim_start().len());
            let c = comment.join("\n");
            let (value, int) = match ty {
                b'B' => (Val::Bool(raw.eq_ignore_ascii_case("true")), false),
                b'I' | b'L' => (raw.parse::<f64>().map(Val::Num).unwrap_or(Val::Text(raw.into())), true),
                b'D' => (raw.parse::<f64>().map(Val::Num).unwrap_or(Val::Text(raw.into())), false),
                _ => (Val::Text(raw.to_string()), false),
            };
            out.push(Entry { key, value, raw: raw.to_string(), span: (off, off + raw.len()), range: range_of(&c).or_else(|| min_max(&c)), comment: c, int });
            comment.clear();
        }
    }
    out
}

/// 1.12: `Min: 0` / `Max: 100` отдельными строками
fn min_max(c: &str) -> Option<(f64, f64)> {
    let mut lo = None;
    let mut hi = None;
    for l in c.lines() {
        let l = l.trim();
        if let Some(v) = l.strip_prefix("Min:") {
            lo = v.trim().parse::<f64>().ok();
        }
        if let Some(v) = l.strip_prefix("Max:") {
            hi = v.trim().parse::<f64>().ok();
        }
    }
    match (lo, hi) {
        (None, None) => None,
        (l, h) => Some((l.unwrap_or(f64::NEG_INFINITY), h.unwrap_or(f64::INFINITY))),
    }
}

// ---------------------------------------------------------------------------------------------
// JSON / JSON5: свой разбор — нужны места значений и комментарии (serde их теряет)
// ---------------------------------------------------------------------------------------------

struct Json<'a> {
    s: &'a [u8],
    i: usize,
    out: Vec<Entry>,
    pending: String,
    depth: usize,
}

impl Json<'_> {
    fn run(mut self) -> Vec<Entry> {
        self.ws();
        let _ = self.value(String::new(), false);
        self.out
    }

    /// Пробелы и комментарии; комментарии копятся для следующего ключа
    fn ws(&mut self) {
        loop {
            while self.i < self.s.len() && (self.s[self.i] as char).is_whitespace() {
                self.i += 1;
            }
            if self.s[self.i..].starts_with(b"//") {
                let st = self.i + 2;
                while self.i < self.s.len() && self.s[self.i] != b'\n' {
                    self.i += 1;
                }
                let c = String::from_utf8_lossy(&self.s[st..self.i]).trim().to_string();
                self.note(c);
            } else if self.s[self.i..].starts_with(b"/*") {
                let st = self.i + 2;
                let end = self.s[st..].windows(2).position(|w| w == b"*/").map(|p| st + p).unwrap_or(self.s.len());
                let c = String::from_utf8_lossy(&self.s[st..end]).lines().map(|l| l.trim().trim_start_matches('*').trim()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
                self.note(c);
                self.i = (end + 2).min(self.s.len());
            } else {
                return;
            }
        }
    }

    fn note(&mut self, c: String) {
        if c.is_empty() {
            return;
        }
        if !self.pending.is_empty() {
            self.pending.push('\n');
        }
        self.pending.push_str(&c);
    }

    fn string(&mut self) -> Option<String> {
        let q = self.s[self.i];
        let st = self.i;
        self.i += 1;
        while self.i < self.s.len() && self.s[self.i] != q {
            if self.s[self.i] == b'\\' {
                self.i += 1;
            }
            self.i += 1;
        }
        self.i += 1;
        let raw = std::str::from_utf8(self.s.get(st..self.i.min(self.s.len()))?).ok()?;
        let inner = &raw[1..raw.len().saturating_sub(1)];
        Some(if q == b'"' { serde_json::from_str::<String>(raw).unwrap_or_else(|_| inner.to_string()) } else { inner.replace("\\'", "'") })
    }

    fn value(&mut self, path: String, in_array: bool) -> Option<()> {
        self.depth += 1;
        if self.depth > 64 || self.i >= self.s.len() {
            return None;
        }
        let comment = std::mem::take(&mut self.pending);
        let c = self.s[self.i];
        let r = match c {
            b'{' => {
                self.i += 1;
                loop {
                    self.ws();
                    match self.s.get(self.i)? {
                        b'}' => {
                            self.i += 1;
                            break;
                        }
                        b',' => {
                            self.i += 1;
                            continue;
                        }
                        b'"' | b'\'' => {
                            let k = self.string()?;
                            self.member(&path, &k)?;
                        }
                        _ => {
                            let st = self.i;
                            while self.i < self.s.len() && (self.s[self.i].is_ascii_alphanumeric() || b"_$-".contains(&self.s[self.i])) {
                                self.i += 1;
                            }
                            if self.i == st {
                                return None;
                            }
                            let k = String::from_utf8_lossy(&self.s[st..self.i]).into_owned();
                            self.member(&path, &k)?;
                        }
                    }
                }
                Some(())
            }
            b'[' => {
                self.i += 1;
                let mut n = 0;
                let st = self.i - 1;
                let before = self.out.len();
                loop {
                    self.ws();
                    match self.s.get(self.i)? {
                        b']' => {
                            self.i += 1;
                            break;
                        }
                        b',' => {
                            self.i += 1;
                        }
                        _ => {
                            self.value(format!("{path}[{n}]"), true)?;
                            n += 1;
                        }
                    }
                }
                // список простых значений — одной строкой «N элементов»; объекты в списке — по полям
                if self.out[before..].iter().all(|e| e.key.ends_with(']')) {
                    self.out.truncate(before);
                    let raw = String::from_utf8_lossy(&self.s[st..self.i]).into_owned();
                    self.out.push(Entry { key: path.clone(), value: Val::List(n), raw, span: (st, self.i), comment: comment.clone(), range: None, int: false });
                }
                Some(())
            }
            b'"' | b'\'' => {
                let st = self.i;
                let t = self.string()?;
                self.push(path, Val::Text(t), st, comment, false);
                Some(())
            }
            _ => {
                let st = self.i;
                while self.i < self.s.len() && !b",}] \t\r\n/".contains(&self.s[self.i]) {
                    self.i += 1;
                }
                let raw = std::str::from_utf8(&self.s[st..self.i]).ok()?;
                let v = match raw {
                    "true" => Val::Bool(true),
                    "false" => Val::Bool(false),
                    "null" => Val::Text(String::new()),
                    _ => {
                        let n = raw.trim_start_matches('+');
                        let parsed = if let Some(h) = n.strip_prefix("0x").or_else(|| n.strip_prefix("0X")) {
                            i64::from_str_radix(h, 16).ok().map(|x| x as f64)
                        } else {
                            n.parse::<f64>().ok()
                        };
                        Val::Num(parsed?)
                    }
                };
                let int = matches!(v, Val::Num(_)) && !raw.contains(['.', 'e', 'E']);
                if raw.is_empty() {
                    return None;
                }
                self.push(path, v, st, comment, int);
                Some(())
            }
        };
        let _ = in_array;
        self.depth -= 1;
        r
    }

    fn member(&mut self, path: &str, k: &str) -> Option<()> {
        self.ws();
        if self.s.get(self.i) != Some(&b':') {
            return None;
        }
        self.i += 1;
        self.ws();
        let p = if path.is_empty() { k.to_string() } else { format!("{path}.{k}") };
        self.value(p.clone(), false)?;
        // комментарий в конце строки значения — к этому значению
        let save = self.i;
        while self.i < self.s.len() && (self.s[self.i] == b' ' || self.s[self.i] == b'\t' || self.s[self.i] == b',') {
            self.i += 1;
        }
        if self.s[self.i..].starts_with(b"//") {
            let st = self.i + 2;
            while self.i < self.s.len() && self.s[self.i] != b'\n' {
                self.i += 1;
            }
            let c = String::from_utf8_lossy(&self.s[st..self.i]).trim().to_string();
            if let Some(last) = self.out.last_mut().filter(|e| e.key == p) {
                if !last.comment.is_empty() {
                    last.comment.push('\n');
                }
                last.comment.push_str(&c);
                last.range = range_of(&last.comment);
            }
        } else {
            self.i = save;
        }
        Some(())
    }

    fn push(&mut self, key: String, value: Val, st: usize, comment: String, int: bool) {
        let raw = String::from_utf8_lossy(&self.s[st..self.i]).into_owned();
        self.out.push(Entry { key, value, raw, span: (st, self.i), range: range_of(&comment), comment, int });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORGE: &str = "#Dragonsteel\n[dragonsteel]\n\t#Base damage of dragonsteel weapons\n\t#Range: 0.0 ~ 1000.0\n\tdragonsteelBaseDamage = 25.0\n\t#Range: 1 ~ 10000\n\tdragonsteelBaseDurability = 8000\n\tenableFoo = true # хвост\n\tlist = [\"a\",\n\t  \"b\"]\n\tname = \"x # не комментарий\"\n\n[\"spells.fireball\"]\n\tManaCostMultiplier = 1.0\n";

    #[test]
    fn toml_forge_values_comments_ranges() {
        let e = parse(Kind::Toml, FORGE);
        let k: Vec<&str> = e.iter().map(|e| e.key.as_str()).collect();
        assert_eq!(k, ["dragonsteel.dragonsteelBaseDamage", "dragonsteel.dragonsteelBaseDurability", "dragonsteel.enableFoo", "dragonsteel.list", "dragonsteel.name", "spells.fireball.ManaCostMultiplier"]);
        assert_eq!(e[0].value, Val::Num(25.0));
        assert_eq!(e[0].range, Some((0.0, 1000.0)));
        assert!(e[0].comment.starts_with("Base damage"));
        assert!(e[1].int && e[1].range == Some((1.0, 10000.0)));
        assert_eq!(e[2].comment, "хвост");
        assert_eq!(e[3].value, Val::List(2));
        assert_eq!(e[4].value, Val::Text("x # не комментарий".into()));
        let out = set(Kind::Toml, FORGE, "dragonsteel.dragonsteelBaseDamage", &Val::Num(30.0)).unwrap();
        assert_eq!(out, FORGE.replace("= 25.0", "= 30.0"), "меняются только байты значения");
        assert!(set(Kind::Toml, FORGE, "dragonsteel.dragonsteelBaseDurability", &Val::Num(0.0)).is_err(), "вне Range");
        assert!(set(Kind::Toml, FORGE, "dragonsteel.dragonsteelBaseDurability", &Val::Num(1.5)).is_err(), "целое");
        let out = set(Kind::Toml, FORGE, "dragonsteel.enableFoo", &Val::Bool(false)).unwrap();
        assert!(out.contains("enableFoo = false # хвост"));
        let out = set(Kind::Toml, FORGE, "spells.fireball.ManaCostMultiplier", &Val::Num(2.0)).unwrap();
        assert!(out.ends_with("ManaCostMultiplier = 2.0\n"));
    }

    #[test]
    fn json5_with_comments_and_crlf() {
        let src = "{\r\n  // Урон меча\r\n  // Range: 1 ~ 100\r\n  \"sword\": { damage: 7, speed: -2.4 }, // хвост\r\n  'name': 'x',\r\n  list: [1, 2, 3],\r\n  tiers: [{\"uses\": 250}],\r\n  /* блок */ flag: true,\r\n}\r\n";
        let e = parse(Kind::Json, src);
        let k: Vec<&str> = e.iter().map(|e| e.key.as_str()).collect();
        assert_eq!(k, ["sword.damage", "sword.speed", "name", "list", "tiers[0].uses", "flag"]);
        assert_eq!(e[1].value, Val::Num(-2.4));
        assert_eq!(e[3].value, Val::List(3));
        assert_eq!(e[5].comment, "блок");
        let out = set(Kind::Json, src, "sword.damage", &Val::Num(9.0)).unwrap();
        assert_eq!(out, src.replace("damage: 7", "damage: 9"));
        let out = set(Kind::Json, src, "tiers[0].uses", &Val::Num(300.0)).unwrap();
        assert!(out.contains("{\"uses\": 300}"));
        let out = set(Kind::Json, src, "name", &Val::Text("y\"z".into())).unwrap();
        assert!(out.contains("'name': \"y\\\"z\""));
        assert!(set(Kind::Json, src, "nope", &Val::Num(1.0)).is_err());
    }

    #[test]
    fn forge_1_12_cfg() {
        let src = "# Configuration file\n\ngeneral {\n    # Урон меча\n    # Min: 1\n    # Max: 50\n    I:swordDamage=7\n\n    D:\"attack speed\"=1.6\n    B:enabled=true\n    S:items <\n        minecraft:stick\n        minecraft:dirt\n     >\n\n    sub {\n        # [range: 0.0 ~ 10.0, default: 1.0]\n        D:mult=1.0\n    }\n}\n";
        let e = parse(Kind::Cfg, src);
        let k: Vec<&str> = e.iter().map(|e| e.key.as_str()).collect();
        assert_eq!(k, ["general.swordDamage", "general.attack speed", "general.enabled", "general.items", "general.sub.mult"]);
        assert_eq!(e[0].range, Some((1.0, 50.0)));
        assert!(e[0].int);
        assert_eq!(e[3].value, Val::List(2));
        assert_eq!(e[4].range, Some((0.0, 10.0)));
        let out = set(Kind::Cfg, src, "general.swordDamage", &Val::Num(9.0)).unwrap();
        assert_eq!(out, src.replace("swordDamage=7", "swordDamage=9"));
        let out = set(Kind::Cfg, src, "general.sub.mult", &Val::Num(2.5)).unwrap();
        assert!(out.contains("D:mult=2.5"));
        assert!(set(Kind::Cfg, src, "general.swordDamage", &Val::Num(51.0)).is_err());
    }

    #[test]
    fn properties_file() {
        let src = "# скорость\nspeed=1.5\nname: test\n";
        let e = parse(Kind::Props, src);
        assert_eq!(e[0].value, Val::Num(1.5));
        assert_eq!(e[0].comment, "скорость");
        let out = set(Kind::Props, src, "speed", &Val::Num(2.0)).unwrap();
        assert_eq!(out, "# скорость\nspeed=2.0\nname: test\n");
    }
}
