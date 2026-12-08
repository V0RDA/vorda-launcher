//! Пути операций: `chapters[7A3F…].quests[1C0F…].title`, `firstRun.overrides[key_key.jump]`, `lines[mod:a.jar␟key]`.
//!
//! Шаг `.имя` — поле объекта (буквы, цифры, `_`). Шаг `[ключ]` — элемент списка по ключевому полю (какое поле —
//! говорит схема модуля) или свойство объекта с «неудобным» именем. Внутри `[…]` можно всё, кроме `]` и управляющих
//! символов (кроме ␟ = U+001F — разделителя id строк перевода).

use serde_json::Value;

pub const MAX_LEN: usize = 300;
pub const MAX_DEPTH: usize = 8;
const MAX_KEY: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Field(String),
    Key(String),
}

pub type Path = Vec<Step>;

fn ident(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

pub(crate) fn key_ok(k: &str) -> bool {
    !k.is_empty() && k.len() <= MAX_KEY && k != ".." && !k.contains("../") && !k.contains("..\\") && k.chars().all(|c| c == '\u{1f}' || !c.is_control()) && !k.contains(']') && !k.contains('[')
}

pub fn parse(s: &str) -> Result<Path, String> {
    if s.is_empty() || s.len() > MAX_LEN {
        return Err("Пустой или слишком длинный путь правки.".into());
    }
    let bad = || format!("Неверный путь правки «{}».", s.chars().take(60).collect::<String>());
    let mut out = Vec::new();
    let mut rest = s;
    let mut first = true;
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix('[') {
            let end = r.find(']').ok_or_else(bad)?;
            let k = &r[..end];
            if !key_ok(k) {
                return Err(bad());
            }
            out.push(Step::Key(k.to_string()));
            rest = &r[end + 1..];
        } else {
            let r = if first { rest } else { rest.strip_prefix('.').ok_or_else(bad)? };
            let end = r.find(['.', '[']).unwrap_or(r.len());
            let f = &r[..end];
            if !ident(f) {
                return Err(bad());
            }
            out.push(Step::Field(f.to_string()));
            rest = &r[end..];
        }
        first = false;
    }
    if out.len() > MAX_DEPTH {
        return Err("Слишком глубокий путь правки.".into());
    }
    Ok(out)
}

pub fn show(p: &[Step]) -> String {
    let mut s = String::new();
    for (i, st) in p.iter().enumerate() {
        match st {
            Step::Field(f) => {
                if i > 0 {
                    s.push('.');
                }
                s.push_str(f);
            }
            Step::Key(k) => {
                s.push('[');
                s.push_str(k);
                s.push(']');
            }
        }
    }
    s
}

/// Шаг к свойству объекта: обычное имя — полем, «неудобное» — ключом в скобках.
pub fn prop(name: &str) -> Step {
    if ident(name) {
        Step::Field(name.to_string())
    } else {
        Step::Key(name.to_string())
    }
}

/// Ключевое поле «сам элемент»: список строк — множество (убранные рецепты). Каждая строка правится отдельно,
/// и двое, убравшие разные рецепты, не спорят за весь список (тест на двух профилях, 08.12).
pub const SELF_KEY: &str = ".";

/// Ключ элемента списка: строка или число в ключевом поле (или сама строка — для SELF_KEY).
pub fn key_of(v: &Value, field: &str) -> Option<String> {
    if field == SELF_KEY {
        return v.as_str().filter(|s| key_ok(s)).map(str::to_string);
    }
    match v.get(field)? {
        Value::String(s) if key_ok(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Какое поле — ключ у списка `list` (по имени поля, в котором список лежит). None — список меняется целиком.
pub type KeyFn = fn(&str) -> Option<&'static str>;

fn child<'a>(v: &'a Value, step: &Step, parent: Option<&str>, key: KeyFn) -> Option<&'a Value> {
    match (step, v) {
        (Step::Field(f), Value::Object(m)) => m.get(f),
        (Step::Key(k), Value::Object(m)) => m.get(k),
        (Step::Key(k), Value::Array(a)) => {
            let kf = key(parent?)?;
            a.iter().find(|e| key_of(e, kf).as_deref() == Some(k.as_str()))
        }
        _ => None,
    }
}

fn name_of(step: &Step) -> &str {
    match step {
        Step::Field(f) | Step::Key(f) => f,
    }
}

pub fn get<'a>(doc: &'a Value, p: &[Step], key: KeyFn) -> Option<&'a Value> {
    let mut cur = doc;
    let mut parent: Option<&str> = None;
    for st in p {
        cur = child(cur, st, parent, key)?;
        parent = Some(name_of(st));
    }
    Some(cur)
}

