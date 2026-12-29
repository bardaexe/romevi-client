// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The leases a game's link holds, from the start's until the game is gone, and what their servers are
//! told as they close ([`crate::online::goodbye`]).

use super::{GameLink, Lease, LinkControl, LinkShared, Way};
use crate::online::goodbye::Why;

impl LinkShared {
    /// Takes every lease there is out of the link and closes them, telling the servers why.
    pub(super) fn close_leases(&self, why: impl FnOnce() -> Option<Why>) {
        let held = self
            .leases
            .lock()
            .map(|mut leases| std::mem::take(&mut *leases));
        let mut held: Vec<Lease> = held.unwrap_or_default().into_values().collect();
        held.extend(self.starting.lock().ok().and_then(|mut start| start.take()));
        // Each takes a moment, with the lists free again.
        if !held.is_empty() {
            let why = why();
            held.into_iter().for_each(|lease| lease.close(why));
        }
    }

    /// The game joined with a lease of its own: that of the start is over, and what was said of a
    /// process that ended before is not about this game.
    pub(super) fn game_joined(&self) {
        self.ended.forget();
        let start = self.starting.lock().ok().and_then(|mut start| start.take());
        if let Some(start) = start {
            // On a thread of its own, as closing it asks the server.
            let _ = std::thread::Builder::new()
                .name("romevi-old-lease".into())
                .spawn(move || start.close(Some(Why::Joins)));
        }
    }
}

impl LinkControl {
    /// The end of the game's process is waited for: [`Self::game_ended`] follows it.
    pub(crate) fn end_is_told(&self) {
        self.shared.ended.expect();
    }

    /// The game's process ended, with exit code `code` when it is known; `stopped`: the player
    /// stopped it in the launcher. One closed to start again goes where the next start goes.
    pub(crate) fn game_ended(&self, code: Option<i64>, stopped: bool) {
        let restart = (self.switch_now().0).filter(|pending| pending.way == Way::Restart);
        let why = match restart {
            Some(pending) if pending.to.is_some() => Some(Why::Switch),
            Some(_) => Some(Why::SinglePlayer),
            None => Why::of_exit(code, stopped),
        };
        self.shared.ended.say(why);
    }
}

impl GameLink {
    /// Keeps the lease of the start until the game joins with its own.
    pub(crate) fn keep_start(&self, lease: Option<Lease>) {
        if let Ok(mut starting) = self.shared.starting.lock() {
            *starting = lease;
        }
    }
}
