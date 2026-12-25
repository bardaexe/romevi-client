// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The server a channel build starts into: from Join, a romevi://connect link, or a server on
//! this PC.

/// The server a channel build starts into (Join, a `romevi://connect/<id>` link, or a server on
/// this PC).
#[derive(Clone, Debug)]
pub(crate) struct OnlineServer {
    /// `host:port`.
    pub address: String,
    /// The portal's id for it (a UUID), for its page and the game's telemetry token; a server on
    /// this PC that names none is `local-<world>` (romevi/local.rs), which [`Self::portal_id`]
    /// leaves out.
    pub id: String,
    /// `ROMEVI_SERVER_WORLD`: the portal server id's 32 hex digits; a server on this PC with no
    /// portal id's comes from its sign-in key (romevi/local.rs `world_of_key`).
    pub world: String,
    pub name: String,
    /// What the server list said when Join was pressed (Discord shows them until the server's
    /// own answers come).
    pub players: u32,
    pub max_players: u32,
    /// The server key the portal lists for it (64 hex), pinned when the game joins; none for a
    /// server on this PC, which is looked at with loopback trust (romevi/online.rs).
    pub key: Option<String>,
    /// The STUN servers, when the launcher and the game punch through the server's router to
    /// join (a listed server behind a router, romevi/punch.rs).
    pub punch: Option<Vec<String>>,
    /// Joined from the portal's public server list: Discord may name it and let friends join.
    /// None for a server joined any other way; once the portal vouched for the id it names,
    /// Discord names it all the same ([`Self::show_on_discord`]).
    pub listed: Option<PublicPage>,
}

/// What the portal's public server list shows of a server, beside its name.
#[derive(Clone, Debug, Default)]
pub(crate) struct PublicPage {
    /// Its logo's address.
    pub icon_url: Option<String>,
}

/// What Discord shows of a server by its page on the portal. Friends can join it through Discord
/// only while the portal reaches it from the internet.
fn on_its_page(page: crate::online::servers::Joinable) -> crate::integrations::discord::Listed {
    crate::integrations::discord::Listed {
        id: page.id,
        name: page.name,
        logo: page.icon_url,
        open: page.online,
    }
}

impl OnlineServer {
    /// No server: what a game in single player is on.
    pub(super) fn none() -> Self {
        Self {
            address: String::new(),
            id: String::new(),
            world: String::new(),
            name: String::new(),
            players: 0,
            max_players: 0,
            key: None,
            punch: None,
            listed: None,
        }
    }

    /// Discord shows that the game plays on this server from now on. A server joined on this PC,
    /// this network or by its address shows its name, logo and players too when the portal
    /// vouched for its key in this join and lists it: its page there is read on a thread of its
    /// own. Of any other server only "Playing online" shows.
    pub(crate) fn show_on_discord(&self) {
        use crate::integrations::discord;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since_epoch| since_epoch.as_secs());
        let listed = self.listed.as_ref().map(|page| discord::Listed {
            id: self.portal_id().to_owned(),
            name: self.name.clone(),
            logo: page.icon_url.clone(),
            open: true,
        });
        let known = listed.is_some();
        discord::on_server(&self.id, listed, self.players, self.max_players, now);
        if !known {
            self.look_up_for_discord();
        }
    }

    /// Reads the server's page on the portal for Discord, if the portal vouched for the server.
    fn look_up_for_discord(&self) {
        use crate::integrations::discord;
        let (key, id) = (self.id.clone(), self.portal_id().to_owned());
        if id.is_empty() || !crate::online::vouched::holds(&id) {
            discord::found_listed(&key, None);
            return;
        }
        let look = move || {
            let page = crate::online::servers::by_id(&id).ok();
            discord::found_listed(&key, page.map(on_its_page));
        };
        let _ = std::thread::Builder::new()
            .name("romevi-discord-page".into())
            .spawn(look);
    }

    /// The game's pipe to the launcher for joining this server.
    pub(crate) fn game_link(&self) -> Result<crate::online::join::GameLink, String> {
        let sites = crate::online::sites::key(self.portal_id(), &self.address);
        crate::online::sites::named(sites, &self.name);
        crate::online::join::GameLink::start(
            &self.address,
            self.portal_id(),
            self.key.as_deref(),
            self.punch.clone(),
        )
    }

    /// The id the portal knows the server by, or empty for a server on this PC that names none:
    /// then the game gets no telemetry token.
    pub(crate) fn portal_id(&self) -> &str {
        if crate::online::servers::server_id(&self.id).as_deref() == Some(self.id.as_str()) {
            &self.id
        } else {
            ""
        }
    }
}
