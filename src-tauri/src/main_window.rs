use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use karamon_core::play::KeepAliveWindow;
use karamon_core::shared::file_log::FileLog;
use karamon_core::shared::window_size::{
    Size, initial_window_size, interface_scale, minimum_window_size,
};
use tauri::webview::{Color, NewWindowResponse, PageLoadEvent};
use tauri::{
    AppHandle, Emitter, Manager, Monitor, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};
use tauri_plugin_opener::OpenerExt;

use crate::launcher::Launcher;
use crate::request::is_web_address;

pub(crate) const LABEL: &str = "main";
pub(crate) const BACKGROUND: Color = Color(10, 10, 10, 255);
const UNKNOWN_SCREEN: Size = Size {
    width: 1920.0,
    height: 1080.0,
};

#[derive(Debug, Clone)]
pub(crate) struct MainWindow {
    app: AppHandle,
    log: Arc<FileLog>,
}

impl MainWindow {
    pub(crate) fn new(app: AppHandle, log: Arc<FileLog>) -> Self {
        Self { app, log }
    }

    pub(crate) fn current(&self) -> Option<WebviewWindow> {
        self.app.get_webview_window(LABEL)
    }

    pub(crate) fn open(&self) -> tauri::Result<()> {
        let work_area = self.work_area();
        let size = initial_window_size(work_area);
        let minimum = minimum_window_size(work_area);
        let zoom = interface_scale(work_area);
        let browser = self.clone();
        let log = Arc::clone(&self.log);
        let window = WebviewWindowBuilder::new(&self.app, LABEL, WebviewUrl::default())
            .title("Karamon Launcher")
            .inner_size(size.width, size.height)
            .min_inner_size(minimum.width, minimum.height)
            .center()
            .decorations(false)
            .background_color(BACKGROUND)
            .visible(false)
            .on_navigation(is_the_interface)
            .on_new_window(move |url, _| {
                browser.open_outside(url.as_str());
                NewWindowResponse::Deny
            })
            .on_page_load(move |window, page| {
                if page.event() != PageLoadEvent::Finished {
                    return;
                }
                if let Err(cause) = window.set_zoom(zoom).and_then(|()| window.show()) {
                    log.error(&format!(
                        "Fenêtre du launcher impossible à afficher : {cause}"
                    ));
                }
                window.state::<Launcher>().interface_ready();
            })
            .build()?;
        self.report_visibility(&window);
        Ok(())
    }

    fn report_visibility(&self, window: &WebviewWindow) {
        let watched = window.clone();
        let log = Arc::clone(&self.log);
        let last = AtomicBool::new(true);
        window.on_window_event(move |event| {
            if !matches!(event, WindowEvent::Resized(_) | WindowEvent::Focused(_)) {
                return;
            }
            let visible = is_shown(&watched).unwrap_or(true);
            if last.swap(visible, Ordering::Relaxed) == visible {
                return;
            }
            if let Err(cause) = watched.emit_to(LABEL, "window:visible", visible) {
                log.warn(&format!("Visibilité de la fenêtre non transmise : {cause}"));
            }
        });
    }

    pub(crate) fn minimize(&self) -> tauri::Result<()> {
        self.current().map_or(Ok(()), |window| window.minimize())
    }

    pub(crate) fn toggle_maximize(&self) -> tauri::Result<()> {
        self.current().map_or(Ok(()), |window| {
            if window.is_maximized()? {
                window.unmaximize()
            } else {
                window.maximize()
            }
        })
    }

    pub(crate) fn close_window(&self) -> tauri::Result<()> {
        self.current().map_or(Ok(()), |window| window.close())
    }

    fn open_outside(&self, address: &str) {
        if !is_web_address(address) {
            return;
        }
        if let Err(cause) = self.app.opener().open_url(address, None::<&str>) {
            self.log.warn(&format!(
                "Lien impossible à ouvrir dans le navigateur : {cause}"
            ));
        }
    }

    fn bring_back(&self) -> tauri::Result<()> {
        let Some(window) = self.current() else {
            return self.open();
        };
        if window.is_minimized()? {
            window.unminimize()?;
        }
        window.show()?;
        window.set_focus()
    }

    fn work_area(&self) -> Size {
        self.known(self.app.primary_monitor())
            .or_else(|| {
                let all = self.app.available_monitors();
                self.known(all.map(|monitors| monitors.into_iter().next()))
            })
            .map_or(UNKNOWN_SCREEN, |monitor| logical_work_area(&monitor))
    }

    fn known(&self, monitor: tauri::Result<Option<Monitor>>) -> Option<Monitor> {
        monitor.unwrap_or_else(|cause| {
            self.log.warn(&format!("Écran introuvable : {cause}"));
            None
        })
    }

    fn logged(&self, outcome: tauri::Result<()>) {
        if let Err(cause) = outcome {
            self.log.warn(&format!("Fenêtre du launcher : {cause}"));
        }
    }
}

impl KeepAliveWindow for MainWindow {
    fn hide(&self) {
        self.logged(self.current().map_or(Ok(()), |window| window.hide()));
    }

    fn reveal(&self) {
        self.logged(self.bring_back());
    }

    fn close(&self) {
        self.logged(self.close_window());
    }

    fn quit(&self) {
        self.app.exit(0);
    }
}

fn is_shown(window: &WebviewWindow) -> tauri::Result<bool> {
    Ok(window.is_visible()? && !window.is_minimized()?)
}

fn logical_work_area(monitor: &Monitor) -> Size {
    let area = monitor.work_area().size.to_logical(monitor.scale_factor());
    Size {
        width: area.width,
        height: area.height,
    }
}

fn is_the_interface(url: &Url) -> bool {
    url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_never_leaves_the_interface() {
        let stays = |address: &str| is_the_interface(&Url::parse(address).unwrap());
        assert!(stays("tauri://localhost/index.html") && stays("http://tauri.localhost/"));
        assert!(!stays("https://karamon.fr/") && !stays("https://tauri.localhost.exemple.fr/"));
    }
}
