// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The window's Tauri commands that read or ask the launcher, each run off the window's thread.

use crate::api;
use crate::app::App;
use std::sync::{Mutex, OnceLock};
use tauri::Manager;

/// Set by the first snapshot, so the start-up trace marks it once.
static FIRST_SNAPSHOT: OnceLock<()> = OnceLock::new();

pub(crate) struct Shared {
    pub(crate) app: Mutex<App>,
    /// The settings as last written, so unchanged ones are not written again.
    pub(crate) written: Mutex<String>,
}

impl Shared {
    pub(crate) fn persist(&self, app: &App) {
        crate::settings::store::save(&app.settings.saved, &mut self.written.lock().unwrap());
    }
}

/// Runs `work` on a worker thread, not the window's. A synchronous command runs on the window's
/// thread, and the launcher's work reads the disk: a drive that stops answering (an external one
/// dropping out mid-build) then froze the window as "Not Responding" until Windows gave up on it.
pub(crate) async fn off_window<T: Send + 'static>(
    handle: tauri::AppHandle,
    work: impl FnOnce(&Shared, &tauri::AppHandle) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<Shared>();
        work(&state, &handle)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) async fn snapshot(handle: tauri::AppHandle) -> Result<api::Snapshot, String> {
    off_window(handle, |state, _| {
        let mut app = state.app.lock().unwrap();
        let snapshot = app.snapshot();
        state.persist(&app);
        crate::core::startup_trace::mark_once("first snapshot", &FIRST_SNAPSHOT);
        Ok(snapshot)
    })
    .await
}

/// The public server list from the portal (romevi/servers.rs).
#[tauri::command]
pub(crate) async fn public_servers(
    query: Option<String>,
    offset: Option<usize>,
) -> Result<crate::online::servers::Page, String> {
    tauri::async_runtime::spawn_blocking(move || {
        match (query.as_deref().unwrap_or(""), offset.unwrap_or(0)) {
            ("", 0) => crate::online::servers::list(),
            (query, offset) => crate::online::servers::fetch(query, offset),
        }
    })
    .await
    .map_err(|error| error.to_string())?
}

/// The last known account, friends, conversations, tickets and servers (online/remembered/), each
/// with when it was so: what a page shows before it asks for them. No request is made.
#[tauri::command]
pub(crate) async fn remembered() -> Result<crate::online::remembered::Start, String> {
    tauri::async_runtime::spawn_blocking(crate::online::remembered::start)
        .await
        .map_err(|error| error.to_string())
}

/// The ROME VI server running on this PC (romevi/local.rs), or null. A quick look (half a
/// second at most per step), off the window's thread and not under the launcher's lock; its
/// portal page, when it names a portal id, is looked up on a thread of its own and shows from the
/// next look on.
#[tauri::command]
pub(crate) async fn local_server() -> Result<Option<crate::online::local::LocalServer>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        crate::online::local::find_for_list(crate::online::local::PORTS)
    })
    .await
    .map_err(|error| error.to_string())
}

/// The ROME VI servers on the home network and this PC (romevi/lan.rs): what answers within
/// about a second and a half, off the window's thread. Their portal pages come as [`local_server`]'s.
#[tauri::command]
pub(crate) async fn lan_servers() -> Result<Vec<crate::online::local::LocalServer>, String> {
    tauri::async_runtime::spawn_blocking(crate::online::lan::find_for_list)
        .await
        .map_err(|error| error.to_string())
}

/// Direct connect: what the player's text leads to (online/direct.rs), off the window's thread
/// and not under the launcher's lock. Nothing is joined and nothing of the player's sent.
#[tauri::command]
pub(crate) async fn look_at_address(text: String) -> Result<crate::online::direct::Found, String> {
    tauri::async_runtime::spawn_blocking(move || crate::online::direct::look(&text))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| crate::core::i18n::localize(&error))
}

/// Checks the player's token for Vice Mods and keeps it on this PC (online/server_mods/vice_mods_token.rs).
/// Not one of the overlay's calls: what is typed over the game goes through the game.
#[tauri::command]
pub(crate) async fn save_vice_mods_token(token: String) -> Result<(), String> {
    use crate::online::server_mods::vice_mods_token::check_and_save;
    tauri::async_runtime::spawn_blocking(move || check_and_save(&token))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| crate::core::i18n::localize(&error))
}

/// The addresses Direct connect joined last, the newest first; they are on this PC only.
#[tauri::command]
pub(crate) async fn recent_addresses() -> Result<Vec<crate::online::direct::Recent>, String> {
    tauri::async_runtime::spawn_blocking(crate::online::direct::recent)
        .await
        .map_err(|error| error.to_string())
}

/// A call of the friends, messages and support views (online/social.rs), answered with the
/// portal's own JSON. A refusal is `{status, code, message}`.
#[tauri::command]
pub(crate) async fn social(
    call: crate::online::social::Call,
) -> Result<serde_json::Value, crate::online::social::Failure> {
    use crate::online::social::Failure;
    tauri::async_runtime::spawn_blocking(move || crate::online::social::call(&call))
        .await
        .map_err(|error| Failure::here(error.to_string()))?
        .map_err(|failure| Failure {
            message: crate::core::i18n::localize(&failure.message),
            ..failure
        })
}

