// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The session protocol a game client build speaks, read from its framework.
//!
//! `romevi-client.dll` carries a mark made when it was built from romevi-session's `VERSION`:
//! the bytes `ROMEVI-SESSION-PROTOCOL=<digits>;`. The launcher finds it once per file (kept by
//! its size and modified time). A build without the mark (made before it) is "unknown": it is
//! not stopped before the start, and the server tells it in the game instead.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

/// What the mark starts with, and the byte that ends it.
const MARK: &[u8] = b"ROMEVI-SESSION-PROTOCOL=";
const MARK_END: u8 = b';';
/// The most digits a protocol may have (romevi-session's own limit).
const MAX_DIGITS: usize = 8;
/// The framework in a channel package, where the mark is.
const FRAMEWORK: [&str; 2] = ["framework", "romevi-client.dll"];

/// A file looked at: its size and modified time, and the protocol found in it.
type Seen = (u64, Option<SystemTime>, Option<String>);

/// The protocol the channel package at `package` speaks; none when its framework carries no
/// mark (or is missing).
pub(crate) fn of_package(package: &Path) -> Option<String> {
    of_file(
        &FRAMEWORK
            .iter()
            .fold(package.to_path_buf(), |path, part| path.join(part)),
    )
}

/// The protocol the framework at `file` speaks, read once per size and modified time.
pub(crate) fn of_file(file: &Path) -> Option<String> {
    static SEEN: Mutex<BTreeMap<PathBuf, Seen>> = Mutex::new(BTreeMap::new());
    let meta = std::fs::metadata(file).ok()?;
    let (size, modified) = (meta.len(), meta.modified().ok());
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((was_size, was_modified, protocol)) = seen.get(file) {
        if *was_size == size && *was_modified == modified {
            return protocol.clone();
        }
    }
    let protocol = std::fs::read(file).ok().and_then(|bytes| find_mark(&bytes));
    seen.insert(file.to_path_buf(), (size, modified, protocol.clone()));
    protocol
}

/// The digits after the first well-formed mark in `bytes`.
pub(crate) fn find_mark(bytes: &[u8]) -> Option<String> {
    let mut from = 0;
    while let Some(at) = bytes[from..]
        .windows(MARK.len())
        .position(|window| window == MARK)
    {
        let digits_from = from + at + MARK.len();
        let rest = &bytes[digits_from..];
        let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
        if (1..=MAX_DIGITS).contains(&digits) && rest.get(digits) == Some(&MARK_END) {
            return String::from_utf8(rest[..digits].to_vec()).ok();
        }
        from = digits_from;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_is_found_among_other_bytes() {
        let mut dll = b"MZ\x90\x00 ROMEVI-SESSION-PROTOCOL=; ROMEVI-SESSION-PROTOCOL=x".to_vec();
        assert_eq!(find_mark(&dll), None, "no digits, or no end: not a mark");
        dll.extend_from_slice(b"\x00\x00ROMEVI-SESSION-PROTOCOL=25;\x00tail");
        assert_eq!(find_mark(&dll).as_deref(), Some("25"));
        assert_eq!(find_mark(b"ROMEVI-SESSION-PROTOCOL=123456789;"), None);
        assert_eq!(find_mark(b""), None);
    }

    #[test]
    fn a_package_is_read_once_until_its_framework_changes() {
        let root =
            std::env::temp_dir().join(format!("romevi-build-protocol-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(of_package(&root), None, "no framework: unknown");
        let dll = root.join("framework").join("romevi-client.dll");
        std::fs::create_dir_all(dll.parent().unwrap()).unwrap();
        std::fs::write(&dll, b"..ROMEVI-SESSION-PROTOCOL=25;..").unwrap();
        assert_eq!(of_package(&root).as_deref(), Some("25"));
        // Another size: read again.
        std::fs::write(&dll, b"...ROMEVI-SESSION-PROTOCOL=26;..").unwrap();
        assert_eq!(of_package(&root).as_deref(), Some("26"));
        std::fs::write(&dll, b"an older build without the mark").unwrap();
        assert_eq!(of_package(&root), None);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
