// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Who signed a program's file (Authenticode). Windows only: elsewhere nobody is known.

use std::path::Path;

/// The certificate (DER) `file` is signed with, when the signature is of the file as it is now.
/// Whether Windows trusts the certificate is not looked at: the caller knows which one it wants.
pub(crate) fn signing_certificate(file: &Path) -> Option<Vec<u8>> {
    #[cfg(windows)]
    {
        super::windows::signing_certificate(file)
    }
    #[cfg(not(windows))]
    {
        let _ = file;
        None
    }
}
