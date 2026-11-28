//! Окно входа Microsoft login.live.com (L20, запасной публичный клиент) — только в настоящем приложении.
//!
//! Оконный код Tauri (WebviewWindowBuilder, destroy) тянет в бинарник импорт `TaskDialogIndirect` из comctl32,
//! а он разрешается только с манифестом Common Controls v6. У exe лаунчера манифест есть (tauri_build), у тестового
//! бинарника библиотеки — нет: тесты падали при загрузке с 0xc0000139. Поэтому настоящее окно — `#[cfg(not(test))]`,
//! а в тестах — заглушка. Логика входа (redirect, разрешённые страницы, обмен кода) живёт в `msa.rs` и тестируется там.

/// Закрыть окно входа (без ожидания: закрытие уходит в цикл событий).
pub type Closer = Box<dyn FnOnce() + Send>;

/// Открывает окно `url`. `on_navigation` решает каждый переход (false — отменить), `on_closed` — окно уничтожено
/// (игроком или нами). Окно — InPrivate, новые окна запрещены, дочернее для главного.
#[cfg(not(test))]
pub fn open<N, C>(app: &tauri::AppHandle, label: String, url: url::Url, on_navigation: N, on_closed: C) -> Result<Closer, String>
where
    N: Fn(&url::Url) -> bool + Send + 'static,
    C: Fn() + Send + 'static,
{
    use tauri::{webview::NewWindowResponse, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
    let failed = || "Не удалось открыть окно входа Microsoft. Перезапусти лаунчер и попробуй снова.".to_string();
    let mut builder = WebviewWindowBuilder::new(app, label, WebviewUrl::External(url))
        .title("Вход Microsoft — VORDA")
        .inner_size(500.0, 680.0)
        .min_inner_size(380.0, 480.0)
        .center()
        .focused(true)
        .incognito(true)
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .on_navigation(on_navigation);
    if let Some(main) = app.get_webview_window("main") {
        builder = builder.parent(&main).map_err(|_| failed())?;
    }
    let window = builder.build().map_err(|_| failed())?;
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            on_closed();
        }
    });
    Ok(Box::new(move || {
        // Через асинхронную задачу: отмена может прийти командой в главном потоке.
        tauri::async_runtime::spawn(async move {
            let _ = window.destroy();
        });
    }))
}

/// В тестовом бинарнике окон нет (см. комментарий модуля).
#[cfg(test)]
pub fn open<N, C>(_app: &tauri::AppHandle, _label: String, _url: url::Url, _on_navigation: N, _on_closed: C) -> Result<Closer, String>
where
    N: Fn(&url::Url) -> bool + Send + 'static,
    C: Fn() + Send + 'static,
{
    Err("В тестах окно входа не открывается.".into())
}
