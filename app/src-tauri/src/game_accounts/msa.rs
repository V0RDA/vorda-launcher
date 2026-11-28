//! Вход Microsoft → Xbox Live → XSTS → Minecraft. Два способа получить ключ Microsoft (`Client`):
//! - свой client id VORDA — код устройства (OAuth 2.0 device code, арендатор `consumers`);
//! - временный запасной — публичный клиент через окно login.live.com (L20, пока своего id нет).
//!
//! Только разбор ответов и тела запросов — без сети, чтобы всё проверялось фикстурами.
use super::{Failure, FailureCode};
use serde_json::{json, Value};

pub const DEVICE_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
pub const TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
pub const XBL_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
pub const XSTS_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
pub const LOGIN_URL: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
pub const ENTITLEMENTS_URL: &str = "https://api.minecraftservices.com/entitlements/mcstore";
pub const PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";
pub const SCOPE: &str = "XboxLive.signin offline_access";
pub const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";
/// Страница ввода кода. Ссылку из ответа берём, только если она ведёт на microsoft.com.
pub const LINK_PAGE: &str = "https://www.microsoft.com/link";

// ---------- Запасной вход: публичный клиент в окне login.live.com (L20) ----------

/// ВРЕМЕННО, по просьбе владельца от 22.11 (OWNER-22-11, L20). Общеизвестный публичный client id, которым
/// открытые лаунчеры входят через login.live.com. Это не приложение VORDA: игрок даёт доступ чужому клиенту,
/// и Microsoft может закрыть его в любой момент (тогда вход ответит `Config` — «временно недоступен»).
/// Используется, только пока не задан свой id. Переход на свой — без правки кода: задать `VORDA_MSA_CLIENT_ID`
/// при сборке (или `msaClientId` в config.json); включится код устройства, а этот поток перестанет вызываться
/// (после перехода константу и функции `live_*` можно удалить). Сохранённые входы попросят войти ещё раз.
/// Порядок перехода — docs/reports/auth.md, «Свой client id: как перейти».
pub const PUBLIC_CLIENT_ID: &str = "00000000402b5328";
pub const LIVE_AUTHORIZE_URL: &str = "https://login.live.com/oauth20_authorize.srf";
pub const LIVE_TOKEN_URL: &str = "https://login.live.com/oauth20_token.srf";
pub const LIVE_REDIRECT: &str = "https://login.live.com/oauth20_desktop.srf";
pub const LIVE_SCOPE: &str = "service::user.auth.xboxlive.com::MBI_SSL";
/// Код устройства для того же публичного клиента (microsoft.com/link) — запасной путь, когда окно входа не справилось
/// (жалоба 802B9F31, 28.11: окно «зависало» после пароля). Опрос — `LIVE_TOKEN_URL` с `DEVICE_GRANT`.
pub const LIVE_DEVICE_URL: &str = "https://login.live.com/oauth20_connect.srf";
/// Куда может ходить окно входа: домены Microsoft целиком (с поддоменами). После пароля вход проходит через
/// промежуточные страницы на разных хостах: privacynotice.account.microsoft.com («Обновили заявление о
/// конфиденциальности»), account.microsoft.com / account.live.com (подтверждение почты, телефона, защита аккаунта),
/// согласие, «Не выходить из системы». Раньше список был из 4 хостов, и такой переход молча отменялся — окно
/// оставалось на странице пароля с вечной загрузкой. Остальные сайты окно не открывает: их ссылки уходят в браузер.
pub const LOGIN_DOMAINS: [&str; 7] = ["live.com", "microsoft.com", "microsoftonline.com", "live.net", "msauth.net", "msftauth.net", "passport.net"];

/// Чем получаем ключ Microsoft.
#[derive(Clone, Debug, PartialEq)]
pub enum Client {
    /// Свой client id VORDA: код устройства, арендатор `consumers`.
    Own(String),
    /// Временный запасной публичный клиент: окно login.live.com (`PUBLIC_CLIENT_ID`).
    Public,
}

impl Client {
    /// Свой id задан — только он; нет — запасной публичный клиент.
    pub fn choose(own: Option<String>) -> Self {
        own.map_or(Self::Public, Self::Own)
    }

    /// Id, к которому привязан refresh-токен (`pack_refresh`): смена клиента — мягкий «войди ещё раз».
    pub fn id(&self) -> &str {
        match self {
            Self::Own(id) => id,
            Self::Public => PUBLIC_CLIENT_ID,
        }
    }

    /// Вход в отдельном окне login.live.com, а не кодом устройства.
    pub fn uses_window(&self) -> bool {
        matches!(self, Self::Public)
    }

