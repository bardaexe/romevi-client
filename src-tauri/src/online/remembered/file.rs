// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What is remembered, on disk: a line that names the format and its version, then the content,
//! wrapped for this Windows user where it is private ([`crate::platform::seal`]). A file that is
//! of another version, too large, broken, or wrapped for someone else is dropped: it only holds
//! what the portal has too.

use std::path::Path;

use super::memory::Memory;

/// The first line of a file of this version. A change of what is kept changes the number.
const FORMAT: &[u8] = b"ROMEVI-REMEMBERED 1\n";
/// What a wrapped file may be larger than its content, in bytes, with the first line.
const WRAPPING: u64 = 4096;

/// How a file is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Privacy {
    /// For this Windows user alone. Where the system cannot wrap, there is no file.
    Sealed,
    /// Anybody may know it.
    Open,
}

fn content(path: &Path, privacy: Privacy, most: usize) -> Option<Memory> {
    let size = std::fs::metadata(path).ok()?.len();
    if size > most as u64 + WRAPPING {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let body = bytes.strip_prefix(FORMAT)?;
    match privacy {
        Privacy::Sealed => serde_json::from_slice(&crate::platform::unseal(body)?).ok(),
        Privacy::Open => serde_json::from_slice(body).ok(),
    }
}

/// What the file holds, when it is one of this version of at most `most` bytes; any other is
/// deleted.
pub(super) fn read(path: &Path, privacy: Privacy, most: usize) -> Option<Memory> {
    let memory = content(path, privacy, most);
    if memory.is_none() {
        delete(path);
    }
    memory
}

/// Writes `memory`, at most `most` bytes of it: what is asked for least goes first.
pub(super) fn write(path: &Path, privacy: Privacy, memory: &mut Memory, most: usize) {
    let Some(content) = memory.within(most) else {
        return delete(path);
    };
    let body = match privacy {
        Privacy::Sealed => crate::platform::seal(&content),
        Privacy::Open => Some(content),
    };
    let Some(body) = body else {
        return;
    };
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    // Whole or not at all; two programs of ROME VI may write at once.
    let aside = path.with_extension(format!("{}.new", std::process::id()));
    let written = crate::platform::write_private(&aside, &[FORMAT, &body].concat());
    if written
        .and_then(|()| crate::platform::rename_when_free(&aside, path))
        .is_err()
    {
        let _ = std::fs::remove_file(&aside);
    }
}

pub(super) fn delete(path: &Path) {
    let _ = std::fs::remove_file(path);
}
