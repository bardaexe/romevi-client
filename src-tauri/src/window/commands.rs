// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The window's Tauri commands that also act on its windows: `act` (the update screen, quitting)
//! and the in-game bar's.

use crate::api;
use crate::api::actions::LibraryAction;
use crate::api::commands::off_window;
use crate::api::commands::Shared;
use crate::api::Action;
use crate::window::ingame_bar;
use crate::window::update_screen;

#[tauri::command]
pub(crate) async fn act(
    action: Action,
    handle: tauri::AppHandle,
) -> Result<serde_json::Value, String> {
    act_from(action, handle, false).await
}

/// [`act`], for the window or for Home (`home`): a join from Home asks its question there.
pub(crate) async fn act_from(
    action: Action,
    handle: tauri::AppHandle,
    home: bool,
) -> Result<serde_json::Value, String> {
    if action.joins() {
        crate::online::to_front::join_from(home);
    }
    off_window(handle, move |state, handle| act_now(action, state, handle)).await
}

pub(crate) fn act_now(
    action: Action,
    state: &Shared,
    handle: &tauri::AppHandle,
) -> Result<serde_json::Value, String> {
    let mut app = state.app.lock().unwrap();
    app.follow_settings();
    let outcome = app.act(action);
    state.persist(&app);
    // The launcher's messages are English; the window shows them in the player's language.
    match outcome.map_err(|error| crate::core::i18n::localize(&error))? {
        api::Outcome::Value(value) => Ok(value),
        api::Outcome::Exit => {
            update_screen::QUITTING.store(true, std::sync::atomic::Ordering::Relaxed);
            handle.exit(0);
            Ok(serde_json::Value::Null)
        }
        api::Outcome::OpenUpdateScreen => {
            update_screen::open(handle).map_err(|error| error.to_string())?;
            Ok(serde_json::Value::Null)
        }
        api::Outcome::CloseUpdateScreen => {
            update_screen::close(handle);
            Ok(serde_json::Value::Null)
        }
    }
}

/// What the in-game bar shows (ingame_bar.rs); none once the game has ended.
#[tauri::command]
pub(crate) async fn ingame_bar_info() -> Option<ingame_bar::Info> {
    ingame_bar::info()
}

/// The in-game bar's buttons: `launcher` brings the launcher's window back, `stop` closes the
/// game as the launcher's own Stop does (politely first, so it can save).
#[tauri::command]
pub(crate) async fn ingame_bar_do(what: String, handle: tauri::AppHandle) -> Result<(), String> {
    match what.as_str() {
        "launcher" => {
            ingame_bar::show_launcher(&handle);
            Ok(())
        }
        "stop" => {
            ingame_bar::mark_stopping();
            off_window(handle, |state, handle| {
                act_now(Action::Library(LibraryAction::Stop), state, handle).map(|_| ())
            })
            .await
        }
        _ => Err(format!("unknown: {what}")),
    }
}
