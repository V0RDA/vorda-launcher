//! Запись правок автора: датапак `vorda_studio` в формате версии сборки, скрипт KubeJS, правки таблиц добычи, руд,
//! спавна и торговли переносом чужого файла с правкой (тот же путь — датапак сборки главнее мода). Предпросмотр «было → стало».
use super::data::*;
use super::names;
use super::read::{loot_view, placement};
use super::scan::read_json_entry;
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const NS: &str = "vorda_studio";

/// Что получилось из правок: файлы датапака (пути от корня датапака: `pack.mcmeta`, `data/…`) и скрипт KubeJS.
#[derive(Debug, Default)]
pub struct Output {
    pub datapack: BTreeMap<String, Vec<u8>>,
    pub script: Option<String>,
    /// Правки Almost Unified: тег формы → мод главного предмета
    pub au_overrides: BTreeMap<String, String>,
    pub warnings: Vec<String>,
}

/// Куда пишем: датапаком (в мирах или глобально) или скриптом KubeJS + `kubejs/data`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Datapack,
    Kubejs,
}

pub struct Ctx<'a> {
    pub pack: &'a Pack,
    pub fmt: &'a Fmt,
    /// fabric | forge | neoforge | quilt
    pub loader: &'a str,
    pub mode: Mode,
    pub data_format: Option<(u32, u32)>,
    /// Версия KubeJS: старые (до 1.19.2) — `onEvent('recipes')`
    pub kubejs_legacy: bool,
    /// Стоит Almost Unified — объединение пишется в его настройки
    pub almost_unified: bool,
    pub has_create: bool,
}

/// Другой предмет материала → главный той же формы (`ingots` → `ingots`).
pub fn unify_map(pack: &Pack, u: &UnifyRule) -> BTreeMap<String, String> {
    let mains: BTreeSet<&String> = u.main.values().collect();
    let mut out = BTreeMap::new();
    for other in u.others.iter().filter(|o| !mains.contains(o) && valid_id(o)) {
        for (form, mat) in super::analyze::forms_of_item(pack, other) {
            if mat == u.material {
                if let Some(m) = u.main.get(form).filter(|m| valid_id(m)) {
                    out.insert(other.clone(), m.clone());
                    break;
                }
            }
        }
    }
    out
}

fn ing(s: &str, f: &Fmt) -> Value {
    if f.plain_ingredients {
        return Value::String(s.to_string());
    }
    match s.strip_prefix('#') {
        Some(t) => json!({ "tag": t }),
        None => json!({ "item": s }),
    }
}

fn result(item: &str, count: u32, f: &Fmt) -> Value {
    if f.result_id {
        json!({ "id": item, "count": count.max(1) })
    } else {
        json!({ "item": item, "count": count.max(1) })
    }
}

