//! Быстрый перенос файлов: пул потоков, ограниченный по диску (крупные файлы — не больше двух сразу),
//! жёсткие ссылки для неизменяемых файлов на том же диске, системное копирование (CopyFileEx на Windows —
//! на ReFS/Dev Drive это клонирование блоков; FICLONE и copy_file_range на Linux — reflink на btrfs/xfs),
//! запись через `*.vorda-part` и переименование, проверка размера, SHA-1 для jar, отмена и продолжение
//! (готовый файл того же размера и времени изменения пропускается). Источник только читается.
use crate::util::Cancel;
use sha1::{Digest, Sha1};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

pub const BIG: u64 = 32 * 1024 * 1024;
const CHUNK: usize = 1024 * 1024;
pub const PART: &str = ".vorda-part";

#[derive(Clone, Debug)]
pub struct Task {
    /// Путь внутри сборки (для сообщений игроку).
    pub rel: String,
    pub src: PathBuf,
    pub dst: PathBuf,
    pub size: u64,
    pub mtime: Option<SystemTime>,
    /// Можно жёсткой ссылкой (неизменяемый jar/zip/png на том же томе).
    pub link: bool,
    /// Сверить SHA-1 копии с источником (jar).
    pub hash: bool,
}

#[derive(Default)]
pub struct Counters {
    pub files: AtomicU64,
    pub bytes: AtomicU64,
    pub linked: AtomicU64,
    pub reused: AtomicU64,
}

#[derive(Debug, Default)]
pub struct Report {
    /// (файл, причина) — источник занят, исчез или менялся во время переноса.
    pub failed: Vec<(String, String)>,
    /// Дальше копировать нельзя: кончилось место, нет доступа к папке VORDA.
    pub fatal: Option<String>,
    pub canceled: bool,
}

/// Сколько потоков: системное копирование упирается в диск, а не в процессор — больше 8 не нужно.
pub fn workers() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(2, 8)
}

pub fn run(tasks: &[Task], workers: usize, cancel: &Cancel, counters: &Counters) -> Report {
    let (big, small): (Vec<usize>, Vec<usize>) = (0..tasks.len()).partition(|&i| tasks[i].size >= BIG && !tasks[i].link);
    let (big_at, small_at) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let stop = AtomicBool::new(false);
    let failed = Mutex::new(Vec::new());
    let fatal = Mutex::new(None::<String>);
    let workers = workers.max(1);
    let big_workers = workers.min(2);
    std::thread::scope(|s| {
        for w in 0..workers {
            let (big, small, big_at, small_at, stop, failed, fatal) = (&big, &small, &big_at, &small_at, &stop, &failed, &fatal);
            s.spawn(move || loop {
                if stop.load(Ordering::Relaxed) || cancel.is_canceled() {
                    return;
                }
                let next = if w < big_workers {
                    take(big, big_at).or_else(|| take(small, small_at))
                } else {
                    take(small, small_at)
                };
                let Some(i) = next else { return };
                match one(&tasks[i], cancel, counters) {
                    Ok(()) => {}
                    Err(Fail::Canceled) => return,
                    Err(Fail::Source(why)) => failed.lock().unwrap().push((tasks[i].rel.clone(), why)),
                    Err(Fail::Fatal(why)) => {
                        stop.store(true, Ordering::Relaxed);
                        fatal.lock().unwrap().get_or_insert(why);
                        return;
                    }
                }
            });
        }
    });
    Report { failed: failed.into_inner().unwrap(), fatal: fatal.into_inner().unwrap(), canceled: cancel.is_canceled() }
}

fn take(list: &[usize], at: &AtomicUsize) -> Option<usize> {
    let i = at.fetch_add(1, Ordering::Relaxed);
    list.get(i).copied()
}

#[derive(Debug)]
enum Fail {
    Canceled,
    Source(String),
    Fatal(String),
}

