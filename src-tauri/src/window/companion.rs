// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! ROME VI beside a game another launcher started: this program without its window
//! (`romevi social --game <pid>`, started by ROME VI in that game). It answers the game's link and
//! the player's overlay with the launcher's own code, shows an icon near the clock, and ends with
//! the game. It installs, updates and changes no build of the launcher's; ROME VI's own files for such
//! games it keeps new and whole ([`crate::online::mod_feed`]).
//!
//! An open launcher answers such a game itself ([`crate::online::attach`]), and this is not
//! started.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{Emitter, Manager};

use crate::api::commands::Shared;
use crate::app::App;
use crate::integrations::discord;
use crate::online::attached::{self, State};

/// How this program is started: the word, and the flag before the game's process id. The id only
/// says how long to wait for the game to ask; which game it answers is what Windows says.
const WORD: &str = "social";
const GAME: &str = "--game";
/// How often it looks whether the game still runs.
const LOOK: Duration = Duration::from_secs(1);
/// How long the game may take to ask.
const ASKS_WITHIN: Duration = Duration::from_secs(300);
/// How long it stays after the game ended: a game that starts itself again asks anew.
const STAYS: Duration = Duration::from_secs(20);

/// How much longer it stays when it is still bringing a newer version of ROME VI by then, so a player
/// of short games gets it too.
const STAYS_TO_BRING: Duration = Duration::from_secs(60 * 60);

/// Before the SHA-256 of the list of a packed version's files, which ROME VI in the game was told.
#[cfg(not(feature = "updater"))]
const LIST: &str = "--list";

/// Instead of a game: ROME VI's files for other launchers are put right, and this program ends.
#[cfg(feature = "updater")]
const REPAIR: &str = "--repair";

/// What this program was started for by ROME VI in a game of another launcher.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Asked {
    /// To run beside the game of this process.
    Beside(u32),
    #[cfg(feature = "updater")]
    Repair,
}

pub(crate) fn asked(args: &[String]) -> Option<Asked> {
    match args {
        [_, word, flag, pid, ..] if word == WORD && flag == GAME => {
            pid.parse().ok().map(Asked::Beside)
        }
        #[cfg(feature = "updater")]
        [_, word, flag] if word == WORD && flag == REPAIR => Some(Asked::Repair),
        _ => None,
    }
}

/// Does what was asked. Its answer is the program's exit code.
pub(crate) fn answer(asked: &Asked) -> i32 {
    match asked {
        Asked::Beside(game) => {
            #[cfg(not(feature = "updater"))]
            crate::online::mod_packed::listed_as(list_of(&std::env::args().collect::<Vec<_>>()));
            run(*game);
            0
        }
        #[cfg(feature = "updater")]
        Asked::Repair => match crate::online::mod_feed::repair() {
            Ok(_) => 0,
            Err(error) => {
                eprintln!("{error}");
                1
            }
        },
    }
}

#[cfg(not(feature = "updater"))]
fn list_of(args: &[String]) -> Option<String> {
    let named = args.iter().position(|word| word == LIST)?;
    args.get(named + 1).cloned()
}

/// Opened by itself: this program has no window, and says so.
#[cfg(not(feature = "updater"))]
pub(crate) fn alone() {
    crate::platform::tell(
        "ROME VI",
        &crate::core::i18n::localize(msg_str!(
            "This part of ROME VI runs with your game. Start the game, then press Home."
        )),
    );
}

/// Whether to end: `waited` since the start, whether the game named at the start runs, and whether a
/// newer version is being brought.
fn over(state: State, waited: Duration, game_runs: bool, brings: bool) -> bool {
    match state {
        State::Playing => false,
        State::Without(Some(ended)) if brings => ended >= STAYS_TO_BRING,
        State::Without(Some(ended)) => ended >= STAYS,
        State::Without(None) => waited >= ASKS_WITHIN || !game_runs,
    }
}

/// Runs beside the game of process `game` until it ends.
fn run(game: u32) {
    // It does nothing but answer the game, which may be busy with its shaders.
    crate::platform::hurry_program();
    let mut context = super::context();
    // Its pages are drawn over the game alone.
    context.config_mut().app.windows.clear();
    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(move |app| {
            set_up(app, game)?;
            Ok(())
        })
        .build(context)
        .expect("ROME VI could not start")
        .run(|_, event| {
            // Without a window nothing but `exit` ends it.
            if let tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } = event
            {
                api.prevent_exit();
            }
        });
}

