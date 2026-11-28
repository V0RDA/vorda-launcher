//! Образ игрока из Мастерской → файлы VORDA Nexus в сборках (контракт Nexus: `config/vorda-wardrobe.json`,
//! `config/vorda-owned.json`; пишет только лаунчер, мод их читает и перечитывает раз в секунду).
//! Последняя версия хранится в `<profile>/wardrobe.json` и кладётся в сборку при каждом её запуске с Nexus.
use crate::runtime::Layout;
use crate::util::{self, Res};
use serde_json::{json, Map, Value};
use std::path::Path;

const STATE: &str = "wardrobe.json";
const WARDROBE_FILE: &str = "vorda-wardrobe.json";
const OWNED_FILE: &str = "vorda-owned.json";
/// VORDA Skin+ (решение сессий «Скины» и Nexus): отдельный файл, не внутри образа — у модов 1.0–1.4.2
/// `extended` — Map<String,String>, объект внутри ломал весь образ.
const SKINPLUS_FILE: &str = "vorda-skinplus.json";
const SKINPLUS_STATE: &str = "skinplus.json";
const SKINPLUS_LIMIT: usize = 1024;
const SKINPLUS_KEYS: &[&str] = &["v", "look", "body", "hair", "face", "expr", "acc", "colors"];
const SKINPLUS_COLORS: &[&str] = &["hair", "eyes", "accent", "skin"];
const WARDROBE_LIMIT: usize = 64 * 1024;
const MOVES_MAX: usize = 500;
/// Цвета ника VORDA+ — только из палитры мода.
const NICK_COLORS: &[&str] = &["patina", "copper", "amethyst", "frost", "gold", "rose", "mint", "white"];

fn token(s: &str) -> bool {
    (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.:".contains(&b))
}

/// Проверка и нормализация того, что прислал интерфейс. Образ — объект Мастерской как есть (до 64 КБ),
/// `owned` — строго по контракту: `{version:1, moves:[id…], plus?: true | {active, until?, nick?}}`.
pub fn validate(wardrobe: &Value, owned: &Value) -> Res<(Value, Value)> {
    if !wardrobe.is_object() || wardrobe.to_string().len() > WARDROBE_LIMIT {
        return Err("Образ Мастерской должен быть объектом до 64 КБ.".into());
    }
    let owned = owned.as_object().ok_or("Список купленного должен быть объектом.")?;
    if owned.get("version").and_then(Value::as_u64) != Some(1) {
        return Err("Неизвестная версия списка купленного.".into());
    }
    let moves = owned.get("moves").and_then(Value::as_array).ok_or("В списке купленного нет движений.")?;
    if moves.len() > MOVES_MAX {
        return Err("Слишком много движений.".into());
    }
    let mut clean_moves: Vec<&str> = Vec::new();
    for m in moves {
        let id = m.as_str().filter(|s| token(s)).ok_or("Неверный id движения.")?;
        if !clean_moves.contains(&id) {
            clean_moves.push(id);
        }
    }
    let mut out = Map::new();
    out.insert("version".into(), json!(1));
    out.insert("moves".into(), json!(clean_moves));
    match owned.get("plus") {
        None | Some(Value::Null) => {}
        Some(Value::Bool(b)) => {
            out.insert("plus".into(), json!(b));
        }
        Some(Value::Object(p)) => {
            let active = p.get("active").and_then(Value::as_bool).ok_or("VORDA+: нет поля active.")?;
            let mut plus = Map::new();
            plus.insert("active".into(), json!(active));
            if let Some(until) = p.get("until").filter(|v| !v.is_null()) {
                let until = until.as_str().filter(|u| util::ms_from_iso(u).is_some()).ok_or("VORDA+: неверная дата окончания.")?;
                plus.insert("until".into(), json!(until));
            }
            if let Some(nick) = p.get("nick").filter(|v| !v.is_null()) {
                let nick = nick.as_str().filter(|n| NICK_COLORS.contains(n)).ok_or("VORDA+: цвет ника не из палитры.")?;
                plus.insert("nick".into(), json!(nick));
            }
            out.insert("plus".into(), Value::Object(plus));
        }
        Some(_) => return Err("VORDA+: неверный формат.".into()),
    }
    Ok((wardrobe.clone(), Value::Object(out)))
}

/// Skin+ как в моде (SkinPlus.validIds): `v === 1`, только известные ключи, id — латиница, цифры и дефис,
/// `acc` — до 4 id, `colors` — `#rrggbb` по известным ключам, JSON не больше 1024 байт.
pub fn validate_skin_plus(value: &Value) -> Res<Value> {
    let map = value.as_object().ok_or("VORDA Skin+ должен быть объектом.")?;
    if value.to_string().len() > SKINPLUS_LIMIT {
        return Err("VORDA Skin+ больше 1 КБ.".into());
    }
    if let Some(key) = map.keys().find(|k| !SKINPLUS_KEYS.contains(&k.as_str())) {
        return Err(format!("VORDA Skin+: неизвестное поле «{}».", util::clean_text(key, 40)));
    }
    if map.get("v").and_then(Value::as_u64) != Some(1) || !map["v"].is_u64() {
        return Err("VORDA Skin+: неизвестная версия.".into());
    }
    // Как в моде: id — [a-z0-9-]{1,40}, expr — [a-z]{1,16}; body, как и прочее, необязателен.
    let id = |v: &Value| v.as_str().is_some_and(|s| (1..=40).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'));
    for key in ["look", "body", "hair", "face"] {
        if map.get(key).is_some_and(|v| !id(v)) {
            return Err(format!("VORDA Skin+: неверный id в «{key}»."));
        }
    }
    if map.get("expr").is_some_and(|v| !v.as_str().is_some_and(|s| (1..=16).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase()))) {
        return Err("VORDA Skin+: неверное выражение лица (expr).".into());
    }
    if let Some(acc) = map.get("acc") {
        let list = acc.as_array().filter(|a| a.len() <= 4).ok_or("VORDA Skin+: аксессуаров — список до 4.")?;
        if !list.iter().all(id) {
            return Err("VORDA Skin+: неверный id аксессуара.".into());
        }
    }
    if let Some(colors) = map.get("colors") {
        let colors = colors.as_object().ok_or("VORDA Skin+: цвета должны быть объектом.")?;
        for (key, color) in colors {
            let hex = color.as_str().is_some_and(|c| c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit()));
            if !SKINPLUS_COLORS.contains(&key.as_str()) || !hex {
                return Err("VORDA Skin+: цвет должен быть #rrggbb для hair, eyes, accent или skin.".into());
            }
        }
    }
    Ok(value.clone())
}

