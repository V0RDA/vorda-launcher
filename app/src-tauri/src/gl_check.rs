//! Предстартовая проверка OpenGL: без неё игра падает с «GLFW error 65542 / Pixel format not accelerated»
//! (RDP-сессия, базовый видеодрайвер Microsoft, виртуальные GPU вроде VirtIO).
//! Проверка не запускает игру и ничего не показывает: невидимое окно, временный WGL-контекст, `glGetString`.
use serde::Serialize;
use std::sync::OnceLock;

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GlInfo {
    pub version: String,
    pub renderer: String,
    pub vendor: String,
    pub major: u32,
    pub minor: u32,
    /// Сеанс удалённого рабочего стола (RDP): OpenGL там обычно программный.
    pub remote: bool,
    /// Программный рендерер Microsoft («GDI Generic») — аппаратного ускорения нет.
    pub software: bool,
    /// Не удалось создать контекст вовсе.
    pub failed: bool,
}

/// Какая версия OpenGL нужна Minecraft: 1.17+ — 3.2, 1.13–1.16 — 2.1, старше — 2.0 (1.x только с ускорением).
pub fn required(minecraft: &str) -> (u32, u32) {
    if crate::runtime::version::mc_at_least(minecraft, 17) {
        (3, 2)
    } else if crate::runtime::version::mc_at_least(minecraft, 13) {
        (2, 1)
    } else {
        (2, 0)
    }
}

pub fn parse_version(text: &str) -> (u32, u32) {
    // «4.6.0 NVIDIA 551.86», «OpenGL ES 3.2 Mesa…», «1.1.0»
    let digits = text.split_whitespace().find(|w| w.chars().next().is_some_and(|c| c.is_ascii_digit())).unwrap_or("");
    let mut parts = digits.split('.').map(|p| p.chars().take_while(char::is_ascii_digit).collect::<String>().parse::<u32>().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0))
}

impl GlInfo {
    /// Готов ли ПК к этой версии Minecraft. Ошибка — объяснение для игрока (подробные действия — плейбук VORDA AI `opengl`).
    pub fn verdict(&self, minecraft: &str) -> Result<(), String> {
        let (need_major, need_minor) = required(minecraft);
        if self.failed || self.software || (self.major, self.minor) < (need_major, need_minor) {
            #[cfg(windows)]
            let (software_text, remote_hint, driver_hint) = (
                "Windows рисует без видеокарты (программный драйвер Microsoft)",
                "Похоже, ты подключён через удалённый рабочий стол: Minecraft там не запускается. Запусти игру прямо на компьютере.",
                "Обнови драйвер видеокарты с сайта NVIDIA, AMD или Intel (не через «Центр обновления»). В виртуальной машине Minecraft обычно не работает.",
            );
            #[cfg(not(windows))]
            let (software_text, remote_hint, driver_hint) = {
                use crate::platform::gl;
                (gl::software_text(), gl::remote_hint(), gl::driver_hint())
            };
            let what = if self.failed {
                "Видеокарта не дала OpenGL".to_string()
            } else if self.software {
                software_text.to_string()
            } else {
                format!("Видеодрайвер даёт OpenGL {}.{}, а Minecraft {minecraft} нужен {need_major}.{need_minor}", self.major, self.minor)
            };
            let hint = if self.remote { remote_hint } else { driver_hint };
            return Err(format!("{what}. {hint}"));
        }
        Ok(())
    }
}

/// Результат кэшируется на время работы лаунчера (драйвер не меняется на лету; при смене — перезапуск).
pub fn info() -> GlInfo {
    static INFO: OnceLock<GlInfo> = OnceLock::new();
    INFO.get_or_init(|| {
        // Окно и контекст — в отдельном потоке: так не трогаем очередь сообщений главного окна.
        std::thread::spawn(probe).join().unwrap_or_else(|_| GlInfo {
            version: String::new(),
            renderer: String::new(),
            vendor: String::new(),
            major: 0,
            minor: 0,
            remote: false,
            software: false,
            failed: true,
        })
    })
    .clone()
}

