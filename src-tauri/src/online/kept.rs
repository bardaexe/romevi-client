// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! How the sign-in's tokens are kept in the account's file and written for the portal
//! ([`super::account`]).

use base64::engine::general_purpose::STANDARD;
use base64::Engine;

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

#[cfg(test)]
mod tests {
    use super::*;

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
