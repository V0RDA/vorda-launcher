//! Документы модулей: чтение и запись через их обычные функции (те же проверки, снимки «Машины времени» и откат,
//! что и при правке руками). Файлы модулей не меняем — договор в docs/handoff/studio-duo.md.

use super::schema::Module;
use crate::{runtime::Layout, util::{Cancel, Res}};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

/// Документ модуля целиком (с локальными полями — они нужны для записи).
pub fn load(layout: &Layout, slug: &str, dir: &Path, m: Module) -> Res<Value> {
    match m {
        Module::Quests => {
            let v = crate::studio_quests::load(layout, slug, None)?;
            Ok(v.get("book").cloned().unwrap_or(Value::Null))
        }
        Module::World => Ok(crate::studio_world::read_config(dir).map(|c| serde_json::to_value(c).unwrap_or(Value::Null)).unwrap_or(Value::Null)),
        Module::Recipes => Ok(recipes_draft(dir)),
        Module::Translate => Ok(translate_lines(dir)),
        Module::Publish => Ok(serde_json::to_value(crate::studio_publish::load(dir)).map_err(|e| e.to_string())?),
    }
}

/// Записывает документ модуля. `before` — что было (для перевода — чтобы послать только изменённые строки).
pub fn save(layout: &Layout, slug: &str, dir: &Path, m: Module, before: &Value, doc: &Value, cancel: &Cancel) -> Res<()> {
    match m {
        Module::Quests => {
            if doc.is_null() {
                return Err("В сборке нет книги квестов — сначала создайте её.".into());
            }
            // свежие revs: правку проверили по свежей книге, файлы с тех пор не менялись
            let mut model = doc.clone();
            let fresh = crate::studio_quests::load(layout, slug, model.get("lang").and_then(|l| l.as_str()))?;
            if let (Some(revs), Value::Object(o)) = (fresh.pointer("/book/revs").cloned(), &mut model) {
                o.insert("revs".into(), revs);
            }
            crate::studio_quests::save(layout, slug, &model, cancel).map(|_| ())
        }
        Module::World => {
            let mut cfg: crate::studio_world::WorldConfig = serde_json::from_value(doc.clone()).map_err(|e| format!("Конфиг мира не подошёл: {e}"))?;
            // тот же конфиг не пишем: save_with поднимает версию карты, и у игроков всплыло бы «Карта обновилась»
            if let Some(now) = crate::studio_world::read_config(dir) {
                cfg.version = now.version;
                if cfg == now {
                    return Ok(());
                }
            }
            let root = Some(layout.minecraft.as_path());
            crate::studio_world::save_with(dir, cfg, root).map(|_| ())
        }
        Module::Recipes => {
            let spec = serde_json::from_value(doc.clone()).map_err(|e| format!("Черновик рецептов не подошёл: {e}"))?;
            crate::studio_recipes::save_draft(layout, slug, spec).map(|_| ())
        }
        Module::Translate => {
            let ids: BTreeMap<String, String> = translate_work(dir).items.into_keys().map(|k| (line_key(&k), k)).collect();
            let edits = translate_edits(before, doc, &ids);
            if edits.is_empty() {
                return Ok(());
            }
            let scan = crate::studio_translate::scan(&layout.minecraft, dir, cancel)?;
            crate::studio_translate::edit(&scan, dir, &edits).map(|_| ())
        }
        Module::Publish => {
            let patch = publish_patch(doc)?;
            crate::studio_publish::apply_patch(dir, patch).map(|_| ())
        }
    }
}

fn recipes_draft(dir: &Path) -> Value {
    let read = |rel: &str| crate::util::read_json::<Value>(&dir.join(rel), 4 << 20).ok().flatten();
    read(".vorda/studio-recipes-draft.json").or_else(|| read("config/vorda_studio_recipes.json").and_then(|l| l.get("spec").cloned())).unwrap_or_else(|| json!({}))
}

#[derive(Deserialize)]
struct WorkLine {
    #[serde(default)]
    ru: String,
    #[serde(default)]
    ok: bool,
}

#[derive(Deserialize, Default)]
struct Work {
    #[serde(default)]
    items: BTreeMap<String, WorkLine>,
}

/// Ключ строки перевода в пути правки. id строки — `<sourceId><key>`; обычно годится как есть. Если в нём
/// `[`, `]`, `..` или он длиннее 200 — `~` + sha256 (32 hex): у обоих одна сборка, id восстанавливается по своему work.json.
pub(crate) fn line_key(id: &str) -> String {
    if super::path::key_ok(id) && !id.starts_with('~') {
        return id.to_string();
    }
    use sha2::{Digest, Sha256};
    let h = Sha256::digest(id.as_bytes());
    format!("~{}", h.iter().take(16).map(|b| format!("{b:02x}")).collect::<String>())
}

fn translate_work(dir: &Path) -> Work {
    crate::util::read_json(&dir.join(".vorda/studio-translate/work.json"), 64 << 20).ok().flatten().unwrap_or_default()
}

/// Перевод как документ: `{lines: {ключ: {ru, ok}}}` — только то, что правит человек (хеш английского у каждого свой).
fn translate_lines(dir: &Path) -> Value {
    let lines: Map<String, Value> = translate_work(dir).items.into_iter().map(|(k, v)| (line_key(&k), json!({"ru": v.ru, "ok": v.ok}))).collect();
    json!({ "lines": lines })
}

/// `ids`: ключ → настоящий id строки (по своему work.json); ключи, которых у меня нет, отбрасываются.
pub(crate) fn translate_edits(before: &Value, doc: &Value, ids: &BTreeMap<String, String>) -> Vec<crate::studio_translate::Edit> {
    let empty = Map::new();
    let b = before.get("lines").and_then(|l| l.as_object()).unwrap_or(&empty);
    let a = doc.get("lines").and_then(|l| l.as_object()).unwrap_or(&empty);
    let mut out = Vec::new();
    for (id, v) in a {
        if b.get(id) == Some(v) {
            continue;
        }
        let Some(real) = ids.get(id) else { continue };
        let ru = v.get("ru").and_then(|x| x.as_str()).map(str::to_string);
        let ok = v.get("ok").and_then(|x| x.as_bool());
        out.push(crate::studio_translate::Edit { id: real.clone(), ru, ok });
    }
    for id in b.keys().filter(|k| !a.contains_key(*k)) {
        let Some(real) = ids.get(id) else { continue };
        out.push(crate::studio_translate::Edit { id: real.clone(), ru: Some(String::new()), ok: Some(false) });
    }
    out
}

fn publish_patch(doc: &Value) -> Res<crate::studio_publish::Patch> {
    let s = |k: &str| doc.get(k).and_then(|v| v.as_str()).map(str::to_string);
    let first_run = match doc.get("firstRun") {
        Some(v) if !v.is_null() => Some(serde_json::from_value(v.clone()).map_err(|e| format!("Первое впечатление не подошло: {e}"))?),
        _ => None,
    };
    let own_mods = doc.get("ownMods").and_then(|v| serde_json::from_value(v.clone()).ok());
    Ok(crate::studio_publish::Patch {
        name: s("name"),
        summary: s("summary"),
        description: s("description"),
        author: s("author"),
        version_draft: s("versionDraft"),
        changelog_draft: s("changelogDraft"),
        first_run,
        own_mods,
    })
}
