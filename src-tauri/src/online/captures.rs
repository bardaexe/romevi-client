// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The player's answers about a server recording their microphone or their game's picture, taking
//! screenshots, and sending files while they play: for each server, the kinds allowed and the kinds
//! refused. They are given before a join ([`super::permissions`]) and kept in `capture-consent.json` beside
//! the settings, on the player's PC only: no server and no portal is told them by the launcher.
//!
//! Nothing in the game shows a screenshot, so the game says when it took one (`capture-taken`), and
//! Settings tells the last time for each server ([`took_screenshot`]). The recordings that run are in
//! [`super::running_captures`].
//!
//! A server is known as the sites' answers know it ([`super::sites::key`]).

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::permissions::{LATE_FILES, MICROPHONE, SCREEN, SCREENSHOTS};

/// The file beside the settings that keeps the answers.
const FILE: &str = "capture-consent.json";
/// The most servers kept; a new one past it is not kept (the game asks again next time).
const MAX_SERVERS: usize = 256;
/// The longest server name kept.
const MAX_NAME: usize = 100;
/// The kinds of capture a server may ask for, as the game names them.
const KINDS: [&str; 4] = [SCREENSHOTS, MICROPHONE, SCREEN, LATE_FILES];

/// One server's answers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ServerCaptures {
    /// The server's name, as the launcher knew it when the player last answered.
    #[serde(default)]
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) allowed: BTreeSet<String>,
    #[serde(default)]
    pub(crate) refused: BTreeSet<String>,
    /// When it last took a screenshot, in Unix seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) last_screenshot: Option<u64>,
}

/// One server's answers, for Settings › Privacy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct ServerCapturesView {
    /// The key [`forget`] takes.
    pub(crate) server: String,
    pub(crate) name: String,
    pub(crate) allowed: Vec<String>,
    pub(crate) refused: Vec<String>,
    /// When it last took a screenshot, in Unix seconds.
    pub(crate) last_screenshot: Option<u64>,
}

/// The answers, read from the file on first use.
static STORE: Mutex<Option<BTreeMap<String, ServerCaptures>>> = Mutex::new(None);

fn file() -> PathBuf {
    crate::core::dirs::settings_folder().join(FILE)
}

fn read(path: &Path) -> BTreeMap<String, ServerCaptures> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Writes the answers (a new file, then a rename).
fn write(path: &Path, servers: &BTreeMap<String, ServerCaptures>) {
    let Ok(json) = serde_json::to_string_pretty(servers) else {
        return;
    };
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    let temporary = path.with_extension("json.tmp");
    if std::fs::write(&temporary, json).is_ok() {
        let _ = crate::platform::rename_when_free(&temporary, path);
    }
}

fn with<T>(work: impl FnOnce(&mut BTreeMap<String, ServerCaptures>) -> (T, bool)) -> T {
    let mut store = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let path = file();
    let mut servers = store.take().unwrap_or_else(|| read(&path));
    let (result, changed) = work(&mut servers);
    if changed {
        write(&path, &servers);
    }
    *store = Some(servers);
    result
}

/// A kind as the game sends it, if it is one of ours.
pub(crate) fn kind_of(kind: &str) -> Option<&'static str> {
    KINDS.into_iter().find(|known| *known == kind)
}

/// The kept answer about `kind` for server `key`.
pub(super) fn kept(key: &str, kind: &str) -> Option<bool> {
    let (allowed, refused) = kept_all(key);
    let among = |kinds: &[String]| kinds.iter().any(|kept| kept == kind);
    among(&allowed)
        .then_some(true)
        .or(among(&refused).then_some(false))
}

/// The kinds allowed and refused for server `key`.
pub(super) fn kept_all(key: &str) -> (Vec<String>, Vec<String>) {
    with(|servers| {
        let kept = servers.get(key).cloned().unwrap_or_default();
        let list = |kinds: BTreeSet<String>| kinds.into_iter().collect();
        ((list(kept.allowed), list(kept.refused)), false)
    })
}

