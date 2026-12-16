// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Scrubbing what must not leave the PC from a text: the private names and folders given, any
//! home folder's name, and machine identifiers.

/// Removes every private string from `text`, longest first, in any letter case and
/// with any run of slashes standing for any other (`C:\Users\Alice`, `c:/users/alice`
/// and the escaped `C:\\Users\\Alice` a debug print writes), then the folder name
/// after any `Users\`, `/home/` or `Documents and Settings\` whatever its length, then
/// machine identifiers: MAC addresses and Steam IDs.
///
/// A name is cut only as a whole word, so the account `User` does not cut `Users`;
/// a one- or two-letter name only as a whole path segment (`\LQ\`), so it does not
/// cut every word.
pub(crate) fn scrub(text: &str, private: &[String]) -> String {
    let mut secrets: Vec<String> = private
        .iter()
        .map(|s| s.trim().trim_end_matches(['/', '\\']).to_string())
        .filter(|s| !s.is_empty())
        .collect();
    secrets.sort_by_key(|s| std::cmp::Reverse(s.len()));
    secrets.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    let mut out = text.to_string();
    for secret in &secrets {
        out = replace_secret(&out, secret);
    }
    scrub_identifiers(&scrub_home_folders(&out))
}

pub(crate) const PRIVATE: &str = "<private>";

/// A private name shorter than this many characters is cut only as a whole path segment.
const SHORT_NAME_CHARS: usize = 3;

/// The capture group of the home-folder pattern that holds the folder's name.
const HOME_NAME_GROUP: usize = 2;

/// How every 64-bit Steam ID starts.
const STEAM_ID_START: &[u8] = b"7656119";

/// The number of digits in a 64-bit Steam ID.
const STEAM_ID_DIGITS: usize = 17;

/// How a Steam ID in its `[U:1:n]` form starts.
const STEAM3_START: &[u8] = b"[U:1:";

/// The characters of a MAC address written out (`00:1A:2B:3C:4D:5E`).
const MAC_CHARS: usize = 17;

/// The characters each byte of a written MAC address takes: two hex digits and a separator.
const MAC_GROUP_CHARS: usize = 3;

pub(crate) fn is_separator(byte: u8) -> bool {
    byte == b'\\' || byte == b'/'
}

/// `text` with every `secret` made `<private>`: ASCII letters in any case, any run of
/// slashes for any other, on word or (for a short name) path-segment boundaries.
pub(crate) fn replace_secret(text: &str, secret: &str) -> String {
    let (text_bytes, secret_bytes) = (text.as_bytes(), secret.as_bytes());
    let short = secret.chars().count() < SHORT_NAME_CHARS;
    let mut out = String::with_capacity(text.len());
    let (mut i, mut last) = (0, 0);
    while i < text_bytes.len() {
        // What an earlier, longer secret left is never cut again.
        if text_bytes[i..].starts_with(PRIVATE.as_bytes()) {
            i += PRIVATE.len();
            continue;
        }
        match secret_end(text_bytes, i, secret_bytes) {
            Some(end) if on_boundaries(text_bytes, i, end, secret_bytes, short) => {
                out.push_str(&text[last..i]);
                out.push_str(PRIVATE);
                i = end;
                last = end;
            }
            _ => i += 1,
        }
    }
    out.push_str(&text[last..]);
    out
}

/// Where `secret` ends if it starts at `start` in `text`.
pub(crate) fn secret_end(text: &[u8], start: usize, secret: &[u8]) -> Option<usize> {
    let (mut i, mut j) = (start, 0);
    while j < secret.len() {
        if is_separator(secret[j]) {
            while j < secret.len() && is_separator(secret[j]) {
                j += 1;
            }
            let from = i;
            while i < text.len() && is_separator(text[i]) {
                i += 1;
            }
            if i == from {
                return None;
            }
        } else {
            if i >= text.len() || !text[i].eq_ignore_ascii_case(&secret[j]) {
                return None;
            }
            i += 1;
            j += 1;
        }
    }
    Some(i)
}

/// Whether a match of `secret` at `start..end` stands on its own: not inside a longer word
/// (`User` in `Users`) and, for a short name, between path separators (`\LQ\`, `/LQ"`).
pub(crate) fn on_boundaries(
    text: &[u8],
    start: usize,
    end: usize,
    secret: &[u8],
    short: bool,
) -> bool {
    let before = start.checked_sub(1).map(|k| text[k]);
    let after = text.get(end).copied();
    if short {
        return before.is_some_and(is_separator)
            && after.is_none_or(|next| {
                is_separator(next)
                    || matches!(next, b'"' | b'\'' | b'`')
                    || next.is_ascii_whitespace()
            });
    }
    let word = |c: u8| c.is_ascii_alphanumeric();
    let (first, last) = (secret[0], secret[secret.len() - 1]);
    !(word(first) && before.is_some_and(word)) && !(word(last) && after.is_some_and(word))
}

