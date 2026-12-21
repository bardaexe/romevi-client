// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! How far a game got on its pipe to the launcher ([`super::join::GameLink`]): read by the
//! launcher's start record, which tells a start that failed from one that worked.

use std::sync::atomic::{AtomicBool, Ordering};

/// What the game did on its pipe so far.
#[derive(Debug, Default)]
pub(crate) struct Reached {
    /// The framework's first ping arrived: the framework runs.
    pub pinged: AtomicBool,
    /// A join the game asked for was answered.
    pub joined: AtomicBool,
}

impl Reached {
    /// Whether the framework pinged, and whether a join was answered.
    pub(crate) fn now(&self) -> (bool, bool) {
        (
            self.pinged.load(Ordering::Acquire),
            self.joined.load(Ordering::Acquire),
        )
    }
}
