//! Сон WebView на Linux (Windows-часть — `ICoreWebView2_3::TrySuspend` в sleep.rs).
//!
//! У WebKitGTK нет публичного аналога `TrySuspend`/`MemoryUsageTargetLevel`.
//! Зато движок сам душит скрытую страницу: свёрнутое или перекрытое окно получает
//! `document.visibilityState = "hidden"`, `requestAnimationFrame` останавливается, таймеры
//! прореживаются до ~1 раза в секунду. Интерфейс VORDA поверх этого
//! сам ставит на паузу сцену, частицы, звук и свои таймеры — по событию `vorda:sleep` и по
//! `visibilitychange` (`app/src/lib/state/sleep.svelte.ts`). Поэтому здесь нативных вызовов нет,
//! а ядро (игра, загрузки, VORDA Link) продолжает работать как на Windows.
//!
//! Если на реальном Linux замеры покажут заметную нагрузку в свёрнутом окне — место для
//! нативной добавки здесь.
#[cfg(not(windows))]
pub fn suspend(_window: &tauri::WebviewWindow, _sleep: bool) {}

#[cfg(not(windows))]
pub fn memory_low(_window: &tauri::WebviewWindow, _low: bool) {}
