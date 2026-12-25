// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The server a running game plays on, kept with the Play job while the game runs online: the
//! server, the game's link (to queue a switch on), and the switch under way.

use crate::online::join::LinkControl;
use crate::play::OnlineServer;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// The variable that lets the game switch servers in place: a game started without it says it
/// cannot, and every switch goes by restart.
pub(crate) const SWITCH_IN_PLACE_ENV: &str = "ROMEVI_SWITCH_IN_PLACE";

/// Where a running game is on its way to.
#[derive(Clone, Debug)]
pub(crate) enum Going {
    /// Another server.
    To(OnlineServer),
    /// Back to single player.
    Home,
}

/// What comes once this game has closed.
#[derive(Clone, Debug)]
pub(crate) enum Next {
    Join(OnlineServer),
    /// Nothing starts: the launcher comes to the front.
    Launcher,
}

/// A running game with its link: on a server, or in single player with ROME VI in it.
pub(crate) struct OnlinePlaying {
    /// The server the game is on now (after a switch in place, the new one); in single player the
    /// one it left, or none.
    pub(crate) server: OnlineServer,
    /// The game's link, to queue a switch on.
    pub(crate) control: LinkControl,
    /// The game is in single player: a join from there goes the way of a switch.
    pub(crate) left: bool,
    /// Where it goes, while it is on its way.
    pub(crate) going: Option<Going>,
    /// Why the last switch was refused, while the game stays where it is, or why the game lost its
    /// server (its number, so the window says each once).
    pub(crate) switch_error: Option<(u64, String)>,
}

impl OnlinePlaying {
    pub(crate) fn new(server: OnlineServer, control: LinkControl) -> Self {
        Self {
            server,
            control,
            left: false,
            going: None,
            switch_error: None,
        }
    }

    /// A game that starts into `server`, or without one in single player.
    pub(crate) fn starting(server: Option<&OnlineServer>, control: LinkControl) -> Self {
        Self {
            left: server.is_none(),
            ..Self::new(server.cloned().unwrap_or_else(OnlineServer::none), control)
        }
    }

    /// Whether a join goes the way of a switch: on a server, or in single player when ROME VI is in
    /// the game, which then asks for one.
    pub(crate) fn takes_a_switch(&self) -> bool {
        !self.left || self.control.switch_now().1.is_some()
    }

    /// A switch, or leaving, was refused, or the game had to leave its server: it stays here, and
    /// the window hears why once. The numbers go on from one run of the game to the next.
    pub(crate) fn refused(&mut self, why: String) {
        static NUMBER: AtomicU64 = AtomicU64::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed) + 1;
        self.switch_error = Some((number, why));
        self.going = None;
    }
}

/// The game's home in a channel package (where launch.ps1 points `ROMEVI_HOME`): its streamed
/// assets' cache is there.
const PACKAGE_HOME: [&str; 2] = ["framework", "home"];

/// The game's home in `package` ([`PACKAGE_HOME`]).
pub(crate) fn package_home(package: &Path) -> PathBuf {
    PACKAGE_HOME
        .iter()
        .fold(package.to_path_buf(), |path, part| path.join(part))
}

/// Whether two servers are the same one: the same portal id, or the same address.
pub(crate) fn same_server(one: &OnlineServer, other: &OnlineServer) -> bool {
    let named = !one.portal_id().is_empty() && one.portal_id() == other.portal_id();
    named || one.address.eq_ignore_ascii_case(&other.address)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(id: &str, address: &str) -> OnlineServer {
        OnlineServer {
            address: address.into(),
            id: id.into(),
            world: String::new(),
            name: "A".into(),
            players: 0,
            max_players: 0,
            key: None,
            punch: None,
            listed: None,
        }
    }

    #[test]
    fn a_server_is_the_same_by_its_portal_id_or_its_address() {
        let listed = "0193b3f2-7c1a-7d2e-9f00-1234567890ab";
        let a = server(listed, "203.0.113.4:46060");
        assert!(same_server(&a, &server(listed, "203.0.113.9:46060")));
        assert!(same_server(&a, &server("", "203.0.113.4:46060")));
        assert!(!same_server(&a, &server("", "203.0.113.4:46061")));
        // Servers on this PC name no portal id: only the address tells them apart.
        let local = server("local-ab", "127.0.0.1:46060");
        assert!(!same_server(&local, &server("local-cd", "127.0.0.1:46061")));
    }

    #[test]
    fn a_join_from_single_player_is_a_switch_once_the_game_asks_for_one() {
        let link = crate::online::join::GameLink::idle().unwrap();
        let playing = OnlinePlaying::starting(None, link.control());
        assert!(playing.left && playing.server.address.is_empty());
        assert!(!playing.takes_a_switch(), "it has not asked yet");
        let on = server("", "203.0.113.4:46060");
        assert!(OnlinePlaying::starting(Some(&on), link.control()).takes_a_switch());
    }
}
