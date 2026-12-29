// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! ROME VI online (layer 3): what makes this launcher ROME VI's own rather than a community
//! library.
//!
//! - [`account`]: signing in to the portal (PKCE over loopback) and the account's roles.
//! - [`channels`]: the library, the four build channels, and who may see Dev.
//! - [`client`]: each channel's game client build, from the portal's Downloads.
//! - [`client_runtimes`]: the third-party runtimes a game client package lists, checked and
//!   laid from their publishers with the build.
//! - [`guard`]: the anti-cheat's download, its messages to the portal and its session.
//! - [`pc_check`]: what the anti-cheat's check of the PC came to, and the mark it asks to keep.
//! - [`feed`]: the signed feeds for the four build channels and for the launcher itself.
//! - [`servers`]: the public server list, from the portal.
//! - [`social`]: friends, messages, profiles and support tickets: the calls of the portal's shared
//!   UI, sent with the launcher's token.
//! - [`live`]: what happens in conversations as it happens, on one answer the portal keeps open.
//! - [`tickets`]: a problem report sent to support as a ticket.
//! - [`links`]: `romevi://` links from the website.
//! - [`local`]: a server running on this PC, found without the portal.
//! - [`lan`]: servers on the home network (and this PC, any port), found without the portal.
//! - [`direct`], [`typed`]: Direct connect: a server joined by the address the player typed.
//! - [`ways`]: the way to a server known by its portal id: this PC, this network, the portal.
//! - [`join`]: the game's private pipe, and the joins it asks for.
//! - [`sign_in`]: joining a server: the portal join ticket, the server sign-in and lease.
//! - [`switch`]: switching servers while the game runs, on the game's pipe.
//! - [`punch`]: joining a listed server behind a router, punching through it.
//! - [`attach`], [`attached`], [`mod_home`]: a game another launcher started, with ROME VI in it as a
//!   mod: how it asks for a launcher, what is known of it, and where that ROME VI is.
//! - [`mod_feed`]: new versions of that ROME VI from the portal, and its repair.
//! - `mod_packed`: instead of both, ROME VI from a package that brings all of it.
//! - [`overlay`]: the overlay in the game, as the game asks for it.
//! - [`to_front`]: the launcher's window in front while a join waits for the player.
//! - [`quic`]: the connection to a server: QUIC on its UDP port, its key pinned.
//! - [`link_progress`]: how far a game got on its pipe, for the launcher's start record.
//! - [`assets`], [`asset_download`]: a server's streamed assets, downloaded into the game's cache
//!   before the game starts, as the player allows; [`asset_consent`] the player's kept answers,
//!   [`asset_game`] what the game may take once it is there.
//! - [`permissions`]: what the player allows a server, asked before the join; [`wishes`] what the server
//!   asks for, [`join_prompt`] the one question about it all, [`profile_shares`] the answers the portal keeps.
//! - [`remembered`]: the last known server list, friends and messages, shown before the portal
//!   answers.
//! - [`server_mods`]: the mods a server picks for everybody on it: asked about as one, checked and
//!   brought before the join.
//! - [`server_info`]: what a server says about itself (`PUBLIC 1`).
//! - [`vouched`]: which servers the portal vouched for when they were last joined.
//! - [`build_protocol`]: the session protocol a game client build speaks, from its mark.
//! - [`captures`]: the player's answers about a server taking screenshots of their game and
//!   recording their microphone, kept on this PC for the game.
//! - [`preflight`]: every join made by the launcher first, before the game starts into it.

pub(crate) mod account;
pub(crate) mod asset_consent;
pub(crate) mod asset_download;
pub(crate) mod asset_game;
pub(crate) mod assets;
pub(crate) mod attach;
pub(crate) mod attached;
pub(crate) mod build_protocol;
pub(crate) mod captures;
pub(crate) mod channels;
mod choices;
pub(crate) mod client;
pub(crate) mod client_runtimes;
pub(crate) mod connection;
pub(crate) mod direct;
pub(crate) mod goodbye;
pub(crate) mod guard;
pub(crate) mod join;
pub(crate) mod join_prompt;
mod kept;
mod keylog;
pub(crate) mod lan;
pub(crate) mod link_progress;
pub(crate) mod links;
pub(crate) mod live;
pub(crate) mod local;
#[cfg(feature = "updater")]
pub(crate) mod mod_feed;
pub(crate) mod mod_home;
#[cfg(not(feature = "updater"))]
pub(crate) mod mod_packed;
pub(crate) mod overlay;
pub(crate) mod pc_check;
pub(crate) mod permissions;
pub(crate) mod portal_reach;
pub(crate) mod preflight;
pub(crate) mod profile_shares;
pub(crate) mod punch;
pub(crate) mod quic;
pub(crate) mod remembered;
pub(crate) mod running_captures;
mod sealed;
pub(crate) mod server_info;
pub(crate) mod server_mods;
pub(crate) mod servers;
pub(crate) mod sign_in;
pub(crate) mod sites;
pub(crate) mod social;
mod stun;
pub(crate) mod switch;
pub(crate) mod tickets;
pub(crate) mod to_front;
mod typed;
pub(crate) mod vouched;
pub(crate) mod ways;
pub(crate) mod wishes;
// Installing from a feed (downloads, serials) and the launcher's own feed come next.
#[allow(dead_code)]
pub(crate) mod feed;
