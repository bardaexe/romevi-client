// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How a game is started, into a server or in single player: the one place that knows what the game
//! runtime of ROME VI's builds is started by. What comes before the start and after it
//! ([`super::channel`]) is the same for every runtime.

use std::path::Path;
use std::process::Command;

use crate::online::join::GameLink;
use crate::platform::hide_window;
use crate::play::channel::CHANNEL_CACHE_VAR;
use crate::play::online_play::SWITCH_IN_PLACE_ENV;
use crate::play::plan::Launch;
use crate::play::standalone::{pages_strict_handles_value, PAGES_STRICT_HANDLES};
use crate::play::OnlineServer;

/// Whether this runtime's single player has ROME VI in it, idle: the overlay, and a way to a server.
/// The one of today's builds starts the plain game.
const ROMEVI_IN_SINGLE_PLAYER: bool = false;

/// One start of the game.
pub(super) struct GameStart<'a> {
    /// The build's package folder.
    pub package: &'a Path,
    /// The server it starts into; none: single player.
    pub server: Option<&'a OnlineServer>,
    pub launch: &'a Launch,
    pub link: &'a GameLink,
    /// The shader cache its channel's builds share, where the package takes it.
    pub cache: Option<&'a Path>,
}

/// Whether ROME VI is in the game that starts. Without it there is no overlay, and nothing to join
/// from.
pub(super) fn has_romevi(server: Option<&OnlineServer>) -> bool {
    server.is_some() || ROMEVI_IN_SINGLE_PLAYER
}

/// The link of a game in single player. The plain game has one too: the runtime does not start
/// without the launcher's.
pub(super) fn single_player_link(romevi: bool) -> Result<GameLink, String> {
    if romevi {
        GameLink::idle()
    } else {
        GameLink::single_player()
    }
}

/// The package's `bin\launch.ps1` for this start: online into `server`, or single player
/// without one, with the link's environment, the shared shader cache and the build's options.
pub(super) fn command(start: &GameStart) -> Command {
    let GameStart {
        package,
        server,
        launch,
        link,
        cache,
    } = *start;
    let mut command = Command::new("powershell.exe");
    hide_window(&mut command);
    command
        .current_dir(package)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(package.join("bin").join("launch.ps1"))
        // The multiplayer program (bin\larp-multiplayer.exe) with the ROME VI client DLL, online;
        // the same program without it, as the plain game, for single player.
        .arg(if server.is_some() {
            "-Multiplayer"
        } else {
            "-SinglePlayer"
        });
    if launch.series_s {
        command.arg("-SeriesS");
    }
    // The build's "Skip intro movies" (on unless turned off): launch.ps1 skips them by itself.
    if !launch.graphics.runtime.skip_intro {
        command.arg("-Intro");
    }
    let env = match server {
        Some(_) => link.env(),
        None => link.session_env(),
    };
    for (key, value) in env {
        command.env(key, value);
    }
    if let Some(cache) = cache {
        command.env(CHANNEL_CACHE_VAR, cache);
    }
    if let Some(server) = server {
        command.env(SWITCH_IN_PLACE_ENV, "1");
        command.env("ROMEVI_GAME_MODE", "free-roam");
        command.env("ROMEVI_SERVER_WORLD", &server.world);
        command.env(
            PAGES_STRICT_HANDLES,
            pages_strict_handles_value(launch.online.pages_strict_handles),
        );
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::plan::test_launch;
    use std::collections::BTreeMap;

    fn started(
        server: Option<&OnlineServer>,
        link: &GameLink,
    ) -> (Vec<String>, BTreeMap<String, String>) {
        let launch = test_launch(std::env::temp_dir());
        let command = command(&GameStart {
            package: &std::env::temp_dir(),
            server,
            launch: &launch,
            link,
            cache: None,
        });
        let text = |text: &std::ffi::OsStr| text.to_string_lossy().into_owned();
        let env = command.get_envs();
        (
            command.get_args().map(text).collect(),
            env.filter_map(|(name, value)| Some((text(name), text(value?))))
                .collect(),
        )
    }

    #[test]
    fn single_player_starts_with_the_links_two_values_and_nothing_of_a_server() {
        let link = single_player_link(has_romevi(None)).unwrap();
        let (args, env) = started(None, &link);
        assert!(args.iter().any(|arg| arg == "-SinglePlayer"));
        let named: Vec<&str> = env
            .keys()
            .map(String::as_str)
            .filter(|name| name.starts_with("ROMEVI_"))
            .collect();
        assert_eq!(named, ["ROMEVI_LAUNCHER_PIPE", "ROMEVI_LAUNCHER_SECRET"]);
    }

    #[test]
    fn a_start_into_a_server_names_it_and_has_rome_vi() {
        let server = OnlineServer {
            address: "203.0.113.4:46060".into(),
            world: "ab".repeat(16),
            ..OnlineServer::none()
        };
        assert!(has_romevi(Some(&server)));
        let link = GameLink::start(&server.address, "", None, None).unwrap();
        let (args, env) = started(Some(&server), &link);
        assert!(args.iter().any(|arg| arg == "-Multiplayer"));
        assert_eq!(env["ROMEVI_SERVER"], server.address);
        assert_eq!(env["ROMEVI_SERVER_WORLD"], server.world);
        assert_eq!(env[SWITCH_IN_PLACE_ENV], "1");
    }

    #[test]
    fn a_package_without_rome_vi_in_single_player_gets_the_link_that_does_nothing() {
        // The plain game's link hears of no switch; one with ROME VI in it does.
        assert!(!has_romevi(None));
        let plain = single_player_link(false).unwrap();
        let idle = single_player_link(true).unwrap();
        for link in [&plain, &idle] {
            assert!(link.control().switch_now().1.is_none(), "nothing asked yet");
            assert_eq!(link.session_env().len(), 2);
        }
    }
}
