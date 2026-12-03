//! Alt+V поверх игры, как в старом лаунчере (29.11, владелец: «клавиши сделай нормально, как в старом лаунчере — там
//! всё работало великолепно»). Пока Minecraft запущен, Alt+V поднимает окно VORDA поверх игры (друзья, «Позвать
//! друзей», приглашения); ещё раз Alt+V — назад в игру. Клавиша занята только пока идёт игра: в остальное время
//! Alt+V свободна для других программ. Windows: RegisterHotKey в своём потоке с очередью сообщений.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Игра идёт — клавиша нужна (поток сам регистрирует/снимает её).
static ARMED: AtomicBool = AtomicBool::new(false);

pub fn arm(on: bool) {
    ARMED.store(on, Ordering::Release);
}

#[cfg(windows)]
pub fn start(on_press: Arc<dyn Fn() + Send + Sync>) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_NOREPEAT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{PeekMessageW, MSG, PM_REMOVE, WM_HOTKEY};
    const ID: i32 = 0x5644; // «VD»
    const VK_V: u32 = 0x56;
    let _ = std::thread::Builder::new().name("vorda-hotkey".into()).spawn(move || {
        let mut registered = false;
        loop {
            let want = ARMED.load(Ordering::Acquire);
            if want && !registered {
                // Занята другой программой — молча работаем без неё (кнопки в лаунчере остаются)
                registered = unsafe { RegisterHotKey(std::ptr::null_mut(), ID, MOD_ALT | MOD_NOREPEAT, VK_V) } != 0;
            } else if !want && registered {
                unsafe { UnregisterHotKey(std::ptr::null_mut(), ID) };
                registered = false;
            }
            let mut msg: MSG = unsafe { std::mem::zeroed() };
            while unsafe { PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
                if msg.message == WM_HOTKEY && msg.wParam as i32 == ID {
                    on_press();
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    });
}

#[cfg(not(windows))]
pub fn start(_on_press: Arc<dyn Fn() + Send + Sync>) {}

#[cfg(test)]
mod tests {
    #[test]
    fn arming_is_a_flag() {
        super::arm(true);
        assert!(super::ARMED.load(std::sync::atomic::Ordering::Acquire));
        super::arm(false);
        assert!(!super::ARMED.load(std::sync::atomic::Ordering::Acquire));
    }
}
