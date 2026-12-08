//! Тесты «Рецептов и баланса»: форматы модов (как AtlasTest гида), настоящие JAR ванили из кэша Loom (если есть),
//! конфликты, материалы, запись датапака/KubeJS и чтение записанного обратно.
use super::analyze::*;
use super::data::*;
use super::read::Reader;
use super::scan;
use super::write::*;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::PathBuf;

fn pack_of(mc: &str, files: &[(&str, &str)]) -> Pack {
    let mods: HashSet<String> = ["minecraft", "create", "mekanism", "thermal"].iter().map(|s| s.to_string()).collect();
    let mut r = Reader::new(mc, Some(mods));
    let root = r.add_root("test", "mod", PathBuf::new(), false);
    for (p, t) in files {
        if r.wants(p) {
            r.add(root, p, t);
        }
    }
    r.finish()
}

#[test]
fn mod_recipes_of_every_format() {
    let p = pack_of(
        "1.20.1",
        &[
            ("data/create/recipes/crushing/zinc_ore.json", r#"{"type":"create:crushing","ingredients":[{"item":"create:zinc_ore"}],"processingTime":250,"results":[{"item":"create:crushed_raw_zinc"},{"chance":0.75,"item":"create:experience_nugget"}]}"#),
            ("data/create/recipe/pressing/iron_ingot.json", r#"{"type":"create:pressing","ingredients":["minecraft:iron_ingot"],"results":[{"id":"create:iron_sheet"}]}"#),
            ("data/create/recipe/mixing/andesite_alloy.json", r#"{"type":"create:mixing","ingredients":[{"item":"minecraft:andesite"},{"tag":"c:nuggets/iron"},{"amount":250,"fluid":"minecraft:lava"}],"results":[{"count":2,"id":"create:andesite_alloy"}]}"#),
            ("data/mekanism/recipes/enriching/osmium.json", r#"{"type":"mekanism:enriching","input":{"amount":3,"ingredient":{"item":"mekanism:raw_osmium"}},"output":{"count":4,"item":"mekanism:dust_osmium"}}"#),
            ("data/create/recipes/compat/x.json", r#"{"type":"create:milling","conditions":[{"type":"forge:mod_loaded","modid":"ae2"}],"ingredients":[{"item":"ae2:x"}],"results":[{"item":"ae2:y"}]}"#),
            ("data/minecraft/recipes/glass.json", r#"{"type":"minecraft:smelting","ingredient":{"tag":"minecraft:smelts_to_glass"},"result":"minecraft:glass"}"#),
            ("data/minecraft/tags/items/smelts_to_glass.json", r#"{"values":["minecraft:sand","minecraft:red_sand"]}"#),
            ("data/c/tags/item/nuggets/iron.json", r#"{"values":["minecraft:iron_nugget"]}"#),
            ("data/thermal/recipes/press.json", r#"{"type":"minecraft:crafting_shaped","pattern":["AAA"," B "," B "],"key":{"A":{"item":"minecraft:copper_ingot"},"B":{"tag":"c:rods/wooden"}},"result":{"item":"thermal:copper_pickaxe"}}"#),
            ("data/x/recipes/cond.json", r#"{"type":"forge:conditional","recipes":[{"conditions":[{"type":"forge:mod_loaded","modid":"nope"}],"recipe":{"type":"minecraft:smelting","ingredient":{"item":"a:b"},"result":"a:c"}},{"conditions":[],"recipe":{"type":"minecraft:smelting","ingredient":{"item":"a:b"},"result":"a:d"}}]}"#),
        ],
    );
    let crush = p.recipe("create:crushing/zinc_ore").unwrap();
    assert_eq!(crush.station.as_deref(), Some("create:crushing_wheel"));
    assert!((crush.outputs[1].chance - 0.75).abs() < 1e-6);
    let mix = p.recipe("create:mixing/andesite_alloy").unwrap();
    assert_eq!(mix.outputs[0].count, 2);
    assert!(mix.inputs.iter().any(|i| i.fluid));
    assert_eq!(p.recipe("mekanism:enriching/osmium").unwrap().inputs[0].count, 3);
    assert_eq!(p.recipe("mekanism:enriching/osmium").unwrap().outputs[0].count, 4);
    assert!(p.recipe("create:compat/x").is_none(), "условие mod_loaded");
    assert_eq!(p.tag("#minecraft:smelts_to_glass"), BTreeSet::from(["minecraft:red_sand".to_string(), "minecraft:sand".to_string()]));
    assert_eq!(p.recipe("minecraft:glass").unwrap().group, "smelting");
    let press = p.recipe("thermal:press").unwrap();
    assert_eq!(press.group, "shaped");
    assert_eq!(press.pattern, vec!["AAA", " B ", " B "]);
    assert_eq!(press.key["B"].options, vec!["#c:rods/wooden"]);
    assert_eq!(p.recipe("x:cond").unwrap().outputs[0].item, "a:d", "forge:conditional — первый подходящий");
}

#[test]
fn legacy_1_12_recipes_from_assets() {
    let p = pack_of(
        "1.12.2",
        &[("assets/thermalfoundation/recipes/gear_copper.json", r#"{"type":"forge:ore_shaped","pattern":[" I ","IXI"," I "],"key":{"I":{"type":"forge:ore_dict","ore":"ingotCopper"},"X":{"item":"minecraft:iron_nugget"}},"result":{"item":"thermalfoundation:material","data":256}}"#)],
    );
    let r = p.recipe("thermalfoundation:gear_copper").unwrap();
    assert_eq!(r.group, "shaped");
    assert_eq!(r.key["I"].options, vec!["#ore:ingotCopper"]);
    assert!(!Fmt::of("1.12.2").datapacks);
}

const OSMIUM: &[(&str, &str)] = &[
    ("data/mekanism/loot_tables/blocks/osmium_ore.json", r#"{"type":"minecraft:block","pools":[{"rolls":1,"entries":[{"type":"minecraft:alternatives","children":[{"type":"minecraft:item","name":"mekanism:osmium_ore","conditions":[{"condition":"minecraft:match_tool"}]},{"type":"minecraft:item","name":"mekanism:raw_osmium"}]}]}]}"#),
    ("data/mekanism/worldgen/configured_feature/ore_osmium.json", r#"{"type":"minecraft:ore","config":{"size":9,"targets":[{"state":{"Name":"mekanism:osmium_ore"},"target":{"predicate_type":"minecraft:tag_match","tag":"minecraft:stone_ore_replaceables"}}]}}"#),
    ("data/mekanism/worldgen/placed_feature/ore_osmium.json", r#"{"feature":"mekanism:ore_osmium","placement":[{"type":"minecraft:count","count":{"type":"minecraft:uniform","value":{"min_inclusive":10,"max_inclusive":14}}},{"type":"minecraft:height_range","height":{"type":"minecraft:uniform","min_inclusive":{"absolute":-32},"max_inclusive":{"absolute":64}}}]}"#),
    ("data/mekanism/forge/biome_modifier/osmium.json", r##"{"type":"forge:add_features","biomes":"#minecraft:is_overworld","features":"mekanism:ore_osmium","step":"underground_ores"}"##),
    ("data/mekanism/forge/biome_modifier/spawn_robit.json", r##"{"type":"forge:add_spawns","biomes":"#minecraft:is_overworld","spawners":{"type":"minecraft:zombie","weight":40,"minCount":1,"maxCount":3}}"##),
    ("data/minecraft/tags/worldgen/biome/is_overworld.json", r#"{"values":["minecraft:plains","minecraft:forest"]}"#),
    ("data/minecraft/worldgen/biome/plains.json", r#"{"features":[[],["minecraft:ore_iron"]],"spawners":{"monster":[{"type":"minecraft:zombie","weight":95,"minCount":4,"maxCount":4},{"type":"minecraft:skeleton","weight":100,"minCount":4,"maxCount":4}],"creature":[]}}"#),
    ("data/minecraft/loot_tables/chests/simple_dungeon.json", r#"{"type":"minecraft:chest","pools":[{"rolls":{"min":1,"max":3},"entries":[{"type":"minecraft:item","name":"mekanism:raw_osmium","weight":1,"functions":[{"function":"minecraft:set_count","count":{"min":2,"max":5}}]},{"type":"minecraft:empty","weight":3}]}]}"#),
];

#[test]
fn loot_ores_and_spawns() {
    let p = pack_of("1.20.1", OSMIUM);
    let ore = p.ores.iter().find(|o| o.id == "mekanism:ore_osmium").unwrap();
    assert_eq!((ore.min_y, ore.max_y, ore.size), (-32, 64, 9));
    assert!((ore.per_chunk - 12.0).abs() < 0.01);
    assert_eq!(ore.dimension, "minecraft:overworld");
    assert_eq!(ore.biomes, 2);
    let chest = p.loot.iter().find(|l| l.id == "minecraft:chests/simple_dungeon").unwrap();
    assert_eq!(chest.kind, "chest");
    // 1–3 броска (в среднем 2) по 1/4: 1 − 0,75² ≈ 44 %
    assert!((chest.drops[0].chance - 0.4375).abs() < 1e-3, "{:?}", chest.drops);
    assert_eq!((chest.drops[0].min, chest.drops[0].max), (2, 5));
    let block = p.loot.iter().find(|l| l.id == "mekanism:blocks/osmium_ore").unwrap();
    assert_eq!(block.drops[0].item, "mekanism:raw_osmium", "обычная ветка, не шёлковое касание");
    let zombie = p.spawns.iter().find(|s| s.entity == "minecraft:zombie").unwrap();
    assert_eq!(zombie.rules.len(), 2, "биом + модификатор Forge");
    assert_eq!((zombie.weight_min, zombie.weight_max), (40, 95));
}

#[test]
fn conflicts_find_same_layouts() {
    let p = pack_of(
        "1.20.1",
        &[
            ("data/a/recipes/pick.json", r#"{"type":"minecraft:crafting_shaped","pattern":["CCC"," S "," S "],"key":{"C":{"item":"minecraft:copper_ingot"},"S":{"item":"minecraft:stick"}},"result":{"item":"a:copper_pickaxe"}}"#),
            // та же форма, тег палок содержит палку, плюс лишний пустой ряд
            ("data/b/recipes/pick.json", r#"{"type":"minecraft:crafting_shaped","pattern":["XXX"," R "," R "],"key":{"X":{"tag":"c:ingots/copper"},"R":{"tag":"c:rods/wooden"}},"result":{"item":"b:copper_pickaxe"}}"#),
            // тот же предмет — не конфликт
            ("data/c/recipes/pick.json", r#"{"type":"minecraft:crafting_shaped","pattern":["CCC"," S "," S "],"key":{"C":{"item":"minecraft:copper_ingot"},"S":{"item":"minecraft:stick"}},"result":{"item":"a:copper_pickaxe"}}"#),
            // зеркало
            ("data/a/recipes/axe.json", r#"{"type":"minecraft:crafting_shaped","pattern":["CC","CS"," S"],"key":{"C":{"item":"minecraft:copper_ingot"},"S":{"item":"minecraft:stick"}},"result":{"item":"a:copper_axe"}}"#),
            ("data/b/recipes/axe.json", r#"{"type":"minecraft:crafting_shaped","pattern":["CC","SC","S "],"key":{"C":{"item":"minecraft:copper_ingot"},"S":{"item":"minecraft:stick"}},"result":{"item":"b:copper_axe"}}"#),
            // бесформенные: 9 самородков
            ("data/a/recipes/ingot.json", r#"{"type":"minecraft:crafting_shapeless","ingredients":[{"tag":"c:nuggets/tin"},{"tag":"c:nuggets/tin"},{"tag":"c:nuggets/tin"}],"result":{"item":"a:tin_ingot"}}"#),
            ("data/b/recipes/ingot.json", r#"{"type":"minecraft:crafting_shapeless","ingredients":[{"item":"b:tin_nugget"},{"item":"b:tin_nugget"},{"item":"b:tin_nugget"}],"result":{"item":"b:tin_ingot"}}"#),
            // разное — не конфликт
            ("data/b/recipes/other.json", r#"{"type":"minecraft:crafting_shapeless","ingredients":[{"item":"b:tin_nugget"},{"item":"minecraft:stick"},{"item":"b:tin_nugget"}],"result":{"item":"b:thing"}}"#),
            ("data/c/tags/items/ingots/copper.json", r#"{"values":["minecraft:copper_ingot","b:copper_ingot"]}"#),
            ("data/c/tags/items/rods/wooden.json", r#"{"values":["minecraft:stick"]}"#),
            ("data/c/tags/items/nuggets/tin.json", r#"{"values":["a:tin_nugget","b:tin_nugget"]}"#),
        ],
    );
    let c = conflicts(&p, &[], &BTreeSet::new());
    let keys: Vec<&str> = c.iter().map(|c| c.key.as_str()).collect();
    assert!(keys.contains(&"a:pick+b:pick") || keys.contains(&"a:pick+b:pick+c:pick"), "{keys:?}");
    assert!(keys.contains(&"a:axe+b:axe"), "зеркало: {keys:?}");
    assert!(keys.contains(&"a:ingot+b:ingot"), "{keys:?}");
    assert!(!keys.iter().any(|k| k.contains("b:other")));
    // убрали один — конфликта нет
    let removed = BTreeSet::from(["b:axe".to_string()]);
    assert!(!conflicts(&p, &[], &removed).iter().any(|c| c.key.contains("axe")));
    // рецепт автора тоже проверяется
    let mine = spec_recipe(&NewRecipe { name: "axe".into(), kind: "shaped".into(), pattern: vec!["CC".into(), "CS".into(), " S".into()], key: BTreeMap::from([("C".into(), "minecraft:copper_ingot".into()), ("S".into(), "minecraft:stick".into())]), result: "minecraft:iron_axe".into(), count: 1, ..NewRecipe::default() });
    assert!(conflicts(&p, &[mine], &removed).iter().any(|c| c.recipes.contains(&"vorda_studio:axe".to_string())));
}

#[test]
fn same_materials_from_different_mods() {
    let p = pack_of(
        "1.20.1",
        &[
            ("data/forge/tags/items/ingots/tin.json", r#"{"values":["thermal:tin_ingot","mekanism:ingot_tin"]}"#),
            ("data/forge/tags/items/ingots/copper.json", r#"{"values":["minecraft:copper_ingot","thermal:copper_ingot"]}"#),
            ("data/c/tags/items/copper_ingots.json", r#"{"values":["create:copper_ingot_x"]}"#),
            ("data/forge/tags/items/ores/tin.json", r#"{"values":["thermal:tin_ore","mekanism:tin_ore"]}"#),
            ("data/forge/tags/items/ingots/iron.json", r#"{"values":["minecraft:iron_ingot"]}"#),
            ("data/thermal/recipes/tin_from_nuggets.json", r#"{"type":"minecraft:crafting_shapeless","ingredients":[{"item":"minecraft:stick"}],"result":{"item":"thermal:tin_ingot"}}"#),
            ("data/mekanism/worldgen/configured_feature/ore_tin.json", r#"{"type":"minecraft:ore","config":{"size":8,"targets":[{"state":{"Name":"mekanism:tin_ore"},"target":{}}]}}"#),
            ("data/mekanism/worldgen/placed_feature/ore_tin.json", r#"{"feature":"mekanism:ore_tin","placement":[{"type":"minecraft:count","count":8},{"type":"minecraft:height_range","height":{"type":"minecraft:uniform","min_inclusive":{"absolute":0},"max_inclusive":{"absolute":60}}}]}"#),
        ],
    );
    assert_eq!(tag_form("c:copper_ingots"), Some(("ingots", "copper".into())));
    assert_eq!(tag_form("c:raw_tin_ores"), Some(("raw_materials", "tin".into())));
    assert_eq!(tag_form("forge:ingots/tin"), Some(("ingots", "tin".into())));
    assert_eq!(tag_form("minecraft:logs"), None);
    let prio: Vec<String> = DEFAULT_PRIORITY.iter().map(|s| s.to_string()).collect();
    let m = materials(&p, &prio);
    let copper = m.iter().find(|m| m.name == "copper").unwrap();
    assert_eq!(copper.forms[0].main, "minecraft:copper_ingot");
    assert_eq!(copper.forms[0].items.len(), 3, "Forge и Fabric-теги одного материала вместе");
    let tin = m.iter().find(|m| m.name == "tin").unwrap();
    assert_eq!(tin.forms[0].main, "thermal:tin_ingot", "приоритет: thermal раньше mekanism");
    assert_eq!(tin.recipes, 0, "рецепт даёт главный предмет — менять нечего");
    assert_eq!(tin.ores, vec!["mekanism:ore_tin".to_string()], "руда не главного мода");
    assert!(m.iter().all(|m| m.name != "iron"), "один мод — не дубль");
}

fn ctx<'a>(p: &'a Pack, f: &'a Fmt, loader: &'a str, mode: Mode) -> Ctx<'a> {
    Ctx { pack: p, fmt: f, loader, mode, data_format: None, kubejs_legacy: false, almost_unified: false, has_create: true }
}

fn pickaxe() -> NewRecipe {
    NewRecipe {
        name: "copper_pickaxe".into(),
        kind: "shaped".into(),
        pattern: vec!["   ".into(), "CCC".into(), " S ".into()],
        key: BTreeMap::from([("C".into(), "minecraft:copper_ingot".into()), ("S".into(), "#c:rods/wooden".into())]),
        result: "minecraft:iron_pickaxe".into(),
        count: 1,
        ..NewRecipe::default()
    }
}

#[test]
fn recipe_json_follows_the_version() {
    let p = Pack::default();
    let f120 = Fmt::of("1.20.1");
    let f121 = Fmt::of("1.21.1");
    let f214 = Fmt::of("1.21.4");
    let r = pickaxe();
    let a = recipe_json(&r, &ctx(&p, &f120, "forge", Mode::Datapack)).unwrap();
    assert_eq!(a["pattern"], json!(["CCC", " S "]), "пустой ряд убран");
    assert_eq!(a["key"]["S"], json!({"tag": "c:rods/wooden"}));
    assert_eq!(a["result"], json!({"item": "minecraft:iron_pickaxe", "count": 1}));
    let b = recipe_json(&r, &ctx(&p, &f121, "neoforge", Mode::Datapack)).unwrap();
    assert_eq!(b["result"], json!({"id": "minecraft:iron_pickaxe", "count": 1}));
    assert_eq!(b["key"]["C"], json!({"item": "minecraft:copper_ingot"}));
    let c = recipe_json(&r, &ctx(&p, &f214, "fabric", Mode::Datapack)).unwrap();
    assert_eq!(c["key"]["S"], json!("#c:rods/wooden"));
    assert_eq!(c["key"]["C"], json!("minecraft:copper_ingot"));
    // печь 1.20.1: результат строкой, больше 1 — нельзя
    let mut smelt = NewRecipe { name: "s".into(), kind: "smelting".into(), ingredients: vec!["minecraft:rotten_flesh".into()], result: "minecraft:leather".into(), count: 1, experience: 0.1, ..NewRecipe::default() };
    let s = recipe_json(&smelt, &ctx(&p, &f120, "forge", Mode::Datapack)).unwrap();
    assert_eq!(s["result"], json!("minecraft:leather"));
    assert_eq!(s["cookingtime"], json!(200));
    smelt.count = 2;
    assert!(recipe_json(&smelt, &ctx(&p, &f120, "forge", Mode::Datapack)).is_err());
    assert_eq!(recipe_json(&smelt, &ctx(&p, &f121, "forge", Mode::Datapack)).unwrap()["result"]["count"], json!(2));
    // камнерез 1.20.1: count рядом
    let st = NewRecipe { name: "st".into(), kind: "stonecutting".into(), ingredients: vec!["minecraft:stone".into()], result: "minecraft:stone_bricks".into(), count: 2, ..NewRecipe::default() };
    assert_eq!(recipe_json(&st, &ctx(&p, &f120, "forge", Mode::Datapack)).unwrap()["count"], json!(2));
    // Create 0.5 / 6
    let cr = NewRecipe { name: "cr".into(), kind: "create:crushing".into(), ingredients: vec!["minecraft:gravel".into()], result: "minecraft:flint".into(), count: 1, ..NewRecipe::default() };
    let j = recipe_json(&cr, &ctx(&p, &f120, "forge", Mode::Datapack)).unwrap();
    assert_eq!(j["results"], json!([{"item": "minecraft:flint", "count": 1}]));
    assert_eq!(j["processingTime"], json!(150));
    assert!(recipe_json(&NewRecipe { kind: "mekanism:crushing".into(), ..cr.clone() }, &ctx(&p, &f120, "forge", Mode::Datapack)).is_err());
    // плохие данные — понятная ошибка, не файл
    let bad = NewRecipe { key: BTreeMap::from([("C".into(), "../../x".into())]), ..pickaxe() };
    assert!(recipe_json(&bad, &ctx(&p, &f120, "forge", Mode::Datapack)).is_err());
}

#[test]
fn removal_files_and_kubejs_script() {
    assert_eq!(removed_recipe("forge", &Fmt::of("1.20.1"))["conditions"][0]["type"], "forge:false");
    assert_eq!(removed_recipe("neoforge", &Fmt::of("1.21.1"))["neoforge:conditions"][0]["type"], "neoforge:false");
    assert!(removed_recipe("fabric", &Fmt::of("1.20.1")).get("fabric:load_conditions").is_some());
    // без загрузчика — валидная пустышка, а не несуществующий тип (с 26.3 он валит загрузку мира)
    let plain = removed_recipe("", &Fmt::of("26.3"));
    assert_eq!(plain["type"], "minecraft:crafting_shapeless");
    assert_eq!(plain["ingredients"], json!(["minecraft:barrier"]));
    assert_eq!(plain["result"], json!({"id": "minecraft:barrier", "count": 1}));
    assert_eq!(removed_recipe("", &Fmt::of("1.20.1"))["ingredients"], json!([{"item": "minecraft:barrier"}]));
    assert_eq!(plain["vorda_studio"], "removed");
    assert!(removed_recipe("", &Fmt::of("1.18.2")).get("category").is_none());
    let mut rd = Reader::new("1.21.11", None);
    let root = rd.add_root("dp", "datapack", PathBuf::from("dp"), false);
    rd.add(root, "data/minecraft/recipe/stick.json", &plain.to_string());
    assert!(rd.finish().recipe("minecraft:stick").is_none(), "Студия видит рецепт убранным");
    let p = pack_of("1.20.1", &[]);
    let f = Fmt::of("1.20.1");
    let spec = Spec { recipes: vec![pickaxe()], removed: vec!["thermal:tools/copper_pickaxe".into()], ..Spec::default() };
    let dp = build(&spec, &ctx(&p, &f, "forge", Mode::Datapack)).unwrap();
    assert!(dp.datapack.contains_key("data/vorda_studio/recipes/copper_pickaxe.json"));
    assert!(dp.datapack.contains_key("data/thermal/recipes/tools/copper_pickaxe.json"));
    let meta: Value = serde_json::from_slice(&dp.datapack["pack.mcmeta"]).unwrap();
    assert_eq!(meta["pack"]["pack_format"], 15);
    let kj = build(&spec, &ctx(&p, &f, "forge", Mode::Kubejs)).unwrap();
    let s = kj.script.unwrap();
    assert!(s.contains("ServerEvents.recipes(event => {"));
    assert!(s.contains(r#"event.remove({ id: "thermal:tools/copper_pickaxe" })"#));
    assert!(s.contains(r#".id("vorda_studio:copper_pickaxe")"#));
    assert!(kj.datapack.is_empty(), "только рецепты — датапак не нужен");
    // 1.21.11: min/max_format
    let f2 = Fmt::of("1.21.11");
    let m = f2.pack_mcmeta(Some((94, 1)), "x");
    assert_eq!(m["pack"]["min_format"], json!([94, 1]));
    // 1.12.2 — честный отказ
    assert!(build(&spec, &ctx(&p, &Fmt::of("1.12.2"), "forge", Mode::Datapack)).is_err());
}

#[test]
fn loot_edit_changes_chances() {
    let raw: Value = serde_json::from_str(OSMIUM[7].1).unwrap();
    let p = pack_of("1.20.1", OSMIUM);
    let e = LootEdit {
        table: "minecraft:chests/simple_dungeon".into(),
        entries: vec![LootEntryEdit { pool: 0, entry: 1, weight: Some(1.0), ..Default::default() }, LootEntryEdit { pool: 0, entry: 0, min: Some(1.0), max: Some(1.0), ..Default::default() }],
        add: vec![LootAdd { pool: 0, item: "minecraft:diamond".into(), weight: 1.0, min: 1, max: 2 }],
    };
    let new = patch_loot(&raw, &e).unwrap();
    let v = super::read::loot_view(&new, &p);
    // веса 1:1:1, 2 броска: 1 − (2/3)² ≈ 56 %
    let os = v.drops.iter().find(|d| d.item == "mekanism:raw_osmium").unwrap();
    assert!((os.chance - 0.5556).abs() < 1e-3, "{os:?}");
    assert_eq!((os.min, os.max), (1, 1));
    assert!(v.drops.iter().any(|d| d.item == "minecraft:diamond"));
    let removed = patch_loot(&raw, &LootEdit { entries: vec![LootEntryEdit { pool: 0, entry: 0, remove: true, ..Default::default() }], ..Default::default() }).unwrap();
    assert!(super::read::loot_view(&removed, &p).drops.is_empty());
}

#[test]
fn spawn_edits_in_biomes_and_modifiers() {
    let biome = json!({"spawners": {"monster": [{"type": "minecraft:zombie", "weight": 95, "minCount": 4, "maxCount": 4}, {"type": "minecraft:skeleton", "weight": 100, "minCount": 4, "maxCount": 4}]}});
    let e = SpawnEdit { entity: "minecraft:zombie".into(), weight: Some(10), min: Some(1), max: Some(2), off: false };
    let v = patch_spawns(biome.clone(), "minecraft:zombie", &e, "forge");
    assert_eq!(v["spawners"]["monster"][0]["weight"], 10);
    assert_eq!(v["spawners"]["monster"][0]["maxCount"], 2);
    assert_eq!(v["spawners"]["monster"][1]["weight"], 100, "другие мобы не тронуты");
    let off = SpawnEdit { off: true, ..e.clone() };
    assert_eq!(patch_spawns(biome, "minecraft:zombie", &off, "forge")["spawners"]["monster"].as_array().unwrap().len(), 1);
    // модификатор Forge с одним мобом — объект, а не список по группам
    let one = json!({"type": "forge:add_spawns", "biomes": "#minecraft:is_overworld", "spawners": {"type": "minecraft:zombie", "weight": 40, "minCount": 1, "maxCount": 3}});
    assert_eq!(patch_spawns(one.clone(), "minecraft:zombie", &e, "forge")["spawners"]["weight"], 10);
    assert_eq!(patch_spawns(one.clone(), "minecraft:zombie", &off, "forge"), json!({"type": "forge:none"}));
    assert_eq!(patch_spawns(one, "minecraft:zombie", &off, "neoforge"), json!({"type": "neoforge:none"}));
    // 26.3: мобы — атрибут биома, размер стаи — count (число или uniform)
    let new_biome = json!({"attributes": {"minecraft:gameplay/natural_mob_spawns": {"argument": {"spawn_costs": {}, "spawns_by_category": {"monster": [{"type": "minecraft:zombie", "count": 4, "weight": 95}]}}}}});
    let v = patch_spawns(new_biome, "minecraft:zombie", &e, "fabric");
    let z = &v["attributes"]["minecraft:gameplay/natural_mob_spawns"]["argument"]["spawns_by_category"]["monster"][0];
    assert_eq!(z["weight"], 10);
    assert_eq!(z["count"], json!({"type": "minecraft:uniform", "min_inclusive": 1, "max_inclusive": 2}));
    assert!(z.get("minCount").is_none(), "старых ключей в новом формате нет");
    assert_eq!(group_of(&json!({"count": {"type": "minecraft:uniform", "min_inclusive": 2, "max_inclusive": 6}})), (2, 6));
    assert_eq!(group_of(&json!({"minCount": 1, "maxCount": 3})), (1, 3));
}

#[test]
fn set_top_key_keeps_the_rest() {
    let text = "{\n  \"modPriorities\": [\n    \"minecraft\",\n    \"thermal\"\n  ],\n  \"priorityOverrides\": {},\n  \"hideJeiRei\": true\n}\n";
    let out = set_top_key(text, "priorityOverrides", &json!({"forge:ingots/tin": "mekanism"})).unwrap();
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["priorityOverrides"]["forge:ingots/tin"], "mekanism");
    assert_eq!(v["modPriorities"], json!(["minecraft", "thermal"]));
    assert!(out.starts_with("{\n  \"modPriorities\""), "порядок ключей не тронут: {out}");
    let added = set_top_key("{\n  \"a\": 1\n}", "b", &json!([1])).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&added).unwrap(), json!({"a": 1, "b": [1]}));
}

// ---------------------------------------------------------------------------------------------
// Настоящие JAR ванили из кэша Loom (как AtlasTest гида); нет кэша — тест молча проходит
// ---------------------------------------------------------------------------------------------

fn loom_jar(v: &str) -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    let p = PathBuf::from(home).join(".gradle/caches/fabric-loom").join(v).join("minecraft-client.jar");
    p.is_file().then_some(p)
}

fn vanilla(v: &str, extra: Option<&std::path::Path>) -> Option<Pack> {
    let jar = loom_jar(v)?;
    let mut r = Reader::new(v, Some(HashSet::from(["minecraft".to_string()])));
    let root = r.add_root("Minecraft", "vanilla", jar.clone(), true);
    scan::read_root(&mut r, root, &jar, true, &|_| false).unwrap();
    if let Some(dir) = extra {
        let root = r.add_root("vorda_studio", "datapack", dir.to_path_buf(), false);
        scan::read_root(&mut r, root, dir, false, &|_| false).unwrap();
    }
    Some(r.finish())
}

fn vanilla_checks(p: &Pack) {
    assert!(p.recipes.len() > 1000, "рецептов: {}", p.recipes.len());
    assert!(p.loot.len() > 900, "таблиц: {}", p.loot.len());
    let pick = p.recipe("minecraft:diamond_pickaxe").unwrap();
    assert_eq!(pick.group, "shaped");
    assert_eq!(pick.station.as_deref(), Some("minecraft:crafting_table"));
    let d = p.ores.iter().find(|o| o.blocks.contains(&"minecraft:diamond_ore".to_string()) && o.id == "minecraft:ore_diamond").unwrap();
    assert_eq!((d.min_y, d.max_y), (-64, 16), "{d:?}");
    assert!(p.english.get("minecraft:diamond_pickaxe").is_some_and(|n| n == "Diamond Pickaxe"));
    let icon = scan::icon(p, "minecraft:diamond_pickaxe").expect("иконка");
    assert!(icon.starts_with(b"\x89PNG"));
    assert!(scan::icon(p, "minecraft:stone").is_some(), "блок — гранью");
    assert!(p.spawns.iter().any(|s| s.entity == "minecraft:zombie" && s.biomes > 10));
    // ваниль конфликтов не имеет (кроме известных особых случаев не больше пары)
    let c = conflicts(p, &[], &BTreeSet::new());
    assert!(c.len() <= 3, "ваниль: {:?}", c.iter().map(|c| &c.key).collect::<Vec<_>>());
}

#[test]
fn vanilla_jars() {
    for v in ["1.20.1", "1.21.1", "1.21.11", "26.3"] {
        let Some(p) = vanilla(v, None) else { continue };
        vanilla_checks(&p);
        if v == "26.3" {
            let farmer: Vec<&Trade> = p.trades.iter().filter(|t| t.profession == "farmer" && t.level == 1).collect();
            assert!(farmer.len() >= 4, "сделки фермера: {}", farmer.len());
            assert!(farmer.iter().any(|t| t.gives.0 == "minecraft:emerald"));
        }
    }
}

/// Круг: правки → датапак на диске → чтение сборки вместе с ним: свой рецепт есть, убранного нет, лут и руда изменились.
#[test]
fn datapack_round_trip_on_vanilla() {
    for (v, loader) in [("1.20.1", "forge"), ("1.21.11", "fabric"), ("26.3", "neoforge")] {
        let Some(base) = vanilla(v, None) else { continue };
        let f = Fmt::of(v);
        let jar = loom_jar(v).unwrap();
        let spec = Spec {
            recipes: vec![pickaxe(), NewRecipe { name: "flesh".into(), kind: "smelting".into(), ingredients: vec!["minecraft:rotten_flesh".into()], result: "minecraft:leather".into(), count: 1, experience: 0.1, ..NewRecipe::default() }],
            removed: vec!["minecraft:diamond_pickaxe".into()],
            loot: vec![LootEdit { table: "minecraft:chests/simple_dungeon".into(), add: vec![LootAdd { pool: 0, item: "minecraft:diamond".into(), weight: 50.0, min: 1, max: 1 }], ..Default::default() }],
            ores: vec![OreEdit { feature: "minecraft:ore_diamond".into(), per_chunk: Some(14.0), min_y: Some(-60), max_y: Some(0), ..Default::default() }],
            spawns: vec![SpawnEdit { entity: "minecraft:zombie".into(), weight: Some(10), ..Default::default() }],
            ..Spec::default()
        };
        let c = Ctx { pack: &base, fmt: &f, loader, mode: Mode::Datapack, data_format: scan::client_data_format(&jar), kubejs_legacy: false, almost_unified: false, has_create: false };
        let out = build(&spec, &c).unwrap();
        let dir = tempfile::tempdir().unwrap();
        for (path, bytes) in &out.datapack {
            let p = dir.path().join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, bytes).unwrap();
        }
        let after = vanilla(v, Some(dir.path())).unwrap();
        assert!(after.recipe("vorda_studio:copper_pickaxe").is_some(), "{v}: свой рецепт");
        assert_eq!(after.recipe("vorda_studio:flesh").unwrap().outputs[0].item, "minecraft:leather");
        assert!(after.recipe("minecraft:diamond_pickaxe").is_none(), "{v}: убранный рецепт не читается");
        let dungeon = after.loot.iter().find(|l| l.id == "minecraft:chests/simple_dungeon").unwrap();
        let before = base.loot.iter().find(|l| l.id == "minecraft:chests/simple_dungeon").unwrap();
        let dia = |l: &Loot| l.drops.iter().find(|d| d.item == "minecraft:diamond").map(|d| d.chance).unwrap_or(0.0);
        assert!(dia(dungeon) > dia(before) + 0.1, "{v}: алмазов в подземелье больше");
        let ore = after.ores.iter().find(|o| o.id == "minecraft:ore_diamond").unwrap();
        assert_eq!((ore.min_y, ore.max_y), (-60, 0), "{v}");
        assert!(ore.per_chunk > 13.0 && ore.per_chunk < 15.0, "{v}: {}", ore.per_chunk);
        let z = after.spawns.iter().find(|s| s.entity == "minecraft:zombie").unwrap();
        assert_eq!((z.weight_min, z.weight_max), (10, 10), "{v}: зомби во всех биомах");
        let meta: Value = serde_json::from_slice(&out.datapack["pack.mcmeta"]).unwrap();
        assert_eq!(meta["pack"]["pack_format"].as_u64().unwrap() as u32, scan::client_data_format(&jar).unwrap().0);
        // предпросмотр «было → стало»
        let ch = preview(&base, &spec);
        assert!(ch.iter().any(|c| c.area == "loot" && c.was == "нет"), "{v}: {ch:?}");
        assert!(ch.iter().any(|c| c.area == "ore" && c.now.contains("-60…0")), "{v}: {ch:?}");
    }
}

#[test]
fn trades_on_26() {
    let Some(p) = vanilla("26.3", None) else { return };
    let f = Fmt::of("26.3");
    let first = p.trades.iter().find(|t| t.profession == "farmer" && t.level == 1 && !t.complex).unwrap();
    let spec = Spec {
        trades: vec![
            TradeEdit { id: Some(first.id.clone()), wants_count: 1, ..Default::default() },
            TradeEdit { id: Some("new/k1".into()), profession: "farmer".into(), level: 1, wants: "minecraft:dirt".into(), wants_count: 64, gives: "minecraft:diamond".into(), gives_count: 1, ..Default::default() },
        ],
        ..Spec::default()
    };
    let out = build(&spec, &ctx(&p, &f, "neoforge", Mode::Datapack)).unwrap();
    let tag: Value = serde_json::from_slice(&out.datapack["data/minecraft/tags/villager_trade/farmer/level_1.json"]).unwrap();
    assert!(tag["values"].as_array().unwrap().iter().any(|v| v == "vorda_studio:farmer/1/trade_1"));
    assert!(tag["values"].as_array().unwrap().len() > 3, "старые сделки остались");
    let edited: Value = serde_json::from_slice(&out.datapack[&format!("data/minecraft/villager_trade/{}.json", path_of(&first.id))]).unwrap();
    assert_eq!(edited["wants"]["count"], 1);
    assert!(build(&spec, &ctx(&p, &Fmt::of("1.21.1"), "neoforge", Mode::Datapack)).is_err(), "до 26.1 — честное «пока нет»");
}

/// Картинки: PNG туда и обратно, кубик блока 2N×2N с прозрачными углами.
#[test]
fn png_and_block_cube() {
    use super::img::*;
    let mut px = Vec::new();
    for i in 0..16 * 16 {
        px.extend_from_slice(&[(i % 16 * 16) as u8, 100, 200, 255]);
    }
    let tex = Img { w: 16, h: 16, px };
    let back = decode(&encode(&tex)).unwrap();
    assert_eq!(back, tex);
    let cube = cube(&tex, &tex, &tex, None);
    assert_eq!((cube.w, cube.h), (32, 32));
    assert_eq!(cube.get(0, 0)[3], 0, "угол прозрачный");
    assert_eq!(cube.get(16, 4)[3], 255, "верх закрашен");
    assert!(cube.get(4, 20)[2] < 200 && cube.get(28, 20)[2] < cube.get(4, 20)[2], "левая грань темнее верха, правая — ещё темнее");
    let strip = Img { w: 16, h: 64, px: vec![255; 16 * 64 * 4] }.first_frame();
    assert_eq!((strip.w, strip.h), (16, 16));
}

/// Иконки ванили: блок — кубиком, предмет — плоский; названия таблиц, руд, тегов — по-русски.
#[test]
fn vanilla_icons_and_russian_names() {
    use super::img::decode;
    use super::names;
    if let Some(p) = vanilla("1.20.1", None) {
        let planks = decode(&scan::icon(&p, "minecraft:oak_planks").unwrap()).unwrap();
        assert_eq!((planks.w, planks.h), (32, 32), "доски — кубик");
        let grass = decode(&scan::icon(&p, "minecraft:grass_block").unwrap()).unwrap();
        assert_eq!(grass.w, 32, "трава — кубик из слоёв");
        let wheat = decode(&scan::icon(&p, "minecraft:wheat").unwrap()).unwrap();
        assert_eq!((wheat.w, wheat.h), (16, 16), "пшеница — плоская");
        assert!(!p.items.contains("minecraft:generated"), "шаблон модели — не предмет");
        assert_eq!(names::loot(&p, "minecraft:chests/village/village_butcher", ""), "Деревня: дом мясника");
        assert_eq!(names::loot(&p, "minecraft:chests/bastion_hoglin_stable", ""), "Бастион: загон хоглинов");
        assert_eq!(names::loot(&p, "minecraft:gameplay/fishing/junk", ""), "Рыбалка: мусор");
        assert_eq!(names::loot(&p, "farmersdelight:chests/fd_end_city_treasure", "Farmer's Delight"), "Город Края · дополнение Farmer's Delight");
        assert!(names::loot(&p, "minecraft:entities/zombie", "").starts_with("Zombie") || names::loot(&p, "minecraft:entities/zombie", "").starts_with("Зомби"));
        assert_eq!(names::dimension(&p, "minecraft:the_nether"), "Незер");
        assert_eq!(names::tag(&p, "#minecraft:planks"), "Доски (тег)");
        let ore = p.ores.iter().find(|o| o.id == "minecraft:ore_diamond").unwrap();
        assert_eq!(ore.blocks[0], "minecraft:diamond_ore", "обычная руда раньше глубинносланцевой");
        assert!(names::feature(&p, "minecraft:ore_iron_upper", &["minecraft:iron_ore".into()]).ends_with("верхние жилы"));
    }
    assert_eq!(names::words("ancient_city_ice_box"), "Древний город ice box");
}

/// Код скрипта вне строковых литералов: имена и знаки. Литералы обязаны быть целыми строками JSON без U+2028/2029.
fn js_code_outside_strings(script: &str) -> Vec<String> {
    let mut code = Vec::new();
    for line in script.lines().filter(|l| !l.starts_with("//")) {
        let ch: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < ch.len() {
            let c = ch[i];
            if c == '"' {
                let start = i;
                i += 1;
                while i < ch.len() && ch[i] != '"' {
                    i += if ch[i] == '\\' { 2 } else { 1 };
                }
                assert!(i < ch.len(), "строка не закрыта: {line}");
                let lit: String = ch[start..=i].iter().collect();
                assert!(!lit.contains('\u{2028}') && !lit.contains('\u{2029}'), "U+2028/2029 без экранирования: {lit}");
                serde_json::from_str::<String>(&lit).unwrap_or_else(|e| panic!("не строка JSON {lit}: {e}"));
                i += 1;
            } else if c.is_ascii_alphabetic() || c == '_' || c == '$' {
                let s = i;
                while i < ch.len() && (ch[i].is_ascii_alphanumeric() || ch[i] == '_' || ch[i] == '$') {
                    i += 1;
                }
                code.push(ch[s..i].iter().collect());
            } else if c.is_ascii_digit() || c == '-' {
                i += 1;
                while i < ch.len() && (ch[i].is_ascii_digit() || ".eE+-".contains(ch[i])) {
                    i += 1;
                }
            } else {
                if !c.is_whitespace() {
                    code.push(c.to_string());
                }
                i += 1;
            }
        }
    }
    code
}

#[test]
fn kubejs_script_escapes_every_spec_string() {
    // сам литерал: обратно читается той же строкой, переводы строк и U+2028 — только escape
    for s in ["a\"b\\c","x\ny\r\tz", "\u{2028}\u{2029}", "</script><!--", "'); evil(); ('", "`${evil()}`", "*/ evil() /*"] {
        let l = js(s);
        assert_eq!(serde_json::from_str::<String>(&l).unwrap(), s);
        assert!(!l.contains('\n') && !l.contains('\u{2028}') && !l.contains('\u{2029}'), "{l}");
    }
    assert_eq!(js_json(&json!({"k": "a\u{2028}"})), r#"{"k":"a\u2028"}"#);

    let p = pack_of(
        "1.20.1",
        &[
            ("data/forge/tags/items/ingots/tin.json", r#"{"values":["thermal:tin_ingot","mekanism:ingot_tin"]}"#),
            ("data/thermal/recipes/tin_block.json", r#"{"type":"minecraft:crafting_shapeless","ingredients":[{"item":"mekanism:ingot_tin"}],"result":{"item":"minecraft:stone"}}"#),
        ],
    );
    let f = Fmt::of("1.20.1");
    let evil = "x:a\"}); java.lang.Runtime.getRuntime().exec(\"calc\"); ({\"";
    // буквы раскладки — что угодно: они идут в JSON рецепта, а он — через js_json
    let shaped = NewRecipe {
        name: "odd_keys".into(),
        kind: "shaped".into(),
        pattern: vec!["\"\u{2028}".into(), "\\`".into()],
        key: BTreeMap::from([("\"".into(), "minecraft:stick".into()), ("\u{2028}".into(), "minecraft:stick".into()), ("\\".into(), "minecraft:stick".into()), ("`".into(), "minecraft:stick".into())]),
        result: "minecraft:ladder".into(),
        count: 1,
        ..NewRecipe::default()
    };
    let spec = Spec {
        recipes: vec![shaped],
        removed: vec!["thermal:tools/copper_pickaxe".into(), evil.into(), "x:y\u{2028}z".into()],
        unify: vec![UnifyRule {
            material: "tin".into(),
            main: BTreeMap::from([("ingots".into(), "thermal:tin_ingot".into())]),
            others: vec!["mekanism:ingot_tin".into(), evil.into()],
            disable_ores: vec![evil.into()],
        }],
        ..Spec::default()
    };
    let s = build(&spec, &ctx(&p, &f, "forge", Mode::Kubejs)).unwrap().script.unwrap();
    assert!(s.contains(r#"event.replaceInput({}, "mekanism:ingot_tin", "thermal:tin_ingot")"#), "{s}");
    assert!(s.contains(r#"event.remove({ id: "thermal:tools/copper_pickaxe" })"#));
    assert!(s.contains(r#"\u2028"#), "буква раскладки U+2028 — экранирована: {s}");
    assert!(!s.contains("Runtime"), "битый id не попадает в скрипт вовсе: {s}");
    let allowed: BTreeSet<&str> = ["ServerEvents", "recipes", "event", "custom", "id", "remove", "replaceInput", "replaceOutput", "true", "false", "null", "(", ")", "{", "}", "[", "]", ":", ",", ".", "=", ">"].into();
    for t in js_code_outside_strings(&s) {
        assert!(allowed.contains(t.as_str()), "в скрипте код не от Студии: «{t}»\n{s}");
    }
    // главный предмет — тоже только настоящий id
    let bad_main = Spec { unify: vec![UnifyRule { material: "tin".into(), main: BTreeMap::from([("ingots".into(), evil.into())]), others: vec!["mekanism:ingot_tin".into()], disable_ores: vec![] }], ..Spec::default() };
    let s2 = build(&bad_main, &ctx(&p, &f, "forge", Mode::Kubejs)).unwrap().script.unwrap();
    assert!(!s2.contains("Runtime") && !s2.contains("replaceInput"), "{s2}");
    // результат не id — понятная ошибка, а не скрипт
    let bad_result = Spec { recipes: vec![NewRecipe { result: evil.into(), ..pickaxe() }], ..Spec::default() };
    assert!(build(&bad_result, &ctx(&p, &f, "forge", Mode::Kubejs)).is_err());
}

/// Пределы черновика: он же документ «Студии вдвоём» — ключи списков единственные, размер читается ядром.
#[test]
fn draft_check_bounds() {
    let ok = Spec { recipes: vec![pickaxe()], removed: vec!["a:b".into(), "a:b".into()], ..Spec::default() };
    assert_eq!(ok.check(), Ok(()), "повтор в removed безвреден");
    let dup = Spec { recipes: vec![pickaxe(), NewRecipe { name: " copper_pickaxe ".into(), ..pickaxe() }], ..Spec::default() };
    assert!(dup.check().unwrap_err().contains("copper_pickaxe"));
    let loot = Spec { loot: vec![LootEdit { table: "minecraft:blocks/stone".into(), ..Default::default() }; 2], ..Spec::default() };
    assert!(loot.check().is_err());
    let ores = Spec { ores: vec![OreEdit { feature: "x:ore".into(), ..Default::default() }; 2], ..Spec::default() };
    assert!(ores.check().is_err());
    let spawns = Spec { spawns: vec![SpawnEdit { entity: "minecraft:zombie".into(), ..Default::default() }; 2], ..Spec::default() };
    assert!(spawns.check().is_err());
    let unify = Spec { unify: vec![UnifyRule { material: "tin".into(), ..Default::default() }; 2], ..Spec::default() };
    assert!(unify.check().is_err());
    // новые сделки без id — сколько угодно; с ключом new/… — каждая один раз
    let fresh = Spec { trades: vec![TradeEdit::default(), TradeEdit::default()], ..Spec::default() };
    assert_eq!(fresh.check(), Ok(()));
    let keyed = Spec { trades: vec![TradeEdit { id: Some("new/a".into()), ..Default::default() }; 2], ..Spec::default() };
    assert!(keyed.check().is_err());
    assert_eq!(TradeEdit { id: Some("new/a".into()), ..Default::default() }.existing(), None);
    assert_eq!(TradeEdit { id: Some("minecraft:farmer/1/bread".into()), ..Default::default() }.existing(), Some("minecraft:farmer/1/bread"));
    assert!(Spec { target: "../x".into(), ..Spec::default() }.check().is_err());
    for t in ["", "auto", "worlds", "global", "kubejs"] {
        assert_eq!(Spec { target: t.into(), ..Spec::default() }.check(), Ok(()));
    }
    let big = Spec { removed: (0..200_000).map(|i| format!("somemod:recipes/very_long_recipe_name_{i}")).collect(), ..Spec::default() };
    assert!(big.check().unwrap_err().contains("МБ"));
}

// ------------------------------------------------------------------ Студия вдвоём: рецепты через ядро studio_duo
use crate::studio_duo::ops::{apply, inverse, ops_from_diff, Op, Outcome};
use crate::studio_duo::schema::Module;

fn duo_pick() -> NewRecipe {
    NewRecipe {
        name: "copper_pickaxe".into(),
        kind: "shaped".into(),
        pattern: vec!["CCC".into(), " S ".into(), " S ".into()],
        key: BTreeMap::from([("C".into(), "minecraft:copper_ingot".into()), ("S".into(), "minecraft:stick".into())]),
        result: "minecraft:iron_pickaxe".into(),
        count: 1,
        ..NewRecipe::default()
    }
}

fn duo_base() -> Spec {
    Spec {
        schema: 1,
        target: "kubejs".into(),
        recipes: vec![duo_pick()],
        removed: vec!["thermal:a".into()],
        loot: vec![LootEdit { table: "minecraft:blocks/stone".into(), ..Default::default() }],
        trades: vec![TradeEdit { id: Some("minecraft:farmer/1/bread".into()), wants_count: 3, ..Default::default() }],
        ..Spec::default()
    }
}

fn duo_v(s: &Spec) -> Value {
    serde_json::to_value(s).unwrap()
}
fn duo_spec(v: &Value) -> Spec {
    serde_json::from_value(v.clone()).unwrap()
}
fn duo_ops(before: &Spec, after: &Spec) -> Vec<Op> {
    let mut n = 0;
    ops_from_diff(Module::Recipes, "Misha", 1, &duo_v(before), &duo_v(after), || {
        n += 1;
        format!("g{n}")
    })
}
fn duo_applied(o: Outcome) -> (Vec<Op>, Value) {
    match o {
        Outcome::Applied(a, d) => (a, d),
        x => panic!("не применилось: {x:?}"),
    }
}

#[test]
fn recipes_through_duo_core() {
    let host0 = duo_base();
    // гость: меняет результат рецепта, добавляет новую сделку и свой рецепт
    let mut g = duo_base();
    g.recipes[0].count = 2;
    g.recipes.push(NewRecipe { name: "ladder_x".into(), result: "minecraft:ladder".into(), ..duo_pick() });
    g.trades.push(TradeEdit { id: Some("new/k1".into()), profession: "minecraft:farmer".into(), level: 1, wants: "minecraft:dirt".into(), wants_count: 8, gives: "minecraft:emerald".into(), gives_count: 1, ..Default::default() });
    let gops = duo_ops(&host0, &g);
    let paths: Vec<&str> = gops.iter().map(|o| o.path.as_str()).collect();
    assert_eq!(paths, ["recipes[copper_pickaxe].count", "recipes[ladder_x]", "trades[new/k1]"], "по элементам, не списком целиком");

    // хозяин тем временем правит добычу — другое место, без конфликта
    let mut h = duo_base();
    h.loot[0].add.push(LootAdd { item: "minecraft:flint".into(), weight: 1.0, ..Default::default() });
    let (done, doc) = duo_applied(apply(&duo_v(&h), &gops, false));
    assert_eq!(done.len(), 3);
    let merged = duo_spec(&doc);
    assert_eq!(merged.check(), Ok(()));
    assert_eq!(merged.loot[0].add.len(), 1, "правка хозяина осталась");
    assert_eq!(merged.recipes[0].count, 2);
    assert_eq!(merged.trades[1].existing(), None, "new/… — новая сделка");
    // из него строится скрипт
    let mut r = Reader::new("1.20.1", None);
    r.add_root("t", "mod", PathBuf::new(), false);
    let p = r.finish();
    let f = Fmt::of("1.20.1");
    let ctx = Ctx { pack: &p, fmt: &f, loader: "forge", mode: Mode::Kubejs, data_format: None, kubejs_legacy: false, almost_unified: false, has_create: false };
    assert!(build(&merged, &ctx).is_err(), "сделки в 1.20.1 — честный отказ");
    let s = build(&Spec { trades: vec![], ..merged.clone() }, &ctx).unwrap().script.unwrap();
    assert!(s.contains(r#".id("vorda_studio:ladder_x")"#), "{s}");

    // повтор того же пакета — «уже применено», не конфликт
    let (again, _) = duo_applied(apply(&doc, &gops, false));
    assert!(again.is_empty());

    // отмена: обратные правки в обратном порядке → документ хозяина до правок гостя
    let mut seq = 0;
    let undo: Vec<Op> = done
        .iter()
        .rev()
        .map(|o| {
            seq += 1;
            inverse(&Op { seq, ..o.clone() }, "Host", format!("u{seq}"), 2)
        })
        .collect();
    let (_, back) = duo_applied(apply(&doc, &undo, true));
    assert_eq!(duo_spec(&back), h, "отмена вернула всё, кроме правки хозяина");

    // конфликт: оба поменяли количество
    let mut h2 = duo_base();
    h2.recipes[0].count = 4;
    match apply(&duo_v(&h2), &gops, false) {
        Outcome::Conflicts(c) => {
            assert_eq!(c.len(), 1);
            assert_eq!(c[0].now, json!(4));
        }
        x => panic!("{x:?}"),
    }

    // гость не меняет «куда писать»
    let mut t = duo_base();
    t.target = "worlds".into();
    let top = duo_ops(&host0, &t);
    assert_eq!(top[0].path, "target");
    assert!(matches!(apply(&duo_v(&host0), &top, false), Outcome::Rejected(_)));
    assert!(matches!(apply(&duo_v(&host0), &top, true), Outcome::Applied(..)), "хозяин — может");

    // ключ пути и имя внутри расходятся → дубль имени; ядро применит, save_draft (Spec::check) откажет
    let forged = Op { k: "add".into(), path: "recipes[other]".into(), before: Value::Null, after: duo_v(&host0)["recipes"][0].clone(), ..gops[0].clone() };
    match apply(&duo_v(&host0), &[forged], false) {
        Outcome::Rejected(_) => {} // ядро сверяет ключ пути с ключом элемента
        Outcome::Applied(_, bad) => assert!(duo_spec(&bad).check().unwrap_err().contains("дважды"), "{bad}"),
        x => panic!("{x:?}"),
    }

    // removed — множество (`removed[id]`): двое убирают разные рецепты — оба убраны, без конфликта
    let (mut a, mut b) = (duo_base(), duo_base());
    a.removed.push("x:one".into());
    b.removed.push("x:two".into());
    let (_, after_a) = duo_applied(apply(&duo_v(&host0), &duo_ops(&host0, &a), true));
    let (_, both) = duo_applied(apply(&after_a, &duo_ops(&host0, &b), false));
    let removed = duo_spec(&both).removed;
    assert!(removed.contains(&"x:one".to_string()) && removed.contains(&"x:two".to_string()), "{removed:?}");

    // предел правки 256 КБ
    let mut huge = duo_base();
    huge.removed = (0..20_000).map(|i| format!("somemod:recipe_{i}")).collect();
    assert!(matches!(apply(&duo_v(&host0), &duo_ops(&host0, &huge), false), Outcome::Rejected(_)));
}

/// Иконки «как у Ice and Fire» (1.20.1): модели загрузчика Forge с `base`, яйцо призыва по шаблону без своей
/// текстуры, ступени с битой ссылкой на верх, HD-текстура 512×512. Всё — настоящий JAR во временной папке.
#[test]
fn icons_for_loader_models_eggs_stairs_and_hd() {
    use super::img::{decode, encode, Img};
    use std::io::Write;
    let png = |w: u32, h: u32, rgb: [u8; 3]| encode(&Img { w, h, px: (0..w * h).flat_map(|_| [rgb[0], rgb[1], rgb[2], 255]).collect() });
    let dir = tempfile::tempdir().unwrap();
    let jar = dir.path().join("iceandfire-2.1.13-1.20.1.jar");
    {
        let mut z = zip::ZipWriter::new(std::fs::File::create(&jar).unwrap());
        let opt = zip::write::SimpleFileOptions::default();
        let mut put = |name: &str, bytes: &[u8]| {
            z.start_file(name, opt).unwrap();
            z.write_all(bytes).unwrap();
        };
        // ванильные шаблоны (в сборке они из клиента игры)
        put("assets/minecraft/models/item/generated.json", br#"{"parent":"builtin/generated"}"#);
        put("assets/minecraft/models/item/handheld.json", br#"{"parent":"item/generated"}"#);
        put("assets/minecraft/models/item/template_spawn_egg.json", br#"{"parent":"item/generated","textures":{"layer0":"item/spawn_egg","layer1":"item/spawn_egg_overlay"}}"#);
        put("assets/minecraft/textures/item/spawn_egg.png", &png(16, 16, [255, 255, 255]));
        // пятна — только в правом нижнем углу
        put("assets/minecraft/textures/item/spawn_egg_overlay.png", &encode(&Img { w: 16, h: 16, px: (0..256u32).flat_map(|i| [255, 255, 255, if i % 16 >= 12 && i / 16 >= 12 { 255 } else { 0 }]).collect() }));
        put(
            "assets/minecraft/models/block/stairs.json",
            br##"{"textures":{"particle":"#side"},"elements":[{"from":[0,0,0],"to":[16,8,16],"faces":{"up":{"texture":"#top"},"north":{"texture":"#side"},"east":{"texture":"#side"}}},{"from":[8,8,0],"to":[16,16,16],"faces":{"up":{"texture":"#top"},"north":{"texture":"#side"},"east":{"texture":"#side"}}}]}"##,
        );
        // мод
        put(
            "assets/iceandfire/models/item/dragonsteel_fire_pickaxe.json",
            br#"{"loader":"forge:separate_transforms","gui_light":"front","base":{"parent":"minecraft:item/handheld","textures":{"layer0":"iceandfire:item/dragonsteel_fire_pickaxe"}},"perspectives":{"firstperson_righthand":{"parent":"iceandfire:item/dragonsteel_fire_pickaxe_3d"}}}"#,
        );
        put("assets/iceandfire/textures/item/dragonsteel_fire_pickaxe.png", &png(16, 16, [200, 60, 30]));
        put("assets/iceandfire/models/item/spawn_egg_fire_dragon.json", br#"{"parent":"minecraft:item/template_spawn_egg"}"#);
        put("assets/iceandfire/models/item/dragon_bone_block_stairs.json", br#"{"parent":"iceandfire:block/dragon_bone_block_stairs"}"#);
        put("assets/iceandfire/models/block/dragon_bone_block_stairs.json", br#"{"parent":"minecraft:block/stairs","textures":{"bottom":"iceandfire:block/nope","top":"iceandfire:block/dragon_bone_block","side":"iceandfire:block/nope_side"}}"#);
        put("assets/iceandfire/textures/block/dragon_bone_block.png", &png(16, 16, [230, 220, 190]));
        put("assets/iceandfire/models/item/dragonsteel_ice_ingot.json", br#"{"parent":"item/generated","textures":{"layer0":"iceandfire:item/dragonsteel_ice_ingot"}}"#);
        put("assets/iceandfire/textures/item/dragonsteel_ice_ingot.png", &png(512, 512, [120, 180, 255]));
        z.finish().unwrap();
    }
    let mut r = Reader::new("1.20.1", None);
    let root = r.add_root("Ice and Fire", "mod", jar.clone(), true);
    scan::read_root(&mut r, root, &jar, true, &|_| false).unwrap();
    let p = r.finish();
    let icon = |id: &str| scan::icon(&p, id).and_then(|b| decode(&b)).unwrap_or_else(|| panic!("нет иконки {id}"));

    let pick = icon("iceandfire:dragonsteel_fire_pickaxe");
    assert_eq!((pick.w, pick.get(8, 8)), (16, [200, 60, 30, 255]), "модель загрузчика: текстура из base");

    let egg = icon("iceandfire:spawn_egg_fire_dragon");
    let (a, b) = (egg.get(0, 0), egg.get(15, 15));
    assert!(a[0] == a[1] && a[1] == a[2] && a[0] > 100, "яйцо светло-серое: {a:?}");
    assert!(b[0] == b[1] && b[0] < 100, "пятна тёмно-серые: {b:?}");

    let stairs = icon("iceandfire:dragon_bone_block_stairs");
    assert_eq!(stairs.get(8, 8)[..3], [230, 220, 190], "боковой грани нет — следующая текстура модели");

    let hd = icon("iceandfire:dragonsteel_ice_ingot");
    assert!(hd.w <= 64 && hd.h <= 64, "HD-текстура ужата: {}×{}", hd.w, hd.h);
    assert_eq!(hd.get(1, 1)[..3], [120, 180, 255]);
}
