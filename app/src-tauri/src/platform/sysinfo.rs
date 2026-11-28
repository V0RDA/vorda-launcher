//! Сведения о ПК на Linux: память, процессор, видеокарта, название ОС (Windows — в system.rs).
//! Класс ПК («слабый») считает system.rs одинаково на всех ОС по памяти и потокам.
//! Видеокарту берём из строки рендерера OpenGL (её же видит Minecraft): «NVIDIA GeForce RTX 3060/PCIe/SSE2»,
//! «AMD Radeon RX 6600 (radeonsi, navi23, …)»; если GL не ответил — из драйвера/PCI.

#![cfg_attr(windows, allow(dead_code))]

/// `/proc/meminfo` → (всего, доступно) в МБ.
pub fn parse_meminfo(text: &str) -> Option<(u64, u64)> {
    let field = |name: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))
            .and_then(|rest| rest.split_whitespace().next()?.parse::<u64>().ok())
    };
    let total = field("MemTotal")?;
    let available = field("MemAvailable").or_else(|| Some(field("MemFree")? + field("Cached").unwrap_or(0)))?;
    Some((total / 1024, available / 1024))
}

/// `/proc/cpuinfo` → название процессора (x86: `model name`; ARM: `Model`/`Hardware`).
pub fn parse_cpuinfo(text: &str) -> Option<String> {
    ["model name", "Model", "Hardware", "cpu model"].iter().find_map(|key| {
        text.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            (name.trim() == *key).then(|| value.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|v| !v.is_empty())
        })
    })
}

/// `/etc/os-release` → «Ubuntu 24.04.1 LTS».
pub fn parse_os_release(text: &str) -> Option<String> {
    let value = |key: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
            .map(|v| v.trim().trim_matches('"').trim_matches('\'').to_string())
            .filter(|v| !v.is_empty())
    };
    value("PRETTY_NAME").or_else(|| Some(format!("{} {}", value("NAME")?, value("VERSION").unwrap_or_default()).trim().to_string()))
}

/// `/proc/driver/nvidia/gpus/*/information` → «NVIDIA GeForce RTX 3060».
pub fn parse_nvidia_information(text: &str) -> Option<String> {
    text.lines().find_map(|line| line.strip_prefix("Model:")).map(|m| m.trim().to_string()).filter(|m| !m.is_empty())
}

/// Строка рендерера OpenGL → название видеокарты без технических хвостов.
pub fn clean_renderer(renderer: &str) -> String {
    let mut name = renderer.trim();
    // «NVIDIA GeForce RTX 3060/PCIe/SSE2»
    if let Some((head, _)) = name.split_once('/') {
        name = head;
    }
    // «AMD Radeon RX 6600 (radeonsi, navi23, LLVM 17.0.6, DRM 3.54, 6.8.0)», «Mesa Intel(R) UHD Graphics 620 (KBL GT2)»
    if let Some(index) = name.find(" (") {
        let inside = &name[index..];
        if inside.contains(',') || inside.contains("LLVM") || inside.contains("DRM") || inside.contains("GT") {
            name = &name[..index];
        }
    }
    name.trim().trim_start_matches("Mesa ").trim().to_string()
}

