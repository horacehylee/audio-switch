use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

use tauri::{AppHandle, Emitter, LogicalSize, Manager, WebviewWindow, WindowEvent};
use tauri_plugin_positioner::{Position, WindowExt};

use crate::webview_memory;

pub const WINDOW: &str = "main";
const PANEL_WIDTH: f64 = 320.0;
const PANEL_STATUS_HEIGHT: f64 = 296.0;
const PANEL_SETTINGS_HEIGHT: f64 = 424.0;
const BLUR_DISMISS_DELAY: Duration = Duration::from_millis(100);

/// Cancels stale blur dismissals when a tray click races a focus-loss event.
/// Public for lib.rs to manage it before any window event fires.
#[derive(Default)]
pub struct DismissGuard {
    generation: AtomicU64,
}

impl DismissGuard {
    pub fn cancel_pending(&self) -> u64 {
        self.generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn token(&self) -> u64 {
        self.generation.load(Ordering::SeqCst)
    }

    pub fn is_current(&self, token: u64) -> bool {
        self.token() == token
    }
}

pub fn window<'a>(app: &'a AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(WINDOW)
}

pub fn show_panel(app: &AppHandle) {
    let Some(w) = window(app) else { return };
    app.state::<DismissGuard>().cancel_pending();
    webview_memory::set_inactive(&w, false);
    set_size(&w, PANEL_STATUS_HEIGHT);
    position(&w, PANEL_STATUS_HEIGHT);
    let _ = w.show();
    let _ = w.set_focus();
    let _ = app.emit("panel-shown", ());
    crate::commands::emit_changed(app);
}

pub fn set_screen(app: &AppHandle, screen: &str) {
    let Some(w) = window(app) else { return };
    let height = if screen == "settings" { PANEL_SETTINGS_HEIGHT } else { PANEL_STATUS_HEIGHT };
    set_size(&w, height);
    position(&w, height);
}

pub fn hide(app: &AppHandle) {
    let Some(w) = window(app) else { return };
    if w.hide().is_err() {
        return;
    }
    webview_memory::set_inactive(&w, true);
}

pub fn toggle(app: &AppHandle) {
    let Some(w) = window(app) else { return };
    if w.is_visible().unwrap_or(false) {
        hide(app);
    } else {
        show_panel(app);
    }
}

pub fn handle_window_event(window: &tauri::Window, event: &WindowEvent) {
    if window.label() != WINDOW {
        return;
    }
    if let WindowEvent::Focused(false) = event {
        let app = window.app_handle().clone();
        let token = app.state::<DismissGuard>().token();
        schedule_blur_dismiss(app, token);
    }
}

fn set_size(w: &WebviewWindow, height: f64) {
    let _ = w.set_size(LogicalSize::new(PANEL_WIDTH, height));
}

fn position(w: &WebviewWindow, _height: f64) {
    let _ = w.as_ref().window().move_window_constrained(Position::TrayCenter);
}

fn schedule_blur_dismiss(app: AppHandle, token: u64) {
    thread::spawn(move || {
        thread::sleep(BLUR_DISMISS_DELAY);
        let value = app.clone();
        let _ = app.run_on_main_thread(move || {
            let guard_current = value.state::<DismissGuard>().is_current(token);
            let Some(w) = window(&value) else { return };
            let still_unfocused = w.is_focused().is_ok_and(|focused| !focused);
            if guard_current && still_unfocused {
                hide(&value);
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::DismissGuard;

    #[test]
    fn tray_click_invalidates_pending_blur_dismissal() {
        let guard = DismissGuard::default();
        let pending = guard.token();
        guard.cancel_pending();
        assert!(!guard.is_current(pending));
    }
}
