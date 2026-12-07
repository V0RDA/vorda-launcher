//! Студия · квесты: SNBT и JSON5 книг FTB Quests без потерь.
//!
//! Разбор хранит у каждого узла место в исходном тексте. При записи узел, в котором ничего не меняли (и во всём
//! поддереве тоже), выводится **байт в байт как был**: порядок ключей, комментарии, числа с суффиксами, кавычки,
//! переводы строк. Изменённые узлы пишутся так, как пишет сам FTB Quests в этом диалекте:
//! - `Snbt` (FTB Quests 1.16–1.21, ftblibrary): табуляция, без запятых, `{ }`/`[ ]` для пустых, список из одного
//!   элемента — `[{ … }]`, предметы — в одну строку `{ count: 1, id: "…" }`;
//! - `Json5` (FTB Quests 26.x): два пробела, запятая после каждого элемента;
//! - `Snbt112` (FTB Quests 1.12, запятые между записями) — только чтение, запись как у `Snbt` с запятыми.
//!
//! Только std: модуль проверяется отдельно (`rustc --test`) на настоящих книгах, без сборки всего лаунчера.

use std::fmt::Write as _;

pub const MAX_TEXT: usize = 32 << 20;
const MAX_DEPTH: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
    Snbt,
    Snbt112,
    Json5,
}

/// Как список был записан (чтобы переписанный список выглядел как прежде).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Ещё не записывался — по правилам диалекта.
    Auto,
    /// В одну строку: `{ a: 1, b: 2 }`, `[1, 2]`.
    Inline,
    /// Построчно.
    Multi,
}

#[derive(Clone, Debug)]
pub enum Val {
    Compound { entries: Vec<Entry>, tail: Vec<String>, style: Style },
    /// `prefix` — `I;`/`L;`/`B;` у типизированных массивов.
    List { prefix: Option<char>, items: Vec<Item>, tail: Vec<String>, style: Style },
    /// `raw` — как строка была записана (с кавычками); `None` — новая, пишется в кавычках по правилам FTB.
    Str { value: String, raw: Option<String> },
    /// Число как записано: `16L`, `0.5d`, `1b`, `300`.
    Num(String),
    Bool(bool),
    /// Слово без кавычек, не число: `minecraft:stone`, `null`.
    Bare(String),
}

#[derive(Clone, Debug)]
pub struct Node {
    pub val: Val,
    /// Место в исходном тексте; `None` — узел новый или его структуру поменяли.
    src: Option<(usize, usize)>,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub key: String,
    key_raw: Option<String>,
    /// Комментарии перед записью (вместе с `//`/`/* */`).
    pub comments: Vec<String>,
    pub node: Node,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub comments: Vec<String>,
    pub node: Node,
}

#[derive(Clone, Debug)]
pub struct Doc {
    text: String,
    pub root: Node,
    pub dialect: Dialect,
    lead: String,
    trail: String,
    crlf: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub col: usize,
    pub what: &'static str,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "строка {}, знак {}: {}", self.line, self.col, self.what)
    }
}

// ---------------------------------------------------------------------------------------------
// Разбор
// ---------------------------------------------------------------------------------------------

struct P<'a> {
    s: &'a [u8],
    t: &'a str,
    i: usize,
}

impl<'a> P<'a> {
    fn err(&self, what: &'static str) -> ParseError {
        let upto = &self.t[..self.i.min(self.t.len())];
        let line = upto.matches('\n').count() + 1;
        let col = upto.rsplit('\n').next().map(|l| l.chars().count()).unwrap_or(0) + 1;
        ParseError { line, col, what }
    }
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }
    /// Пробелы и запятые; комментарии собираются в `out`.
    fn trivia(&mut self, out: &mut Vec<String>) -> Result<(), ParseError> {
        loop {
            match self.peek() {
                Some(b' ' | b'\t' | b'\n' | b'\r' | b',') => self.i += 1,
                Some(0xEF) if self.s[self.i..].starts_with(&[0xEF, 0xBB, 0xBF]) => self.i += 3,
                Some(b'/') if self.s.get(self.i + 1) == Some(&b'/') => {
                    let start = self.i;
                    while self.i < self.s.len() && self.s[self.i] != b'\n' {
                        self.i += 1;
                    }
                    out.push(self.t[start..self.i].trim_end_matches('\r').to_string());
                }
                Some(b'/') if self.s.get(self.i + 1) == Some(&b'*') => {
                    let start = self.i;
                    let end = self.t[self.i + 2..].find("*/").ok_or_else(|| self.err("незакрытый комментарий"))?;
                    self.i += 2 + end + 2;
                    out.push(self.t[start..self.i].to_string());
                }
                _ => return Ok(()),
            }
        }
    }
    fn value(&mut self, depth: usize) -> Result<Node, ParseError> {
        if depth > MAX_DEPTH {
            return Err(self.err("слишком глубокая вложенность"));
        }
        let start = self.i;
        let val = match self.peek() {
            None => return Err(self.err("файл обрывается")),
            Some(b'{') => self.compound(depth)?,
            Some(b'[') => self.list(depth)?,
            Some(b'"' | b'\'') => {
                let value = self.quoted()?;
                Val::Str { value, raw: Some(self.t[start..self.i].to_string()) }
            }
            Some(_) => {
                let w = self.bare(false);
                if w.is_empty() {
                    return Err(self.err("неожиданный знак"));
                }
                scalar(w)
            }
        };
        let style_of = |v: &Val, text: &str| -> Style {
            if text.contains('\n') {
                Style::Multi
            } else {
                match v {
                    Val::Compound { .. } | Val::List { .. } => Style::Inline,
                    _ => Style::Auto,
                }
            }
        };
        let span = &self.t[start..self.i];
        let st = style_of(&val, span);
        let val = match val {
            Val::Compound { entries, tail, .. } => Val::Compound { entries, tail, style: st },
            Val::List { prefix, items, tail, .. } => Val::List { prefix, items, tail, style: st },
            v => v,
        };
        Ok(Node { val, src: Some((start, self.i)) })
    }
    fn compound(&mut self, depth: usize) -> Result<Val, ParseError> {
        self.i += 1;
        let mut entries = Vec::new();
        loop {
            let mut comments = Vec::new();
            self.trivia(&mut comments)?;
            match self.peek() {
                None => return Err(self.err("не закрыта фигурная скобка")),
                Some(b'}') => {
                    self.i += 1;
                    return Ok(Val::Compound { entries, tail: comments, style: Style::Auto });
                }
                _ => {}
            }
            let ks = self.i;
            let (key, key_raw) = if matches!(self.peek(), Some(b'"' | b'\'')) {
                let k = self.quoted()?;
                (k, self.t[ks..self.i].to_string())
            } else {
                let k = self.bare(true);
                if k.is_empty() {
                    return Err(self.err("ожидалось имя ключа"));
                }
                (k.to_string(), k.to_string())
            };
            let mut skip = Vec::new();
            self.trivia_no_comma(&mut skip)?;
            if self.peek() != Some(b':') && self.peek() != Some(b'=') {
                return Err(self.err("ожидалось «:» после ключа"));
            }
            self.i += 1;
            self.trivia_no_comma(&mut skip)?;
            let node = self.value(depth + 1)?;
            entries.push(Entry { key, key_raw: Some(key_raw), comments, node });
            if entries.len() > 1 << 20 {
                return Err(self.err("слишком много ключей"));
            }
        }
    }
    fn trivia_no_comma(&mut self, out: &mut Vec<String>) -> Result<(), ParseError> {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.i += 1;
        }
        if self.peek() == Some(b'/') {
            self.trivia(out)?;
        }
        Ok(())
    }
    fn list(&mut self, depth: usize) -> Result<Val, ParseError> {
        self.i += 1;
        let mut prefix = None;
        if let (Some(&c), Some(&b';')) = (self.s.get(self.i), self.s.get(self.i + 1)) {
            if matches!(c, b'B' | b'I' | b'L') {
                prefix = Some(c as char);
                self.i += 2;
            }
        }
        let mut items = Vec::new();
        loop {
            let mut comments = Vec::new();
            self.trivia(&mut comments)?;
            match self.peek() {
                None => return Err(self.err("не закрыта квадратная скобка")),
                Some(b']') => {
                    self.i += 1;
                    return Ok(Val::List { prefix, items, tail: comments, style: Style::Auto });
                }
                _ => {}
            }
            let node = self.value(depth + 1)?;
            items.push(Item { comments, node });
            if items.len() > 1 << 22 {
                return Err(self.err("слишком длинный список"));
            }
        }
    }
    fn quoted(&mut self) -> Result<String, ParseError> {
        let q = self.s[self.i];
        self.i += 1;
        let mut out = String::new();
        loop {
            let rest = &self.t[self.i..];
            let Some(pos) = rest.find(|c| c == q as char || c == '\\') else {
                return Err(self.err("не закрыты кавычки"));
            };
            out.push_str(&rest[..pos]);
            self.i += pos;
            if self.s[self.i] == q {
                self.i += 1;
                return Ok(out);
            }
            // обратная косая
            self.i += 1;
            let Some(c) = self.t[self.i..].chars().next() else { return Err(self.err("не закрыты кавычки")) };
            self.i += c.len_utf8();
            match c {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                'b' => out.push('\u{8}'),
                'f' => out.push('\u{c}'),
                '0' => out.push('\0'),
                'u' => {
                    let hex = self.t.get(self.i..self.i + 4).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()));
                    match hex.and_then(|h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32) {
                        Some(ch) => {
                            out.push(ch);
                            self.i += 4;
                        }
                        None => out.push('u'),
                    }
                }
                '\n' => {}
                other => out.push(other),
            }
        }
    }
    /// Слово без кавычек. Ключ кончается на `:`; значение может содержать `:` (`minecraft:stone`).
    fn bare(&mut self, key: bool) -> &'a str {
        let start = self.i;
        while let Some(c) = self.peek() {
            let stop = matches!(c, b',' | b'}' | b']' | b'{' | b'[' | b'\n' | b'\r' | b' ' | b'\t' | b'"' | b'\'') || (key && (c == b':' || c == b'='));
            if stop {
                break;
            }
            self.i += 1;
        }
        &self.t[start..self.i]
    }
}

