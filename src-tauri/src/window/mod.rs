// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The window (layer 6): the Tauri app, its windows and the commands the UI calls.
//!
//! - [`companion`]: this program without a window, beside a game another launcher started.
//! - [`commands`]: `act` and the in-game bar's commands.
//! - [`look`]: the window's glass and appearance.
//! - [`menu`]: the macOS application menu.
//! - [`social`]: the overlay in the game: its program, started and answered.
//! - [`splash`], [`update_screen`], [`ingame_bar`]: the launcher's other windows.

pub(crate) mod commands;
pub(crate) mod companion;
pub(crate) mod ingame_bar;
pub(crate) mod look;
#[cfg(target_os = "macos")]
mod menu;
mod social;
pub(crate) mod splash;
pub(crate) mod update_screen;

use crate::api::commands::Shared;
use crate::app::App;
use std::sync::Mutex;
use tauri::{Emitter, Manager};

/// How often the launcher looks whether a game another launcher started still runs.
const OTHER_GAME_TICK: std::time::Duration = std::time::Duration::from_secs(1);
/// How often a queue of projects (bulk actions) is moved on.
const BULK_TICK: std::time::Duration = std::time::Duration::from_secs(2);
/// How often the launcher asks whether an update check of installed projects is due.
const AUTO_CHECK_TICK: std::time::Duration = std::time::Duration::from_secs(10);

/// What Tauri is built with: the configuration and the pages, in this program once.
fn context() -> tauri::Context {
    tauri::generate_context!()
}

#[cfg(feature = "updater")]
/// The window: the Tauri app with its plugins, links and commands, until it exits.
pub(crate) fn run() {
    tauri::Builder::default()
        // First: a second start (a romevi:// link while the launcher runs) hands its link to
        // this one and ends.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_denylist(&[splash::LABEL, update_screen::LABEL, ingame_bar::LABEL])
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .register_uri_scheme_protocol(splash::SCHEME, |_, request| splash::serve(request))
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            crate::online::links::take_link,
            crate::api::commands::snapshot,
            commands::act,
            crate::api::commands::public_servers,
            crate::api::commands::remembered,
            crate::api::commands::local_server,
            crate::api::commands::lan_servers,
            crate::api::commands::look_at_address,
            crate::api::commands::recent_addresses,
            crate::api::commands::save_vice_mods_token,
            crate::api::commands::social,
            crate::api::commands::account_status,
            crate::api::commands::account_sign_in,
            crate::api::commands::account_sign_out,
            crate::api::commands::profile_share,
            crate::api::commands::profile_shares,
            crate::api::commands::bench_send,
            crate::api::commands::log,
            crate::api::commands::agent_events,
            crate::api::commands::project_update_notes,
            crate::api::commands::project_versions,
            crate::api::commands::build_activity_feed,
            crate::api::commands::probe_link,
            look::window_look,
            commands::ingame_bar_info,
            commands::ingame_bar_do
        ])
        .build(context())
        .expect("ROME VI could not start")
        .run(|_, event| {
            // A git still working for a job would go on alone and could leave its lock files.
            if let tauri::RunEvent::Exit = event {
                crate::build::git_locks::stop_all();
            }
        });
}

/// The links the system started the launcher with, or handed to it: Discord's launch command for
/// a join (discord.rs), or `romevi://` links.
fn opened(app: &tauri::AppHandle, links: Vec<String>) {
    if links
        .iter()
        .any(|link| crate::integrations::discord::is_launch(link))
    {
        crate::integrations::discord::asked_to_join();
    }
    crate::online::links::open(app, links);
}

/// Games another launcher starts, with ROME VI in them as a mod, are answered while this one is
/// open.
fn answer_other_games(handle: tauri::AppHandle) {
    use crate::online::{attach, attached};
    attached::on_change(move || {
        crate::app::attached::tell_discord(true);
        let _ = handle.emit("launcher://changed", ());
        social::changed();
    });
    attach::listen();
    std::thread::spawn(|| loop {
        attached::look();
        attached::tell_connection();
        std::thread::sleep(OTHER_GAME_TICK);
    });
}

/// Everything the launcher starts with its window: links, the in-game bar, the launcher itself
/// and its background loops.
fn setup(tauri_app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    crate::core::startup_trace::mark("window shell");
    splash::init(tauri_app.handle().clone());
    // The launcher an update replaced stays beside this one until it exits.
    #[cfg(feature = "updater")]
    crate::selfupdate::remove_previous();
    // romevi:// links (links.rs): registered for this program, then heard.
    {
        use tauri_plugin_deep_link::DeepLinkExt;
        #[cfg(any(windows, target_os = "linux"))]
        if let Err(error) = tauri_app.deep_link().register_all() {
            eprintln!("romevi:// links are not registered: {error}");
        }
        let handle = tauri_app.handle().clone();
        tauri_app.deep_link().on_open_url(move |event| {
            opened(
                &handle,
                event.urls().iter().map(|u| u.to_string()).collect(),
            );
        });
        if let Ok(Some(started)) = tauri_app.deep_link().get_current() {
            opened(
                tauri_app.handle(),
                started.iter().map(|u| u.to_string()).collect(),
            );
        }
        // Join pressed in Discord (discord.rs).
        let handle = tauri_app.handle().clone();
        crate::integrations::discord::on_join(Box::new(move |secret| {
            crate::online::links::join(&handle, secret);
        }));
    }
    ingame_bar::init(tauri_app.handle().clone());
    social::init(tauri_app.handle().clone());
    answer_other_games(tauri_app.handle().clone());
    // What a join asks is shown in the window and in Home (online/to_front.rs).
    let told = tauri_app.handle().clone();
    crate::online::to_front::init(tauri_app.handle().clone(), move || {
        let _ = told.emit("launcher://changed", ());
        social::changed();
    });
    // WKWebView has no edit shortcuts of its own: Cmd+C/V/X/A/Z and
    // Cmd+Q/H/W only work through a native menu with these items.
    #[cfg(target_os = "macos")]
    menu::install_macos_menu(&tauri_app.handle().clone())?;
    let handle = tauri_app.handle().clone();
    let ctx = crate::core::notify::Ctx::new(move || {
        let _ = handle.emit("launcher://changed", ());
        social::changed();
    });
    let mut app = App::new(ctx, crate::settings::store::load());
    crate::core::startup_trace::mark("launcher state");
    app.configure_discord();
    app.take_lost_games_home();
    // Play on open (#313), only when nothing else (the updater's restart) started it.
    app.arm_autoplay(crate::app::plain_start(std::env::args()));
    tauri_app.manage(Shared {
        app: Mutex::new(app),
        written: Mutex::new(String::new()),
    });
    if let Some(window) = tauri_app.get_webview_window("main") {
        look::glass(&window);
    }
    // A queue of projects (bulk actions) goes on while the window is minimised and asks
    // for no snapshot.
    let handle = tauri_app.handle().clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(BULK_TICK);
        handle.state::<Shared>().app.lock().unwrap().advance_bulk();
    });
    // The launcher looks for updates of installed projects on its own: this loop is the
    // only caller of auto_check, which decides when a check is due (at start; projects of others
    // every 15 minutes too), so it looks often enough to catch the first one soon after start.
    let handle = tauri_app.handle().clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(AUTO_CHECK_TICK);
        let state = handle.state::<Shared>();
        let mut app = state.app.lock().unwrap();
        let ctx = app.ctx.clone();
        app.auto_check(&ctx);
        #[cfg(feature = "updater")]
        app.auto_update(&ctx);
    });
    crate::core::startup_trace::mark("setup");
    Ok(())
}
