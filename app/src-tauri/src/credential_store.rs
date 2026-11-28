use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

const MAX_FILE_BYTES: u64 = 64 * 1024;

pub fn load(path: &Path) -> Result<Option<Vec<u8>>, String> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("Не удалось открыть сохранённую сессию.".into()),
    };
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)
        .map_err(|_| "Не удалось прочитать сохранённую сессию.")?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err("Файл сессии повреждён.".into());
    }
    transform(path, &mut bytes, false).map(Some)
}

pub fn save(path: &Path, mut plaintext: Vec<u8>) -> Result<(), String> {
    let protected = transform(path, &mut plaintext, true);
    plaintext.fill(0);
    let protected = protected?;
    let parent = path.parent().ok_or("Папка сессии недоступна.")?;
    fs::create_dir_all(parent).map_err(|_| "Папка сессии недоступна.")?;
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let temp = path.with_extension(format!("tmp-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let mut file = OpenOptions::new().write(true).create_new(true).open(&temp)
        .map_err(|_| "Не удалось создать временный файл сессии.")?;
    let written = file.write_all(&protected).and_then(|()| file.sync_all());
    drop(file);
    let result = written.and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result.map_err(|_| "Не удалось сохранить защищённую сессию.".into())
}

pub fn clear(path: &Path) -> Result<(), String> {
    #[cfg(not(windows))]
    crate::platform::secrets::forget(path, std::fs::read(path).ok().as_deref());
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("Не удалось удалить сохранённую сессию.".into()),
    }
}

#[cfg(windows)]
fn transform(_path: &Path, bytes: &mut [u8], protect: bool) -> Result<Vec<u8>, String> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len().try_into().map_err(|_| "Слишком большой файл сессии.")?,
        pbData: bytes.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
    // The blobs stay valid throughout the call. DPAPI returns a LocalAlloc buffer.
    unsafe {
        let status = if protect {
            CryptProtectData(&input, null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output)
        } else {
            CryptUnprotectData(&input, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output)
        };
        if status == 0 || output.pbData.is_null() {
            return Err("Windows не смог обработать защищённую сессию.".into());
        }
        let buffer = std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize);
        let result = buffer.to_vec();
        if !protect { buffer.fill(0); }
        LocalFree(output.pbData.cast());
        Ok(result)
    }
}

/// Linux — Secret Service, без него (и вне Linux: macOS пока не поддерживается) — зашифрованный файл с предупреждением (platform::secrets).
#[cfg(not(windows))]
fn transform(path: &Path, bytes: &mut [u8], protect: bool) -> Result<Vec<u8>, String> {
    if protect {
        crate::platform::secrets::protect(path, bytes)
    } else {
        let plain = crate::platform::secrets::unprotect(path, bytes);
        bytes.fill(0);
        plain
    }
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn dpapi_round_trip_and_clear() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secret.bin");
        assert_eq!(super::load(&path).unwrap(), None);
        super::save(&path, b"vt_secret".to_vec()).unwrap();
        assert_ne!(std::fs::read(&path).unwrap(), b"vt_secret");
        assert_eq!(super::load(&path).unwrap().unwrap(), b"vt_secret");
        super::clear(&path).unwrap();
        super::clear(&path).unwrap();
        assert_eq!(super::load(&path).unwrap(), None);
    }
}