/// Рецепт автора → JSON рецепта этой версии. Ошибка — понятным текстом.
pub fn recipe_json(r: &NewRecipe, ctx: &Ctx) -> Result<Value, String> {
    let f = ctx.fmt;
    let count = r.count.clamp(1, 64);
    let name = if r.result.is_empty() { "без результата".to_string() } else { r.result.clone() };
    if !valid_id(&r.result) {
        return Err(format!("Рецепт «{}»: выбери, что он даёт.", r.name));
    }
    let bad = r.ingredients.iter().chain(r.key.values()).find(|i| !valid_ingredient(i));
    if let Some(b) = bad {
        return Err(format!("Рецепт «{}»: непонятный ингредиент «{b}».", r.name));
    }
    let cooking = |ty: &str, default_time: u32| -> Result<Value, String> {
        let input = r.ingredients.first().ok_or_else(|| format!("Рецепт «{}»: положи, что плавить.", r.name))?;
        if count > 1 && !f.result_id {
            return Err(format!("В Minecraft {} печь даёт только 1 предмет — для «{name}» поставь 1 или используй KubeJS.", f.minecraft));
        }
        let res = if f.result_id { result(&r.result, count, f) } else { Value::String(r.result.clone()) };
        Ok(json!({
            "type": ty,
            "ingredient": ing(input, f),
            "result": res,
            "experience": (r.experience.max(0.0) * 100.0).round() / 100.0,
            "cookingtime": if r.time == 0 { default_time } else { r.time.min(72000) },
        }))
    };
    match r.kind.as_str() {
        "shaped" => {
            let rows: Vec<String> = r.pattern.iter().map(|s| s.to_string()).collect();
            if rows.is_empty() || rows.len() > 3 || rows.iter().any(|s| s.chars().count() > 3) {
                return Err(format!("Рецепт «{}»: раскладка должна быть не больше 3×3.", r.name));
            }
            let w = rows.iter().map(|s| s.chars().count()).max().unwrap_or(0);
            if w == 0 || rows.iter().all(|s| s.trim().is_empty()) {
                return Err(format!("Рецепт «{}»: положи предметы в сетку.", r.name));
            }
            // строки одной ширины, пустые края — убрать (игра сама ищет форму в любом месте сетки)
            let rows = trim_pattern(&rows);
            let mut key = Map::new();
            for c in rows.iter().flat_map(|s| s.chars()).filter(|c| *c != ' ') {
                let k = c.to_string();
                let v = r.key.get(&k).ok_or_else(|| format!("Рецепт «{}»: у клетки «{k}» нет предмета.", r.name))?;
                key.insert(k, ing(v, f));
            }
            Ok(json!({ "type": "minecraft:crafting_shaped", "pattern": rows, "key": key, "result": result(&r.result, count, f) }))
        }
        "shapeless" => {
            if r.ingredients.is_empty() || r.ingredients.len() > 9 {
                return Err(format!("Рецепт «{}»: от 1 до 9 ингредиентов.", r.name));
            }
            let list: Vec<Value> = r.ingredients.iter().map(|i| ing(i, f)).collect();
            Ok(json!({ "type": "minecraft:crafting_shapeless", "ingredients": list, "result": result(&r.result, count, f) }))
        }
        "smelting" => cooking("minecraft:smelting", 200),
        "blasting" => cooking("minecraft:blasting", 100),
        "smoking" => cooking("minecraft:smoking", 100),
        "campfire" => cooking("minecraft:campfire_cooking", 600),
        "stonecutting" => {
            let input = r.ingredients.first().ok_or_else(|| format!("Рецепт «{}»: что пилить?", r.name))?;
            Ok(if f.result_id {
                json!({ "type": "minecraft:stonecutting", "ingredient": ing(input, f), "result": result(&r.result, count, f) })
            } else {
                json!({ "type": "minecraft:stonecutting", "ingredient": ing(input, f), "result": r.result, "count": count })
            })
        }
        "smithing" => {
            if f.ver >= (1, 20, 0) {
                if r.ingredients.len() != 3 {
                    return Err(format!("Рецепт «{}»: кузнечному столу нужны шаблон, предмет и материал.", r.name));
                }
                Ok(json!({
                    "type": "minecraft:smithing_transform",
                    "template": ing(&r.ingredients[0], f),
                    "base": ing(&r.ingredients[1], f),
                    "addition": ing(&r.ingredients[2], f),
                    "result": result(&r.result, 1, f),
                }))
            } else if f.ver >= (1, 16, 0) {
                // до 1.20 шаблонов не было: предмет + материал
                let (b, a) = match r.ingredients.len() {
                    2 => (&r.ingredients[0], &r.ingredients[1]),
                    3 => (&r.ingredients[1], &r.ingredients[2]),
                    _ => return Err(format!("Рецепт «{}»: кузнечному столу нужны предмет и материал.", r.name)),
                };
                Ok(json!({ "type": "minecraft:smithing", "base": ing(b, f), "addition": ing(a, f), "result": { "item": r.result } }))
            } else {
                Err(format!("В Minecraft {} кузнечного стола с рецептами ещё нет.", f.minecraft))
            }
        }
        k if k.starts_with("create:") => {
            if !ctx.has_create {
                return Err("Create в сборке нет.".into());
            }
            if f.ver > (1, 21, 1) || f.ver < (1, 18, 0) {
                return Err(format!("Рецепты Create для Minecraft {} пока не пишем — формат не проверен.", f.minecraft));
            }
            let path = path_of(k);
            if !matches!(path, "pressing" | "crushing" | "milling" | "cutting" | "splashing" | "haunting" | "mixing" | "compacting") {
                return Err(format!("Машина «{k}» пока только для чтения."));
            }
            if r.ingredients.is_empty() {
                return Err(format!("Рецепт «{}»: что положить в машину?", r.name));
            }
            // Create 0.5 (1.20.1) и 6 (1.21.1): ингредиенты объектами, результат item/id
            let ins: Vec<Value> = r.ingredients.iter().map(|i| match i.strip_prefix('#') {
                Some(t) => json!({ "tag": t }),
                None => json!({ "item": i }),
            }).collect();
            let mut o = json!({ "type": k, "ingredients": ins, "results": [result(&r.result, count, f)] });
            if matches!(path, "crushing" | "milling" | "cutting") {
                o["processingTime"] = json!(if r.time == 0 { 150 } else { r.time.min(6000) });
            }
            Ok(o)
        }
        other => Err(format!("Вид рецепта «{other}» пока не поддерживается.")),
    }
}

/// Раскладка без пустых строк и столбцов по краям, строки одной ширины.
pub fn trim_pattern(rows: &[String]) -> Vec<String> {
    let grid: Vec<Vec<char>> = rows.iter().map(|s| s.chars().collect()).collect();
    let w = grid.iter().map(Vec::len).max().unwrap_or(0);
    let cell = |y: usize, x: usize| grid[y].get(x).copied().unwrap_or(' ');
    let ys: Vec<usize> = (0..grid.len()).filter(|&y| (0..w).any(|x| cell(y, x) != ' ')).collect();
    let xs: Vec<usize> = (0..w).filter(|&x| (0..grid.len()).any(|y| cell(y, x) != ' ')).collect();
    let (Some(&y0), Some(&y1), Some(&x0), Some(&x1)) = (ys.first(), ys.last(), xs.first(), xs.last()) else { return Vec::new() };
    (y0..=y1).map(|y| (x0..=x1).map(|x| cell(y, x)).collect()).collect()
}

/// Файл, который «убирает» чужой рецепт: тот же id, условие «никогда» загрузчика и несуществующий тип —
/// рецепт не загрузится ни при каком раскладе (без условий — с одной строкой в журнале).
/// Убранный рецепт: тот же id. Загрузчик выкидывает файл по ложному условию; без загрузчика (чистая ваниль) остаётся
/// валидная пустышка «барьер → барьер» (барьер есть только в творческом режиме). Несуществующий тип нельзя: с 26.3
/// рецепты — реестр, одна ошибка разбора валит загрузку мира; служебный рецепт тоже нельзя — там они одиночки и дубль
/// запрещён (оба проверены на сервере 26.3). Метка `vorda_studio` — чтобы Студия видела рецепт убранным.
pub fn removed_recipe(loader: &str, f: &Fmt) -> Value {
    let ver = f.ver;
    let mut o = json!({
        "type": "minecraft:crafting_shapeless",
        "ingredients": [ing("minecraft:barrier", f)],
        "result": result("minecraft:barrier", 1, f),
        "vorda_studio": "removed",
    });
    if ver >= (1, 19, 3) {
        o["category"] = json!("misc");
    }
    match loader {
        "forge" => o["conditions"] = json!([{ "type": "forge:false" }]),
        "neoforge" => {
            if ver >= (1, 20, 5) {
                o["neoforge:conditions"] = json!([{ "type": "neoforge:false" }]);
            } else {
                o["conditions"] = json!([{ "type": "neoforge:false" }]);
            }
        }
        "fabric" | "quilt" => o["fabric:load_conditions"] = json!([{ "condition": "fabric:all_mods_loaded", "values": ["vorda_studio_never"] }]),
        _ => {}
    }
    o
}

