// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The server a running game plays on, kept with the Play job while the game runs online: the
//! server, the game's link (to queue a switch on), and the switch under way.

use crate::online::join::LinkControl;
use crate::play::OnlineServer;
use std::path::{Path, PathBuf};

/// The variable that lets the game switch servers in place (the developer setting "Switch
/// servers in place"); without it every switch goes by restart.
pub(crate) const SWITCH_IN_PLACE_ENV: &str = "ROMEVI_SWITCH_IN_PLACE";

/// A running game on a server.
pub(crate) struct OnlinePlaying {
    /// The server the game is on now (after a switch in place, the new one).
    pub(crate) server: OnlineServer,
    /// The game's link, to queue a switch on.
    pub(crate) control: LinkControl,
    /// The server a switch goes to, while one is under way.
    pub(crate) switching_to: Option<OnlineServer>,
    /// Why the last switch was refused (its number, so the window says each once), while the
    /// game stays where it is.
    pub(crate) switch_error: Option<(u64, String)>,
}

impl OnlinePlaying {
    pub(crate) fn new(server: OnlineServer, control: LinkControl) -> Self {
        Self {
            server,
            control,
            switching_to: None,
            switch_error: None,
        }
    }

    /// A switch was refused: the game stays here, and the window hears why once.
    pub(crate) fn refused(&mut self, why: String) {
        let number = self
            .switch_error
            .as_ref()
            .map_or(1, |(number, _)| number + 1);
        self.switch_error = Some((number, why));
        self.switching_to = None;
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

/// Discord shows the server rather than the build; the lease's answers keep it current.
pub(crate) fn show_on_discord(server: &OnlineServer) {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since_epoch| since_epoch.as_secs());
    crate::integrations::discord::on_server(
        server.portal_id(),
        &server.name,
        server.players,
        server.max_players,
        since,
    );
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
}
