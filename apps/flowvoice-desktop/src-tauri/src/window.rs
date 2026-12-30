//! Window helpers: the floating widget sits bottom-centre above everything, the main window is the settings app.

use tauri::{AppHandle, Manager, PhysicalPosition, WebviewWindow};

use crate::logic::widget_position;

/// Height of the widget in physical pixels (kept in sync with `tauri.conf.json`).
const WIDGET_HEIGHT: i32 = 148;
const WIDGET_WIDTH: i32 = 420;

pub fn widget(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("widget")
}

pub fn show_widget(app: &AppHandle) -> Option<WebviewWindow> {
    let window = widget(app)?;
    place_bottom_center(&window);
    let _ = window.show();
    Some(window)
}

pub fn hide_widget(app: &AppHandle) {
    if let Some(window) = widget(app) {
        let _ = window.hide();
    }
}

pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Bottom-centre, 96 px above the bottom edge, horizontally centred on the primary monitor.
fn place_bottom_center(window: &WebviewWindow) {
    let Ok(Some(monitor)) = window.primary_monitor() else { return };
    let size = monitor.size();
    let position = monitor.position();
    let (x, y) = widget_position(
        (position.x, position.y),
        (size.width, size.height),
        monitor.scale_factor(),
        (WIDGET_WIDTH, WIDGET_HEIGHT),
    );
    let _ = window.set_position(PhysicalPosition::new(x, y));
}