//! The legacy Windows profile owns the data location. Both launchers read the same pointer.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File, FileTimes, Metadata, OpenOptions},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

const LOCATOR: &str = "game-storage.json";
const CLEANUP_WARNING: &str = "storage-cleanup-warning.txt";
const OWNED_DATA: &[&str] = &[
    "instances",
    "minecraft",
    "java",
    "auth",
    "cache",
    "servers",
    "replays",
    "shared-options.json",
];
const PROFILE_MARKERS: &[&str] = &[
    LOCATOR,
    "account.bin",
    "game-account.json",
    "ui-diagnostics.jsonl",
];
const CONFIG_LIMIT: u64 = 16 * 1024;
const RESERVE: u64 = 64 * 1024 * 1024;
const CHANGED: &str = "Файлы библиотеки изменились во время переноса.";
const LEFTOVER: &str =
    "Библиотека работает на новом диске. Часть старых файлов занята или изменилась, поэтому она осталась в прежней папке.";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Locator {
    root: PathBuf,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Drive {
    pub root: PathBuf,
    pub label: String,
    pub free: u64,
    pub target: Option<PathBuf>,
    pub current: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageInfo {
    pub root: PathBuf,
    pub available: bool,
    pub error: Option<String>,
    pub moving: bool,
    pub drives: Vec<Drive>,
    pub cleanup_warning: String,
    pub needs_choice: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageProgress {
    pub phase: &'static str,
    pub done: u64,
    pub total: u64,
    pub bytes_copied: u64,
    pub bytes_total: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cleaned: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cleanup_total: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cleanup_warning: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrateResult {
    pub ok: bool,
    pub root: PathBuf,
    pub cleanup_warning: String,
}

fn unavailable(path: &Path) -> String {
    format!(
        "Папка данных VORDA недоступна: {}. Подключи диск и повтори проверку.",
        path.display()
    )
}

fn optional_metadata(path: &Path) -> io::Result<Option<Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

#[cfg(windows)]
fn is_link(metadata: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
    metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_link(metadata: &Metadata) -> bool {
    metadata.file_type().is_symlink()
}

// Вне Windows функция сводится к `if … { return false } true` — так читается одинаково с Windows-веткой.
#[cfg_attr(not(windows), allow(clippy::needless_bool))]
fn is_absolute_local(path: &Path) -> bool {
    if !path.is_absolute()
        || path
            .components()
            .any(|part| matches!(part, Component::ParentDir))
    {
        return false;
    }
    #[cfg(windows)]
    {
        use std::path::Prefix;
        matches!(path.components().next(), Some(Component::Prefix(prefix))
            if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
    }
    #[cfg(not(windows))]
    true
}

/// Turn the Win32 canonical path back into the form written by Electron.
fn regular_path(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        use std::path::Prefix;
        let mut components = path.components();
        if let Some(Component::Prefix(prefix)) = components.next() {
            if let Prefix::VerbatimDisk(letter) = prefix.kind() {
                let mut normal = PathBuf::from(format!("{}:\\", char::from(letter)));
                if components.next() == Some(Component::RootDir) {
                    normal.extend(components);
                    return normal;
                }
            }
        }
    }
    path
}

fn path_key(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        PathBuf::from(path.to_string_lossy().to_lowercase())
    }
    #[cfg(not(windows))]
    path.to_path_buf()
}

fn same_path(left: &Path, right: &Path) -> bool {
    path_key(left) == path_key(right) || path_key(&long_path(left)) == path_key(&long_path(right))
}

/// `C:\Users\RUNNER~1\…` → `C:\Users\runneradmin\…`. Короткие имена 8.3 (бывают в TEMP и у профилей с длинным или
/// кириллическим именем) разворачиваются; ссылки и junction — нет, их по-прежнему ловит `canonicalize`. Без этого
/// текстовое сравнение с канонической формой считало такую папку данных «недоступной» (CI 27.11, тест
/// `installer_storage_is_adopted_only_on_a_fresh_profile` на раннере GitHub). Путь не существует — как есть.
#[cfg(windows)]
fn long_path(path: &Path) -> PathBuf {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Storage::FileSystem::GetLongPathNameW;
    let wide = wide_path(path);
    let mut buf = vec![0u16; 1024];
    // SAFETY: обе строки — UTF-16 с нулём на конце, длина буфера передана верно.
    let n = unsafe { GetLongPathNameW(wide.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n >= buf.len() {
        return path.to_path_buf();
    }
    PathBuf::from(std::ffi::OsString::from_wide(&buf[..n]))
}

#[cfg(not(windows))]
fn long_path(path: &Path) -> PathBuf {
    path.to_path_buf()
}

fn canonical_dir(path: &Path) -> Result<PathBuf, String> {
    let metadata = fs::symlink_metadata(path).map_err(|_| unavailable(path))?;
    if !metadata.is_dir() || is_link(&metadata) {
        return Err(unavailable(path));
    }
    let canonical = regular_path(fs::canonicalize(path).map_err(|_| unavailable(path))?);
    if !is_absolute_local(&canonical) {
        return Err(unavailable(path));
    }
    Ok(canonical)
}

fn read_small_file(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let Some(metadata) = optional_metadata(path)? else {
        return Ok(None);
    };
    if !metadata.is_file() || is_link(&metadata) || metadata.len() > CONFIG_LIMIT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Unexpected storage settings file",
        ));
    }
    let mut data = Vec::with_capacity(metadata.len() as usize);
    File::open(path)?
        .take(CONFIG_LIMIT + 1)
        .read_to_end(&mut data)?;
    if data.len() as u64 > CONFIG_LIMIT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Storage settings exceed size limit",
        ));
    }
    Ok(Some(data))
}