/// Подставляет `to` вместо `from` во всех строковых значениях JSON (ключи не трогаем).
pub fn replace_ids(v: &mut Value, from: &str, to: &str) -> bool {
    match v {
        Value::String(s) if s == from => {
            *s = to.to_string();
            true
        }
        Value::Array(a) => a.iter_mut().fold(false, |acc, x| replace_ids(x, from, to) | acc),
        Value::Object(o) => o.values_mut().fold(false, |acc, x| replace_ids(x, from, to) | acc),
        _ => false,
    }
}

fn dp_path(kind_dir: &str, id: &str) -> String {
    format!("data/{}/{}/{}.json", namespace(id), kind_dir, path_of(id))
}

fn pretty_json(v: &Value) -> Vec<u8> {
    let mut s = serde_json::to_string_pretty(v).unwrap_or_default();
    s.push('\n');
    s.into_bytes()
}

/// Строка из черновика → литерал JS. Всё, что пришло от автора (или от друга в «Студии вдвоём»), попадает в скрипт
/// только так: JSON-экранирование плюс U+2028/U+2029 — Rhino старых KubeJS считает их концом строки.
pub fn js(s: &str) -> String {
    js_json(&Value::String(s.to_string()))
}

/// Значение JSON → литерал JS (объект рецепта для `event.custom`).
pub fn js_json(v: &Value) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "null".into()).replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029")
}

