//! Студия вдвоём: хозяин сборки и друзья правят её вместе. По сети ходят правки по путям (ops.rs), а не файлы.
//! Хозяин — источник правды: проверяет, сверяет «было», применяет через обычное сохранение модуля, нумерует и пишет
//! журнал; гости применяют пронумерованные правки у себя. Сеть — в интерфейсе (`app/src/lib/studio/duo/`), ядро о
//! ней не знает. Договор — docs/handoff/studio-duo.md.
//!
//! На диске сборки (`.vorda/studio-duo/`): `base/<модуль>.json` — что подтвердил хозяин (от чего считаем свои правки),
//! `journal.jsonl` — журнал правок (у хозяина — настоящий, у гостя — копия).

pub mod adapters;
pub mod commands;
pub mod files;
pub mod ops;
pub mod path;
pub mod schema;
#[cfg(test)]
mod tests;

use crate::util::Res;
use ops::{Conflict, Op, Outcome};
use schema::Module;
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub const DIR: &str = ".vorda/studio-duo";
pub const JOURNAL_LIMIT: usize = 5000;

/// Чтение и запись документов модуля. В лаунчере — функции модулей (adapters.rs), в тестах — память.
pub trait Docs {
    fn load(&mut self, m: Module) -> Res<Value>;
    fn save(&mut self, m: Module, before: &Value, doc: &Value) -> Res<()>;
}

pub fn duo_dir(dir: &Path) -> PathBuf {
    dir.join(DIR)
}

fn base_path(dir: &Path, m: Module) -> PathBuf {
    duo_dir(dir).join("base").join(format!("{}.json", m.id()))
}

pub fn read_base(dir: &Path, m: Module) -> Option<Value> {
    crate::util::read_json::<Value>(&base_path(dir, m), 96 << 20).ok().flatten()
}

pub fn write_base(dir: &Path, m: Module, doc: &Value) -> Res<()> {
    let p = base_path(dir, m);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    crate::util::write_json(&p, &ops::strip(m, doc))
}

// ------------------------------------------------------------------------------------------------
// Журнал
// ------------------------------------------------------------------------------------------------

fn journal_path(dir: &Path) -> PathBuf {
    duo_dir(dir).join("journal.jsonl")
}

pub fn journal(dir: &Path) -> Vec<Op> {
    let Ok(text) = std::fs::read_to_string(journal_path(dir)) else { return Vec::new() };
    let mut out: Vec<Op> = text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    if out.len() > JOURNAL_LIMIT {
        out.drain(..out.len() - JOURNAL_LIMIT);
    }
    out
}

fn append(dir: &Path, entries: &[Op]) -> Res<()> {
    use std::io::Write;
    if entries.is_empty() {
        return Ok(());
    }
    std::fs::create_dir_all(duo_dir(dir)).map_err(|e| e.to_string())?;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(journal_path(dir)).map_err(|e| e.to_string())?;
    for e in entries {
        let line = serde_json::to_string(e).map_err(|e| e.to_string())?;
        writeln!(f, "{line}").map_err(|e| e.to_string())?;
    }
    // журнал не растёт бесконечно: переписываем хвост, когда вдвое больше предела
    let all = std::fs::read_to_string(journal_path(dir)).unwrap_or_default();
    let n = all.lines().count();
    if n > JOURNAL_LIMIT * 2 {
        let tail: Vec<&str> = all.lines().skip(n - JOURNAL_LIMIT).collect();
        crate::util::atomic_write(&journal_path(dir), (tail.join("\n") + "\n").as_bytes())?;
    }
    Ok(())
}

fn next_seq(dir: &Path) -> u64 {
    journal(dir).last().map(|o| o.seq).unwrap_or(0) + 1
}