fn selection(profile: &Path) -> Result<Option<Locator>, String> {
    if !is_absolute_local(profile) {
        return Err(unavailable(profile));
    }
    if optional_metadata(profile)
        .map_err(|_| unavailable(profile))?
        .is_some()
    {
        let canonical = canonical_dir(profile)?;
        if !same_path(&canonical, &regular_path(profile.to_path_buf())) {
            return Err(unavailable(profile));
        }
    }
    let path = profile.join(LOCATOR);
    let data =
        read_small_file(&path).map_err(|_| format!("Не удалось открыть {}.", path.display()))?;
    data.map(|data| {
        serde_json::from_slice(&data).map_err(|_| format!("Файл {} повреждён.", path.display()))
    })
    .transpose()
}

fn verify_selection(profile: &Path, selected: Option<Locator>) -> Result<PathBuf, String> {
    match selected {
        Some(locator) => {
            let root = regular_path(locator.root);
            if !is_absolute_local(&root) {
                return Err(unavailable(&root));
            }
            let canonical = canonical_dir(&root)?;
            if !same_path(&canonical, &root) {
                return Err(unavailable(&root));
            }
            Ok(canonical)
        }
        // An empty legacy profile is normal on first launch. A saved location must always exist.
        None => Ok(profile.to_path_buf()),
    }
}

pub fn resolve(profile: &Path) -> Result<PathBuf, String> {
    verify_selection(profile, selection(profile)?)
}

fn choose_target(source: &Path, parent: &Path) -> Result<PathBuf, String> {
    for index in 1..=99 {
        let name = if index == 1 {
            "VORDA".into()
        } else {
            format!("VORDA ({index})")
        };
        let candidate = parent.join(name);
        let source_key = path_key(source);
        let destination_key = path_key(&candidate);
        if source_key.starts_with(&destination_key) || destination_key.starts_with(&source_key) {
            continue;
        }
        if optional_metadata(&candidate)
            .map_err(|_| unavailable(parent))?
            .is_none()
        {
            return Ok(candidate);
        }
    }
    Err("Выбери другую папку для данных VORDA.".into())
}

/// Папка данных на другом диске (`X:\VORDA`) иначе наследует от корня диска «изменение» для всех пользователей ПК:
/// другой пользователь Windows подменил бы Java или моды (аудит R2-6). Ставим защищённый DACL без наследования:
/// полный доступ — текущему пользователю, SYSTEM и администраторам.
#[cfg(windows)]
pub fn lock_down(dir: &Path) -> std::io::Result<()> {
    use windows_sys::Win32::Foundation::{CloseHandle, LocalFree};
    use windows_sys::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SetNamedSecurityInfoW, SE_FILE_OBJECT,
    };
    use windows_sys::Win32::Security::{
        GetSecurityDescriptorDacl, GetTokenInformation, TokenUser, DACL_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, TOKEN_QUERY,
        TOKEN_USER,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    let wide = |text: &str| text.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    // SAFETY: буферы живут до конца вызовов; память, выделенную системой, освобождаем LocalFree.
    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let mut buf = vec![0u64; 64];
        let mut len = 0u32;
        let ok = GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut len);
        CloseHandle(token);
        if ok == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let user = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut sid_text = std::ptr::null_mut();
        if ConvertSidToStringSidW(user.User.Sid, &mut sid_text) == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let length = (0..).take_while(|&i| *sid_text.add(i) != 0).count();
        let sid = String::from_utf16_lossy(std::slice::from_raw_parts(sid_text, length));
        LocalFree(sid_text.cast());
        let sddl = wide(&format!("D:P(A;OICI;FA;;;{sid})(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)"));
        let mut sd = std::ptr::null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), 1, &mut sd, std::ptr::null_mut()) == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let (mut present, mut dacl, mut defaulted) = (0, std::ptr::null_mut(), 0);
        GetSecurityDescriptorDacl(sd, &mut present, &mut dacl, &mut defaulted);
        let path = wide_path(dir);
        let rc = SetNamedSecurityInfoW(
            path.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            dacl,
            std::ptr::null_mut(),
        );
        LocalFree(sd.cast());
        if rc != 0 {
            return Err(std::io::Error::from_raw_os_error(rc as i32));
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn lock_down(_dir: &Path) -> std::io::Result<()> {
    Ok(())
}

#[cfg(windows)]
fn wide_path(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}

#[cfg(windows)]
fn free_space(path: &Path) -> Option<u64> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let mut free = 0;
    let path = wide_path(path);
    (unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut free, null_mut(), null_mut()) } != 0)
        .then_some(free)
}