#[cfg(windows)]
fn probe() -> GlInfo {
    use windows_sys::Win32::Graphics::Gdi::{GetDC, ReleaseDC};
    use windows_sys::Win32::Graphics::OpenGL::{
        glGetString, wglCreateContext, wglDeleteContext, wglMakeCurrent, ChoosePixelFormat, SetPixelFormat, GL_RENDERER, GL_VENDOR,
        GL_VERSION, PFD_DOUBLEBUFFER, PFD_DRAW_TO_WINDOW, PFD_MAIN_PLANE, PFD_SUPPORT_OPENGL, PFD_TYPE_RGBA, PIXELFORMATDESCRIPTOR,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics, RegisterClassW, UnregisterClassW, SM_REMOTESESSION, WNDCLASSW,
        WS_OVERLAPPEDWINDOW,
    };
    let remote = unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0;
    let mut info = GlInfo { version: String::new(), renderer: String::new(), vendor: String::new(), major: 0, minor: 0, remote, software: false, failed: true };
    let class: Vec<u16> = "VordaGlProbe".encode_utf16().chain(Some(0)).collect();
    // SAFETY: последовательность Win32/WGL в одном потоке; всё созданное освобождается в обратном порядке.
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), hInstance: instance, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&wc);
        // Окно не показывается (без WS_VISIBLE и без ShowWindow).
        let hwnd = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), WS_OVERLAPPEDWINDOW, 0, 0, 16, 16, std::ptr::null_mut(), std::ptr::null_mut(), instance, std::ptr::null());
        if hwnd.is_null() {
            return info;
        }
        let dc = GetDC(hwnd);
        let pfd = PIXELFORMATDESCRIPTOR {
            nSize: std::mem::size_of::<PIXELFORMATDESCRIPTOR>() as u16,
            nVersion: 1,
            dwFlags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
            iPixelType: PFD_TYPE_RGBA,
            cColorBits: 32,
            cDepthBits: 24,
            iLayerType: PFD_MAIN_PLANE as u8,
            ..std::mem::zeroed()
        };
        let format = ChoosePixelFormat(dc, &pfd);
        if format != 0 && SetPixelFormat(dc, format, &pfd) != 0 {
            let context = wglCreateContext(dc);
            if !context.is_null() && wglMakeCurrent(dc, context) != 0 {
                let read = |name| {
                    let ptr = glGetString(name);
                    if ptr.is_null() { String::new() } else { std::ffi::CStr::from_ptr(ptr.cast()).to_string_lossy().into_owned() }
                };
                info.version = read(GL_VERSION);
                info.renderer = read(GL_RENDERER);
                info.vendor = read(GL_VENDOR);
                let (major, minor) = parse_version(&info.version);
                info.major = major;
                info.minor = minor;
                info.software = info.renderer.contains("GDI Generic") || (info.vendor.contains("Microsoft") && major <= 1);
                info.failed = info.version.is_empty();
                wglMakeCurrent(std::ptr::null_mut(), std::ptr::null_mut());
            }
            if !context.is_null() {
                wglDeleteContext(context);
            }
        }
        ReleaseDC(hwnd, dc);
        DestroyWindow(hwnd);
        UnregisterClassW(class.as_ptr(), instance);
    }
    info
}

/// Linux — EGL (macOS пока не поддерживается); при сбое самой проверки — «неизвестно», запуск не блокируется (platform::gl).
#[cfg(not(windows))]
fn probe() -> GlInfo {
    crate::platform::gl::probe()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gl(major: u32, minor: u32, software: bool, remote: bool) -> GlInfo {
        GlInfo { version: format!("{major}.{minor}"), renderer: String::new(), vendor: String::new(), major, minor, remote, software, failed: false }
    }

    #[test]
    fn versions_and_verdicts() {
        assert_eq!(parse_version("4.6.0 NVIDIA 551.86"), (4, 6));
        assert_eq!(parse_version("1.1.0"), (1, 1));
        assert_eq!(parse_version("OpenGL ES 3.2 Mesa"), (3, 2));
        assert!(gl(4, 6, false, false).verdict("1.21.1").is_ok());
        assert!(gl(3, 1, false, false).verdict("1.21.1").is_err());
        assert!(gl(3, 1, false, false).verdict("1.12.2").is_ok());
        let soft = gl(1, 1, true, true).verdict("1.12.2").unwrap_err();
        // Подсказка своя у каждой ОС: Windows — удалённый рабочий стол, Linux — экран, проброшенный по SSH
        assert!(soft.contains(if cfg!(windows) { "удалённый рабочий стол" } else { "SSH" }), "{soft}");
        assert_eq!(required("26.1"), (3, 2));
    }

    /// Реальная проверка этого ПК (не открывает игру и окон): `cargo test gl_probe -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn gl_probe() {
        println!("{:?}", info());
    }
}
