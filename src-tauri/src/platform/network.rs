// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the system knows about this PC's own connection.

/// Whether the system knows this PC has no internet now. False when it cannot tell (and on
/// systems that are not asked).
pub(crate) fn offline() -> bool {
    #[cfg(windows)]
    {
        super::windows::offline()
    }
    #[cfg(not(windows))]
    {
        false
    }
}
