// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! How the sign-in's tokens are kept in the account's file and written for the portal
//! ([`super::account`]).
//!
//! Two programs of ROME VI may hold the same sign-in: the launcher, and the one that runs beside a
//! game another launcher started. So the file is read again once the other wrote it ([`Shared`]),
//! and only one of them renews the sign-in at a time ([`renewing`]).

use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;

/// The longest wait for the other program to renew the sign-in: longer than its whole request.
const RENEWING_WAIT: Duration = Duration::from_secs(25);
/// The file that says who renews it, beside the account's.
const RENEWING: &str = "account.lock";

/// A file's content as last read or written here, and when it was written.
struct Known<Held> {
    held: Option<Held>,
    written: Option<SystemTime>,
    read: bool,
}

/// What a file holds, kept in memory and read again when another program wrote it.
pub(super) struct Shared<Held>(Mutex<Known<Held>>);

fn written(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

impl<Held: Clone> Shared<Held> {
    pub(super) const fn new() -> Self {
        Self(Mutex::new(Known {
            held: None,
            written: None,
            read: false,
        }))
    }

    /// What `path` holds. `news` hears it when it was read anew. A file that cannot be read (one
    /// half written) changes nothing and is tried again.
    pub(super) fn get(
        &self,
        path: &Path,
        parse: impl Fn(&[u8]) -> Option<Held>,
        news: impl Fn(Option<&Held>),
    ) -> Option<Held> {
        let mut known = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let now = written(path);
        if !known.read || now != known.written {
            let held = std::fs::read(path).ok().and_then(|bytes| parse(&bytes));
            if held.is_some() || now.is_none() || !known.read {
                news(held.as_ref());
                *known = Known {
                    written: if held.is_some() { now } else { None },
                    held,
                    read: true,
                };
            }
        }
        known.held.clone()
    }

    /// Holds `held` from now on, which `write` puts into `path`.
    pub(super) fn set(&self, path: &Path, held: Option<Held>, write: impl Fn(Option<&Held>)) {
        let mut known = self.0.lock().unwrap_or_else(|e| e.into_inner());
        write(held.as_ref());
        *known = Known {
            held,
            written: written(path),
            read: true,
        };
    }
}

/// Held by the program that renews the sign-in in `folder`; none after [`RENEWING_WAIT`], and the
/// caller goes on alone.
pub(super) fn renewing(folder: &Path) -> Option<crate::platform::Turn> {
    let _ = std::fs::create_dir_all(folder);
    crate::platform::Turn::take(&folder.join(RENEWING), RENEWING_WAIT)
}

/// How a wrapped token in the file starts; base64 follows.
const SEALED: &str = "sealed:";

/// A token as the file keeps it: wrapped where the system can, else as it is.
pub(super) fn sealed(token: &str) -> String {
    crate::platform::seal(token.as_bytes()).map_or_else(
        || token.to_owned(),
        |wrapped| {
            let text = STANDARD.encode(wrapped);
            format!("{SEALED}{text}")
        },
    )
}

/// A token from the file; None for one wrapped for another user or PC: signed out, then.
pub(super) fn unsealed(kept: &str) -> Option<String> {
    let Some(text) = kept.strip_prefix(SEALED) else {
        return Some(kept.to_owned());
    };
    let wrapped = STANDARD.decode(text).ok()?;
    String::from_utf8(crate::platform::unseal(&wrapped)?).ok()
}

/// `bytes` in base64 as addresses take it, without padding.
pub(super) fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    /// Base64 turns each group of this many bytes into [`GROUP_CHARS`] characters.
    const GROUP_BYTES: usize = 3;
    /// Characters a full group of bytes becomes.
    const GROUP_CHARS: usize = 4;
    /// Bits one character holds.
    const CHAR_BITS: usize = 6;
    /// The bits of one character.
    const CHAR_MASK: u32 = (1 << CHAR_BITS) - 1;
    let mut out = String::with_capacity(bytes.len().div_ceil(GROUP_BYTES) * GROUP_CHARS);
    for chunk in bytes.chunks(GROUP_BYTES) {
        let mut padded = [0u8; 4];
        padded[1..=chunk.len()].copy_from_slice(chunk);
        let group = u32::from_be_bytes(padded);
        let chars = chunk.len() + 1;
        for i in 0..chars {
            let shift = (GROUP_CHARS - 1 - i) * CHAR_BITS;
            out.push(ALPHABET[(group >> shift & CHAR_MASK) as usize] as char);
        }
    }
    out
}

/// The PKCE challenge for `verifier`: base64url(SHA-256(verifier)).
pub(super) fn challenge(verifier: &str) -> String {
    base64url(ring::digest::digest(&ring::digest::SHA256, verifier.as_bytes()).as_ref())
}

/// The system, as the portal lists where the player is signed in.
pub(super) fn device_name() -> &'static str {
    match std::env::consts::OS {
        "windows" => "Windows",
        "macos" => "macOS",
        _ => "Linux",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_other_program_wrote_is_read_and_a_half_written_file_changes_nothing() {
        let path = std::env::temp_dir().join(format!("romevi-kept-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let kept = Shared::<String>::new();
        let parse = |bytes: &[u8]| {
            String::from_utf8(bytes.to_vec())
                .ok()
                .filter(|t| t.len() > 2)
        };
        let get = || kept.get(&path, parse, |_| {});
        // A time of its own for each writing: a clock is not waited for.
        let other = |text: &str, second: u64| {
            std::fs::write(&path, text).unwrap();
            let at = SystemTime::UNIX_EPOCH + Duration::from_secs(second);
            let file = std::fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(at).unwrap();
        };
        assert_eq!(get(), None);
        other("first", 100);
        assert_eq!(get().as_deref(), Some("first"), "signed in in the other");
        other("x", 200);
        assert_eq!(get().as_deref(), Some("first"), "half written");
        other("second", 300);
        assert_eq!(get().as_deref(), Some("second"));
        // A file that cannot be written: what is held here stays.
        kept.set(&path, Some("mine".into()), |_| {});
        assert_eq!(get().as_deref(), Some("mine"));
        std::fs::remove_file(&path).unwrap();
        assert_eq!(get(), None, "signed out in the other");
    }

    #[test]
    fn a_token_is_kept_wrapped_where_the_system_can() {
        let kept = sealed("token-in-a-test");
        assert_eq!(kept.starts_with(SEALED), cfg!(windows));
        assert!(!cfg!(windows) || !kept.contains("token-in-a-test"));
        assert_eq!(unsealed(&kept).as_deref(), Some("token-in-a-test"));
        // A file from before the wrapping, and one wrapped for someone else.
        assert_eq!(unsealed("plain").as_deref(), Some("plain"));
        assert_eq!(unsealed(&format!("{SEALED}AAAA")), None);
    }
}