#[cfg(not(windows))]
fn free_space(path: &Path) -> Option<u64> {
    crate::platform::disks::free_space(path)
}

#[cfg(windows)]
fn drives() -> Vec<Drive> {
    use std::ptr::null_mut;
    use windows_sys::Win32::{
        Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW},
        System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE},
    };
    let present = unsafe { GetLogicalDrives() };
    (0..26)
        .filter_map(|index| {
            if present & (1 << index) == 0 {
                return None;
            }
            let root = PathBuf::from(format!("{}:\\", char::from(b'A' + index)));
            let wide = wide_path(&root);
            if !matches!(
                unsafe { GetDriveTypeW(wide.as_ptr()) },
                DRIVE_FIXED | DRIVE_REMOVABLE
            ) {
                return None;
            }
            let free = free_space(&root)?;
            let mut label = [0u16; 261];
            unsafe {
                GetVolumeInformationW(
                    wide.as_ptr(),
                    label.as_mut_ptr(),
                    label.len() as u32,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    0,
                );
            }
            let len = label
                .iter()
                .position(|unit| *unit == 0)
                .unwrap_or(label.len());
            Some(Drive {
                root,
                label: String::from_utf16_lossy(&label[..len]),
                free,
                target: None,
                current: false,
            })
        })
        .collect()
}

/// macOS/Linux: домашняя папка и подключённые тома (platform::disks).
#[cfg(not(windows))]
fn drives() -> Vec<Drive> {
    crate::platform::disks::places()
        .into_iter()
        .map(|(root, label, free)| Drive { root, label, free, target: None, current: false })
        .collect()
}

pub fn info(profile: &Path) -> Result<StorageInfo, String> {
    let selected = selection(profile)?;
    let root = selected
        .as_ref()
        .map(|locator| regular_path(locator.root.clone()))
        .unwrap_or_else(|| profile.to_path_buf());
    let needs_choice = selected.is_none()
        && !OWNED_DATA
            .iter()
            .chain(PROFILE_MARKERS)
            .any(|entry| profile.join(entry).exists());
    let error = verify_selection(profile, selected).err();
    let mut drives = drives();
    for drive in &mut drives {
        drive.current = path_key(&root).starts_with(path_key(&drive.root));
        if error.is_none() && !drive.current {
            drive.target = choose_target(&root, &drive.root).ok();
        }
    }
    let cleanup_warning = read_small_file(&profile.join(CLEANUP_WARNING))
        .ok()
        .flatten()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_default();
    Ok(StorageInfo {
        root,
        available: error.is_none(),
        error,
        moving: false,
        drives,
        cleanup_warning,
        needs_choice,
    })
}

#[derive(Debug, PartialEq, Eq)]
struct Entry {
    directory: bool,
    size: u64,
    modified: Option<SystemTime>,
    created: Option<SystemTime>,
}

impl Entry {
    fn read(metadata: &Metadata) -> Option<Self> {
        let directory = metadata.is_dir();
        if is_link(metadata) || !(directory || metadata.is_file()) {
            return None;
        }
        Some(Self {
            directory,
            size: if directory { 0 } else { metadata.len() },
            modified: metadata.modified().ok(),
            created: metadata.created().ok(),
        })
    }
}

