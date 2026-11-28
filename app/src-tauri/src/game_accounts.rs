//! Игровые аккаунты (BRIDGE §12): Microsoft (лицензия), Ely.by и VORDA (без лицензии: офлайн-аккаунт под ником VORDA), выбор активного.
//! Пароль Microsoft вводится только на страницах Microsoft: со своим client id — на microsoft.com/link (код устройства),
//! без него — в отдельном окне login.live.com (временный запасной путь, L20), которое не уходит со страниц входа
//! Microsoft и не имеет доступа к командам ядра. Пароль Ely.by уходит только на authserver.ely.by и нигде не хранится. Refresh-токен Microsoft и сессия Ely.by шифруются DPAPI (`credential_store`).
//! Ни токены, ни пароли не пишутся в журнал.
mod authlib;
pub mod elyby;
mod login_window;
pub mod msa;

use crate::credential_store;
use crate::runtime::launch::Auth;
use crate::util::{self, Cancel, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FailureCode {
    /// Client id Microsoft не задан или приложение настроено в Azure неверно.
    Config,
    /// Microsoft ещё не одобрил приложение VORDA для Minecraft API.
    NotApproved,
    NoXbox,
    Child,
    AgeCheck,
    Region,
    NoLicense,
    NoProfile,
    Declined,
    Expired,
    Invalid,
    Totp,
    Banned,
    RateLimit,
    Network,
    Server,
    /// Окно входа Microsoft не дошло до конца (таймаут, страница не открылась) — интерфейс предлагает войти кодом.
    Window,
}

/// Ошибка входа: текст для человека и код, по которому интерфейс предлагает действие («Играть под ником VORDA», поле 2FA).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Failure {
    pub code: FailureCode,
    pub message: String,
}