fn scalar(w: &str) -> Val {
    match w {
        "true" => return Val::Bool(true),
        "false" => return Val::Bool(false),
        _ => {}
    }
    if number_value(w).is_some() {
        Val::Num(w.to_string())
    } else {
        Val::Bare(w.to_string())
    }
}

/// Число из записи SNBT/JSON5 (без суффикса типа).
pub fn number_value(raw: &str) -> Option<f64> {
    let t = raw.strip_suffix(|c: char| "bBsSlLfFdD".contains(c)).filter(|t| !t.is_empty() && !t.ends_with(['e', 'E'])).unwrap_or(raw);
    let body = t.strip_prefix(['-', '+']).unwrap_or(t);
    if body.is_empty() || !body.as_bytes()[0].is_ascii_digit() && !(body.starts_with('.') && body.len() > 1) {
        if body == "Infinity" || body == "NaN" {
            return t.parse::<f64>().ok().or(Some(f64::NAN));
        }
        return None;
    }
    if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        return i64::from_str_radix(hex, 16).ok().map(|v| if t.starts_with('-') { -(v as f64) } else { v as f64 });
    }
    t.parse::<f64>().ok().filter(|_| body.bytes().all(|b| b.is_ascii_digit() || b"._eE+-".contains(&b)))
}

pub fn parse(text: &str, dialect: Dialect) -> Result<Doc, ParseError> {
    if text.len() > MAX_TEXT {
        return Err(ParseError { line: 1, col: 1, what: "файл слишком большой" });
    }
    let mut p = P { s: text.as_bytes(), t: text, i: 0 };
    let mut lead = Vec::new();
    p.trivia(&mut lead)?;
    let lead_text = text[..p.i].to_string();
    let root = p.value(0)?;
    let rest_start = p.i;
    let mut tail = Vec::new();
    p.trivia(&mut tail)?;
    if p.i < text.len() {
        return Err(p.err("лишний текст после конца"));
    }
    let crlf = text.contains("\r\n");
    Ok(Doc { text: text.to_string(), root, dialect, lead: lead_text, trail: text[rest_start..].to_string(), crlf })
}

/// Диалект по расширению файла и самому тексту (запятые в конце строк — FTB 1.12).
pub fn guess_dialect(path: &str, text: &str) -> Dialect {
    if path.ends_with(".json5") || path.ends_with(".json") {
        return Dialect::Json5;
    }
    let lines = text.lines().take(40).filter(|l| l.trim_end().ends_with(',')).count();
    if lines >= 2 {
        Dialect::Snbt112
    } else {
        Dialect::Snbt
    }
}

// ---------------------------------------------------------------------------------------------
// Чтение значений
// ---------------------------------------------------------------------------------------------

impl Node {
    pub fn new(val: Val) -> Node {
        Node { val, src: None }
    }
    pub fn compound() -> Node {
        Node::new(Val::Compound { entries: Vec::new(), tail: Vec::new(), style: Style::Auto })
    }
    /// Короткая запись в одну строку (как FTB пишет предметы).
    pub fn inline_compound() -> Node {
        Node::new(Val::Compound { entries: Vec::new(), tail: Vec::new(), style: Style::Inline })
    }
    pub fn list(items: Vec<Node>) -> Node {
        Node::new(Val::List { prefix: None, items: items.into_iter().map(|node| Item { comments: Vec::new(), node }).collect(), tail: Vec::new(), style: Style::Auto })
    }
    pub fn str(s: &str) -> Node {
        Node::new(Val::Str { value: s.to_string(), raw: None })
    }
    pub fn bool(b: bool) -> Node {
        Node::new(Val::Bool(b))
    }
    /// Целое: `int` без суффикса, `long` — `L` в SNBT.
    pub fn int(v: i64) -> Node {
        Node::new(Val::Num(v.to_string()))
    }
    pub fn long(v: i64, d: Dialect) -> Node {
        Node::new(Val::Num(if d == Dialect::Json5 { v.to_string() } else { format!("{v}L") }))
    }
    pub fn byte(v: i64, d: Dialect) -> Node {
        Node::new(Val::Num(if d == Dialect::Json5 { v.to_string() } else { format!("{v}b") }))
    }
    pub fn double(v: f64, d: Dialect) -> Node {
        let s = java_double(v);
        Node::new(Val::Num(if d == Dialect::Json5 { s } else { format!("{s}d") }))
    }

