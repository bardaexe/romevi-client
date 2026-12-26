// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Which visit the game is on: what the player allowed for one visit only ends with it
//! ([`crate::online::permissions`]).

use super::LinkShared;
use crate::online::switch::Target;
use crate::online::{permissions, sites};

impl LinkShared {
    /// The game is on `visit` now; the one before is over. Coming back to the same server after a lost
    /// connection goes on with the same one.
    pub(super) fn visits(&self, visit: Option<(String, u64)>) {
        let before = match self.visit.lock() {
            Ok(mut now) if *now != visit => std::mem::replace(&mut *now, visit),
            _ => None,
        };
        if let Some((key, number)) = before {
            permissions::ends(&key, number);
        }
    }
}

impl LinkShared {
    /// Notes that the game was on the server of `target`.
    pub(super) fn is_on(&self, target: &Target) {
        if let Ok(mut been_on) = self.been_on.lock() {
            been_on.extend(key_of(target));
        }
    }

    /// Whether this run of the game was on the server with `key`.
    pub(super) fn was_on(&self, key: &str) -> bool {
        self.been_on.lock().is_ok_and(|keys| keys.contains(key))
    }
}

/// The key the server of `target` is known by; none in single player.
pub(super) fn key_of(target: &Target) -> Option<String> {
    let key = sites::key(&target.server_id, &target.server);
    (!key.is_empty()).then(|| key.to_owned())
}

/// The visit the launcher let through to the server of `target`.
pub(super) fn visit_of(target: &Target) -> Option<(String, u64)> {
    let key = sites::key(&target.server_id, &target.server);
    let number = permissions::visit_number(key)?;
    Some((key.to_owned(), number))
}