/// PCI-код производителя видеокарты (`/sys/class/drm/card*/device/vendor`).
pub fn vendor_name(vendor: &str) -> Option<&'static str> {
    match vendor.trim().trim_start_matches("0x").to_ascii_lowercase().as_str() {
        "10de" => Some("NVIDIA"),
        "1002" | "1022" => Some("AMD"),
        "8086" => Some("Intel"),
        "106b" => Some("Apple"),
        "15ad" => Some("VMware SVGA"),
        "1af4" => Some("VirtIO GPU"),
        "1234" => Some("QEMU VGA"),
        "80ee" => Some("VirtualBox"),
        _ => None,
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::*;

    pub fn memory_mb() -> Option<(u64, u64)> {
        parse_meminfo(&std::fs::read_to_string("/proc/meminfo").ok()?)
    }

    pub fn cpu_name() -> String {
        std::fs::read_to_string("/proc/cpuinfo").ok().and_then(|t| parse_cpuinfo(&t)).unwrap_or_default()
    }

    pub fn os_name() -> String {
        ["/etc/os-release", "/usr/lib/os-release"]
            .iter()
            .find_map(|p| std::fs::read_to_string(p).ok().and_then(|t| parse_os_release(&t)))
            .unwrap_or_else(|| "Linux".into())
    }

    /// Без OpenGL: драйвер NVIDIA, затем производитель по PCI (дискретная — первой).
    pub fn gpu_fallback() -> String {
        if let Ok(dirs) = std::fs::read_dir("/proc/driver/nvidia/gpus") {
            for dir in dirs.flatten() {
                if let Some(name) = std::fs::read_to_string(dir.path().join("information")).ok().and_then(|t| parse_nvidia_information(&t)) {
                    return name;
                }
            }
        }
        let mut found: Vec<&'static str> = Vec::new();
        if let Ok(cards) = std::fs::read_dir("/sys/class/drm") {
            for card in cards.flatten() {
                let name = card.file_name().to_string_lossy().into_owned();
                if !name.starts_with("card") || name.contains('-') {
                    continue;
                }
                if let Some(vendor) = std::fs::read_to_string(card.path().join("device").join("vendor")).ok().and_then(|v| vendor_name(&v)) {
                    if !found.contains(&vendor) {
                        found.push(vendor);
                    }
                }
            }
        }
        found.sort_by_key(|v| !matches!(*v, "NVIDIA" | "AMD"));
        found.first().map(|v| v.to_string()).unwrap_or_default()
    }
}

#[cfg(all(unix, not(target_os = "linux")))]
mod imp {
    // macOS и прочие unix пока не поддерживаются: значения по умолчанию.
    pub fn memory_mb() -> Option<(u64, u64)> {
        None
    }
    pub fn cpu_name() -> String {
        String::new()
    }
    pub fn os_name() -> String {
        std::env::consts::OS.into()
    }
    pub fn gpu_fallback() -> String {
        String::new()
    }
}

#[cfg(not(windows))]
pub use imp::{cpu_name, gpu_fallback, memory_mb, os_name};

/// Видеокарта: рендерер OpenGL (проверка уже закэширована), иначе — по драйверу.
#[cfg(not(windows))]
pub fn gpu_name() -> String {
    let gl = crate::gl_check::info();
    let name = clean_renderer(&gl.renderer);
    if !gl.failed && !name.is_empty() && !gl.software { name } else { gpu_fallback() }
}

// ---------------------------------------------------------------------------------------------
// L12 (OWNER 22.11, скрин 20): дискретная видеокарта для Minecraft
// ---------------------------------------------------------------------------------------------
//
// На ноутбуках со встроенной и дискретной видеокартой Windows по умолчанию запускает javaw.exe на встроенной
// («AMD Radeon(TM) Graphics»). Экспорт NvOptimusEnablement / AmdPowerXpressRequestHighPerformance из javaw
// не сделать, поэтому — настройка самой Windows «Параметры → Дисплей → Графика»: значение
// HKCU\Software\Microsoft\DirectX\UserGpuPreferences\<полный путь к javaw.exe> = "GpuPreference=2;".
// Только HKCU — права администратора не нужны; выключается настройкой лаунчера «Игра на мощной видеокарте».

/// Видеокарта компьютера.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuAdapter {
    pub name: String,
    /// "NVIDIA" | "AMD" | "Intel" | "".
    pub vendor: String,
    /// Выделенная видеопамять, МБ (0 — неизвестно).
    pub vram_mb: u64,
    pub discrete: bool,
}

/// Производитель по названию видеокарты.
pub fn vendor_of(name: &str) -> &'static str {
    let n = name.to_ascii_lowercase();
    if ["nvidia", "geforce", "quadro", "rtx ", "gtx "].iter().any(|k| n.contains(k)) {
        "NVIDIA"
    } else if ["amd", "radeon", "firepro", "ati "].iter().any(|k| n.contains(k)) {
        "AMD"
    } else if ["intel", "iris", "uhd graphics", "hd graphics", "arc("].iter().any(|k| n.contains(k)) {
        "Intel"
    } else {
        ""
    }
}

