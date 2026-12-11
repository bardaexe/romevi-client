//! ROME VI: what makes this launcher ROME VI's own rather than a community library.
//!
//! - [`account`]: signing in to the portal (PKCE over loopback) and the account's roles.
//! - [`channels`]: the library, the four build channels, and who may see Dev.
//! - [`feed`]: the signed feeds for the four build channels and for the launcher itself.
//! - [`servers`]: the public server list, from the portal.
//! - [`online`]: joining a server: the portal join ticket, the server sign-in and lease, and
//!   the game's private pipe.

pub(crate) mod account;
pub(crate) mod channels;
pub(crate) mod servers;
// Starting a channel build into a server (with GameLink::env) comes with the channel installs.
#[allow(dead_code)]
pub(crate) mod online;
// Installing from a feed (downloads, serials) and the launcher's own feed come next.
#[allow(dead_code)]
pub(crate) mod feed;
