//! Операции: разница двух документов модуля → правки по путям; применение пакета со сверкой «было»; отмена;
//! подписи для журнала по-русски.

use super::path::{self, KeyFn, Step};
use super::schema::Module;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Предел одной правки (до и после вместе) и пакета.
pub const OP_LIMIT: usize = 256 * 1024;
pub const BATCH_LIMIT: usize = 5000;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Op {
    #[serde(default)]
    pub v: u8,
    /// id автора правки (ULID или любой уникальный до 40 символов).
    pub id: String,
    /// Кто правил: ник VORDA.
    #[serde(default)]
    pub by: String,
    #[serde(default)]
    pub at: u64,
    /// Номер у хозяина; 0 — ещё не применена.
    #[serde(default)]
    pub seq: u64,
    pub m: Module,
    /// set | add | del | file
    pub k: String,
    pub path: String,
    #[serde(default)]
    pub before: Value,
    #[serde(default)]
    pub after: Value,
    /// Подпись для журнала — ставит ядро хозяина.
    #[serde(default)]
    pub label: String,
    /// Эта правка отменяет правку с таким номером.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undoes: Option<u64>,
}

fn kind(before: &Value, after: &Value) -> &'static str {
    match (before.is_null(), after.is_null()) {
        (true, false) => "add",
        (false, true) => "del",
        _ => "set",
    }
}

/// Документ модуля без полей, которые не синхронизируются.
pub fn strip(m: Module, doc: &Value) -> Value {
    match doc {
        Value::Object(o) => Value::Object(o.iter().filter(|(k, _)| !m.local_only(k)).map(|(k, v)| (k.clone(), v.clone())).collect()),
        v => v.clone(),
    }
}

/// Разница документов: правки (путь, было, стало). Списки по ключу сравниваются по элементам, остальные — целиком.
pub fn diff(m: Module, before: &Value, after: &Value) -> Vec<(String, Value, Value)> {
    let mut out = Vec::new();
    let (mut b, mut a) = (strip(m, before), strip(m, after));
    // документа не было (мир ещё не создан) или его убрали — правки по полям: путь «весь документ» пустой и не
    // проходит проверку (тест на двух профилях, 08.12: первый «Сохранить» мира не доходил до друга)
    if b.is_null() && a.is_object() {
        b = Value::Object(Default::default());
    } else if a.is_null() && b.is_object() {
        a = Value::Object(Default::default());
    }
    walk(m.key(), &b, &a, &mut Vec::new(), None, &mut out);
    out
}

/// Равенство документов, где число — это число: 0 и 0.0, -180 и -180.0 одно и то же. Конфиг мира хозяин пишет
/// с плавающей точкой (`"pitch": 0.0`), а документ гостя приходит через JS (`0`) — без этого пустые правки
/// встречали конфликт и тянули за собой весь пакет (тест на двух профилях, 08.12).
pub fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => match (x.as_i64(), y.as_i64(), x.as_u64(), y.as_u64()) {
            (Some(p), Some(q), _, _) => p == q,
            (_, _, Some(p), Some(q)) => p == q,
            _ => x.as_f64() == y.as_f64(),
        },
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w))),
        _ => a == b,
    }
}

fn walk(key: KeyFn, b: &Value, a: &Value, at: &mut Vec<Step>, field: Option<&str>, out: &mut Vec<(String, Value, Value)>) {
    if same(b, a) {
        return;
    }
    match (b, a) {
        (Value::Object(bo), Value::Object(ao)) if at.len() < path::MAX_DEPTH => {
            let mut keys: Vec<&String> = bo.keys().chain(ao.keys()).collect();
            keys.sort();
            keys.dedup();
            for k in keys {
                let (bv, av) = (bo.get(k).unwrap_or(&Value::Null), ao.get(k).unwrap_or(&Value::Null));
                at.push(path::prop(k));
                walk(key, bv, av, at, Some(k), out);
                at.pop();
            }
        }
        (Value::Array(ba), Value::Array(aa)) if at.len() < path::MAX_DEPTH => {
            let Some(kf) = field.and_then(key) else {
                out.push((path::show(at), b.clone(), a.clone()));
                return;
            };
            let keyed = |arr: &Vec<Value>| -> Option<Vec<(String, Value)>> { arr.iter().map(|e| path::key_of(e, kf).map(|k| (k, e.clone()))).collect() };
            let (Some(bk), Some(ak)) = (keyed(ba), keyed(aa)) else {
                // элемент без ключа (новый без id) — весь список одной правкой
                out.push((path::show(at), b.clone(), a.clone()));
                return;
            };
            for (k, bv) in &bk {
                at.push(Step::Key(k.clone()));
                match ak.iter().find(|(x, _)| x == k) {
                    Some((_, av)) => walk(key, bv, av, at, None, out),
                    None => out.push((path::show(at), bv.clone(), Value::Null)),
                }
                at.pop();
            }
            for (k, av) in &ak {
                if !bk.iter().any(|(x, _)| x == k) {
                    at.push(Step::Key(k.clone()));
                    out.push((path::show(at), Value::Null, av.clone()));
                    at.pop();
                }
            }
        }
        _ => out.push((path::show(at), b.clone(), a.clone())),
    }
}