impl Failure {
    fn network(service: &str) -> Self {
        Self { code: FailureCode::Network, message: format!("{service} не отвечает. Проверь интернет.") }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameAccount {
    pub id: String,
    /// "offline" | "microsoft" | "elyby".
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    pub uuid: String,
    pub skin: Option<String>,
    #[serde(default)]
    pub slim: bool,
    #[serde(default)]
    pub cape: Option<String>,
    pub added_at: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    accounts: Vec<GameAccount>,
    selected_id: Option<String>,
    /// id аккаунта VORDA, к которому привязаны эти игровые аккаунты. Привязки живут только внутри аккаунта VORDA:
    /// выход из VORDA или вход другим пользователем стирает их на этом ПК.
    #[serde(default)]
    owner: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingCode {
    /// Код устройства; пусто, если вход идёт в окне login.live.com (`window`).
    pub code: String,
    /// Ссылка с подставленным кодом: microsoft.com/link?otc=… (пусто для `window`).
    pub url: String,
    pub expires_at: String,
    pub interval: u64,
    /// Вход идёт в отдельном окне login.live.com (запасной публичный клиент): кода и ссылки нет, ждём окно.
    pub window: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub accounts: Vec<GameAccount>,
    pub selected_id: Option<String>,
    pub microsoft_ready: bool,
    /// "device" — свой client id, код устройства; "window" — запасной публичный клиент, окно login.live.com.
    pub microsoft_flow: &'static str,
    pub elyby_ready: bool,
    pub pending: Option<PendingCode>,
    /// Чем закончился последний вход Microsoft кодом устройства (сбрасывается новым входом).
    pub failure: Option<Failure>,
    /// Аккаунты, где вход устарел: нужно войти заново.
    pub stale: Vec<String>,
}

pub type Notify = Arc<dyn Fn(View, Option<String>) + Send + Sync>;

struct Inner {
    saved: Saved,
    pending: Option<PendingCode>,
    failure: Option<Failure>,
    stale: HashSet<String>,
    /// Ключи Minecraft Microsoft в памяти: id → (ключ, годен до, мс).
    tokens: HashMap<String, (String, u64)>,
}

const INTERRUPTED: &str = "Вход прерван: пользователь VORDA сменился.";
/// Сколько ждать окно входа Microsoft. Обычный вход с паролем и кодом из SMS — 1–3 минуты.
const WINDOW_TIMEOUT: Duration = Duration::from_secs(10 * 60);

fn window_timeout() -> Failure {
    Failure {
        code: FailureCode::Window,
        message: "Окно Microsoft не завершило вход за 10 минут. Войди кодом — откроется microsoft.com/link в твоём браузере, \
                  там можно войти так же, как на сайте Microsoft."
            .into(),
    }
}

struct Shared {
    dir: PathBuf,
    /// Свой client id VORDA (код устройства) или временный запасной публичный клиент (окно login.live.com).
    ms: msa::Client,
    /// Как закрыть открытое окно входа login.live.com — при отмене, новом входе и получении кода. Само окно
    /// (тип Tauri) сюда не попадает: оконный код не должен попадать в тестовый бинарник (см. `login_window`).
    login_window: Mutex<Option<login_window::Closer>>,
    inner: Mutex<Inner>,
    flow: AtomicU64,
    /// Поколение «стирания» (выход из VORDA, смена пользователя): вход или обновление, начатые до стирания,
    /// ничего не записывают после него (аудит R2-7).
    wipes: AtomicU64,
    notify: Mutex<Option<Notify>>,
    http: reqwest::Client,
}

#[derive(Clone)]
pub struct GameAccounts(Arc<Shared>);

pub fn valid_name(name: &str) -> bool {
    crate::account::valid_nickname(name)
}

fn valid_account(a: &GameAccount) -> bool {
    !a.id.is_empty()
        && match a.kind.as_str() {
            "offline" | "microsoft" => valid_name(&a.name),
            "elyby" => elyby::valid_name(&a.name),
            _ => false,
        }
}

/// UUID офлайн-игрока — как в самой игре: MD5-UUID v3 от «OfflinePlayer:<ник>».
pub fn offline_uuid(name: &str) -> String {
    let mut digest = md5::compute(format!("OfflinePlayer:{name}")).0;
    digest[6] = (digest[6] & 0x0f) | 0x30;
    digest[8] = (digest[8] & 0x3f) | 0x80;
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    dashed(&hex)
}

fn dashed(id: &str) -> String {
    if id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()) {
        format!("{}-{}-{}-{}-{}", &id[0..8], &id[8..12], &id[12..16], &id[16..20], &id[20..32])
    } else {
        id.to_string()
    }
}

/// Свой client id приложения VORDA в Azure: из сборки (`VORDA_MSA_CLIENT_ID`), переменной окружения или `config.json`
/// (`msaClientId`). Если он не задан, вход идёт через запасной публичный клиент (`msa::PUBLIC_CLIENT_ID`, окно
/// login.live.com) — временное решение по просьбе владельца от 22.11 (OWNER-22-11, L20), пока у VORDA нет своего
/// приложения в Azure и одобрения Minecraft API. Как только id задан, используется только он (код устройства).
fn client_id(dir: &Path) -> Option<String> {
    let valid = |s: &str| (8..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-');
    option_env!("VORDA_MSA_CLIENT_ID")
        .map(str::to_owned)
        .or_else(|| std::env::var("VORDA_MSA_CLIENT_ID").ok())
        .or_else(|| util::read_json::<Value>(&dir.join("config.json"), 16 * 1024).ok().flatten().and_then(|c| c["msaClientId"].as_str().map(str::to_owned)))
        .map(|s| s.trim().to_string())
        .filter(|s| valid(s))
}

/// clientToken для Ely.by: случайный идентификатор установки (не секрет).
fn client_token() -> String {
    use sha2::{Digest, Sha256};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or_default();
    let marker = 0u8;
    let seed = format!("{nanos}:{}:{:p}:{}", std::process::id(), &marker, NEXT.fetch_add(1, Ordering::Relaxed));
    Sha256::digest(seed.as_bytes()).iter().take(16).map(|b| format!("{b:02x}")).collect()
}

/// Сессия Ely.by в защищённом хранилище.
#[derive(Serialize, Deserialize)]
struct StoredEly {
    access: String,
    client: String,
}

impl GameAccounts {
    /// `dir` — папка данных нового лаунчера, `legacy_profile` — профиль старого лаунчера (перенос офлайн-ника).
    pub fn new(dir: PathBuf, legacy_profile: Option<PathBuf>) -> Self {
        let file = dir.join("game-accounts.json");
        let mut saved: Saved = util::read_json(&file, 256 * 1024).ok().flatten().unwrap_or_default();
        saved.accounts.retain(valid_account);
        // Только при первом запуске: после выхода из VORDA файл пуст, и старый ник не должен воскресать.
        if saved.accounts.is_empty() && !file.exists() {
            // Старый лаунчер хранил один игровой аккаунт; офлайн-ник переносим, вход Microsoft придётся повторить.
            if let Some(old) = legacy_profile.and_then(|p| util::read_json::<Value>(&p.join("game-account.json"), 16 * 1024).ok().flatten()) {
                if old["type"] == "offline" {
                    if let Some(name) = old["name"].as_str().filter(|n| valid_name(n)) {
                        let account = offline_account(name);
                        saved.selected_id = Some(account.id.clone());
                        saved.accounts.push(account);
                        let _ = util::write_json(&file, &saved);
                    }
                }
            }
        }
        if saved.selected_id.as_ref().is_none_or(|id| !saved.accounts.iter().any(|a| &a.id == id)) {
            saved.selected_id = saved.accounts.first().map(|a| a.id.clone());
        }
        let http = reqwest::Client::builder().user_agent(crate::net::USER_AGENT).timeout(Duration::from_secs(20)).build().unwrap_or_default();
        Self(Arc::new(Shared {
            ms: msa::Client::choose(client_id(&dir)),
            login_window: Mutex::new(None),
            dir,
            inner: Mutex::new(Inner { saved, pending: None, failure: None, stale: HashSet::new(), tokens: HashMap::new() }),
            flow: AtomicU64::new(0),
            wipes: AtomicU64::new(0),
            notify: Mutex::new(None),
            http,
        }))
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Подписка на изменения; заодно в фоне освежает вход выбранного аккаунта.
    pub fn set_notify(&self, notify: Notify) {
        if let Ok(mut slot) = self.0.notify.lock() {
            *slot = Some(notify);
        }
        self.warm_up();
    }

    fn emit(&self, error: Option<String>) {
        let notify = self.0.notify.lock().ok().and_then(|n| n.clone());
        if let Some(notify) = notify {
            notify(self.view(), error);
        }
    }

    pub fn view(&self) -> View {
        let inner = self.lock();
        let mut stale: Vec<String> = inner.stale.iter().cloned().collect();
        stale.sort();
        View {
            accounts: inner.saved.accounts.clone(),
            selected_id: inner.saved.selected_id.clone(),
            // Без своего id работает запасной вход в окне login.live.com, так что Microsoft доступен всегда.
            microsoft_ready: true,
            microsoft_flow: if self.0.ms.uses_window() { "window" } else { "device" },
            elyby_ready: true,
            pending: inner.pending.clone(),
            failure: inner.failure.clone(),
            stale,
        }
    }

    fn save(&self, inner: &Inner) -> Res<()> {
        util::write_json(&self.0.dir.join("game-accounts.json"), &inner.saved)
    }

    fn secret(&self, id: &str) -> PathBuf {
        let prefix = if id.starts_with("ely-") { "ely" } else { "msa" };
        self.0.dir.join(format!("{prefix}-{}.bin", util::slugify(id)))
    }

    fn upsert(&self, account: GameAccount, select: bool) -> Res<View> {
        self.upsert_checked(account, select, None)
    }

    fn generation(&self) -> u64 {
        self.0.wipes.load(Ordering::SeqCst)
    }

    /// Записать аккаунт, только если с начала операции не было стирания. Проверка — под тем же замком,
    /// под которым forget_all всё стирает (а поколение он увеличивает до замка).
    fn upsert_if(&self, generation: u64, account: GameAccount, select: bool) -> Res<View> {
        self.upsert_checked(account, select, Some(generation))
    }

    /// Секрет входа — только если стирания не было; иначе только что записанный файл удаляется.
    fn save_secret_if(&self, generation: u64, id: &str, bytes: Vec<u8>) -> Res<()> {
        if self.generation() != generation {
            return Err(INTERRUPTED.into());
        }
        let path = self.secret(id);
        credential_store::save(&path, bytes)?;
        if self.generation() != generation {
            let _ = credential_store::clear(&path);
            return Err(INTERRUPTED.into());
        }
        Ok(())
    }

    fn upsert_checked(&self, account: GameAccount, select: bool, generation: Option<u64>) -> Res<View> {
        {
            let mut inner = self.lock();
            if generation.is_some_and(|g| g != self.generation()) {
                return Err(INTERRUPTED.into());
            }
            if inner.saved.accounts.len() >= 20 && !inner.saved.accounts.iter().any(|a| a.id == account.id) {
                return Err("Можно хранить до 20 игровых аккаунтов.".into());
            }
            inner.stale.remove(&account.id);
            if select {
                inner.saved.selected_id = Some(account.id.clone());
            }
            match inner.saved.accounts.iter_mut().find(|a| a.id == account.id) {
                Some(slot) => *slot = GameAccount { added_at: slot.added_at.clone(), ..account },
                None => inner.saved.accounts.push(account),
            }
            self.save(&inner)?;
        }
        Ok(self.view())
    }

    pub fn add_offline(&self, name: &str) -> Res<View> {
        if !valid_name(name) {
            return Err("Ник: 3–16 латинских букв, цифр или _.".into());
        }
        self.upsert(offline_account(name), true)
    }

    pub fn select(&self, id: &str) -> Res<View> {
        {
            let mut inner = self.lock();
            if !inner.saved.accounts.iter().any(|a| a.id == id) {
                return Err("Такого аккаунта нет.".into());
            }
            inner.saved.selected_id = Some(id.into());
            self.save(&inner)?;
        }
        let view = self.view();
        self.emit(None);
        self.warm_up();
        Ok(view)
    }

    /// Убирает аккаунт и стирает всё, что о нём хранится: ключи в памяти и сессию на диске.
    /// Сессию Ely.by ещё и отзываем на сервере.
    pub fn remove(&self, id: &str) -> Res<View> {
        {
            let mut inner = self.lock();
            inner.saved.accounts.retain(|a| a.id != id);
            inner.tokens.remove(id);
            inner.stale.remove(id);
            if inner.saved.selected_id.as_deref() == Some(id) {
                inner.saved.selected_id = inner.saved.accounts.first().map(|a| a.id.clone());
            }
            self.save(&inner)?;
        }
        let path = self.secret(id);
        let ely = id.starts_with("ely-").then(|| self.load_ely(&path)).flatten();
        credential_store::clear(&path)?;
        if let Some(session) = ely {
            let this = self.clone();
            tauri::async_runtime::spawn(async move {
                let _ = this.post_json(elyby::INVALIDATE_URL, &elyby::invalidate_body(&session), None, "Ely.by").await;
            });
        }
        Ok(self.view())
    }

    /// Привязка к аккаунту VORDA. `None` — игрок вышел из VORDA (или сайт отозвал сессию): стираем все привязки
    /// и их сессии на этом ПК. Другой пользователь VORDA — то же самое, затем запоминаем нового владельца.
    /// Аккаунты без владельца (сохранены до привязки) переходят текущему пользователю.
    pub fn bind_owner(&self, owner: Option<&str>) {
        let wipe = {
            let inner = self.lock();
            match (owner, inner.saved.owner.as_deref()) {
                (None, _) => !inner.saved.accounts.is_empty() || inner.saved.owner.is_some(),
                (Some(new), Some(old)) => new != old,
                (Some(_), None) => false,
            }
        };
        if wipe {
            self.forget_all();
        }
        if let Some(owner) = owner {
            let mut inner = self.lock();
            if inner.saved.owner.as_deref() != Some(owner) {
                inner.saved.owner = Some(owner.to_string());
                let _ = self.save(&inner);
            }
        }
        if wipe {
            self.emit(None);
        }
    }

    /// Стирает все игровые аккаунты, ключи в памяти и сессии на диске; сессии Ely.by отзываются на сервере.
    fn forget_all(&self) {
        self.0.wipes.fetch_add(1, Ordering::SeqCst);
        self.0.flow.fetch_add(1, Ordering::Relaxed);
        self.close_login_window();
        let ids: Vec<String> = {
            let mut inner = self.lock();
            let ids = inner.saved.accounts.iter().map(|a| a.id.clone()).collect();
            inner.saved = Saved::default();
            inner.pending = None;
            inner.failure = None;
            inner.stale.clear();
            inner.tokens.clear();
            let _ = self.save(&inner);
            ids
        };
        for id in ids {
            let path = self.secret(&id);
            let ely = id.starts_with("ely-").then(|| self.load_ely(&path)).flatten();
            let _ = credential_store::clear(&path);
            if let Some(session) = ely {
                let this = self.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = this.post_json(elyby::INVALIDATE_URL, &elyby::invalidate_body(&session), None, "Ely.by").await;
                });
            }
        }
    }

    pub fn selected(&self) -> Option<GameAccount> {
        let inner = self.lock();
        let id = inner.saved.selected_id.clone()?;
        inner.saved.accounts.iter().find(|a| a.id == id).cloned()
    }

    // ---------- HTTP ----------

    async fn form(&self, url: &str, body: &[(&'static str, String)]) -> Result<(u16, Value), Failure> {
        let response = self.0.http.post(url).header("Accept", "application/json").form(body).send().await.map_err(|_| Failure::network("Microsoft"))?;
        let status = response.status().as_u16();
        Ok((status, response.json().await.unwrap_or_default()))
    }

    async fn post_json(&self, url: &str, body: &Value, bearer: Option<&str>, service: &str) -> Result<(u16, Value), Failure> {
        let mut request = self.0.http.post(url).header("Accept", "application/json").json(body);
        if let Some(token) = bearer {
            request = request.bearer_auth(token);
        }
        let response = request.send().await.map_err(|_| Failure::network(service))?;
        let status = response.status().as_u16();
        Ok((status, response.json().await.unwrap_or_default()))
    }

    async fn get_json(&self, url: &str, bearer: Option<&str>, service: &str) -> Result<(u16, Value), Failure> {
        let mut request = self.0.http.get(url).header("Accept", "application/json");
        if let Some(token) = bearer {
            request = request.bearer_auth(token);
        }
        let response = request.send().await.map_err(|_| Failure::network(service))?;
        let status = response.status().as_u16();
        Ok((status, response.json().await.unwrap_or_default()))
    }

    // ---------- Microsoft ----------

    /// Токен Microsoft → Xbox Live → XSTS → Minecraft → лицензия → профиль.
    async fn minecraft_from(&self, ms_access: &str) -> Result<(GameAccount, String, u64), Failure> {
        let (status, reply) = self.post_json(msa::XBL_URL, &self.0.ms.xbl_body(ms_access), None, "Xbox Live").await?;
        let (xbl, _) = msa::parse_xbl(status, &reply)?;
        let (status, reply) = self.post_json(msa::XSTS_URL, &msa::xsts_body(&xbl), None, "Xbox Live").await?;
        let (xsts, uhs) = msa::parse_xsts(status, &reply)?;
        let (status, reply) = self.post_json(msa::LOGIN_URL, &msa::login_body(&uhs, &xsts), None, "Сервис Minecraft").await?;
        let (token, life) = msa::parse_login(status, &reply)?;
        let until = util::time_ms() + life.saturating_sub(120) * 1000;
        let owns = match self.get_json(msa::ENTITLEMENTS_URL, Some(&token), "Сервис Minecraft").await {
            Ok((status, reply)) => msa::parse_entitlements(status, &reply),
            Err(_) => None,
        };
        let (status, reply) = self.get_json(msa::PROFILE_URL, Some(&token), "Сервис Minecraft").await?;
        let profile = msa::parse_profile(status, &reply, owns)?;
        let account = GameAccount {
            id: format!("ms-{}", profile.id),
            kind: "microsoft".into(),
            name: profile.name,
            uuid: dashed(&profile.id),
            skin: profile.skin,
            slim: profile.slim,
            cape: profile.cape,
            added_at: util::iso_now(),
        };
        Ok((account, token, until))
    }

    /// Вход Microsoft. Свой client id — кодом устройства: ядро открывает microsoft.com/link и опрашивает Microsoft в фоне.
    /// Без него — запасной публичный клиент: отдельное окно login.live.com, ядро ловит redirect с кодом (L20);
    /// `by_code` — тот же публичный клиент кодом устройства (окно зависло, не открылось или игроку так удобнее).
    pub async fn microsoft_start(&self, app: &tauri::AppHandle, by_code: bool) -> Res<View> {
        self.lock().failure = None;
        let client = self.0.ms.clone();
        if client.uses_window() && !by_code {
            return self.window_start(app);
        }
        self.device_start(client).await
    }

    async fn device_start(&self, client: msa::Client) -> Res<View> {
        let (status, reply) = self.form(client.device_url(), &client.device_form()).await.map_err(|f| f.message)?;
        let start = msa::parse_device(status, &reply).map_err(|f| f.message)?;
        let expires = util::time_ms() + start.expires_in * 1000;
        let generation = self.0.flow.fetch_add(1, Ordering::Relaxed) + 1;
        self.close_login_window();
        self.lock().pending =
            Some(PendingCode { code: start.user_code.clone(), url: start.url.clone(), expires_at: util::iso_from_ms(expires), interval: start.interval, window: false });
        let _ = crate::system::open_external(&start.url);
        let this = self.clone();
        tauri::async_runtime::spawn(async move { this.poll_device(client, start, expires, generation).await });
        Ok(self.view())
    }

    /// Итог входа `generation`: снимает ожидание и сообщает интерфейсу. Устаревший вход (отменён, начат новый) молчит.
    fn finish_flow(&self, generation: u64, failure: Option<Failure>) {
        if self.0.flow.load(Ordering::Relaxed) != generation {
            return;
        }
        {
            let mut inner = self.lock();
            inner.pending = None;
            inner.failure = failure.clone();
        }
        self.emit(failure.map(|f| f.message));
    }

    /// Ключ Microsoft получен (кодом устройства или в окне) → Minecraft → сохранить refresh-токен с id клиента и выбрать аккаунт.
    async fn sign_in(&self, generation: u64, wipe: u64, client: &str, access: &str, refresh: &str) {
        let current = || self.0.flow.load(Ordering::Relaxed) == generation;
        if !current() {
            return;
        }
        match self.minecraft_from(access).await {
            Ok((account, token, until)) => {
                if !current() {
                    return;
                }
                if let Err(e) = self.save_secret_if(wipe, &account.id, msa::pack_refresh(client, refresh)) {
                    return self.finish_flow(generation, Some(Failure { code: FailureCode::Server, message: e }));
                }
                self.lock().tokens.insert(account.id.clone(), (token, until));
                if let Err(e) = self.upsert_if(wipe, account, true) {
                    return self.finish_flow(generation, Some(Failure { code: FailureCode::Server, message: e }));
                }
                self.finish_flow(generation, None);
            }
            Err(failure) => self.finish_flow(generation, Some(failure)),
        }
    }

    // ---------- Запасной вход: окно login.live.com (L20) ----------

    /// Открывает отдельное окно входа Microsoft (не системный браузер: redirect `oauth20_desktop.srf` там не поймать).
    /// Окно ходит только по страницам входа Microsoft (`msa::login_page`), новые окна и вкладки запрещены, команд ядра
    /// у него нет (capabilities выдают их только окну `main`), данные входа не сохраняются (InPrivate).
    /// Переход на redirect отменяется, код уходит в обмен, окно закрывается.
    fn window_start(&self, app: &tauri::AppHandle) -> Res<View> {
        let generation = self.0.flow.fetch_add(1, Ordering::Relaxed) + 1;
        self.close_login_window();
        let wipe = self.generation();
        let state = client_token();
        let url: url::Url = msa::live_authorize_url(&state).parse().map_err(|_| "Не удалось открыть вход Microsoft.")?;
        // Один исход на окно: код, ошибка из redirect или закрытие окна игроком.
        let settled = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let on_redirect = {
            let (this, settled) = (self.clone(), settled.clone());
            move |target: &url::Url| match msa::parse_redirect(target, &state) {
                Some(result) => {
                    if !settled.swap(true, Ordering::SeqCst) {
                        let this = this.clone();
                        tauri::async_runtime::spawn(async move { this.window_finish(generation, wipe, result).await });
                    }
                    false
                }
                None if msa::login_page(target) => true,
                None => {
                    // Не Microsoft (справка, сайт игры): окно туда не идёт, ссылка открывается в браузере игрока.
                    // Вход при этом не обрывается и не «висит» молча.
                    if target.scheme() == "https" {
                        let _ = crate::system::open_external(target.as_str());
                    }
                    false
                }
            }
        };
        let on_closed = {
            let (this, settled) = (self.clone(), settled.clone());
            move || {
                if !settled.swap(true, Ordering::SeqCst) {
                    this.finish_flow(generation, Some(Failure { code: FailureCode::Declined, message: "Окно входа Microsoft закрыто — вход отменён.".into() }));
                }
            }
        };
        let closer = login_window::open(app, format!("ms-login-{generation}"), url, on_redirect, on_closed)?;
        if let Ok(mut slot) = self.0.login_window.lock() {
            *slot = Some(closer);
        }
        let expires = util::time_ms() + WINDOW_TIMEOUT.as_millis() as u64;
        self.lock().pending = Some(PendingCode { code: String::new(), url: String::new(), expires_at: util::iso_from_ms(expires), interval: 2, window: true });
        // Не ждём вечно: окно, которое не дошло до конца за WINDOW_TIMEOUT, закрываем с понятной ошибкой и кнопкой «Войти кодом».
        let this = self.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(WINDOW_TIMEOUT).await;
            if this.0.flow.load(Ordering::Relaxed) == generation && this.lock().pending.as_ref().is_some_and(|p| p.window) && !settled.swap(true, Ordering::SeqCst) {
                this.close_login_window();
                this.finish_flow(generation, Some(window_timeout()));
            }
        });
        Ok(self.view())
    }

    /// Закрывает окно входа, если оно открыто (`login_window::Closer`).
    fn close_login_window(&self) {
        let close = self.0.login_window.lock().ok().and_then(|mut slot| slot.take());
        if let Some(close) = close {
            close();
        }
    }

    async fn window_finish(&self, generation: u64, wipe: u64, redirect: Result<String, Failure>) {
        self.close_login_window();
        let code = match redirect {
            Ok(code) => code,
            Err(failure) => return self.finish_flow(generation, Some(failure)),
        };
        if self.0.flow.load(Ordering::Relaxed) != generation {
            return;
        }
        let (access, refresh) = match self.form(msa::LIVE_TOKEN_URL, &msa::live_code_form(&code)).await {
            Ok((status, reply)) => match msa::parse_live_token(status, &reply) {
                Ok(pair) => pair,
                Err(failure) => return self.finish_flow(generation, Some(failure)),
            },
            Err(failure) => return self.finish_flow(generation, Some(failure)),
        };
        self.sign_in(generation, wipe, msa::PUBLIC_CLIENT_ID, &access, &refresh).await;
    }

    async fn poll_device(&self, client: msa::Client, start: msa::DeviceStart, expires: u64, generation: u64) {
        let wipe = self.generation();
        let current = || self.0.flow.load(Ordering::Relaxed) == generation;
        let finish = |failure: Option<Failure>| self.finish_flow(generation, failure);
        let mut wait = start.interval.max(1);
        while util::time_ms() < expires {
            tokio::time::sleep(Duration::from_secs(wait)).await;
            if !current() {
                return;
            }
            let Ok((status, reply)) = self.form(client.token_url(), &client.poll_form(&start.device_code)).await else {
                continue; // сеть моргнула — спросим ещё раз
            };
            let (access, refresh) = match msa::parse_poll(status, &reply) {
                msa::Poll::Pending => continue,
                msa::Poll::SlowDown => {
                    wait = (wait + 5).min(60);
                    continue;
                }
                msa::Poll::Failed(failure) => return finish(Some(failure)),
                msa::Poll::Done { access, refresh } => (access, refresh),
            };
            return self.sign_in(generation, wipe, client.id(), &access, &refresh).await;
        }
        finish(Some(Failure { code: FailureCode::Expired, message: "Код устарел. Начни вход заново.".into() }));
    }

    pub fn microsoft_cancel(&self) -> View {
        self.0.flow.fetch_add(1, Ordering::Relaxed);
        self.close_login_window();
        {
            let mut inner = self.lock();
            inner.pending = None;
            inner.failure = None;
        }
        self.view()
    }

    /// Свежий ключ Minecraft для аккаунта Microsoft: из памяти или по refresh-токену.
    async fn microsoft_token(&self, account: &GameAccount) -> Result<String, Failure> {
        let wipe = self.generation();
        let cached = self.lock().tokens.get(&account.id).cloned().filter(|(_, until)| *until > util::time_ms());
        if let Some((token, _)) = cached {
            return Ok(token);
        }
        let expired = || Failure { code: FailureCode::Expired, message: "Вход Microsoft устарел. Войди заново.".into() };
        let client = &self.0.ms;
        let stored = credential_store::load(&self.secret(&account.id)).map_err(|message| Failure { code: FailureCode::Expired, message })?.ok_or_else(expired)?;
        // Токен выдан другим клиентом (запасной публичный ↔ свой id VORDA или новый id) — мягко просим войти заново.
        let refresh = msa::unpack_refresh(&stored, client.id()).ok_or_else(|| Failure {
            code: FailureCode::Expired,
            message: "Вход Microsoft обновился — войди ещё раз, это займёт минуту.".into(),
        })?;
        let (status, reply) = self.form(client.token_url(), &client.refresh_form(&refresh)).await?;
        let (access, next) = msa::parse_refresh(status, &reply)?;
        if let Some(next) = next {
            let _ = self.save_secret_if(wipe, &account.id, msa::pack_refresh(client.id(), &next));
        }
        let (fresh, token, until) = self.minecraft_from(&access).await?;
        if fresh.id != account.id {
            return Err(Failure { code: FailureCode::Expired, message: "Вход Microsoft привязан к другому профилю. Войди заново.".into() });
        }
        self.lock().tokens.insert(fresh.id.clone(), (token.clone(), until));
        if fresh.name != account.name || fresh.skin != account.skin || fresh.cape != account.cape {
            let _ = self.upsert_if(wipe, fresh, false);
        }
        Ok(token)
    }

    // ---------- Ely.by ----------

    fn load_ely(&self, path: &Path) -> Option<elyby::Session> {
        let bytes = credential_store::load(path).ok().flatten()?;
        let stored: StoredEly = serde_json::from_slice(&bytes).ok()?;
        Some(elyby::Session { access: stored.access, client: stored.client, id: String::new(), name: String::new() })
    }

    fn save_ely(&self, generation: u64, id: &str, session: &elyby::Session) -> Res<()> {
        let bytes = serde_json::to_vec(&StoredEly { access: session.access.clone(), client: session.client.clone() }).map_err(|_| "Не удалось сохранить вход Ely.by.")?;
        self.save_secret_if(generation, id, bytes)
    }

    async fn ely_textures(&self, name: &str) -> elyby::Textures {
        match self.get_json(&format!("{}{name}", elyby::TEXTURES_URL), None, "Ely.by").await {
            Ok((status, reply)) => elyby::parse_textures(status, &reply),
            Err(_) => elyby::Textures::default(),
        }
    }

    /// Вход Ely.by логином (ник или почта) и паролем; `totp` — код 2FA, если аккаунт защищён.
    /// Ответ: `{ ok: true, view }` или `{ error, code }` (`totp` — показать поле кода).
    pub async fn elyby_login(&self, login: &str, password: &str, totp: Option<&str>) -> Value {
        let reply = |f: Failure| json!({"error": f.message, "code": f.code});
        let login = login.trim();
        if login.is_empty() || login.len() > 254 || password.is_empty() || password.len() > 256 {
            return reply(Failure { code: FailureCode::Invalid, message: "Введи логин и пароль Ely.by.".into() });
        }
        let totp = match totp.map(str::trim).filter(|t| !t.is_empty()) {
            None => None,
            Some(code) => match elyby::clean_totp(code) {
                Some(code) => Some(code),
                None => return reply(Failure { code: FailureCode::Totp, message: "Код 2FA — 6 цифр из приложения-аутентификатора.".into() }),
            },
        };
        let wipe = self.generation();
        let client = client_token();
        let body = elyby::authenticate_body(login, password, totp.as_deref(), &client);
        let session = match self.post_json(elyby::AUTHENTICATE_URL, &body, None, "Ely.by").await {
            Ok((status, value)) => elyby::parse_session(status, &value, &client, totp.is_some()),
            Err(failure) => Err(failure),
        };
        let session = match session {
            Ok(session) => session,
            Err(failure) => return reply(failure),
        };
        let textures = self.ely_textures(&session.name).await;
        let account = GameAccount {
            id: format!("ely-{}", session.id),
            kind: "elyby".into(),
            name: session.name.clone(),
            uuid: dashed(&session.id),
            skin: textures.skin,
            slim: textures.slim,
            cape: textures.cape,
            added_at: util::iso_now(),
        };
        if let Err(message) = self.save_ely(wipe, &account.id, &session) {
            return reply(Failure { code: FailureCode::Server, message });
        }
        match self.upsert_if(wipe, account, true) {
            Ok(view) => {
                self.emit(None);
                json!({"ok": true, "view": view})
            }
            Err(message) => reply(Failure { code: FailureCode::Server, message }),
        }
    }

    /// Рабочий ключ Ely.by: проверяем, при необходимости обновляем. Без сети — играем с сохранённым ключом.
    async fn elyby_token(&self, account: &GameAccount) -> Result<String, Failure> {
        let expired = || Failure { code: FailureCode::Expired, message: "Вход Ely.by устарел. Войди заново.".into() };
        let wipe = self.generation();
        let mut session = self.load_ely(&self.secret(&account.id)).ok_or_else(expired)?;
        // 29.11 («пропадают скины»): сбой сети — один повтор. Ely.by не отвечает совсем — играем с сохранённым ключом
        // (он мог быть действителен). Но ключ, который Ely.by назвал недействительным, в игру не отдаём: с ним сервер
        // не пускает, а скинов нет ни у тебя, ни у друзей — лучше понятная ошибка и «Запустить ещё раз».
        let mut checked = None;
        for _ in 0..2 {
            if let Ok(answer) = self.post_json(elyby::VALIDATE_URL, &elyby::validate_body(&session.access), None, "Ely.by").await {
                checked = Some(answer.0);
                break;
            }
        }
        match checked {
            Some(200 | 204) => return Ok(session.access),
            Some(_) => {}
            None => return Ok(session.access),
        }
        session.id = account.uuid.replace('-', "");
        session.name = account.name.clone();
        let mut answer = None;
        for _ in 0..2 {
            if let Ok(a) = self.post_json(elyby::REFRESH_URL, &elyby::refresh_body(&session), None, "Ely.by").await {
                answer = Some(a);
                break;
            }
        }
        let Some((status, reply)) = answer else {
            return Err(Failure { code: FailureCode::Network, message: "Вход Ely.by устарел, а обновить его не вышло: Ely.by не отвечает. Проверь интернет и запусти ещё раз — со старым входом скины не загрузятся.".into() });
        };
        if status != 200 {
            let failure = elyby::parse_error(status, &reply, false);
            return Err(if matches!(failure.code, FailureCode::Invalid) { expired() } else { failure });
        }
        let access = reply["accessToken"].as_str().filter(|t| !t.is_empty() && t.len() <= 4096).ok_or_else(expired)?.to_string();
        session.access = access.clone();
        if let Some(client) = reply["clientToken"].as_str().filter(|c| !c.is_empty() && c.len() <= 128) {
            session.client = client.into();
        }
        self.save_ely(wipe, &account.id, &session).map_err(|message| Failure { code: FailureCode::Server, message })?;
        Ok(access)
    }

    // ---------- Фон и запуск ----------

    async fn token_for(&self, account: &GameAccount) -> Result<String, Failure> {
        let result = match account.kind.as_str() {
            "microsoft" => self.microsoft_token(account).await,
            "elyby" => self.elyby_token(account).await,
            _ => return Ok("0".into()),
        };
        let stale = matches!(&result, Err(f) if matches!(f.code, FailureCode::Expired | FailureCode::Banned | FailureCode::Invalid));
        let changed = {
            let mut inner = self.lock();
            if stale { inner.stale.insert(account.id.clone()) } else if result.is_ok() { inner.stale.remove(&account.id) } else { false }
        };
        if changed {
            self.emit(None);
        }
        result
    }

    /// Освежает вход выбранного аккаунта в фоне, чтобы «Играть» не ждало Microsoft/Ely.by.
    fn warm_up(&self) {
        let Some(account) = self.selected().filter(|a| a.kind != "offline") else { return };
        let this = self.clone();
        let wipe = self.generation();
        tauri::async_runtime::spawn(async move {
            let _ = this.token_for(&account).await;
            if account.kind == "elyby" {
                let textures = this.ely_textures(&account.name).await;
                if textures.skin.is_some() && (textures.skin != account.skin || textures.cape != account.cape || textures.slim != account.slim) {
                    let fresh = GameAccount { skin: textures.skin, cape: textures.cape, slim: textures.slim, ..account };
                    if this.upsert_if(wipe, fresh, false).is_ok() {
                        this.emit(None);
                    }
                }
            }
        });
    }

    /// Кто играет: офлайн — без ключа; Microsoft — ключ Minecraft; Ely.by — ключ Ely.by (игра пойдёт через authlib-injector).
    pub async fn launch_auth(&self) -> Res<(Auth, GameAccount)> {
        let account = self.selected().ok_or("Выбери, как играть: Microsoft, Ely.by или VORDA — в меню профиля.")?;
        let uuid = account.uuid.replace('-', "");
        let (token, user_type) = match account.kind.as_str() {
            "offline" => ("0".to_string(), "legacy"),
            "microsoft" => (self.token_for(&account).await.map_err(|f| f.message)?, "msa"),
            "elyby" => (self.token_for(&account).await.map_err(|f| f.message)?, "mojang"),
            _ => return Err("Неизвестный тип игрового аккаунта.".into()),
        };
        let account = self.selected().filter(|a| a.id == account.id).unwrap_or(account);
        let auth = Auth { name: account.name.clone(), uuid, token, user_type: user_type.into(), xuid: String::new() };
        Ok((auth, account))
    }
}

/// Аргумент Java для входа через Ely.by (authlib-injector) — только для аккаунтов Ely.by.
pub async fn injector_argument(account: &GameAccount, root: &Path, game_dir: &Path, cancel: &Cancel) -> Res<Option<String>> {
    if account.kind != "elyby" {
        return Ok(None);
    }
    authlib::ensure_argument(root, game_dir, elyby::INJECTOR_API, cancel).await.map(Some)
}

/// Аргумент Java для входа аккаунтом VORDA (authserver сайта) — сервер испытаний.
pub async fn vorda_injector_argument(root: &Path, game_dir: &Path, cancel: &Cancel) -> Res<String> {
    authlib::ensure_argument(root, game_dir, crate::challenge::AUTH_SERVER, cancel).await
}

fn offline_account(name: &str) -> GameAccount {
    GameAccount {
        id: format!("off-{}", name.to_ascii_lowercase()),
        kind: "offline".into(),
        name: name.into(),
        uuid: offline_uuid(name),
        skin: None,
        slim: false,
        cape: None,
        added_at: util::iso_now(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wipe_wins_over_a_late_login() {
        let dir = tempfile::tempdir().unwrap();
        let accounts = GameAccounts::new(dir.path().to_path_buf(), None);
        accounts.bind_owner(Some("user-1"));
        let generation = accounts.generation();
        accounts.bind_owner(None); // выход из VORDA, пока шёл вход
        let late = GameAccount { id: "ms-abc".into(), kind: "microsoft".into(), ..offline_account("Alex") };
        assert!(accounts.upsert_if(generation, late, true).is_err());
        assert!(accounts.view().accounts.is_empty());
        assert!(accounts.save_secret_if(generation, "ms-abc", b"refresh".to_vec()).is_err());
        assert!(!accounts.secret("ms-abc").exists());
        // Новый вход после выхода — пишется как обычно.
        let now = accounts.generation();
        assert!(accounts.upsert_if(now, offline_account("Alex"), true).is_ok());
    }

    #[test]
    fn offline_uuid_matches_the_game() {
        assert_eq!(offline_uuid("Notch"), "b50ad385-829d-3141-a216-7e7d7539ba7f");
    }

    #[test]
    fn several_accounts_select_and_remove() {
        let dir = tempfile::tempdir().unwrap();
        let accounts = GameAccounts::new(dir.path().to_path_buf(), None);
        assert!(accounts.add_offline("x").is_err());
        accounts.add_offline("Steve").unwrap();
        let view = accounts.add_offline("Alex").unwrap();
        assert_eq!(view.accounts.len(), 2);
        assert_eq!(view.selected_id.as_deref(), Some("off-alex"));
        assert!(view.elyby_ready);
        accounts.select("off-steve").unwrap();
        let reloaded = GameAccounts::new(dir.path().to_path_buf(), None);
        assert_eq!(reloaded.selected().unwrap().name, "Steve");
        let view = reloaded.remove("off-steve").unwrap();
        assert_eq!(view.selected_id.as_deref(), Some("off-alex"));
        assert!(reloaded.select("nope").is_err());
    }

    #[test]
    fn imports_the_old_offline_account() {
        let dir = tempfile::tempdir().unwrap();
        let old = tempfile::tempdir().unwrap();
        std::fs::write(old.path().join("game-account.json"), br#"{"type":"offline","name":"OldNick","uuid":"x"}"#).unwrap();
        let accounts = GameAccounts::new(dir.path().to_path_buf(), Some(old.path().to_path_buf()));
        assert_eq!(accounts.selected().unwrap().name, "OldNick");
        // После выхода из VORDA старый ник не возвращается при следующем запуске.
        accounts.bind_owner(None);
        let again = GameAccounts::new(dir.path().to_path_buf(), Some(old.path().to_path_buf()));
        assert!(again.view().accounts.is_empty());
    }

    #[test]
    fn game_accounts_belong_to_the_vorda_account() {
        let dir = tempfile::tempdir().unwrap();
        let accounts = GameAccounts::new(dir.path().to_path_buf(), None);
        accounts.add_offline("Steve").unwrap();
        // Аккаунты без владельца переходят текущему пользователю VORDA.
        accounts.bind_owner(Some("user-1"));
        assert_eq!(accounts.view().accounts.len(), 1);
        accounts.bind_owner(Some("user-1"));
        assert_eq!(accounts.view().accounts.len(), 1);
        // Секрет привязки на диске стирается вместе с аккаунтом.
        let secret = accounts.secret("ms-abc");
        std::fs::write(&secret, b"x").unwrap();
        accounts.upsert(GameAccount { id: "ms-abc".into(), kind: "microsoft".into(), ..offline_account("Alex") }, false).unwrap();
        // Другой пользователь VORDA на этом ПК не видит чужих привязок.
        accounts.bind_owner(Some("user-2"));
        assert!(accounts.view().accounts.is_empty());
        assert!(!secret.exists());
        let reloaded = GameAccounts::new(dir.path().to_path_buf(), None);
        assert!(reloaded.view().accounts.is_empty());
        // Выход из VORDA стирает всё.
        reloaded.add_offline("Builder").unwrap();
        reloaded.bind_owner(None);
        assert!(reloaded.view().accounts.is_empty());
        assert!(reloaded.selected().is_none());
    }

    #[test]
    fn keeps_elyby_accounts_and_drops_broken_ones() {
        let dir = tempfile::tempdir().unwrap();
        let saved = json!({
            "accounts": [
                {"id": "ely-1a2b", "type": "elyby", "name": "Ely-Tester", "uuid": "u", "skin": null, "addedAt": "2026-11-19T00:00:00.000Z"},
                {"id": "x", "type": "elyby", "name": "bad name", "uuid": "u", "skin": null, "addedAt": "2026-11-19T00:00:00.000Z"},
                {"id": "y", "type": "mojang", "name": "Old", "uuid": "u", "skin": null, "addedAt": "2026-11-19T00:00:00.000Z"}
            ],
            "selectedId": "ely-1a2b"
        });
        std::fs::write(dir.path().join("game-accounts.json"), saved.to_string()).unwrap();
        let accounts = GameAccounts::new(dir.path().to_path_buf(), None);
        let view = accounts.view();
        assert_eq!(view.accounts.len(), 1);
        assert_eq!(view.accounts[0].cape, None);
        assert!(!view.accounts[0].slim);
        assert_eq!(accounts.secret("ely-1a2b").file_name().unwrap(), "ely-ely-1a2b.bin");
        assert_eq!(accounts.secret("ms-abc").file_name().unwrap(), "msa-ms-abc.bin");
    }

    #[test]
    fn view_serializes_failure_codes() {
        let failure = Failure { code: FailureCode::NoLicense, message: "m".into() };
        assert_eq!(serde_json::to_value(&failure).unwrap(), json!({"code": "no-license", "message": "m"}));
        assert_eq!(serde_json::to_value(FailureCode::NotApproved).unwrap(), json!("not-approved"));
        // Окно Microsoft не дошло до конца — интерфейс по коду «window» предлагает войти кодом устройства.
        let timeout = window_timeout();
        assert_eq!(serde_json::to_value(timeout.code).unwrap(), json!("window"));
        assert!(timeout.message.contains("microsoft.com/link") && !timeout.message.contains("  "));
        assert_eq!(serde_json::to_value(FailureCode::NoXbox).unwrap(), json!("no-xbox"));
    }

    #[test]
    fn client_tokens_differ() {
        let (a, b) = (client_token(), client_token());
        assert_eq!(a.len(), 32);
        assert_ne!(a, b);
    }

    #[tokio::test]
    async fn elyby_login_rejects_bad_input_without_network() {
        let dir = tempfile::tempdir().unwrap();
        let accounts = GameAccounts::new(dir.path().to_path_buf(), None);
        assert_eq!(accounts.elyby_login("", "p", None).await["code"], "invalid");
        assert_eq!(accounts.elyby_login("user", "p", Some("12")).await["code"], "totp");
    }

    #[tokio::test]
    async fn offline_launch_auth_has_no_token() {
        let dir = tempfile::tempdir().unwrap();
        let accounts = GameAccounts::new(dir.path().to_path_buf(), None);
        assert!(accounts.launch_auth().await.is_err());
        accounts.add_offline("Steve").unwrap();
        let (auth, _) = accounts.launch_auth().await.unwrap();
        assert_eq!(auth.user_type, "legacy");
        assert_eq!(auth.uuid.len(), 32);
    }

    #[test]
    fn microsoft_flow_depends_on_the_own_client_id() {
        let own_from_build = option_env!("VORDA_MSA_CLIENT_ID").is_some() || std::env::var("VORDA_MSA_CLIENT_ID").is_ok();
        // Своего id нет — запасной публичный клиент в окне login.live.com; Microsoft доступен.
        let dir = tempfile::tempdir().unwrap();
        let accounts = GameAccounts::new(dir.path().to_path_buf(), None);
        let view = accounts.view();
        assert!(view.microsoft_ready);
        if !own_from_build {
            assert_eq!(accounts.0.ms, msa::Client::Public);
            assert_eq!(view.microsoft_flow, "window");
            assert_eq!(serde_json::to_value(&view).unwrap()["microsoftFlow"], "window");
        }
        // Свой id в config.json — код устройства с ним (id из сборки или окружения важнее файла).
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("config.json"), br#"{"msaClientId": " 0a1b2c3d-4e5f-6789-abcd-ef0123456789 "}"#).unwrap();
        let accounts = GameAccounts::new(dir.path().to_path_buf(), None);
        assert_eq!(accounts.view().microsoft_flow, "device");
        if !own_from_build {
            assert_eq!(accounts.0.ms, msa::Client::Own("0a1b2c3d-4e5f-6789-abcd-ef0123456789".into()));
        }
        // Мусор вместо id не включает код устройства — остаётся запасной клиент.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("config.json"), br#"{"msaClientId": "not a client id!"}"#).unwrap();
        if !own_from_build {
            assert_eq!(GameAccounts::new(dir.path().to_path_buf(), None).view().microsoft_flow, "window");
        }
    }

    #[test]
    fn cancel_without_a_login_window_is_harmless() {
        let dir = tempfile::tempdir().unwrap();
        let accounts = GameAccounts::new(dir.path().to_path_buf(), None);
        let view = accounts.microsoft_cancel();
        assert!(view.pending.is_none() && view.failure.is_none());
        let pending = PendingCode { code: String::new(), url: String::new(), expires_at: "t".into(), interval: 2, window: true };
        assert_eq!(serde_json::to_value(&pending).unwrap()["window"], true);
    }

    #[tokio::test]
    async fn injector_only_for_elyby() {
        let dir = tempfile::tempdir().unwrap();
        let offline = offline_account("Steve");
        assert_eq!(injector_argument(&offline, dir.path(), dir.path(), &Cancel::new()).await.unwrap(), None);
    }
}