    pub fn get(&self, key: &str) -> Option<&Node> {
        match &self.val {
            Val::Compound { entries, .. } => entries.iter().find(|e| e.key == key).map(|e| &e.node),
            _ => None,
        }
    }
    pub fn get_mut(&mut self, key: &str) -> Option<&mut Node> {
        match &mut self.val {
            Val::Compound { entries, .. } => entries.iter_mut().find(|e| e.key == key).map(|e| &mut e.node),
            _ => None,
        }
    }
    pub fn entries(&self) -> &[Entry] {
        match &self.val {
            Val::Compound { entries, .. } => entries,
            _ => &[],
        }
    }
    pub fn is_compound(&self) -> bool {
        matches!(self.val, Val::Compound { .. })
    }
    pub fn items(&self) -> Vec<&Node> {
        match &self.val {
            Val::List { items, .. } => items.iter().map(|i| &i.node).collect(),
            _ => Vec::new(),
        }
    }
    pub fn items_mut(&mut self) -> Vec<&mut Node> {
        match &mut self.val {
            Val::List { items, .. } => items.iter_mut().map(|i| &mut i.node).collect(),
            _ => Vec::new(),
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match &self.val {
            Val::Str { value, .. } => Some(value),
            Val::Bare(w) if w != "null" => Some(w),
            _ => None,
        }
    }
    pub fn as_f64(&self) -> Option<f64> {
        match &self.val {
            Val::Num(raw) => number_value(raw),
            Val::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
            _ => None,
        }
    }
    pub fn as_i64(&self) -> Option<i64> {
        match &self.val {
            Val::Num(raw) => {
                let t = raw.trim_end_matches(|c: char| "bBsSlL".contains(c));
                t.parse::<i64>().ok().or_else(|| t.parse::<u64>().ok().map(|u| u as i64)).or_else(|| number_value(raw).map(|f| f as i64))
            }
            Val::Bool(b) => Some(*b as i64),
            _ => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        match &self.val {
            Val::Bool(b) => Some(*b),
            Val::Num(_) => self.as_i64().map(|v| v != 0),
            _ => None,
        }
    }
    pub fn str_at(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(Node::as_str)
    }
    pub fn f64_at(&self, key: &str) -> Option<f64> {
        self.get(key).and_then(Node::as_f64)
    }
    pub fn i64_at(&self, key: &str) -> Option<i64> {
        self.get(key).and_then(Node::as_i64)
    }
    pub fn bool_at(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(Node::as_bool)
    }
    pub fn list_at(&self, key: &str) -> Vec<&Node> {
        self.get(key).map(Node::items).unwrap_or_default()
    }
    /// Список строк (`description: ["a", "b"]`) или одна строка.
    pub fn strings_at(&self, key: &str) -> Option<Vec<String>> {
        let n = self.get(key)?;
        match &n.val {
            Val::List { .. } => Some(n.items().iter().filter_map(|i| i.as_str().map(str::to_string)).collect()),
            _ => n.as_str().map(|s| vec![s.to_string()]),
        }
    }

    /// Одинаковы по смыслу (числа — по значению, без суффиксов; порядок ключей не важен).
    pub fn same(&self, other: &Node) -> bool {
        match (&self.val, &other.val) {
            (Val::Compound { entries: a, .. }, Val::Compound { entries: b, .. }) => {
                a.len() == b.len() && a.iter().all(|e| other.get(&e.key).is_some_and(|o| e.node.same(o)))
            }
            (Val::List { prefix: pa, items: a, .. }, Val::List { prefix: pb, items: b, .. }) => pa == pb && a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.node.same(&y.node)),
            (Val::Num(_), Val::Num(_)) => match (self.as_f64(), other.as_f64()) {
                (Some(x), Some(y)) => x == y || (x.is_nan() && y.is_nan()),
                _ => false,
            },
            (Val::Bool(a), Val::Bool(b)) => a == b,
            (Val::Bool(_), Val::Num(_)) | (Val::Num(_), Val::Bool(_)) => self.as_i64() == other.as_i64(),
            _ => match (self.as_str(), other.as_str()) {
                (Some(a), Some(b)) => a == b,
                _ => matches!((&self.val, &other.val), (Val::Bare(a), Val::Bare(b)) if a == b),
            },
        }
    }

    // ---------------------------------------------------------------- правка

    /// Ставит значение ключа. Если оно не изменилось по смыслу — ничего не трогает (текст останется как был).
    /// Новый ключ встаёт по алфавиту, если ключи и так шли по алфавиту (так пишет FTB 1.20+), иначе в конец.
    /// Возвращает true, если что-то поменялось.
    pub fn set(&mut self, key: &str, node: Node) -> bool {
        let Val::Compound { entries, .. } = &mut self.val else { return false };
        if let Some(e) = entries.iter_mut().find(|e| e.key == key) {
            if e.node.same(&node) {
                return false;
            }
            e.node = node;
            return true;
        }
        let sorted = entries.len() >= 2 && entries.windows(2).all(|w| w[0].key <= w[1].key);
        let at = if sorted { entries.iter().position(|e| e.key.as_str() > key).unwrap_or(entries.len()) } else { entries.len() };
        entries.insert(at, Entry { key: key.to_string(), key_raw: None, comments: Vec::new(), node });
        self.src = None;
        true
    }
    /// Как `set`, но только если ключа ещё нет (не меняет текст существующих).
    pub fn set_default(&mut self, key: &str, node: Node) -> bool {
        if self.get(key).is_some() {
            return false;
        }
        self.set(key, node)
    }
    pub fn remove(&mut self, key: &str) -> Option<Node> {
        let Val::Compound { entries, .. } = &mut self.val else { return None };
        let at = entries.iter().position(|e| e.key == key)?;
        self.src = None;
        Some(entries.remove(at).node)
    }
    pub fn push(&mut self, node: Node) {
        if let Val::List { items, .. } = &mut self.val {
            items.push(Item { comments: Vec::new(), node });
            self.src = None;
        }
    }
    /// Оставляет в списке только подходящие элементы.
    pub fn retain(&mut self, mut keep: impl FnMut(&Node) -> bool) -> usize {
        let Val::List { items, .. } = &mut self.val else { return 0 };
        let before = items.len();
        items.retain(|i| keep(&i.node));
        let removed = before - items.len();
        if removed > 0 {
            self.src = None;
        }
        removed
    }
    /// Перестраивает список: элементы по порядку `order` (индексы старого списка) — для сортировки по id.
    pub fn reorder(&mut self, order: &[usize]) {
        let Val::List { items, .. } = &mut self.val else { return };
        if order.iter().enumerate().all(|(i, &o)| i == o) && order.len() == items.len() {
            return;
        }
        let old = std::mem::take(items);
        let mut slots: Vec<Option<Item>> = old.into_iter().map(Some).collect();
        for &o in order {
            if let Some(it) = slots.get_mut(o).and_then(Option::take) {
                items.push(it);
            }
        }
        items.extend(slots.into_iter().flatten());
        self.src = None;
    }
    /// Помечает всё поддерево новым (для проверки записи «как FTB»).
    pub fn touch_all(&mut self) {
        self.src = None;
        match &mut self.val {
            Val::Compound { entries, .. } => entries.iter_mut().for_each(|e| {
                e.key_raw = None;
                e.node.touch_all()
            }),
            Val::List { items, .. } => items.iter_mut().for_each(|i| i.node.touch_all()),
            Val::Str { .. } => {}
            _ => {}
        }
    }
    fn clean(&self) -> bool {
        self.src.is_some()
            && match &self.val {
                Val::Compound { entries, .. } => entries.iter().all(|e| e.key_raw.is_some() && e.node.clean()),
                Val::List { items, .. } => items.iter().all(|i| i.node.clean()),
                _ => true,
            }
    }
}

/// Число с плавающей точкой, как его печатает Java (`Double.toString`) для обычных величин: `2.0`, `0.5`, `-3.25`.
pub fn java_double(v: f64) -> String {
    if !v.is_finite() {
        return if v.is_nan() { "NaN".into() } else if v > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    let a = v.abs();
    if a != 0.0 && !(1e-3..1e7).contains(&a) {
        // Java: 1.0E7, 1.0E-4
        let s = format!("{v:e}");
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        let m = if m.contains('.') { m.to_string() } else { format!("{m}.0") };
        return format!("{m}E{e}");
    }
    let s = format!("{v}");
    if s.contains('.') {
        s
    } else {
        format!("{s}.0")
    }
}

// ---------------------------------------------------------------------------------------------
// Запись
// ---------------------------------------------------------------------------------------------

/// Ключ без кавычек: в SNBT FTB — буквы, цифры, `._+-`; в JSON5 — только имя-идентификатор.
fn simple_key(k: &str, d: Dialect) -> bool {
    if d == Dialect::Json5 {
        return k.bytes().next().is_some_and(|b| b.is_ascii_alphabetic() || b == b'_' || b == b'

/// Строка в кавычках, как пишет FTB: `"` и `\` экранируются, переводы строк — `\n`.
pub fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

struct W<'a> {
    text: &'a str,
    d: Dialect,
    nl: &'static str,
    out: String,
}

impl W<'_> {
    fn indent(&mut self, depth: usize) {
        match self.d {
            Dialect::Json5 => (0..depth).for_each(|_| self.out.push_str("  ")),
            _ => (0..depth).for_each(|_| self.out.push('\t')),
        }
    }
    fn sep(&self) -> &'static str {
        match self.d {
            Dialect::Snbt => "",
            _ => ",",
        }
    }
    fn node(&mut self, n: &Node, depth: usize) {
        if n.clean() {
            let (a, b) = n.src.unwrap_or((0, 0));
            let piece = &self.text[a..b];
            self.out.push_str(piece);
            return;
        }
        match &n.val {
            Val::Compound { entries, tail, style } => self.compound(entries, tail, *style, depth),
            Val::List { prefix, items, tail, style } => self.list(*prefix, items, tail, *style, depth),
            Val::Str { value, raw } => {
                let s = raw.clone().unwrap_or_else(|| quote(value));
                self.out.push_str(&s)
            }
            Val::Num(raw) => self.out.push_str(raw),
            Val::Bool(b) => self.out.push_str(if *b { "true" } else { "false" }),
            Val::Bare(w) => self.out.push_str(w),
        }
    }
    /// Пустые: `{ }`/`[ ]` в SNBT, в JSON5 FTB 26.x — скобки на разных строках.
    fn empty(&mut self, open: char, close: char, depth: usize) {
        self.out.push(open);
        if self.d == Dialect::Json5 {
            self.out.push_str(self.nl);
            self.indent(depth);
        } else {
            self.out.push(' ');
        }
        self.out.push(close);
    }
    fn key(&mut self, e: &Entry) {
        match &e.key_raw {
            Some(raw) => self.out.push_str(raw),
            None if simple_key(&e.key, self.d) => self.out.push_str(&e.key),
            None => self.out.push_str(&quote(&e.key)),
        }
    }
    fn comments(&mut self, c: &[String], depth: usize) {
        for line in c {
            self.indent(depth);
            self.out.push_str(line);
            self.out.push_str(self.nl);
        }
    }
    fn compound(&mut self, entries: &[Entry], tail: &[String], style: Style, depth: usize) {
        if entries.is_empty() && tail.is_empty() {
            self.empty('{', '}', depth);
            return;
        }
        let inline = style == Style::Inline && tail.is_empty() && entries.iter().all(|e| e.comments.is_empty());
        if inline {
            self.out.push_str("{ ");
            for (i, e) in entries.iter().enumerate() {
                if i > 0 {
                    self.out.push_str(", ");
                }
                self.key(e);
                self.out.push_str(": ");
                self.node(&e.node, depth);
            }
            self.out.push_str(" }");
            return;
        }
        self.out.push('{');
        self.out.push_str(self.nl);
        let last = entries.len();
        for (i, e) in entries.iter().enumerate() {
            self.comments(&e.comments, depth + 1);
            self.indent(depth + 1);
            self.key(e);
            self.out.push_str(": ");
            self.node(&e.node, depth + 1);
            if self.d == Dialect::Json5 || (self.d == Dialect::Snbt112 && i + 1 < last) {
                self.out.push(',');
            }
            self.out.push_str(self.nl);
        }
        self.comments(tail, depth + 1);
        self.indent(depth);
        self.out.push('}');
    }
    fn list(&mut self, prefix: Option<char>, items: &[Item], tail: &[String], style: Style, depth: usize) {
        if let Some(p) = prefix {
            // FTB пишет массивы построчно (`[I;` и по числу на строке), внутри предметов 1.21 — как ванилла: `[L;1L,2L]`
            let _ = write!(self.out, "[{p};");
            if style == Style::Multi {
                self.out.push_str(self.nl);
                for it in items {
                    self.indent(depth + 1);
                    self.node(&it.node, depth + 1);
                    self.out.push_str(self.nl);
                }
                self.indent(depth);
            } else {
                for (i, it) in items.iter().enumerate() {
                    if i > 0 {
                        self.out.push(',');
                    }
                    self.node(&it.node, depth);
                }
            }
            self.out.push(']');
            return;
        }
        if items.is_empty() && tail.is_empty() {
            self.empty('[', ']', depth);
            return;
        }
        let no_comments = tail.is_empty() && items.iter().all(|i| i.comments.is_empty());
        let simple = items.iter().all(|i| !matches!(i.node.val, Val::Compound { .. } | Val::List { .. }) || i.node.is_inline());
        if style == Style::Inline && no_comments && simple {
            self.out.push('[');
            for (i, it) in items.iter().enumerate() {
                if i > 0 {
                    self.out.push_str(", ");
                }
                self.node(&it.node, depth);
            }
            self.out.push(']');
            return;
        }
        // FTB (SNBT): один элемент — без переноса: `[{ … }]`, `["строка"]`.
        if self.d != Dialect::Json5 && items.len() == 1 && no_comments {
            self.out.push('[');
            self.node(&items[0].node, depth);
            self.out.push(']');
            return;
        }
        self.out.push('[');
        self.out.push_str(self.nl);
        let last = items.len();
        for (i, it) in items.iter().enumerate() {
            self.comments(&it.comments, depth + 1);
            self.indent(depth + 1);
            self.node(&it.node, depth + 1);
            if self.d == Dialect::Json5 || (self.d == Dialect::Snbt112 && i + 1 < last) {
                self.out.push(',');
            }
            self.out.push_str(self.nl);
        }
        self.comments(tail, depth + 1);
        self.indent(depth);
        self.out.push(']');
        let _ = self.sep();
    }
}

impl Node {
    fn is_inline(&self) -> bool {
        match &self.val {
            Val::Compound { style, entries, .. } => *style == Style::Inline || entries.is_empty(),
            Val::List { style, items, prefix, .. } => *style == Style::Inline || items.is_empty() || prefix.is_some(),
            _ => true,
        }
    }
}

impl Doc {
    /// Текст файла: нетронутое — как было, изменённое — как пишет FTB Quests.
    pub fn write(&self) -> String {
        let mut w = W { text: &self.text, d: self.dialect, nl: if self.crlf { "\r\n" } else { "\n" }, out: String::with_capacity(self.text.len() + 256) };
        w.out.push_str(&self.lead);
        w.node(&self.root, 0);
        if self.text.is_empty() && self.trail.is_empty() {
            w.out.push_str(w.nl);
        } else {
            w.out.push_str(&self.trail);
        }
        w.out
    }
    /// Новый пустой файл в диалекте.
    pub fn new(dialect: Dialect, crlf: bool) -> Doc {
        Doc { text: String::new(), root: Node::compound(), dialect, lead: String::new(), trail: String::new(), crlf }
    }
    pub fn changed(&self) -> bool {
        !self.root.clean()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untouched_file_is_byte_identical() {
        let t = "// автор: я\r\n{\r\n\tb: 1b\r\n\ta: \"x\\\"y\"  // хвост\r\n\tc: [I; 1, 2, 3]\r\n\td: [{ e: 2.5d }]\r\n\tf: minecraft:stone\r\n}\r\n";
        let doc = parse(t, Dialect::Snbt).unwrap();
        assert_eq!(doc.write(), t);
        assert!(!doc.changed());
    }

    #[test]
    fn reads_values_like_the_guide() {
        let d = parse("{\n\tid: \"0F1A\"\n\tcount: 4L\n\tdone: true\n\tx: -2.5d\n\tnums: [I; 1, 2]\n\tname: 'single'\n\titem: { id: \"minecraft:iron_ingot\", Count: 1b }\n\tbare: minecraft:stone\n}", Dialect::Snbt).unwrap();
        let r = &d.root;
        assert_eq!(r.str_at("id"), Some("0F1A"));
        assert_eq!(r.i64_at("count"), Some(4));
        assert_eq!(r.bool_at("done"), Some(true));
        assert_eq!(r.f64_at("x"), Some(-2.5));
        assert_eq!(r.list_at("nums").len(), 2);
        assert_eq!(r.str_at("name"), Some("single"));
        assert_eq!(r.get("item").unwrap().i64_at("Count"), Some(1));
        assert_eq!(r.str_at("bare"), Some("minecraft:stone"));
        assert!(parse(&"[".repeat(500), Dialect::Snbt).is_err(), "глубина ограничена");
        assert!(parse("{a: ", Dialect::Snbt).is_err());
        assert!(parse("{ a: ) ] } ::: ", Dialect::Snbt).is_err());
        let e = parse("{\n\ta: 1\n\tb: \"x\n", Dialect::Snbt).unwrap_err();
        assert_eq!(e.line, 3);
    }

    #[test]
    fn edit_touches_only_what_changed() {
        let t = "{\n\tid: \"A\"\n\tquests: [\n\t\t{\n\t\t\tid: \"Q1\"\n\t\t\tx: 0.0d\n\t\t\t// заметка\n\t\t\tweird:   1.50d\n\t\t}\n\t\t{\n\t\t\tid: \"Q2\"\n\t\t\tx:   3.0d\n\t\t}\n\t]\n}\n";
        let mut doc = parse(t, Dialect::Snbt).unwrap();
        // то же значение — текст не меняется
        let q2 = &mut doc.root.get_mut("quests").unwrap().items_mut()[1];
        assert!(!q2.set("x", Node::double(3.0, Dialect::Snbt)));
        assert_eq!(doc.write(), t);
        // другое значение у первого квеста: второй (с кривыми пробелами) — как был, комментарий на месте
        let q1 = &mut doc.root.get_mut("quests").unwrap().items_mut()[0];
        assert!(q1.set("x", Node::double(1.5, Dialect::Snbt)));
        let out = doc.write();
        // ключи изменённого квеста пишутся заново («weird: »), значения — как были («1.50d»)
        assert!(out.contains("\t\t\tx: 1.5d\n\t\t\t// заметка\n\t\t\tweird: 1.50d"), "{out}");
        assert!(out.contains("x:   3.0d"));
        let again = parse(&out, Dialect::Snbt).unwrap();
        assert_eq!(again.root.list_at("quests")[0].f64_at("x"), Some(1.5));
    }

    #[test]
    fn writes_like_ftb() {
        let mut doc = Doc::new(Dialect::Snbt, false);
        doc.root.set("id", Node::str("0123456789ABCDEF"));
        let mut item = Node::inline_compound();
        item.set("count", Node::int(1));
        item.set("id", Node::str("minecraft:stone"));
        let mut task = Node::compound();
        task.set("id", Node::str("1111111111111111"));
        task.set("item", item);
        task.set("type", Node::str("item"));
        doc.root.set("tasks", Node::list(vec![task]));
        doc.root.set("deps", Node::list(vec![]));
        doc.root.set("patchouli:book", Node::str("a\"b"));
        doc.root.set("x", Node::double(2.0, Dialect::Snbt));
        let out = doc.write();
        // ключи шли по алфавиту — новые встают по алфавиту (FTB 1.20+ так и пишет)
        assert_eq!(out, "{\n\tdeps: [ ]\n\tid: \"0123456789ABCDEF\"\n\t\"patchouli:book\": \"a\\\"b\"\n\ttasks: [{\n\t\tid: \"1111111111111111\"\n\t\titem: { count: 1, id: \"minecraft:stone\" }\n\t\ttype: \"item\"\n\t}]\n\tx: 2.0d\n}\n");
        let mut j = Doc::new(Dialect::Json5, false);
        j.root.set("id", Node::str("A"));
        j.root.set("deps", Node::list(vec![Node::str("B")]));
        j.root.set("x", Node::double(0.5, Dialect::Json5));
        j.root.set("links", Node::list(vec![]));
        assert_eq!(j.write(), "{\n  id: \"A\",\n  deps: [\n    \"B\",\n  ],\n  x: 0.5,\n  links: [\n  ],\n}\n");
    }

    #[test]
    fn sorted_keys_stay_sorted() {
        let mut d = parse("{\n\ta: 1\n\tc: 3\n}", Dialect::Snbt).unwrap();
        d.root.set("b", Node::int(2));
        assert_eq!(d.write(), "{\n\ta: 1\n\tb: 2\n\tc: 3\n}");
        let mut d = parse("{\n\tz: 1\n\ta: 3\n}", Dialect::Snbt).unwrap();
        d.root.set("b", Node::int(2));
        assert_eq!(d.write(), "{\n\tz: 1\n\ta: 3\n\tb: 2\n}");
    }

    #[test]
    fn numbers() {
        assert_eq!(java_double(2.0), "2.0");
        assert_eq!(java_double(-0.5999999999999996), "-0.5999999999999996");
        assert_eq!(java_double(26.666666666666668), "26.666666666666668");
        assert_eq!(java_double(1e7), "1.0E7");
        assert_eq!(number_value("5196609362437981520L"), Some(5196609362437981520.0));
        assert_eq!(number_value("1b"), Some(1.0));
        assert_eq!(number_value("-3.5d"), Some(-3.5));
        assert_eq!(number_value("1e5"), Some(1e5));
        assert_eq!(number_value("minecraft:stone"), None);
        assert_eq!(number_value("0d"), Some(0.0));
        let d = parse("{ t: 5196609362437981520L, u: 18446744073709551615L }", Dialect::Snbt).unwrap();
        assert_eq!(d.root.i64_at("t"), Some(5196609362437981520));
        assert_eq!(d.root.i64_at("u"), Some(-1));
    }
}
) && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'

/// Строка в кавычках, как пишет FTB: `"` и `\` экранируются, переводы строк — `\n`.
pub fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

struct W<'a> {
    text: &'a str,
    d: Dialect,
    nl: &'static str,
    out: String,
}

impl W<'_> {
    fn indent(&mut self, depth: usize) {
        match self.d {
            Dialect::Json5 => (0..depth).for_each(|_| self.out.push_str("  ")),
            _ => (0..depth).for_each(|_| self.out.push('\t')),
        }
    }
    fn sep(&self) -> &'static str {
        match self.d {
            Dialect::Snbt => "",
            _ => ",",
        }
    }
    fn node(&mut self, n: &Node, depth: usize) {
        if n.clean() {
            let (a, b) = n.src.unwrap_or((0, 0));
            let piece = &self.text[a..b];
            self.out.push_str(piece);
            return;
        }
        match &n.val {
            Val::Compound { entries, tail, style } => self.compound(entries, tail, *style, depth),
            Val::List { prefix, items, tail, style } => self.list(*prefix, items, tail, *style, depth),
            Val::Str { value, raw } => {
                let s = raw.clone().unwrap_or_else(|| quote(value));
                self.out.push_str(&s)
            }
            Val::Num(raw) => self.out.push_str(raw),
            Val::Bool(b) => self.out.push_str(if *b { "true" } else { "false" }),
            Val::Bare(w) => self.out.push_str(w),
        }
    }
    /// Пустые: `{ }`/`[ ]` в SNBT, в JSON5 FTB 26.x — скобки на разных строках.
    fn empty(&mut self, open: char, close: char, depth: usize) {
        self.out.push(open);
        if self.d == Dialect::Json5 {
            self.out.push_str(self.nl);
            self.indent(depth);
        } else {
            self.out.push(' ');
        }
        self.out.push(close);
    }
    fn key(&mut self, e: &Entry) {
        match &e.key_raw {
            Some(raw) => self.out.push_str(raw),
            None if simple_key(&e.key) => self.out.push_str(&e.key),
            None => self.out.push_str(&quote(&e.key)),
        }
    }
    fn comments(&mut self, c: &[String], depth: usize) {
        for line in c {
            self.indent(depth);
            self.out.push_str(line);
            self.out.push_str(self.nl);
        }
    }
    fn compound(&mut self, entries: &[Entry], tail: &[String], style: Style, depth: usize) {
        if entries.is_empty() && tail.is_empty() {
            self.empty('{', '}', depth);
            return;
        }
        let inline = style == Style::Inline && tail.is_empty() && entries.iter().all(|e| e.comments.is_empty());
        if inline {
            self.out.push_str("{ ");
            for (i, e) in entries.iter().enumerate() {
                if i > 0 {
                    self.out.push_str(", ");
                }
                self.key(e);
                self.out.push_str(": ");
                self.node(&e.node, depth);
            }
            self.out.push_str(" }");
            return;
        }
        self.out.push('{');
        self.out.push_str(self.nl);
        let last = entries.len();
        for (i, e) in entries.iter().enumerate() {
            self.comments(&e.comments, depth + 1);
            self.indent(depth + 1);
            self.key(e);
            self.out.push_str(": ");
            self.node(&e.node, depth + 1);
            if self.d == Dialect::Json5 || (self.d == Dialect::Snbt112 && i + 1 < last) {
                self.out.push(',');
            }
            self.out.push_str(self.nl);
        }
        self.comments(tail, depth + 1);
        self.indent(depth);
        self.out.push('}');
    }
    fn list(&mut self, prefix: Option<char>, items: &[Item], tail: &[String], style: Style, depth: usize) {
        if let Some(p) = prefix {
            // FTB пишет массивы построчно (`[I;` и по числу на строке), внутри предметов 1.21 — как ванилла: `[L;1L,2L]`
            let _ = write!(self.out, "[{p};");
            if style == Style::Multi {
                self.out.push_str(self.nl);
                for it in items {
                    self.indent(depth + 1);
                    self.node(&it.node, depth + 1);
                    self.out.push_str(self.nl);
                }
                self.indent(depth);
            } else {
                for (i, it) in items.iter().enumerate() {
                    if i > 0 {
                        self.out.push(',');
                    }
                    self.node(&it.node, depth);
                }
            }
            self.out.push(']');
            return;
        }
        if items.is_empty() && tail.is_empty() {
            self.empty('[', ']', depth);
            return;
        }
        let no_comments = tail.is_empty() && items.iter().all(|i| i.comments.is_empty());
        let simple = items.iter().all(|i| !matches!(i.node.val, Val::Compound { .. } | Val::List { .. }) || i.node.is_inline());
        if style == Style::Inline && no_comments && simple {
            self.out.push('[');
            for (i, it) in items.iter().enumerate() {
                if i > 0 {
                    self.out.push_str(", ");
                }
                self.node(&it.node, depth);
            }
            self.out.push(']');
            return;
        }
        // FTB (SNBT): один элемент — без переноса: `[{ … }]`, `["строка"]`.
        if self.d != Dialect::Json5 && items.len() == 1 && no_comments {
            self.out.push('[');
            self.node(&items[0].node, depth);
            self.out.push(']');
            return;
        }
        self.out.push('[');
        self.out.push_str(self.nl);
        let last = items.len();
        for (i, it) in items.iter().enumerate() {
            self.comments(&it.comments, depth + 1);
            self.indent(depth + 1);
            self.node(&it.node, depth + 1);
            if self.d == Dialect::Json5 || (self.d == Dialect::Snbt112 && i + 1 < last) {
                self.out.push(',');
            }
            self.out.push_str(self.nl);
        }
        self.comments(tail, depth + 1);
        self.indent(depth);
        self.out.push(']');
        let _ = self.sep();
    }
}

