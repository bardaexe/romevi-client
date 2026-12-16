// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! `romevi://` links from the website: `romevi://connect/<server id>` (a server page's Connect)
//! brings the launcher forward on the Servers page, where the player sees the server and presses
//! Join. A link never starts anything by itself: a page anyone can make opens it.
//!
//! The scheme is registered for this program when it starts (tauri-plugin-deep-link; on Windows
//! under HKCU, pointing at wherever romevi.exe is now). A second start with a link hands it to the
//! running launcher (tauri-plugin-single-instance) and ends. The link is kept until the window
//! takes it ([`take_link`]), so one that started the launcher is not lost before the page loads.

use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager};

/// The longest link the launcher opens, in bytes.
const LINK_MAX_LEN: usize = 128;

/// Told to the window when a link arrives: it then asks for it with [`take_link`].
pub const EVENT: &str = "launcher://link";

/// The server id the last link named, until the window takes it.
static PENDING: Mutex<Option<String>> = Mutex::new(None);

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
    *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some(id);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
    let _ = app.emit_to("main", EVENT, ());
}

/// The server the last link named, once: the window shows it for the player to confirm.
#[tauri::command]
pub fn take_link() -> Option<String> {
    PENDING.lock().unwrap_or_else(|e| e.into_inner()).take()
}

#[cfg(test)]
mod tests {
    use super::server_of;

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
}
