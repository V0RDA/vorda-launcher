//! Режим сна (ТЗ §2, BRIDGE §1).
//! - awake: всё работает;
//! - dozing: окно видно, но 60 с без фокуса или без ввода (интерфейс сам сообщает `set_idle`) —
//!   интерфейс ставит анимации, звук и таймеры на паузу, WebView2 переводится в режим малой памяти;
//! - asleep: окно свёрнуто (в том числе при запуске игры) — WebView скрывается и приостанавливается
//!   (`ICoreWebView2_3::TrySuspend`). Rust-ядро продолжает работать: игра, загрузки, VORDA Link.
//!
//! Пробуждение — сразу по фокусу/разворачиванию: `SetIsVisible(true)` + `Resume()` занимают единицы мс.
use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{Emitter, WebviewWindow};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Awake,
    Dozing,
    Asleep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Reason {
    Input,
    Idle,
    Blur,
    Minimized,
    Game,
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct SleepState {
    pub state: State,
    pub reason: Reason,
    pub enabled: bool,
}

/// Чистая логика переходов — отдельно от окна, чтобы её можно было проверить тестами.
#[derive(Clone, Copy, Debug)]
pub struct Machine {
    pub state: SleepState,
    pub focused: bool,
    pub minimized: bool,
    pub idle: bool,
    pub game: bool,
    /// «Смотреть друга»: пока показ разрешён и игра идёт, свёрнутый лаунчер не приостанавливается (только дрёма),
    /// иначе WebView2 с захватом окна и WebRTC остановится вместе со страницей.
    pub keep_awake: bool,
}

impl Machine {
    pub fn new(enabled: bool) -> Self {
        Self {
            state: SleepState { state: State::Awake, reason: Reason::Input, enabled },
            focused: true,
            minimized: false,
            idle: false,
            game: false,
            keep_awake: false,
        }
    }

    /// Целевое состояние по текущим фактам (без учёта задержки 60 с — её отсчитывает таймер).
    pub fn target(&self, blur_elapsed: bool) -> SleepState {
        let enabled = self.state.enabled;
        let (state, reason) = if !enabled {
            (State::Awake, Reason::Input)
        } else if self.minimized && self.keep_awake {
            (State::Dozing, if self.game { Reason::Game } else { Reason::Minimized })
        } else if self.minimized {
            (State::Asleep, if self.game { Reason::Game } else if self.state.reason == Reason::Manual { Reason::Manual } else { Reason::Minimized })
        } else if self.idle {
            (State::Dozing, Reason::Idle)
        } else if !self.focused && blur_elapsed {
            (State::Dozing, Reason::Blur)
        } else {
            (State::Awake, Reason::Input)
        };
        SleepState { state, reason, enabled }
    }
}

struct Inner {
    machine: Machine,
    blur_since: Option<u64>,
}

#[derive(Clone)]
pub struct Sleep {
    inner: Arc<Mutex<Inner>>,
    generation: Arc<AtomicU64>,
    /// Меняется только при смене состояния: отложенная приостановка отменяется лишь настоящим пробуждением.
    changes: Arc<AtomicU64>,
    window: Arc<Mutex<Option<WebviewWindow>>>,
}

const DOZE_AFTER: Duration = Duration::from_secs(60);
/// Небольшая задержка перед приостановкой: свернул-развернул — без лишней работы.
const SUSPEND_AFTER: Duration = Duration::from_millis(1500);

impl Sleep {
    pub fn new(enabled: bool) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner { machine: Machine::new(enabled), blur_since: None })),
            generation: Arc::new(AtomicU64::new(0)),
            changes: Arc::new(AtomicU64::new(0)),
            window: Arc::new(Mutex::new(None)),
        }
    }

    pub fn attach(&self, window: WebviewWindow) {
        if let Ok(mut slot) = self.window.lock() {
            *slot = Some(window);
        }
    }

    pub fn state(&self) -> SleepState {
        self.inner.lock().map(|i| i.machine.state).unwrap_or(SleepState { state: State::Awake, reason: Reason::Input, enabled: true })
    }

    fn update(&self, change: &mut dyn FnMut(&mut Inner)) {
        let (next, prev, blur_pending) = {
            let Ok(mut inner) = self.inner.lock() else { return };
            let prev = inner.machine.state;
            change(&mut inner);
            let now = crate::util::time_ms();
            if inner.machine.focused || inner.machine.minimized {
                inner.blur_since = None;
            } else if inner.blur_since.is_none() {
                inner.blur_since = Some(now);
            }
            let elapsed = inner.blur_since.is_some_and(|t| now.saturating_sub(t) >= DOZE_AFTER.as_millis() as u64);
            let next = inner.machine.target(elapsed);
            inner.machine.state = next;
            (next, prev, inner.blur_since.is_some() && !elapsed)
        };
        let generation = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        if next != prev {
            let change = self.changes.fetch_add(1, Ordering::Relaxed) + 1;
            self.apply(next, prev, change);
        }
        if blur_pending {
            // Через 60 с без фокуса — дрёма (один таймер, без опроса).
            let this = self.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(DOZE_AFTER).await;
                if this.generation.load(Ordering::Relaxed) == generation {
                    this.update(&mut |_| {});
                }
            });
        }
    }

    fn apply(&self, next: SleepState, prev: SleepState, change: u64) {
        let Some(window) = self.window.lock().ok().and_then(|w| w.clone()) else { return };
        // Интерфейс узнаёт первым: при засыпании успевает поставить всё на паузу, при пробуждении — сразу рисует.
        let _ = window.emit("vorda:sleep", next);
        match next.state {
            State::Asleep => {
                // Свёрнуто (и во время игры): сразу малая память — WebView2 сбрасывает кэши и видеопамять процесса
                // графики; приостановка ниже снижает её ещё (документация WebView2). Владелец 27.11: ~400 МБ у WebView2.
                memory_low(&window, true);
                let this = self.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(SUSPEND_AFTER).await;
                    if this.changes.load(Ordering::Relaxed) == change && this.state().state == State::Asleep {
                        suspend(&window, true);
                    }
                });
            }
            State::Dozing => memory_low(&window, true),
            State::Awake => {
                if prev.state == State::Asleep {
                    suspend(&window, false);
                }
                memory_low(&window, false);
            }
        }
    }

    pub fn on_focus(&self, focused: bool) {
        self.update(&mut |i| {
            i.machine.focused = focused;
            if focused {
                i.machine.idle = false;
                i.machine.minimized = false;
            }
        });
    }

    pub fn on_minimized(&self, minimized: bool) {
        self.update(&mut |i| {
            if i.machine.minimized != minimized {
                i.machine.minimized = minimized;
                if !minimized {
                    i.machine.idle = false;
                }
            }
        });
    }

    pub fn set_idle(&self, idle: bool) -> SleepState {
        self.update(&mut |i| i.machine.idle = idle);
        self.state()
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.update(&mut |i| i.machine.state.enabled = enabled);
    }

    pub fn set_game(&self, running: bool) {
        self.update(&mut |i| i.machine.game = running);
    }

    /// «Смотреть друга»: не приостанавливать WebView в свёрнутом окне, пока показ разрешён.
    pub fn set_keep_awake(&self, on: bool) {
        self.update(&mut |i| i.machine.keep_awake = on);
    }

    /// «Режим сна» из Центра управления и запуск игры: свернуть окно и уснуть.
    pub fn sleep_now(&self, reason: Reason) {
        let window = self.window.lock().ok().and_then(|w| w.clone());
        self.update(&mut |i| {
            i.machine.state.reason = reason;
            i.machine.minimized = true;
        });
        if let Some(window) = window {
            let _ = window.minimize();
        }
    }
}

