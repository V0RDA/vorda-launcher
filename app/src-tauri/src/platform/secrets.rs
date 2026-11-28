//! Хранилище секретов (сессия VORDA, refresh-токены Microsoft) на Linux.
//! На Windows — DPAPI в credential_store.rs; этот модуль там не используется (кроме тестов формата).
//!
//! Файл секрета остаётся на старом месте, но внутри — не токен, а одно из двух:
//! - `VORDA-SECRET-REF1` + id: сам секрет лежит в системном хранилище — Secret Service на Linux (GNOME Keyring,
//!   KWallet; атрибуты `application=ru.playvorda.launcher`, `vorda-id=id`);
//! - `VORDA-SECRET-ENC1` + nonce + шифртекст: системного хранилища нет (Linux без Secret Service; macOS, пока он
//!   не поддерживается). XChaCha20-Poly1305, ключ — случайные 32 байта в `.vorda-secret-key` рядом (права 0600).
//!   Это защита от случайной утечки одного файла, а не от того, кто прочтёт всю папку под учётной записью
//!   игрока, — поэтому лаунчер показывает предупреждение (`warning`). При следующем сохранении, если
//!   хранилище появилось, секрет переезжает туда.
#![cfg_attr(windows, allow(dead_code))]
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};

pub const SERVICE: &str = "ru.playvorda.launcher";
const POINTER: &[u8] = b"VORDA-SECRET-REF1\n";
const SEALED: &[u8] = b"VORDA-SECRET-ENC1\n";
const KEY_FILE: &str = ".vorda-secret-key";
const AAD: &[u8] = b"vorda-secret-v1";
const NONCE: usize = 24;

/// Где лежат секреты на этом ПК (поле `secretStorage` в `system_info`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Backend {
    /// Windows: DPAPI.
    Dpapi,
    /// macOS: Связка ключей.
    Keychain,
    /// Linux: Secret Service (GNOME Keyring, KWallet).
    SecretService,
    /// Системного хранилища нет: зашифрованный файл, ключ рядом.
    EncryptedFile,
    /// Ещё ничего не сохраняли в этом запуске.
    Unknown,
}

static LAST: AtomicU8 = AtomicU8::new(0);

fn note(backend: Backend) {
    let code = match backend {
        Backend::Unknown => 0,
        Backend::Dpapi => 1,
        Backend::Keychain => 2,
        Backend::SecretService => 3,
        Backend::EncryptedFile => 4,
    };
    LAST.store(code, Ordering::Relaxed);
}

/// Чем пользовались при последнем сохранении/чтении в этом запуске.
pub fn backend() -> Backend {
    if cfg!(windows) {
        return Backend::Dpapi;
    }
    match LAST.load(Ordering::Relaxed) {
        1 => Backend::Dpapi,
        2 => Backend::Keychain,
        3 => Backend::SecretService,
        4 => Backend::EncryptedFile,
        _ => Backend::Unknown,
    }
}

/// Явное предупреждение игроку, если секреты не в системном хранилище.
pub fn warning() -> Option<String> {
    (backend() == Backend::EncryptedFile).then(|| if cfg!(target_os = "linux") { WARNING } else { WARNING_OTHER }.to_string())
}

/// Вне Linux (macOS пока не поддерживается) системного хранилища у VORDA нет вовсе.
pub const WARNING_OTHER: &str = "VORDA пока не умеет хранить вход в системном хранилище паролей этой ОС. Вход лежит в \
     зашифрованном файле, а ключ — рядом в папке лаунчера с доступом только для тебя: это защищает от случайной утечки \
     одного файла, но не от того, кто прочтёт всю папку.";

pub const WARNING: &str = "На этом компьютере нет хранилища паролей (Secret Service: GNOME Keyring или KWallet). VORDA хранит \
     вход в зашифрованном файле, а ключ лежит рядом в папке лаунчера с доступом только для тебя — это слабее системного \
     хранилища. Установи gnome-keyring или KWallet — при следующем входе VORDA перенесёт данные туда.";

