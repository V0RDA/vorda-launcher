//! «Характеристики»: оружие, броня, инструменты и магия модов — откуда известны числа и что можно поменять.
//! Источники (по честности): конфиги модов (`config/`, `defaultconfigs/`, `saves/*/serverconfig/`), ванильные
//! значения (они в коде игры, таблица ниже — 1.9–1.21), снимок пробного запуска (позже). Чего нет ни там,
//! ни там — «не удалось прочитать»: атрибуты модовых предметов живут в их классах, байткод не разбираем.
use super::cfgfile::{self, Entry, Kind, Val};
use super::data::Pack;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

/// Больше этого конфиг не читаем (бывают дампы на мегабайты)
const FILE_LIMIT: u64 = 1 << 20;
const FILES_MAX: usize = 3000;

/// Где лежит копия конфига: `config/x.toml`, `defaultconfigs/x.toml` (для новых миров), `saves/Мир/serverconfig/x.toml`
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    /// config | defaults | world
    pub scope: &'static str,
    /// Мир (для world)
    pub world: String,
    /// Путь от корня сборки
    pub rel: String,
}

/// Файл конфига со всеми копиями (одно имя в config, defaultconfigs и мирах — один «логический» файл)
#[derive(Clone, Debug)]
pub struct CfgFile {
    /// Путь от папки конфигов: `iceandfire-common.toml`, `ars_nouveau/glyph_fireball.toml`
    pub name: String,
    pub kind: Kind,
    pub places: Vec<Place>,
    /// Разобранное по местам (тот же порядок)
    pub entries: Vec<Vec<Entry>>,
}

fn walk(base: &Path, rel: &str, depth: usize, out: &mut Vec<String>) {
    let Ok(rd) = fs::read_dir(base.join(rel)) else { return };
    for e in rd.flatten() {
        if out.len() >= FILES_MAX {
            return;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let r = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
        let Ok(t) = e.file_type() else { continue };
        if t.is_dir() && depth > 0 {
            walk(base, &r, depth - 1, out);
        } else if t.is_file() && Kind::of(&name).is_some() {
            out.push(r);
        }
    }
}

/// Все конфиги сборки, сгруппированные по имени. Клиентские (`*-client.*`, `client/…`) — без них: на баланс не влияют.
pub fn configs(dir: &Path) -> Vec<CfgFile> {
    let mut roots: Vec<(Place, PathBuf)> = vec![
        (Place { scope: "config", world: String::new(), rel: "config".into() }, dir.join("config")),
        (Place { scope: "defaults", world: String::new(), rel: "defaultconfigs".into() }, dir.join("defaultconfigs")),
    ];
    if let Ok(rd) = fs::read_dir(dir.join("saves")) {
        let mut worlds: Vec<String> = rd.flatten().filter(|e| e.path().join("serverconfig").is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        worlds.sort();
        for w in worlds {
            roots.push((Place { scope: "world", rel: format!("saves/{w}/serverconfig"), world: w.clone() }, dir.join("saves").join(&w).join("serverconfig")));
        }
    }
    let mut files: BTreeMap<String, CfgFile> = BTreeMap::new();
    for (place, base) in roots {
        let mut list = Vec::new();
        walk(&base, "", 3, &mut list);
        for name in list {
            let low = name.to_ascii_lowercase();
            if low.contains("client") || low.starts_with("vorda_studio") {
                continue;
            }
            let Some(kind) = Kind::of(&name) else { continue };
            let p = base.join(&name);
            if fs::metadata(&p).map(|m| m.len() > FILE_LIMIT).unwrap_or(true) {
                continue;
            }
            let Ok(text) = fs::read_to_string(&p) else { continue };
            let entries: Vec<Entry> = cfgfile::parse(kind, &text).into_iter().filter(|e| matches!(e.value, Val::Num(_) | Val::Bool(_))).collect();
            if entries.is_empty() {
                continue;
            }
            let f = files.entry(name.clone()).or_insert_with(|| CfgFile { name: name.clone(), kind, places: Vec::new(), entries: Vec::new() });
            f.places.push(Place { rel: format!("{}/{name}", place.rel), ..place.clone() });
            f.entries.push(entries);
        }
    }
    files.into_values().collect()
}

fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase()
}

/// Чей конфиг: самый длинный id мода, с которого начинается имя файла или папки (`ironsspellbooks-server` → `irons_spellbooks`).
pub fn owner(name: &str, mods: &[(String, String)]) -> Option<String> {
    let head = norm(name.split(['/', '.']).next().unwrap_or(name));
    let first = norm(name.split('-').next().unwrap_or(name).split(['/', '.']).next().unwrap_or(name));
    mods.iter()
        .filter(|(id, _)| {
            let n = norm(id);
            n.len() >= 3 && (head.starts_with(&n) || first == n)
        })
        .max_by_key(|(id, _)| id.len())
        .map(|(id, _)| id.clone())
}

/// Что за параметр — по словам в ключе (`dragonsteelBaseDamage`, `ManaCostMultiplier`, `cooldown_in_seconds`).
pub fn stat_of(key: &str) -> &'static str {
    let last = key.rsplit('.').next().unwrap_or(key);
    // camelCase → слова
    let mut w = String::new();
    let mut prev_lower = false;
    for c in last.chars() {
        if c.is_ascii_uppercase() && prev_lower {
            w.push(' ');
        }
        prev_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
        w.push(if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { ' ' });
    }
    let has = |x: &str| w.split(' ').any(|t| t == x);
    let any = |xs: &[&str]| xs.iter().any(|x| has(x));
    if any(&["mana", "cost"]) {
        "mana"
    } else if any(&["cooldown", "cd", "recharge"]) {
        "cooldown"
    } else if has("attack") && has("speed") {
        "speed"
    } else if any(&["damage", "dmg", "attack"]) && !any(&["max", "durability"]) {
        "damage"
    } else if any(&["durability", "uses"]) || (has("max") && has("damage")) {
        "durability"
    } else if any(&["toughness"]) {
        "toughness"
    } else if any(&["armor", "armour", "protection", "defense", "defence"]) {
        "armor"
    } else if has("knockback") {
        "knockback"
    } else if any(&["health", "hp"]) {
        "health"
    } else if any(&["power", "strength", "multiplier", "modifier", "scale"]) {
        "power"
    } else if any(&["chance", "probability", "rate", "weight"]) {
        "chance"
    } else if any(&["range", "radius", "distance"]) {
        "range"
    } else if any(&["enchantability", "enchantment"]) {
        "enchant"
    } else {
        ""
    }
}

