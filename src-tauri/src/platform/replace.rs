// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Replacing a saved file while another program (an antivirus, a backup or indexing program,
//! the running game) has the old one open for a moment.

/// How often a rename the running game's read of the file is in the way of is tried, and the
/// wait between tries.
pub(crate) const RENAME_TRIES: u32 = 3;
/// The wait between two tries of the rename.
pub(crate) const RENAME_WAIT: std::time::Duration = std::time::Duration::from_millis(50);

/// Whether an error is another program having the file open (Windows' sharing violation, or
/// access denied while it is opened without sharing deletes).
pub(crate) fn in_use(error: &std::io::Error) -> bool {
    // Windows' system error codes (the "System Error Codes" page of the Windows docs).
    /// `ERROR_ACCESS_DENIED`.
    const ACCESS_DENIED: i32 = 5;
    /// `ERROR_SHARING_VIOLATION`.
    const SHARING_VIOLATION: i32 = 32;
    /// `ERROR_LOCK_VIOLATION`.
    const LOCK_VIOLATION: i32 = 33;
    matches!(
        error.raw_os_error(),
        Some(ACCESS_DENIED | SHARING_VIOLATION | LOCK_VIOLATION)
    ) || error.kind() == std::io::ErrorKind::PermissionDenied
}