#[cfg(windows)]
fn suspend(window: &WebviewWindow, sleep: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_3;
    use windows_core::Interface;
    let _ = window.with_webview(move |view| {
        // SAFETY: Tauri вызывает замыкание в UI-потоке контроллера WebView2.
        unsafe {
            let controller = view.controller();
            if sleep {
                // TrySuspend работает только для скрытого WebView.
                let _ = controller.SetIsVisible(false);
                if let Ok(core) = controller.CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_3>()) {
                    let handler = webview2_com::TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())));
                    let _ = core.TrySuspend(&handler);
                }
            } else {
                if let Ok(core) = controller.CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_3>()) {
                    let _ = core.Resume();
                }
                let _ = controller.SetIsVisible(true);
            }
        }
    });
}

/// macOS/Linux: WKWebView и WebKitGTK сами душат свёрнутую страницу, интерфейс ставит всё на паузу (platform::webview).
#[cfg(not(windows))]
fn suspend(window: &WebviewWindow, sleep: bool) {
    crate::platform::webview::suspend(window, sleep);
}

#[cfg(windows)]
fn memory_low(window: &WebviewWindow, low: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    };
    use windows_core::Interface;
    let _ = window.with_webview(move |view| {
        // SAFETY: UI-поток контроллера.
        unsafe {
            if let Ok(core) = view.controller().CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_19>()) {
                let level = if low { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
                let _ = core.SetMemoryUsageTargetLevel(level);
            }
        }
    });
}

#[cfg(not(windows))]
fn memory_low(window: &WebviewWindow, low: bool) {
    crate::platform::webview::memory_low(window, low);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transitions() {
        let mut m = Machine::new(true);
        assert_eq!(m.target(false).state, State::Awake);
        m.focused = false;
        assert_eq!(m.target(false).state, State::Awake);
        assert_eq!(m.target(true), SleepState { state: State::Dozing, reason: Reason::Blur, enabled: true });
        m.minimized = true;
        m.game = true;
        assert_eq!(m.target(true), SleepState { state: State::Asleep, reason: Reason::Game, enabled: true });
        m.minimized = false;
        m.focused = true;
        m.idle = true;
        assert_eq!(m.target(false).reason, Reason::Idle);
        m.state.enabled = false;
        assert_eq!(m.target(true).state, State::Awake);
    }

    /// L14 (22.11): «Вернуться в лаунчер», пока Minecraft открыт. Игра сама по себе не держит окно во сне:
    /// развернул и сфокусировал окно — ядро бодрствует (интерфейс снимает свой сон «из-за игры» и шлёт set_idle(false)).
    /// Свернул снова — сон с причиной «игра».
    #[test]
    fn wake_while_game_runs() {
        let mut m = Machine::new(true);
        m.game = true;
        m.minimized = true;
        assert_eq!(m.target(false), SleepState { state: State::Asleep, reason: Reason::Game, enabled: true });
        m.minimized = false;
        m.focused = true;
        m.idle = false;
        assert_eq!(m.target(false), SleepState { state: State::Awake, reason: Reason::Input, enabled: true });
        // интерфейс показывает экран «Лаунчер спит» и шлёт set_idle(true) — дрёма, окно не сворачивается
        m.idle = true;
        assert_eq!(m.target(false).state, State::Dozing);
        m.idle = false;
        m.minimized = true;
        assert_eq!(m.target(false).reason, Reason::Game);
    }
}
