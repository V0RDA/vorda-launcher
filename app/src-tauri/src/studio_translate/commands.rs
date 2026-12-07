//! Команды Tauri модуля «Перевод» (Студия). Мост: `app/src/lib/bridge/studio-translate*.ts`.
use super::{ApplyReport, Edit, Report, RowPage, RowQuery, RunOptions, Status, Summary};
use crate::util::{Cancel, Res};
use crate::{library, Core};
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::State;

type CoreState<'a> = State<'a, Arc<Core>>;

async fn blocking<T: Send + 'static>(task: impl FnOnce() -> Res<T> + Send + 'static) -> Res<T> {
    tauri::async_runtime::spawn_blocking(task).await.map_err(|_| "Операция прервалась.".to_string())?
}

fn dir_of(core: &Core, slug: &str) -> Res<(PathBuf, crate::runtime::Layout)> {
    let layout = core.layout()?;
    Ok((library::instance_dir(&layout, slug)?, layout))
}

#[tauri::command]
pub async fn studio_translate_scan(core: CoreState<'_>, slug: String) -> Res<Report> {
    let core = core.inner().clone();
    blocking(move || {
        let (dir, layout) = dir_of(&core, &slug)?;
        let scan = super::scan(&layout.minecraft, &dir, &Cancel::new())?;
        Ok(super::report(&scan, &dir))
    })
    .await
}

/// Для кнопки «Перевести сборку» в карточке: доля английского и примерное время.
#[tauri::command]
pub async fn studio_translate_summary(core: CoreState<'_>, slug: String) -> Res<Summary> {
    let core = core.inner().clone();
    blocking(move || {
        let (dir, layout) = dir_of(&core, &slug)?;
        let scan = super::scan(&layout.minecraft, &dir, &Cancel::new())?;
        Ok(super::summary(&super::report(&scan, &dir)))
    })
    .await
}

#[tauri::command]
pub async fn studio_translate_rows(core: CoreState<'_>, slug: String, query: RowQuery) -> Res<RowPage> {
    let core = core.inner().clone();
    blocking(move || {
        let (dir, layout) = dir_of(&core, &slug)?;
        let scan = super::scan(&layout.minecraft, &dir, &Cancel::new())?;
        Ok(super::rows(&scan, &dir, &query))
    })
    .await
}

#[tauri::command]
pub async fn studio_translate_edit(core: CoreState<'_>, slug: String, edits: Vec<Edit>) -> Res<usize> {
    let core = core.inner().clone();
    blocking(move || {
        let (dir, layout) = dir_of(&core, &slug)?;
        let scan = super::scan(&layout.minecraft, &dir, &Cancel::new())?;
        super::edit(&scan, &dir, &edits)
    })
    .await
}

/// Перевод в фоне; ход — `studio_translate_status`.
#[tauri::command]
pub async fn studio_translate_run(core: CoreState<'_>, slug: String, options: RunOptions) -> Res<()> {
    let core = core.inner().clone();
    let (dir, layout) = dir_of(&core, &slug)?;
    let cancel = super::begin_run(&slug)?;
    let accounts = core.accounts.clone();
    tauri::async_runtime::spawn(async move {
        let _ = super::run(&layout, &slug, &dir, &accounts, options, cancel).await;
    });
    Ok(())
}

#[tauri::command]
pub fn studio_translate_status(slug: String) -> Status {
    super::status(&slug)
}

#[tauri::command]
pub fn studio_translate_cancel(slug: String) -> bool {
    super::cancel(&slug)
}

#[tauri::command]
pub async fn studio_translate_apply(core: CoreState<'_>, slug: String) -> Res<ApplyReport> {
    let core = core.inner().clone();
    if core.game.running_slug().as_deref() == Some(slug.as_str()) {
        return Err("Сначала закрой игру с этой сборкой.".into());
    }
    if super::status(&slug).running {
        return Err("Дождись конца перевода или останови его.".into());
    }
    let c = core.clone();
    let s = slug.clone();
    let report = blocking(move || {
        let (dir, layout) = dir_of(&c, &s)?;
        super::apply(&layout.minecraft, &dir, &Cancel::new())
    })
    .await?;
    core.emit("vorda:library-changed", json!({"slug": slug}));
    Ok(report)
}

#[tauri::command]
pub async fn studio_translate_undo(core: CoreState<'_>, slug: String) -> Res<String> {
    let core = core.inner().clone();
    if core.game.running_slug().as_deref() == Some(slug.as_str()) {
        return Err("Сначала закрой игру с этой сборкой.".into());
    }
    let c = core.clone();
    let s = slug.clone();
    let id = blocking(move || {
        let (dir, _) = dir_of(&c, &s)?;
        super::undo(&dir)
    })
    .await?;
    core.emit("vorda:library-changed", json!({"slug": slug}));
    Ok(id)
}