/// Образ без Skin+: объект внутри `extended` (или сверху) ломает моды 1.0–1.4.2.
fn without_skin_plus(wardrobe: &mut Value) {
    if let Some(map) = wardrobe.as_object_mut() {
        map.remove("skinPlus");
        if let Some(extended) = map.get_mut("extended").and_then(Value::as_object_mut) {
            extended.retain(|_, v| v.is_string());
        }
    }
}

/// Значение слота по умолчанию — что надеть вместо вещи, которой у игрока нет.
fn default_for(slot: &str) -> &'static str {
    match slot {
        "skin" => "explorer",
        "emote" => "Idle",
        _ => "none",
    }
}

/// Права игрока по сайту (аудит R2-6): `catalog` — ответ `GET /api/cosmetics` (`items[]`: slot, id, source, owned),
/// `plan` — `GET /api/hosting/plan` (`plus`: active, endsAt). Платные движения и вещи, которых у игрока нет,
/// из образа убираются; VORDA+ берётся только из ответа сайта (цвет ника — выбор игрока из палитры).
/// Вещи, которых нет в каталоге сайта (встроенные по умолчанию), остаются; неизвестные движения — убираются.
pub fn apply_rights(wardrobe: &Value, owned: &Value, catalog: &Value, plan: &Value) -> (Value, Value) {
    let mut allowed: std::collections::HashMap<(String, String), bool> = std::collections::HashMap::new();
    for item in catalog["items"].as_array().into_iter().flatten() {
        if let (Some(slot), Some(id)) = (item["slot"].as_str(), item["id"].as_str()) {
            allowed.insert((slot.to_string(), id.to_string()), item["owned"] == true || item["source"] == "free");
        }
    }
    let ok = |slot: &str, id: &str| allowed.get(&(slot.to_string(), id.to_string())).copied();
    // Образ: верхние слоты и extended.
    let mut look = wardrobe.clone();
    if let Some(map) = look.as_object_mut() {
        for (slot, value) in map.iter_mut() {
            if let Some(id) = value.as_str() {
                if ok(slot, id) == Some(false) {
                    *value = json!(default_for(slot));
                }
            }
        }
        if let Some(extended) = map.get_mut("extended").and_then(Value::as_object_mut) {
            // некупленный скин — скин аккаунта, а не «explorer» поверх него (29.11, мод 1.5.3 понимает «account»)
            if extended.get("skin").and_then(Value::as_str).is_some_and(|id| ok("skin", id) == Some(false)) {
                extended.insert("skin".into(), json!("account"));
            }
            extended.retain(|slot, value| value.as_str().is_none_or(|id| ok(slot, id) != Some(false)));
        }
    }
    // Купленные движения — только те, что сайт знает и что у игрока есть.
    let mut out = Map::new();
    out.insert("version".into(), json!(1));
    let moves: Vec<&str> = owned["moves"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|m| ok("emote", m) == Some(true)).collect();
    out.insert("moves".into(), json!(moves));
    let plus = &plan["plus"];
    if plus["active"] == true {
        let mut p = Map::new();
        p.insert("active".into(), json!(true));
        if let Some(until) = plus["endsAt"].as_str().filter(|u| util::ms_from_iso(u).is_some()) {
            p.insert("until".into(), json!(until));
        }
        if let Some(nick) = owned["plus"]["nick"].as_str().filter(|n| NICK_COLORS.contains(n)) {
            p.insert("nick".into(), json!(nick));
        }
        out.insert("plus".into(), Value::Object(p));
    }
    (look, Value::Object(out))
}

