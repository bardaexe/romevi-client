// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The packages of servers' programs on this PC (`%LOCALAPPDATA%\ROME VI\server-mods\packages`), each
//! under the hash the server pinned, and the look into any package once it is here. The launcher never
//! unpacks or runs a program: the game's own part of ROME VI does, after checking it again.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::judge::{judge, unpack, Entry, Verdict, MAX_UNPACKED};
use super::listing::Row;
use crate::platform::Scanned;

/// The folder under the user's local application data, and the packages in it.
const FOLDER: [&str; 2] = ["ROME VI", "server-mods"];
const PACKAGES: &str = "packages";
/// The ending of a package that is whole.
const ENDING: &str = "mod";
/// The most the kept packages weigh together, those of the set in use not counted.
const MOST_KEPT: u64 = 4 << 30;

/// `%LOCALAPPDATA%\ROME VI\server-mods`.
pub(super) fn home() -> PathBuf {
    let base = crate::core::brand::local_base();
    FOLDER.iter().fold(base, |path, part| path.join(part))
}

/// Where the package with this hash is kept.
pub(super) fn path_of(home: &Path, sha256: &str) -> PathBuf {
    home.join(PACKAGES).join(format!("{sha256}.{ENDING}"))
}

/// Whether `row`'s package is here, by its size: the game hashes it before it opens it.
pub(super) fn has(home: &Path, row: &Row) -> bool {
    std::fs::symlink_metadata(path_of(home, &row.sha256))
        .is_ok_and(|meta| meta.is_file() && meta.len() == row.size)
}

/// What came of looking into a package.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Looked {
    /// The game's files in it.
    Files(Vec<Entry>),
    Program,
}

/// The name a package is judged under: a single file's own name says what it is meant to be.
fn name_of(row: &Row) -> String {
    let last = url::Url::parse(&row.url).ok().and_then(|url| {
        let last = url.path_segments()?.next_back()?.to_owned();
        (!last.is_empty()).then_some(last)
    });
    last.unwrap_or_else(|| row.id.clone())
}

/// The hashes of the files in a package, for the block list.
pub(super) fn hashes_in(row: &Row, bytes: &[u8]) -> Vec<String> {
    let inside = unpack(&name_of(row), bytes, MAX_UNPACKED).unwrap_or_default();
    let mut hashes = vec![row.sha256.clone()];
    hashes.extend(inside.iter().map(|entry| super::sha256(&entry.bytes)));
    hashes
}

/// Looks into the package `bytes` of `row`: this PC's own word on what it is. An error is a package that
/// is used nowhere.
pub(super) fn look(
    row: &Row,
    bytes: &[u8],
    scan: impl Fn(&str, &[u8]) -> Scanned,
) -> Result<Looked, String> {
    if bytes.len() as u64 != row.size || super::sha256(bytes) != row.sha256 {
        return Err(msg_str!("it is not the file the server named").into());
    }
    let judged = judge(&name_of(row), bytes, MAX_UNPACKED);
    if let Verdict::Refused(why) = judged.verdict {
        return Err(why);
    }
    if scan(&row.name, bytes) == Scanned::Harmful {
        return Err(msg_str!("the virus scanner on this PC says that it is harmful").into());
    }
    match judged.verdict {
        // What the server calls a program stays one.
        _ if row.program => Ok(Looked::Program),
        Verdict::Program(_) => Ok(Looked::Program),
        Verdict::Files => Ok(Looked::Files(judged.files)),
        Verdict::Unsupported(what) => Err(msg!("ROME VI cannot load its files yet ({what})")),
        Verdict::Refused(why) => Err(why),
    }
}

