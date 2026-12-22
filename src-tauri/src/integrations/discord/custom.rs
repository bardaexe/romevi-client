// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A server's own Discord presence ([`Custom`], romevi-server's `SetRichPresence` family) and
//! the rules every text, picture and address in it is checked against: it came from a server,
//! not from us.

use serde_json::Value;

/// The most buttons Discord shows under an activity.
const MAX_BUTTONS: usize = 2;

/// A server's own presence, as romevi-server sends it in its lease answers (`"presence"`). Every
/// field is optional; a field that breaks a rule is left out, the others stay.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Custom {
    pub(super) app_id: Option<String>,
    pub(super) details: Option<String>,
    pub(super) state: Option<String>,
    pub(super) large_image: Option<String>,
    pub(super) large_text: Option<String>,
    pub(super) small_image: Option<String>,
    pub(super) small_text: Option<String>,
    pub(super) buttons: Vec<(String, String)>,
}

/// The rules, the same as romevi-server's `presence.rs`: Discord's own limits, and a size that
/// fits the lease's answer.
pub(super) mod rules {
    /// A Discord application ID (a snowflake) has 17 to 20 digits.
    const APP_ID_DIGITS: std::ops::RangeInclusive<usize> = 17..=20;
    /// A line's length in characters.
    const TEXT_CHARS: std::ops::RangeInclusive<usize> = 2..=128;
    /// The most bytes of a line or an image's key or address.
    const TEXT_MAX_BYTES: usize = 256;
    /// The most characters of a button's label.
    pub const LABEL_MAX_CHARS: usize = 32;
    /// The most bytes of a button's label.
    const LABEL_MAX_BYTES: usize = 96;
    /// The most characters of a button's address.
    const URL_MAX_LEN: usize = 512;
    /// The shortest host an https address may have after `https://`, in bytes.
    const HOST_MIN_LEN: usize = 3;

    /// A Discord application ID: a snowflake, 17 to 20 digits.
    pub fn app_id(text: &str) -> bool {
        APP_ID_DIGITS.contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit())
    }

    /// A line (details, state, an image's text): 2 to 128 characters, at most 256 bytes, no
    /// control characters.
    pub fn text(text: &str) -> bool {
        let chars = text.chars().count();
        TEXT_CHARS.contains(&chars)
            && text.len() <= TEXT_MAX_BYTES
            && !text.chars().any(char::is_control)
    }

    /// An image: one of the application's asset keys, or an https address.
    pub fn image(text: &str) -> bool {
        text.len() <= TEXT_MAX_BYTES
            && (https(text)
                || (!text.is_empty()
                    && text
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))))
    }

    /// A button's label: 1 to 32 characters, at most 96 bytes, no control characters.
    pub fn label(text: &str) -> bool {
        let chars = text.chars().count();
        (1..=LABEL_MAX_CHARS).contains(&chars)
            && text.len() <= LABEL_MAX_BYTES
            && !text.chars().any(char::is_control)
    }

    /// A button's address: https, at most 512 characters, printable ASCII without quotes,
    /// backslashes or spaces.
    pub fn url(text: &str) -> bool {
        text.len() <= URL_MAX_LEN && https(text)
    }

    fn https(text: &str) -> bool {
        text.strip_prefix("https://")
            .is_some_and(|rest| rest.len() >= HOST_MIN_LEN && !rest.starts_with('/'))
            && text
                .bytes()
                .all(|b| b.is_ascii_graphic() && !matches!(b, b'"' | b'\\'))
    }
}

impl Custom {
    /// The server's presence from its lease answer; none when nothing in it passes.
    pub(crate) fn parse(value: &Value) -> Option<Custom> {
        let text = |key: &str, rule: fn(&str) -> bool| {
            value[key]
                .as_str()
                .map(str::trim)
                .filter(|t| rule(t))
                .map(str::to_owned)
        };
        let buttons = value["buttons"]
            .as_array()
            .map(|all| {
                all.iter()
                    .filter_map(|button| {
                        let label = button["label"].as_str()?.trim();
                        let url = button["url"].as_str()?.trim();
                        (rules::label(label) && rules::url(url))
                            .then(|| (label.to_owned(), url.to_owned()))
                    })
                    .take(MAX_BUTTONS)
                    .collect()
            })
            .unwrap_or_default();
        let custom = Custom {
            app_id: text("app_id", rules::app_id),
            details: text("details", rules::text),
            state: text("state", rules::text),
            large_image: text("large_image", rules::image),
            large_text: text("large_text", rules::text),
            small_image: text("small_image", rules::image),
            small_text: text("small_text", rules::text),
            buttons,
        };
        (custom != Custom::default()).then_some(custom)
    }
}