/// 29.11: один раз — прежний «explorer» по умолчанию → скин аккаунта (`extended.skin = "account"`; верхнее поле
/// остаётся «explorer» для модов до 1.5.3). Explorer стоял в каждом сохранённом образе, отличить выбранный нельзя,
/// а мод надевал его поверх скина Ely.by/Microsoft («пропадают скины»). Возвращает, поменялось ли что-то.
pub fn migrate_account_skin(state: &mut Value) -> bool {
    if state["accountSkin"] == true {
        return false;
    }
    if let Some(obj) = state.as_object_mut() {
        obj.insert("accountSkin".into(), json!(true));
    }
    match state["wardrobe"]["extended"].as_object_mut() {
        Some(ext) if ext.get("skin").and_then(Value::as_str).is_none_or(|s| s == "explorer") => {
            ext.insert("skin".into(), json!("account"));
            true
        }
        _ => true,
    }
}

/// Перепроверить сохранённый образ по сайту (при запуске сборки). Нет сети — образ как был.
/// 29.11: результат — отдельно (`applied`), выбор игрока (`wardrobe`) не трогаем. Раньше один неверный ответ
/// каталога (скин owned=false) навсегда переписывал выбранный скин в «explorer».
pub fn reverify_saved(profile: &Path, catalog: &Value, plan: &Value) {
    let path = profile.join(STATE);
    let Ok(Some(mut state)) = util::read_json::<Value>(&path, 256 * 1024) else { return };
    migrate_account_skin(&mut state);
    let (look, owned) = apply_rights(&state["wardrobe"], &state["owned"], catalog, plan);
    if let Ok((look, owned)) = validate(&look, &owned) {
        state["applied"] = json!({"wardrobe": look, "owned": owned, "at": util::iso_now()});
        let _ = util::write_json(&path, &state);
    }
}