/// The player's answer about `kind` for server `key`.
pub(crate) fn answer(key: &str, kind: &str, allow: bool) -> Result<(), String> {
    let kind =
        kind_of(kind).ok_or_else(|| msg_str!("That is not a kind of capture.").to_owned())?;
    let name = super::sites::name_of(key);
    with(|servers| {
        let done = record(servers, key, name.as_deref(), kind, allow);
        let changed = done.is_ok();
        (done, changed)
    })
}

/// The longest ago a screenshot is told of, in seconds: a day. A game tells it within seconds, or once the
/// launcher answers again.
const MOST_AGO: u64 = 24 * 60 * 60;

/// Server `key` took a screenshot of the player's game `ago` seconds ago, however the player allowed it.
pub(crate) fn took_screenshot(key: &str, ago: u64) {
    let name = super::sites::name_of(key);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let at = now.saturating_sub(ago.min(MOST_AGO));
    with(|servers| ((), taken(servers, key, name.as_deref(), at)));
    super::to_front::tell_window();
}

/// Keeps that server `key` took a screenshot at `at`, if that is its last one: whether something changed.
fn taken(
    servers: &mut BTreeMap<String, ServerCaptures>,
    key: &str,
    name: Option<&str>,
    at: u64,
) -> bool {
    let Some(captures) = entry(servers, key, name) else {
        return false;
    };
    let last = captures.last_screenshot.max(Some(at));
    std::mem::replace(&mut captures.last_screenshot, last) != last
}

/// What is kept of server `key`, named `name` when the launcher knows it; none when it is new and
/// too many are kept.
fn entry<'a>(
    servers: &'a mut BTreeMap<String, ServerCaptures>,
    key: &str,
    name: Option<&str>,
) -> Option<&'a mut ServerCaptures> {
    if !servers.contains_key(key) && servers.len() >= MAX_SERVERS {
        return None;
    }
    let captures = servers.entry(key.to_owned()).or_default();
    if let Some(name) = name.filter(|name| !name.is_empty()) {
        captures.name = name.chars().take(MAX_NAME).collect();
    }
    Some(captures)
}

/// Keeps `allow` for `kind` of server `key`, named `name` when the launcher knows it.
fn record(
    servers: &mut BTreeMap<String, ServerCaptures>,
    key: &str,
    name: Option<&str>,
    kind: &str,
    allow: bool,
) -> Result<(), String> {
    let captures = entry(servers, key, name)
        .ok_or_else(|| msg_str!("Too many servers' answers are kept.").to_owned())?;
    captures.allowed.remove(kind);
    captures.refused.remove(kind);
    if allow {
        captures.allowed.insert(kind.to_owned());
    } else {
        captures.refused.insert(kind.to_owned());
    }
    Ok(())
}

/// Settings › Privacy's **Forget**: the answer about `kind` for server `key` goes (the game asks
/// again); with no kind, every answer for that server.
pub(crate) fn forget(key: &str, kind: Option<&str>) {
    with(|servers| ((), remove(servers, key, kind)));
}

/// Takes the answer about `kind` of server `key` away (all of them with none): whether one went.
fn remove(servers: &mut BTreeMap<String, ServerCaptures>, key: &str, kind: Option<&str>) -> bool {
    let Some(kind) = kind else {
        return servers.remove(key).is_some();
    };
    let Some(captures) = servers.get_mut(key) else {
        return false;
    };
    let gone = captures.allowed.remove(kind) | captures.refused.remove(kind);
    let nothing = captures.allowed.is_empty() && captures.refused.is_empty();
    if nothing && captures.last_screenshot.is_none() {
        servers.remove(key);
    }
    gone
}