fn no_space(e: &io::Error) -> bool {
    // ERROR_DISK_FULL 112, ERROR_HANDLE_DISK_FULL 39 (Windows); ENOSPC 28, EDQUOT 122 (Linux)
    matches!(e.raw_os_error(), Some(112 | 39)) && cfg!(windows) || matches!(e.raw_os_error(), Some(28 | 122)) && !cfg!(windows)
}

fn target_error(e: io::Error) -> Fail {
    if no_space(&e) {
        Fail::Fatal("На диске VORDA закончилось место. Освободи место и нажми «Продолжить» — скопированное не потеряется.".into())
    } else {
        Fail::Fatal(format!("Не удалось записать в папку VORDA: {e}"))
    }
}

fn same_time(a: Option<SystemTime>, b: Option<SystemTime>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.duration_since(b).or_else(|_| b.duration_since(a)).is_ok_and(|d| d <= Duration::from_secs(2)),
        _ => false,
    }
}

fn part_path(dst: &Path) -> PathBuf {
    let mut name = dst.file_name().unwrap_or_default().to_os_string();
    name.push(PART);
    dst.with_file_name(name)
}

fn one(t: &Task, cancel: &Cancel, c: &Counters) -> Result<(), Fail> {
    if cancel.is_canceled() {
        return Err(Fail::Canceled);
    }
    // Продолжение после обрыва: готовый файл уже на месте
    if let Ok(m) = fs::symlink_metadata(&t.dst) {
        if m.is_file() && m.len() == t.size && (same_time(m.modified().ok(), t.mtime) || t.link && same_file(&t.src, &t.dst)) {
            c.files.fetch_add(1, Ordering::Relaxed);
            c.bytes.fetch_add(t.size, Ordering::Relaxed);
            c.reused.fetch_add(t.size, Ordering::Relaxed);
            return Ok(());
        }
        fs::remove_file(&t.dst).map_err(target_error)?;
    }
    if t.link && fs::hard_link(&t.src, &t.dst).is_ok() {
        if fs::metadata(&t.dst).is_ok_and(|m| m.len() == t.size) {
            c.files.fetch_add(1, Ordering::Relaxed);
            c.bytes.fetch_add(t.size, Ordering::Relaxed);
            c.linked.fetch_add(t.size, Ordering::Relaxed);
            return Ok(());
        }
        let _ = fs::remove_file(&t.dst);
    }
    let mut last = None;
    for _ in 0..2 {
        match attempt(t, cancel, c) {
            Ok(()) => {
                c.files.fetch_add(1, Ordering::Relaxed);
                return Ok(());
            }
            Err(Fail::Source(why)) => last = Some(why),
            Err(other) => return Err(other),
        }
    }
    Err(Fail::Source(last.unwrap_or_default()))
}

/// Одна попытка: копия в `*.vorda-part`, проверка, время изменения как у источника, переименование.
fn attempt(t: &Task, cancel: &Cancel, c: &Counters) -> Result<(), Fail> {
    let part = part_path(&t.dst);
    let _ = fs::remove_file(&part);
    let counted = AtomicU64::new(0);
    let add = |n: u64| {
        counted.fetch_add(n, Ordering::Relaxed);
        c.bytes.fetch_add(n, Ordering::Relaxed);
    };
    let undo = |r: Fail| {
        c.bytes.fetch_sub(counted.load(Ordering::Relaxed), Ordering::Relaxed);
        let _ = fs::remove_file(&part);
        r
    };
    let result = if t.hash { copy_hashed(&t.src, &part, cancel, &add) } else { copy_native(&t.src, &part, cancel, &add) };
    if let Err(f) = result {
        return Err(undo(f));
    }
    // Размер: и с планом, и с тем, что лежит в источнике сейчас (мир мог писаться во время переноса)
    let now = fs::metadata(&t.src).map(|m| m.len()).ok();
    let got = fs::metadata(&part).map(|m| m.len()).ok();
    if got != Some(t.size) || now != Some(t.size) {
        return Err(undo(Fail::Source("файл менялся во время переноса".into())));
    }
    if let Some(mtime) = t.mtime {
        if let Err(e) = File::options().write(true).open(&part).and_then(|f| f.set_modified(mtime)) {
            return Err(undo(target_error(e)));
        }
    }
    if let Err(e) = fs::rename(&part, &t.dst) {
        return Err(undo(target_error(e)));
    }
    Ok(())
}

