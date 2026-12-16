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

pub(crate) fn is_separator(c: u8) -> bool {
    c == b'\\' || c == b'/'
}

/// `text` with every `secret` made `<private>`: ASCII letters in any case, any run of
/// slashes for any other, on word or (for a short name) path-segment boundaries.
pub(crate) fn replace_secret(text: &str, secret: &str) -> String {
    let (t, s) = (text.as_bytes(), secret.as_bytes());
    let short = secret.chars().count() < 3;
    let mut out = String::with_capacity(text.len());
    let (mut i, mut last) = (0, 0);
    while i < t.len() {
        // What an earlier, longer secret left is never cut again.
        if t[i..].starts_with(PRIVATE.as_bytes()) {
            i += PRIVATE.len();
            continue;
        }
        match secret_end(t, i, s) {
            Some(end) if on_boundaries(t, i, end, s, short) => {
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

/// Where `secret` ends if it starts at `start` in `t`.
pub(crate) fn secret_end(t: &[u8], start: usize, s: &[u8]) -> Option<usize> {
    let (mut i, mut j) = (start, 0);
    while j < s.len() {
        if is_separator(s[j]) {
            while j < s.len() && is_separator(s[j]) {
                j += 1;
            }
            let from = i;
            while i < t.len() && is_separator(t[i]) {
                i += 1;
            }
            if i == from {
                return None;
            }
        } else {
            if i >= t.len() || !t[i].eq_ignore_ascii_case(&s[j]) {
                return None;
            }
            i += 1;
            j += 1;
        }
    }
    Some(i)
}

/// Whether a match of `s` at `start..end` stands on its own: not inside a longer word
/// (`User` in `Users`) and, for a short name, between path separators (`\LQ\`, `/LQ"`).
pub(crate) fn on_boundaries(t: &[u8], start: usize, end: usize, s: &[u8], short: bool) -> bool {
    let before = start.checked_sub(1).map(|k| t[k]);
    let after = t.get(end).copied();
    if short {
        return before.is_some_and(is_separator)
            && after.is_none_or(|c| {
                is_separator(c) || matches!(c, b'"' | b'\'' | b'`') || c.is_ascii_whitespace()
            });
    }
    let word = |c: u8| c.is_ascii_alphanumeric();
    let (first, last) = (s[0], s[s.len() - 1]);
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
    for c in home.captures_iter(text) {
        let (whole, name) = (c.get(0).unwrap(), c.get(2).unwrap());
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
    let b = text.as_bytes();
    let joined = |c: u8| c.is_ascii_alphanumeric() || c == b':' || c == b'-';
    let mut out = String::with_capacity(text.len());
    let (mut i, mut last) = (0, 0);
    while i < b.len() {
        let len = if i > 0 && joined(b[i - 1]) {
            None
        } else {
            identifier_at(b, i)
        };
        match len {
            Some(len) if b.get(i + len).is_none_or(|&c| !joined(c)) => {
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
pub(crate) fn identifier_at(b: &[u8], i: usize) -> Option<usize> {
    let rest = &b[i..];
    if rest.starts_with(b"7656119") {
        let digits = rest.iter().take_while(|c| c.is_ascii_digit()).count();
        return (digits == 17).then_some(17);
    }
    if rest.starts_with(b"[U:1:") {
        let digits = rest[5..].iter().take_while(|c| c.is_ascii_digit()).count();
        return (digits > 0 && rest.get(5 + digits) == Some(&b']')).then_some(6 + digits);
    }
    let mac = rest.get(..17)?;
    let sep = mac[2];
    let ok = (sep == b':' || sep == b'-')
        && mac.iter().enumerate().all(|(k, &c)| {
            if k % 3 == 2 {
                c == sep
            } else {
                c.is_ascii_hexdigit()
            }
        });
    ok.then_some(17)
}
