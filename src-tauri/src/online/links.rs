// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! `romevi://` links from the website: `romevi://connect/<server id>` (a server page's Connect)
//! brings the launcher forward on the Servers page, where the player sees the server and presses
//! Join. A link never starts anything by itself: a page anyone can make opens it.
//!
//! The Join button of a friend's Discord presence, or an invite in a chat, names a server the
//! same way in its join secret ([`join_secret`], [`join`]). The player pressed that one in
//! Discord, so the window joins at once, with the checks of its own Join button.
//!
//! The scheme is registered for this program when it starts (tauri-plugin-deep-link; on Windows
//! under HKCU, pointing at wherever romevi.exe is now). A second start with a link hands it to the
//! running launcher (tauri-plugin-single-instance) and ends. The link is kept until the window
//! takes it ([`take_link`]), so one that started the launcher is not lost before the page loads.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

/// The longest link the launcher opens, in bytes.
const LINK_MAX_LEN: usize = 128;

/// Told to the window when a link arrives: it then asks for it with [`take_link`].
pub const EVENT: &str = "launcher://link";

/// What a join secret starts with, before the server's public id.
const JOIN_SECRET_START: &str = "romevi-join:";

/// A server the player was sent to from outside the launcher.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Link {
    /// The server's public id on the portal.
    pub id: String,
    /// The player pressed Join in Discord: join at once, rather than show the server first.
    pub join: bool,
}

/// What the last link named, until the window takes it.
static PENDING: Mutex<Option<Link>> = Mutex::new(None);
/// It waits for the overlay ([`invited`]).
static FOR_THE_OVERLAY: AtomicBool = AtomicBool::new(false);

/// What Discord hands a friend who joins the player on the server `id`: its public id, and
/// nothing that is not public. It differs from the party's id, as Discord wants.
pub fn join_secret(id: &str) -> String {
    format!("{JOIN_SECRET_START}{id}")
}

/// The server a join secret names. Anyone may have written it, so only the exact form of
/// [`join_secret`] passes.
fn server_of_secret(secret: &str) -> Option<String> {
    let id = secret.strip_prefix(JOIN_SECRET_START)?;
    crate::online::servers::server_id(id).filter(|clean| clean == id)
}

/// The server a link names, if it is a link the launcher opens: `romevi://connect/<uuid>`,
/// with nothing after the id but an optional `/`.
pub fn server_of(link: &str) -> Option<String> {
    let link = link.trim();
    if link.len() > LINK_MAX_LEN {
        return None;
    }
    let (scheme, rest) = link.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("romevi") {
        return None;
    }
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    let (action, id) = rest.split_once('/')?;
    if !action.eq_ignore_ascii_case("connect") {
        return None;
    }
    crate::online::servers::server_id(id)
}

/// Takes the links the system gave: the last server named is kept for the window, which is
/// brought forward and told.
pub fn open(app: &AppHandle, links: impl IntoIterator<Item = String>) {
    let Some(id) = links.into_iter().filter_map(|l| server_of(&l)).last() else {
        return;
    };
    hand_over(app, Link { id, join: false });
}

/// Takes the join secret of a Join the player pressed in Discord; one that names no server is
/// dropped.
pub fn join(app: &AppHandle, secret: &str) {
    if let Some(id) = server_of_secret(secret) {
        hand_over(app, Link { id, join: true });
    }
}

/// Keeps the join secret of a Join the player pressed in Discord for the overlay in the game, where no
/// window is. Whether it names a server.
pub fn invited(secret: &str) -> bool {
    let id = server_of_secret(secret);
    let named = id.is_some();
    if let Some(id) = id {
        *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some(Link { id, join: true });
        FOR_THE_OVERLAY.store(true, Ordering::Release);
    }
    named
}

/// A Join waits for the overlay to take it.
pub fn waits_for_the_overlay() -> bool {
    FOR_THE_OVERLAY.load(Ordering::Acquire)
}

/// Keeps `link` for the window, which is brought forward and told.
fn hand_over(app: &AppHandle, link: Link) {
    *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some(link);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
    let _ = app.emit_to("main", EVENT, ());
}

/// The server the last link named, once: the window shows it for the player to confirm, or joins
/// it when the player pressed Join in Discord.
#[tauri::command]
pub fn take_link() -> Option<Link> {
    FOR_THE_OVERLAY.store(false, Ordering::Release);
    PENDING.lock().unwrap_or_else(|e| e.into_inner()).take()
}

#[cfg(test)]
mod tests {
    use super::{join_secret, server_of, server_of_secret};

    #[test]
    fn only_connect_links_to_a_server_open() {
        let id = "0193b3f2-7c1a-7d2e-9f00-1234567890ab";
        assert_eq!(
            server_of(&format!("romevi://connect/{id}")).as_deref(),
            Some(id)
        );
        assert_eq!(
            server_of(&format!("ROMEVI://Connect/{}/", id.to_uppercase())).as_deref(),
            Some(id)
        );
        assert_eq!(server_of(&format!("romevi://connect/{id}/x")), None);
        assert_eq!(server_of(&format!("romevi://play/{id}")), None);
        assert_eq!(server_of(&format!("https://connect/{id}")), None);
        assert_eq!(server_of("romevi://release"), None);
        assert_eq!(server_of("romevi://connect/../../x"), None);
    }

    #[test]
    fn a_join_secret_is_the_public_id_and_nothing_else_passes() {
        let id = "0193b3f2-7c1a-7d2e-9f00-1234567890ab";
        let secret = join_secret(id);
        assert_eq!(secret, format!("romevi-join:{id}"));
        assert_eq!(server_of_secret(&secret).as_deref(), Some(id));
        for bad in [
            String::new(),
            id.to_owned(),
            secret.to_uppercase(),
            format!(" {secret}"),
            format!("{secret} "),
            format!("{secret}/x"),
            format!("romevi-join: {id}"),
            "romevi-join:203.0.113.4:46060".to_owned(),
            format!("romevi://connect/{id}"),
            "romevi-join:".repeat(10_000),
        ] {
            assert_eq!(server_of_secret(&bad), None, "{bad:.60}");
        }
    }
}
