//! Предстартовая проверка OpenGL на Linux (Windows — WGL в gl_check.rs; macOS пока не поддерживается — «неизвестно»).
//!
//! EGL без окна (pbuffer или surfaceless), сначала core 3.2, затем контекст по умолчанию.
//! libEGL открывается через `dlopen`, поэтому лаунчер не зависит от неё при сборке и запуске.
//!
//! Проверка не должна мешать играть из-за собственной ошибки: если EGL недоступна или контекст не создался,
//! результат «неизвестно» (`version = "unknown"`, 4.6) — запуск не блокируется. Блокирует только настоящий
//! ответ драйвера с версией ниже нужной. Программный рендерер (llvmpipe) на Linux не блокируем: он даёт
//! OpenGL 4.5 и Minecraft на нём запускается, только медленно.
#![cfg_attr(windows, allow(dead_code))]
use crate::gl_check::{parse_version, GlInfo};

pub fn unknown() -> GlInfo {
    GlInfo { version: "unknown".into(), renderer: String::new(), vendor: String::new(), major: 4, minor: 6, remote: false, software: false, failed: false }
}

fn from_strings(version: String, renderer: String, vendor: String, remote: bool) -> GlInfo {
    if version.is_empty() {
        return GlInfo { remote, ..unknown() };
    }
    let (major, minor) = parse_version(&version);
    GlInfo { version, renderer, vendor, major, minor, remote, software: false, failed: false }
}

/// Сеанс X11 проброшен по SSH (`ssh -X`): Minecraft там не запустится нормально.
pub fn remote_display(display: Option<&str>, ssh: bool) -> bool {
    ssh && display.is_some_and(|d| d.starts_with("localhost:") || d.starts_with("127.0.0.1:"))
}

const GL_VENDOR: u32 = 0x1F00;
const GL_RENDERER: u32 = 0x1F01;
const GL_VERSION: u32 = 0x1F02;

#[cfg(target_os = "linux")]
unsafe fn gl_string(get: unsafe extern "C" fn(u32) -> *const u8, name: u32) -> String {
    let ptr = get(name);
    if ptr.is_null() { String::new() } else { std::ffi::CStr::from_ptr(ptr.cast()).to_string_lossy().into_owned() }
}

