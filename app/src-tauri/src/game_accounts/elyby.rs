//! Вход Ely.by: Yggdrasil-совместимый authserver (authenticate / refresh / validate / invalidate),
//! скины и плащи — skinsystem.ely.by. Только разбор и тела запросов, без сети.
use super::{Failure, FailureCode};
use serde_json::{json, Value};

pub const AUTHENTICATE_URL: &str = "https://authserver.ely.by/auth/authenticate";
pub const REFRESH_URL: &str = "https://authserver.ely.by/auth/refresh";
pub const VALIDATE_URL: &str = "https://authserver.ely.by/auth/validate";
pub const INVALIDATE_URL: &str = "https://authserver.ely.by/auth/invalidate";
pub const TEXTURES_URL: &str = "https://skinsystem.ely.by/textures/";
/// Сервер для authlib-injector: как в документации Ely.by — `-javaagent:authlib-injector.jar=ely.by`
/// (встроенный в агент псевдоним authserver.ely.by). Игра проверяет вход и скины через Ely.by.
pub const INJECTOR_API: &str = "ely.by";

#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub access: String,
    pub client: String,
    /// 32 hex-символа без дефисов.
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Textures {
    pub skin: Option<String>,
    pub slim: bool,
    pub cape: Option<String>,
}

fn fail(code: FailureCode, message: &str) -> Failure {
    Failure { code, message: message.into() }
}

/// Ник Ely.by: латиница, цифры, `_` и `-` (у Ely.by допустим дефис). Ник уходит в командную строку игры — строго.
pub fn valid_name(name: &str) -> bool {
    (2..=25).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Код из приложения-аутентификатора: 6–8 цифр (пробелы игрок может вставить вместе с кодом).
pub fn clean_totp(code: &str) -> Option<String> {
    let digits: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    ((6..=8).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit())).then_some(digits)
}

/// Тело `authenticate`. 2FA у Ely.by — код через двоеточие после пароля: `пароль:123456`.
pub fn authenticate_body(login: &str, password: &str, totp: Option<&str>, client: &str) -> Value {
    let password = match totp {
        Some(code) => format!("{password}:{code}"),
        None => password.to_string(),
    };
    json!({"username": login.trim(), "password": password, "clientToken": client, "requestUser": true})
}

pub fn refresh_body(session: &Session) -> Value {
    json!({"accessToken": session.access, "clientToken": session.client, "requestUser": false})
}

pub fn validate_body(access: &str) -> Value {
    json!({"accessToken": access})
}

pub fn invalidate_body(session: &Session) -> Value {
    json!({"accessToken": session.access, "clientToken": session.client})
}

/// Ошибка Ely.by → понятный текст. `with_totp` — игрок уже ввёл код 2FA.
pub fn parse_error(status: u16, reply: &Value, with_totp: bool) -> Failure {
    if status == 429 {
        return fail(FailureCode::RateLimit, "Слишком много попыток входа. Подожди пару минут.");
    }
    if status >= 500 || status == 0 {
        return fail(FailureCode::Server, "Ely.by сейчас не отвечает. Попробуй позже.");
    }
    let message = reply["errorMessage"].as_str().unwrap_or_default().to_ascii_lowercase();
    if message.contains("two factor") {
        return fail(FailureCode::Totp, "Аккаунт защищён двухфакторной защитой. Введи код из приложения-аутентификатора.");
    }
    if message.contains("suspended") || message.contains("banned") || message.contains("deleted") {
        return fail(FailureCode::Banned, "Аккаунт Ely.by заблокирован или удалён.");
    }
    if message.contains("invalid credentials") || status == 401 || status == 403 {
        return fail(
            FailureCode::Invalid,
            if with_totp { "Неверный пароль или код 2FA. Проверь и попробуй снова." } else { "Неверный логин или пароль Ely.by." },
        );
    }
    fail(FailureCode::Server, "Ely.by не принял вход. Попробуй ещё раз.")
}

/// Ответ `authenticate` / `refresh`. `client` — clientToken, если сервер его не вернул.
pub fn parse_session(status: u16, reply: &Value, client: &str, with_totp: bool) -> Result<Session, Failure> {
    if status != 200 {
        return Err(parse_error(status, reply, with_totp));
    }
    let access = reply["accessToken"].as_str().filter(|t| !t.is_empty() && t.len() <= 4096).ok_or_else(|| fail(FailureCode::Server, "Ely.by не выдал ключ входа."))?;
    let profile = &reply["selectedProfile"];
    let id = profile["id"]
        .as_str()
        .map(|i| i.replace('-', "").to_ascii_lowercase())
        .filter(|i| i.len() == 32 && i.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| fail(FailureCode::NoProfile, "У аккаунта Ely.by нет игрового профиля."))?;
    let name = profile["name"].as_str().filter(|n| valid_name(n)).ok_or_else(|| fail(FailureCode::NoProfile, "Ник Ely.by не подходит для игры."))?;
    Ok(Session {
        access: access.into(),
        client: reply["clientToken"].as_str().filter(|c| !c.is_empty() && c.len() <= 128).unwrap_or(client).into(),
        id,
        name: name.into(),
    })
}