fn source_error(e: &io::Error) -> Fail {
    let why = match e.kind() {
        io::ErrorKind::NotFound => "файл пропал во время переноса".to_string(),
        io::ErrorKind::PermissionDenied => "нет доступа — файл занят другой программой".to_string(),
        _ if matches!(e.raw_os_error(), Some(32 | 33)) && cfg!(windows) => "файл занят другой программой (закрой игру и другой лаунчер)".to_string(),
        _ => format!("не читается ({e})"),
    };
    Fail::Source(why)
}

/// Ошибка копирования: если источник открывается — виновата папка VORDA (место, доступ).
fn classify(src: &Path, e: io::Error) -> Fail {
    if no_space(&e) {
        return target_error(e);
    }
    match File::open(src) {
        Ok(_) => target_error(e),
        Err(se) => source_error(&se),
    }
}

/// Копия с SHA-1 на лету и проверкой записанного файла (для jar: битый мод — непонятный вылет игры).
fn copy_hashed(src: &Path, dst: &Path, cancel: &Cancel, add: &dyn Fn(u64)) -> Result<(), Fail> {
    let mut input = File::open(src).map_err(|e| source_error(&e))?;
    let mut output = File::options().write(true).create_new(true).open(dst).map_err(target_error)?;
    let mut buf = vec![0u8; CHUNK];
    let mut digest = Sha1::new();
    loop {
        if cancel.is_canceled() {
            return Err(Fail::Canceled);
        }
        let n = input.read(&mut buf).map_err(|e| source_error(&e))?;
        if n == 0 {
            break;
        }
        digest.update(&buf[..n]);
        output.write_all(&buf[..n]).map_err(target_error)?;
        add(n as u64);
    }
    output.flush().map_err(target_error)?;
    drop(output);
    let want = digest.finalize();
    let got = sha1_file(dst).map_err(target_error)?;
    if got[..] != want[..] {
        return Err(Fail::Source("копия не совпала с оригиналом по SHA-1".into()));
    }
    Ok(())
}

pub fn sha1_file(path: &Path) -> io::Result<[u8; 20]> {
    let mut f = File::open(path)?;
    let mut buf = vec![0u8; CHUNK];
    let mut d = Sha1::new();
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        d.update(&buf[..n]);
    }
    Ok(d.finalize().into())
}

/// Обычное поблочное копирование (запасной путь не на Windows).
#[cfg_attr(windows, allow(dead_code))]
fn copy_chunks(input: &mut File, output: &mut File, src: &Path, cancel: &Cancel, add: &dyn Fn(u64)) -> Result<(), Fail> {
    let mut buf = vec![0u8; CHUNK];
    loop {
        if cancel.is_canceled() {
            return Err(Fail::Canceled);
        }
        let n = input.read(&mut buf).map_err(|e| classify(src, e))?;
        if n == 0 {
            return Ok(());
        }
        output.write_all(&buf[..n]).map_err(target_error)?;
        add(n as u64);
    }
}

