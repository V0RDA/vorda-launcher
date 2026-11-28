//! Сведения о компьютере и вызовы Проводника/браузера.
use crate::util::Res;
use serde::Serialize;
use std::path::Path;
use std::sync::OnceLock;

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    pub ram_mb: u64,
    pub free_ram_mb: u64,
    pub max_heap_mb: u64,
    pub cpu_threads: usize,
    pub cpu_name: String,
    pub gpu_name: String,
    /// L12: все видеокарты (встроенная и дискретная) и та, на которой пойдёт игра при автовыборе мощной.
    pub gpus: Vec<crate::platform::sysinfo::GpuAdapter>,
    pub game_gpu: crate::platform::sysinfo::GpuChoice,
    pub os: String,
    pub weak: bool,
    /// `windows` | `macos` | `linux` — для текстов интерфейса («Проводник»/Finder) и платформенных пунктов.
    pub platform: String,
    /// Где хранится вход: `dpapi` | `keychain` | `secret-service` | `encrypted-file` | `unknown` (platform::secrets).
    pub secret_storage: String,
    /// Предупреждение игроку, если вход хранится не в системном хранилище (Linux без Secret Service).
    pub secret_warning: Option<String>,
}

#[cfg(windows)]
fn secret_storage() -> (String, Option<String>) {
    ("dpapi".into(), None)
}

#[cfg(not(windows))]
fn secret_storage() -> (String, Option<String>) {
    let backend = serde_json::to_value(crate::platform::secrets::backend()).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default();
    (backend, crate::platform::secrets::warning())
}

/// Потолок памяти для игры: RAM − 2 ГБ (ТЗ), но не меньше 1 ГБ.
pub fn max_heap(ram_mb: u64) -> u64 {
    ram_mb.saturating_sub(2048).max(1024)
}

#[cfg(windows)]
pub fn memory_mb() -> (u64, u64) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: структура инициализирована, размер указан.
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        return (8192, 4096);
    }
    (status.ullTotalPhys / (1024 * 1024), status.ullAvailPhys / (1024 * 1024))
}

#[cfg(not(windows))]
pub fn memory_mb() -> (u64, u64) {
    crate::platform::sysinfo::memory_mb().unwrap_or((8192, 4096))
}

pub fn threads() -> usize {
    std::thread::available_parallelism().map(usize::from).unwrap_or(4)
}

#[cfg(windows)]
fn registry_string(key: &str, value: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (key, value) = (wide(key), wide(value));
    let mut buffer = vec![0u16; 512];
    let mut size = (buffer.len() * 2) as u32;
    // SAFETY: буфер и размер согласованы; строка завершается нулём.
    let status = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buffer.as_mut_ptr().cast(), &mut size)
    };
    if status != 0 {
        return None;
    }
    let len = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..len]).trim().to_string()).filter(|s| !s.is_empty())
}

#[cfg(windows)]
fn gpu_name() -> String {
    use windows_sys::Win32::Graphics::Gdi::{EnumDisplayDevicesW, DISPLAY_DEVICEW};
    let mut names = Vec::new();
    for index in 0..8 {
        let mut device = DISPLAY_DEVICEW { cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32, ..unsafe { std::mem::zeroed() } };
        // SAFETY: cb задан, структура обнулена.
        if unsafe { EnumDisplayDevicesW(std::ptr::null(), index, &mut device, 0) } == 0 {
            break;
        }
        let len = device.DeviceString.iter().position(|c| *c == 0).unwrap_or(device.DeviceString.len());
        let name = String::from_utf16_lossy(&device.DeviceString[..len]).trim().to_string();
        if !name.is_empty() && !names.contains(&name) && !name.contains("Basic Render") {
            names.push(name);
        }
    }
    // L12 (скрин 20): дискретная важнее встроенной; «AMD Radeon(TM) Graphics» — встроенная. Дискретную без экрана
    // EnumDisplayDevices не видит — её находим в реестре (platform::sysinfo::gpu_adapters).
    if let Some(gpu) = crate::platform::sysinfo::game_gpu(gpus()) {
        return gpu.name.clone();
    }
    names.sort_by_key(|n| !crate::platform::sysinfo::is_discrete(n, 0));
    names.into_iter().next().unwrap_or_default()
}

#[cfg(windows)]
fn os_name() -> String {
    const KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let product = registry_string(KEY, "ProductName").unwrap_or_else(|| "Windows".into());
    // Windows 11 по-прежнему пишет «Windows 10» в ProductName — уточняем по номеру сборки.
    let build: u32 = registry_string(KEY, "CurrentBuildNumber").and_then(|b| b.parse().ok()).unwrap_or(0);
    let product = if build >= 22000 { product.replace("Windows 10", "Windows 11") } else { product };
    match registry_string(KEY, "DisplayVersion") {
        Some(version) => format!("{product} {version}"),
        None => product,
    }
}

#[cfg(windows)]
fn cpu_name() -> String {
    registry_string(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString").unwrap_or_default()
}

// macOS/Linux: sysctl, /proc, /etc/os-release, рендерер OpenGL (platform::sysinfo).
#[cfg(not(windows))]
fn cpu_name() -> String {
    crate::platform::sysinfo::cpu_name()
}
#[cfg(not(windows))]
fn gpu_name() -> String {
    crate::platform::sysinfo::gpu_name()
}
#[cfg(not(windows))]
fn os_name() -> String {
    crate::platform::sysinfo::os_name()
}

/// Видеокарты компьютера — один раз за запуск лаунчера.
pub fn gpus() -> &'static [crate::platform::sysinfo::GpuAdapter] {
    static GPUS: OnceLock<Vec<crate::platform::sysinfo::GpuAdapter>> = OnceLock::new();
    GPUS.get_or_init(crate::platform::sysinfo::gpu_adapters)
}

