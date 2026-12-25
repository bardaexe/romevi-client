// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The servers the list shows under "On this network": one whose answer got lost stays for a few looks,
//! so that an entry does not come and go.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::LocalServer;

/// A server is gone after this many looks without an answer.
const MISSED_LOOKS: u32 = 3;
/// And after this long in any case: the looks stop while the list is not open.
const KEPT_FOR: Duration = Duration::from_secs(30);

struct Shown {
    server: LocalServer,
    missed: u32,
    heard: Instant,
}

static SHOWN: Mutex<Vec<Shown>> = Mutex::new(Vec::new());

/// What the list shows after a look at `now` that `found` these.
pub(super) fn with(found: Vec<LocalServer>, now: Instant) -> Vec<LocalServer> {
    let mut shown = SHOWN.lock().unwrap_or_else(PoisonError::into_inner);
    looked(&mut shown, found, now);
    shown.iter().map(|shown| shown.server.clone()).collect()
}

fn looked(shown: &mut Vec<Shown>, found: Vec<LocalServer>, now: Instant) {
    // One that answered at another of its addresses is there too.
    let is = |a: &LocalServer, b: &LocalServer| {
        a.address == b.address || (a.key.is_some() && a.key == b.key)
    };
    let answers = |shown: &LocalServer| found.iter().any(|server| is(server, shown));
    shown.retain_mut(|shown| {
        shown.missed += 1;
        !answers(&shown.server)
            && shown.missed < MISSED_LOOKS
            && now.saturating_duration_since(shown.heard) < KEPT_FOR
    });
    shown.extend(found.into_iter().map(|server| Shown {
        server,
        missed: 0,
        heard: now,
    }));
    shown.sort_by(|a, b| {
        let by = |shown: &Shown| (shown.server.name.clone(), shown.server.address.clone());
        by(a).cmp(&by(b))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(address: &str, players: u32) -> LocalServer {
        LocalServer {
            id: address.into(),
            address: address.into(),
            port: 46060,
            name: "Home".into(),
            mode: String::new(),
            players,
            capacity: 8,
            page: None,
            world: String::new(),
            claimed: None,
            key: None,
        }
    }

    #[test]
    fn a_server_stays_until_it_missed_three_looks() {
        let (mut shown, now) = (Vec::new(), Instant::now());
        looked(&mut shown, vec![server("26.1.1.1:46060", 1)], now);
        for _ in 1..MISSED_LOOKS {
            looked(&mut shown, Vec::new(), now);
            assert_eq!(shown.len(), 1);
        }
        // It answers again: what it says now counts, and it starts over.
        looked(&mut shown, vec![server("26.1.1.1:46060", 2)], now);
        assert_eq!((shown.len(), shown[0].server.players), (1, 2));
        for _ in 0..MISSED_LOOKS {
            looked(&mut shown, Vec::new(), now);
        }
        assert!(shown.is_empty());
    }

    #[test]
    fn a_list_opened_again_later_shows_nothing_old() {
        let (mut shown, now) = (Vec::new(), Instant::now());
        looked(&mut shown, vec![server("26.1.1.1:46060", 1)], now);
        looked(&mut shown, Vec::new(), now + KEPT_FOR);
        assert!(shown.is_empty());
    }
}