/// The signed-in ROME VI account (romevi/account.rs), refreshed from the portal; null when
/// signed out.
#[tauri::command]
pub(crate) async fn account_status() -> Result<Option<crate::online::account::Account>, String> {
    tauri::async_runtime::spawn_blocking(crate::online::account::refresh)
        .await
        .map_err(|error| error.to_string())
}

/// Signs in through the browser and waits for the player to approve there. Not under the
/// launcher's lock: the window keeps working meanwhile.
#[tauri::command]
pub(crate) async fn account_sign_in() -> Result<crate::online::account::Account, String> {
    tauri::async_runtime::spawn_blocking(crate::online::account::sign_in)
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| crate::core::i18n::localize(&error))
}

#[tauri::command]
pub(crate) async fn account_sign_out() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(crate::online::account::sign_out)
        .await
        .map_err(|error| error.to_string())
}

/// Which servers get the player's email address and about text, as the portal keeps it
/// (online/profile_shares.rs).
#[tauri::command]
pub(crate) async fn profile_shares() -> Result<crate::online::profile_shares::Mine, String> {
    tauri::async_runtime::spawn_blocking(crate::online::profile_shares::mine)
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| crate::core::i18n::localize(&error))
}

/// Whether a server gets one of those fields from now on.
#[tauri::command]
pub(crate) async fn profile_share(
    server: String,
    field: String,
    allow: bool,
) -> Result<(), String> {
    let set = move || crate::online::profile_shares::set(&server, &field, allow);
    tauri::async_runtime::spawn_blocking(set)
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| crate::core::i18n::localize(&error))
}

/// Shares a benchmark payload, exactly as the share dialog showed it (bench.rs `send`).
#[tauri::command]
pub(crate) async fn bench_send(payload: String) -> Result<crate::bench::Sent, String> {
    tauri::async_runtime::spawn_blocking(move || crate::bench::send(&payload))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| crate::core::i18n::localize(&error))
}

#[tauri::command]
pub(crate) async fn log(
    from: usize,
    repo: Option<String>,
    handle: tauri::AppHandle,
) -> Result<api::LogView, String> {
    off_window(handle, move |state, _| {
        Ok(state
            .app
            .lock()
            .unwrap()
            .project_log_from(repo.as_deref(), from))
    })
    .await
}

/// The agent runner's events from number `from` on (agent_runner.rs), as `log` gives a job's lines.
#[tauri::command]
pub(crate) fn agent_events(from: usize) -> crate::dev::agent_runner::EventsView {
    crate::dev::agent_runner::events_from(from)
}

/// What a link in Add a build is (download.rs): a Git repository, or the files it offers and
/// which fits this PC. Asked off the window's thread; the launcher is not held meanwhile.
#[tauri::command]
pub(crate) async fn probe_link(
    link: String,
    state: tauri::State<'_, Shared>,
) -> Result<crate::net::download::Probed, String> {
    let (vendor, os_build) = {
        let app = state.app.lock().unwrap();
        (
            crate::net::download::Vendor::from_word(app.gpu_vendor()),
            app.hardware().os_build,
        )
    };
    tauri::async_runtime::spawn_blocking(move || {
        crate::net::download::probe(&link, vendor, os_build, true)
    })
    .await
    .map_err(|error| error.to_string())?
    .map_err(|error| crate::core::i18n::localize(&error))
}

#[tauri::command]
pub(crate) async fn project_update_notes(
    repo: String,
    state: tauri::State<'_, Shared>,
) -> Result<crate::projects::update_notes::Notes, String> {
    let key = state
        .app
        .lock()
        .unwrap()
        .update_notes_key(&repo)
        .ok_or("unavailable")?;
    tauri::async_runtime::spawn_blocking(move || crate::projects::update_notes::get(key))
        .await
        .map_err(|_| "unavailable".to_string())?
}

/// A listed build's newest repository events on actiVIty (activity_api.rs), read when its page opens.
#[tauri::command]
pub(crate) async fn build_activity_feed(
    id: String,
) -> Result<crate::projects::activity_api::Feed, String> {
    tauri::async_runtime::spawn_blocking(move || crate::projects::activity_api::feed(&id))
        .await
        .map_err(|_| "unavailable".to_string())?
        .map_err(|error| crate::core::i18n::localize(&error))
}

/// The Changes tab's versions of a project (versions.rs), read when the player asks.
#[tauri::command]
pub(crate) async fn project_versions(
    repo: String,
    state: tauri::State<'_, Shared>,
) -> Result<crate::projects::versions::Versions, String> {
    let source = state
        .app
        .lock()
        .unwrap()
        .versions_source(&repo)
        .ok_or("unavailable")?;
    tauri::async_runtime::spawn_blocking(move || crate::projects::versions::get(&source))
        .await
        .map_err(|_| "unavailable".to_string())?
}