fn collect_tree(root: &Path) -> Result<BTreeMap<PathBuf, Entry>, String> {
    let mut next = Vec::new();
    for name in OWNED_DATA {
        let path = root.join(name);
        if let Some(metadata) = optional_metadata(&path).map_err(|error| error.to_string())? {
            next.push((PathBuf::from(name), metadata));
        }
    }
    let mut result = BTreeMap::new();
    while let Some((relative, metadata)) = next.pop() {
        let entry = Entry::read(&metadata).ok_or_else(|| {
            format!(
                "В данных есть ссылка или особый файл: {}.",
                relative.display()
            )
        })?;
        if entry.directory {
            let children = fs::read_dir(root.join(&relative)).map_err(|_| CHANGED)?;
            for child in children {
                let child = child.map_err(|_| CHANGED)?;
                let metadata = fs::symlink_metadata(child.path()).map_err(|_| CHANGED)?;
                next.push((relative.join(child.file_name()), metadata));
            }
        }
        result.insert(relative, entry);
    }
    Ok(result)
}

fn check_entry(path: &Path, expected: &Entry) -> Result<Metadata, String> {
    let metadata = fs::symlink_metadata(path).map_err(|_| CHANGED)?;
    if Entry::read(&metadata).as_ref() != Some(expected)
        || !fs::canonicalize(path).is_ok_and(|absolute| same_path(&regular_path(absolute), path))
    {
        return Err(CHANGED.into());
    }
    Ok(metadata)
}

fn hash_file(
    file: &mut File,
    buffer: &mut [u8],
    mut counted: impl FnMut(u64),
) -> io::Result<[u8; 32]> {
    let mut digest = Sha256::new();
    loop {
        let len = file.read(buffer)?;
        if len == 0 {
            break;
        }
        digest.update(&buffer[..len]);
        counted(len as u64);
    }
    Ok(digest.finalize().into())
}

fn copy_file(
    source: &Path,
    destination: &Path,
    metadata: &Metadata,
    buffer: &mut [u8],
    mut counted: impl FnMut(u64),
) -> io::Result<[u8; 32]> {
    let input = File::open(source)?;
    let mut input = input.take(metadata.len().saturating_add(1));
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)?;
    let mut digest = Sha256::new();
    let mut copied = 0u64;
    loop {
        let len = input.read(buffer)?;
        if len == 0 {
            break;
        }
        copied += len as u64;
        if copied > metadata.len() {
            return Err(io::Error::other(CHANGED));
        }
        digest.update(&buffer[..len]);
        output.write_all(&buffer[..len])?;
        counted(len as u64);
    }
    if copied != metadata.len() {
        return Err(io::Error::other(CHANGED));
    }
    let mut times = FileTimes::new();
    if let Ok(atime) = metadata.accessed() {
        times = times.set_accessed(atime);
    }
    if let Ok(mtime) = metadata.modified() {
        times = times.set_modified(mtime);
    }
    output.set_times(times)?;
    output.sync_all()?;
    Ok(digest.finalize().into())
}

#[cfg(windows)]
fn publish_directory(stage: &Path, target: &Path) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_WRITE_THROUGH};
    let (stage, target) = (wide_path(stage), wide_path(target));
    if unsafe { MoveFileExW(stage.as_ptr(), target.as_ptr(), MOVEFILE_WRITE_THROUGH) } != 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(not(windows))]
fn publish_directory(stage: &Path, target: &Path) -> io::Result<()> {
    if optional_metadata(target)?.is_some() {
        return Err(io::Error::from(io::ErrorKind::AlreadyExists));
    }
    fs::rename(stage, target)
}

fn atomic_write(parent: &Path, filename: &str, data: &[u8]) -> io::Result<()> {
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(data)?;
    temp.as_file().sync_all()?;
    temp.persist(parent.join(filename))
        .map_err(|error| error.error)?;
    Ok(())
}

fn remove_verified(
    source: &Path,
    profile: &Path,
    entries: &BTreeMap<PathBuf, Entry>,
    hashes: &BTreeMap<PathBuf, [u8; 32]>,
    buffer: &mut [u8],
    mut counted: impl FnMut(usize),
) -> bool {
    let mut incomplete = false;
    for (index, (relative, expected)) in entries.iter().rev().enumerate() {
        let full = source.join(relative);
        let removed = (|| {
            let Some(metadata) = optional_metadata(&full).ok()? else {
                return Some(());
            };
            if !fs::canonicalize(&full).is_ok_and(|path| same_path(&regular_path(path), &full))
                || is_link(&metadata)
            {
                return None;
            }
            if expected.directory
                && metadata.is_dir()
                && metadata.created().ok() == expected.created
            {
                fs::remove_dir(&full).ok()
            } else if check_entry(&full, expected).is_ok() {
                let mut file = File::open(&full).ok()?;
                let matches =
                    hash_file(&mut file, buffer, |_| {}).ok().as_ref() == hashes.get(relative);
                drop(file);
                if matches && check_entry(&full, expected).is_ok() {
                    return fs::remove_file(&full).ok();
                }
                None
            } else {
                None
            }
        })();
        incomplete |= removed.is_none();
        counted(index + 1);
    }
    if !same_path(source, profile)
        && !incomplete
        && canonical_dir(source).is_ok_and(|directory| same_path(&directory, source))
        && fs::read_dir(source).is_ok_and(|mut entries| entries.next().is_none())
    {
        incomplete = fs::remove_dir(source).is_err();
    }
    incomplete
}