/// Всё из правок: датапак и/или скрипт.
pub fn build(spec: &Spec, ctx: &Ctx) -> Result<Output, String> {
    let f = ctx.fmt;
    if !f.datapacks {
        return Err(format!("В Minecraft {} датапаков ещё нет — менять рецепты и добычу Студия пока не умеет (только смотреть).", f.minecraft));
    }
    let mut out = Output::default();
    let mut dp: BTreeMap<String, Value> = BTreeMap::new();
    let mut script: Vec<String> = Vec::new();

    // ---- рецепты: свои, удалённые, замены
    let mut removed: BTreeSet<String> = spec.removed.iter().cloned().collect();
    removed.extend(spec.recipes.iter().filter_map(|r| r.replaces.clone()));
    let mut names = BTreeSet::new();
    for r in &spec.recipes {
        let path = r.name.trim();
        if !valid_id(&format!("{NS}:{path}")) {
            return Err(format!("Имя рецепта «{path}»: только латиница, цифры, «_» и «/»."));
        }
        if !names.insert(path.to_string()) {
            return Err(format!("Два рецепта с именем «{path}»."));
        }
        let j = recipe_json(r, ctx)?;
        let id = format!("{NS}:{path}");
        match ctx.mode {
            Mode::Datapack => {
                dp.insert(dp_path(f.recipe_dir, &id), j);
            }
            Mode::Kubejs => script.push(format!("  event.custom({}).id({})", js_json(&j), js(&id))),
        }
        if !ctx.pack.exists(&r.result) {
            out.warnings.push(format!("«{}» нет среди предметов сборки — рецепт может не загрузиться.", r.result));
        }
    }
    for id in &removed {
        if !valid_id(id) {
            continue;
        }
        match ctx.mode {
            Mode::Datapack => {
                dp.insert(dp_path(f.recipe_dir, id), removed_recipe(ctx.loader, f));
            }
            Mode::Kubejs => script.push(format!("  event.remove({{ id: {} }})", js(id))),
        }
    }

    // ---- одинаковые материалы
    for u in &spec.unify {
        let to_main = unify_map(ctx.pack, u);
        if ctx.almost_unified {
            for (form, main) in &u.main {
                for (tag, _) in ctx.pack.tags.iter().filter(|(t, _)| super::analyze::tag_form(t).is_some_and(|(fm, m)| fm == form.as_str() && m == u.material)) {
                    out.au_overrides.insert(tag.clone(), namespace(main).to_string());
                }
            }
        } else {
            match ctx.mode {
                Mode::Kubejs => {
                    for (from, to) in &to_main {
                        script.push(format!("  event.replaceOutput({{}}, {}, {})", js(from), js(to)));
                        script.push(format!("  event.replaceInput({{}}, {}, {})", js(from), js(to)));
                    }
                }
                Mode::Datapack => {
                    for r in &ctx.pack.recipes {
                        if removed.contains(&r.id) || !r.inputs.iter().flat_map(|i| &i.options).chain(r.outputs.iter().map(|o| &o.item)).any(|x| to_main.contains_key(x)) {
                            continue;
                        }
                        let Some(mut raw) = r.src.as_ref().and_then(|s| read_json_entry(ctx.pack, s)) else { continue };
                        let mut changed = false;
                        for (from, to) in &to_main {
                            changed |= replace_ids(&mut raw, from, to);
                        }
                        if changed {
                            dp.insert(dp_path(f.recipe_dir, &r.id), raw);
                        }
                    }
                }
            }
            // добыча: блоки руд других модов роняют главный предмет
            for l in &ctx.pack.loot {
                if !l.drops.iter().any(|d| to_main.contains_key(&d.item)) || spec.loot.iter().any(|e| e.table == l.id) {
                    continue;
                }
                let Some(mut raw) = l.src.as_ref().and_then(|s| read_json_entry(ctx.pack, s)) else { continue };
                for (from, to) in &to_main {
                    replace_ids(&mut raw, from, to);
                }
                dp.insert(dp_path(f.loot_dir, &l.id), raw);
            }
        }
        for feature in &u.disable_ores {
            if let Some(o) = ctx.pack.ores.iter().find(|o| &o.id == feature) {
                if spec.ores.iter().any(|e| &e.feature == feature) {
                    continue;
                }
                if let Some(v) = patch_ore(ctx.pack, o, &OreEdit { feature: feature.clone(), off: true, ..OreEdit::default() }) {
                    dp.insert(dp_path("worldgen/placed_feature", &o.id), v.0);
                }
            }
        }
    }

    // ---- добыча
    for e in &spec.loot {
        let Some(l) = ctx.pack.loot.iter().find(|l| l.id == e.table) else {
            out.warnings.push(format!("Таблицы добычи «{}» больше нет в сборке.", e.table));
            continue;
        };
        let Some(raw) = l.src.as_ref().and_then(|s| read_json_entry(ctx.pack, s)) else { continue };
        let mut patched = patch_loot(&raw, e)?;
        // объединение материалов поверх правки автора
        if !ctx.almost_unified {
            for u in &spec.unify {
                for (from, to) in unify_map(ctx.pack, u) {
                    replace_ids(&mut patched, &from, &to);
                }
            }
        }
        dp.insert(dp_path(f.loot_dir, &l.id), patched);
    }

    // ---- руды
    for e in &spec.ores {
        if !f.ores {
            return Err(format!("Частоту руд датапаком можно менять с Minecraft 1.18, а сборка на {}.", f.minecraft));
        }
        let Some(o) = ctx.pack.ores.iter().find(|o| o.id == e.feature) else {
            out.warnings.push(format!("Руды «{}» больше нет в сборке.", e.feature));
            continue;
        };
        let Some((placed, conf)) = patch_ore(ctx.pack, o, e) else { continue };
        dp.insert(dp_path("worldgen/placed_feature", &o.id), placed);
        if let (Some(c), Some((cid, _))) = (conf, &o.conf_src) {
            dp.insert(dp_path(f.feature_dir, cid), c);
        }
    }

    // ---- спавн мобов
    let mut spawn_files: BTreeMap<String, Value> = BTreeMap::new();
    for e in &spec.spawns {
        if !f.spawns {
            return Err(format!("Спавн мобов датапаком меняется с Minecraft 1.19, а сборка на {}.", f.minecraft));
        }
        let Some(s) = ctx.pack.spawns.iter().find(|s| s.entity == e.entity) else { continue };
        for rule in &s.rules {
            let Some(src) = &rule.src else { continue };
            let path = if rule.file_kind == "biome" {
                dp_path("worldgen/biome", &rule.file)
            } else {
                let dir = if src.entry.contains("/neoforge/") { "neoforge/biome_modifier" } else { "forge/biome_modifier" };
                dp_path(dir, &rule.file)
            };
            let base = match spawn_files.remove(&path) {
                Some(v) => v,
                None => match read_json_entry(ctx.pack, src) {
                    Some(v) => v,
                    None => continue,
                },
            };
            spawn_files.insert(path, patch_spawns(base, &e.entity, e, ctx.loader));
        }
    }
    dp.extend(spawn_files);

    // ---- торговля (26.1+)
    if !spec.trades.is_empty() {
        if !f.trades {
            return Err(format!("Торговля жителей в Minecraft {} зашита в код игры — данными она стала с 26.1. Пока нет.", f.minecraft));
        }
        trades(spec, ctx, &mut dp)?;
    }

    // ---- итог
    if !dp.is_empty() || ctx.mode == Mode::Datapack {
        for (p, v) in dp {
            out.datapack.insert(p, pretty_json(&v));
        }
        if ctx.mode == Mode::Datapack {
            out.datapack.insert("pack.mcmeta".into(), pretty_json(&f.pack_mcmeta(ctx.data_format, "VORDA Студия: рецепты и баланс сборки")));
        }
    }
    if ctx.mode == Mode::Kubejs {
        let open = if ctx.kubejs_legacy { "onEvent('recipes', event => {" } else { "ServerEvents.recipes(event => {" };
        let mut s = String::from("// VORDA Студия — «Рецепты и баланс». Файл пишет лаунчер: правь в Студии, ручные правки перезапишутся.\n");
        s.push_str("// Добыча, руды и спавн — в kubejs/data (тот же датапак, KubeJS грузит его во всех мирах).\n");
        s.push_str(open);
        s.push('\n');
        for line in &script {
            s.push_str(line);
            s.push('\n');
        }
        s.push_str("})\n");
        out.script = Some(s);
    }
    Ok(out)
}

// ------------------------------------------------------------------------------------------- добыча

fn set_count_value(min: f32, max: f32) -> Value {
    let (min, max) = (min.max(0.0).round(), max.max(0.0).round());
    if (min - max).abs() < f32::EPSILON {
        json!(min as i64)
    } else {
        json!({ "type": "minecraft:uniform", "min": min.min(max) as i64, "max": min.max(max) as i64 })
    }
}

fn num(v: f32) -> Value {
    if (v - v.round()).abs() < 1e-4 {
        json!(v.round() as i64)
    } else {
        json!((v * 1000.0).round() / 1000.0)
    }
}

