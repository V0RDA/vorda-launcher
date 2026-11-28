//! Токен прав VORDA (vrt1) — подписанный сайтом список купленной косметики (docs/reports/security/rights-token.md,
//! находки R2-C4, R2-6, N-M1). Ядро берёт токен на сайте (`GET cosmetics/rights`), кладёт его в сборку для мода
//! (`.vorda/rights.json`) и само строит образ Мастерской только из подтверждённого подписью.
//! Правила проверки одинаковы для ядра, мода и сервера; эталон — `rights-token-reference.mjs`, общие векторы —
//! `rights-token-vectors.json` (тест ниже прогоняет все).
use crate::util::{self, Res};
use ed25519_dalek::{Signature, VerifyingKey};
use serde_json::{json, Value};
use std::path::Path;

/// Публичные ключи сайта: kid → raw 32 байта в base64url (раздел 4 схемы). `r2` создал владелец 21.11;
/// `r1` отозван и не вшивается нигде. Смена ключа: сначала выпуск с обоими, потом сайт подписывает новым.
pub const RIGHTS_KEYS: &[(&str, &str)] = &[("r2", "aQos5iseFNRAF_nCMY0QfUBBX7Dqq2D-8UCTOcnzv6s")];

const MAX_TOKEN: usize = 4096;
const SKEW_MS: i64 = 5 * 60_000;
const MAX_LIFETIME_MS: i64 = 24 * 3_600_000;
const MAX_IDS: usize = 256;
const MAX_UUIDS: usize = 8;
const PREFIX: &str = "vorda-rights-v1.";
const FILE: &str = "rights.json";

/// Подтверждённые права.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rights {
    pub items: Vec<String>,
    pub dances: Vec<String>,
    pub plus: bool,
    /// Срок VORDA+ из токена (мс), если активен.
    pub plus_until: Option<i64>,
}

fn b64u(text: &str) -> Option<Vec<u8>> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return None;
    }
    let value = |b: u8| -> u32 {
        match b {
            b'A'..=b'Z' => (b - b'A') as u32,
            b'a'..=b'z' => (b - b'a') as u32 + 26,
            b'0'..=b'9' => (b - b'0') as u32 + 52,
            b'-' => 62,
            _ => 63,
        }
    };
    let bytes = text.as_bytes();
    if bytes.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    for chunk in bytes.chunks(4) {
        let mut acc = 0u32;
        for (i, &b) in chunk.iter().enumerate() {
            acc |= value(b) << (18 - 6 * i);
        }
        let n = chunk.len() - 1;
        for i in 0..n {
            out.push((acc >> (16 - 8 * i)) as u8);
        }
    }
    Some(out)
}