#[cfg(windows)]
fn copy_native(src: &Path, dst: &Path, cancel: &Cancel, add: &dyn Fn(u64)) -> Result<(), Fail> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::Storage::FileSystem::{CopyFileExW, COPY_FILE_FAIL_IF_EXISTS, PROGRESS_CANCEL, PROGRESS_CONTINUE};

    struct Ctx<'a> {
        cancel: &'a Cancel,
        add: &'a dyn Fn(u64),
        last: u64,
    }
    unsafe extern "system" fn progress(_total: i64, done: i64, _ss: i64, _sd: i64, _n: u32, _r: u32, _a: HANDLE, _b: HANDLE, data: *const core::ffi::c_void) -> u32 {
        // SAFETY: data — указатель на Ctx из copy_native, живой всё время вызова CopyFileExW (тот же поток).
        let ctx = unsafe { &mut *(data as *mut Ctx) };
        let done = done.max(0) as u64;
        if done > ctx.last {
            (ctx.add)(done - ctx.last);
            ctx.last = done;
        }
        if ctx.cancel.is_canceled() { PROGRESS_CANCEL } else { PROGRESS_CONTINUE }
    }
    let wide = |p: &Path| p.as_os_str().encode_wide().chain(Some(0)).collect::<Vec<u16>>();
    let (from, to) = (wide(src), wide(dst));
    let mut ctx = Ctx { cancel, add, last: 0 };
    // SAFETY: строки завершены нулём; ctx живёт до возврата; флаг отмены не используется (null).
    let ok = unsafe { CopyFileExW(from.as_ptr(), to.as_ptr(), Some(progress), &mut ctx as *mut Ctx as *const _, std::ptr::null_mut(), COPY_FILE_FAIL_IF_EXISTS) };
    if ok != 0 {
        return Ok(());
    }
    let e = io::Error::last_os_error();
    if cancel.is_canceled() || e.raw_os_error() == Some(1235) {
        return Err(Fail::Canceled);
    }
    Err(classify(src, e))
}

#[cfg(not(windows))]
fn copy_native(src: &Path, dst: &Path, cancel: &Cancel, add: &dyn Fn(u64)) -> Result<(), Fail> {
    let mut input = File::open(src).map_err(|e| source_error(&e))?;
    let mut output = File::options().write(true).create_new(true).open(dst).map_err(target_error)?;
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsRawFd;
        const FICLONE: u64 = 0x4004_9409;
        // SAFETY: оба дескриптора открыты; FICLONE делит блоки файла (reflink), память процесса не трогает.
        if unsafe { libc::ioctl(output.as_raw_fd(), FICLONE as _, input.as_raw_fd()) } == 0 {
            add(input.metadata().map(|m| m.len()).unwrap_or(0));
            return Ok(());
        }
        let mut first = true;
        loop {
            if cancel.is_canceled() {
                return Err(Fail::Canceled);
            }
            // SAFETY: смещения null — копирование с текущих позиций файлов.
            let n = unsafe { libc::copy_file_range(input.as_raw_fd(), std::ptr::null_mut(), output.as_raw_fd(), std::ptr::null_mut(), 8 * 1024 * 1024, 0) };
            if n > 0 {
                add(n as u64);
                first = false;
                continue;
            }
            if n == 0 {
                return Ok(());
            }
            let e = io::Error::last_os_error();
            if first && matches!(e.raw_os_error(), Some(libc::ENOSYS | libc::EXDEV | libc::EINVAL | libc::EOPNOTSUPP | libc::EPERM)) {
                break;
            }
            return Err(classify(src, e));
        }
    }
    copy_chunks(&mut input, &mut output, src, cancel, add)
}

#[cfg(windows)]
fn same_file(a: &Path, b: &Path) -> bool {
    // для пропуска при продолжении достаточно совпадения размера: время у ссылки то же, что у источника
    fs::metadata(a).ok().zip(fs::metadata(b).ok()).is_some_and(|(x, y)| x.len() == y.len() && same_time(x.modified().ok(), y.modified().ok()))
}

#[cfg(not(windows))]
fn same_file(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    fs::metadata(a).ok().zip(fs::metadata(b).ok()).is_some_and(|(x, y)| x.dev() == y.dev() && x.ino() == y.ino())
}