/// Правка таблицы добычи: веса, количество, удаление и новые предметы.
pub fn patch_loot(raw: &Value, e: &LootEdit) -> Result<Value, String> {
    let mut v = raw.clone();
    if !v.get("pools").is_some_and(Value::is_array) {
        v["pools"] = json!([]);
    }
    let pools = v["pools"].as_array_mut().ok_or("Таблица добычи повреждена.")?;
    let mut drop: Vec<(usize, usize)> = Vec::new();
    for x in &e.entries {
        let Some(entry) = pools.get_mut(x.pool).and_then(|p| p.get_mut("entries")).and_then(Value::as_array_mut).and_then(|a| a.get_mut(x.entry)) else { continue };
        if x.remove {
            drop.push((x.pool, x.entry));
            continue;
        }
        if let Some(w) = x.weight {
            entry["weight"] = num(w.clamp(0.0, 10_000.0));
        }
        if x.min.is_some() || x.max.is_some() {
            let cur = entry.get("functions").and_then(Value::as_array).and_then(|fs| fs.iter().find(|f| str_of(f, "function").map(path_of) == Some("set_count")).map(|f| range(f.get("count")))).unwrap_or([1.0, 1.0]);
            let (min, max) = (x.min.unwrap_or(cur[0]), x.max.unwrap_or(cur[1]));
            let fs = entry.as_object_mut().ok_or("Таблица добычи повреждена.")?.entry("functions").or_insert_with(|| json!([]));
            let list = fs.as_array_mut().ok_or("Таблица добычи повреждена.")?;
            match list.iter_mut().find(|f| str_of(f, "function").map(path_of) == Some("set_count")) {
                Some(sc) => {
                    sc["count"] = set_count_value(min, max);
                    if let Some(o) = sc.as_object_mut() {
                        o.remove("add");
                    }
                }
                None => list.push(json!({ "function": "minecraft:set_count", "count": set_count_value(min, max) })),
            }
        }
    }
    drop.sort();
    for (p, i) in drop.into_iter().rev() {
        if let Some(a) = pools.get_mut(p).and_then(|p| p.get_mut("entries")).and_then(Value::as_array_mut) {
            if i < a.len() {
                a.remove(i);
            }
        }
    }
    for add in &e.add {
        if !valid_id(&add.item) {
            return Err(format!("Непонятный предмет «{}».", add.item));
        }
        let mut entry = json!({ "type": "minecraft:item", "name": add.item, "weight": num(add.weight.clamp(0.0, 10_000.0).max(0.0)) });
        if add.min != 1 || add.max != 1 {
            entry["functions"] = json!([{ "function": "minecraft:set_count", "count": set_count_value(add.min as f32, add.max.max(add.min) as f32) }]);
        }
        if pools.is_empty() || add.pool >= pools.len() {
            pools.push(json!({ "rolls": 1, "entries": [] }));
        }
        let idx = add.pool.min(pools.len() - 1);
        if let Some(a) = pools[idx].as_object_mut().map(|p| p.entry("entries").or_insert_with(|| json!([]))).and_then(Value::as_array_mut) {
            a.push(entry);
        }
    }
    Ok(v)
}

// ------------------------------------------------------------------------------------------- руды

/// Правка руды: частота (count/rarity), высоты (height_range, с типом распределения), размер жилы (configured), выключить.
/// Возвращает (placed_feature, configured_feature при смене размера отдельного файла).
pub fn patch_ore(pack: &Pack, o: &Ore, e: &OreEdit) -> Option<(Value, Option<Value>)> {
    let mut placed = read_json_entry(pack, o.src.as_ref()?)?;
    if e.off {
        // count 0 — фича есть (на неё ссылаются биомы), но ничего не ставит
        let feature = placed.get("feature").cloned().unwrap_or(Value::Null);
        return Some((json!({ "feature": feature, "placement": [{ "type": "minecraft:count", "count": 0 }] }), None));
    }
    let list = placed.get_mut("placement").and_then(Value::as_array_mut)?;
    if let Some(target) = e.per_chunk {
        let target = target.clamp(0.0, 256.0);
        let cur = o.per_chunk.max(0.0001);
        let factor = target / cur;
        let ci = list.iter().position(|m| matches!(str_of(m, "type").map(path_of), Some("count")));
        let ri = list.iter().position(|m| str_of(m, "type").map(path_of) == Some("rarity_filter"));
        match (ci, ri) {
            (Some(i), _) if target >= 1.0 || ri.is_none() => {
                let c = &mut list[i]["count"];
                scale_int_provider(c, factor);
                if let Some(r) = ri.filter(|_| target >= 1.0) {
                    // редкость была: убираем её, частоту задаёт count
                    let chance = number(list[r].get("chance"), 1.0).max(1.0);
                    let ci2 = if r < i { i - 1 } else { i };
                    list.remove(r);
                    scale_int_provider(&mut list[ci2]["count"], chance);
                }
            }
            (_, Some(r)) => {
                // редкая руда: «раз в N чанков»
                let n = (1.0 / target.max(0.001)).round().clamp(1.0, 10_000.0);
                list[r]["chance"] = json!(n as i64);
                if let Some(i) = ci {
                    list[i]["count"] = json!(1);
                }
            }
            (None, None) => list.insert(0, json!({ "type": "minecraft:count", "count": target.round().clamp(0.0, 256.0) as i64 })),
            _ => {}
        }
    }
    if e.min_y.is_some() || e.max_y.is_some() {
        let (lo, hi) = (e.min_y.unwrap_or(o.min_y), e.max_y.unwrap_or(o.max_y));
        let (lo, hi) = (lo.min(hi).clamp(-2032, 2031), lo.max(hi).clamp(-2032, 2031));
        if let Some(h) = list.iter_mut().find(|m| str_of(m, "type").map(path_of) == Some("height_range")) {
            let ty = h.get("height").and_then(|x| str_of(x, "type")).map(str::to_string).unwrap_or_else(|| "minecraft:uniform".into());
            let ty = if ty.ends_with("constant") { "minecraft:uniform".to_string() } else { ty };
            h["height"] = json!({ "type": ty, "min_inclusive": { "absolute": lo }, "max_inclusive": { "absolute": hi } });
        }
    }
    let mut conf_out = None;
    if let Some(size) = e.size.map(|s| s.clamp(1, 64)) {
        match placed.get_mut("feature") {
            Some(inline @ Value::Object(_)) => {
                if let Some(c) = inline.get_mut("config") {
                    c["size"] = json!(size);
                } else if inline.get("size").is_some() {
                    inline["size"] = json!(size); // 26.3+: без обёртки config
                }
            }
            _ => {
                if let Some((_, cs)) = &o.conf_src {
                    if let Some(mut c) = read_json_entry(pack, cs) {
                        if c.get("config").is_some() {
                            c["config"]["size"] = json!(size);
                            conf_out = Some(c);
                        } else if c.get("size").is_some() {
                            c["size"] = json!(size);
                            conf_out = Some(c);
                        }
                    }
                }
            }
        }
    }
    Some((placed, conf_out))
}