impl Node {
    fn is_inline(&self) -> bool {
        match &self.val {
            Val::Compound { style, entries, .. } => *style == Style::Inline || entries.is_empty(),
            Val::List { style, items, prefix, .. } => *style == Style::Inline || items.is_empty() || prefix.is_some(),
            _ => true,
        }
    }
}

impl Doc {
    /// Текст файла: нетронутое — как было, изменённое — как пишет FTB Quests.
    pub fn write(&self) -> String {
        let mut w = W { text: &self.text, d: self.dialect, nl: if self.crlf { "\r\n" } else { "\n" }, out: String::with_capacity(self.text.len() + 256) };
        w.out.push_str(&self.lead);
        w.node(&self.root, 0);
        if self.text.is_empty() && self.trail.is_empty() {
            w.out.push_str(w.nl);
        } else {
            w.out.push_str(&self.trail);
        }
        w.out
    }
    /// Новый пустой файл в диалекте.
    pub fn new(dialect: Dialect, crlf: bool) -> Doc {
        Doc { text: String::new(), root: Node::compound(), dialect, lead: String::new(), trail: String::new(), crlf }
    }
    pub fn changed(&self) -> bool {
        !self.root.clean()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untouched_file_is_byte_identical() {
        let t = "// автор: я\r\n{\r\n\tb: 1b\r\n\ta: \"x\\\"y\"  // хвост\r\n\tc: [I; 1, 2, 3]\r\n\td: [{ e: 2.5d }]\r\n\tf: minecraft:stone\r\n}\r\n";
        let doc = parse(t, Dialect::Snbt).unwrap();
        assert_eq!(doc.write(), t);
        assert!(!doc.changed());
    }

    #[test]
    fn reads_values_like_the_guide() {
        let d = parse("{\n\tid: \"0F1A\"\n\tcount: 4L\n\tdone: true\n\tx: -2.5d\n\tnums: [I; 1, 2]\n\tname: 'single'\n\titem: { id: \"minecraft:iron_ingot\", Count: 1b }\n\tbare: minecraft:stone\n}", Dialect::Snbt).unwrap();
        let r = &d.root;
        assert_eq!(r.str_at("id"), Some("0F1A"));
        assert_eq!(r.i64_at("count"), Some(4));
        assert_eq!(r.bool_at("done"), Some(true));
        assert_eq!(r.f64_at("x"), Some(-2.5));
        assert_eq!(r.list_at("nums").len(), 2);
        assert_eq!(r.str_at("name"), Some("single"));
        assert_eq!(r.get("item").unwrap().i64_at("Count"), Some(1));
        assert_eq!(r.str_at("bare"), Some("minecraft:stone"));
        assert!(parse(&"[".repeat(500), Dialect::Snbt).is_err(), "глубина ограничена");
        assert!(parse("{a: ", Dialect::Snbt).is_err());
        assert!(parse("{ a: ) ] } ::: ", Dialect::Snbt).is_err());
        let e = parse("{\n\ta: 1\n\tb: \"x\n", Dialect::Snbt).unwrap_err();
        assert_eq!(e.line, 3);
    }

    #[test]
    fn edit_touches_only_what_changed() {
        let t = "{\n\tid: \"A\"\n\tquests: [\n\t\t{\n\t\t\tid: \"Q1\"\n\t\t\tx: 0.0d\n\t\t\t// заметка\n\t\t\tweird:   1.50d\n\t\t}\n\t\t{\n\t\t\tid: \"Q2\"\n\t\t\tx:   3.0d\n\t\t}\n\t]\n}\n";
        let mut doc = parse(t, Dialect::Snbt).unwrap();
        // то же значение — текст не меняется
        let q2 = &mut doc.root.get_mut("quests").unwrap().items_mut()[1];
        assert!(!q2.set("x", Node::double(3.0, Dialect::Snbt)));
        assert_eq!(doc.write(), t);
        // другое значение у первого квеста: второй (с кривыми пробелами) — как был, комментарий на месте
        let q1 = &mut doc.root.get_mut("quests").unwrap().items_mut()[0];
        assert!(q1.set("x", Node::double(1.5, Dialect::Snbt)));
        let out = doc.write();
        // ключи изменённого квеста пишутся заново («weird: »), значения — как были («1.50d»)
        assert!(out.contains("\t\t\tx: 1.5d\n\t\t\t// заметка\n\t\t\tweird: 1.50d"), "{out}");
        assert!(out.contains("x:   3.0d"));
        let again = parse(&out, Dialect::Snbt).unwrap();
        assert_eq!(again.root.list_at("quests")[0].f64_at("x"), Some(1.5));
    }

    #[test]
    fn writes_like_ftb() {
        let mut doc = Doc::new(Dialect::Snbt, false);
        doc.root.set("id", Node::str("0123456789ABCDEF"));
        let mut item = Node::inline_compound();
        item.set("count", Node::int(1));
        item.set("id", Node::str("minecraft:stone"));
        let mut task = Node::compound();
        task.set("id", Node::str("1111111111111111"));
        task.set("item", item);
        task.set("type", Node::str("item"));
        doc.root.set("tasks", Node::list(vec![task]));
        doc.root.set("deps", Node::list(vec![]));
        doc.root.set("patchouli:book", Node::str("a\"b"));
        doc.root.set("x", Node::double(2.0, Dialect::Snbt));
        let out = doc.write();
        // ключи шли по алфавиту — новые встают по алфавиту (FTB 1.20+ так и пишет)
        assert_eq!(out, "{\n\tdeps: [ ]\n\tid: \"0123456789ABCDEF\"\n\t\"patchouli:book\": \"a\\\"b\"\n\ttasks: [{\n\t\tid: \"1111111111111111\"\n\t\titem: { count: 1, id: \"minecraft:stone\" }\n\t\ttype: \"item\"\n\t}]\n\tx: 2.0d\n}\n");
        let mut j = Doc::new(Dialect::Json5, false);
        j.root.set("id", Node::str("A"));
        j.root.set("deps", Node::list(vec![Node::str("B")]));
        j.root.set("x", Node::double(0.5, Dialect::Json5));
        j.root.set("links", Node::list(vec![]));
        assert_eq!(j.write(), "{\n  id: \"A\",\n  deps: [\n    \"B\",\n  ],\n  x: 0.5,\n  links: [\n  ],\n}\n");
    }

    #[test]
    fn sorted_keys_stay_sorted() {
        let mut d = parse("{\n\ta: 1\n\tc: 3\n}", Dialect::Snbt).unwrap();
        d.root.set("b", Node::int(2));
        assert_eq!(d.write(), "{\n\ta: 1\n\tb: 2\n\tc: 3\n}");
        let mut d = parse("{\n\tz: 1\n\ta: 3\n}", Dialect::Snbt).unwrap();
        d.root.set("b", Node::int(2));
        assert_eq!(d.write(), "{\n\tz: 1\n\ta: 3\n\tb: 2\n}");
    }

    #[test]
    fn numbers() {
        assert_eq!(java_double(2.0), "2.0");
        assert_eq!(java_double(-0.5999999999999996), "-0.5999999999999996");
        assert_eq!(java_double(26.666666666666668), "26.666666666666668");
        assert_eq!(java_double(1e7), "1.0E7");
        assert_eq!(number_value("5196609362437981520L"), Some(5196609362437981520.0));
        assert_eq!(number_value("1b"), Some(1.0));
        assert_eq!(number_value("-3.5d"), Some(-3.5));
        assert_eq!(number_value("1e5"), Some(1e5));
        assert_eq!(number_value("minecraft:stone"), None);
        assert_eq!(number_value("0d"), Some(0.0));
        let d = parse("{ t: 5196609362437981520L, u: 18446744073709551615L }", Dialect::Snbt).unwrap();
        assert_eq!(d.root.i64_at("t"), Some(5196609362437981520));
        assert_eq!(d.root.i64_at("u"), Some(-1));
    }
}
);
    }
    !k.is_empty() && k.bytes().all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b)) && number_value(k).is_none() && k != "true" && k != "false"
}