/// Кто последним менял это место (для «Взять у Миши»): правка с тем же путём или его родителем/потомком.
pub fn last_author(entries: &[Op], m: Module, p: &str) -> Option<String> {
    entries
        .iter()
        .rev()
        .find(|o| o.m == m && (o.path == p || p.starts_with(&format!("{}.", o.path)) || p.starts_with(&format!("{}[", o.path)) || o.path.starts_with(&format!("{p}.")) || o.path.starts_with(&format!("{p}["))))
        .map(|o| o.by.clone())
}

// ------------------------------------------------------------------------------------------------
// Сессия
// ------------------------------------------------------------------------------------------------

/// Начало сессии у хозяина: база = то, что сейчас. Журнал прошлой сессии остаётся (отмена старых правок).
pub fn begin(dir: &Path, docs: &mut dyn Docs) -> Res<()> {
    for m in schema::ALL {
        let doc = docs.load(m)?;
        write_base(dir, m, &doc)?;
    }
    Ok(())
}

/// Снимок документов для гостя при входе (без локальных полей).
pub fn snapshot(docs: &mut dyn Docs) -> Res<Vec<(Module, Value)>> {
    schema::ALL.into_iter().map(|m| docs.load(m).map(|d| (m, ops::strip(m, &d)))).collect()
}

/// Гость принимает документ хозяина: его копия модуля становится как у хозяина (локальные поля — свои).
pub fn adopt(dir: &Path, docs: &mut dyn Docs, m: Module, host_doc: &Value) -> Res<()> {
    let mine = docs.load(m)?;
    let mut doc = host_doc.clone();
    if let (Value::Object(d), Value::Object(local)) = (&mut doc, &mine) {
        for (k, v) in local.iter().filter(|(k, _)| m.local_only(k)) {
            d.insert(k.clone(), v.clone());
        }
    }
    if ops::strip(m, &doc) != ops::strip(m, &mine) {
        docs.save(m, &mine, &doc)?;
    }
    write_base(dir, m, host_doc)
}