fn scale_int_provider(v: &mut Value, factor: f32) {
    let sc = |x: f64| ((x as f32 * factor).round().clamp(0.0, 256.0)) as i64;
    match v {
        Value::Number(n) => *v = json!(sc(n.as_f64().unwrap_or(1.0))),
        Value::Object(o) => {
            if let Some(inner) = o.get_mut("value") {
                scale_int_provider(inner, factor);
                return;
            }
            for k in ["min_inclusive", "max_inclusive", "min", "max"] {
                if let Some(Value::Number(n)) = o.get(k) {
                    let x = sc(n.as_f64().unwrap_or(1.0));
                    o.insert(k.into(), json!(x));
                }
            }
        }
        _ => *v = json!(sc(1.0)),
    }
}

// ------------------------------------------------------------------------------------------- спавн

/// Правка спавна моба в файле биома или модификатора. Выключение в модификаторе, где мобов не осталось, — тип `none`.
pub fn patch_spawns(mut v: Value, entity: &str, e: &SpawnEdit, loader: &str) -> Value {
    let fix = |s: &mut Value| -> bool {
        if str_of(s, "type").map(full).as_deref() != Some(entity) {
            return true;
        }
        if e.off {
            return false;
        }
        if let Some(w) = e.weight {
            s["weight"] = json!(w.min(10_000));
        }
        let (old_min, old_max) = group_of(s);
        let min = e.min.unwrap_or(old_min).clamp(1, 64);
        let max = e.max.unwrap_or(old_max).clamp(1, 64);
        let (lo, hi) = (min.min(max), min.max(max));
        if s.get("minCount").is_none() && s.get("count").is_some() {
            // 26.3+: count — число или uniform
            s["count"] = if lo == hi { json!(lo) } else { json!({ "type": "minecraft:uniform", "min_inclusive": lo, "max_inclusive": hi }) };
        } else {
            s["minCount"] = json!(lo);
            s["maxCount"] = json!(hi);
        }
        true
    };
    let mut empty_modifier = false;
    match biome_spawners_mut(&mut v) {
        // модификатор Forge/NeoForge с одним мобом: {"type": "minecraft:zombie", ...}
        Some(s @ Value::Object(_)) if s.get("type").is_some() => {
            let mut one = s.clone();
            if !fix(&mut one) {
                empty_modifier = true;
            } else {
                *s = one;
            }
        }
        // биом: {"monster": [...], "creature": [...]}
        Some(Value::Object(cats)) => {
            for list in cats.values_mut() {
                if let Some(a) = list.as_array_mut() {
                    a.retain_mut(fix);
                }
            }
        }
        Some(Value::Array(a)) => {
            a.retain_mut(fix);
            empty_modifier = a.is_empty();
        }
        _ => {}
    }
    if empty_modifier && v.get("type").is_some() {
        return json!({ "type": if loader == "neoforge" { "neoforge:none" } else { "forge:none" } });
    }
    v
}

// ------------------------------------------------------------------------------------------- торговля