pub fn migrate(
    profile: &Path,
    parent: &Path,
    mut on_progress: impl FnMut(StorageProgress),
) -> Result<MigrateResult, String> {
    let mut progress = StorageProgress {
        phase: "scan",
        ..Default::default()
    };
    on_progress(progress.clone());
    let prior = selection(profile)?;
    let source = verify_selection(profile, prior.clone())?;
    if !is_absolute_local(parent) {
        return Err(unavailable(parent));
    }
    let parent = canonical_dir(parent)?;
    let source_exists = optional_metadata(&source)
        .map_err(|_| unavailable(&source))?
        .is_some();
    let source = match source_exists {
        true => canonical_dir(&source)?,
        false if prior.is_none() => source,
        false => return Err(unavailable(&source)),
    };
    let target = choose_target(&source, &parent)?;
    let entries = collect_tree(&source)?;
    let total = entries
        .values()
        .try_fold(0u64, |sum, entry| sum.checked_add(entry.size))
        .filter(|sum| *sum <= u64::MAX / 2)
        .ok_or("Библиотека слишком большая для переноса.")?;
    if free_space(&parent).is_some_and(|free| free < total + RESERVE) {
        return Err("На диске не хватает места для библиотеки VORDA.".into());
    }
    let stage = tempfile::Builder::new()
        .prefix(".vorda-moving-")
        .tempdir_in(&parent)
        .map_err(|_| "Не удалось создать временную папку на выбранном диске.")?
        .keep();
    // Права ставим до копирования: всё, что ляжет внутрь, наследует их, а переименование их сохранит.
    if lock_down(&stage).is_err() {
        let _ = fs::remove_dir_all(&stage);
        return Err("Не удалось закрыть папку данных от других пользователей ПК. Выбери другой диск.".into());
    }
    let result = (|| {
        progress.phase = "copy";
        progress.total = total * 2;
        progress.bytes_total = total;
        on_progress(progress.clone());
        let mut updated = Instant::now();
        let mut buffer = vec![0; 256 * 1024];
        let mut hashes = BTreeMap::new();
        for (relative, entry) in &entries {
            let input = source.join(relative);
            let output = stage.join(relative);
            let metadata = check_entry(&input, entry)?;
            if entry.directory {
                fs::create_dir(&output).map_err(|error| error.to_string())?;
                continue;
            }
            let original = copy_file(&input, &output, &metadata, &mut buffer, |count| {
                progress.done += count;
                progress.bytes_copied += count;
                if updated.elapsed() >= Duration::from_millis(160) {
                    on_progress(progress.clone());
                    updated = Instant::now();
                }
            })
            .map_err(|error| format!("Не удалось скопировать {}. {error}", relative.display()))?;
            check_entry(&input, entry)?;
            hashes.insert(relative.clone(), original);
        }
        progress.phase = "verify";
        on_progress(progress.clone());
        for (relative, original) in &hashes {
            let mut copied = File::open(stage.join(relative)).map_err(|error| error.to_string())?;
            let digest = hash_file(&mut copied, &mut buffer, |count| {
                progress.done += count;
                if updated.elapsed() >= Duration::from_millis(160) {
                    on_progress(progress.clone());
                    updated = Instant::now();
                }
            })
            .map_err(|error| error.to_string())?;
            if digest != *original {
                return Err(format!("Не прошла проверка копии: {}.", relative.display()));
            }
        }
        if (source_exists && !canonical_dir(&source).is_ok_and(|path| same_path(&path, &source)))
            || collect_tree(&source)? != entries
            || selection(profile)? != prior
            || !canonical_dir(&stage).is_ok_and(|path| same_path(&path, &stage))
        {
            return Err(CHANGED.into());
        }
        fs::create_dir_all(profile).map_err(|_| "Не удалось создать папку профиля VORDA.")?;
        let pointer = serde_json::to_vec(&Locator {
            root: target.clone(),
        })
        .map_err(|_| "Не удалось сохранить путь к библиотеке.")?;
        publish_directory(&stage, &target)
            .map_err(|error| format!("Не удалось открыть новую библиотеку. {error}"))?;
        // If writing the pointer fails, both complete copies remain recoverable.
        atomic_write(profile, LOCATOR, &pointer).map_err(|_| {
            "Не удалось переключить папку данных. Старая библиотека по-прежнему доступна."
        })?;
        progress.phase = "cleanup";
        progress.cleaned = Some(0);
        progress.cleanup_total = Some(entries.len());
        on_progress(progress.clone());
        let leftover = remove_verified(
            &source,
            profile,
            &entries,
            &hashes,
            &mut buffer,
            |cleaned| {
                progress.cleaned = Some(cleaned);
                if updated.elapsed() >= Duration::from_millis(160) || cleaned == entries.len() {
                    on_progress(progress.clone());
                    updated = Instant::now();
                }
            },
        );
        let warning = if leftover { LEFTOVER } else { "" };
        if leftover {
            let _ = atomic_write(profile, CLEANUP_WARNING, warning.as_bytes());
        } else {
            let _ = fs::remove_file(profile.join(CLEANUP_WARNING));
        }
        progress.phase = "done";
        progress.cleanup_warning = Some(warning.into());
        on_progress(progress);
        Ok(MigrateResult {
            ok: true,
            root: target,
            cleanup_warning: warning.into(),
        })
    })();
    if canonical_dir(&stage).is_ok_and(|canonical| {
        canonical
            .parent()
            .is_some_and(|directory| same_path(directory, &parent))
            && same_path(&canonical, &stage)
            && canonical
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with(".vorda-moving-"))
    }) {
        let _ = fs::remove_dir_all(&stage);
    }
    result
}