/// Постоянный id секрета: по пути файла (одна запись в хранилище на файл, перезапись вместо накопления).
pub fn id_for(path: &Path) -> String {
    let digest = Sha256::digest(path.to_string_lossy().as_bytes());
    digest[..16].iter().map(|b| format!("{b:02x}")).collect()
}

fn pointer(id: &str) -> Vec<u8> {
    [POINTER, id.as_bytes()].concat()
}

fn parse_pointer(stored: &[u8]) -> Option<&str> {
    let id = std::str::from_utf8(stored.strip_prefix(POINTER)?).ok()?;
    (id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())).then_some(id)
}

/// Защитить секрет: вернуть байты для файла по `path`.
pub fn protect(path: &Path, plaintext: &[u8]) -> Result<Vec<u8>, String> {
    let id = id_for(path);
    if let Ok(backend) = system::store(&id, plaintext) {
        note(backend);
        return Ok(pointer(&id));
    }
    let dir = path.parent().ok_or("Папка сессии недоступна.")?;
    let sealed = seal(&key(dir, true)?, plaintext)?;
    // Хранилище отказало (заблокировано, окно закрыто): прежняя запись в нём устарела — убрать (аудит R2-9).
    system::delete(&id);
    note(Backend::EncryptedFile);
    Ok(sealed)
}

/// Прочитать секрет из байтов файла по `path`.
pub fn unprotect(path: &Path, stored: &[u8]) -> Result<Vec<u8>, String> {
    if let Some(id) = parse_pointer(stored) {
        let secret = system::fetch(id)?;
        note(system::BACKEND);
        return Ok(secret);
    }
    if let Some(body) = stored.strip_prefix(SEALED) {
        let dir = path.parent().ok_or("Папка сессии недоступна.")?;
        let secret = open(&key(dir, false)?, body)?;
        note(Backend::EncryptedFile);
        return Ok(secret);
    }
    Err("Файл сессии повреждён.".into())
}

/// Удалить запись из системного хранилища (файл удаляет вызывающий). Ошибки не важны: записи может не быть.
pub fn forget(path: &Path, stored: Option<&[u8]>) {
    let id = stored.and_then(parse_pointer).map(str::to_owned).unwrap_or_else(|| id_for(path));
    system::delete(&id);
}

/// Существующий ключ (восстановлен из резервной копии, скопирован `cp -r`) должен быть обычным файлом
/// текущего пользователя с правами 0600: шире — сужаем, чужой или ссылка — не доверяем (аудит R2-9).
#[cfg(unix)]
fn check_key_file(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let metadata = match std::fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(_) => return Ok(()), // нет файла — разберётся чтение ниже
    };
    // SAFETY: geteuid не имеет побочных эффектов.
    if !metadata.file_type().is_file() || metadata.uid() != unsafe { libc::geteuid() } {
        return Err("Ключ сохранённой сессии принадлежит другому пользователю. Войди заново.".into());
    }
    if metadata.mode() & 0o077 != 0 {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).map_err(|_| "Не удалось закрыть доступ к ключу сессии.")?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn check_key_file(_: &Path) -> Result<(), String> {
    Ok(())
}