fn trades(spec: &Spec, ctx: &Ctx, dp: &mut BTreeMap<String, Value>) -> Result<(), String> {
    let pack = ctx.pack;
    let mut tag_lists: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let tag_of = |prof: &str, level: u32| -> String {
        let p = path_of(prof);
        let want = format!("{p}/level_{level}");
        pack.trade_tags.keys().find(|k| path_of(k) == want).cloned().unwrap_or_else(|| format!("{}:{want}", if prof.contains(':') { namespace(prof) } else { "minecraft" }))
    };
    for (n, t) in spec.trades.iter().enumerate() {
        match t.existing() {
            Some(id) => {
                let Some(tr) = pack.trades.iter().find(|x| x.id == id) else { continue };
                if t.remove {
                    let tag = tag_of(&tr.profession, tr.level);
                    let list = tag_lists.entry(tag.clone()).or_insert_with(|| pack.trade_tags.get(&tag).cloned().unwrap_or_default());
                    list.retain(|x| full(x) != tr.id);
                    continue;
                }
                let Some(mut raw) = tr.src.as_ref().and_then(|s| read_json_entry(pack, s)) else { continue };
                if t.wants_count > 0 {
                    raw["wants"]["count"] = json!(t.wants_count.min(64));
                }
                if t.gives_count > 0 {
                    raw["gives"]["count"] = json!(t.gives_count.min(64));
                }
                if t.max_uses > 0 {
                    raw["max_uses"] = json!(t.max_uses.min(10_000));
                }
                dp.insert(dp_path("villager_trade", &tr.id), raw);
            }
            None => {
                if !valid_id(&t.wants) || !valid_id(&t.gives) {
                    return Err("Новая сделка: выбери, что житель хочет и что даёт.".into());
                }
                let prof = path_of(&t.profession).to_string();
                if prof.is_empty() || !prof.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
                    return Err("Новая сделка: выбери профессию.".into());
                }
                let level = t.level.clamp(1, 5);
                let id = format!("{NS}:{prof}/{level}/trade_{n}");
                dp.insert(
                    dp_path("villager_trade", &id),
                    json!({
                        "wants": { "id": t.wants, "count": t.wants_count.clamp(1, 64) },
                        "gives": { "id": t.gives, "count": t.gives_count.clamp(1, 64) },
                        "max_uses": if t.max_uses == 0 { 12 } else { t.max_uses.min(10_000) },
                        "reputation_discount": 0.05,
                        "xp": 2,
                    }),
                );
                let tag = tag_of(&t.profession, level);
                tag_lists.entry(tag.clone()).or_insert_with(|| pack.trade_tags.get(&tag).cloned().unwrap_or_default()).push(id);
            }
        }
    }
    for (tag, list) in tag_lists {
        dp.insert(format!("data/{}/tags/villager_trade/{}.json", namespace(&tag), path_of(&tag)), json!({ "replace": true, "values": list }));
    }
    Ok(())
}

// ------------------------------------------------------------------------------------------- предпросмотр

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// recipe | remove | unify | loot | ore | spawn | trade
    pub area: String,
    pub id: String,
    pub title: String,
    pub was: String,
    pub now: String,
    /// С какой версии Minecraft работает
    pub works: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

fn pct(x: f32) -> String {
    if x >= 0.995 {
        "100 %".into()
    } else if x < 0.01 && x > 0.0 {
        "<1 %".into()
    } else {
        format!("{} %", (x * 100.0).round() as i64)
    }
}

fn freq(x: f32) -> String {
    if x >= 1.0 {
        format!("~{} на чанк", (x * 10.0).round() / 10.0)
    } else if x > 0.0 {
        format!("раз в {} чанков", (1.0 / x).round() as i64)
    } else {
        "выключена".into()
    }
}