/// Неизменные сведения считаем один раз.
fn static_info() -> &'static (String, String, String) {
    static INFO: OnceLock<(String, String, String)> = OnceLock::new();
    INFO.get_or_init(|| {
        let cpu = cpu_name();
        (cpu.split_whitespace().collect::<Vec<_>>().join(" "), gpu_name(), os_name())
    })
}

pub fn info() -> SystemInfo {
    let (ram, free) = memory_mb();
    let threads = threads();
    let (cpu, gpu, os) = static_info().clone();
    let (secret_storage, secret_warning) = secret_storage();
    SystemInfo {
        platform: match crate::platform::OS {
            crate::platform::Os::Windows => "windows",
            crate::platform::Os::MacOs => "macos",
            crate::platform::Os::Linux => "linux",
        }
        .into(),
        secret_storage,
        secret_warning,
        ram_mb: ram,
        free_ram_mb: free,
        max_heap_mb: max_heap(ram),
        cpu_threads: threads,
        cpu_name: cpu,
        gpu_name: gpu,
        gpus: gpus().to_vec(),
        game_gpu: crate::platform::sysinfo::choice_text(gpus(), true, false),
        os,
        weak: ram < 8 * 1024 - 512 || threads < 4,
    }
}

pub fn machine() -> crate::catalog::Machine {
    crate::catalog::Machine { ram_mb: memory_mb().0, threads: threads() }
}

#[cfg(windows)]
fn shell_open(target: &std::ffi::OsStr, verb: &str) -> Res<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let target: Vec<u16> = target.encode_wide().chain(Some(0)).collect();
    let verb: Vec<u16> = verb.encode_utf16().chain(Some(0)).collect();
    // SAFETY: строки завершены нулём; COM инициализируется и освобождается в этом же потоке.
    let result = unsafe {
        let com = CoInitializeEx(std::ptr::null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32);
        let status = ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), target.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
        if com >= 0 {
            CoUninitialize();
        }
        status as isize
    };
    if result > 32 { Ok(()) } else { Err("Windows не удалось открыть ссылку или папку.".into()) }
}

/// macOS — `open`, Linux — `xdg-open` (platform::open).
#[cfg(not(windows))]
fn shell_open(target: &std::ffi::OsStr, _verb: &str) -> Res<()> {
    crate::platform::open::open(target)
}

/// Открывает папку в Проводнике (папка должна существовать и не быть ссылкой).
pub fn open_folder(path: &Path) -> Res<()> {
    if !crate::util::real_dir(path) {
        return Err("Папка не найдена.".into());
    }
    shell_open(path.as_os_str(), "explore")
}

/// Белый список внешних адресов (BRIDGE §1).
pub fn external_allowed(url: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url) else { return false };
    if parsed.scheme() != "https" || !parsed.username().is_empty() || parsed.password().is_some() || parsed.port().is_some() {
        return false;
    }
    let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
    let path = parsed.path();
    matches!(host.as_str(), "playvorda.ru" | "www.playvorda.ru" | "t.me")
        || host.ends_with(".playvorda.ru")
        || (host == "www.microsoft.com" && path.starts_with("/link"))
        || host == "microsoft.com" && path.starts_with("/link")
        || host == "www.curseforge.com"
        || host == "curseforge.com"
        || host == "modrinth.com"
        || host == "www.minecraft.net"
        || host == "github.com" && path.starts_with("/V0RDA/")
}

pub fn open_external(url: &str) -> Res<()> {
    let target = external_target(url).ok_or("Эту ссылку лаунчер не открывает.")?;
    shell_open(std::ffi::OsStr::new(&target), "open")
}

/// What is handed to ShellExecute: the URL as `url` serialized it (spaces and quotes percent-encoded), not the
/// original text — a quote or a space could otherwise become an extra browser flag (security audit 19.11).
pub fn external_target(url: &str) -> Option<String> {
    if !external_allowed(url) {
        return None;
    }
    let parsed = url::Url::parse(url).ok()?;
    let text = parsed.as_str();
    (!text.contains([' ', '"', '\'', '\t', '\n', '\r', '^', '`'])).then(|| text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heap_cap_and_info() {
        assert_eq!(max_heap(16384), 14336);
        assert_eq!(max_heap(2048), 1024);
        let info = info();
        assert!(info.ram_mb > 0 && info.cpu_threads > 0);
    }

    #[test]
    fn external_whitelist() {
        for ok in ["https://playvorda.ru/legal/terms", "https://www.microsoft.com/link?otc=ABC", "https://www.curseforge.com/minecraft/mc-mods/x", "https://modrinth.com/mod/x"] {
            assert!(external_allowed(ok), "{ok}");
        }
        for bad in ["http://playvorda.ru", "https://playvorda.ru.evil.com", "https://www.microsoft.com/en-us", "file:///C:/Windows", "https://user@playvorda.ru/", "https://github.com/evil"] {
            assert!(!external_allowed(bad), "{bad}");
        }
    }

    /// Security audit 19.11: the shell gets the serialized URL, so a quote or space cannot add a browser flag.
    #[test]
    fn external_target_is_the_serialized_url() {
        let target = external_target("https://playvorda.ru/a\" --remote-debugging-port=9222 \"b").unwrap();
        assert!(!target.contains(' ') && !target.contains('"'), "{target}");
        assert!(target.starts_with("https://playvorda.ru/a%22%20--remote"), "{target}");
        assert_eq!(external_target("https://modrinth.com/mod/x").as_deref(), Some("https://modrinth.com/mod/x"));
        assert_eq!(external_target("file:///C:/Windows/System32/calc.exe"), None);
    }
}