fn key(dir: &Path, create: bool) -> Result<[u8; 32], String> {
    let path = dir.join(KEY_FILE);
    check_key_file(&path)?;
    match std::fs::read(&path) {
        Ok(bytes) if bytes.len() == 32 => {
            let mut key = [0u8; 32];
            key.copy_from_slice(&bytes);
            return Ok(key);
        }
        Ok(_) => return Err("Ключ сохранённой сессии повреждён. Войди заново.".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && create => {}
        Err(_) => return Err("Ключ сохранённой сессии недоступен. Войди заново.".into()),
    }
    let mut fresh = [0u8; 32];
    getrandom::fill(&mut fresh).map_err(|_| "Не удалось создать ключ сессии.")?;
    std::fs::create_dir_all(dir).map_err(|_| "Папка сессии недоступна.")?;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    match options.open(&path) {
        Ok(mut file) => {
            use std::io::Write;
            file.write_all(&fresh).and_then(|()| file.sync_all()).map_err(|_| "Не удалось сохранить ключ сессии.")?;
            Ok(fresh)
        }
        // Другой поток успел создать ключ — читаем его.
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => key(dir, false),
        Err(_) => Err("Не удалось сохранить ключ сессии.".into()),
    }
}

fn seal(key: &[u8; 32], plaintext: &[u8]) -> Result<Vec<u8>, String> {
    use chacha20poly1305::aead::{Aead, KeyInit, Payload};
    use chacha20poly1305::{XChaCha20Poly1305, XNonce};
    let mut nonce = [0u8; NONCE];
    getrandom::fill(&mut nonce).map_err(|_| "Не удалось зашифровать сессию.")?;
    let cipher = XChaCha20Poly1305::new(chacha20poly1305::Key::from_slice(key));
    let body = cipher
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: plaintext, aad: AAD })
        .map_err(|_| "Не удалось зашифровать сессию.")?;
    Ok([SEALED, &nonce, &body].concat())
}

fn open(key: &[u8; 32], body: &[u8]) -> Result<Vec<u8>, String> {
    use chacha20poly1305::aead::{Aead, KeyInit, Payload};
    use chacha20poly1305::{XChaCha20Poly1305, XNonce};
    if body.len() < NONCE + 16 {
        return Err("Файл сессии повреждён.".into());
    }
    let (nonce, ciphertext) = body.split_at(NONCE);
    XChaCha20Poly1305::new(chacha20poly1305::Key::from_slice(key))
        .decrypt(XNonce::from_slice(nonce), Payload { msg: ciphertext, aad: AAD })
        .map_err(|_| "Сохранённая сессия не расшифровалась. Войди заново.".into())
}

#[cfg(target_os = "linux")]
mod system {
    use super::{Backend, SERVICE};
    use secret_service::{EncryptionType, SecretService};
    use std::collections::HashMap;
    use std::time::Duration;

    pub const BACKEND: Backend = Backend::SecretService;
    /// С запасом на окно разблокировки связки ключей (его показывает сама система).
    const LIMIT: Duration = Duration::from_secs(120);

    /// D-Bus — в отдельном потоке со своим маленьким рантаймом: вызывающий может быть и в tokio, и вне его.
    fn run<T: Send + 'static>(job: impl std::future::Future<Output = Result<T, String>> + Send + 'static) -> Result<T, String> {
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
            runtime.block_on(async move { tokio::time::timeout(LIMIT, job).await.map_err(|_| "Secret Service не ответил.".to_string())? })
        })
        .join()
        .map_err(|_| "Secret Service: сбой потока.".to_string())?
    }

    fn err(e: secret_service::Error) -> String {
        e.to_string()
    }

    pub fn store(id: &str, secret: &[u8]) -> Result<Backend, String> {
        let (id, secret) = (id.to_string(), secret.to_vec());
        run(async move {
            let service = SecretService::connect(EncryptionType::Dh).await.map_err(err)?;
            let collection = service.get_default_collection().await.map_err(err)?;
            if collection.is_locked().await.map_err(err)? {
                collection.unlock().await.map_err(err)?;
            }
            let attributes = HashMap::from([("application", SERVICE), ("vorda-id", id.as_str())]);
            collection.create_item("VORDA Launcher", attributes, &secret, true, "application/octet-stream").await.map_err(err)?;
            Ok(Backend::SecretService)
        })
    }

    pub fn fetch(id: &str) -> Result<Vec<u8>, String> {
        let id = id.to_string();
        run(async move {
            let service = SecretService::connect(EncryptionType::Dh).await.map_err(err)?;
            let found = service.search_items(HashMap::from([("application", SERVICE), ("vorda-id", id.as_str())])).await.map_err(err)?;
            let item = match (found.unlocked.into_iter().next(), found.locked.into_iter().next()) {
                (Some(item), _) => item,
                (None, Some(item)) => {
                    item.unlock().await.map_err(err)?;
                    item
                }
                (None, None) => return Err("В хранилище паролей нет сохранённого входа. Войди заново.".to_string()),
            };
            item.get_secret().await.map_err(err)
        })
        .map_err(|e| if e.contains("Войди заново") { e } else { format!("Хранилище паролей не выдало сохранённый вход ({e}). Войди заново.") })
    }

    pub fn delete(id: &str) {
        let id = id.to_string();
        let _ = run(async move {
            let service = SecretService::connect(EncryptionType::Dh).await.map_err(err)?;
            let found = service.search_items(HashMap::from([("application", SERVICE), ("vorda-id", id.as_str())])).await.map_err(err)?;
            for item in found.unlocked.iter().chain(found.locked.iter()) {
                let _ = item.delete().await;
            }
            Ok(())
        });
    }
}

