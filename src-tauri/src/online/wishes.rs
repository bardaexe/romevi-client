// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What a server asks the player's permission for, as it tells the launcher before a join.
//!
//! It says how many there are as it opens the launcher's lease (`wishes: {count, mark}`), and tells them in
//! pages on the same line (`{"op":"wishes","at":n}` → `{mark, wishes, next}`), as one answer holds a few of
//! them only.
//!
//! All of it is the server's own word: only kinds this launcher knows are kept, sites only as a page
//! may name them, and the texts are cut, freed of what could change how they read, and shown as the
//! server's ([`valid`]). Nothing told here allows anything ([`super::permissions`]).

use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use super::permissions::Permission;

/// The most wishes of one server; any more are never asked, so never allowed.
const MOST: usize = 64;
/// The most reasons shown for one wish, and the most characters of a reason and of the resource's name.
const MOST_REASONS: usize = 4;
const LONGEST_REASON: usize = 120;
const LONGEST_RESOURCE: usize = 64;
/// How often a list that changes while it is read is begun anew.
const TRIES: usize = 3;
/// How long the pages may take together: a lease ends when it is not renewed for eight seconds.
const READ_WITHIN: Duration = Duration::from_secs(4);
/// Characters that change the direction of the text around them (U+202A to 202E, U+2066 to 2069).
const DIRECTION: [std::ops::RangeInclusive<char>; 2] =
    ['\u{202a}'..='\u{202e}', '\u{2066}'..='\u{2069}'];

/// One resource's reason, in the server's words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Reason {
    pub resource: String,
    pub reason: String,
}

/// One thing the server asks for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Wish {
    #[serde(flatten)]
    pub permission: Permission,
    pub reasons: Vec<Reason>,
    /// How many more resources want it.
    pub more: u64,
}

/// `text` as it may be shown: on one line, at most `most` characters.
fn plain(text: &str, most: usize) -> String {
    let shown = |c: &char| !DIRECTION.iter().any(|range| range.contains(c));
    let spaced: String = text
        .chars()
        .filter(shown)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let words: Vec<&str> = spaced.split_whitespace().collect();
    words.join(" ").chars().take(most).collect()
}

fn reason(value: &Value) -> Option<Reason> {
    let reason = Reason {
        resource: plain(value["resource"].as_str()?, LONGEST_RESOURCE),
        reason: plain(value["reason"].as_str().unwrap_or_default(), LONGEST_REASON),
    };
    (!reason.resource.is_empty()).then_some(reason)
}

fn wish(value: &Value) -> Option<Wish> {
    let permission = Permission::of(value["kind"].as_str()?, value["what"].as_str())?;
    let given = value["reasons"].as_array().map_or(&[][..], Vec::as_slice);
    let reasons: Vec<Reason> = given.iter().filter_map(reason).collect();
    let left_out = reasons.len().saturating_sub(MOST_REASONS);
    Some(Wish {
        permission,
        more: value["more"].as_u64().unwrap_or(0) + left_out as u64,
        reasons: reasons.into_iter().take(MOST_REASONS).collect(),
    })
}

/// The wishes of `list` this launcher understands, each once, in the order the window shows them.
pub(crate) fn valid(list: &[Value]) -> Vec<Wish> {
    let mut seen = BTreeSet::new();
    let mut wishes: Vec<Wish> = list
        .iter()
        .filter_map(wish)
        .filter(|wish| seen.insert(wish.permission.clone()))
        .take(MOST)
        .collect();
    wishes.sort_by(|a, b| {
        let place = |wish: &Wish| (wish.permission.rank(), wish.permission.what.clone());
        place(a).cmp(&place(b))
    });
    wishes
}

