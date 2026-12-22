use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use karamon_core::auth::{AuthError, LoginAttempt};
use tauri::{AppHandle, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::main_window::BACKGROUND;

const LABEL: &str = "microsoft-login";
const LOGIN_TIMEOUT: Duration = Duration::from_mins(5);

pub(crate) fn browse(app: &AppHandle, attempt: &LoginAttempt) -> Result<String, AuthError> {
    let address =
        Url::parse(&attempt.url()).map_err(|cause| AuthError::LoginPage(cause.to_string()))?;
    let (answer, answered) = mpsc::channel();
    let closed = answer.clone();
    let visited = attempt.clone();
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::External(address))
        .title("Karamon · Connexion Microsoft")
        .inner_size(520.0, 720.0)
        .center()
        .background_color(BACKGROUND)
        .incognito(true)
        .on_navigation(move |url| {
            visited
                .answer(url)
                .is_none_or(|found| answer.send(found).is_err())
        })
        .build()
        .map_err(|cause| AuthError::LoginPage(cause.to_string()))?;
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            drop(closed.send(Err(AuthError::LoginCancelled)));
        }
    });
    let code = answered
        .recv_timeout(LOGIN_TIMEOUT)
        .unwrap_or_else(|cause| {
            Err(match cause {
                RecvTimeoutError::Timeout => AuthError::LoginTimedOut,
                RecvTimeoutError::Disconnected => AuthError::LoginCancelled,
            })
        });
    let closing = window.destroy();
    code.and_then(|code| {
        closing
            .map(|()| code)
            .map_err(|cause| AuthError::LoginPage(cause.to_string()))
    })
}