/// Windows (только тесты формата), macOS (пока не поддерживается) и прочие ОС: системного хранилища нет.
#[cfg(not(target_os = "linux"))]
mod system {
    use super::Backend;

    pub const BACKEND: Backend = Backend::EncryptedFile;

    pub fn store(_: &str, _: &[u8]) -> Result<Backend, String> {
        Err("нет системного хранилища".into())
    }

    pub fn fetch(_: &str) -> Result<Vec<u8>, String> {
        Err("Системного хранилища паролей нет. Войди заново.".into())
    }

    pub fn delete(_: &str) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sealed_file_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.bin");
        let stored = protect(&path, b"vt_secret").unwrap();
        if !stored.starts_with(SEALED) {
            // Linux с Secret Service: запись ушла в связку — убираем её, формат файла здесь не проверить.
            forget(&path, Some(&stored));
            return;
        }
        assert!(!stored.windows(9).any(|w| w == b"vt_secret"));
        assert_eq!(unprotect(&path, &stored).unwrap(), b"vt_secret");
        assert_eq!(backend(), if cfg!(windows) { Backend::Dpapi } else { Backend::EncryptedFile });
        // Тот же ключ для второго секрета, другой nonce.
        let again = protect(&path, b"vt_secret").unwrap();
        assert_ne!(again, stored);
        assert_eq!(std::fs::read(dir.path().join(KEY_FILE)).unwrap().len(), 32);
        // Подмена байта — ошибка, а не мусор.
        let mut broken = stored.clone();
        *broken.last_mut().unwrap() ^= 1;
        assert!(unprotect(&path, &broken).is_err());
        // Без ключа — понятная ошибка.
        std::fs::remove_file(dir.path().join(KEY_FILE)).unwrap();
        assert!(unprotect(&path, &stored).unwrap_err().contains("Войди заново"));
        assert!(unprotect(&path, b"garbage").is_err());
    }

    #[test]
    fn pointers() {
        let path = Path::new("/home/user/.local/share/ru.playvorda.launcher/session.bin");
        let id = id_for(path);
        assert_eq!(id.len(), 32);
        assert_eq!(id, id_for(path));
        assert_ne!(id, id_for(Path::new("/other/session.bin")));
        assert_eq!(parse_pointer(&pointer(&id)), Some(id.as_str()));
        assert_eq!(parse_pointer(b"VORDA-SECRET-REF1\n../../x"), None);
        assert!(WARNING.contains("Secret Service"));
    }

    /// Аудит R2-9: восстановленный из копии ключ с широкими правами сужается до 0600.
    #[cfg(unix)]
    #[test]
    fn loose_key_file_is_tightened() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.bin");
        let stored = protect(&path, b"vt_x").unwrap();
        if !stored.starts_with(SEALED) {
            return; // на машине с Secret Service ключ-файл не используется
        }
        std::fs::set_permissions(dir.path().join(KEY_FILE), std::fs::Permissions::from_mode(0o644)).unwrap();
        unprotect(&path, &stored).unwrap();
        assert_eq!(std::fs::metadata(dir.path().join(KEY_FILE)).unwrap().permissions().mode() & 0o777, 0o600);
    }
}