/// Строка в кавычках, как пишет FTB: `"` и `\` экранируются, переводы строк — `\n`.
pub fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

struct W<'a> {
    text: &'a str,
    d: Dialect,
    nl: &'static str,
    out: String,
}

impl W<'_> {
    fn indent(&mut self, depth: usize) {
        match self.d {
            Dialect::Json5 => (0..depth).for_each(|_| self.out.push_str("  ")),
            _ => (0..depth).for_each(|_| self.out.push('\t')),
        }
    }
    fn sep(&self) -> &'static str {
        match self.d {
            Dialect::Snbt => "",
            _ => ",",
        }
    }
    fn node(&mut self, n: &Node, depth: usize) {
        if n.clean() {
            let (a, b) = n.src.unwrap_or((0, 0));
            let piece = &self.text[a..b];
            self.out.push_str(piece);
            return;
        }
        match &n.val {
            Val::Compound { entries, tail, style } => self.compound(entries, tail, *style, depth),
            Val::List { prefix, items, tail, style } => self.list(*prefix, items, tail, *style, depth),
            Val::Str { value, raw } => {
                let s = raw.clone().unwrap_or_else(|| quote(value));
                self.out.push_str(&s)
            }
            Val::Num(raw) => self.out.push_str(raw),
            Val::Bool(b) => self.out.push_str(if *b { "true" } else { "false" }),
            Val::Bare(w) => self.out.push_str(w),
        }
    }
    /// Пустые: `{ }`/`[ ]` в SNBT, в JSON5 FTB 26.x — скобки на разных строках.
    fn empty(&mut self, open: char, close: char, depth: usize) {
        self.out.push(open);
        if self.d == Dialect::Json5 {
            self.out.push_str(self.nl);
            self.indent(depth);
        } else {
            self.out.push(' ');
        }
        self.out.push(close);
    }
    fn key(&mut self, e: &Entry) {
        match &e.key_raw {
            Some(raw) => self.out.push_str(raw),
            None if simple_key(&e.key) => self.out.push_str(&e.key),
            None => self.out.push_str(&quote(&e.key)),
        }
    }
    fn comments(&mut self, c: &[String], depth: usize) {
        for line in c {
            self.indent(depth);
            self.out.push_str(line);
            self.out.push_str(self.nl);
        }
    }
    fn compound(&mut self, entries: &[Entry], tail: &[String], style: Style, depth: usize) {
        if entries.is_empty() && tail.is_empty() {
            self.empty('{', '}', depth);
            return;
        }
        let inline = style == Style::Inline && tail.is_empty() && entries.iter().all(|e| e.comments.is_empty());
        if inline {
            self.out.push_str("{ ");
            for (i, e) in entries.iter().enumerate() {
                if i > 0 {
                    self.out.push_str(", ");
                }
                self.key(e);
                self.out.push_str(": ");
                self.node(&e.node, depth);
            }
            self.out.push_str(" }");
            return;
        }
        self.out.push('{');
        self.out.push_str(self.nl);
        let last = entries.len();
        for (i, e) in entries.iter().enumerate() {
            self.comments(&e.comments, depth + 1);
            self.indent(depth + 1);
            self.key(e);
            self.out.push_str(": ");
            self.node(&e.node, depth + 1);
            if self.d == Dialect::Json5 || (self.d == Dialect::Snbt112 && i + 1 < last) {
                self.out.push(',');
            }
            self.out.push_str(self.nl);
        }
        self.comments(tail, depth + 1);
        self.indent(depth);
        self.out.push('}');
    }
    fn list(&mut self, prefix: Option<char>, items: &[Item], tail: &[String], style: Style, depth: usize) {
        if let Some(p) = prefix {
            // FTB пишет массивы построчно (`[I;` и по числу на строке), внутри предметов 1.21 — как ванилла: `[L;1L,2L]`
            let _ = write!(self.out, "[{p};");
            if style == Style::Multi {
                self.out.push_str(self.nl);
                for it in items {
                    self.indent(depth + 1);
                    self.node(&it.node, depth + 1);
                    self.out.push_str(self.nl);
                }
                self.indent(depth);
            } else {
                for (i, it) in items.iter().enumerate() {
                    if i > 0 {
                        self.out.push(',');
                    }
                    self.node(&it.node, depth);
                }
            }
            self.out.push(']');
            return;
        }
        if items.is_empty() && tail.is_empty() {
            self.empty('[', ']', depth);
            return;
        }
        let no_comments = tail.is_empty() && items.iter().all(|i| i.comments.is_empty());
        let simple = items.iter().all(|i| !matches!(i.node.val, Val::Compound { .. } | Val::List { .. }) || i.node.is_inline());
        if style == Style::Inline && no_comments && simple {
            self.out.push('[');
            for (i, it) in items.iter().enumerate() {
                if i > 0 {
                    self.out.push_str(", ");
                }
                self.node(&it.node, depth);
            }
            self.out.push(']');
            return;
        }
        // FTB (SNBT): один элемент — без переноса: `[{ … }]`, `["строка"]`.
        if self.d != Dialect::Json5 && items.len() == 1 && no_comments {
            self.out.push('[');
            self.node(&items[0].node, depth);
            self.out.push(']');
            return;
        }
        self.out.push('[');
        self.out.push_str(self.nl);
        let last = items.len();
        for (i, it) in items.iter().enumerate() {
            self.comments(&it.comments, depth + 1);
            self.indent(depth + 1);
            self.node(&it.node, depth + 1);
            if self.d == Dialect::Json5 || (self.d == Dialect::Snbt112 && i + 1 < last) {
                self.out.push(',');
            }
            self.out.push_str(self.nl);
        }
        self.comments(tail, depth + 1);
        self.indent(depth);
        self.out.push(']');
        let _ = self.sep();
    }
}

