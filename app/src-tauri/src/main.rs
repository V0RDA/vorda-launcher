#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
fn main() {
    // Аудит безопасности R2-3: DLL — только из System32, а не из папки лаунчера. Первой строкой: отложенно
    // загружаемые системные DLL (build.rs) грузятся уже по этому правилу. WebView2 подключён статически,
    // EmbeddedBrowserWebView.dll он грузит по полному пути — правило ему не мешает.
    #[cfg(windows)]
    // SAFETY: вызов без указателей; меняет только порядок поиска DLL для процесса.
    unsafe {
        use windows_sys::Win32::System::LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32};
        SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    }
    vorda_core::run()
}
