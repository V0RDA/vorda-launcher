//! Строгий JSON для обмена с интерфейсом: читается тем же разбором (`snbt::parse`, диалект JSON5 — JSON его
//! подмножество), пишется здесь. Ядро квестов остаётся на чистом std.

use super::snbt::{self, Dialect, Node, Val};
use std::fmt::Write as _;

pub fn parse(text: &str) -> Result<Node, String> {
    snbt::parse(text, Dialect::Json5)
        .map(|d| d.root)
        .map_err(|e| format!("Неверные данные от интерфейса ({e})."))
}

pub fn write(n: &Node) -> String {
    let mut out = String::new();
    put(n, &mut out);
    out
}

fn put(n: &Node, out: &mut String) {
    match &n.val {
        Val::Compound { entries, .. } => {
            out.push('{');
            for (i, e) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                string(&e.key, out);
                out.push(':');
                put(&e.node, out);
            }
            out.push('}');
        }
        Val::List { items, .. } => {
            out.push('[');
            for (i, it) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                put(&it.node, out);
            }
            out.push(']');
        }
        Val::Str { value, .. } => string(value, out),
        Val::Num(_) => match n.as_f64() {
            Some(f) if f.is_finite() => {
                if f.fract() == 0.0 && f.abs() < 9.0e15 {
                    let _ = write!(out, "{}", f as i64);
                } else {
                    let _ = write!(out, "{f}");
                }
            }
            _ => out.push_str("null"),
        },
        Val::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Val::Bare(w) if w == "null" => out.push_str("null"),
        Val::Bare(w) => string(w, out),
    }
}

fn string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Сборка объектов для ответа: `obj().s("a", "x").n("b", 2.0)`.
pub struct Obj(pub Node);

pub fn obj() -> Obj {
    Obj(Node::compound())
}

impl Obj {
    pub fn s(mut self, k: &str, v: &str) -> Obj {
        self.0.set(k, Node::str(v));
        self
    }
    pub fn so(self, k: &str, v: Option<&str>) -> Obj {
        match v {
            Some(v) => self.s(k, v),
            None => self.null(k),
        }
    }
    pub fn n(mut self, k: &str, v: f64) -> Obj {
        self.0.set(k, num(v));
        self
    }
    pub fn b(mut self, k: &str, v: bool) -> Obj {
        self.0.set(k, Node::bool(v));
        self
    }
    pub fn null(mut self, k: &str) -> Obj {
        self.0.set(k, Node::new(Val::Bare("null".into())));
        self
    }
    pub fn v(mut self, k: &str, v: Node) -> Obj {
        self.0.set(k, v);
        self
    }
    pub fn strs(mut self, k: &str, v: &[String]) -> Obj {
        self.0
            .set(k, Node::list(v.iter().map(|s| Node::str(s)).collect()));
        self
    }
    pub fn done(self) -> Node {
        self.0
    }
}

pub fn num(v: f64) -> Node {
    Node::new(Val::Num(if v.fract() == 0.0 && v.abs() < 9.0e15 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }))
}

pub fn null() -> Node {
    Node::new(Val::Bare("null".into()))
}

pub fn is_null(n: Option<&Node>) -> bool {
    match n {
        None => true,
        Some(n) => matches!(&n.val, Val::Bare(w) if w == "null"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let n = parse(r#"{"a":"x\"\n","b":[1,2.5,true,null],"c":{"d":-3}}"#).unwrap();
        assert_eq!(
            write(&n),
            r#"{"a":"x\"\n","b":[1,2.5,true,null],"c":{"d":-3}}"#
        );
        let o = obj()
            .s("t", "Привет")
            .n("x", 1.5)
            .b("ok", false)
            .null("z")
            .done();
        assert_eq!(write(&o), r#"{"ok":false,"t":"Привет","x":1.5,"z":null}"#);
    }
}