/// Первый запуск (ТЗ §7.4): игрок выбирает диск, данные будут в `X:\VORDA`.
/// Доступно, только пока в профиле нет ни данных старого лаунчера, ни выбранного пути.
pub fn choose(profile: &Path, drive: &Path) -> Result<PathBuf, String> {
    let current = info(profile)?;
    if !current.needs_choice {
        return Err("Папка данных уже выбрана. Для смены используй перенос библиотеки.".into());
    }
    if !current.drives.iter().any(|candidate| candidate.root == drive) {
        return Err("Выбери диск из списка.".into());
    }
    if free_space(drive).is_some_and(|free| free < 2 * 1024 * 1024 * 1024) {
        return Err("На этом диске меньше 2 ГБ свободного места. Выбери другой.".into());
    }
    let system_drive = std::env::var_os("SystemDrive").map(|d| PathBuf::from(format!("{}\\", d.to_string_lossy())));
    // На системном диске оставляем данные в профиле, как в старом лаунчере: так переносить их потом не нужно.
    let target = if system_drive.as_deref().is_some_and(|sys| same_path(sys, drive)) {
        profile.to_path_buf()
    } else {
        choose_target(profile, drive)?
    };
    fs::create_dir_all(&target).map_err(|_| format!("Не удалось создать папку {}.", target.display()))?;
    // Новая папка на другом диске — только для текущего пользователя (папка в профиле и так закрыта).
    if target != profile {
        lock_down(&target).map_err(|_| "Не удалось закрыть папку данных от других пользователей ПК. Выбери другой диск.")?;
    }
    fs::create_dir_all(profile).map_err(|_| "Не удалось создать папку профиля VORDA.")?;
    let canonical = canonical_dir(&target)?;
    let pointer = serde_json::to_vec(&Locator { root: canonical.clone() })
        .map_err(|_| "Не удалось сохранить путь к библиотеке.")?;
    atomic_write(profile, LOCATOR, &pointer).map_err(|_| "Не удалось сохранить выбор диска.")?;
    Ok(canonical)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Аудит R2-6: папка данных закрыта от других пользователей ПК (нет «Все», «Пользователи», «Прошедшие проверку»).
    #[cfg(windows)]
    #[test]
    fn data_folder_is_closed_to_other_users() {
        let base = tempfile::tempdir().unwrap();
        let root = base.path().join("VORDA");
        fs::create_dir_all(&root).unwrap();
        lock_down(&root).unwrap();
        // PSModulePath от PowerShell 7 (раннеры GitHub) не даёт старому powershell.exe загрузить Get-Acl (CI 27.11)
        let out = std::process::Command::new("powershell")
            .env_remove("PSModulePath")
            .args([
                "-NoProfile",
                "-Command",
                &format!("(Get-Acl -LiteralPath '{}').GetAccessRules($true,$true,[Security.Principal.SecurityIdentifier]) | % {{ $_.IdentityReference.Value }}", root.display()),
            ])
            .output()
            .unwrap();
        let sids = String::from_utf8_lossy(&out.stdout);
        // Пустой вывод — PowerShell не прочитал ACL: показываем почему (на раннере GitHub 27.11 вывод был пуст)
        let why = String::from_utf8_lossy(&out.stderr);
        assert!(!sids.trim().is_empty(), "Get-Acl ничего не вернул (код {:?}): {why}", out.status.code());
        for foreign in ["S-1-5-11", "S-1-5-32-545", "S-1-1-0"] {
            assert!(!sids.contains(foreign), "{foreign} в ACL: {sids}");
        }
        assert!(sids.contains("S-1-5-18"), "SYSTEM должен остаться: {sids}");
        // Владелец по-прежнему может писать.
        fs::write(root.join("probe.txt"), b"ok").unwrap();
    }

    struct Sample {
        root: tempfile::TempDir,
        profile: PathBuf,
        parent: PathBuf,
        save: PathBuf,
    }

    impl Sample {
        fn new() -> Self {
            let root = tempfile::tempdir().unwrap();
            let root_path = regular_path(fs::canonicalize(root.path()).unwrap());
            let profile = root_path.join("profile");
            let parent = root_path.join("диск");
            let save = profile
                .join("instances")
                .join("example")
                .join("saves")
                .join("world")
                .join("level.dat");
            fs::create_dir_all(save.parent().unwrap()).unwrap();
            fs::create_dir(&parent).unwrap();
            fs::write(&save, vec![26; 512 * 1024]).unwrap();
            fs::write(profile.join("account.bin"), b"fixture").unwrap();
            fs::write(profile.join("user-note.txt"), b"untouched").unwrap();
            Self {
                root,
                profile,
                parent,
                save,
            }
        }

        fn save_under(&self, target: &Path) -> PathBuf {
            target.join(self.save.strip_prefix(&self.profile).unwrap())
        }
    }

    #[test]
    fn reads_the_electron_locator_and_recovers_when_the_disk_returns() {
        let sample = Sample::new();
        let custom = sample.parent.join("VORDA");
        assert_eq!(resolve(&sample.profile).unwrap(), sample.profile);
        let pointer = &sample.profile.join(LOCATOR);
        let raw = serde_json::json!({ "root": custom }).to_string();
        fs::write(pointer, &raw).unwrap();
        let status = info(&sample.profile).unwrap();
        assert!(!status.available);
        assert_eq!(status.root, custom);
        assert!(resolve(&sample.profile).unwrap_err().contains("VORDA"));
        assert_eq!(fs::read_to_string(pointer).unwrap(), raw);
        fs::create_dir(&custom).unwrap();
        assert_eq!(resolve(&sample.profile).unwrap(), custom);
        assert!(info(&sample.profile).unwrap().available);
        fs::write(pointer, b"{}").unwrap();
        assert!(resolve(&sample.profile).is_err());
    }

    #[test]
    fn move_uses_a_new_folder_and_switches_only_after_copy_and_verification() {
        let sample = Sample::new();
        let occupied = sample.parent.join("VORDA");
        fs::create_dir(&occupied).unwrap();
        fs::write(occupied.join("existing.txt"), b"existing").unwrap();
        let save = fs::read(&sample.save).unwrap();
        let mut progress = Vec::new();
        let result = migrate(&sample.profile, &sample.parent, |update| {
            if update.phase == "copy" || update.phase == "verify" {
                assert_eq!(resolve(&sample.profile).unwrap(), sample.profile);
            }
            progress.push(update);
        })
        .unwrap();
        assert!(result.ok);
        assert_eq!(result.root, sample.parent.join("VORDA (2)"));
        assert_eq!(result.root, resolve(&sample.profile).unwrap());
        assert_eq!(fs::read(sample.save_under(&result.root)).unwrap(), save);
        assert_eq!(
            fs::read(occupied.join("existing.txt")).unwrap(),
            b"existing"
        );
        assert_eq!(
            fs::read(sample.profile.join("account.bin")).unwrap(),
            b"fixture"
        );
        assert_eq!(
            fs::read(sample.profile.join("user-note.txt")).unwrap(),
            b"untouched"
        );
        assert!(!sample.save.exists());
        assert!(!result.root.join("account.bin").exists());
        assert_eq!(progress.first().unwrap().phase, "scan");
        assert!(progress.iter().any(|update| update.phase == "cleanup"));
        assert_eq!(progress.last().unwrap().phase, "done");
        assert_eq!(progress.last().unwrap().bytes_copied, 512 * 1024);
        assert_eq!(
            progress.last().unwrap().done,
            progress.last().unwrap().total
        );
        assert!(progress.windows(2).all(|pair| pair[0].done <= pair[1].done));
    }

    #[test]
    fn changed_source_during_verification_never_commits_and_cleans_stage() {
        let sample = Sample::new();
        let mut changed = false;
        let result = migrate(&sample.profile, &sample.parent, |progress| {
            if progress.phase == "verify" && !changed {
                fs::write(&sample.save, b"new world save").unwrap();
                changed = true;
            }
        });
        assert_eq!(result.unwrap_err(), CHANGED);
        assert!(changed);
        assert_eq!(resolve(&sample.profile).unwrap(), sample.profile);
        assert_eq!(fs::read(&sample.save).unwrap(), b"new world save");
        assert!(fs::read_dir(&sample.parent).unwrap().next().is_none());
    }

    #[test]
    fn cleanup_protects_saves_written_after_commit() {
        let sample = Sample::new();
        let added = sample.save.with_file_name("new.dat");
        let old = fs::read(&sample.save).unwrap();
        let result = migrate(&sample.profile, &sample.parent, |progress| {
            if progress.phase == "cleanup" && progress.cleaned == Some(0) {
                fs::write(&added, b"new save").unwrap();
                fs::write(&sample.save, b"saved after commit").unwrap();
            }
        })
        .unwrap();
        assert_eq!(fs::read(added).unwrap(), b"new save");
        assert_eq!(fs::read(&sample.save).unwrap(), b"saved after commit");
        assert_eq!(fs::read(sample.save_under(&result.root)).unwrap(), old);
        assert_eq!(info(&sample.profile).unwrap().cleanup_warning, LEFTOVER);
    }

    #[test]
    fn second_move_replaces_the_locator_and_leaves_the_profile() {
        let sample = Sample::new();
        let first = migrate(&sample.profile, &sample.parent, |_| {}).unwrap();
        let another = sample.root.path().join("another-volume");
        fs::create_dir(&another).unwrap();
        let second = migrate(&sample.profile, &another, |_| {}).unwrap();
        assert_eq!(resolve(&sample.profile).unwrap(), second.root);
        assert!(!first.root.exists());
        assert!(sample.save_under(&second.root).is_file());
        assert_eq!(
            fs::read(sample.profile.join("account.bin")).unwrap(),
            b"fixture"
        );
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "requires a writable fixture parent on another volume"]
    fn windows_move_between_volumes() {
        let sample = Sample::new();
        let destination =
            std::env::var_os("VORDA_STORAGE_SMOKE_DEST").expect("temporary destination parent");
        let fixture = tempfile::tempdir_in(destination).unwrap();
        let parent = canonical_dir(fixture.path()).unwrap();
        assert_ne!(
            sample.profile.components().next(),
            parent.components().next(),
            "the fixture destination must be on a different volume",
        );
        for relative in [
            "java/release",
            "minecraft/versions/manifest.json",
            "instances/example/mods/fixture.jar",
        ] {
            let path = sample.profile.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, relative).unwrap();
        }
        let result = migrate(&sample.profile, &parent, |_| {}).unwrap();
        assert!(sample.save_under(&result.root).is_file());
        for relative in [
            "java/release",
            "minecraft/versions/manifest.json",
            "instances/example/mods/fixture.jar",
        ] {
            assert_eq!(
                fs::read_to_string(result.root.join(relative)).unwrap(),
                relative
            );
            assert!(!sample.profile.join(relative).exists());
        }
        let selected = resolve(&sample.profile).unwrap();
        assert_eq!(selected, result.root);
        fs::write(selected.join("instances/example/mods/new.jar"), b"fixture").unwrap();
        assert!(selected.join("instances/example/mods/new.jar").is_file());
        assert!(!sample
            .profile
            .join("instances/example/mods/new.jar")
            .exists());
    }

    #[cfg(windows)]
    #[test]
    fn junction_cannot_redirect_source_or_published_locator() {
        let sample = Sample::new();
        let external = tempfile::tempdir().unwrap();
        fs::write(external.path().join("outside"), b"outside").unwrap();
        let shortcut = sample.profile.join("instances").join("unsafe");
        let run = std::process::Command::new("cmd.exe")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(&shortcut)
            .arg(external.path())
            .output()
            .unwrap();
        assert!(run.status.success(), "{:?}", run);
        assert!(migrate(&sample.profile, &sample.parent, |_| {})
            .unwrap_err()
            .contains("ссылка"));
        assert_eq!(
            fs::read(external.path().join("outside")).unwrap(),
            b"outside"
        );
        let raw = serde_json::json!({ "root": shortcut }).to_string();
        fs::write(sample.profile.join(LOCATOR), raw).unwrap();
        assert!(resolve(&sample.profile).is_err());
        fs::remove_dir(&shortcut).unwrap();
    }
}