fn ely_url(raw: Option<&str>) -> Option<String> {
    let url = url::Url::parse(&raw?.replacen("http://", "https://", 1)).ok()?;
    let host = url.host_str()?;
    (url.scheme() == "https" && (host == "ely.by" || host.ends_with(".ely.by")) && url.port().is_none()).then(|| url.to_string())
}

/// Ответ skinsystem.ely.by/textures/<ник> (как `textures` у Mojang): скин, модель, плащ.
pub fn parse_textures(status: u16, reply: &Value) -> Textures {
    if status != 200 {
        return Textures::default();
    }
    let root = if reply["textures"].is_object() { &reply["textures"] } else { reply };
    Textures {
        skin: ely_url(root["SKIN"]["url"].as_str()),
        slim: root["SKIN"]["metadata"]["model"] == "slim",
        cape: ely_url(root["CAPE"]["url"].as_str()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Value {
        serde_json::from_str(match name {
            "auth" => include_str!("../../fixtures/auth/ely-authenticate.json"),
            "invalid" => include_str!("../../fixtures/auth/ely-invalid.json"),
            "2fa" => include_str!("../../fixtures/auth/ely-2fa.json"),
            "banned" => include_str!("../../fixtures/auth/ely-banned.json"),
            "textures" => include_str!("../../fixtures/auth/ely-textures.json"),
            _ => unreachable!(),
        })
        .unwrap()
    }

    #[test]
    fn authenticate_and_2fa_password() {
        let body = authenticate_body(" Ely_Tester ", "secret", Some("123456"), "c1");
        assert_eq!(body["username"], "Ely_Tester");
        assert_eq!(body["password"], "secret:123456");
        assert_eq!(body["requestUser"], true);
        assert_eq!(authenticate_body("a", "p", None, "c1")["password"], "p");
        assert_eq!(clean_totp(" 123 456 ").as_deref(), Some("123456"));
        assert_eq!(clean_totp("12ab56"), None);
        assert_eq!(clean_totp("123"), None);
    }

    #[test]
    fn parses_session() {
        let session = parse_session(200, &fixture("auth"), "fallback", false).unwrap();
        assert_eq!(session.access, "ely-access-token");
        assert_eq!(session.client, "vorda-client-token");
        assert_eq!(session.id, "1a2b3c4d5e6f40718293a4b5c6d7e8f9");
        assert_eq!(session.name, "Ely_Tester");
        assert_eq!(refresh_body(&session)["clientToken"], "vorda-client-token");
        assert_eq!(invalidate_body(&session)["accessToken"], "ely-access-token");
        assert_eq!(validate_body("t"), json!({"accessToken": "t"}));
    }

    #[test]
    fn errors_are_human() {
        assert_eq!(parse_session(401, &fixture("2fa"), "c", false).unwrap_err().code, FailureCode::Totp);
        assert_eq!(parse_session(401, &fixture("invalid"), "c", false).unwrap_err().code, FailureCode::Invalid);
        assert!(parse_session(401, &fixture("invalid"), "c", true).unwrap_err().message.contains("2FA"));
        assert_eq!(parse_session(401, &fixture("banned"), "c", false).unwrap_err().code, FailureCode::Banned);
        assert_eq!(parse_session(429, &json!({}), "c", false).unwrap_err().code, FailureCode::RateLimit);
        assert_eq!(parse_session(502, &json!({}), "c", false).unwrap_err().code, FailureCode::Server);
        let mut weird = fixture("auth");
        weird["selectedProfile"]["name"] = json!("bad name; rm");
        assert_eq!(parse_session(200, &weird, "c", false).unwrap_err().code, FailureCode::NoProfile);
    }

    #[test]
    fn textures_only_from_ely() {
        let t = parse_textures(200, &fixture("textures"));
        assert_eq!(t.skin.as_deref(), Some("https://ely.by/storage/skins/69c6740d2993e5d6f6a7fc92420efc29.png"));
        assert!(t.slim);
        assert_eq!(t.cape.as_deref(), Some("https://ely.by/storage/capes/cape.png"));
        assert_eq!(parse_textures(204, &json!(null)), Textures::default());
        let foreign = json!({"SKIN": {"url": "https://evil.example/x.png"}});
        assert_eq!(parse_textures(200, &foreign).skin, None);
        let nested = json!({"textures": {"SKIN": {"url": "https://skinsystem.ely.by/skins/a.png"}}});
        assert_eq!(parse_textures(200, &nested).skin.as_deref(), Some("https://skinsystem.ely.by/skins/a.png"));
    }
}