/// Виртуальные и программные адаптеры: удалённый рабочий стол, ВМ, «Базовый видеоадаптер (Microsoft)».
fn virtual_adapter(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    ["basic render", "basic display", "microsoft", "virtual", "vmware", "virtualbox", "parsec", "remote", "indirect", "citrix", "spacedesk", "qxl", "virtio"]
        .iter()
        .any(|k| n.contains(k))
}

/// Дискретная ли видеокарта: по названию (надёжнее, чем по памяти — встроенным BIOS отдаёт до 4 ГБ),
/// у неизвестных — по выделенной памяти.
pub fn is_discrete(name: &str, vram_mb: u64) -> bool {
    if virtual_adapter(name) {
        return false;
    }
    let n = name.to_ascii_lowercase();
    let tokens: Vec<&str> = n.split(|c: char| !c.is_ascii_alphanumeric()).filter(|t| !t.is_empty()).collect();
    match vendor_of(name) {
        // У NVIDIA встроенных видеокарт для ПК нет.
        "NVIDIA" => true,
        // Встроенные AMD (APU) называются «… Graphics»: «Radeon(TM) Graphics», «Radeon Vega 8 Graphics»,
        // «Radeon RX Vega 10 Graphics», «Radeon 780M Graphics». Дискретные — «Radeon RX 6600», «Radeon Pro W6600».
        "AMD" => !tokens.contains(&"graphics"),
        // Intel: дискретные — Arc A/B-серии и Iris Xe MAX (DG1); «Arc(TM) Graphics» в Core Ultra — встроенная.
        "Intel" => {
            let series = tokens.iter().any(|t| t.len() >= 4 && (t.starts_with('a') || t.starts_with('b')) && t[1..].bytes().all(|b| b.is_ascii_digit()));
            (tokens.contains(&"arc") && series) || n.contains("iris xe max") || tokens.contains(&"dg1")
        }
        _ => vram_mb >= 2048,
    }
}

pub fn adapter(name: &str, vram_mb: u64) -> GpuAdapter {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    GpuAdapter { vendor: vendor_of(&name).into(), discrete: is_discrete(&name, vram_mb), vram_mb, name }
}

/// На какой видеокарте пойдёт игра: дискретная с наибольшей памятью, иначе первая настоящая.
pub fn game_gpu(adapters: &[GpuAdapter]) -> Option<&GpuAdapter> {
    adapters.iter().filter(|a| a.discrete).max_by_key(|a| a.vram_mb).or_else(|| adapters.iter().find(|a| !virtual_adapter(&a.name)))
}

/// Ноутбук или ПК с двумя видеокартами: есть и встроенная, и дискретная — тут Windows может выбрать не ту.
pub fn hybrid(adapters: &[GpuAdapter]) -> bool {
    adapters.iter().any(|a| a.discrete) && adapters.iter().any(|a| !a.discrete && !virtual_adapter(&a.name))
}

/// Значение «Высокая производительность» в UserGpuPreferences.
pub const HIGH_PERFORMANCE: &str = "GpuPreference=2;";
pub const GPU_PREFS_KEY: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";

/// Что решить с записью Windows для javaw.exe: `Some(true)` — записать «2», `Some(false)` — убрать нашу запись,
/// `None` — ничего не трогать. Явный выбор игрока в «Параметрах Windows» («Энергосбережение» = 1) не перезаписываем.
pub fn gpu_pref_action(current: Option<&str>, want_discrete: bool, has_discrete: bool) -> Option<bool> {
    let current = current.map(|c| c.trim());
    let ours = current == Some(HIGH_PERFORMANCE);
    let user_chose_saving = current.is_some_and(|c| c.split(';').any(|p| p.trim() == "GpuPreference=1"));
    match (want_discrete && has_discrete, ours) {
        (true, true) => None,
        (true, false) if user_chose_saving => None,
        (true, false) => Some(true),
        (false, true) => Some(false),
        (false, false) => None,
    }
}

