// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The player's yes to a server's mods, all of them together: kept per server in `mod-consent.json`
//! beside the settings, on this PC only. There is no yes to a part of them.
//!
//! A kept yes covers what the server has now when every mod is covered ([`uncovered`]): one of files by
//! its id, source and creator, in any version; a program only by its very hash. So a new version of
//! files comes by itself, and a program that is new or changed, or files that became a program, are asked
//! about again.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::listing::{Row, Set};

/// The file beside the settings that keeps the answers, and its form.
const FILE: &str = "mod-consent.json";
const FORMAT: u32 = 1;
/// The most servers kept; the one answered longest ago goes first.
const MAX_SERVERS: usize = 256;

/// One mod of a yes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Allowed {
    pub id: String,
    pub source: String,
    pub creator: String,
    pub program: bool,
    pub sha256: String,
}

/// One server's yes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Yes {
    /// The server's name as the launcher knew it.
    #[serde(default)]
    pub name: String,
    /// When, in Unix seconds.
    #[serde(default)]
    pub at: u64,
    #[serde(default)]
    pub mods: Vec<Allowed>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Kept {
    format: u32,
    servers: BTreeMap<String, Yes>,
}

/// Why a mod is asked about, for the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum News {
    /// The player never allowed it here.
    New,
    /// It is another one than the player allowed.
    Changed,
}

impl Allowed {
    fn of(row: &Row) -> Self {
        Self {
            id: row.id.clone(),
            source: row.source.clone(),
            creator: row.creator.clone(),
            program: row.program,
            sha256: row.sha256.clone(),
        }
    }

    fn covers(&self, row: &Row) -> bool {
        if row.program {
            return self.program && self.sha256 == row.sha256;
        }
        !self.program
            && self.id == row.id
            && self.source == row.source
            && self.creator == row.creator
    }
}

/// The mods of `set` that `yes` does not cover, by id, and why.
pub(super) fn uncovered(yes: Option<&Yes>, set: &Set) -> BTreeMap<String, News> {
    let allowed = yes.map_or(&[][..], |yes| &yes.mods);
    let asked = set
        .mods
        .iter()
        .filter(|row| !allowed.iter().any(|one| one.covers(row)));
    asked
        .map(|row| {
            let known = allowed.iter().any(|one| one.id == row.id);
            let news = if known { News::Changed } else { News::New };
            (row.id.clone(), news)
        })
        .collect()
}

static STORE: Mutex<Option<Kept>> = Mutex::new(None);

fn file() -> PathBuf {
    crate::core::dirs::settings_folder().join(FILE)
}

/// The answers in `path`; none for a file that is missing, broken or of another form.
fn read(path: &Path) -> Kept {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Kept>(&bytes).ok())
        .filter(|kept| kept.format == FORMAT)
        .unwrap_or(Kept {
            format: FORMAT,
            servers: BTreeMap::new(),
        })
}

fn with<T>(work: impl FnOnce(&mut Kept) -> (T, bool)) -> T {
    let mut store = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let path = file();
    let mut kept = store.take().unwrap_or_else(|| read(&path));
    let (result, changed) = work(&mut kept);
    if changed {
        super::write_whole(&path, &serde_json::to_vec_pretty(&kept).unwrap_or_default());
    }
    *store = Some(kept);
    result
}

/// The yes kept for server `key`.
pub(super) fn kept(key: &str) -> Option<Yes> {
    with(|kept| (kept.servers.get(key).cloned(), false))
}

/// Keeps the player's yes to `set` on server `key`, named `name`: the whole of it, in the place of what
/// was allowed before.
pub(super) fn keep(key: &str, name: &str, set: &Set) {
    with(|kept| ((), record(kept, key, name, set, super::now())));
}