impl Node {
    fn is_inline(&self) -> bool {
        match &self.val {
            Val::Compound { style, entries, .. } => *style == Style::Inline || entries.is_empty(),
            Val::List { style, items, prefix, .. } => *style == Style::Inline || items.is_empty() || prefix.is_some(),
            _ => true,
        }
    }
}

impl Doc {
    /// Текст файла: нетронутое — как было, изменённое — как пишет FTB Quests.
    pub fn write(&self) -> String {
        let mut w = W { text: &self.text, d: self.dialect, nl: if self.crlf { "\r\n" } else { "\n" }, out: String::with_capacity(self.text.len() + 256) };
        w.out.push_str(&self.lead);
        w.node(&self.root, 0);
        if self.text.is_empty() && self.trail.is_empty() {
            w.out.push_str(w.nl);
        } else {
            w.out.push_str(&self.trail);
        }
        w.out
    }
    /// Новый пустой файл в диалекте.
    pub fn new(dialect: Dialect, crlf: bool) -> Doc {
        Doc { text: String::new(), root: Node::compound(), dialect, lead: String::new(), trail: String::new(), crlf }
    }
    pub fn changed(&self) -> bool {
        !self.root.clean()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untouched_file_is_byte_identical() {
        let t = "// автор: я\r\n{\r\n\tb: 1b\r\n\ta: \"x\\\"y\"  // хвост\r\n\tc: [I; 1, 2, 3]\r\n\td: [{ e: 2.5d }]\r\n\tf: minecraft:stone\r\n}\r\n";
        let doc = parse(t, Dialect::Snbt).unwrap();
        assert_eq!(doc.write(), t);
        assert!(!doc.changed());
    }

    #[test]
    fn reads_values_like_the_guide() {
        let d = parse("{\n\tid: \"0F1A\"\n\tcount: 4L\n\tdone: true\n\tx: -2.5d\n\tnums: [I; 1, 2]\n\tname: 'single'\n\titem: { id: \"minecraft:iron_ingot\", Count: 1b }\n\tbare: minecraft:stone\n}", Dialect::Snbt).unwrap();
        let r = &d.root;
        assert_eq!(r.str_at("id"), Some("0F1A"));
        assert_eq!(r.i64_at("count"), Some(4));
        assert_eq!(r.bool_at("done"), Some(true));
        assert_eq!(r.f64_at("x"), Some(-2.5));
        assert_eq!(r.list_at("nums").len(), 2);
        assert_eq!(r.str_at("name"), Some("single"));
        assert_eq!(r.get("item").unwrap().i64_at("Count"), Some(1));
        assert_eq!(r.str_at("bare"), Some("minecraft:stone"));
        assert!(parse(&"[".repeat(500), Dialect::Snbt).is_err(), "глубина ограничена");
        assert!(parse("{a: ", Dialect::Snbt).is_err());
        assert!(parse("{ a: ) ] } ::: ", Dialect::Snbt).is_err());
        let e = parse("{\n\ta: 1\n\tb: \"x\n", Dialect::Snbt).unwrap_err();
        assert_eq!(e.line, 3);
    }

    #[test]
    fn edit_touches_only_what_changed() {
        let t = "{\n\tid: \"A\"\n\tquests: [\n\t\t{\n\t\t\tid: \"Q1\"\n\t\t\tx: 0.0d\n\t\t\t// заметка\n\t\t\tweird:   1.50d\n\t\t}\n\t\t{\n\t\t\tid: \"Q2\"\n\t\t\tx:   3.0d\n\t\t}\n\t]\n}\n";
        let mut doc = parse(t, Dialect::Snbt).unwrap();
        // то же значение — текст не меняется
        let q2 = &mut doc.root.get_mut("quests").unwrap().items_mut()[1];
        assert!(!q2.set("x", Node::double(3.0, Dialect::Snbt)));
        assert_eq!(doc.write(), t);
        // другое значение у первого квеста: второй (с кривыми пробелами) — как был, комментарий на месте
        let q1 = &mut doc.root.get_mut("quests").unwrap().items_mut()[0];
        assert!(q1.set("x", Node::double(1.5, Dialect::Snbt)));
        let out = doc.write();
        // ключи изменённого квеста пишутся заново («weird: »), значения — как были («1.50d»)
        assert!(out.contains("\t\t\tx: 1.5d\n\t\t\t// заметка\n\t\t\tweird: 1.50d"), "{out}");
        assert!(out.contains("x:   3.0d"));
        let again = parse(&out, Dialect::Snbt).unwrap();
        assert_eq!(again.root.list_at("quests")[0].f64_at("x"), Some(1.5));
    }

    #[test]
    fn writes_like_ftb() {
        let mut doc = Doc::new(Dialect::Snbt, false);
        doc.root.set("id", Node::str("0123456789ABCDEF"));
        let mut item = Node::inline_compound();
        item.set("count", Node::int(1));
        item.set("id", Node::str("minecraft:stone"));
        let mut task = Node::compound();
        task.set("id", Node::str("1111111111111111"));
        task.set("item", item);
        task.set("type", Node::str("item"));
        doc.root.set("tasks", Node::list(vec![task]));
        doc.root.set("deps", Node::list(vec![]));
        doc.root.set("patchouli:book", Node::str("a\"b"));
        doc.root.set("x", Node::double(2.0, Dialect::Snbt));
        let out = doc.write();
        // ключи шли по алфавиту — новые встают по алфавиту (FTB 1.20+ так и пишет)
        assert_eq!(out, "{\n\tdeps: [ ]\n\tid: \"0123456789ABCDEF\"\n\t\"patchouli:book\": \"a\\\"b\"\n\ttasks: [{\n\t\tid: \"1111111111111111\"\n\t\titem: { count: 1, id: \"minecraft:stone\" }\n\t\ttype: \"item\"\n\t}]\n\tx: 2.0d\n}\n");
        let mut j = Doc::new(Dialect::Json5, false);
        j.root.set("id", Node::str("A"));
        j.root.set("deps", Node::list(vec![Node::str("B")]));
        j.root.set("x", Node::double(0.5, Dialect::Json5));
        j.root.set("links", Node::list(vec![]));
        assert_eq!(j.write(), "{\n  id: \"A\",\n  deps: [\n    \"B\",\n  ],\n  x: 0.5,\n  links: [\n  ],\n}\n");
    }

    #[test]
    fn sorted_keys_stay_sorted() {
        let mut d = parse("{\n\ta: 1\n\tc: 3\n}", Dialect::Snbt).unwrap();
        d.root.set("b", Node::int(2));
        assert_eq!(d.write(), "{\n\ta: 1\n\tb: 2\n\tc: 3\n}");
        let mut d = parse("{\n\tz: 1\n\ta: 3\n}", Dialect::Snbt).unwrap();
        d.root.set("b", Node::int(2));
        assert_eq!(d.write(), "{\n\tz: 1\n\ta: 3\n\tb: 2\n}");
    }

    #[test]
    fn numbers() {
        assert_eq!(java_double(2.0), "2.0");
        assert_eq!(java_double(-0.5999999999999996), "-0.5999999999999996");
        assert_eq!(java_double(26.666666666666668), "26.666666666666668");
        assert_eq!(java_double(1e7), "1.0E7");
        assert_eq!(number_value("5196609362437981520L"), Some(5196609362437981520.0));
        assert_eq!(number_value("1b"), Some(1.0));
        assert_eq!(number_value("-3.5d"), Some(-3.5));
        assert_eq!(number_value("1e5"), Some(1e5));
        assert_eq!(number_value("minecraft:stone"), None);
        assert_eq!(number_value("0d"), Some(0.0));
        let d = parse("{ t: 5196609362437981520L, u: 18446744073709551615L }", Dialect::Snbt).unwrap();
        assert_eq!(d.root.i64_at("t"), Some(5196609362437981520));
        assert_eq!(d.root.i64_at("u"), Some(-1));
    }
}
