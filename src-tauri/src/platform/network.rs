// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the system knows about this PC's own connection.

/// The IPv4 addresses of the devices this PC has met on its networks, as the system remembers them:
/// those it can reach now first. Nothing is sent. Windows only; elsewhere none.
pub(crate) fn neighbours() -> Vec<std::net::Ipv4Addr> {
    #[cfg(windows)]
    {
        super::windows::neighbours()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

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