/// Правки из разницы: id и автор, без номера и подписи (их даст хозяин).
pub fn ops_from_diff(m: Module, by: &str, at: u64, before: &Value, after: &Value, mut next_id: impl FnMut() -> String) -> Vec<Op> {
    diff(m, before, after)
        .into_iter()
        .map(|(p, b, a)| Op { v: 1, id: next_id(), by: by.to_string(), at, seq: 0, m, k: kind(&b, &a).into(), path: p, before: b, after: a, label: String::new(), undoes: None })
        .collect()
}

/// Проверка правки до сверки: модуль, путь, размер, права гостя.
pub fn validate(op: &Op, host: bool) -> Result<Vec<Step>, String> {
    if op.id.is_empty() || op.id.len() > 40 || !op.id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return Err("Неверный id правки.".into());
    }
    if !matches!(op.k.as_str(), "set" | "add" | "del") {
        return Err(format!("Правка вида «{}» так не применяется.", op.k.chars().take(10).collect::<String>()));
    }
    let p = path::parse(&op.path)?;
    if let Some(Step::Field(top)) = p.first() {
        if op.m.local_only(top) {
            return Err("Это поле у каждого своё — его не передают.".into());
        }
    }
    if !host && op.m.host_only(&p) {
        return Err(format!("Это в модуле «{}» меняет только хозяин сборки.", op.m.title()));
    }
    let size = serde_json::to_vec(&op.before).map(|v| v.len()).unwrap_or(usize::MAX) + serde_json::to_vec(&op.after).map(|v| v.len()).unwrap_or(usize::MAX);
    if size > OP_LIMIT {
        return Err("Правка слишком большая.".into());
    }
    Ok(p)
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    pub op: Op,
    /// Значение сейчас (у хозяина).
    pub now: Value,
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// Применены (без уже применённых раньше), новый документ.
    Applied(Vec<Op>, Value),
    /// Ничего не применено: конфликты или ошибка в правке.
    Conflicts(Vec<Conflict>),
    Rejected(String),
}

/// Применяет пакет к документу: всё или ничего. Правка, у которой «сейчас» = «стало», пропускается (уже применена).
pub fn apply(doc: &Value, ops: &[Op], host_sender: bool) -> Outcome {
    if ops.is_empty() {
        return Outcome::Applied(Vec::new(), doc.clone());
    }
    if ops.len() > BATCH_LIMIT {
        return Outcome::Rejected("Слишком много правок за раз.".into());
    }
    let m = ops[0].m;
    if ops.iter().any(|o| o.m != m) {
        return Outcome::Rejected("Пакет правок из разных модулей.".into());
    }
    let key = m.key();
    let mut cur = doc.clone();
    let mut done = Vec::new();
    let mut conflicts = Vec::new();
    for op in ops {
        let p = match validate(op, host_sender) {
            Ok(p) => p,
            Err(e) => return Outcome::Rejected(e),
        };
        let now = path::get(&cur, &p, key).cloned().unwrap_or(Value::Null);
        if same(&now, &op.after) {
            continue;
        }
        if !same(&now, &op.before) {
            conflicts.push(Conflict { op: op.clone(), now });
            continue;
        }
        let val = if op.after.is_null() { None } else { Some(op.after.clone()) };
        if let Err(e) = path::put(&mut cur, &p, val, key) {
            return Outcome::Rejected(e);
        }
        done.push(op.clone());
    }
    if conflicts.is_empty() {
        Outcome::Applied(done, cur)
    } else {
        Outcome::Conflicts(conflicts)
    }
}

/// Применяет правки хозяина у гостя поверх его копии: если гость успел поменять то же место у себя (ещё не отправил),
/// его значение остаётся — его правка встретит конфликт у хозяина и он выберет сам. Возвращает документ.
pub fn merge_remote(local: &Value, base: &Value, ops: &[Op]) -> Value {
    let Some(m) = ops.first().map(|o| o.m) else { return local.clone() };
    let key = m.key();
    let mut cur = local.clone();
    for op in ops {
        let Ok(p) = path::parse(&op.path) else { continue };
        let mine = path::get(&cur, &p, key).cloned().unwrap_or(Value::Null);
        let was = path::get(base, &p, key).cloned().unwrap_or(Value::Null);
        if !same(&mine, &was) && !same(&mine, &op.after) {
            continue; // у гостя своя неотправленная правка здесь
        }
        let val = if op.after.is_null() { None } else { Some(op.after.clone()) };
        let _ = path::put(&mut cur, &p, val, key);
    }
    cur
}

/// База гостя (то, что подтвердил хозяин) после правок хозяина.
pub fn advance(base: &Value, ops: &[Op]) -> Value {
    let mut cur = base.clone();
    for op in ops {
        let Ok(p) = path::parse(&op.path) else { continue };
        let val = if op.after.is_null() { None } else { Some(op.after.clone()) };
        let _ = path::put(&mut cur, &p, val, op.m.key());
    }
    cur
}

