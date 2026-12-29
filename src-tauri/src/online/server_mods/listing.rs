// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The list of a server's mods, as the server tells it on the launcher's lease: how many and their mark as
//! the lease opens (`mods: {count, mark, programs, bytes}`), then the mods in pages
//! (`{"op":"mods","at":n}` → `{mark, mods, next}`).
//!
//! Unlike what a server asks to be allowed ([`crate::online::wishes`]), this list is taken whole or not
//! at all: a mod left out would be one the player never heard of.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use super::judge::MAX_PACKAGE;

/// The most mods a server has, and the most programs among them (the server's own limits).
const MAX_MODS: usize = 64;
const MAX_PROGRAMS: usize = 8;
/// The longest id in bytes, and the longest texts in characters.
const MAX_ID: usize = 48;
const MAX_NAME: usize = 64;
const MAX_VERSION: usize = 32;
/// The most files of one program that are loaded, and the longest path of one.
const MAX_ENTRIES: usize = 16;
const MAX_ENTRY: usize = 240;
/// Hex digits of a SHA-256 and of a BLAKE3 hash.
const HASH_DIGITS: usize = 64;
/// How often a list that changes while it is read is begun anew.
const TRIES: usize = 3;
/// How long the pages may take together: a lease ends when it is not renewed for eight seconds, and
/// what the server asks for is read on it too.
const READ_WITHIN: Duration = Duration::from_secs(3);
/// Where a mod may come from.
pub(crate) const VICE_MODS: &str = "vicemods";
const SOURCES: [&str; 6] = [
    "github",
    "gitlab",
    "codeberg",
    "vipermods",
    VICE_MODS,
    "own",
];
/// The `second` source that is the server itself.
pub(super) const FROM_THE_SERVER: &str = "server";

/// Who hands the package to players.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Deliver {
    /// The server itself.
    Server,
    /// The address it came from.
    Source,
}

/// A file at Vice Mods, by their ids.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct ViceModsFile {
    pub version: String,
    pub file: String,
}

/// One mod of the server's.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub(crate) struct Row {
    pub id: String,
    pub name: String,
    pub version: String,
    pub creator: String,
    #[serde(default)]
    pub license: String,
    pub source: String,
    /// An `https` address to show, or nothing.
    #[serde(default)]
    pub page: String,
    pub program: bool,
    pub sha256: String,
    pub blake3: String,
    pub size: u64,
    pub deliver: Deliver,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub vicemods: Option<ViceModsFile>,
    #[serde(default)]
    pub second: Option<String>,
    /// The files the game loads of a program.
    #[serde(default)]
    pub entry: Vec<String>,
}

/// A server's mods, all of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Set {
    /// Another list, order or file gives another one.
    pub mark: String,
    pub mods: Vec<Row>,
}

impl Set {
    pub(crate) fn is_empty(&self) -> bool {
        self.mods.is_empty()
    }

    pub(crate) fn has_programs(&self) -> bool {
        self.mods.iter().any(|row| row.program)
    }

    /// The hashes of the programs, for comparing two sets.
    pub(super) fn programs(&self) -> BTreeSet<&str> {
        let programs = self.mods.iter().filter(|row| row.program);
        programs.map(|row| row.sha256.as_str()).collect()
    }
}

/// `text` as it may be shown: one line, nothing that hides or turns what stands around it.
pub(super) fn clean(text: &str, most: usize) -> String {
    let odd = |c: char| {
        c.is_control()
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
    };
    let plain: String = text.chars().map(|c| if odd(c) { ' ' } else { c }).collect();
    let words: Vec<&str> = plain.split_whitespace().collect();
    let short: String = words.join(" ").chars().take(most).collect();
    short.trim_end().to_owned()
}

fn valid_id(id: &str) -> bool {
    (1..=MAX_ID).contains(&id.len())
        && id
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-'))
}

