// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! ROME VI online (layer 3): what makes this launcher ROME VI's own rather than a community
//! library.
//!
//! - [`account`]: signing in to the portal (PKCE over loopback) and the account's roles.
//! - [`channels`]: the library, the four build channels, and who may see Dev.
//! - [`client`]: each channel's game client build, from the portal's Downloads.
//! - [`client_runtimes`]: the third-party runtimes a game client package lists, checked and
//!   repaired from their publishers (the System page).
//! - [`feed`]: the signed feeds for the four build channels and for the launcher itself.
//! - [`servers`]: the public server list, from the portal.
//! - [`friends`]: the player's friends on the portal, and where they play.
//! - [`links`]: `romevi://` links from the website.
//! - [`local`]: a server running on this PC, found without the portal.
//! - [`join`]: joining a server: the portal join ticket, the server sign-in and lease, and
//!   the game's private pipe.
//! - [`profiles`]: a server asks for some of the player's profile; the prompt, here and in the
//!   game.
//! - [`quic`]: the connection to a server: QUIC on its UDP port, its key pinned.

pub(crate) mod account;
pub(crate) mod channels;
pub(crate) mod client;
pub(crate) mod client_runtimes;
pub(crate) mod friends;
pub(crate) mod join;
pub(crate) mod links;
pub(crate) mod local;
pub(crate) mod profiles;
pub(crate) mod quic;
pub(crate) mod servers;
// Installing from a feed (downloads, serials) and the launcher's own feed come next.
#[allow(dead_code)]
pub(crate) mod feed;
