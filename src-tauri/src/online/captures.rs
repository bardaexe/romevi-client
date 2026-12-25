// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The player's answers about a server taking captures of them: screenshots, recordings of their
//! microphone and recordings of their screen. For each server, the kinds allowed, the kinds
//! refused, and the refused kinds the game is not to ask about again.
//!
//! The game asks the player, on a prompt of its own, the first time a server's resource wants a
//! kind, and sends the answer on its pipe (`capture-answer`, one kind at a time, join.rs); it asks
//! every few seconds what is decided (`capture-consent`, answered `{server, allowed, refused,
//! never_ask}`) and refuses, in the game, every capture of a kind not allowed. "Only this time"
//! is the game's own and never comes here. The answers are kept in `capture-consent.json` beside
//! the settings, on the player's PC only: no server and no portal is told them. Settings › General
//! › Privacy lists them, and **Forget** takes one back ([`forget`]); a game playing now hears it
//! at its next ask and ends a recording of that kind.
//!
//! A server is known as the sites' answers know it ([`super::sites::key`]).

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The file beside the settings that keeps the answers.
const FILE: &str = "capture-consent.json";
/// The most servers kept; a new one past it is not kept (the game asks again next time).
const MAX_SERVERS: usize = 256;
/// The longest server name kept.
const MAX_NAME: usize = 100;
/// The kinds of capture a server may ask for, as the game names them.
const KINDS: [&str; 3] = ["screenshots", "microphone", "screen"];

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
    /// Refused kinds the game does not ask about again (a part of `refused`).
    #[serde(default)]
    pub(crate) never_ask: BTreeSet<String>,
}

/// One server's answers, for Settings › Privacy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct ServerCapturesView {
    /// The key [`forget`] takes.
    pub(crate) server: String,
    pub(crate) name: String,
    pub(crate) allowed: Vec<String>,
    pub(crate) refused: Vec<String>,
    pub(crate) never_ask: Vec<String>,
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
        let _ = std::fs::rename(&temporary, path);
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
fn kind_of(kind: &str) -> Option<&'static str> {
    KINDS.into_iter().find(|known| *known == kind)
}

/// What the game gets for `capture-consent`: the server's name and its kinds allowed, refused and
/// not to be asked about again.
pub(crate) fn answers(key: &str) -> Value {
    let name = super::sites::name_of(key).unwrap_or_else(|| key.to_owned());
    with(|servers| {
        let kept = servers.get(key).cloned().unwrap_or_default();
        let answer = json!({ "server": name, "allowed": kept.allowed, "refused": kept.refused,
            "never_ask": kept.never_ask });
        (answer, false)
    })
}

/// The player's answer about `kind` for server `key`, given in the game. `never_ask` counts only
/// with a refusal.
pub(crate) fn answer(key: &str, kind: &str, allow: bool, never_ask: bool) -> Result<(), String> {
    let kind =
        kind_of(kind).ok_or_else(|| msg_str!("That is not a kind of capture.").to_owned())?;
    let name = super::sites::name_of(key);
    with(|servers| {
        let done = record(servers, key, name.as_deref(), kind, allow, never_ask);
        let changed = done.is_ok();
        (done, changed)
    })
}

/// Keeps `allow` for `kind` of server `key`, named `name` when the launcher knows it.
fn record(
    servers: &mut BTreeMap<String, ServerCaptures>,
    key: &str,
    name: Option<&str>,
    kind: &str,
    allow: bool,
    never_ask: bool,
) -> Result<(), String> {
    if !servers.contains_key(key) && servers.len() >= MAX_SERVERS {
        return Err(msg_str!("Too many servers' answers are kept.").to_owned());
    }
    let captures = servers.entry(key.to_owned()).or_default();
    if let Some(name) = name.filter(|name| !name.is_empty()) {
        captures.name = name.chars().take(MAX_NAME).collect();
    }
    captures.allowed.remove(kind);
    captures.refused.remove(kind);
    captures.never_ask.remove(kind);
    if allow {
        captures.allowed.insert(kind.to_owned());
    } else {
        captures.refused.insert(kind.to_owned());
        if never_ask {
            captures.never_ask.insert(kind.to_owned());
        }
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
    captures.never_ask.remove(kind);
    if captures.allowed.is_empty() && captures.refused.is_empty() {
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
                never_ask: captures.never_ask.iter().cloned().collect(),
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
        assert_eq!(kind_of("Screen"), None);
        assert!(answer("srv", "camera", true, false).is_err());
    }

    #[test]
    fn an_answer_replaces_the_last_one_and_never_ask_only_comes_with_a_refusal() {
        let mut servers = BTreeMap::new();
        record(&mut servers, "srv", Some("Leaf City"), "screen", true, true).unwrap();
        assert_eq!(servers["srv"].name, "Leaf City");
        assert!(servers["srv"].allowed.contains("screen"));
        assert!(
            servers["srv"].never_ask.is_empty(),
            "an allowed kind is never 'never ask'"
        );
        record(&mut servers, "srv", None, "screen", false, true).unwrap();
        assert!(servers["srv"].allowed.is_empty());
        assert!(servers["srv"].refused.contains("screen"));
        assert!(servers["srv"].never_ask.contains("screen"));
        assert_eq!(servers["srv"].name, "Leaf City");
        record(&mut servers, "srv", None, "screen", true, false).unwrap();
        assert!(servers["srv"].refused.is_empty());
        assert!(servers["srv"].never_ask.is_empty());
    }

    #[test]
    fn a_forget_takes_one_kind_or_every_kind_back() {
        let mut servers = BTreeMap::new();
        record(&mut servers, "srv", None, "screenshots", true, false).unwrap();
        record(&mut servers, "srv", None, "microphone", false, true).unwrap();
        assert!(remove(&mut servers, "srv", Some("microphone")));
        assert!(servers["srv"].never_ask.is_empty());
        assert!(servers["srv"].allowed.contains("screenshots"));
        assert!(remove(&mut servers, "srv", Some("screenshots")));
        assert!(servers.is_empty(), "a server with no answers left goes");
        record(&mut servers, "srv", None, "screen", true, false).unwrap();
        assert!(remove(&mut servers, "srv", None));
        assert!(!remove(&mut servers, "srv", None));
    }

    #[test]
    fn the_servers_kept_are_bounded() {
        let mut servers = BTreeMap::new();
        for n in 0..MAX_SERVERS {
            record(
                &mut servers,
                &format!("srv{n}"),
                None,
                "screen",
                true,
                false,
            )
            .unwrap();
        }
        assert!(record(&mut servers, "new", None, "screen", true, false).is_err());
        // A server already kept may still change.
        record(&mut servers, "srv0", None, "screen", false, false).unwrap();
    }

    #[test]
    fn answers_are_kept_on_disk() {
        let folder =
            std::env::temp_dir().join(format!("romevi-capture-consent-{}", std::process::id()));
        let path = folder.join(FILE);
        let mut servers = BTreeMap::new();
        record(
            &mut servers,
            "srv",
            Some("Leaf City"),
            "microphone",
            false,
            true,
        )
        .unwrap();
        write(&path, &servers);
        assert_eq!(read(&path), servers);
        // A file that is not ours reads as no answers.
        std::fs::write(&path, "not json").unwrap();
        assert!(read(&path).is_empty());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