/// `text` with the folder after `Users\`, `/home/` or `Documents and Settings\` made
/// `<private>`, with either slash, single or doubled (an escaped path), whatever the
/// name: the fallback for a home folder that is not this PC's own (another account's,
/// a build machine's). Shared names (`Public`, `Default`) stay, and so do web links.
pub(crate) fn scrub_home_folders(text: &str) -> String {
    use std::sync::OnceLock;
    static HOME: OnceLock<regex::Regex> = OnceLock::new();
    let home = HOME.get_or_init(|| {
        regex::Regex::new(
            r#"(?i)((?:[A-Za-z]:)?[\\/]+(?:Users|home|Documents and Settings)[\\/]+)([^\\/\r\n"'`\t<>|:*?]+)"#,
        )
        .unwrap()
    });
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for captures in home.captures_iter(text) {
        let (whole, name) = (
            captures.get(0).unwrap(),
            captures.get(HOME_NAME_GROUP).unwrap(),
        );
        // A web link (`https://example.com/home/page`) is not a folder.
        let token_start = text[..whole.start()]
            .rfind(char::is_whitespace)
            .map_or(0, |k| k + 1);
        if text[token_start..whole.start()].contains("://") {
            continue;
        }
        // A name ends at a slash; at the path's end it ends at a space or a mark.
        let mut value = name.as_str();
        if !text[name.end()..].starts_with(['\\', '/']) {
            value = value.split(char::is_whitespace).next().unwrap_or("");
        }
        let value = value.trim_end_matches(|ch: char| ch.is_whitespace() || ".,;)]}".contains(ch));
        let lower = value.to_ascii_lowercase();
        if value.is_empty()
            || value.starts_with(['%', '$', '~', '*', '['])
            || matches!(
                lower.as_str(),
                "public" | "default" | "default user" | "all users" | "shared"
            )
        {
            continue;
        }
        out.push_str(&text[last..name.start()]);
        out.push_str(PRIVATE);
        last = name.start() + value.len();
    }
    out.push_str(&text[last..]);
    out
}

/// `text` with MAC addresses (`00:1A:2B:3C:4D:5E`, `00-1a-...`) and Steam IDs (the
/// 17-digit `7656119...` form and `[U:1:n]`) made `<private>`.
pub(crate) fn scrub_identifiers(text: &str) -> String {
    let bytes = text.as_bytes();
    let joined = |c: u8| c.is_ascii_alphanumeric() || c == b':' || c == b'-';
    let mut out = String::with_capacity(text.len());
    let (mut i, mut last) = (0, 0);
    while i < bytes.len() {
        let len = if i > 0 && joined(bytes[i - 1]) {
            None
        } else {
            identifier_at(bytes, i)
        };
        match len {
            Some(len) if bytes.get(i + len).is_none_or(|&c| !joined(c)) => {
                out.push_str(&text[last..i]);
                out.push_str("<private>");
                i += len;
                last = i;
            }
            _ => i += 1,
        }
    }
    out.push_str(&text[last..]);
    out
}

/// The length of a MAC address or Steam ID starting at `i`, if one does.
pub(crate) fn identifier_at(bytes: &[u8], i: usize) -> Option<usize> {
    let rest = &bytes[i..];
    if rest.starts_with(STEAM_ID_START) {
        let digits = rest.iter().take_while(|c| c.is_ascii_digit()).count();
        return (digits == STEAM_ID_DIGITS).then_some(STEAM_ID_DIGITS);
    }
    if rest.starts_with(STEAM3_START) {
        let digits = rest[STEAM3_START.len()..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .count();
        let close = STEAM3_START.len() + digits;
        return (digits > 0 && rest.get(close) == Some(&b']')).then_some(close + 1);
    }
    let mac = rest.get(..MAC_CHARS)?;
    let sep = mac[MAC_GROUP_CHARS - 1];
    let ok = (sep == b':' || sep == b'-')
        && mac.iter().enumerate().all(|(position, &byte)| {
            if position % MAC_GROUP_CHARS == MAC_GROUP_CHARS - 1 {
                byte == sep
            } else {
                byte.is_ascii_hexdigit()
            }
        });
    ok.then_some(MAC_CHARS)
}