/// The server's wishes, read with `page` when there are any. What did not come in
/// time is not asked for, and so refused.
pub(super) fn read(
    announced: &Value,
    mut page: impl FnMut(usize) -> Result<Value, String>,
) -> Vec<Wish> {
    if announced["count"].as_u64().unwrap_or(0) == 0 {
        return Vec::new();
    }
    let until = Instant::now() + READ_WITHIN;
    let mut list: Vec<Value> = Vec::new();
    for _ in 0..TRIES {
        list.clear();
        let (mut at, mut mark) = (0, None);
        let whole = loop {
            let Ok(answer) = page(at) else { break true };
            let said = answer["mark"].as_str().unwrap_or_default().to_owned();
            if *mark.get_or_insert_with(|| said.clone()) != said {
                break false;
            }
            list.extend(answer["wishes"].as_array().into_iter().flatten().cloned());
            let next = answer["next"]
                .as_u64()
                .and_then(|n| usize::try_from(n).ok());
            match next.filter(|next| *next > at) {
                Some(next) if list.len() < MOST && Instant::now() < until => at = next,
                _ => break true,
            }
        };
        if whole {
            return valid(&list);
        }
    }
    // A list that never stands still: nothing of it is asked for.
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_what_this_launcher_knows_is_kept_each_once_and_in_the_windows_order() {
        let list = [
            json!({ "kind": "site", "what": "https://b.example.com" }),
            json!({ "kind": "site", "what": "https://a.example.com" }),
            json!({ "kind": "site", "what": "http://a.example.com" }),
            json!({ "kind": "site" }),
            json!({ "kind": "camera" }),
            json!({ "kind": "profile", "what": "password" }),
            json!({ "kind": "profile", "what": "email" }),
            json!({ "kind": "screenshots", "what": "everything" }),
            json!({ "kind": "screenshots" }),
            json!({ "kind": "microphone", "reasons": [{ "resource": "mail", "reason": "Voicemail" }] }),
            json!({ "kind": "microphone", "reasons": [{ "resource": "again", "reason": "Twice" }] }),
            json!("microphone"),
        ];
        let wishes = valid(&list);
        let named: Vec<String> = wishes
            .iter()
            .map(|wish| {
                let what = wish.permission.what.as_deref().unwrap_or("-");
                format!("{} {what}", wish.permission.kind)
            })
            .collect();
        assert_eq!(
            named,
            [
                "microphone -",
                "screenshots -",
                "profile email",
                "site https://a.example.com",
                "site https://b.example.com",
            ]
        );
        assert_eq!(
            wishes[0].reasons[0].resource, "mail",
            "the first one counts"
        );
    }

    #[test]
    fn the_servers_words_are_cut_and_cannot_change_how_they_read() {
        let reasons: Vec<Value> = (0..6)
            .map(|n| json!({ "resource": format!("r{n}"), "reason": "a\u{202e}b\n\n  c\u{2066}\u{7}" }))
            .collect();
        let list = [
            json!({ "kind": "screen", "reasons": reasons, "more": 3 }),
            json!({ "kind": "microphone", "reasons": [
                { "resource": "x".repeat(200), "reason": "y".repeat(200) },
                { "resource": "\u{202e}", "reason": "nobody's" },
            ] }),
        ];
        let wishes = valid(&list);
        assert_eq!(wishes[1].reasons[0].reason, "ab c");
        assert_eq!((wishes[1].reasons.len(), wishes[1].more), (4, 5));
        assert_eq!(wishes[0].reasons.len(), 1);
        assert_eq!(wishes[0].reasons[0].resource.len(), LONGEST_RESOURCE);
        assert_eq!(wishes[0].reasons[0].reason.len(), LONGEST_REASON);
    }

    fn site(n: usize) -> Value {
        json!({ "kind": "site", "what": format!("https://s{n:03}.example.com") })
    }

    #[test]
    fn more_than_the_most_are_never_asked() {
        let list: Vec<Value> = (0..MOST + 1).map(site).collect();
        assert_eq!(valid(&list).len(), MOST);
    }

    #[test]
    fn a_server_that_wants_nothing_is_asked_no_more() {
        let wishes = read(&json!({ "count": 0, "mark": "m" }), |_| panic!("asked"));
        assert!(wishes.is_empty());
    }

    #[test]
    fn the_pages_are_read_to_the_end_and_anew_when_the_list_changes() {
        let mut asked = Vec::new();
        let wishes = read(&json!({ "count": 3, "mark": "a" }), |at| {
            asked.push(at);
            // The list changes after the first page.
            let mark = if asked.len() == 1 { "a" } else { "b" };
            let next = (at < 2).then_some(at + 1);
            Ok(json!({ "mark": mark, "wishes": [site(at)], "next": next }))
        });
        assert_eq!(asked, [0, 1, 0, 1, 2]);
        assert_eq!(wishes.len(), 3);
    }

    #[test]
    fn a_list_that_never_stands_still_or_never_ends_is_no_trap() {
        let mut asked = 0;
        let restless = read(&json!({ "count": 9 }), |at| {
            asked += 1;
            Ok(json!({ "mark": asked.to_string(), "wishes": [site(at)], "next": at + 1 }))
        });
        assert!(restless.is_empty());
        assert_eq!(asked, TRIES * 2);
        let endless = read(&json!({ "count": 9 }), |at| {
            Ok(json!({ "mark": "m", "wishes": [site(at)], "next": at + 1 }))
        });
        assert_eq!(endless.len(), MOST);
        let circling = read(&json!({ "count": 9 }), |at| {
            Ok(json!({ "mark": "m", "wishes": [site(at)], "next": 0 }))
        });
        assert_eq!(circling.len(), 1);
    }

    #[test]
    fn what_came_before_the_line_broke_is_asked_for() {
        let wishes = read(&json!({ "count": 9 }), |at| match at {
            0 => Ok(json!({ "mark": "m", "wishes": [site(0)], "next": 1 })),
            _ => Err("gone".into()),
        });
        assert_eq!(wishes.len(), 1);
    }
}