/// Every server's answers, for Settings › Privacy.
pub(crate) fn list() -> Vec<ServerCapturesView> {
    with(|servers| {
        let views = servers
            .iter()
            .map(|(server, captures)| ServerCapturesView {
                server: server.clone(),
                name: if captures.name.is_empty() {
                    server.clone()
                } else {
                    captures.name.clone()
                },
                allowed: captures.allowed.iter().cloned().collect(),
                refused: captures.refused.iter().cloned().collect(),
                last_screenshot: captures.last_screenshot,
            })
            .collect();
        (views, false)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_kinds_are_taken() {
        assert_eq!(kind_of("screenshots"), Some("screenshots"));
        assert_eq!(kind_of("microphone"), Some("microphone"));
        assert_eq!(kind_of("screen"), Some("screen"));
        assert_eq!(kind_of("camera"), None);
        assert_eq!(kind_of("Screenshots"), None);
        assert!(answer("srv", "camera", true).is_err());
    }

    #[test]
    fn an_answer_replaces_the_last_one() {
        let mut servers = BTreeMap::new();
        record(&mut servers, "srv", Some("Leaf City"), SCREENSHOTS, true).unwrap();
        assert_eq!(servers["srv"].name, "Leaf City");
        assert!(servers["srv"].allowed.contains(SCREENSHOTS));
        record(&mut servers, "srv", None, SCREENSHOTS, false).unwrap();
        assert!(servers["srv"].allowed.is_empty());
        assert!(servers["srv"].refused.contains(SCREENSHOTS));
        assert_eq!(servers["srv"].name, "Leaf City");
    }

    #[test]
    fn a_forget_takes_one_answer_or_all_back() {
        let mut servers = BTreeMap::new();
        record(&mut servers, "srv", None, SCREENSHOTS, false).unwrap();
        record(&mut servers, "srv", None, MICROPHONE, true).unwrap();
        assert!(!remove(&mut servers, "srv", Some("camera")));
        assert!(remove(&mut servers, "srv", Some(SCREENSHOTS)));
        assert!(
            servers["srv"].allowed.contains(MICROPHONE),
            "the other stays"
        );
        assert!(remove(&mut servers, "srv", Some(MICROPHONE)));
        assert!(servers.is_empty(), "a server with no answers left goes");
        record(&mut servers, "srv", None, SCREENSHOTS, true).unwrap();
        assert!(remove(&mut servers, "srv", None));
        assert!(!remove(&mut servers, "srv", None));
    }

    #[test]
    fn the_last_screenshot_is_kept_until_the_whole_server_is_forgotten() {
        let mut servers = BTreeMap::new();
        assert!(taken(&mut servers, "srv", Some("Leaf City"), 100));
        assert!(taken(&mut servers, "srv", None, 200));
        // One told late, or once more, does not set it back.
        assert!(!taken(&mut servers, "srv", None, 150));
        assert!(!taken(&mut servers, "srv", None, 200));
        assert_eq!(servers["srv"].last_screenshot, Some(200));
        assert_eq!(servers["srv"].name, "Leaf City");
        record(&mut servers, "srv", None, SCREENSHOTS, true).unwrap();
        assert!(remove(&mut servers, "srv", Some(SCREENSHOTS)));
        assert_eq!(servers["srv"].last_screenshot, Some(200), "still told");
        assert!(remove(&mut servers, "srv", None));
        assert!(servers.is_empty());
    }

    #[test]
    fn the_servers_kept_are_bounded() {
        let mut servers = BTreeMap::new();
        for n in 0..MAX_SERVERS {
            record(&mut servers, &format!("srv{n}"), None, SCREENSHOTS, true).unwrap();
        }
        assert!(record(&mut servers, "new", None, SCREENSHOTS, true).is_err());
        // A server already kept may still change.
        record(&mut servers, "srv0", None, SCREENSHOTS, false).unwrap();
    }

    #[test]
    fn answers_are_kept_on_disk() {
        let folder =
            std::env::temp_dir().join(format!("romevi-capture-consent-{}", std::process::id()));
        let path = folder.join(FILE);
        let mut servers = BTreeMap::new();
        record(&mut servers, "srv", Some("Leaf City"), SCREENSHOTS, false).unwrap();
        write(&path, &servers);
        assert_eq!(read(&path), servers);
        // A file that is not ours reads as no answers.
        std::fs::write(&path, "not json").unwrap();
        assert!(read(&path).is_empty());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