    /// Запрос кода устройства: свой id — v2 `consumers`, запасной — login.live.com с тем же scope, что у окна.
    pub fn device_url(&self) -> &'static str {
        match self {
            Self::Own(_) => DEVICE_URL,
            Self::Public => LIVE_DEVICE_URL,
        }
    }

    pub fn device_form(&self) -> Vec<(&'static str, String)> {
        match self {
            Self::Own(id) => device_form(id),
            Self::Public => live_device_form(),
        }
    }

    /// Опрос кода устройства — на тот же адрес, где выдаются и обновляются ключи.
    pub fn poll_form(&self, device_code: &str) -> Vec<(&'static str, String)> {
        poll_form(self.id(), device_code)
    }

    pub fn token_url(&self) -> &'static str {
        match self {
            Self::Own(_) => TOKEN_URL,
            Self::Public => LIVE_TOKEN_URL,
        }
    }

    pub fn refresh_form(&self, refresh: &str) -> Vec<(&'static str, String)> {
        match self {
            Self::Own(id) => refresh_form(id, refresh),
            Self::Public => live_refresh_form(refresh),
        }
    }

    /// Ключ login.live.com со scope `…::MBI_SSL` уходит в Xbox Live как есть, ключ v2 (свой id) — с префиксом `d=`.
    pub fn xbl_body(&self, ms_access: &str) -> Value {
        match self {
            Self::Own(_) => xbl_body(ms_access),
            Self::Public => xbl_request(ms_access.into()),
        }
    }
}

/// Страница окна входа. `state` — случайная строка этого входа, Microsoft возвращает её в redirect.
pub fn live_authorize_url(state: &str) -> String {
    let params = [
        ("client_id", PUBLIC_CLIENT_ID),
        ("response_type", "code"),
        ("scope", LIVE_SCOPE),
        ("redirect_uri", LIVE_REDIRECT),
        ("state", state),
    ];
    url::Url::parse_with_params(LIVE_AUTHORIZE_URL, params).map(String::from).unwrap_or_else(|_| LIVE_AUTHORIZE_URL.into())
}

/// Можно ли окну входа перейти на этот адрес: только https и только домены Microsoft (`LOGIN_DOMAINS`).
pub fn login_page(url: &url::Url) -> bool {
    let Some(host) = url.host_str().filter(|_| url.scheme() == "https" && url.port().is_none()) else { return false };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    LOGIN_DOMAINS.iter().any(|d| host == *d || host.strip_suffix(d).is_some_and(|rest| rest.ends_with('.')))
}

/// Код устройства для запасного публичного клиента (login.live.com).
pub fn live_device_form() -> Vec<(&'static str, String)> {
    vec![("client_id", PUBLIC_CLIENT_ID.into()), ("scope", LIVE_SCOPE.into()), ("response_type", "device_code".into())]
}

/// Переход окна входа на redirect: `None` — это не redirect (обычная страница входа);
/// `Some(Ok(code))` — код для обмена; `Some(Err)` — Microsoft вернул ошибку или чужой `state`.
pub fn parse_redirect(url: &url::Url, state: &str) -> Option<Result<String, Failure>> {
    let redirect = url::Url::parse(LIVE_REDIRECT).ok()?;
    if url.scheme() != "https" || url.host_str() != redirect.host_str() || url.path() != redirect.path() {
        return None;
    }
    // Код приходит в строке запроса; на всякий случай читаем и фрагмент.
    let fragment = url.fragment().map(|f| url::form_urlencoded::parse(f.as_bytes()).into_owned().collect::<Vec<_>>()).unwrap_or_default();
    let pairs: Vec<(String, String)> = url.query_pairs().into_owned().chain(fragment).collect();
    let get = |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
    if get("state").is_some_and(|s| s != state) {
        return Some(Err(fail(FailureCode::Server, "Microsoft вернул чужой вход. Начни вход заново.")));
    }
    if let Some(error) = get("error") {
        return Some(Err(match error {
            "access_denied" => fail(FailureCode::Declined, "Вход отменён на странице Microsoft."),
            other => oauth_failure(&json!({"error": other})),
        }));
    }
    Some(
        get("code")
            .filter(|c| !c.is_empty() && c.len() <= 4096 && c.bytes().all(|b| b.is_ascii_graphic()))
            .map(str::to_owned)
            .ok_or_else(|| fail(FailureCode::Server, "Microsoft не выдал код входа. Попробуй ещё раз.")),
    )
}

/// Обмен кода из окна на ключи (`oauth20_token.srf`).
pub fn live_code_form(code: &str) -> Vec<(&'static str, String)> {
    vec![
        ("client_id", PUBLIC_CLIENT_ID.into()),
        ("code", code.into()),
        ("grant_type", "authorization_code".into()),
        ("redirect_uri", LIVE_REDIRECT.into()),
        ("scope", LIVE_SCOPE.into()),
    ]
}

pub fn live_refresh_form(refresh: &str) -> Vec<(&'static str, String)> {
    vec![
        ("client_id", PUBLIC_CLIENT_ID.into()),
        ("refresh_token", refresh.into()),
        ("grant_type", "refresh_token".into()),
        ("redirect_uri", LIVE_REDIRECT.into()),
        ("scope", LIVE_SCOPE.into()),
    ]
}