fn set_up(tauri_app: &mut tauri::App, game: u32) -> Result<(), Box<dyn std::error::Error>> {
    let handle = tauri_app.handle().clone();
    super::social::init(handle.clone());
    let changed = move || {
        let _ = handle.emit("launcher://changed", ());
        super::social::changed();
    };
    // What a join asks the player is shown in Home: there is no window here.
    crate::online::to_front::init_home(changed.clone());
    let told = changed.clone();
    attached::on_change(move || {
        crate::app::attached::tell_discord(false);
        told();
    });
    let called = changed.clone();
    // A Join the player pressed in Discord goes on in the game, in the overlay.
    discord::on_join(Box::new(move |secret| {
        if crate::online::links::invited(secret) {
            crate::online::overlay::call_up();
            called();
        }
    }));
    discord::keep_the_floor();
    let ctx = crate::core::notify::Ctx::new(changed);
    let app = App::beside_a_game(ctx, crate::settings::store::load());
    app.configure_discord();
    app.take_lost_games_home();
    // What is on the disk already is not written again.
    let written = serde_json::to_string_pretty(&app.settings.saved).unwrap_or_default();
    tauri_app.manage(Shared {
        app: Mutex::new(app),
        written: Mutex::new(written),
    });
    #[cfg(windows)]
    icon(tauri_app)?;
    crate::online::attach::listen();
    let handle = tauri_app.handle().clone();
    std::thread::spawn(move || {
        let started = Instant::now();
        loop {
            let runs = crate::platform::process_alive(game);
            #[cfg(feature = "updater")]
            let brings = crate::online::mod_feed::bringing();
            #[cfg(not(feature = "updater"))]
            let brings = false;
            if over(attached::look(), started.elapsed(), runs, brings) {
                handle.exit(0);
                return;
            }
            attached::tell_connection();
            std::thread::sleep(LOOK);
        }
    });
    Ok(())
}

/// The icon near the clock: that ROME VI runs, and the way to end it.
#[cfg(windows)]
fn icon(app: &tauri::App) -> tauri::Result<()> {
    use crate::core::i18n::localize;
    use tauri::menu::{MenuBuilder, MenuItemBuilder};
    use tauri::tray::TrayIconBuilder;
    let quit = localize(msg_str!("Turn ROME VI off for this game"));
    let quit = MenuItemBuilder::new(quit).build(app)?;
    let menu = MenuBuilder::new(app).item(&quit).build()?;
    let mut icon = TrayIconBuilder::new()
        .tooltip(localize(msg_str!("ROME VI runs with your game")))
        .menu(&menu)
        .on_menu_event(|handle, _| handle.exit(0));
    if let Some(picture) = app.default_window_icon() {
        icon = icon.icon(picture.clone());
    }
    icon.build(app)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(text: &str) -> Vec<String> {
        text.split(' ').map(str::to_owned).collect()
    }

    #[test]
    fn it_runs_beside_a_game_only_when_started_so() {
        assert_eq!(
            asked(&args("romevi.exe social --game 4711")),
            Some(Asked::Beside(4711))
        );
        #[cfg(feature = "updater")]
        assert_eq!(
            asked(&args("romevi.exe social --repair")),
            Some(Asked::Repair)
        );
        #[cfg(not(feature = "updater"))]
        {
            assert_eq!(asked(&args("romevi.exe social --repair")), None);
            let packed = args("romevi.exe social --game 4711 --list ab12");
            assert_eq!(asked(&packed), Some(Asked::Beside(4711)));
            assert_eq!(list_of(&packed).as_deref(), Some("ab12"));
            assert_eq!(list_of(&args("romevi.exe social --game 4711")), None);
        }
        for other in [
            "romevi.exe",
            "romevi.exe social",
            "romevi.exe social --game",
            "romevi.exe social --game x",
            "romevi.exe romevi://connect/1",
            "romevi.exe cli status",
        ] {
            assert_eq!(asked(&args(other)), None, "{other}");
        }
    }

    #[test]
    fn it_ends_with_the_game_but_waits_for_one_that_starts_itself_again() {
        let ended = |seconds| State::Without(Some(Duration::from_secs(seconds)));
        let over = |state, waited, runs| super::over(state, waited, runs, false);
        assert!(!over(State::Playing, ASKS_WITHIN * 100, false));
        assert!(!over(ended(1), ASKS_WITHIN * 100, false));
        assert!(over(ended(20), Duration::from_secs(30), false));
        // The game has not asked yet; it closed, or never does.
        assert!(!over(State::Without(None), Duration::from_secs(5), true));
        assert!(over(State::Without(None), Duration::from_secs(5), false));
        assert!(over(State::Without(None), ASKS_WITHIN, true));
    }

    #[test]
    fn it_stays_to_bring_a_newer_version_but_not_for_ever() {
        let ended = |seconds| State::Without(Some(Duration::from_secs(seconds)));
        assert!(!over(ended(600), Duration::from_secs(900), false, true));
        assert!(over(ended(3600), Duration::from_secs(4000), false, true));
        assert!(!over(State::Playing, Duration::from_secs(9000), true, true));
    }
}
