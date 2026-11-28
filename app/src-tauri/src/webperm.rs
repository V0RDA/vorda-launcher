//! Разрешения WebView2 для «Смотреть друга» (docs/features/watch.md): захват окна игры (getDisplayMedia) и микрофон.
//! По умолчанию — запрет всего. Разрешается только:
//! - захват экрана/окна — один раз в течение 30 с после того, как игрок сам нажал «Начать показ»;
//! - микрофон — пока включён «Голосовой» (игрок нажал сам);
//! - и только для страницы самого лаунчера (те же адреса, что пускает навигация окна).
//!
//! Камера, геолокация, уведомления, буфер обмена, MIDI и всё остальное — запрещено всегда.
//! Сама функция за флагом сайта (`WATCH_ENABLED`): интерфейс вызывает `watch_arm` только когда сайт её включил.
use std::sync::Mutex;

const SCREEN_WINDOW_MS: u64 = 30_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Microphone,
    ScreenCapture,
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Arm {
    /// До какого времени (мс) можно начать захват экрана; 0 — нельзя.
    pub screen_until: u64,
    /// Голосовой включён игроком.
    pub mic: bool,
}

static ARM: Mutex<Arm> = Mutex::new(Arm { screen_until: 0, mic: false });

/// Страница самого лаунчера: собранная (`http://tauri.localhost`, `tauri://localhost`) или dev-сервер в отладке.
pub fn own_origin(uri: &str) -> bool {
    let Ok(url) = url::Url::parse(uri) else { return false };
    let packaged = matches!((url.scheme(), url.host_str()), ("http" | "https", Some("tauri.localhost")) | ("tauri", Some("localhost")));
    let dev = cfg!(debug_assertions) && url.scheme() == "http" && url.host_str() == Some("127.0.0.1") && url.port() == Some(1420);
    (packaged && url.port().is_none()) || dev
}

/// Решение по запросу разрешения. Захват экрана расходует «взвод»: следующий захват — только после нового нажатия.
pub fn decide(kind: Kind, uri: &str, now_ms: u64, arm: &mut Arm) -> bool {
    if !own_origin(uri) {
        return false;
    }
    match kind {
        Kind::Microphone => arm.mic,
        Kind::ScreenCapture if now_ms <= arm.screen_until => {
            arm.screen_until = 0;
            true
        }
        _ => false,
    }
}

/// Игрок нажал «Начать показ» (`screen`) или включил/выключил «Голосовой» (`mic`).
pub fn arm(kind: &str, on: bool) -> crate::util::Res<()> {
    let mut a = ARM.lock().unwrap_or_else(|e| e.into_inner());
    match kind {
        "screen" => a.screen_until = if on { crate::util::time_ms() + SCREEN_WINDOW_MS } else { 0 },
        "mic" => a.mic = on,
        _ => return Err("Неизвестное разрешение.".into()),
    }
    Ok(())
}

fn decide_now(kind: Kind, uri: &str) -> bool {
    let mut a = ARM.lock().unwrap_or_else(|e| e.into_inner());
    decide(kind, uri, crate::util::time_ms(), &mut a)
}

/// Подписка на запросы разрешений WebView2 главного окна.
#[cfg(windows)]
pub fn attach(window: &tauri::WebviewWindow) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_27, COREWEBVIEW2_PERMISSION_KIND, COREWEBVIEW2_PERMISSION_KIND_MICROPHONE, COREWEBVIEW2_PERMISSION_STATE_ALLOW,
        COREWEBVIEW2_PERMISSION_STATE_DENY,
    };
    use webview2_com::{PermissionRequestedEventHandler, ScreenCaptureStartingEventHandler};
    use windows_core::{Interface, PWSTR};

    let _ = window.with_webview(|view| {
        // SAFETY: вызовы COM на потоке WebView2, который даёт with_webview.
        unsafe {
            let Ok(core) = view.controller().CoreWebView2() else { return };
            let mut token = 0i64;
            let permissions = PermissionRequestedEventHandler::create(Box::new(|_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut uri = PWSTR::null();
                args.Uri(&mut uri)?;
                let uri = webview2_com::take_pwstr(uri);
                let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
                args.PermissionKind(&mut kind)?;
                let kind = if kind == COREWEBVIEW2_PERMISSION_KIND_MICROPHONE { Kind::Microphone } else { Kind::Other };
                let state = if decide_now(kind, &uri) { COREWEBVIEW2_PERMISSION_STATE_ALLOW } else { COREWEBVIEW2_PERMISSION_STATE_DENY };
                args.SetState(state)
            }));
            let _ = core.add_PermissionRequested(&permissions, &mut token);
            // Захват экрана/окна (getDisplayMedia) — отдельное событие WebView2 (рантайм 1.0.2470+). На старом рантайме
            // события нет, и перехватить захват ядро не может: действует поведение WebView2 по умолчанию (системный
            // выбор окна). Окно лаунчера грузит только свои страницы, поэтому риск ограничен.
            if let Ok(core27) = core.cast::<ICoreWebView2_27>() {
                let screen = ScreenCaptureStartingEventHandler::create(Box::new(|sender, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut uri = PWSTR::null();
                    if let Some(sender) = sender {
                        sender.Source(&mut uri)?;
                    }
                    let uri = webview2_com::take_pwstr(uri);
                    let allow = decide_now(Kind::ScreenCapture, &uri);
                    args.SetCancel(!allow)?;
                    args.SetHandled(true)
                }));
                let _ = core27.add_ScreenCaptureStarting(&screen, &mut token);
            }
        }
    });
}