/// Ответ на обмен кода: ключ Microsoft и refresh-токен.
pub fn parse_live_token(status: u16, reply: &Value) -> Result<(String, String), Failure> {
    match parse_poll(status, reply) {
        Poll::Done { access, refresh } => Ok((access, refresh)),
        Poll::Failed(failure) => Err(failure),
        Poll::Pending | Poll::SlowDown => Err(fail(FailureCode::Server, "Microsoft не выдал ключ входа. Попробуй ещё раз.")),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeviceStart {
    pub user_code: String,
    pub device_code: String,
    /// Ссылка с уже подставленным кодом (`?otc=`) — для кнопки, QR и автозапуска браузера.
    pub url: String,
    pub expires_in: u64,
    pub interval: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Poll {
    Pending,
    SlowDown,
    Done { access: String, refresh: String },
    Failed(Failure),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    /// 32 hex-символа без дефисов.
    pub id: String,
    pub name: String,
    pub skin: Option<String>,
    pub slim: bool,
    pub cape: Option<String>,
}

fn fail(code: FailureCode, message: &str) -> Failure {
    Failure { code, message: message.into() }
}

/// Ошибка OAuth, общая для запроса кода, опроса и обновления.
fn oauth_failure(reply: &Value) -> Failure {
    match reply["error"].as_str().unwrap_or_default() {
        "authorization_declined" => fail(FailureCode::Declined, "Вход отменён на странице Microsoft."),
        "expired_token" | "bad_verification_code" => fail(FailureCode::Expired, "Код устарел. Начни вход заново."),
        "invalid_grant" => fail(FailureCode::Expired, "Вход Microsoft устарел. Войди заново."),
        "invalid_client" | "unauthorized_client" | "invalid_scope" | "invalid_request" => fail(
            FailureCode::Config,
            "Вход Microsoft временно недоступен. Пока можно войти через Ely.by или играть без лицензии под ником VORDA.",
        ),
        "temporarily_unavailable" => fail(FailureCode::Server, "Microsoft временно недоступен. Попробуй через минуту."),
        _ => fail(FailureCode::Server, "Microsoft не принял вход. Попробуй ещё раз."),
    }
}

fn safe_code(code: &str) -> bool {
    (4..=32).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

pub fn device_form(client_id: &str) -> Vec<(&'static str, String)> {
    vec![("client_id", client_id.into()), ("scope", SCOPE.into())]
}

pub fn parse_device(status: u16, reply: &Value) -> Result<DeviceStart, Failure> {
    if status != 200 {
        return Err(oauth_failure(reply));
    }
    let user_code = reply["user_code"].as_str().filter(|c| safe_code(c)).ok_or_else(|| fail(FailureCode::Server, "Microsoft выдал неверный код."))?;
    let device_code = reply["device_code"].as_str().filter(|c| !c.is_empty() && c.len() <= 4096).ok_or_else(|| fail(FailureCode::Server, "Microsoft выдал неверный код."))?;
    let base = reply["verification_uri"]
        .as_str()
        .and_then(|u| url::Url::parse(u).ok())
        .filter(|u| u.scheme() == "https" && u.host_str().is_some_and(|h| h == "microsoft.com" || h.ends_with(".microsoft.com")))
        .map(|mut u| {
            u.set_query(None);
            u.set_fragment(None);
            u.to_string()
        })
        .unwrap_or_else(|| LINK_PAGE.into());
    Ok(DeviceStart {
        url: format!("{}?otc={user_code}", base.trim_end_matches('?')),
        user_code: user_code.into(),
        device_code: device_code.into(),
        expires_in: reply["expires_in"].as_u64().unwrap_or(900).clamp(60, 3600),
        interval: reply["interval"].as_u64().unwrap_or(5).clamp(1, 60),
    })
}

/// Refresh-токен хранится вместе с client id, которым он выдан: токен другого приложения Microsoft не примет.
pub fn pack_refresh(client_id: &str, refresh: &str) -> Vec<u8> {
    json!({"client": client_id, "refresh": refresh}).to_string().into_bytes()
}

/// Refresh-токен для текущего client id. `None` — id сменился (нужно мягко войти заново) или запись повреждена.
/// Запись старого формата (просто токен) считается выданной текущим id.
pub fn unpack_refresh(stored: &[u8], client_id: &str) -> Option<String> {
    match serde_json::from_slice::<Value>(stored) {
        Ok(v) if v.is_object() => {
            let refresh = v["refresh"].as_str().filter(|r| !r.is_empty())?;
            v["client"].as_str().is_some_and(|c| c.eq_ignore_ascii_case(client_id)).then(|| refresh.to_string())
        }
        _ => std::str::from_utf8(stored).ok().map(str::trim).filter(|r| !r.is_empty() && !r.starts_with('{')).map(str::to_owned),
    }
}

pub fn poll_form(client_id: &str, device_code: &str) -> Vec<(&'static str, String)> {
    vec![("grant_type", DEVICE_GRANT.into()), ("client_id", client_id.into()), ("device_code", device_code.into())]
}

pub fn parse_poll(status: u16, reply: &Value) -> Poll {
    match reply["error"].as_str() {
        Some("authorization_pending") => return Poll::Pending,
        Some("slow_down") => return Poll::SlowDown,
        _ => {}
    }
    if status != 200 {
        return Poll::Failed(oauth_failure(reply));
    }
    match (reply["access_token"].as_str(), reply["refresh_token"].as_str()) {
        (Some(access), Some(refresh)) if !access.is_empty() && !refresh.is_empty() => Poll::Done { access: access.into(), refresh: refresh.into() },
        _ => Poll::Failed(fail(FailureCode::Server, "Microsoft не выдал ключ входа. Попробуй ещё раз.")),
    }
}

pub fn refresh_form(client_id: &str, refresh: &str) -> Vec<(&'static str, String)> {
    vec![("grant_type", "refresh_token".into()), ("client_id", client_id.into()), ("refresh_token", refresh.into()), ("scope", SCOPE.into())]
}

/// Ответ на обновление: новый ключ доступа и, если Microsoft выдал, новый refresh-токен.
pub fn parse_refresh(status: u16, reply: &Value) -> Result<(String, Option<String>), Failure> {
    if status != 200 {
        let mut failure = oauth_failure(reply);
        if failure.code == FailureCode::Server && (400..500).contains(&status) {
            failure = fail(FailureCode::Expired, "Вход Microsoft устарел. Войди заново.");
        }
        return Err(failure);
    }
    let access = reply["access_token"].as_str().filter(|a| !a.is_empty()).ok_or_else(|| fail(FailureCode::Server, "Microsoft не выдал ключ входа."))?;
    Ok((access.into(), reply["refresh_token"].as_str().filter(|r| !r.is_empty()).map(str::to_owned)))
}

/// Xbox Live для ключа v2 (свой client id): `RpsTicket` = `d=<ключ>`.
pub fn xbl_body(ms_access: &str) -> Value {
    xbl_request(format!("d={ms_access}"))
}

fn xbl_request(rps_ticket: String) -> Value {
    json!({
        "Properties": {"AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": rps_ticket},
        "RelyingParty": "http://auth.xboxlive.com",
        "TokenType": "JWT"
    })
}

/// Токен Xbox Live и user hash.
pub fn parse_xbl(status: u16, reply: &Value) -> Result<(String, String), Failure> {
    if status != 200 {
        return Err(xbox_failure(status, reply));
    }
    token_and_hash(reply).ok_or_else(|| fail(FailureCode::Server, "Xbox Live ответил непонятно. Попробуй ещё раз."))
}

pub fn xsts_body(xbl_token: &str) -> Value {
    json!({
        "Properties": {"SandboxId": "RETAIL", "UserTokens": [xbl_token]},
        "RelyingParty": "rp://api.minecraftservices.com/",
        "TokenType": "JWT"
    })
}

pub fn parse_xsts(status: u16, reply: &Value) -> Result<(String, String), Failure> {
    if status != 200 {
        return Err(xbox_failure(status, reply));
    }
    token_and_hash(reply).ok_or_else(|| fail(FailureCode::Server, "Xbox Live ответил непонятно. Попробуй ещё раз."))
}

fn token_and_hash(reply: &Value) -> Option<(String, String)> {
    let token = reply["Token"].as_str().filter(|t| !t.is_empty())?;
    let uhs = reply["DisplayClaims"]["xui"][0]["uhs"].as_str().filter(|u| !u.is_empty())?;
    Some((token.into(), uhs.into()))
}

/// Коды XErr: https://wiki.vg/Microsoft_Authentication_Scheme и документация Xbox.
fn xbox_failure(status: u16, reply: &Value) -> Failure {
    match reply["XErr"].as_u64().unwrap_or(0) {
        2148916233 => fail(
            FailureCode::NoXbox,
            "У этого аккаунта Microsoft нет профиля Xbox. Открой xbox.com, войди тем же аккаунтом — профиль создастся сам, — и попробуй снова.",
        ),
        2148916235 => fail(FailureCode::Region, "Xbox Live недоступен в стране, указанной в аккаунте Microsoft."),
        2148916236 | 2148916237 => fail(FailureCode::AgeCheck, "Аккаунту Microsoft нужна проверка возраста. Пройди её на xbox.com и попробуй снова."),
        2148916238 => fail(
            FailureCode::Child,
            "Это детский аккаунт Microsoft. Взрослый должен добавить его в семью Microsoft (family.microsoft.com) — потом вход заработает.",
        ),
        2148916227 => fail(FailureCode::Banned, "Xbox Live заблокировал этот аккаунт."),
        _ if status == 401 => fail(FailureCode::Expired, "Xbox Live не принял вход. Войди заново."),
        _ => fail(FailureCode::Server, "Xbox Live отказал во входе. Попробуй ещё раз позже."),
    }
}

pub fn login_body(uhs: &str, xsts_token: &str) -> Value {
    json!({"identityToken": format!("XBL3.0 x={uhs};{xsts_token}")})
}

/// Ключ Minecraft и срок его жизни в секундах.
pub fn parse_login(status: u16, reply: &Value) -> Result<(String, u64), Failure> {
    match status {
        200 => {}
        403 => {
            return Err(fail(
                FailureCode::NotApproved,
                "Вход Microsoft временно недоступен: Microsoft ещё не одобрил VORDA для Minecraft. Пока можно войти через Ely.by или играть без лицензии под ником VORDA.",
            ))
        }
        429 => return Err(fail(FailureCode::RateLimit, "Слишком много входов подряд. Подожди минуту.")),
        _ => return Err(fail(FailureCode::Server, "Сервис Minecraft не принял вход. Попробуй ещё раз.")),
    }
    let token = reply["access_token"].as_str().filter(|t| !t.is_empty()).ok_or_else(|| fail(FailureCode::Server, "Сервис Minecraft не выдал ключ."))?;
    Ok((token.into(), reply["expires_in"].as_u64().unwrap_or(86_400).clamp(300, 86_400)))
}

/// Есть ли у аккаунта Minecraft (покупка или Game Pass). `None` — ответ не разобрать, решаем по профилю.
pub fn parse_entitlements(status: u16, reply: &Value) -> Option<bool> {
    if status != 200 {
        return None;
    }
    let items = reply["items"].as_array()?;
    Some(items.iter().any(|i| matches!(i["name"].as_str(), Some("product_minecraft" | "game_minecraft"))))
}

fn texture_url(raw: Option<&str>) -> Option<String> {
    let url = raw?.replacen("http://", "https://", 1);
    url.starts_with("https://textures.minecraft.net/texture/").then_some(url)
}

/// Профиль Minecraft. `owns` — итог проверки лицензии: без профиля и без лицензии — «купи игру», с лицензией — «выбери ник».
pub fn parse_profile(status: u16, reply: &Value, owns: Option<bool>) -> Result<Profile, Failure> {
    if status == 404 {
        return Err(if owns == Some(true) {
            fail(FailureCode::NoProfile, "Minecraft куплен, но профиль ещё не создан. Выбери ник на minecraft.net и попробуй снова.")
        } else {
            fail(FailureCode::NoLicense, "На этом аккаунте Microsoft нет Minecraft: Java Edition. Можно играть без лицензии под ником VORDA.")
        });
    }
    if status == 401 {
        return Err(fail(FailureCode::Expired, "Вход Minecraft устарел. Войди заново."));
    }
    if status != 200 {
        return Err(fail(FailureCode::Server, "Не удалось получить профиль Minecraft. Попробуй ещё раз."));
    }
    let id = reply["id"]
        .as_str()
        .filter(|i| i.len() == 32 && i.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| fail(FailureCode::Server, "Профиль Minecraft повреждён."))?;
    let name = reply["name"]
        .as_str()
        .filter(|n| crate::account::valid_nickname(n))
        .ok_or_else(|| fail(FailureCode::NoProfile, "У профиля Minecraft нет ника. Выбери ник на minecraft.net."))?;
    let active = |list: &str| reply[list].as_array().into_iter().flatten().find(|s| s["state"] == "ACTIVE").cloned();
    let skin = active("skins");
    Ok(Profile {
        id: id.to_ascii_lowercase(),
        name: name.into(),
        slim: skin.as_ref().is_some_and(|s| s["variant"].as_str().is_some_and(|v| v.eq_ignore_ascii_case("slim"))),
        skin: texture_url(skin.as_ref().and_then(|s| s["url"].as_str())),
        cape: texture_url(active("capes").as_ref().and_then(|c| c["url"].as_str())),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Value {
        let text = match name {
            "device" => include_str!("../../fixtures/auth/ms-device.json"),
            "pending" => include_str!("../../fixtures/auth/ms-token-pending.json"),
            "token" => include_str!("../../fixtures/auth/ms-token.json"),
            "declined" => include_str!("../../fixtures/auth/ms-token-declined.json"),
            "xbl" => include_str!("../../fixtures/auth/xbl.json"),
            "xsts" => include_str!("../../fixtures/auth/xsts.json"),
            "xsts-child" => include_str!("../../fixtures/auth/xsts-child.json"),
            "xsts-noxbox" => include_str!("../../fixtures/auth/xsts-no-xbox.json"),
            "login" => include_str!("../../fixtures/auth/mc-login.json"),
            "login-403" => include_str!("../../fixtures/auth/mc-login-403.json"),
            "entitlements" => include_str!("../../fixtures/auth/mc-entitlements.json"),
            "entitlements-empty" => include_str!("../../fixtures/auth/mc-entitlements-empty.json"),
            "profile" => include_str!("../../fixtures/auth/mc-profile.json"),
            "profile-404" => include_str!("../../fixtures/auth/mc-profile-404.json"),
            "live-token" => include_str!("../../fixtures/auth/live-token.json"),
            "live-invalid" => include_str!("../../fixtures/auth/live-token-invalid-grant.json"),
            _ => unreachable!(),
        };
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn device_code_has_prefilled_link() {
        let start = parse_device(200, &fixture("device")).unwrap();
        assert_eq!(start.user_code, "ABCD2345");
        assert_eq!(start.url, "https://www.microsoft.com/link?otc=ABCD2345");
        assert_eq!(start.interval, 5);
        assert_eq!(start.expires_in, 900);
    }

    #[test]
    fn device_code_ignores_foreign_links_and_bad_codes() {
        let mut reply = fixture("device");
        reply["verification_uri"] = json!("https://evil.example/link");
        assert_eq!(parse_device(200, &reply).unwrap().url, "https://www.microsoft.com/link?otc=ABCD2345");
        reply["user_code"] = json!("AB CD<script>");
        assert!(parse_device(200, &reply).is_err());
        let bad_client = json!({"error": "invalid_client", "error_description": "AADSTS7000218"});
        assert_eq!(parse_device(400, &bad_client).unwrap_err().code, FailureCode::Config);
    }

    #[test]
    fn poll_states() {
        assert_eq!(parse_poll(400, &fixture("pending")), Poll::Pending);
        assert_eq!(parse_poll(400, &json!({"error": "slow_down"})), Poll::SlowDown);
        match parse_poll(200, &fixture("token")) {
            Poll::Done { access, refresh } => {
                assert_eq!(access, "EwAoA-ms-access");
                assert_eq!(refresh, "M.C5-ms-refresh");
            }
            other => panic!("{other:?}"),
        }
        match parse_poll(400, &fixture("declined")) {
            Poll::Failed(f) => assert_eq!(f.code, FailureCode::Declined),
            other => panic!("{other:?}"),
        }
        match parse_poll(400, &json!({"error": "expired_token"})) {
            Poll::Failed(f) => assert_eq!(f.code, FailureCode::Expired),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn refresh_keeps_or_rotates_the_token() {
        let (access, refresh) = parse_refresh(200, &fixture("token")).unwrap();
        assert_eq!(access, "EwAoA-ms-access");
        assert_eq!(refresh.as_deref(), Some("M.C5-ms-refresh"));
        assert_eq!(parse_refresh(200, &json!({"access_token": "a"})).unwrap().1, None);
        assert_eq!(parse_refresh(400, &json!({"error": "invalid_grant"})).unwrap_err().code, FailureCode::Expired);
    }

    #[test]
    fn xbox_chain_and_errors() {
        let (token, uhs) = parse_xbl(200, &fixture("xbl")).unwrap();
        assert_eq!((token.as_str(), uhs.as_str()), ("xbl-token", "1234567890123456"));
        let (token, uhs) = parse_xsts(200, &fixture("xsts")).unwrap();
        assert_eq!((token.as_str(), uhs.as_str()), ("xsts-token", "1234567890123456"));
        assert_eq!(parse_xsts(401, &fixture("xsts-child")).unwrap_err().code, FailureCode::Child);
        assert_eq!(parse_xsts(401, &fixture("xsts-noxbox")).unwrap_err().code, FailureCode::NoXbox);
        assert_eq!(parse_xsts(401, &json!({"XErr": 2148916235u64})).unwrap_err().code, FailureCode::Region);
        assert_eq!(parse_xbl(500, &json!({})).unwrap_err().code, FailureCode::Server);
        assert_eq!(login_body("u", "t"), json!({"identityToken": "XBL3.0 x=u;t"}));
        assert_eq!(xsts_body("x")["Properties"]["UserTokens"][0], "x");
        assert_eq!(xbl_body("a")["Properties"]["RpsTicket"], "d=a");
    }

    #[test]
    fn minecraft_login_entitlements_and_profile() {
        let (token, life) = parse_login(200, &fixture("login")).unwrap();
        assert_eq!((token.as_str(), life), ("mc-access-token", 86_400));
        assert_eq!(parse_login(403, &fixture("login-403")).unwrap_err().code, FailureCode::NotApproved);
        assert_eq!(parse_entitlements(200, &fixture("entitlements")), Some(true));
        assert_eq!(parse_entitlements(200, &fixture("entitlements-empty")), Some(false));
        assert_eq!(parse_entitlements(500, &json!({})), None);

        let profile = parse_profile(200, &fixture("profile"), Some(true)).unwrap();
        assert_eq!(profile.name, "Test_Player");
        assert_eq!(profile.id, "0f1e2d3c4b5a69788796a5b4c3d2e1f0");
        assert!(profile.slim);
        assert_eq!(profile.skin.as_deref(), Some("https://textures.minecraft.net/texture/abc123"));
        assert_eq!(profile.cape.as_deref(), Some("https://textures.minecraft.net/texture/cape456"));

        assert_eq!(parse_profile(404, &fixture("profile-404"), Some(false)).unwrap_err().code, FailureCode::NoLicense);
        assert_eq!(parse_profile(404, &fixture("profile-404"), None).unwrap_err().code, FailureCode::NoLicense);
        assert_eq!(parse_profile(404, &fixture("profile-404"), Some(true)).unwrap_err().code, FailureCode::NoProfile);
    }

    #[test]
    fn refresh_token_is_bound_to_its_client_id() {
        let stored = pack_refresh("11111111-aaaa", "M.C5-ms-refresh");
        assert_eq!(unpack_refresh(&stored, "11111111-AAAA").as_deref(), Some("M.C5-ms-refresh"));
        assert_eq!(unpack_refresh(&stored, "22222222-bbbb"), None); // id сменился — войти заново
        assert_eq!(unpack_refresh(b"M.C5-legacy", "any").as_deref(), Some("M.C5-legacy"));
        assert_eq!(unpack_refresh(br#"{"client":"x"}"#, "x"), None);
        assert_eq!(unpack_refresh(b"", "x"), None);
    }

    #[test]
    fn config_and_approval_errors_say_temporarily_unavailable() {
        let config = parse_device(400, &json!({"error": "unauthorized_client"})).unwrap_err();
        assert_eq!(config.code, FailureCode::Config);
        assert!(config.message.starts_with("Вход Microsoft временно недоступен"));
        let not_approved = parse_login(403, &fixture("login-403")).unwrap_err();
        assert!(not_approved.message.starts_with("Вход Microsoft временно недоступен"));
        assert!(not_approved.message.contains("Ely.by"));
    }

    fn form_map(form: &[(&'static str, String)]) -> std::collections::HashMap<&'static str, String> {
        form.iter().cloned().collect()
    }

    #[test]
    fn flow_follows_the_own_client_id() {
        assert_eq!(Client::choose(None), Client::Public);
        let own = Client::choose(Some("11111111-aaaa".into()));
        assert_eq!(own, Client::Own("11111111-aaaa".into()));
        // Свой id — код устройства на login.microsoftonline.com, ключ v2 с префиксом d=.
        assert!(!own.uses_window());
        assert_eq!(own.id(), "11111111-aaaa");
        assert_eq!(own.token_url(), TOKEN_URL);
        assert_eq!(own.xbl_body("a")["Properties"]["RpsTicket"], "d=a");
        assert_eq!(form_map(&own.refresh_form("r"))["client_id"], "11111111-aaaa");
        // Нет своего id — окно login.live.com, ключ MBI_SSL уходит в Xbox Live без d=.
        let public = Client::Public;
        assert!(public.uses_window());
        assert_eq!(public.id(), PUBLIC_CLIENT_ID);
        assert_eq!(public.token_url(), "https://login.live.com/oauth20_token.srf");
        assert_eq!(public.xbl_body("EwBwA-live-access")["Properties"]["RpsTicket"], "EwBwA-live-access");
        assert_eq!(public.xbl_body("a")["RelyingParty"], "http://auth.xboxlive.com");
        assert_eq!(form_map(&public.refresh_form("r"))["client_id"], PUBLIC_CLIENT_ID);
    }

    #[test]
    fn live_authorize_url_has_the_public_client_and_scope() {
        let url = url::Url::parse(&live_authorize_url("st4te")).unwrap();
        assert_eq!(url.host_str(), Some("login.live.com"));
        assert_eq!(url.path(), "/oauth20_authorize.srf");
        let q: std::collections::HashMap<String, String> = url.query_pairs().into_owned().collect();
        assert_eq!(q["client_id"], PUBLIC_CLIENT_ID);
        assert_eq!(q["response_type"], "code");
        assert_eq!(q["scope"], "service::user.auth.xboxlive.com::MBI_SSL");
        assert_eq!(q["redirect_uri"], "https://login.live.com/oauth20_desktop.srf");
        assert_eq!(q["state"], "st4te");
        assert!(login_page(&url));
    }

    #[test]
    fn login_window_stays_on_microsoft_login_pages() {
        let ok = |u: &str| login_page(&url::Url::parse(u).unwrap());
        assert!(ok("https://login.live.com/ppsecure/post.srf?x=1"));
        assert!(ok("https://login.microsoftonline.com/consumers/oauth2/authorize"));
        assert!(ok("https://account.live.com/proofs/Add"));
        assert!(ok("https://signup.live.com/signup"));
        // 802B9F31: промежуточные страницы после пароля — раньше отменялись, окно «зависало».
        assert!(ok("https://privacynotice.account.microsoft.com/notice?ru=https://login.live.com/x"));
        assert!(ok("https://account.microsoft.com/security"));
        assert!(ok("https://Login.Live.com./ppsecure/post.srf"));
        assert!(!ok("http://login.live.com/oauth20_authorize.srf"));
        assert!(!ok("https://login.live.com.evil.example/"));
        assert!(!ok("https://evillive.com/"));
        assert!(!ok("https://notmicrosoft.com/"));
        assert!(!ok("https://evil.example/?login.live.com"));
        assert!(!ok("https://login.live.com:8443/"));
        assert!(!ok("about:blank"));
        assert!(!ok("file:///C:/Windows/win.ini"));
    }

    #[test]
    fn redirect_gives_the_code_or_a_clear_failure() {
        let at = |u: &str| parse_redirect(&url::Url::parse(u).unwrap(), "st4te");
        // Обычная страница входа — не redirect.
        assert_eq!(at("https://login.live.com/oauth20_authorize.srf?client_id=x"), None);
        assert_eq!(at("https://evil.example/oauth20_desktop.srf?code=M.C1-stolen"), None);
        assert_eq!(at("https://login.live.com/oauth20_desktop.srf?code=M.C1_BAY.2.U.abc-123&state=st4te&lc=1049"), Some(Ok("M.C1_BAY.2.U.abc-123".into())));
        // Без state тоже берём (Microsoft не везде его возвращает), с чужим — нет.
        assert_eq!(at("https://login.live.com/oauth20_desktop.srf?code=M.C1-x"), Some(Ok("M.C1-x".into())));
        assert_eq!(at("https://login.live.com/oauth20_desktop.srf?code=M.C1-x&state=other").unwrap().unwrap_err().code, FailureCode::Server);
        assert_eq!(at("https://login.live.com/oauth20_desktop.srf#code=M.C1-frag&state=st4te"), Some(Ok("M.C1-frag".into())));
        let declined = at("https://login.live.com/oauth20_desktop.srf?error=access_denied&error_description=The+user+has+denied+access&state=st4te").unwrap().unwrap_err();
        assert_eq!(declined.code, FailureCode::Declined);
        let blocked = at("https://login.live.com/oauth20_desktop.srf?error=unauthorized_client").unwrap().unwrap_err();
        assert_eq!(blocked.code, FailureCode::Config);
        assert!(blocked.message.starts_with("Вход Microsoft временно недоступен"));
        assert_eq!(at("https://login.live.com/oauth20_desktop.srf?lc=1049").unwrap().unwrap_err().code, FailureCode::Server);
    }

    #[test]
    fn live_code_exchange_and_refresh_forms() {
        let form = form_map(&live_code_form("M.C1-code"));
        assert_eq!(form["client_id"], PUBLIC_CLIENT_ID);
        assert_eq!(form["code"], "M.C1-code");
        assert_eq!(form["grant_type"], "authorization_code");
        assert_eq!(form["redirect_uri"], LIVE_REDIRECT);
        assert_eq!(form["scope"], LIVE_SCOPE);
        let form = form_map(&live_refresh_form("M.C1-refresh"));
        assert_eq!(form["grant_type"], "refresh_token");
        assert_eq!(form["refresh_token"], "M.C1-refresh");
        assert_eq!(form["redirect_uri"], LIVE_REDIRECT);
        assert_eq!(form["scope"], LIVE_SCOPE);
        assert!(!form.contains_key("client_secret"));
    }

    #[test]
    fn public_client_can_sign_in_with_a_device_code() {
        let public = Client::Public;
        assert_eq!(public.device_url(), "https://login.live.com/oauth20_connect.srf");
        let form = form_map(&public.device_form());
        assert_eq!(form["client_id"], PUBLIC_CLIENT_ID);
        assert_eq!(form["scope"], LIVE_SCOPE);
        assert_eq!(form["response_type"], "device_code");
        let poll = form_map(&public.poll_form("dc"));
        assert_eq!((poll["client_id"].as_str(), poll["grant_type"].as_str(), poll["device_code"].as_str()), (PUBLIC_CLIENT_ID, DEVICE_GRANT, "dc"));
        // Ответ login.live.com (проверен 28.11): ссылка без otc — подставляем код сами.
        let reply = json!({"user_code": "JJTTCHFL", "device_code": "DAQ-x", "verification_uri": "https://www.microsoft.com/link", "interval": 5, "expires_in": 900});
        assert_eq!(parse_device(200, &reply).unwrap().url, "https://www.microsoft.com/link?otc=JJTTCHFL");
        let pending = json!({"error": "authorization_pending", "error_description": "The user must input their code."});
        assert_eq!(parse_poll(400, &pending), Poll::Pending);
        // Свой id — прежний код устройства v2.
        let own = Client::Own("11111111-aaaa".into());
        assert_eq!(own.device_url(), DEVICE_URL);
        assert_eq!(form_map(&own.poll_form("dc"))["client_id"], "11111111-aaaa");
    }

    #[test]
    fn live_token_replies() {
        let (access, refresh) = parse_live_token(200, &fixture("live-token")).unwrap();
        assert_eq!((access.as_str(), refresh.as_str()), ("EwBwA-live-access", "M.C1-live-refresh"));
        assert_eq!(parse_live_token(400, &fixture("live-invalid")).unwrap_err().code, FailureCode::Expired);
        assert_eq!(parse_live_token(200, &json!({"access_token": "a"})).unwrap_err().code, FailureCode::Server);
        assert_eq!(parse_live_token(400, &json!({"error": "invalid_client"})).unwrap_err().code, FailureCode::Config);
        // Обновление по refresh-токену login.live.com разбирается тем же parse_refresh.
        let (access, next) = parse_refresh(200, &fixture("live-token")).unwrap();
        assert_eq!((access.as_str(), next.as_deref()), ("EwBwA-live-access", Some("M.C1-live-refresh")));
        // Токен запасного клиента не подходит своему id и наоборот — «войди ещё раз».
        let stored = pack_refresh(Client::Public.id(), "M.C1-live-refresh");
        assert_eq!(unpack_refresh(&stored, Client::Public.id()).as_deref(), Some("M.C1-live-refresh"));
        assert_eq!(unpack_refresh(&stored, Client::Own("11111111-aaaa".into()).id()), None);
        let own = pack_refresh("11111111-aaaa", "M.C5-own");
        assert_eq!(unpack_refresh(&own, Client::Public.id()), None);
    }

    #[test]
    fn profile_rejects_foreign_texture_hosts() {
        let mut reply = fixture("profile");
        reply["skins"][0]["url"] = json!("https://evil.example/skin.png");
        assert_eq!(parse_profile(200, &reply, None).unwrap().skin, None);
    }
}