/// Deletes the packages nobody needs: those no yes names (`wanted`), whole or in part, and
/// the ones used longest ago past [`MOST_KEPT`]. Never one of `in_use`.
pub(super) fn clean_up(home: &Path, wanted: &BTreeSet<String>, in_use: &BTreeSet<String>) {
    let mut kept: Vec<(std::time::SystemTime, u64, PathBuf)> = Vec::new();
    let folder = std::fs::read_dir(home.join(PACKAGES)).into_iter().flatten();
    for entry in folder.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let sha256 = name.split('.').next().unwrap_or_default();
        if in_use.contains(sha256) {
            continue;
        }
        if !wanted.contains(sha256) {
            let _ = std::fs::remove_file(entry.path());
            continue;
        }
        // A part of one that is still wanted goes on at the next join.
        if name != format!("{sha256}.{ENDING}") {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            let used = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
            kept.push((used, meta.len(), entry.path()));
        }
    }
    kept.sort();
    let mut total: u64 = kept.iter().map(|(_, size, _)| size).sum();
    for (_, size, path) in kept {
        if total <= MOST_KEPT {
            break;
        }
        if std::fs::remove_file(path).is_ok() {
            total -= size;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::listing::testing::a_mod;
    use super::*;

    /// A texture dictionary's frame around zeros.
    fn dictionary() -> Vec<u8> {
        let mut bytes = b"RSC8\x03\x1f\0\0\x10\0\0\0\0\0\0\0".to_vec();
        bytes.resize(32, 0);
        bytes
    }

    fn single(name: &str, program: bool, bytes: &[u8]) -> Row {
        Row {
            url: format!("https://github.com/a/b/releases/download/v1/{name}"),
            ..a_mod("bench", program, bytes)
        }
    }

    fn quiet(_: &str, _: &[u8]) -> Scanned {
        Scanned::NothingFound
    }

    #[test]
    fn this_pcs_own_look_decides_what_a_package_is() {
        let bytes = dictionary();
        let files = single("bench.ztd", false, &bytes);
        let looked = look(&files, &bytes, quiet).unwrap();
        assert!(matches!(looked, Looked::Files(ref files) if files.len() == 1));
        // The server says files, and a program comes; or files the server calls a program.
        let program = b"MZ and more";
        let lie = single("bench.ztd", false, program);
        assert_eq!(look(&lie, program, quiet), Ok(Looked::Program));
        let called = single("bench.ztd", true, &bytes);
        assert_eq!(look(&called, &bytes, quiet), Ok(Looked::Program));
    }

    #[test]
    fn another_file_a_broken_one_and_a_harmful_one_are_refused() {
        let bytes = dictionary();
        let row = single("bench.ztd", false, &bytes);
        let mut other = bytes.clone();
        other[20] = 1;
        assert!(look(&row, &other, quiet).is_err(), "wrong hash");
        assert!(look(&row, &bytes[..31], quiet).is_err(), "cut short");
        assert!(look(&row, &bytes, |_, _| Scanned::Harmful).is_err());
        assert!(look(&row, &bytes, |_, _| Scanned::NotAsked).is_ok());
        let broken = single("bench.zip", false, b"PK\x03\x04 no zip");
        assert!(look(&broken, b"PK\x03\x04 no zip", quiet).is_err());
        let not_yet = single("handling.meta", false, b"<a/>");
        assert!(look(&not_yet, b"<a/>", quiet).unwrap_err().contains("yet"));
    }

    #[test]
    fn packages_no_server_needs_go_and_the_ones_in_use_stay() {
        let home = super::super::testing::folder("packages");
        std::fs::create_dir_all(home.join(PACKAGES)).unwrap();
        let hash = |letter: &str| letter.repeat(64);
        for letter in ["a", "b", "c"] {
            std::fs::write(path_of(&home, &hash(letter)), b"x").unwrap();
        }
        let part = home.join(PACKAGES).join(format!("{}.new.part", hash("c")));
        std::fs::write(&part, b"x").unwrap();
        clean_up(
            &home,
            &BTreeSet::from([hash("a")]),
            &BTreeSet::from([hash("b")]),
        );
        let there = |letter: &str| path_of(&home, &hash(letter)).exists();
        assert!(there("a") && there("b") && !there("c") && !part.exists());
    }
}