/// Итог подготовки к запуску: какая видеокарта и что сделано (для строки журнала и карточки совместимости).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuChoice {
    /// Видеокарта, на которой пойдёт игра (по возможности — дискретная).
    pub name: String,
    pub discrete: bool,
    /// Две видеокарты (встроенная + дискретная).
    pub hybrid: bool,
    /// Лаунчер включил (или подтвердил) «Высокая производительность» для javaw.exe.
    pub forced: bool,
    /// По-русски, для игрока: что будет и почему.
    pub note: String,
}

pub fn choice_text(adapters: &[GpuAdapter], want_discrete: bool, user_saving: bool) -> GpuChoice {
    let hybrid = hybrid(adapters);
    let pick = if want_discrete && !user_saving { game_gpu(adapters).cloned() } else { adapters.iter().find(|a| !a.discrete && !virtual_adapter(&a.name)).or_else(|| game_gpu(adapters)).cloned() };
    let Some(gpu) = pick else { return GpuChoice::default() };
    let forced = hybrid && want_discrete && !user_saving && gpu.discrete;
    let note = if !hybrid {
        "На компьютере одна видеокарта — игра пойдёт на ней.".into()
    } else if forced {
        "Лаунчер сам попросит Windows запускать Minecraft на мощной видеокарте.".into()
    } else if user_saving {
        "В «Параметрах Windows → Графика» для Java выбрано энергосбережение — игра пойдёт на встроенной видеокарте.".into()
    } else {
        "Автовыбор мощной видеокарты выключен в настройках лаунчера — Windows возьмёт встроенную.".into()
    };
    GpuChoice { discrete: gpu.discrete, name: gpu.name, hybrid, forced, note }
}

#[cfg(windows)]
mod gpu_win {
    use super::*;
    use std::path::Path;
    use windows_sys::Win32::System::Registry::*;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// Значение реестра любого типа: (тип, байты).
    fn value(root: HKEY, key: &str, name: &str) -> Option<(u32, Vec<u8>)> {
        let (k, n) = (wide(key), wide(name));
        let mut kind = 0u32;
        let mut size = 0u32;
        // SAFETY: первый вызов — только размер; второй — в буфер этого размера.
        unsafe {
            if RegGetValueW(root, k.as_ptr(), n.as_ptr(), RRF_RT_ANY, &mut kind, std::ptr::null_mut(), &mut size) != 0 || size == 0 || size > 64 * 1024 {
                return None;
            }
            let mut buf = vec![0u8; size as usize];
            if RegGetValueW(root, k.as_ptr(), n.as_ptr(), RRF_RT_ANY, &mut kind, buf.as_mut_ptr().cast(), &mut size) != 0 {
                return None;
            }
            buf.truncate(size as usize);
            Some((kind, buf))
        }
    }

    fn text(bytes: &[u8]) -> String {
        let wide: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let len = wide.iter().position(|c| *c == 0).unwrap_or(wide.len());
        String::from_utf16_lossy(&wide[..len]).trim().to_string()
    }

    fn number(bytes: &[u8]) -> u64 {
        match bytes.len() {
            8.. => u64::from_le_bytes(bytes[..8].try_into().unwrap_or_default()),
            4..=7 => u32::from_le_bytes(bytes[..4].try_into().unwrap_or_default()) as u64,
            _ => 0,
        }
    }

    /// Все видеоадаптеры из класса устройств «Видеоадаптеры» (читается без прав администратора),
    /// включая дискретную, к которой не подключён экран (её EnumDisplayDevices не показывает).
    pub fn adapters() -> Vec<GpuAdapter> {
        const CLASS: &str = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
        let mut out: Vec<GpuAdapter> = Vec::new();
        for i in 0..24 {
            let key = format!(r"{CLASS}\{i:04}");
            let Some((REG_SZ, name)) = value(HKEY_LOCAL_MACHINE, &key, "DriverDesc") else { continue };
            let name = text(&name);
            if name.is_empty() || out.iter().any(|a| a.name == name) {
                continue;
            }
            let vram = value(HKEY_LOCAL_MACHINE, &key, "HardwareInformation.qwMemorySize")
                .or_else(|| value(HKEY_LOCAL_MACHINE, &key, "HardwareInformation.MemorySize"))
                .map(|(_, b)| number(&b) / (1024 * 1024))
                .unwrap_or(0);
            out.push(adapter(&name, vram));
        }
        out
    }

