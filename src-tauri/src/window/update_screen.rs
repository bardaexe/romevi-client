// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The update screen: a small, borderless dark window that takes the launcher's
//! place while ROME VI downloads its own update and restarts into it, as the
//! big game launchers do. The page is the launcher's own (`src/features/updater`),
//! told apart by this window's label. "Not now", or closing it any other way,
//! brings the launcher back; a download goes on there.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

pub const LABEL: &str = "updater";

/// The window's size, in logical pixels. Kept in step with the page's layout.
const WIDTH: f64 = 460.0;
const HEIGHT: f64 = 280.0;
/// The window's colour before its page draws (red, green, blue, alpha): the dark theme's
/// background.
const BACKGROUND: tauri::window::Color = tauri::window::Color(11, 9, 16, 255);

/// Set as the launcher quits into its update: the screen closing then brings nothing back.
pub static QUITTING: AtomicBool = AtomicBool::new(false);

/// Hides the launcher's window and shows the update screen in its place.
pub fn open(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.unminimize();
        return window.set_focus();
    }
    // Windows deadlocks on a window made inside a command: it is made on its own thread.
    let app = app.clone();
    std::thread::spawn(move || {
        let built = WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::App("index.html".into()))
            .title(crate::core::brand::NAME)
            .inner_size(WIDTH, HEIGHT)
            .resizable(false)
            .maximizable(false)
            .minimizable(false)
            .decorations(false)
            .background_color(BACKGROUND)
            .center()
            .focused(true)
            .build();
        let Ok(window) = built else {
            // No screen to show: the launcher stays, the download goes on.
            return;
        };
        let handle = app.clone();
        window.on_window_event(move |event| {
            if matches!(event, WindowEvent::Destroyed) && !QUITTING.load(Ordering::Relaxed) {
                show_launcher(&handle);
            }
        });
        if let Some(main) = app.get_webview_window("main") {
            let _ = main.hide();
        }
    });
    Ok(())
}

/// Closes the update screen; the launcher's window comes back as it was.
pub fn close(app: &AppHandle) {
    show_launcher(app);
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.close();
    }
}

fn show_launcher(app: &AppHandle) {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.show();
        let _ = main.unminimize();
        let _ = main.set_focus();
    }
}