// ---------------------------------------------------------------------------------------------
// Предметы: группы и ванильные значения
// ---------------------------------------------------------------------------------------------

/// weapon | armor | tool | magic | "" (не наше)
pub fn group_of(pack: &Pack, id: &str, tagged: &HashMap<&str, &'static str>) -> &'static str {
    if let Some(g) = tagged.get(id) {
        return g;
    }
    let path = id.split(':').nth(1).unwrap_or(id);
    let ends = |xs: &[&str]| xs.iter().any(|x| path.ends_with(x) || path.contains(&format!("{x}_")));
    if ends(&["_helmet", "_chestplate", "_leggings", "_boots", "_hood", "_robe", "_tunic", "_greaves", "_shield", "shield"]) {
        "armor"
    } else if ends(&["_sword", "sword", "_bow", "crossbow", "trident", "_dagger", "_katana", "_spear", "_mace", "_scythe", "_halberd", "_glaive", "_rapier", "_longsword", "_greatsword", "_cutlass", "_sickle", "_lance"]) {
        "weapon"
    } else if ends(&["_pickaxe", "_shovel", "_hoe", "_axe", "_paxel", "_hammer", "_excavator", "_mattock"]) {
        "tool"
    } else if ends(&["_staff", "_wand", "spellbook", "_spell_book", "_scroll", "_tome", "_rod", "_amulet", "_ring", "_talisman"]) || path.starts_with("scroll") {
        "magic"
    } else {
        let _ = pack;
        ""
    }
}

/// Группа: вид предмета из снимка агента (класс в игре — точнее всего), иначе теги и имя.
pub fn group_with(pack: &Pack, id: &str, tagged: &HashMap<&str, &'static str>, hint: &dyn Fn(&str) -> &'static str) -> &'static str {
    match hint(id) {
        "" => group_of(pack, id, tagged),
        g => g,
    }
}

