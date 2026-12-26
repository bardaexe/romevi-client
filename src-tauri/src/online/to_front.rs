// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The launcher's window as the player needs it: told what is new, and in front of everything while a join
//! waits for their answer ([`super::join_prompt`]).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use tauri::{AppHandle, Emitter, Manager};

static APP: OnceLock<AppHandle> = OnceLock::new();
/// The window was brought to the front for a question and is still on top.
static RAISED: AtomicBool = AtomicBool::new(false);
/// The last join was asked for in Home, over the game.
static FROM_HOME: AtomicBool = AtomicBool::new(false);

/// The window is there: questions can be asked in it.
pub(crate) fn init(app: AppHandle) {
    let _ = APP.set(app);
}

/// Whether the launcher has a window to ask the player in (not `romevi cli`).
pub(super) fn has_window() -> bool {
    APP.get().is_some()
}

/// A join was asked for, in Home or in the launcher's window.
pub(crate) fn join_from(home: bool) {
    FROM_HOME.store(home, Ordering::Release);
}

/// The question changed: the windows show it, and the launcher's comes to the front for a new one, or goes
/// back among the other windows when none is left. One about a join from Home is read there: in front of
/// the game the launcher would hide it.
pub(super) fn question_changed() {
    let Some(app) = APP.get() else { return };
    let raise = super::join_prompt::current().is_some() && !FROM_HOME.load(Ordering::Acquire);
    let was = RAISED.swap(raise, Ordering::AcqRel);
    if let Some(window) = app.get_webview_window("main") {
        match (raise, was) {
            (true, false) => bring_to_front(&window),
            (false, true) => {
                let _ = window.set_always_on_top(false);
                let _ = window.request_user_attention(None);
            }
            _ => {}
        }
    }
    tell_window();
}

/// The windows show what is new now.
pub(crate) fn tell_window() {
    if let Some(app) = APP.get() {
        let _ = app.emit("launcher://changed", ());
    }
}

/// Above every other window, with the keyboard. Windows gives the foreground only to the program
/// the player last used, so: the window shows and leaves the taskbar (`unminimize`), goes on top
/// of all windows (`set_always_on_top`, which needs no foreground), takes the focus
/// (`set_focus`: tao's own way past the foreground lock, a synthetic Alt press before
/// `SetForegroundWindow`), and flashes in the taskbar until the player looks
/// (`request_user_attention`), for when the system still refuses. A game in exclusive fullscreen
/// may still cover it.
fn bring_to_front(window: &tauri::WebviewWindow) {
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_always_on_top(true);
    let _ = window.set_focus();
    let _ = window.request_user_attention(Some(tauri::UserAttentionType::Critical));
}