pub(super) fn valid_hash(hash: &str) -> bool {
    hash.len() == HASH_DIGITS && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// `address` when it is a plain `https` one without a user or password.
fn https(address: &str) -> Option<url::Url> {
    let url = url::Url::parse(address).ok()?;
    let plain = url.scheme() == "https" && url.username().is_empty() && url.password().is_none();
    (plain && url.host_str().is_some()).then_some(url)
}

/// One mod of the answer, its texts cleaned; none for one that is not valid.
fn row(value: &Value) -> Option<Row> {
    let mut row: Row = serde_json::from_value(value.clone()).ok()?;
    let valid = valid_id(&row.id)
        && valid_hash(&row.sha256)
        && valid_hash(&row.blake3)
        && (1..=MAX_PACKAGE).contains(&row.size)
        && SOURCES.contains(&row.source.as_str())
        && row.entry.len() <= MAX_ENTRIES
        && row.entry.iter().all(|path| path.len() <= MAX_ENTRY);
    if !valid {
        return None;
    }
    row.name = clean(&row.name, MAX_NAME);
    if row.name.is_empty() {
        row.name.clone_from(&row.id);
    }
    row.version = clean(&row.version, MAX_VERSION);
    row.creator = clean(&row.creator, MAX_NAME);
    row.license = clean(&row.license, MAX_VERSION);
    row.page = https(&row.page).map(String::from).unwrap_or_default();
    Some(row)
}

fn bad() -> String {
    msg_str!("The server's list of mods is not valid.").into()
}

/// The mods of `list`, `mark`ed; an error when one is not valid, there are too many, or two have one id.
fn valid(mark: String, list: &[Value]) -> Result<Set, String> {
    let mods: Option<Vec<Row>> = list.iter().map(row).collect();
    let mods = mods.ok_or_else(bad)?;
    let ids: BTreeSet<&str> = mods.iter().map(|row| row.id.as_str()).collect();
    let programs = mods.iter().filter(|row| row.program).count();
    let one_each = ids.len() == mods.len();
    if !one_each || mods.len() > MAX_MODS || programs > MAX_PROGRAMS || !valid_hash(&mark) {
        return Err(bad());
    }
    Ok(Set { mark, mods })
}

/// The server's mods, read with `page`; an empty set for a server without any (`announced` says how many).
pub(crate) fn read(
    announced: &Value,
    mut page: impl FnMut(usize) -> Result<Value, String>,
) -> Result<Set, String> {
    let count = announced["count"].as_u64().unwrap_or(0);
    if count == 0 {
        return Ok(Set::default());
    }
    let until = Instant::now() + READ_WITHIN;
    for _ in 0..TRIES {
        let mut list: Vec<Value> = Vec::new();
        let (mut at, mut mark) = (0, None);
        let whole = loop {
            let answer = page(at)?;
            let said = answer["mark"].as_str().unwrap_or_default().to_owned();
            if *mark.get_or_insert_with(|| said.clone()) != said {
                break false;
            }
            let part = answer["mods"].as_array().ok_or_else(bad)?;
            list.extend(part.iter().cloned());
            if list.len() > MAX_MODS || Instant::now() > until {
                return Err(bad());
            }
            match answer["next"].as_u64() {
                None => break true,
                Some(next) => {
                    let next = usize::try_from(next).map_err(|_| bad())?;
                    if next <= at {
                        return Err(bad());
                    }
                    at = next;
                }
            }
        };
        if whole {
            return valid(mark.unwrap_or_default(), &list);
        }
    }
    Err(bad())
}

#[cfg(test)]
pub(super) mod testing {
    use super::*;

    /// A mod `id` of files (or a program), whose package is `package`.
    pub(crate) fn a_mod(id: &str, program: bool, package: &[u8]) -> Row {
        Row {
            id: id.into(),
            name: id.to_uppercase(),
            version: "1.0.0".into(),
            creator: "someone".into(),
            license: "MIT".into(),
            source: "github".into(),
            page: format!("https://github.com/someone/{id}"),
            program,
            sha256: super::super::sha256(package),
            blake3: blake3::hash(package).to_hex().to_string(),
            size: package.len() as u64,
            deliver: Deliver::Source,
            url: format!("https://github.com/someone/{id}/releases/download/v1/{id}.zip"),
            vicemods: None,
            second: None,
            entry: Vec::new(),
        }
    }

    pub(crate) fn a_set(mods: Vec<Row>) -> Set {
        let ids: String = mods.iter().map(|row| row.sha256.as_str()).collect();
        Set {
            mark: super::super::sha256(ids.as_bytes()),
            mods,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn told(id: &str) -> Value {
        json!({ "id": id, "name": "Benches\n\u{202e}x", "version": "1.0.0", "creator": "someone",
            "license": "MIT", "source": "github", "page": "javascript:alert(1)", "program": false,
            "sha256": "ab".repeat(32), "blake3": "cd".repeat(32), "size": 10, "deliver": "source",
            "url": "https://github.com/a/b", "vicemods": null, "second": null, "entry": [] })
    }

    fn answered(pages: Vec<Value>) -> Result<Set, String> {
        let mut pages = pages.into_iter();
        read(&json!({ "count": 2 }), |_| {
            pages.next().ok_or("no more".into())
        })
    }

    #[test]
    fn every_page_is_read_and_a_list_that_changes_is_begun_anew() {
        let (one, two) = ("11".repeat(32), "22".repeat(32));
        let set = answered(vec![
            json!({ "mark": one, "mods": [told("a")], "next": 1 }),
            json!({ "mark": two, "mods": [told("b")], "next": null }),
            json!({ "mark": two, "mods": [told("a")], "next": 1 }),
            json!({ "mark": two, "mods": [told("b")], "next": null }),
        ])
        .unwrap();
        assert_eq!((set.mark.as_str(), set.mods.len()), (two.as_str(), 2));
        assert_eq!(set.mods[0].name, "Benches x");
        assert_eq!(set.mods[0].page, "", "only https is shown");
        let none = read(&json!({ "count": 0 }), |_| panic!("nothing to read"));
        assert!(none.unwrap().is_empty());
        assert!(read(&Value::Null, |_| panic!("an older server"))
            .unwrap()
            .is_empty());
    }

    #[test]
    fn a_list_with_anything_wrong_in_it_is_refused_whole() {
        let mark = "11".repeat(32);
        let list = |mods: Vec<Value>| answered(vec![json!({ "mark": mark, "mods": mods })]);
        assert!(list(vec![told("a"), told("b")]).is_ok());
        assert!(list(vec![told("a"), told("a")]).is_err(), "one id twice");
        let changed = |key: &str, value: Value| {
            let mut one = told("a");
            one[key] = value;
            list(vec![one])
        };
        assert!(changed("source", json!("vipermods")).is_ok());
        for (key, value) in [
            ("id", json!("../a")),
            ("sha256", json!("AB".repeat(32))),
            ("size", json!(0)),
            ("size", json!(MAX_PACKAGE + 1)),
            ("source", json!("elsewhere")),
            ("deliver", json!("mail")),
            ("program", json!("no")),
        ] {
            assert!(changed(key, value.clone()).is_err(), "{key} {value}");
        }
        let programs: Vec<Value> = (0..=MAX_PROGRAMS)
            .map(|number| {
                let mut one = told(&format!("p{number}"));
                one["program"] = json!(true);
                one
            })
            .collect();
        assert!(list(programs).is_err());
        assert!(answered(vec![
            json!({ "mark": mark, "mods": [told("a")], "next": 0 })
        ])
        .is_err());
    }
}