/// Свои несогласованные правки модуля: разница между базой и тем, что сейчас на диске.
pub fn local_ops(dir: &Path, docs: &mut dyn Docs, m: Module, by: &str, now: u64, mut next_id: impl FnMut() -> String) -> Res<Vec<Op>> {
    let cur = docs.load(m)?;
    let base = read_base(dir, m).unwrap_or(Value::Null);
    Ok(ops::ops_from_diff(m, by, now, &base, &cur, &mut next_id))
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", tag = "t")]
pub enum Reply {
    /// Применено: правки с номерами и подписями — разослать всем (и автору — как подтверждение).
    Applied { ops: Vec<Op> },
    /// Конфликт: ничего не применено; автору — выбор «оставить моё / взять».
    Conflict { conflicts: Vec<ConflictView> },
    Rejected { why: String },
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ConflictView {
    pub op: Op,
    pub now: Value,
    pub now_by: Option<String>,
    pub label: String,
}

/// Хозяин принимает пакет правок (свой или гостя). `sender_is_host` — правка самого хозяина (ему можно всё).
pub fn host_receive(dir: &Path, docs: &mut dyn Docs, batch: Vec<Op>, by: &str, sender_is_host: bool, now: u64) -> Res<Reply> {
    let Some(m) = batch.first().map(|o| o.m) else { return Ok(Reply::Applied { ops: Vec::new() }) };
    let batch: Vec<Op> = batch.into_iter().map(|mut o| {
        o.by = by.to_string(); // автор — тот, кто прислал по сети, а не что написано в правке
        o.seq = 0;
        o.at = now;
        o
    }).collect();
    // сверяем с согласованным состоянием (базой), а не с диском: у хозяина могут быть свои неотправленные правки —
    // они останутся у него и встретят конфликт, если гость успел поменять то же место
    let local = docs.load(m)?;
    let base = read_base(dir, m).unwrap_or_else(|| ops::strip(m, &local));
    match ops::apply(&base, &batch, sender_is_host) {
        Outcome::Rejected(why) => Ok(Reply::Rejected { why }),
        Outcome::Conflicts(cs) => {
            let j = journal(dir);
            Ok(Reply::Conflict { conflicts: cs.into_iter().map(|c: Conflict| conflict_view(&j, &base, c)).collect() })
        }
        Outcome::Applied(done, new_base) => {
            if done.is_empty() {
                return Ok(Reply::Applied { ops: Vec::new() });
            }
            let merged = ops::merge_remote(&local, &base, &done);
            if merged != local {
                docs.save(m, &local, &merged)?;
            }
            let mut seq = next_seq(dir);
            let done: Vec<Op> = done
                .into_iter()
                .map(|mut o| {
                    o.label = ops::label(&o, &base, &new_base);
                    o.seq = seq;
                    seq += 1;
                    o
                })
                .collect();
            append(dir, &done)?;
            write_base(dir, m, &new_base)?;
            Ok(Reply::Applied { ops: done })
        }
    }
}

fn conflict_view(j: &[Op], doc: &Value, c: Conflict) -> ConflictView {
    let mut shown = c.op.clone();
    shown.before = c.now.clone();
    let label = ops::label(&shown, doc, doc);
    ConflictView { now_by: last_author(j, c.op.m, &c.op.path), label, now: c.now, op: c.op }
}

/// Гость применяет пронумерованные правки хозяина у себя. Свои неотправленные правки в тех же местах остаются.
pub fn guest_receive(dir: &Path, docs: &mut dyn Docs, applied: &[Op]) -> Res<()> {
    let Some(m) = applied.first().map(|o| o.m) else { return Ok(()) };
    if applied.iter().any(|o| o.m != m || o.seq == 0) {
        return Err("Правки хозяина без номера или из разных модулей.".into());
    }
    for o in applied {
        ops::validate(o, true)?;
    }
    let local = docs.load(m)?;
    let base = read_base(dir, m).unwrap_or_else(|| ops::strip(m, &local));
    let merged = ops::merge_remote(&local, &base, applied);
    if merged != local {
        docs.save(m, &local, &merged)?;
    }
    write_base(dir, m, &ops::advance(&base, applied))?;
    let have = journal(dir).last().map(|o| o.seq).unwrap_or(0);
    let fresh: Vec<Op> = applied.iter().filter(|o| o.seq > have).cloned().collect();
    append(dir, &fresh)
}

/// «Взять у Миши»: гость отказывается от своей правки — значение хозяина ставится и у него.
pub fn take_theirs(dir: &Path, docs: &mut dyn Docs, c: &ConflictView) -> Res<()> {
    let m = c.op.m;
    let p = path::parse(&c.op.path)?;
    let local = docs.load(m)?;
    let mut doc = local.clone();
    path::put(&mut doc, &p, if c.now.is_null() { None } else { Some(c.now.clone()) }, m.key())?;
    if doc != local {
        docs.save(m, &local, &doc)?;
    }
    let mut base = read_base(dir, m).unwrap_or(Value::Null);
    path::put(&mut base, &p, if c.now.is_null() { None } else { Some(c.now.clone()) }, m.key())?;
    write_base(dir, m, &base)
}

/// «Оставить моё»: та же правка поверх того, что сейчас у хозяина.
pub fn keep_mine(c: &ConflictView) -> Op {
    let mut op = c.op.clone();
    op.before = c.now.clone();
    op
}

/// Отмена правки из журнала: обратная правка, её применяет хозяин как обычную (со сверкой).
pub fn undo_op(dir: &Path, seq: u64, by: &str, id: String, now: u64) -> Res<Op> {
    let j = journal(dir);
    let op = j.iter().find(|o| o.seq == seq).ok_or("Такой правки в журнале нет.")?;
    if j.iter().any(|o| o.undoes == Some(seq)) {
        return Err("Эту правку уже отменили.".into());
    }
    Ok(ops::inverse(op, by, id, now))
}