/// Список изменений «было → стало» для корзины и предпросмотра.
pub fn preview(pack: &Pack, spec: &Spec) -> Vec<Change> {
    let mut out = Vec::new();
    for r in &spec.recipes {
        out.push(Change {
            area: "recipe".into(),
            id: format!("{NS}:{}", r.name),
            title: format!("{} ×{}", pack.name(&r.result), r.count.max(1)),
            was: r.replaces.as_ref().map(|x| format!("заменяет {x}")).unwrap_or_else(|| "—".into()),
            now: "новый рецепт".into(),
            works: "1.13+".into(),
            icon: Some(r.result.clone()),
        });
    }
    for id in &spec.removed {
        let r = pack.recipe(id);
        out.push(Change {
            area: "remove".into(),
            id: id.clone(),
            title: r.and_then(|r| r.outputs.first()).map(|o| pack.name(&o.item)).unwrap_or_else(|| id.clone()),
            was: r.map(|r| r.source.clone()).unwrap_or_default(),
            now: "убран".into(),
            works: "1.13+".into(),
            icon: r.and_then(|r| r.outputs.first()).map(|o| o.item.clone()),
        });
    }
    for u in &spec.unify {
        let main = u.main.values().next().cloned().unwrap_or_default();
        out.push(Change {
            area: "unify".into(),
            id: u.material.clone(),
            title: format!("{}: главный — {}", names::material(&u.material), namespace(&main)),
            was: format!("{} предм.", u.others.len() + u.main.len()),
            now: format!("всё ведёт к {}", pack.name(&main)),
            works: "1.13+".into(),
            icon: Some(main),
        });
    }
    for e in &spec.loot {
        let Some(l) = pack.loot.iter().find(|l| l.id == e.table) else { continue };
        let Some(raw) = l.src.as_ref().and_then(|s| read_json_entry(pack, s)) else { continue };
        let Ok(new) = patch_loot(&raw, e) else { continue };
        let before = loot_view(&raw, pack);
        let after = loot_view(&new, pack);
        let items: BTreeSet<&String> = before.drops.iter().chain(&after.drops).map(|d| &d.item).collect();
        for item in items {
            let a = before.drops.iter().find(|d| &d.item == item);
            let b = after.drops.iter().find(|d| &d.item == item);
            if a == b {
                continue;
            }
            let txt = |d: Option<&Drop>| d.map(|d| format!("{} · {}–{}", pct(d.chance), d.min, d.max)).unwrap_or_else(|| "нет".into());
            out.push(Change { area: "loot".into(), id: l.id.clone(), title: format!("{}: {}", names::loot(pack, &l.id, ""), pack.name(item)), was: txt(a), now: txt(b), works: "1.13+".into(), icon: Some(item.clone()) });
        }
    }
    for e in &spec.ores {
        let Some(o) = pack.ores.iter().find(|o| o.id == e.feature) else { continue };
        let Some((placed, _)) = patch_ore(pack, o, e) else { continue };
        let hb = [o.min_y.min(-64), o.max_y.max(319)];
        let now = if e.off {
            "выключена".to_string()
        } else {
            match placement(&placed, hb) {
                Some(p) => format!("{}, Y {}…{}", freq(p.per_chunk), p.y[0], p.y[1]),
                None => "—".into(),
            }
        };
        out.push(Change {
            area: "ore".into(),
            id: o.id.clone(),
            title: names::feature(pack, &o.id, &o.blocks),
            was: format!("{}, Y {}…{}", freq(o.per_chunk), o.min_y, o.max_y),
            now: match e.size {
                Some(s) if !e.off => format!("{now}, жила {s}"),
                _ => now,
            },
            works: "1.18+, новые чанки".into(),
            icon: o.blocks.first().cloned(),
        });
    }
    for e in &spec.spawns {
        let Some(s) = pack.spawns.iter().find(|s| s.entity == e.entity) else { continue };
        let w = |a: u32, b: u32| if a == b { a.to_string() } else { format!("{a}–{b}") };
        out.push(Change {
            area: "spawn".into(),
            id: s.entity.clone(),
            title: names::entity(pack, &s.entity),
            was: format!("вес {}, группа {}", w(s.weight_min, s.weight_max), w(s.group_min, s.group_max)),
            now: if e.off {
                "не появляется".into()
            } else {
                format!(
                    "вес {}, группа {}",
                    e.weight.map(|x| x.to_string()).unwrap_or_else(|| w(s.weight_min, s.weight_max)),
                    w(e.min.unwrap_or(s.group_min), e.max.unwrap_or(s.group_max))
                )
            },
            works: "1.19+, новые чанки".into(),
            icon: None,
        });
    }
    for t in &spec.trades {
        let old = t.existing().and_then(|id| pack.trades.iter().find(|x| x.id == id));
        let desc = |w: &str, wc: u32, g: &str, gc: u32| format!("{wc} × {} → {gc} × {}", pack.name(w), pack.name(g));
        out.push(Change {
            area: "trade".into(),
            id: t.id.clone().unwrap_or_else(|| format!("{}/{}", t.profession, t.level)),
            title: format!("{}, уровень {}", pretty(&t.profession), old.map(|o| o.level).unwrap_or(t.level)),
            was: old.map(|o| desc(&o.wants.first().map(|w| w.0.clone()).unwrap_or_default(), o.wants.first().map(|w| w.1).unwrap_or(1), &o.gives.0, o.gives.1)).unwrap_or_else(|| "—".into()),
            now: if t.remove {
                "убрана".into()
            } else if let Some(o) = old {
                desc(
                    &o.wants.first().map(|w| w.0.clone()).unwrap_or_default(),
                    if t.wants_count > 0 { t.wants_count } else { o.wants.first().map(|w| w.1).unwrap_or(1) },
                    &o.gives.0,
                    if t.gives_count > 0 { t.gives_count } else { o.gives.1 },
                )
            } else {
                desc(&t.wants, t.wants_count.max(1), &t.gives, t.gives_count.max(1))
            },
            works: "26.1+".into(),
            icon: Some(old.map(|o| o.gives.0.clone()).unwrap_or_else(|| t.gives.clone())),
        });
    }
    out
}

// ------------------------------------------------------------------------------------------- Almost Unified

/// Ставит значение ключа верхнего уровня JSON-текста, не трогая остальное (порядок, отступы, другие ключи).
pub fn set_top_key(text: &str, key: &str, value: &Value) -> Option<String> {
    let bytes = text.as_bytes();
    let rendered = serde_json::to_string_pretty(value).ok()?.replace('\n', "\n  ");
    let (mut i, mut depth, mut in_str) = (0usize, 0i32, false);
    let needle = format!("\"{key}\"");
    let mut close = None;
    while i < bytes.len() {
        let c = bytes[i];
        if in_str {
            if c == b'\\' {
                i += 2;
                continue;
            }
            if c == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match c {
            b'"' => {
                if depth == 1 && text[i..].starts_with(&needle) {
                    // ключ верхнего уровня: значение после двоеточия до конца элемента
                    let mut j = i + needle.len();
                    while j < bytes.len() && bytes[j] != b':' {
                        j += 1;
                    }
                    let start = j + 1;
                    let end = value_end(bytes, start)?;
                    let lead = text[start..end].len() - text[start..end].trim_start().len();
                    return Some(format!("{}{}{}{}", &text[..start], &text[start..start + lead], rendered, &text[end..]));
                }
                in_str = true;
            }
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    // ключа нет: дописать перед закрывающей скобкой
    let close = close?;
    let body = text[..close].trim_end();
    let comma = if body.ends_with('{') { "" } else { "," };
    Some(format!("{body}{comma}\n  {}: {}\n{}", needle, rendered, &text[close..]))
}

fn value_end(b: &[u8], start: usize) -> Option<usize> {
    let (mut i, mut depth, mut in_str) = (start, 0i32, false);
    while i < b.len() {
        let c = b[i];
        if in_str {
            if c == b'\\' {
                i += 2;
                continue;
            }
            if c == b'"' {
                in_str = false;
            }
        } else {
            match c {
                b'"' => in_str = true,
                b'{' | b'[' => depth += 1,
                b'}' | b']' => {
                    if depth == 0 {
                        return Some(trim_back(b, start, i));
                    }
                    depth -= 1;
                }
                b',' if depth == 0 => return Some(trim_back(b, start, i)),
                _ => {}
            }
        }
        i += 1;
    }
    None
}

fn trim_back(b: &[u8], start: usize, mut end: usize) -> usize {
    while end > start && b[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    end
}
