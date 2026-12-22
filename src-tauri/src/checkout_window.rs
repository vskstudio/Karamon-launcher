use std::sync::mpsc;

use karamon_core::shop::{CheckoutNavigation, CheckoutOutcome};
use tauri::webview::{Color, NewWindowResponse, PageLoadEvent, PermissionResponse};
use tauri::{AppHandle, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

const LABEL: &str = "checkout";
const WHITE: Color = Color(255, 255, 255, 255);
const NAVIGATION_HOOK_SEES_FRAMES: bool = !cfg!(windows);

pub(crate) fn pay(
    app: &AppHandle,
    parent: Option<&WebviewWindow>,
    page: Url,
) -> tauri::Result<CheckoutOutcome> {
    let (answer, answered) = mpsc::channel();
    let closed = answer.clone();
    let strayed = answer.clone();
    let mut builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::External(page))
        .title("Paiement sécurisé")
        .inner_size(520.0, 760.0)
        .min_inner_size(420.0, 560.0)
        .center()
        .background_color(WHITE)
        .incognito(true)
        .on_permission_request(|_, _| PermissionResponse::Deny)
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .on_navigation(move |url| {
            let outcome = match CheckoutNavigation::of(url) {
                CheckoutNavigation::Allowed => return true,
                CheckoutNavigation::Blocked => return NAVIGATION_HOOK_SEES_FRAMES,
                CheckoutNavigation::Paid => CheckoutOutcome::Paid,
                CheckoutNavigation::Cancelled => CheckoutOutcome::Cancelled,
            };
            drop(answer.send(outcome));
            false
        })
        .on_page_load(move |_, page| {
            if page.event() == PageLoadEvent::Started
                && CheckoutNavigation::of(page.url()) == CheckoutNavigation::Blocked
            {
                drop(strayed.send(CheckoutOutcome::Failed));
            }
        });
    if let Some(parent) = parent {
        builder = builder.parent(parent)?;
    }
    let window = builder.build()?;
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            drop(closed.send(CheckoutOutcome::Cancelled));
        }
    });
    let locked = parent.map_or(Ok(()), |parent| parent.set_enabled(false));
    let outcome = answered.recv().unwrap_or(CheckoutOutcome::Cancelled);
    let unlocked = parent.map_or(Ok(()), |parent| parent.set_enabled(true));
    let closing = window.destroy();
    locked.and(unlocked).and(closing).map(|()| outcome)
}
