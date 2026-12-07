//! Команды Tauri модуля «Проверка и выпуск». Лежат здесь, а не в lib.rs: в общем файле — только `pub mod` и строка
//! в `invoke_handler` (правило Студии, docs/handoff/studio.md). Вызовы интерфейса — app/src/lib/studio/publish/api.ts.
use super::{check, export, first_run, Diagnosis, ExportResult, Overview, PageDraft, Patch, Release, State};
use crate::library;
use crate::util::{self, Cancel, Res};
use crate::{blocking, Core};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::State as TState;

type C<'a> = TState<'a, Arc<Core>>;

fn dir_of(core: &Core, slug: &str) -> Res<PathBuf> {
    library::instance_dir(&core.layout()?, slug)
}

fn idle(core: &Core, slug: &str) -> Res<()> {
    if core.game.running_slug().as_deref() == Some(slug) {
        return Err("Сначала закрой игру с этой сборкой.".into());
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn studio_publish_overview(core: C<'_>, slug: String) -> Res<Overview> {
    let core = core.inner().clone();
    blocking(move || {
        // Папка Minecraft — для русских названий настроек и клавиш из ассетов версии; без неё — только из модов
        let root = core.layout().ok().map(|l| l.minecraft.clone());
        super::overview_named(&dir_of(&core, &slug)?, root.as_deref())
    })
    .await
}

#[tauri::command]
pub(crate) async fn studio_publish_save(core: C<'_>, slug: String, patch: Patch) -> Res<State> {
    let core = core.inner().clone();
    blocking(move || super::apply_patch(&dir_of(&core, &slug)?, patch)).await
}

/// Диагностика без запуска: та же проверка совместимости, что у кнопки «Проверить» (`library::verify_pack`), плюс
/// замечания выпуска.
#[tauri::command]
pub(crate) async fn studio_publish_diagnose(core: C<'_>, slug: String) -> Res<Diagnosis> {
    let core = core.inner().clone();
    let started = util::time_ms();
    let result = blocking({
        let core = core.clone();
        let slug = slug.clone();
        move || {
            let dir = dir_of(&core, &slug)?;
            let mc = library::read_manifest(&dir)?.get("minecraft").and_then(Value::as_str).unwrap_or_default().to_string();
            let (java, _) = library::effective_java(&dir, &core.prefs.get(), &mc);
            let verify = library::verify_pack(&dir, java)?;
            super::diagnose(&dir, &verify, started)
        }
    })
    .await?;
    core.emit("vorda:library-changed", json!({"slug": slug}));
    Ok(result)
}

/// Игра закрылась после «Пробного запуска» — записать итог. `since_ms` — время нажатия кнопки.
#[tauri::command]
pub(crate) async fn studio_publish_trial_finish(core: C<'_>, slug: String, since_ms: u64) -> Res<check::Trial> {
    let core = core.inner().clone();
    blocking(move || super::trial_finish(&dir_of(&core, &slug)?, since_ms)).await
}

/// Файл меню: `data` — содержимое выбранного файла в base64; None — убрать.
#[tauri::command]
pub(crate) async fn studio_publish_menu_file(core: C<'_>, slug: String, kind: String, data: Option<String>) -> Res<()> {
    let core = core.inner().clone();
    if data.as_ref().is_some_and(|d| d.len() > 23 * 1024 * 1024) {
        return Err("Файл больше 16 МБ.".into());
    }
    blocking(move || {
        let dir = dir_of(&core, &slug)?;
        match data {
            Some(d) => super::set_menu_file(&dir, &kind, &super::base64_decode(&d).ok_or("Файл не прочитался.")?),
            None => super::clear_menu_file(&dir, &kind),
        }
    })
    .await
}

#[tauri::command]
pub(crate) async fn studio_publish_release(core: C<'_>, slug: String, version: String, changelog: String) -> Res<Release> {
    let core = core.inner().clone();
    idle(&core, &slug)?;
    blocking(move || super::release(&dir_of(&core, &slug)?, &version, &changelog, &Cancel::new())).await
}

#[tauri::command]
pub(crate) async fn studio_publish_rollback(core: C<'_>, slug: String, version: String) -> Res<String> {
    let core = core.inner().clone();
    idle(&core, &slug)?;
    let id = blocking({
        let core = core.clone();
        let slug = slug.clone();
        move || super::rollback(&dir_of(&core, &slug)?, &version, &Cancel::new())
    })
    .await?;
    core.emit("vorda:library-changed", json!({"slug": slug}));
    Ok(id)
}

#[tauri::command]
pub(crate) async fn studio_publish_compare(core: C<'_>, slug: String, from: String, to: Option<String>) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || {
        let (changes, text) = super::compare(&dir_of(&core, &slug)?, &from, to.as_deref())?;
        Ok(json!({"changes": changes, "changelog": text}))
    })
    .await
}

#[tauri::command]
pub(crate) async fn studio_publish_export_plan(core: C<'_>, slug: String, target: export::Target) -> Res<export::Plan> {
    let dir = dir_of(&core, &slug)?;
    super::export_plan(&dir, target).await
}

#[tauri::command]
pub(crate) async fn studio_publish_export(core: C<'_>, slug: String, target: export::Target, personal: Option<bool>) -> Res<ExportResult> {
    let dir = dir_of(&core, &slug)?;
    super::export(&dir, target, personal.unwrap_or(false)).await
}

/// Заявка в каталог VORDA (папка для команды). Путь к папке.
#[tauri::command]
pub(crate) async fn studio_publish_submission(core: C<'_>, slug: String) -> Res<String> {
    let dir = dir_of(&core, &slug)?;
    super::submission(&dir).await
}

#[tauri::command]
pub(crate) async fn studio_publish_page(core: C<'_>, slug: String) -> Res<PageDraft> {
    let core = core.inner().clone();
    blocking(move || super::page_draft(&dir_of(&core, &slug)?)).await
}

/// Показать папку с готовыми файлами в Проводнике.
#[tauri::command]
pub(crate) async fn studio_publish_open_out(core: C<'_>, slug: String) -> Res<()> {
    let core = core.inner().clone();
    blocking(move || {
        let out = super::out_dir(&dir_of(&core, &slug)?);
        std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        crate::system::open_folder(&out)
    })
    .await
}

#[tauri::command]
pub(crate) async fn studio_publish_stats(core: C<'_>, slug: String) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || Ok(super::stats(&dir_of(&core, &slug)?))).await
}

/// «Глазами игрока»: options.txt новичка, скрипт книги, статус и картинки меню (без записи архива).
#[tauri::command]
pub(crate) async fn studio_publish_first_run_preview(core: C<'_>, slug: String) -> Res<Value> {
    let core = core.inner().clone();
    blocking(move || {
        let dir = dir_of(&core, &slug)?;
        let state = super::load(&dir);
        let inv = super::take_inventory(&dir)?;
        let (mc, _, _) = super::base(&dir)?;
        let author = crate::packtools::read_options(&dir);
        Ok(json!({
            "optionsTxt": first_run::options_txt(&state.first_run, &author, &mc, false),
            "book": state.first_run.book.as_ref().map(|b| first_run::book_script_with(b, &mc, super::menu_dir(&dir).join("book_icon.png").is_file())),
            "status": super::first_run_status(&dir, &state, &inv),
            "menu": super::menu_preview(&dir),
        }))
    })
    .await
}