/// Кладёт сохранённый образ в `config/` сборки. `false` — образа ещё нет.
pub fn write_to_pack(profile: &Path, dir: &Path) -> Res<bool> {
    let Some(mut state) = util::read_json::<Value>(&profile.join(STATE), 256 * 1024)? else { return Ok(false) };
    if migrate_account_skin(&mut state) {
        let _ = util::write_json(&profile.join(STATE), &state);
    }
    // проверенный сайтом образ этого запуска, если он есть; иначе — выбор игрока как есть
    let src = if state["applied"].is_object() { &state["applied"] } else { &state };
    let (wardrobe, owned) = validate(&src["wardrobe"], &src["owned"])?;
    let config = dir.join("config");
    if !util::real_dir(dir) {
        return Err("Папка сборки недоступна.".into());
    }
    std::fs::create_dir_all(&config).map_err(|_| "Папка config сборки недоступна.")?;
    if !util::real_dir(&config) {
        return Err("Папка config сборки ссылается на другое место.".into());
    }
    let mut wardrobe = wardrobe;
    without_skin_plus(&mut wardrobe);
    util::write_json(&config.join(WARDROBE_FILE), &wardrobe)?;
    util::write_json(&config.join(OWNED_FILE), &owned)?;
    // Skin+ — последний сохранённый (неверный или удалённый — файла в сборке нет).
    let skin_plus = util::read_json::<Value>(&profile.join(SKINPLUS_STATE), 4 * 1024).ok().flatten().and_then(|v| validate_skin_plus(&v).ok());
    match skin_plus {
        Some(value) => util::write_json(&config.join(SKINPLUS_FILE), &value)?,
        None => {
            let path = config.join(SKINPLUS_FILE);
            if std::fs::symlink_metadata(&path).is_ok() {
                std::fs::remove_file(&path).map_err(|_| "Не удалось убрать прежний VORDA Skin+ из сборки.")?;
            }
        }
    }
    Ok(true)
}