fn valid_id(s: &str) -> bool {
    (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_:.-".contains(&b))
}

fn valid_uuid(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Целое число в пределах безопасного в JS (Number.isSafeInteger).
fn safe_int(v: &Value) -> Option<i64> {
    let n = v.as_i64()?;
    (n.unsigned_abs() < (1u64 << 53)).then_some(n)
}

/// Проверка токена по правилам раздела 2. `None` — «токена нет»: только бесплатное.
pub fn verify(token: &str, player_uuid: &str, now_ms: i64, keys: &[(&str, &str)]) -> Option<Rights> {
    // 1. Формат.
    if token.is_empty() || token.len() > MAX_TOKEN {
        return None;
    }
    let parts: Vec<&str> = token.split('.').collect();
    let [head, seg, sig] = parts.as_slice() else { return None };
    if *head != "vrt1" {
        return None;
    }
    // 2. Полезная нагрузка — JSON-объект, kid из вшитых ключей.
    let payload: Value = serde_json::from_slice(&b64u(seg)?).ok()?;
    let object = payload.as_object()?;
    let kid = object.get("kid")?.as_str()?;
    let raw = keys.iter().find(|(k, _)| *k == kid).map(|(_, v)| *v)?;
    let key = VerifyingKey::from_bytes(&<[u8; 32]>::try_from(b64u(raw)?.as_slice()).ok()?).ok()?;
    // 3. Подпись над ровно полученным сегментом с префиксом назначения.
    let sig = <[u8; 64]>::try_from(b64u(sig)?.as_slice()).ok()?;
    key.verify_strict(format!("{PREFIX}{seg}").as_bytes(), &Signature::from_bytes(&sig)).ok()?;
    // 4. Версия и владелец.
    if object.get("v").and_then(Value::as_i64) != Some(1) || object.get("v").and_then(Value::as_f64) != Some(1.0) {
        return None;
    }
    let sub = object.get("sub")?.as_str()?;
    if sub.is_empty() || sub.chars().count() > 80 {
        return None;
    }
    // 5. Срок.
    let iat = safe_int(object.get("iat")?)?;
    let exp = safe_int(object.get("exp")?)?;
    if exp <= iat || exp - iat > MAX_LIFETIME_MS || iat > now_ms + SKEW_MS || exp < now_ms - SKEW_MS {
        return None;
    }
    // 6. Списки.
    let uuids: Vec<&str> = object.get("uuids")?.as_array()?.iter().map(Value::as_str).collect::<Option<_>>()?;
    if uuids.is_empty() || uuids.len() > MAX_UUIDS || !uuids.iter().all(|u| valid_uuid(u)) {
        return None;
    }
    let list = |key: &str| -> Option<Vec<String>> {
        let a: Vec<&str> = object.get(key)?.as_array()?.iter().map(Value::as_str).collect::<Option<_>>()?;
        (a.len() <= MAX_IDS && a.iter().all(|x| valid_id(x))).then(|| a.iter().map(|s| s.to_string()).collect())
    };
    let items = list("items")?;
    let dances = list("dances")?;
    // 7. Игрок — из списка.
    let me = player_uuid.replace('-', "").to_ascii_lowercase();
    if !uuids.contains(&me.as_str()) {
        return None;
    }
    // 8. VORDA+.
    let plus = object.get("plus");
    let until = plus.and_then(|p| p.get("until")).and_then(safe_int);
    let plus_on = plus.and_then(|p| p.get("active")) == Some(&Value::Bool(true)) && until.is_some_and(|u| u > now_ms);
    Some(Rights { items, dances, plus: plus_on, plus_until: if plus_on { until } else { None } })
}

/// Записать токен атомарно (`{token}`) — для мода в сборке и для себя в профиле.
pub fn write(path_dir: &Path, token: &str) -> Res<()> {
    if token.is_empty() || token.len() > MAX_TOKEN || !token.bytes().all(|b| b.is_ascii_graphic()) {
        return Err("Сайт прислал неверный токен прав.".into());
    }
    std::fs::create_dir_all(path_dir).map_err(|_| "Папка недоступна.")?;
    util::write_json(&path_dir.join(FILE), &json!({"token": token}))
}

/// Последний сохранённый токен (профиль), если есть.
pub fn read(path_dir: &Path) -> Option<String> {
    util::read_json::<Value>(&path_dir.join(FILE), 16 * 1024).ok().flatten()?["token"].as_str().map(str::to_string)
}

/// Образ Мастерской только из подтверждённого (раздел 3, «Ядро»): вещь не из токена и не бесплатная —
/// «по умолчанию», движения — только из `dances`, VORDA+ — только из токена. `free` — бесплатные вещи каталога.
pub fn apply(wardrobe: &Value, owned: &Value, rights: Option<&Rights>, free: &[String]) -> (Value, Value) {
    let empty = Rights::default();
    let r = rights.unwrap_or(&empty);
    // «account» (29.11) — скин аккаунта Ely.by/Microsoft: не вещь, мод Nexus 1.5.3 его не заменяет
    let allowed = |id: &str| r.items.iter().any(|i| i == id) || free.iter().any(|f| f == id) || matches!(id, "none" | "explorer" | "Idle" | "custom" | "account");
    let mut look = wardrobe.clone();
    if let Some(map) = look.as_object_mut() {
        for (slot, value) in map.iter_mut() {
            if matches!(slot.as_str(), "version" | "model" | "customSkin" | "extended") {
                continue;
            }
            if let Some(id) = value.as_str() {
                if !allowed(id) {
                    *value = json!(match slot.as_str() {
                        "skin" => "explorer",
                        "emote" => "Idle",
                        _ => "none",
                    });
                }
            }
        }
        if let Some(extended) = map.get_mut("extended").and_then(Value::as_object_mut) {
            // скин, которого нет в правах, — не «explorer» поверх скина игрока, а скин его аккаунта (29.11)
            if extended.get("skin").and_then(Value::as_str).is_some_and(|id| !allowed(id)) {
                extended.insert("skin".into(), json!("account"));
            }
            extended.retain(|_, value| value.as_str().is_none_or(allowed));
        }
    }
    let moves: Vec<&str> = owned["moves"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|m| r.dances.iter().any(|d| d == m)).collect();
    let mut out = json!({"version": 1, "moves": moves});
    if r.plus {
        let mut plus = json!({"active": true});
        if let Some(until) = r.plus_until {
            plus["until"] = json!(util::iso_from_ms(until.max(0) as u64));
        }
        if let Some(nick) = owned["plus"]["nick"].as_str() {
            plus["nick"] = json!(nick);
        }
        out["plus"] = plus;
    }
    (look, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VECTORS: &str = include_str!("../../../docs/reports/security/rights-token-vectors.json");

    /// Все 21 общий вектор (ТЕСТОВЫЙ ключ из файла векторов) дают тот же результат, что эталон.
    #[test]
    fn rights_token_vectors_match_the_reference() {
        let data: Value = serde_json::from_str(VECTORS).unwrap();
        let now = data["now"].as_i64().unwrap();
        let keys: Vec<(String, String)> = data["testPublicKeys"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string())).collect();
        let keys: Vec<(&str, &str)> = keys.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        let mut bad = Vec::new();
        let vectors = data["vectors"].as_array().unwrap();
        assert_eq!(vectors.len(), 21);
        for v in vectors {
            let name = v["name"].as_str().unwrap();
            let got = verify(v["token"].as_str().unwrap_or_default(), v["uuid"].as_str().unwrap_or_default(), now, &keys);
            let ok = match v["expect"].as_str().unwrap() {
                "reject" => got.is_none(),
                _ => got.as_ref().is_some_and(|r| {
                    json!(r.items) == v["items"] && json!(r.dances) == v["dances"] && json!(r.plus) == v["plus"]
                }),
            };
            if !ok {
                bad.push(format!("{name}: {got:?}"));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
        // Боевые ключи не принимают токены, подписанные тестовым ключом.
        assert!(verify(vectors[0]["token"].as_str().unwrap(), vectors[0]["uuid"].as_str().unwrap(), now, RIGHTS_KEYS).is_none());
    }

    /// Вшитый ключ — настоящий открытый ключ Ed25519 (32 байта, точка кривой); отозванного r1 нет.
    #[test]
    fn embedded_rights_key_is_valid() {
        assert!(!RIGHTS_KEYS.is_empty());
        for (kid, raw) in RIGHTS_KEYS {
            assert_ne!(*kid, "r1", "r1 отозван");
            let bytes: [u8; 32] = b64u(raw).unwrap().try_into().unwrap();
            assert!(VerifyingKey::from_bytes(&bytes).is_ok(), "{kid}");
        }
    }

    #[test]
    fn rights_file_written_atomically() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "vrt1.abc.def").unwrap();
        assert_eq!(read(dir.path()).as_deref(), Some("vrt1.abc.def"));
        // Временных файлов рядом не остаётся.
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        assert!(write(dir.path(), "bad token\n").is_err());
        assert!(write(dir.path(), &"a".repeat(5000)).is_err());
        assert_eq!(read(dir.path()).as_deref(), Some("vrt1.abc.def"), "плохой токен не затирает хороший");
    }

    #[test]
    fn wardrobe_uses_only_verified_items() {
        let rights = Rights { items: vec!["crown_polar_3".into()], dances: vec!["dance_orbit".into()], plus: true, plus_until: Some(1_795_300_000_000) };
        let look = json!({"version": 1, "skin": "explorer", "hat": "crown_polar_3", "cape": "wings_ember", "aura": "free_glow", "emote": "dance_secret",
            "extended": {"hat": "crown_polar_3", "cape": "wings_ember"}});
        let owned = json!({"version": 1, "moves": ["dance_orbit", "dance_secret"], "plus": {"active": true, "nick": "gold"}});
        let (l, o) = apply(&look, &owned, Some(&rights), &["free_glow".to_string()]);
        assert_eq!(l["hat"], "crown_polar_3");
        assert_eq!(l["cape"], "none", "вещь не из токена — по умолчанию");
        assert_eq!(l["aura"], "free_glow", "бесплатное остаётся");
        assert_eq!(l["emote"], "Idle");
        assert_eq!(l["extended"], json!({"hat": "crown_polar_3"}));
        assert_eq!(o["moves"], json!(["dance_orbit"]));
        // 29.11: скин аккаунта остаётся; чужой скин в extended — не explorer, а скин аккаунта
        let mine = json!({"version": 1, "skin": "explorer", "extended": {"skin": "account"}});
        assert_eq!(apply(&mine, &owned, Some(&rights), &[]).0["extended"]["skin"], "account");
        let paid = json!({"version": 1, "skin": "explorer", "extended": {"skin": "dragon_lord"}});
        assert_eq!(apply(&paid, &owned, Some(&rights), &[]).0["extended"]["skin"], "account");
        assert_eq!(o["plus"]["active"], true);
        assert_eq!(o["plus"]["nick"], "gold");
        // Нет токена — только бесплатное, без VORDA+.
        let (l, o) = apply(&look, &owned, None, &[]);
        assert_eq!(l["hat"], "none");
        assert_eq!(o, json!({"version": 1, "moves": []}));
    }
}
