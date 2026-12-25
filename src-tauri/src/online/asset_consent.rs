// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The player's standing answers about a server's streamed assets, and what a join does with
//! them.
//!
//! Before a join downloads a server's files the player is told their size and confirms
//! ([`super::asset_prompt`]). With "Allow for this server" the answer is kept
//! here, in `asset-consent.json` beside the settings, on the player's PC only: no server, page or
//! portal is told it or can give it. A yes is kept with the size it was given for: while the
//! server's files in all are not larger, later joins download without asking; when they grow,
//! the player is asked again. A no keeps the game from taking the server's files at all
//! (`ROMEVI_ASSETS=never`) until it is forgotten. Settings › General › Privacy lists the answers,
//! and **Forget** takes one back ([`forget`]).
//!
//! A server is known as its pages' sites are ([`super::sites::key`]): its portal id, or its
//! address when it has none.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::assets::Choice;

/// The file beside the settings that keeps the answers.
const FILE: &str = "asset-consent.json";
/// The most servers kept; a new one past it is not kept (the player is asked again next time).
const MAX_SERVERS: usize = 256;
/// The longest server name kept, in characters.
const MAX_NAME: usize = 100;

/// One server's answer as it is kept.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Kept {
    /// The server's name, as the launcher knew it when the player answered.
    #[serde(default)]
    pub(crate) name: String,
    /// Download (true) or join without them (false).
    #[serde(default)]
    pub(crate) allow: bool,
    /// For a yes: the server's files in all, in bytes, when the player said it.
    #[serde(default)]
    pub(crate) approved_bytes: u64,
}

/// What a join needs of a kept answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Remembered {
    pub(crate) allow: bool,
    pub(crate) approved_bytes: u64,
}

/// One server's answer, for Settings › Privacy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct KeptView {
    /// The key [`forget`] takes.
    pub(crate) server: String,
    pub(crate) name: String,
    pub(crate) allow: bool,
    pub(crate) approved_bytes: u64,
}

/// What a server's files need before a join, as far as the launcher looked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Survey {
    /// Files this PC lacks.
    pub(crate) files: usize,
    /// Their bytes.
    pub(crate) missing: u64,
    /// The bytes of every file the server streams.
    pub(crate) total: u64,
}

/// What a join does with a server's files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    Download,
    /// The game starts without them (`ROMEVI_ASSETS=never`).
    Without,
    /// The player is asked first.
    Ask,
}

/// What a join does: by the player's choice, their kept answer for the server, and a yes given
/// on this join for the sizes `approved_now` (a second join after the prompt). A yes holds for no
/// more than it was given for: not when the server has other files by now that weigh more.
pub(crate) fn decide(
    choice: Choice,
    remembered: Option<Remembered>,
    approved_now: Option<&Survey>,
    survey: &Survey,
) -> Decision {
    let allows = |bytes: u64| bytes >= survey.total;
    let covers = |yes: &Survey| allows(yes.total) && yes.missing >= survey.missing;
    match choice {
        Choice::Never => Decision::Without,
        Choice::Always => Decision::Download,
        // A no holds for files already here too: the game takes none of the server's.
        Choice::Ask if remembered.is_some_and(|kept| !kept.allow) => Decision::Without,
        Choice::Ask if survey.missing == 0 => Decision::Download,
        Choice::Ask if approved_now.is_some_and(covers) => Decision::Download,
        Choice::Ask if remembered.is_some_and(|kept| allows(kept.approved_bytes)) => {
            Decision::Download
        }
        Choice::Ask => Decision::Ask,
    }
}

static STORE: Mutex<Option<BTreeMap<String, Kept>>> = Mutex::new(None);

fn file() -> PathBuf {
    crate::core::dirs::settings_folder().join(FILE)
}