    pub fn read_pref(key: &str, exe: &Path) -> Option<String> {
        match value(HKEY_CURRENT_USER, key, &exe.to_string_lossy())? {
            (REG_SZ, bytes) => Some(text(&bytes)),
            _ => None,
        }
    }

    /// Пишет или убирает значение для exe в `HKCU\<key>`.
    pub fn write_pref(key: &str, exe: &Path, value: Option<&str>) -> Result<(), String> {
        let k = wide(key);
        let name = wide(&exe.to_string_lossy());
        let mut handle: HKEY = std::ptr::null_mut();
        // SAFETY: ключ открывается в HKCU на запись, закрывается ниже; строки завершены нулём.
        unsafe {
            let status = RegCreateKeyExW(HKEY_CURRENT_USER, k.as_ptr(), 0, std::ptr::null(), REG_OPTION_NON_VOLATILE, KEY_SET_VALUE | KEY_QUERY_VALUE, std::ptr::null(), &mut handle, std::ptr::null_mut());
            if status != 0 {
                return Err(format!("реестр недоступен (код {status})"));
            }
            let status = match value {
                Some(v) => {
                    let data = wide(v);
                    RegSetValueExW(handle, name.as_ptr(), 0, REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32)
                }
                None => match RegDeleteValueW(handle, name.as_ptr()) {
                    2 => 0, // ERROR_FILE_NOT_FOUND — уже нет
                    s => s,
                },
            };
            RegCloseKey(handle);
            if status != 0 {
                return Err(format!("не удалось записать настройку видеокарты (код {status})"));
            }
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn delete_test_key(key: &str) {
        let k = wide(key);
        // SAFETY: удаляется только тестовый ключ в HKCU.
        unsafe {
            RegDeleteTreeW(HKEY_CURRENT_USER, k.as_ptr());
            RegDeleteKeyW(HKEY_CURRENT_USER, k.as_ptr());
        }
    }
}

/// Видеокарты компьютера (Windows — реестр; Linux — по рендереру OpenGL одной строкой).
pub fn gpu_adapters() -> Vec<GpuAdapter> {
    #[cfg(windows)]
    {
        gpu_win::adapters()
    }
    #[cfg(not(windows))]
    {
        let name = gpu_name();
        if name.is_empty() { Vec::new() } else { vec![adapter(&name, 0)] }
    }
}

/// Перед запуском: для javaw.exe этой сборки включить (или убрать) «Высокую производительность» в HKCU.
/// Ошибка реестра не мешает запуску — возвращается текстом для журнала.
pub fn prepare_game_gpu(java: &std::path::Path, want_discrete: bool) -> (GpuChoice, Option<String>) {
    prepare_game_gpu_in(GPU_PREFS_KEY, java, want_discrete, &gpu_adapters())
}

pub fn prepare_game_gpu_in(key: &str, java: &std::path::Path, want_discrete: bool, adapters: &[GpuAdapter]) -> (GpuChoice, Option<String>) {
    #[cfg(windows)]
    {
        let current = gpu_win::read_pref(key, java);
        let user_saving = current.as_deref().is_some_and(|c| c.split(';').any(|p| p.trim() == "GpuPreference=1"));
        let has_discrete = hybrid(adapters);
        let error = match gpu_pref_action(current.as_deref(), want_discrete, has_discrete) {
            Some(true) => gpu_win::write_pref(key, java, Some(HIGH_PERFORMANCE)).err(),
            Some(false) => gpu_win::write_pref(key, java, None).err(),
            None => None,
        };
        (choice_text(adapters, want_discrete, user_saving), error)
    }
    #[cfg(not(windows))]
    {
        let _ = (key, java);
        (choice_text(adapters, want_discrete, false), None)
    }
}

/// Для карточки совместимости: какая видеокарта будет у игры при текущей настройке (без записи в реестр).
pub fn planned_game_gpu(want_discrete: bool) -> GpuChoice {
    choice_text(&gpu_adapters(), want_discrete, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discrete_gpus_are_told_apart_from_integrated() {
        let d = |n: &str, v: u64| is_discrete(n, v);
        // Скрин 20: встроенная Ryzen — не дискретная.
        assert!(!d("AMD Radeon(TM) Graphics", 512));
        assert!(!d("AMD Radeon(TM) Vega 8 Graphics", 2048));
        assert!(!d("AMD Radeon(TM) RX Vega 10 Graphics", 2048));
        assert!(!d("AMD Radeon 780M Graphics", 4096));
        assert!(d("AMD Radeon RX 6600", 8192));
        assert!(d("AMD Radeon RX 6500M", 4096));
        assert!(d("AMD Radeon Pro W6600", 8192));
        assert!(d("NVIDIA GeForce RTX 4060 Laptop GPU", 8192));
        assert!(d("NVIDIA GeForce GTX 1650", 0));
        assert!(!d("Intel(R) UHD Graphics 620", 128));
        assert!(!d("Intel(R) Iris(R) Xe Graphics", 128));
        assert!(!d("Intel(R) Arc(TM) Graphics", 128));
        assert!(d("Intel(R) Arc(TM) A770 Graphics", 16384));
        assert!(d("Intel(R) Arc(TM) B580 Graphics", 12288));
        assert!(!d("Microsoft Basic Render Driver", 0));
        assert!(!d("Parsec Virtual Display Adapter", 0));
        assert!(d("Moore Threads MTT S80", 16384));
        assert_eq!(vendor_of("AMD Radeon(TM) Graphics"), "AMD");
        assert_eq!(vendor_of("Intel(R) UHD Graphics 630"), "Intel");
    }

    #[test]
    fn the_game_gets_the_discrete_gpu() {
        let laptop = vec![adapter("AMD Radeon(TM) Graphics", 512), adapter("NVIDIA GeForce RTX 3050 Laptop GPU", 4096)];
        assert_eq!(game_gpu(&laptop).unwrap().name, "NVIDIA GeForce RTX 3050 Laptop GPU");
        assert!(hybrid(&laptop));
        let c = choice_text(&laptop, true, false);
        assert!(c.forced && c.discrete && c.name.contains("RTX 3050"), "{c:?}");
        let off = choice_text(&laptop, false, false);
        assert!(!off.forced && off.name == "AMD Radeon(TM) Graphics" && off.note.contains("выключен"), "{off:?}");
        let saving = choice_text(&laptop, true, true);
        assert!(!saving.forced && saving.note.contains("энергосбережение"));
        let desktop = vec![adapter("NVIDIA GeForce RTX 4070", 12288)];
        assert!(!hybrid(&desktop) && !choice_text(&desktop, true, false).forced);
        let igpu = vec![adapter("Intel(R) UHD Graphics 620", 128)];
        assert_eq!(game_gpu(&igpu).unwrap().name, "Intel(R) UHD Graphics 620");
        assert!(choice_text(&[], true, false).name.is_empty());
    }

    #[test]
    fn windows_preference_is_written_only_when_needed() {
        // (текущее значение, хотим дискретную, она есть) → действие
        assert_eq!(gpu_pref_action(None, true, true), Some(true));
        assert_eq!(gpu_pref_action(Some("GpuPreference=2;"), true, true), None);
        assert_eq!(gpu_pref_action(Some("GpuPreference=0;"), true, true), Some(true));
        assert_eq!(gpu_pref_action(Some("GpuPreference=1;"), true, true), None, "явный выбор игрока в Windows не трогаем");
        assert_eq!(gpu_pref_action(Some("GpuPreference=2;"), false, true), Some(false), "выключили в настройках — убираем свою запись");
        assert_eq!(gpu_pref_action(Some("GpuPreference=1;"), false, true), None);
        assert_eq!(gpu_pref_action(None, true, false), None, "одна видеокарта — реестр не трогаем");
    }

    /// Настоящая запись в HKCU — в тестовый ключ, который удаляется после теста.
    #[cfg(windows)]
    #[test]
    fn writes_and_removes_the_hkcu_value() {
        let key = format!(r"Software\VORDA-test-{}\UserGpuPreferences", std::process::id());
        let java = std::path::Path::new(r"C:\VORDA\runtime\java-21\bin\javaw.exe");
        let laptop = vec![adapter("AMD Radeon(TM) Graphics", 512), adapter("NVIDIA GeForce RTX 3050 Laptop GPU", 4096)];
        let (choice, err) = prepare_game_gpu_in(&key, java, true, &laptop);
        assert!(err.is_none() && choice.forced, "{err:?}");
        assert_eq!(gpu_win::read_pref(&key, java).as_deref(), Some(HIGH_PERFORMANCE));
        let (_, err) = prepare_game_gpu_in(&key, java, false, &laptop);
        assert!(err.is_none());
        assert_eq!(gpu_win::read_pref(&key, java), None);
        gpu_win::delete_test_key(&format!(r"Software\VORDA-test-{}", std::process::id()));
        // Список видеокарт читается без паники (на любой машине).
        let _ = gpu_adapters();
    }

    #[test]
    fn parses_linux_files() {
        let meminfo = "MemTotal:       16303428 kB\nMemFree:         1203456 kB\nMemAvailable:    9876543 kB\nCached: 1 kB\n";
        assert_eq!(parse_meminfo(meminfo), Some((15921, 9645)));
        assert_eq!(parse_meminfo("MemTotal: 2048000 kB\nMemFree: 1024000 kB\nCached: 1024 kB\n"), Some((2000, 1001)));
        assert_eq!(parse_meminfo("garbage"), None);
        let cpu = "processor\t: 0\nvendor_id\t: GenuineIntel\nmodel name\t: Intel(R) Core(TM) i5-8250U CPU @ 1.60GHz\n";
        assert_eq!(parse_cpuinfo(cpu).as_deref(), Some("Intel(R) Core(TM) i5-8250U CPU @ 1.60GHz"));
        assert_eq!(parse_cpuinfo("Hardware\t: BCM2835\nModel\t: Raspberry Pi 4 Model B Rev 1.4\n").as_deref(), Some("Raspberry Pi 4 Model B Rev 1.4"));
        let release = "NAME=\"Ubuntu\"\nVERSION=\"24.04.1 LTS (Noble Numbat)\"\nPRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\n";
        assert_eq!(parse_os_release(release).as_deref(), Some("Ubuntu 24.04.1 LTS"));
        assert_eq!(parse_os_release("NAME=Arch Linux\n").as_deref(), Some("Arch Linux"));
        assert_eq!(parse_nvidia_information("Model: \t\t NVIDIA GeForce RTX 3060\nIRQ: 1\n").as_deref(), Some("NVIDIA GeForce RTX 3060"));
    }

    #[test]
    fn gpu_names() {
        assert_eq!(clean_renderer("NVIDIA GeForce RTX 3060/PCIe/SSE2"), "NVIDIA GeForce RTX 3060");
        assert_eq!(clean_renderer("AMD Radeon RX 6600 (radeonsi, navi23, LLVM 17.0.6, DRM 3.54, 6.8.0-45-generic)"), "AMD Radeon RX 6600");
        assert_eq!(clean_renderer("Mesa Intel(R) UHD Graphics 620 (KBL GT2)"), "Intel(R) UHD Graphics 620");
        assert_eq!(clean_renderer("Apple M2 Pro"), "Apple M2 Pro");
        assert_eq!(clean_renderer("llvmpipe (LLVM 15.0.7, 256 bits)"), "llvmpipe");
        assert_eq!(vendor_name("0x10de\n"), Some("NVIDIA"));
        assert_eq!(vendor_name("0x1af4"), Some("VirtIO GPU"));
        assert_eq!(vendor_name("0xffff"), None);
    }
}
