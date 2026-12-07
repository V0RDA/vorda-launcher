//! Команды Tauri «Студии вдвоём». В lib.rs — только `pub mod studio_duo;` и строка в `invoke_handler`.
//! Вызовы интерфейса — app/src/lib/studio/duo/api.ts. Сеть — в интерфейсе; здесь проверка, сверка и запись.

use super::{files, schema::Module, ConflictView, Docs, Reply};
use crate::util::{Cancel, Res};
use crate::{blocking, library, runtime::Layout, Core};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tauri::State as TState;

type C<'a> = TState<'a, Arc<Core>>;

/// Документы модулей этой сборки через их обычные функции.
pub struct Real {
    pub layout: Layout,
    pub slug: String,
    pub dir: PathBuf,
    pub cancel: Cancel,
}

impl Docs for Real {
    fn load(&mut self, m: Module) -> Res<Value> {
        super::adapters::load(&self.layout, &self.slug, &self.dir, m)
    }
    fn save(&mut self, m: Module, before: &Value, doc: &Value) -> Res<()> {
        super::adapters::save(&self.layout, &self.slug, &self.dir, m, before, doc, &self.cancel)
    }
}

fn real(core: &Core, slug: &str) -> Res<Real> {
    if core.game.running_slug().as_deref() == Some(slug) {
        return Err("Сначала закрой игру с этой сборкой — Студия вдвоём правит файлы сборки.".into());
    }
    let layout = core.layout()?;
    let dir = library::instance_dir(&layout, slug)?;
    Ok(Real { layout, slug: slug.to_string(), dir, cancel: Cancel::default() })
}

fn module(id: &str) -> Res<Module> {
    Module::parse(id).ok_or_else(|| format!("Нет модуля «{}».", id.chars().take(20).collect::<String>()))
}

/// id правки: время + счётчик + процесс — уникально между двумя лаунчерами без общего генератора.
pub fn new_id() -> String {
    static N: AtomicU64 = AtomicU64::new(0);
    format!("{:x}{:04x}{:x}", crate::util::time_ms(), N.fetch_add(1, Ordering::Relaxed) & 0xffff, std::process::id() & 0xffff)
}

/// Хозяин открывает сессию: база = сейчас; возвращает снимок документов для гостей.
#[tauri::command]
pub(crate) async fn studio_duo_begin(core: C<'_>, slug: String) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || {
        let mut d = real(&core, &slug)?;
        super::begin(&d.dir.clone(), &mut d)?;
        let snap = super::snapshot(&mut d)?;
        Ok(Value::Object(snap.into_iter().map(|(m, v)| (m.id().to_string(), v)).collect::<Map<_, _>>()))
    })
    .await
}

/// Снимок документов (хозяин — для гостя, который вошёл позже).
#[tauri::command]
pub(crate) async fn studio_duo_snapshot(core: C<'_>, slug: String) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || {
        let mut d = real(&core, &slug)?;
        let snap = super::snapshot(&mut d)?;
        Ok(Value::Object(snap.into_iter().map(|(m, v)| (m.id().to_string(), v)).collect::<Map<_, _>>()))
    })
    .await
}

/// Гость принимает документы хозяина при входе.
#[tauri::command]
pub(crate) async fn studio_duo_adopt(core: C<'_>, slug: String, docs: Map<String, Value>) -> Res<Vec<String>> {
    let core = core.inner().clone();
    blocking(move || {
        let mut d = real(&core, &slug)?;
        let dir = d.dir.clone();
        let mut done = Vec::new();
        for (id, doc) in docs {
            let m = module(&id)?;
            super::adopt(&dir, &mut d, m, &doc)?;
            done.push(m.title().to_string());
        }
        Ok(done)
    })
    .await
}

/// Свои несогласованные правки модуля (после сохранения в панели или по наблюдателю файлов).
#[tauri::command]
pub(crate) async fn studio_duo_local(core: C<'_>, slug: String, module_id: String, by: String) -> Res<Vec<super::Op>> {
    let core = core.inner().clone();
    blocking(move || {
        let m = module(&module_id)?;
        let mut d = real(&core, &slug)?;
        let dir = d.dir.clone();
        super::local_ops(&dir, &mut d, m, &by, crate::util::time_ms(), new_id)
    })
    .await
}