/// Обратная правка (отмена): было ↔ стало, с той же сверкой.
pub fn inverse(op: &Op, by: &str, id: String, at: u64) -> Op {
    Op { v: 1, id, by: by.to_string(), at, seq: 0, m: op.m, k: kind(&op.after, &op.before).into(), path: op.path.clone(), before: op.after.clone(), after: op.before.clone(), label: String::new(), undoes: Some(op.seq) }
}

// ------------------------------------------------------------------------------------------------
// Подписи
// ------------------------------------------------------------------------------------------------

/// Короткий показ значения: «Хлеб», 12, вкл/выкл, «3 элемента».
pub fn short(v: &Value) -> String {
    match v {
        Value::Null => "—".into(),
        Value::Bool(b) => if *b { "вкл" } else { "выкл" }.into(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => {
            let t: String = s.chars().take(40).collect();
            if t.chars().count() < s.chars().count() {
                format!("«{t}…»")
            } else {
                format!("«{t}»")
            }
        }
        Value::Array(a) if a.is_empty() => "—".into(),
        Value::Array(a) if a.iter().all(|x| x.is_number()) && a.len() <= 4 => a.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "),
        Value::Array(a) if a.iter().all(|x| x.is_string()) && a.len() <= 3 => a.iter().map(short).collect::<Vec<_>>().join(", "),
        Value::Array(a) => format!("{} шт.", a.len()),
        Value::Object(_) => "…".into(),
    }
}

fn title_of(m: Module, list: &str, el: Option<&Value>, key: &str) -> String {
    let Some((noun, fields)) = m.noun(list) else { return String::new() };
    let name = el.and_then(|e| fields.iter().find_map(|f| e.get(*f).and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty()).map(|s| s.chars().take(40).collect::<String>())));
    match name {
        Some(n) => format!("{noun} «{n}»"),
        None if m == Module::Translate => format!("{noun} {}", key.rsplit('\u{1f}').next().unwrap_or(key).chars().take(60).collect::<String>()),
        None => noun.to_string(),
    }
}

/// Подпись правки для журнала: «Квест «Хлеб»: название «2× хлеб» → «Хлеб для мельника»».
/// `doc` — документ до правки (по нему ищем названия объектов), `after_doc` — после (для новых объектов).
pub fn label(op: &Op, doc: &Value, after_doc: &Value) -> String {
    let m = op.m;
    let key = m.key();
    let Ok(p) = path::parse(&op.path) else { return op.path.clone() };
    // убранные рецепты — множество id: правка про один рецепт
    if let (Module::Recipes, [Step::Field(f), Step::Key(id)]) = (m, p.as_slice()) {
        if f == "removed" {
            let id: String = id.chars().take(60).collect();
            let what = match op.k.as_str() {
                "add" => format!("Рецепты: убран «{id}»"),
                "del" => format!("Рецепты: вернули «{id}»"),
                _ => format!("Рецепты: «{id}»"),
            };
            return if op.undoes.is_some() { format!("Отмена: {what}") } else { what };
        }
    }
    // где кончается последний объект с ключом
    let mut parts: Vec<String> = Vec::new();
    let mut last_obj = 0;
    for (i, st) in p.iter().enumerate() {
        if let (Step::Key(k), Some(Step::Field(list) | Step::Key(list))) = (st, i.checked_sub(1).and_then(|j| p.get(j))) {
            if m.noun(list).is_some() {
                let el = path::get(doc, &p[..=i], key).or_else(|| path::get(after_doc, &p[..=i], key));
                parts.push(title_of(m, list, el, k));
                last_obj = i + 1;
            }
        }
    }
    let rest: Vec<String> = p[last_obj..]
        .iter()
        .filter_map(|s| match s {
            Step::Field(f) => Some(m.field(f)),
            Step::Key(k) => Some(k.chars().take(40).collect()),
        })
        .collect();
    let what = match (parts.last(), op.k.as_str(), rest.is_empty()) {
        (Some(obj), "add", true) => format!("Добавлено: {}", obj.to_lowercase_first()),
        (Some(obj), "del", true) => format!("Удалено: {}", obj.to_lowercase_first()),
        _ => {
            let place = parts.last().cloned().unwrap_or_else(|| m.title().to_string());
            let field = if rest.is_empty() { String::new() } else { format!(": {}", rest.join(" → ")) };
            // значения-слова мира — как в панели: «сложность «Нормальная» → «Сложная»», не «normal» → «hard»
            let word = |v: &Value| match (rest.as_slice(), v.as_str(), p.last()) {
                ([_], Some(s), Some(Step::Field(f))) => m.value(f, s).map(|w| format!("«{w}»")).unwrap_or_else(|| short(v)),
                _ => short(v),
            };
            format!("{place}{field} {} → {}", word(&op.before), word(&op.after))
        }
    };
    if op.undoes.is_some() {
        format!("Отмена: {what}")
    } else {
        what
    }
}

trait LowerFirst {
    fn to_lowercase_first(&self) -> String;
}

impl LowerFirst for String {
    fn to_lowercase_first(&self) -> String {
        let mut c = self.chars();
        match c.next() {
            Some(f) => f.to_lowercase().collect::<String>() + c.as_str(),
            None => String::new(),
        }
    }
}