/// Ставит значение по пути (`None` — убрать). Промежуточные объекты создаются; элемент списка по ключу — добавляется
/// в конец (с ключевым полем) или заменяется на месте.
pub fn put(doc: &mut Value, p: &[Step], val: Option<Value>, key: KeyFn) -> Result<(), String> {
    let Some((last, head)) = p.split_last() else {
        if let Some(v) = val {
            *doc = v;
        }
        return Ok(());
    };
    let mut cur = doc;
    let mut parent: Option<String> = None;
    for st in head {
        let pname = parent.clone();
        cur = step_mut(cur, st, pname.as_deref(), key, true)?;
        parent = Some(name_of(st).to_string());
    }
    let missing = || format!("Нет места для правки «{}».", show(p));
    if cur.is_null() && val.is_some() {
        *cur = Value::Object(Default::default());
    }
    match (last, cur) {
        (Step::Field(f), Value::Object(m)) | (Step::Key(f), Value::Object(m)) => {
            match val {
                Some(v) => {
                    m.insert(f.clone(), v);
                }
                None => {
                    m.remove(f);
                }
            }
            Ok(())
        }
        (Step::Key(k), Value::Array(a)) => {
            let kf = parent.as_deref().and_then(key).ok_or_else(missing)?;
            let at = a.iter().position(|e| key_of(e, kf).as_deref() == Some(k.as_str()));
            match (at, val) {
                (Some(i), Some(mut v)) => {
                    ensure_key(&mut v, kf, k, &show(p))?;
                    a[i] = v;
                }
                (Some(i), None) => {
                    a.remove(i);
                }
                (None, Some(mut v)) => {
                    ensure_key(&mut v, kf, k, &show(p))?;
                    a.push(v);
                }
                (None, None) => {}
            }
            Ok(())
        }
        _ => Err(missing()),
    }
}

/// Ключ элемента = ключ в пути. Нет поля — ставим; другое значение — отказ: иначе `add recipes[a]` с `name: "b"`
/// дал бы два рецепта с одним именем (замечание сессии рецептов).
fn ensure_key(v: &mut Value, kf: &str, k: &str, at: &str) -> Result<(), String> {
    if kf == SELF_KEY {
        return if v.as_str() == Some(k) { Ok(()) } else { Err(format!("Значение не совпадает с местом правки «{at}».")) };
    }
    if let Some(have) = key_of(v, kf) {
        return if have == k { Ok(()) } else { Err(format!("Ключ «{have}» не совпадает с местом правки «{at}».")) };
    }
    if let Value::Object(m) = v {
        m.insert(kf.to_string(), Value::String(k.to_string()));
    }
    Ok(())
}

fn step_mut<'a>(v: &'a mut Value, st: &Step, parent: Option<&str>, key: KeyFn, create: bool) -> Result<&'a mut Value, String> {
    if v.is_null() && create {
        *v = Value::Object(Default::default());
    }
    match (st, v) {
        (Step::Field(f), Value::Object(m)) | (Step::Key(f), Value::Object(m)) => {
            if !m.contains_key(f) {
                if !create {
                    return Err(format!("Нет поля «{f}»."));
                }
                m.insert(f.clone(), Value::Null);
            }
            Ok(m.get_mut(f).expect("вставлено выше"))
        }
        (Step::Key(k), Value::Array(a)) => {
            let kf = parent.and_then(key).ok_or_else(|| format!("Список «{}» не по ключам.", parent.unwrap_or("?")))?;
            a.iter_mut().find(|e| key_of(e, kf).as_deref() == Some(k.as_str())).ok_or_else(|| format!("Нет элемента «{k}» — его удалили."))
        }
        _ => Err("Путь правки не совпадает с документом.".into()),
    }
}
