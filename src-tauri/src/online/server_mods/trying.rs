// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A game that ended right after it loaded a server's programs. Before it loads them it writes which into
//! `server-mods\trying.json`, and removes that once it ran for a while. One that is still there with no
//! game running names what may have ended it, and the player is asked before it is tried again.

use serde::Deserialize;
use std::path::Path;

use super::listing::Set;

const FILE: &str = "trying.json";

#[derive(Debug, Deserialize)]
struct Tried {
    name: String,
    sha256: String,
}

#[derive(Debug, Default, Deserialize)]
struct Trying {
    mods: Vec<Tried>,
}

/// What a game was loading as it ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Ended {
    /// Their names, for the question.
    pub names: String,
    /// The program that ended it, when it was the only one.
    pub alone: Option<String>,
}

/// What a game that ended was loading, when `set` has one of those programs.
pub(super) fn ended(home: &Path, set: &Set) -> Option<Ended> {
    let bytes = std::fs::read(home.join(FILE)).ok()?;
    let trying: Trying = serde_json::from_slice(&bytes).unwrap_or_default();
    let programs = set.programs();
    let again = trying
        .mods
        .iter()
        .any(|one| programs.contains(one.sha256.as_str()));
    let names: Vec<String> = trying
        .mods
        .iter()
        .map(|one| super::listing::clean(&one.name, MAX_NAME))
        .collect();
    again.then(|| Ended {
        names: names.join(", "),
        alone: match trying.mods.as_slice() {
            [one] => Some(one.sha256.clone()),
            _ => None,
        },
    })
}

/// The longest name shown, in characters.
const MAX_NAME: usize = 64;

/// The player tries again: the game loads nothing while the file is there.
pub(super) fn forget(home: &Path) {
    let _ = std::fs::remove_file(home.join(FILE));
}

#[cfg(test)]
mod tests {
    use super::super::listing::testing::{a_mod, a_set};
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_program_of_this_set_is_asked_about_and_a_yes_forgets_it() {
        let home = super::super::testing::folder("trying");
        let menu = a_mod("menu", true, b"menu");
        let (set, other) = (
            a_set(vec![menu.clone()]),
            a_set(vec![a_mod("lamp", true, b"lamp")]),
        );
        assert_eq!(ended(&home, &set), None);
        let tried = |mods: serde_json::Value| {
            let text = json!({ "server": "127.0.0.1:46060", "at": 1, "mods": mods });
            std::fs::write(home.join(FILE), text.to_string()).unwrap();
        };
        let one = json!({ "id": "menu", "name": "Menu\n", "version": "1", "sha256": menu.sha256 });
        tried(json!([one]));
        let found = ended(&home, &set).unwrap();
        assert_eq!(found.names, "Menu");
        assert_eq!(found.alone, Some(menu.sha256));
        assert_eq!(ended(&home, &other), None);
        let second = json!({ "name": "Lamp", "sha256": "0".repeat(64) });
        tried(json!([one, second]));
        assert_eq!(ended(&home, &set).unwrap().alone, None);
        forget(&home);
        assert_eq!(ended(&home, &set), None);
    }
}
