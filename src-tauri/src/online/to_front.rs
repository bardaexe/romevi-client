// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Where the player is asked: the launcher's window and Home, both told what is new; the window comes in
//! front of everything while a join waits for an answer there ([`super::join_prompt`]). Beside a game another
//! launcher started there is Home alone.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use tauri::{AppHandle, Manager};

/// Tells the window and Home that something changed.
type Tell = Box<dyn Fn() + Send + Sync>;

/// The program with the launcher's window; not set beside another launcher's game.
static APP: OnceLock<AppHandle> = OnceLock::new();
static TELL: OnceLock<Tell> = OnceLock::new();
/// The window was brought to the front for a question and is still on top.
static RAISED: AtomicBool = AtomicBool::new(false);
/// The last join was asked for in Home, over the game.
static FROM_HOME: AtomicBool = AtomicBool::new(false);

/// The launcher's window is there, and Home: questions can be asked in both, which `tell` reaches.
pub(crate) fn init(app: AppHandle, tell: impl Fn() + Send + Sync + 'static) {
    let _ = APP.set(app);
    init_home(tell);
}

/// Home alone is there, which `tell` reaches: questions can be asked in it.
pub(crate) fn init_home(tell: impl Fn() + Send + Sync + 'static) {
    let _ = TELL.set(Box::new(tell));
}

/// Whether the player can be asked: in the launcher's window or in Home (not with `romevi cli`).
pub(super) fn can_ask() -> bool {
    TELL.get().is_some()
}

/// A join was asked for, in Home or in the launcher's window.
pub(crate) fn join_from(home: bool) {
    FROM_HOME.store(home, Ordering::Release);
}

/// The question changed: the windows show it, and the launcher's comes to the front for a new one, or goes
/// back among the other windows when none is left. One about a join from Home is read there: in front of
/// the game the launcher would hide it.
pub(super) fn question_changed() {
    raise_window();
    tell_window();
}

/// The launcher's window comes to the front or goes back, where there is one.
fn raise_window() {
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
}

/// The window and Home show what is new now.
pub(crate) fn tell_window() {
    if let Some(tell) = TELL.get() {
        tell();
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    static TOLD: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn beside_another_launchers_game_home_alone_is_asked_in_and_told() {
        assert!(!can_ask(), "nobody is there yet");
        init_home(|| {
            TOLD.fetch_add(1, Ordering::Relaxed);
        });
        assert!(can_ask());
        question_changed();
        assert!(TOLD.load(Ordering::Relaxed) >= 1);
    }
}