fn record(kept: &mut Kept, key: &str, name: &str, set: &Set, at: u64) -> bool {
    if key.is_empty() {
        return false;
    }
    let yes = Yes {
        name: super::listing::clean(name, MAX_SERVER_NAME),
        at,
        mods: set.mods.iter().map(Allowed::of).collect(),
    };
    kept.servers.insert(key.to_owned(), yes);
    while kept.servers.len() > MAX_SERVERS {
        let others = kept.servers.iter().filter(|(other, _)| *other != key);
        let Some(oldest) = others.min_by_key(|(_, yes)| yes.at).map(|(k, _)| k.clone()) else {
            break;
        };
        kept.servers.remove(&oldest);
    }
    true
}

/// The longest server name kept, in characters.
const MAX_SERVER_NAME: usize = 100;

/// The yes for server `key` is taken back, all of it; whether there was one.
pub(super) fn forget(key: &str) -> bool {
    with(|kept| {
        let gone = kept.servers.remove(key).is_some();
        (gone, gone)
    })
}

/// Every server with a yes.
pub(crate) fn list() -> BTreeMap<String, Yes> {
    with(|kept| (kept.servers.clone(), false))
}

/// The packages of programs some server's yes names: the ones worth keeping.
pub(super) fn wanted_programs() -> BTreeSet<String> {
    let servers = list().into_values();
    let mods = servers.flat_map(|yes| yes.mods);
    mods.filter(|one| one.program)
        .map(|one| one.sha256)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::listing::testing::{a_mod, a_set};
    use super::*;

    fn yes(set: &Set) -> Yes {
        let mut kept = Kept::default();
        record(&mut kept, "srv", "Leaf City", set, 1);
        kept.servers.remove("srv").unwrap()
    }

    #[test]
    fn a_yes_covers_later_versions_of_files_and_only_the_very_program() {
        let before = yes(&a_set(vec![
            a_mod("benches", false, b"one"),
            a_mod("menu", true, b"menu one"),
        ]));
        let asked = |mods: Vec<Row>| uncovered(Some(&before), &a_set(mods));
        let (files, program) = (
            a_mod("benches", false, b"two"),
            a_mod("menu", true, b"menu one"),
        );
        assert!(asked(vec![files.clone(), program.clone()]).is_empty());
        assert!(asked(vec![files.clone()]).is_empty(), "one taken out");
        let changed = asked(vec![files.clone(), a_mod("menu", true, b"menu two")]);
        assert_eq!(changed, BTreeMap::from([("menu".into(), News::Changed)]));
        // Files that became a program, and a program that says it is files now.
        let turned = asked(vec![a_mod("benches", true, b"two")]);
        assert_eq!(turned["benches"], News::Changed);
        assert_eq!(asked(vec![a_mod("menu", false, b"x")]).len(), 1);
        assert_eq!(asked(vec![a_mod("lamps", false, b"x")])["lamps"], News::New);
        for change in [
            |row: &mut Row| row.creator = "other".into(),
            |row: &mut Row| row.source = "gitlab".into(),
        ] {
            let mut other = files.clone();
            change(&mut other);
            assert_eq!(asked(vec![other]).len(), 1);
        }
        assert_eq!(uncovered(None, &a_set(vec![files, program])).len(), 2);
    }

    #[test]
    fn the_oldest_yes_makes_room_and_a_broken_file_is_none() {
        let mut kept = Kept::default();
        let set = a_set(vec![a_mod("a", false, b"a")]);
        for number in 0..=MAX_SERVERS as u64 {
            record(&mut kept, &format!("s{number}"), "S", &set, number);
        }
        assert_eq!(kept.servers.len(), MAX_SERVERS);
        assert!(!kept.servers.contains_key("s0"));
        assert!(!record(&mut kept, "", "S", &set, 1));
        let folder = super::super::testing::folder("consent");
        let path = folder.join(FILE);
        assert!(read(&path).servers.is_empty());
        std::fs::write(&path, r#"{"format":2,"servers":{"a":{}}}"#).unwrap();
        assert!(read(&path).servers.is_empty());
    }
}