#[cfg(target_os = "linux")]
pub fn probe() -> GlInfo {
    use std::ffi::{c_void, CStr};
    let remote = remote_display(std::env::var("DISPLAY").ok().as_deref(), std::env::var_os("SSH_CONNECTION").is_some());
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return GlInfo { remote, ..unknown() };
    }
    type Display = *mut c_void;
    type Config = *mut c_void;
    type Surface = *mut c_void;
    type Context = *mut c_void;
    const NONE: i32 = 0x3038;
    const SURFACE_TYPE: i32 = 0x3033;
    const PBUFFER_BIT: i32 = 0x0001;
    const RENDERABLE_TYPE: i32 = 0x3040;
    const OPENGL_BIT: i32 = 0x0008;
    const OPENGL_API: u32 = 0x30A2;
    const WIDTH: i32 = 0x3057;
    const HEIGHT: i32 = 0x3056;
    const MAJOR: i32 = 0x3098;
    const MINOR: i32 = 0x30FB;
    const PROFILE_MASK: i32 = 0x30FD;
    const CORE_BIT: i32 = 0x1;

    unsafe fn open(names: &[&CStr]) -> *mut c_void {
        names.iter().map(|n| libc::dlopen(n.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL)).find(|h| !h.is_null()).unwrap_or(std::ptr::null_mut())
    }
    unsafe fn sym<T: Copy>(lib: *mut c_void, name: &CStr) -> Option<T> {
        let ptr = libc::dlsym(lib, name.as_ptr());
        // SAFETY: T — указатель на функцию с сигнатурой из спецификации EGL/GL.
        (!ptr.is_null()).then(|| std::mem::transmute_copy::<*mut c_void, T>(&ptr))
    }

    // SAFETY: функции EGL берутся из libEGL по именам спецификации; всё созданное освобождается ниже.
    unsafe {
        let egl = open(&[c"libEGL.so.1", c"libEGL.so"]);
        if egl.is_null() {
            return GlInfo { remote, ..unknown() };
        }
        let result = (|| -> Option<GlInfo> {
            let get_display: unsafe extern "C" fn(*mut c_void) -> Display = sym(egl, c"eglGetDisplay")?;
            let initialize: unsafe extern "C" fn(Display, *mut i32, *mut i32) -> u32 = sym(egl, c"eglInitialize")?;
            let terminate: unsafe extern "C" fn(Display) -> u32 = sym(egl, c"eglTerminate")?;
            let bind_api: unsafe extern "C" fn(u32) -> u32 = sym(egl, c"eglBindAPI")?;
            let choose: unsafe extern "C" fn(Display, *const i32, *mut Config, i32, *mut i32) -> u32 = sym(egl, c"eglChooseConfig")?;
            let pbuffer: unsafe extern "C" fn(Display, Config, *const i32) -> Surface = sym(egl, c"eglCreatePbufferSurface")?;
            let destroy_surface: unsafe extern "C" fn(Display, Surface) -> u32 = sym(egl, c"eglDestroySurface")?;
            let create: unsafe extern "C" fn(Display, Config, Context, *const i32) -> Context = sym(egl, c"eglCreateContext")?;
            let destroy: unsafe extern "C" fn(Display, Context) -> u32 = sym(egl, c"eglDestroyContext")?;
            let make_current: unsafe extern "C" fn(Display, Surface, Surface, Context) -> u32 = sym(egl, c"eglMakeCurrent")?;
            let proc_address: unsafe extern "C" fn(*const libc::c_char) -> *mut c_void = sym(egl, c"eglGetProcAddress")?;

            let display = get_display(std::ptr::null_mut());
            if display.is_null() {
                return None;
            }
            let (mut major, mut minor) = (0, 0);
            if initialize(display, &mut major, &mut minor) == 0 {
                return None;
            }
            let info = (|| -> Option<GlInfo> {
                if bind_api(OPENGL_API) == 0 {
                    return None;
                }
                let mut config: Config = std::ptr::null_mut();
                let mut count = 0;
                let with_pbuffer = [SURFACE_TYPE, PBUFFER_BIT, RENDERABLE_TYPE, OPENGL_BIT, NONE];
                let any = [RENDERABLE_TYPE, OPENGL_BIT, NONE];
                if choose(display, with_pbuffer.as_ptr(), &mut config, 1, &mut count) == 0 || count == 0 {
                    count = 0;
                    if choose(display, any.as_ptr(), &mut config, 1, &mut count) == 0 || count == 0 {
                        return None;
                    }
                }
                let surface = pbuffer(display, config, [WIDTH, 16, HEIGHT, 16, NONE].as_ptr());
                let core = [MAJOR, 3, MINOR, 2, PROFILE_MASK, CORE_BIT, NONE];
                let mut context = create(display, config, std::ptr::null_mut(), core.as_ptr());
                if context.is_null() {
                    context = create(display, config, std::ptr::null_mut(), [NONE].as_ptr());
                }
                let mut info = None;
                if !context.is_null() && make_current(display, surface, surface, context) != 0 {
                    let mut get = proc_address(c"glGetString".as_ptr());
                    let mut gl_lib = std::ptr::null_mut();
                    if get.is_null() {
                        gl_lib = open(&[c"libOpenGL.so.0", c"libGL.so.1"]);
                        if !gl_lib.is_null() {
                            get = libc::dlsym(gl_lib, c"glGetString".as_ptr());
                        }
                    }
                    if !get.is_null() {
                        let get: unsafe extern "C" fn(u32) -> *const u8 = std::mem::transmute_copy(&get);
                        info = Some(from_strings(gl_string(get, GL_VERSION), gl_string(get, GL_RENDERER), gl_string(get, GL_VENDOR), remote));
                    }
                    make_current(display, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
                    if !gl_lib.is_null() {
                        libc::dlclose(gl_lib);
                    }
                }
                if !context.is_null() {
                    destroy(display, context);
                }
                if !surface.is_null() {
                    destroy_surface(display, surface);
                }
                info
            })();
            terminate(display);
            info
        })();
        libc::dlclose(egl);
        result.unwrap_or(GlInfo { remote, ..unknown() })
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn probe() -> GlInfo {
    unknown()
}

/// Тексты вердикта для Linux (Windows-тексты — в gl_check.rs).
pub fn software_text() -> &'static str {
    "OpenGL работает без видеокарты (программный драйвер)"
}

pub fn driver_hint() -> &'static str {
    "Поставь драйвер видеокарты: для NVIDIA — проприетарный драйвер из «Дополнительных драйверов» дистрибутива, \
     для AMD и Intel — свежий Mesa. В виртуальной машине Minecraft обычно не работает."
}

pub fn remote_hint() -> &'static str {
    "Похоже, экран проброшен по SSH (ssh -X): Minecraft так не запустится. Запусти игру прямо на компьютере."
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_and_remote() {
        let core = from_strings("4.6 (Core Profile) Mesa 23.2.1".into(), "AMD Radeon RX 6600 (radeonsi)".into(), "AMD".into(), false);
        assert_eq!((core.major, core.minor), (4, 6));
        assert!(core.verdict("1.21.1").is_ok());
        let old = from_strings("3.1 Mesa 20.0".into(), "i915".into(), "Intel".into(), false);
        assert!(old.verdict("1.21.1").is_err());
        assert!(old.verdict("1.12.2").is_ok());
        assert_eq!(from_strings(String::new(), String::new(), String::new(), false).version, "unknown");
        assert!(unknown().verdict("26.1").is_ok());
        assert!(remote_display(Some("localhost:10.0"), true));
        assert!(!remote_display(Some(":0"), true));
        assert!(!remote_display(Some("localhost:10.0"), false));
    }
}