/// Предмет → группа по тегам сборки (теги главнее имени)
pub fn tag_groups(pack: &Pack) -> HashMap<&str, &'static str> {
    let mut out: HashMap<&str, &'static str> = HashMap::new();
    for (tag, items) in &pack.tags {
        let (ns, path) = tag.split_once(':').unwrap_or(("", tag));
        let g = match (ns, path) {
            (_, p) if p.starts_with("armors") || p.ends_with("_armor") || p == "trimmable_armor" => "armor",
            ("curios" | "trinkets" | "accessories", _) => "magic",
            (_, "swords" | "tools/swords" | "tools/bows" | "bows" | "tools/crossbows" | "tools/tridents" | "tools/melee_weapons" | "tools/ranged_weapons" | "tools/spears" | "melee_weapons" | "ranged_weapons" | "tools/maces" | "tools/shields" | "shields") => {
                if path.contains("shield") {
                    "armor"
                } else {
                    "weapon"
                }
            }
            (_, "pickaxes" | "axes" | "shovels" | "hoes" | "tools/pickaxes" | "tools/axes" | "tools/shovels" | "tools/hoes" | "tools/paxels" | "tools/hammers" | "mining_tool_tools") => "tool",
            _ => continue,
        };
        for i in items {
            // броня главнее оружия (щит), оружие главнее инструмента (топор)
            let rank = |g: &str| match g {
                "armor" => 3,
                "weapon" => 2,
                "tool" => 1,
                _ => 0,
            };
            let e = out.entry(i.as_str()).or_insert(g);
            if rank(g) > rank(*e) {
                *e = g;
            }
        }
    }
    out
}

/// Ванильные характеристики (в коде игры; одинаковы с 1.9 по 1.21): урон, скорость атаки, прочность, защита,
/// твёрдость, отбрасывание, скорость копания.
pub fn vanilla(id: &str) -> Vec<(&'static str, f64)> {
    let Some(p) = id.strip_prefix("minecraft:") else { return Vec::new() };
    // (материал, прочность, скорость копания)
    const TIERS: [(&str, f64, f64); 6] = [("wooden", 59.0, 2.0), ("stone", 131.0, 4.0), ("iron", 250.0, 6.0), ("golden", 32.0, 12.0), ("diamond", 1561.0, 8.0), ("netherite", 2031.0, 9.0)];
    for (i, (m, uses, mine)) in TIERS.iter().enumerate() {
        let Some(kind) = p.strip_prefix(m).and_then(|x| x.strip_prefix('_')) else { continue };
        let (dmg, spd) = match kind {
            "sword" => ([4.0, 5.0, 6.0, 4.0, 7.0, 8.0][i], 1.6),
            "axe" => ([7.0, 9.0, 9.0, 7.0, 9.0, 10.0][i], [0.8, 0.8, 0.9, 1.0, 1.0, 1.0][i]),
            "pickaxe" => ([2.0, 3.0, 4.0, 2.0, 5.0, 6.0][i], 1.2),
            "shovel" => ([2.5, 3.5, 4.5, 2.5, 5.5, 6.5][i], 1.0),
            "hoe" => (1.0, [1.0, 2.0, 3.0, 1.0, 4.0, 4.0][i]),
            _ => continue,
        };
        let mut v = vec![("damage", dmg), ("speed", spd), ("durability", *uses)];
        if kind != "sword" {
            v.push(("mining", *mine));
        }
        return v;
    }
    // (материал, защита шлем/нагрудник/поножи/ботинки, твёрдость, отбрасывание, множитель прочности)
    const ARMOR: [(&str, [f64; 4], f64, f64, f64); 6] = [
        ("leather", [1.0, 3.0, 2.0, 1.0], 0.0, 0.0, 5.0),
        ("chainmail", [2.0, 5.0, 4.0, 1.0], 0.0, 0.0, 15.0),
        ("iron", [2.0, 6.0, 5.0, 2.0], 0.0, 0.0, 15.0),
        ("golden", [2.0, 5.0, 3.0, 1.0], 0.0, 0.0, 7.0),
        ("diamond", [3.0, 8.0, 6.0, 3.0], 2.0, 0.0, 33.0),
        ("netherite", [3.0, 8.0, 6.0, 3.0], 3.0, 0.1, 37.0),
    ];
    const SLOTS: [(&str, f64); 4] = [("helmet", 11.0), ("chestplate", 16.0), ("leggings", 15.0), ("boots", 13.0)];
    for (m, prot, tough, kb, mult) in ARMOR {
        let Some(slot) = p.strip_prefix(m).and_then(|x| x.strip_prefix('_')) else { continue };
        let Some(s) = SLOTS.iter().position(|(n, _)| *n == slot) else { continue };
        let mut v = vec![("armor", prot[s]), ("toughness", tough), ("durability", SLOTS[s].1 * mult)];
        if kb > 0.0 {
            v.push(("knockback", kb));
        }
        return v;
    }
    match p {
        "turtle_helmet" => vec![("armor", 2.0), ("durability", 275.0)],
        "trident" => vec![("damage", 9.0), ("speed", 1.1), ("durability", 250.0)],
        "bow" => vec![("durability", 384.0)],
        "crossbow" => vec![("durability", 465.0)],
        "shield" => vec![("durability", 336.0)],
        "mace" => vec![("damage", 6.0), ("speed", 0.6), ("durability", 500.0)],
        _ => Vec::new(),
    }
}