/// The answers in `path`; none for a file that is missing or not ours.
fn read(path: &Path) -> BTreeMap<String, Kept> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Writes the answers (a new file, then a rename).
fn write(path: &Path, servers: &BTreeMap<String, Kept>) {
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

fn with<T>(work: impl FnOnce(&mut BTreeMap<String, Kept>) -> (T, bool)) -> T {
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

/// The answer kept for server `key`, if any.
pub(crate) fn remembered(key: &str) -> Option<Remembered> {
    with(|servers| {
        let kept = servers.get(key).map(|kept| Remembered {
            allow: kept.allow,
            approved_bytes: kept.approved_bytes,
        });
        (kept, false)
    })
}

/// "Allow for this server": keeps `allow` for server `key` named `name`, a yes for
/// `total` bytes.
pub(crate) fn remember(key: &str, name: &str, allow: bool, total: u64) {
    with(|servers| ((), record(servers, key, name, allow, total)));
}

/// Keeps the answer; whether it was kept (not past [`MAX_SERVERS`]).
fn record(
    servers: &mut BTreeMap<String, Kept>,
    key: &str,
    name: &str,
    allow: bool,
    total: u64,
) -> bool {
    if key.is_empty() || (!servers.contains_key(key) && servers.len() >= MAX_SERVERS) {
        return false;
    }
    let kept = Kept {
        name: name
            .chars()
            .filter(|c| !c.is_control())
            .take(MAX_NAME)
            .collect(),
        allow,
        approved_bytes: if allow { total } else { 0 },
    };
    servers.insert(key.to_owned(), kept);
    true
}

/// Settings › Privacy's **Forget**: the answer for server `key` goes, and the next join asks.
pub(crate) fn forget(key: &str) {
    with(|servers| ((), servers.remove(key).is_some()));
}

/// Every server's answer, for Settings › Privacy.
pub(crate) fn list() -> Vec<KeptView> {
    with(|servers| (views(servers), false))
}

fn views(servers: &BTreeMap<String, Kept>) -> Vec<KeptView> {
    servers
        .iter()
        .map(|(server, kept)| KeptView {
            server: server.clone(),
            name: if kept.name.is_empty() {
                server.clone()
            } else {
                kept.name.clone()
            },
            allow: kept.allow,
            approved_bytes: kept.approved_bytes,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A survey of `missing` bytes lacking out of `total`.
    fn survey(missing: u64, total: u64) -> Survey {
        Survey {
            files: usize::from(missing > 0),
            missing,
            total,
        }
    }

    fn kept(allow: bool, approved_bytes: u64) -> Option<Remembered> {
        Some(Remembered {
            allow,
            approved_bytes,
        })
    }

    #[test]
    fn ask_asks_only_when_files_are_missing_and_nothing_answers_for_them() {
        let lacking = survey(400, 1000);
        assert_eq!(decide(Choice::Ask, None, None, &lacking), Decision::Ask);
        assert_eq!(
            decide(Choice::Ask, None, None, &survey(0, 1000)),
            Decision::Download,
            "everything is here: nothing to ask"
        );
        assert_eq!(
            decide(Choice::Ask, None, Some(&lacking), &lacking),
            Decision::Download,
            "a yes on this join"
        );
        assert_eq!(
            decide(Choice::Ask, None, Some(&lacking), &survey(1000, 1000)),
            Decision::Ask,
            "as many bytes in all, but more to download than the player was told"
        );
    }

    #[test]
    fn a_kept_yes_holds_until_the_files_grow_past_it() {
        let lacking = survey(400, 1000);
        assert_eq!(
            decide(Choice::Ask, kept(true, 1000), None, &lacking),
            Decision::Download
        );
        assert_eq!(
            decide(Choice::Ask, kept(true, 999), None, &lacking),
            Decision::Ask,
            "the server's files grew"
        );
        assert_eq!(
            decide(Choice::Ask, None, Some(&survey(400, 999)), &lacking),
            Decision::Ask,
            "they grew between the two joins"
        );
    }

    #[test]
    fn a_kept_no_starts_the_game_without_them_even_with_nothing_missing() {
        assert_eq!(
            decide(Choice::Ask, kept(false, 0), None, &survey(400, 1000)),
            Decision::Without
        );
        assert_eq!(
            decide(Choice::Ask, kept(false, 0), None, &survey(0, 1000)),
            Decision::Without
        );
    }

    #[test]
    fn always_and_never_are_the_players_own_standing_choices() {
        let lacking = survey(400, 1000);
        assert_eq!(
            decide(Choice::Always, kept(false, 0), None, &lacking),
            Decision::Download
        );
        assert_eq!(
            decide(Choice::Never, kept(true, 1000), None, &lacking),
            Decision::Without
        );
    }

    #[test]
    fn an_answer_is_kept_bounded_and_forgotten() {
        let mut servers = BTreeMap::new();
        assert!(record(&mut servers, "srv", "Leaf\u{7} City", true, 2048));
        assert_eq!(
            servers["srv"],
            Kept {
                name: "Leaf City".into(),
                allow: true,
                approved_bytes: 2048
            }
        );
        // A no keeps no size.
        assert!(record(&mut servers, "srv", "Leaf City", false, 4096));
        assert_eq!(servers["srv"].approved_bytes, 0);
        assert!(!record(&mut servers, "", "Nameless", true, 1));
        for n in 1..MAX_SERVERS {
            assert!(record(&mut servers, &format!("srv{n}"), "", true, 1));
        }
        assert!(!record(&mut servers, "one-more", "", true, 1));
        assert!(
            record(&mut servers, "srv", "Leaf City", true, 1),
            "a kept one may change"
        );
        let listed = views(&servers);
        assert_eq!(listed.len(), MAX_SERVERS);
        assert_eq!(
            listed.iter().find(|v| v.server == "srv1").unwrap().name,
            "srv1"
        );
        assert!(servers.remove("srv").is_some());
        assert!(!servers.contains_key("srv"));
    }

    #[test]
    fn answers_are_kept_on_disk_and_a_broken_file_reads_as_none() {
        let folder =
            std::env::temp_dir().join(format!("romevi-asset-consent-{}", std::process::id()));
        let path = folder.join(FILE);
        let mut servers = BTreeMap::new();
        record(&mut servers, "srv", "Leaf City", true, 2048);
        write(&path, &servers);
        assert_eq!(read(&path), servers);
        std::fs::write(&path, "not json").unwrap();
        assert!(read(&path).is_empty());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