/// Хозяин принимает пакет: от гостя (`from_host` = false — его права меньше) или свой.
#[tauri::command]
pub(crate) async fn studio_duo_host_receive(core: C<'_>, slug: String, ops: Vec<super::Op>, by: String, from_host: bool) -> Res<Reply> {
    let core = core.inner().clone();
    blocking(move || {
        let mut d = real(&core, &slug)?;
        let dir = d.dir.clone();
        super::host_receive(&dir, &mut d, ops, &by, from_host, crate::util::time_ms())
    })
    .await
}

/// Гость применяет пронумерованные правки хозяина.
#[tauri::command]
pub(crate) async fn studio_duo_guest_receive(core: C<'_>, slug: String, ops: Vec<super::Op>) -> Res<()> {
    let core = core.inner().clone();
    blocking(move || {
        let mut d = real(&core, &slug)?;
        let dir = d.dir.clone();
        super::guest_receive(&dir, &mut d, &ops)
    })
    .await
}

/// Конфликт: «Взять у друга» — у себя ставим значение хозяина. «Оставить моё» — правка с новым «было» (возвращается).
#[tauri::command]
pub(crate) async fn studio_duo_resolve(core: C<'_>, slug: String, conflict: Value, keep_mine: bool) -> Res<Option<super::Op>> {
    let core = core.inner().clone();
    blocking(move || {
        let op: super::Op = serde_json::from_value(conflict.get("op").cloned().unwrap_or(Value::Null)).map_err(|e| e.to_string())?;
        let c = ConflictView { op, now: conflict.get("now").cloned().unwrap_or(Value::Null), now_by: None, label: String::new() };
        if keep_mine {
            return Ok(Some(super::keep_mine(&c)));
        }
        let mut d = real(&core, &slug)?;
        let dir = d.dir.clone();
        super::take_theirs(&dir, &mut d, &c)?;
        Ok(None)
    })
    .await
}

#[tauri::command]
pub(crate) async fn studio_duo_journal(core: C<'_>, slug: String) -> Res<Vec<super::Op>> {
    let core = core.inner().clone();
    blocking(move || Ok(super::journal(&library::instance_dir(&core.layout()?, &slug)?))).await
}

/// Отмена правки из журнала: обратная правка (её отправляют хозяину как обычную).
#[tauri::command]
pub(crate) async fn studio_duo_undo_op(core: C<'_>, slug: String, seq: u64, by: String) -> Res<super::Op> {
    let core = core.inner().clone();
    blocking(move || super::undo_op(&library::instance_dir(&core.layout()?, &slug)?, seq, &by, new_id(), crate::util::time_ms())).await
}

/// Файл модуля от участника: проверка по содержимому и запись в папку модуля. Возвращает sha256.
#[tauri::command]
pub(crate) async fn studio_duo_file_put(core: C<'_>, slug: String, module_id: String, name: String, data: String, from_host: bool) -> Res<String> {
    let core = core.inner().clone();
    blocking(move || {
        use sha2::{Digest, Sha256};
        let m = module(&module_id)?;
        let bytes = crate::studio_publish::base64_decode(&data).ok_or("Файл повреждён при передаче.")?;
        files::check(m, &name, &bytes, from_host)?;
        let rule = files::rule(m).ok_or("В этом модуле файлы не передаются.")?;
        let d = real(&core, &slug)?;
        let folder = d.dir.join(rule.dir);
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        crate::util::atomic_write(&folder.join(&name), &bytes)?;
        Ok(format!("{:x}", Sha256::digest(&bytes)))
    })
    .await
}

/// Файл модуля для отправки другу (тот же список папок и проверок).
#[tauri::command]
pub(crate) async fn studio_duo_file_get(core: C<'_>, slug: String, module_id: String, name: String) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || {
        let m = module(&module_id)?;
        let rule = files::rule(m).ok_or("В этом модуле файлы не передаются.")?;
        if !files::valid_name(&name) {
            return Err("Недопустимое имя файла.".into());
        }
        let d = real(&core, &slug)?;
        let p = d.dir.join(rule.dir).join(&name);
        let meta = std::fs::metadata(&p).map_err(|_| "Файла нет.".to_string())?;
        if meta.len() > rule.max {
            return Err("Файл слишком большой для передачи.".into());
        }
        let bytes = std::fs::read(&p).map_err(|e| e.to_string())?;
        files::check(m, &name, &bytes, true)?;
        Ok(json!({ "name": name, "size": bytes.len(), "data": crate::studio_publish::base64_encode(&bytes) }))
    })
    .await
}