/// Медиана по группе — «бьёт в N раз сильнее среднего по сборке»
fn median(mut v: Vec<f64>) -> Option<f64> {
    if v.len() < 3 {
        return None;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    Some(v[v.len() / 2])
}

/// Предметы мода (или всей сборки, `ns` пустой) по группам, с известными числами и сравнением с медианой группы.
pub fn items(pack: &Pack, ns: &str, known: &dyn Fn(&str) -> Vec<(String, f64, &'static str)>, hint: &dyn Fn(&str) -> &'static str) -> Vec<Value> {
    let tagged = tag_groups(pack);
    let all: Vec<(&str, &'static str)> = pack.items.iter().map(|i| (i.as_str(), group_with(pack, i, &tagged, hint))).filter(|(_, g)| !g.is_empty()).collect();
    // медианы по всей сборке: группа × параметр
    let mut pool: HashMap<(&str, String), Vec<f64>> = HashMap::new();
    let mut stats: HashMap<&str, Vec<(String, f64, &'static str)>> = HashMap::new();
    for &(id, g) in &all {
        let s = known(id);
        for (k, v, _) in &s {
            pool.entry((g, k.clone())).or_default().push(*v);
        }
        stats.insert(id, s);
    }
    let med: HashMap<(&str, String), f64> = pool.into_iter().filter_map(|(k, v)| median(v).map(|m| (k, m))).collect();
    let mut out = Vec::new();
    for (id, g) in all {
        if !ns.is_empty() && id.split(':').next() != Some(ns) {
            continue;
        }
        let s = stats.remove(id).unwrap_or_default();
        let vs: BTreeMap<String, f64> = s.iter().filter_map(|(k, v, _)| med.get(&(g, k.clone())).filter(|m| **m > 0.0).map(|m| (k.clone(), (v / m * 100.0).round() / 100.0))).collect();
        let src = s.first().map(|x| x.2).unwrap_or("");
        out.push(json!({
            "id": id,
            "group": g,
            "stats": s.iter().map(|(k, v, _)| (k.clone(), *v)).collect::<BTreeMap<String, f64>>(),
            "vs": vs,
            "src": src,
        }));
    }
    out
}

/// Строки конфигов мода (`owner == ns`) или без мода (`ns` = "-"): действующее значение — из мира, иначе config,
/// иначе defaultconfigs; если копии расходятся — видно где какое.
pub fn config_rows(files: &[CfgFile], mods: &[(String, String)], ns: &str) -> Vec<Value> {
    let mut out = Vec::new();
    for f in files {
        let who = owner(&f.name, mods).unwrap_or_else(|| "-".into());
        if !ns.is_empty() && who != ns {
            continue;
        }
        // главная копия: мир > config > defaults
        let main = f.places.iter().position(|p| p.scope == "world").or_else(|| f.places.iter().position(|p| p.scope == "config")).unwrap_or(0);
        for e in &f.entries[main] {
            let others: Vec<Value> = f
                .places
                .iter()
                .zip(&f.entries)
                .filter_map(|(p, es)| es.iter().find(|x| x.key == e.key).map(|x| json!({"scope": p.scope, "world": p.world, "rel": p.rel, "raw": x.raw})))
                .collect();
            let differs = others.iter().any(|o| o["raw"] != json!(e.raw));
            let value = match &e.value {
                Val::Num(n) => json!(n),
                Val::Bool(b) => json!(b),
                _ => continue,
            };
            out.push(json!({
                "mod": who,
                "file": f.name,
                "key": e.key,
                "value": value,
                "int": e.int,
                "range": e.range.map(|(a, b)| json!([finite(a), finite(b)])),
                "comment": e.comment,
                "stat": if matches!(e.value, Val::Num(_)) { stat_of(&e.key) } else { "" },
                "places": others,
                "differs": differs,
            }));
        }
    }
    out
}

fn finite(x: f64) -> Value {
    if x.is_finite() {
        json!(x)
    } else {
        Value::Null
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stat_words_and_owner() {
        assert_eq!(stat_of("dragonsteel.dragonsteelBaseDamage"), "damage");
        assert_eq!(stat_of("dragonsteelBaseDurability"), "durability");
        assert_eq!(stat_of("spells.fireball.ManaCostMultiplier"), "mana");
        assert_eq!(stat_of("CooldownInSeconds"), "cooldown");
        assert_eq!(stat_of("sword_attack_speed"), "speed");
        assert_eq!(stat_of("maxDamage"), "durability");
        assert_eq!(stat_of("armorToughness"), "toughness");
        assert_eq!(stat_of("enableRopeReeling"), "");
        let mods = vec![("irons_spellbooks".to_string(), "Iron's Spells".to_string()), ("iceandfire".into(), "Ice and Fire".into()), ("ars_nouveau".into(), "Ars".into()), ("fd".into(), "x".into())];
        assert_eq!(owner("ironsspellbooks-server.toml", &mods).as_deref(), Some("irons_spellbooks"));
        assert_eq!(owner("iceandfire-common.toml", &mods).as_deref(), Some("iceandfire"));
        assert_eq!(owner("ars_nouveau/glyph_fireball.toml", &mods).as_deref(), Some("ars_nouveau"));
        assert_eq!(owner("jade/plugins.json", &mods), None, "короткие id не ловят чужие файлы");
    }

    #[test]
    fn vanilla_table() {
        assert_eq!(vanilla("minecraft:diamond_sword"), vec![("damage", 7.0), ("speed", 1.6), ("durability", 1561.0)]);
        assert_eq!(vanilla("minecraft:iron_axe")[..2], [("damage", 9.0), ("speed", 0.9)]);
        assert_eq!(vanilla("minecraft:netherite_chestplate"), vec![("armor", 8.0), ("toughness", 3.0), ("durability", 592.0), ("knockback", 0.1)]);
        assert!(vanilla("minecraft:stick").is_empty());
        assert!(vanilla("mymod:diamond_sword").is_empty(), "модовые — не по ванильной таблице");
    }

    #[test]
    fn configs_in_all_places_and_rows() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path();
        let toml = "[dragonsteel]\n\t#Range: 0.0 ~ 1000.0\n\tdragonsteelBaseDamage = 25.0\n\tenableX = true\n\tname = \"x\"\n";
        for p in ["config", "defaultconfigs", "saves/Мир/serverconfig"] {
            fs::create_dir_all(d.join(p)).unwrap();
            fs::write(d.join(p).join("iceandfire-server.toml"), if p.starts_with("saves") { toml.replace("25.0", "30.0") } else { toml.to_string() }).unwrap();
        }
        fs::write(d.join("config/iceandfire-client.toml"), "a = 1\n").unwrap();
        fs::write(d.join("config/other.json5"), "{ // c\n speed: 1.5 }").unwrap();
        let files = configs(d);
        assert_eq!(files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["iceandfire-server.toml", "other.json5"], "клиентский — мимо");
        assert_eq!(files[0].places.iter().map(|p| p.scope).collect::<Vec<_>>(), ["config", "defaults", "world"]);
        let mods = vec![("iceandfire".to_string(), "Ice and Fire".to_string())];
        let rows = config_rows(&files, &mods, "iceandfire");
        assert_eq!(rows.len(), 2, "числа и флаги, без строк");
        assert_eq!(rows[0]["value"], json!(30.0), "действует копия мира");
        assert_eq!(rows[0]["differs"], json!(true));
        assert_eq!(rows[0]["stat"], json!("damage"));
        assert_eq!(rows[0]["range"], json!([0.0, 1000.0]));
        assert_eq!(config_rows(&files, &mods, "-").len(), 1);
    }
}