/// Linux (WebKitGTK): та же политика через сигнал `permission-request`. Без обработчика WebKitGTK запрещает
/// всё, а `getUserMedia`/WebRTC по умолчанию выключены вовсе — включаем их, доступ решает `decide`.
/// Захват экрана в WebKitGTK — запрос `UserMediaPermissionRequest` без аудио и видео-устройства.
#[cfg(target_os = "linux")]
pub fn attach(window: &tauri::WebviewWindow) {
    use webkit2gtk::glib::prelude::Cast;
    use webkit2gtk::{PermissionRequestExt, SettingsExt, UserMediaPermissionRequest, UserMediaPermissionRequestExt, WebViewExt};
    let _ = window.with_webview(|view| {
        let webview = view.inner();
        if let Some(settings) = WebViewExt::settings(&webview) {
            settings.set_enable_media_stream(true);
            settings.set_enable_webrtc(true);
        }
        webview.connect_permission_request(|webview, request| {
            let uri = webview.uri().map(|u| u.to_string()).unwrap_or_default();
            let kind = match request.downcast_ref::<UserMediaPermissionRequest>() {
                Some(media) => match (media.is_for_audio_device(), media.is_for_video_device()) {
                    (true, false) => Kind::Microphone,
                    (false, false) => Kind::ScreenCapture,
                    _ => Kind::Other, // камера (в том числе вместе с микрофоном) — всегда отказ
                },
                None => Kind::Other,
            };
            if decide_now(kind, &uri) {
                request.allow();
            } else {
                request.deny();
            }
            true
        });
    });
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn attach(_window: &tauri::WebviewWindow) {}

#[cfg(test)]
mod tests {
    use super::*;

    const OWN: &str = "http://tauri.localhost/watch";

    #[test]
    fn nothing_is_allowed_by_default() {
        let mut arm = Arm::default();
        for kind in [Kind::Microphone, Kind::ScreenCapture, Kind::Other] {
            assert!(!decide(kind, OWN, 1, &mut arm), "{kind:?}");
        }
    }

    #[test]
    fn screen_capture_once_after_the_click_and_only_for_our_page() {
        let mut arm = Arm { screen_until: 30_000, mic: false };
        assert!(!decide(Kind::ScreenCapture, "https://evil.example/", 10, &mut arm));
        assert!(!decide(Kind::ScreenCapture, "http://tauri.localhost.evil.example/", 10, &mut arm));
        assert!(!decide(Kind::ScreenCapture, "http://tauri.localhost:8080/", 10, &mut arm));
        assert!(decide(Kind::ScreenCapture, OWN, 10, &mut arm));
        // Взвод израсходован: второй захват — только после нового нажатия.
        assert!(!decide(Kind::ScreenCapture, OWN, 11, &mut arm));
        // Окно 30 с прошло — нельзя.
        let mut late = Arm { screen_until: 30_000, mic: false };
        assert!(!decide(Kind::ScreenCapture, OWN, 30_001, &mut late));
    }

    #[test]
    fn microphone_only_while_voice_is_on_and_camera_never() {
        let mut arm = Arm { screen_until: u64::MAX, mic: true };
        assert!(decide(Kind::Microphone, OWN, 1, &mut arm));
        assert!(decide(Kind::Microphone, "tauri://localhost/", 1, &mut arm));
        assert!(!decide(Kind::Microphone, "https://playvorda.ru/", 1, &mut arm));
        assert!(!decide(Kind::Other, OWN, 1, &mut arm), "камера, геолокация и прочее — никогда");
        arm.mic = false;
        assert!(!decide(Kind::Microphone, OWN, 1, &mut arm));
    }

    #[test]
    fn arm_command_validates_kind() {
        assert!(arm("camera", true).is_err());
        assert!(arm("mic", false).is_ok());
    }
}