/// «Надеть»/покупка в Мастерской: сохранить образ и разложить его по всем сборкам, где стоит Nexus.
/// Возвращает, в сколько сборок записано.
/// `skin_plus`: объект VORDA Skin+ или `None` (null) — убрать его из всех сборок.
pub fn sync(layout: &Layout, profile: &Path, wardrobe: &Value, owned: &Value, skin_plus: Option<&Value>) -> Res<usize> {
    let (mut wardrobe, owned) = validate(wardrobe, owned)?;
    without_skin_plus(&mut wardrobe);
    let skin_plus = skin_plus.filter(|v| !v.is_null()).map(validate_skin_plus).transpose()?;
    std::fs::create_dir_all(profile).map_err(|e| e.to_string())?;
    // новый выбор игрока: прежняя проверка (`applied`) к нему не относится; перенос скина аккаунта уже не нужен
    util::write_json(&profile.join(STATE), &json!({"wardrobe": wardrobe, "owned": owned, "at": util::iso_now(), "accountSkin": true}))?;
    match &skin_plus {
        Some(value) => util::write_json(&profile.join(SKINPLUS_STATE), value)?,
        None => {
            let _ = std::fs::remove_file(profile.join(SKINPLUS_STATE));
        }
    }
    let mut written = 0;
    let Ok(entries) = std::fs::read_dir(layout.root.join("instances")) else { return Ok(0) };
    for entry in entries.filter_map(Result::ok) {
        let dir = entry.path();
        // Только настоящие папки сборок с установленным Nexus (не ссылки, не чужие папки).
        if !util::real_dir(&dir) || !crate::link::nexus::status(&dir, "", None).installed {
            continue;
        }
        if write_to_pack(profile, &dir).unwrap_or(false) {
            written += 1;
        }
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owned_follows_the_nexus_contract() {
        let w = json!({"hat": "street-cap"});
        let (_, owned) = validate(&w, &json!({"version": 1, "moves": ["palm-code", "palm-code"], "plus": {"active": true, "until": "2026-12-31T00:00:00Z", "nick": "patina"}})).unwrap();
        assert_eq!(owned, json!({"version": 1, "moves": ["palm-code"], "plus": {"active": true, "until": "2026-12-31T00:00:00Z", "nick": "patina"}}));
        assert_eq!(validate(&w, &json!({"version": 1, "moves": [], "plus": true})).unwrap().1["plus"], true);
        for bad in [
            json!({"version": 2, "moves": []}),
            json!({"version": 1}),
            json!({"version": 1, "moves": ["../x"]}),
            json!({"version": 1, "moves": [], "plus": {"active": true, "nick": "pink"}}),
            json!({"version": 1, "moves": [], "plus": {"active": true, "until": "завтра"}}),
            json!({"version": 1, "moves": [], "plus": "yes"}),
        ] {
            assert!(validate(&w, &bad).is_err(), "{bad}");
        }
        assert!(validate(&json!([1]), &json!({"version": 1, "moves": []})).is_err());
        assert!(validate(&json!({"x": "a".repeat(70_000)}), &json!({"version": 1, "moves": []})).is_err());
    }

    #[test]
    fn skin_plus_goes_to_its_own_file() {
        let good = json!({"v": 1, "look": "street", "body": "slim-2", "acc": ["glasses", "scarf-1"], "colors": {"hair": "#aa11ff", "eyes": "#000000"}});
        assert_eq!(validate_skin_plus(&good).unwrap(), good);
        assert!(validate_skin_plus(&json!({"v": 1})).is_ok());
        assert!(validate_skin_plus(&json!({"v": 1, "expr": "smile", "body": "a".repeat(40)})).is_ok());
        for bad in [
            json!({"v": 2, "body": "a"}),
            json!({"v": 1.0, "body": "a"}),
            json!({"v": 1, "hair": "HAIR"}),
            json!({"v": 1, "body": "a".repeat(41)}),
            json!({"v": 1, "expr": "smile-2"}),
            json!({"v": 1, "body": "a", "x": 1}),
            json!({"v": 1, "body": "../a"}),
            json!({"v": 1, "body": "a", "acc": ["a", "b", "c", "d", "e"]}),
            json!({"v": 1, "body": "a", "colors": {"hair": "red"}}),
            json!({"v": 1, "body": "a", "colors": {"nose": "#ffffff"}}),
            json!({"v": 1, "body": "a", "look": "a".repeat(1100)}),
            json!([1]),
        ] {
            assert!(validate_skin_plus(&bad).is_err(), "{bad}");
        }
        let root = std::env::temp_dir().join(format!("vorda-skinplus-{}", util::time_ms()));
        let (profile, pack) = (root.join("profile"), root.join("pack"));
        std::fs::create_dir_all(&pack).unwrap();
        let layout = Layout::new(&root);
        let look = json!({"hat": "cap", "skinPlus": {"v": 1}, "extended": {"wings": "w1", "skinPlus": {"v": 1}}});
        let owned = json!({"version": 1, "moves": []});
        assert!(sync(&layout, &profile, &look, &owned, Some(&json!({"v": 3}))).is_err());
        sync(&layout, &profile, &look, &owned, Some(&good)).unwrap();
        assert!(write_to_pack(&profile, &pack).unwrap());
        let read = |f: &str| util::read_json::<Value>(&pack.join("config").join(f), 64 * 1024).unwrap();
        assert_eq!(read(SKINPLUS_FILE), Some(good));
        assert_eq!(read(WARDROBE_FILE), Some(json!({"hat": "cap", "extended": {"wings": "w1"}})));
        sync(&layout, &profile, &look, &owned, None).unwrap();
        write_to_pack(&profile, &pack).unwrap();
        assert!(!pack.join("config").join(SKINPLUS_FILE).exists());
        let _ = std::fs::remove_dir_all(root);
    }

    /// Аудит R2-6: правка файлов/интерфейса не даёт платных движений, вещей витрины и VORDA+.
    #[test]
    fn site_rights_strip_what_the_player_does_not_own() {
        let catalog = json!({"items": [
            {"slot": "emote", "id": "palm-code", "source": "shop", "owned": true},
            {"slot": "emote", "id": "moonwalk", "source": "shop", "owned": false},
            {"slot": "cape", "id": "dragon", "source": "shop", "owned": false},
            {"slot": "hat", "id": "cap", "source": "free", "owned": false}
        ]});
        let look = json!({"version": 1, "skin": "explorer", "hat": "cap", "cape": "dragon", "emote": "moonwalk",
            "extended": {"cape": "dragon", "hat": "cap", "wings": "builtin"}});
        let owned = json!({"version": 1, "moves": ["palm-code", "moonwalk", "unknown"], "plus": {"active": true, "nick": "gold"}});
        // Без VORDA+ на сайте.
        let (l, o) = apply_rights(&look, &owned, &catalog, &json!({"plus": {"active": false}}));
        assert_eq!(l["cape"], "none");
        assert_eq!(l["emote"], "Idle");
        assert_eq!(l["hat"], "cap", "бесплатное остаётся");
        assert_eq!(l["extended"], json!({"hat": "cap", "wings": "builtin"}));
        assert_eq!(o, json!({"version": 1, "moves": ["palm-code"]}));
        // 29.11: некупленный скин в extended — скин аккаунта
        let (l2, _) = apply_rights(&json!({"version": 1, "skin": "explorer", "extended": {"skin": "dragon"}}), &owned, &json!({"items": [{"slot": "skin", "id": "dragon", "source": "shop", "owned": false}]}), &json!({}));
        assert_eq!(l2["extended"]["skin"], "account");
        // С VORDA+ — срок с сайта, цвет ника из палитры игрока.
        let (_, o) = apply_rights(&look, &owned, &catalog, &json!({"plus": {"active": true, "endsAt": "2026-12-31T00:00:00Z"}}));
        assert_eq!(o["plus"], json!({"active": true, "until": "2026-12-31T00:00:00Z", "nick": "gold"}));
    }

    #[test]
    fn reverify_keeps_the_choice_and_old_explorer_becomes_account_skin() {
        let tmp = tempfile::tempdir().unwrap();
        let profile = tmp.path().join("profile");
        let pack = tmp.path().join("pack");
        std::fs::create_dir_all(&profile).unwrap();
        std::fs::create_dir_all(&pack).unwrap();
        // образ старого лаунчера: explorer по умолчанию + купленный скин в другом слоте
        let state = json!({"wardrobe": {"version": 1, "skin": "explorer", "cape": "dragon", "extended": {"skin": "explorer", "cape": "dragon"}}, "owned": {"version": 1, "moves": []}});
        util::write_json(&profile.join(STATE), &state).unwrap();
        // каталог один раз ответил «плащ не куплен»
        let bad = json!({"items": [{"slot": "cape", "id": "dragon", "source": "shop", "owned": false}]});
        reverify_saved(&profile, &bad, &json!({}));
        let saved: Value = util::read_json(&profile.join(STATE), 256 * 1024).unwrap().unwrap();
        assert_eq!(saved["wardrobe"]["cape"], "dragon", "выбор игрока не переписан");
        assert_eq!(saved["wardrobe"]["extended"]["skin"], "account", "прежний explorer → скин аккаунта");
        assert_eq!(saved["applied"]["wardrobe"]["cape"], "none", "в игру этого запуска — проверенное");
        assert!(write_to_pack(&profile, &pack).unwrap());
        let written: Value = util::read_json(&pack.join("config").join(WARDROBE_FILE), 64 * 1024).unwrap().unwrap();
        assert_eq!((written["cape"].as_str(), written["extended"]["skin"].as_str()), (Some("none"), Some("account")));
        // каталог исправился — плащ снова в игре, без повторной покупки и без выбора заново
        let good = json!({"items": [{"slot": "cape", "id": "dragon", "source": "shop", "owned": true}]});
        reverify_saved(&profile, &good, &json!({}));
        assert!(write_to_pack(&profile, &pack).unwrap());
        let written: Value = util::read_json(&pack.join("config").join(WARDROBE_FILE), 64 * 1024).unwrap().unwrap();
        assert_eq!(written["cape"], "dragon");
        // выбранный потом «Искатель» больше не переносится
        let mut chosen = json!({"accountSkin": true, "wardrobe": {"extended": {"skin": "explorer"}}});
        assert!(!migrate_account_skin(&mut chosen));
        assert_eq!(chosen["wardrobe"]["extended"]["skin"], "explorer");
    }

    #[test]
    fn sync_writes_only_into_packs_with_nexus_and_launch_refreshes() {
        let tmp = tempfile::tempdir().unwrap();
        let layout = Layout::new(tmp.path());
        let profile = tmp.path().join("profile");
        let with = tmp.path().join("instances").join("with-nexus");
        let without = tmp.path().join("instances").join("plain");
        std::fs::create_dir_all(with.join("mods")).unwrap();
        std::fs::create_dir_all(without.join("mods")).unwrap();
        std::fs::write(with.join("mods").join("vorda-nexus.jar"), b"jar").unwrap();
        let owned = json!({"version": 1, "moves": ["palm-code"]});
        assert_eq!(sync(&layout, &profile, &json!({"hat": "cap"}), &owned, None).unwrap(), 1);
        assert_eq!(util::read_json::<Value>(&with.join("config").join(OWNED_FILE), 4096).unwrap().unwrap(), owned);
        assert!(!without.join("config").join(WARDROBE_FILE).exists());
        // При запуске сборки — последняя сохранённая версия.
        assert!(write_to_pack(&profile, &without).unwrap());
        assert_eq!(util::read_json::<Value>(&without.join("config").join(WARDROBE_FILE), 4096).unwrap().unwrap(), json!({"hat": "cap"}));
    }
}
