// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Which servers the portal vouched for when they were last joined: its join answer named the key
//! the server had just proven ([`super::sign_in`]). Discord shows a server's name and logo by
//! that, whatever way it was joined ([`crate::play::server::OnlineServer::show_on_discord`]). A
//! portal id alone is only a claim.

use std::collections::HashSet;
use std::sync::Mutex;

static VOUCHED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// A join of the server with portal id `server` came to this: `yes`, the portal named its key.
pub(super) fn tell(server: &str, yes: bool) {
    let Some(id) = super::servers::server_id(server) else {
        return;
    };
    let mut held = VOUCHED.lock().unwrap_or_else(|e| e.into_inner());
    let ids = held.get_or_insert_with(HashSet::new);
    if yes {
        ids.insert(id);
    } else {
        ids.remove(&id);
    }
}

/// Whether the portal vouched for the server with portal id `server` at its last join.
pub(crate) fn holds(server: &str) -> bool {
    let held = VOUCHED.lock().unwrap_or_else(|e| e.into_inner());
    held.as_ref().is_some_and(|ids| ids.contains(server))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_is_vouched_for_until_a_join_says_otherwise() {
        const ID: &str = "0193b3f2-7c1a-7d2e-9f00-0000000000a1";
        assert!(!holds(ID));
        tell(ID, true);
        assert!(holds(ID));
        tell(ID, false);
        assert!(!holds(ID));
        // A server with no portal id has nobody to vouch for it.
        tell("local-0f3c", true);
        assert!(!holds("local-0f3c"));
    }
}
