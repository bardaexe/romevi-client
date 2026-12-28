// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The portal's signed list of blocked mods on this PC: read anew before each join to a server with mods
//! and while the game plays there, and kept on disk as it was signed, so that what is blocked stays
//! blocked while the portal cannot be reached. What the list means is in [`super::blocked`].

use std::path::Path;
use std::sync::Mutex;

use super::blocked::{Asked, Blocked};
use super::listing::Row;
use crate::core::brand::{portal_url, RELEASE_KEYS};
use crate::net::http::Http;
use crate::net::release_manifest::signed;
use crate::online::client::read_up_to;

/// The list's request.
pub(crate) const BLOCKED_HTTP: Http = Http::total(10).connect(5).redirects(0).proxy_from_env();
const PATH: &str = "/api/v1/mods/blocked";
/// The signed text's `typ`.
const TYPE: &str = "romevi-mod-blocklist+jws";
/// The file beside the settings that keeps it.
const FILE: &str = "mod-blocklist.jws";
/// The largest list read, in bytes.
const MAX_LIST: u64 = 1024 * 1024;

static NOW: Mutex<Option<Blocked>> = Mutex::new(None);

/// What the signed `text` says at `now`; none for anything that is not a list of ours.
fn open(text: &str, keys: &[&str], now: u64) -> Option<Blocked> {
    let payload = signed(text, TYPE, keys).ok()?;
    Blocked::read(&payload, now)
}

/// The list kept at `path`, its signature checked again.
fn read(path: &Path, keys: &[&str], now: u64) -> Option<Blocked> {
    open(&std::fs::read_to_string(path).ok()?, keys, now)
}

/// The newer of `kept` and what `answer` holds, which is then kept at `path`.
fn newest(
    kept: Option<Blocked>,
    answer: Option<String>,
    path: &Path,
    keys: &[&str],
    now: u64,
) -> Option<Blocked> {
    let text = answer.unwrap_or_default();
    match open(&text, keys, now) {
        Some(list) if list.replaces(kept.as_ref()) => {
            super::write_whole(path, text.as_bytes());
            Some(list)
        }
        _ => kept,
    }
}

fn ask() -> Option<String> {
    let answer = BLOCKED_HTTP
        .agent()
        .get(&format!("{}{PATH}", portal_url()))
        .call()
        .ok()?;
    if answer.status() != 200 {
        return None;
    }
    String::from_utf8(read_up_to(answer, MAX_LIST).ok()?).ok()
}

/// The list as last read, without asking for it anew.
pub(super) fn kept_now() -> Blocked {
    let held = NOW.lock().unwrap_or_else(|e| e.into_inner());
    held.clone().unwrap_or_default()
}

/// The list as it is now: asked for anew, else the one kept. An empty one, too old for programs, when
/// there is neither.
pub(super) fn refresh() -> Blocked {
    let answer = ask();
    let path = crate::core::dirs::settings_folder().join(FILE);
    let now = super::now();
    let mut held = NOW.lock().unwrap_or_else(|e| e.into_inner());
    let kept = held.take().or_else(|| read(&path, RELEASE_KEYS, now));
    *held = newest(kept, answer, &path, RELEASE_KEYS, now);
    held.clone().unwrap_or_default()
}

/// Why `row` is blocked, if it is. `hashes`: its package and what is known of the files in it.
pub(super) fn blocks(list: &Blocked, row: &Row, hashes: &[String]) -> Option<String> {
    let asked = Asked {
        hashes,
        source: &row.source,
        creator: &row.creator,
        addresses: &[&row.page, &row.url],
    };
    let why = list.why(&asked)?;
    Some(msg!(
        "The mod {name} is blocked on every server: {why}",
        name = row.name
    ))
}

/// Why `row` may not be used at `now`: it is blocked, or it is a program and the list is too old to say.
pub(super) fn refuses(list: &Blocked, row: &Row, hashes: &[String], now: u64) -> Option<String> {
    let too_old = || {
        (row.program && !list.recent(now))
            .then(|| msg_str!("The list of blocked mods cannot be read right now.").to_owned())
    };
    blocks(list, row, hashes).or_else(too_old)
}

#[cfg(test)]
mod tests {
    use super::super::listing::testing::a_mod;
    use super::*;
    use crate::net::release_manifest::testing::TestKey;
    use serde_json::json;

    const NOW: u64 = 1_800_000_000;
    const DAY: u64 = 24 * 60 * 60;

    #[test]
    fn only_our_signed_list_counts_and_an_older_one_never_comes_back() {
        let (key, other) = (TestKey::new(), TestKey::new());
        let public = key.public();
        let path = super::super::testing::folder("blocked").join(FILE);
        let list = |serial: u64| json!({ "format": 1, "serial": serial, "issued": NOW });
        let step = |kept, answer: Option<String>| newest(kept, answer, &path, &[&public], NOW);
        assert_eq!(step(None, None), None);
        let two = step(None, Some(key.sign_as(TYPE, &list(2)))).unwrap();
        assert_eq!(two.serial, 2);
        for bad in [
            other.sign_as(TYPE, &list(3)),
            key.sign_as("romevi-release-manifest+jws", &list(3)),
            key.sign_as(TYPE, &list(1)),
            key.sign_as(
                TYPE,
                &json!({ "format": 1, "serial": 3, "issued": NOW + DAY }),
            ),
            "<html>".to_owned(),
        ] {
            assert_eq!(step(Some(two.clone()), Some(bad)), Some(two.clone()));
        }
        // Not reachable: what was kept on the disk goes on, its signature checked again.
        assert_eq!(read(&path, &[&public], NOW), Some(two));
        assert_eq!(read(&path, &[&other.public()], NOW), None);
    }

    #[test]
    fn a_blocked_mod_is_refused_and_programs_need_a_list_of_today() {
        let files = a_mod("benches", false, b"one");
        let program = a_mod("menu", true, b"menu");
        let list: Blocked =
            serde_json::from_value(json!({ "format": 1, "serial": 1, "issued": NOW,
            "mods": [{ "sha256": files.sha256, "why": "Harmful" }] }))
            .unwrap();
        let refused = |row: &Row, at| refuses(&list, row, std::slice::from_ref(&row.sha256), at);
        assert!(refused(&files, NOW).unwrap().contains("Harmful"));
        assert_eq!(refused(&program, NOW + DAY), None);
        assert!(refused(&program, NOW + DAY + 1).is_some());
        assert_eq!(refused(&a_mod("lamps", false, b"x"), NOW + 9 * DAY), None);
        assert!(
            refuses(&Blocked::default(), &program, &[], NOW).is_some(),
            "never read a list"
        );
        // A blocked file inside a package that is not.
        assert!(refuses(&list, &program, std::slice::from_ref(&files.sha256), NOW).is_some());
    }
}
