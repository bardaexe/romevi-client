// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! ROME VI from a package that brings all of it, for a site that brings new versions itself (romevi-server
//! `scripts/vice-mods-package.py`): instead of [`super::mod_home`]'s versions the one this program lies in,
//! and instead of a signed manifest the list of its files, by the SHA-256 that ROME VI in the game was
//! told and that is built into its first DLL.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::mod_home::at;

/// The list of the version's files, as `sha256sum` writes it.
const LIST: &str = "SHA256SUMS";
/// The folder of the version that holds ROME VI's first DLL and nothing else.
const ALONE: &str = "mods";

/// The SHA-256 of the list.
static LISTED_AS: OnceLock<String> = OnceLock::new();

/// ROME VI in the game says which list is the packed one.
pub(crate) fn listed_as(sha256: Option<String>) {
    if let Some(sha256) = sha256 {
        let _ = LISTED_AS.set(sha256);
    }
}

/// The version's folder: this program lies in `launcher` in it.
pub(super) fn folder() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?;
    let folder = program.parent()?.parent()?;
    folder.join(LIST).is_file().then(|| folder.to_owned())
}

/// The folder with ROME VI's first DLL alone, of the version in `folder`: a mods folder for a start.
pub(crate) fn alone(folder: &Path) -> PathBuf {
    folder.join(ALONE)
}

/// The file `path` (with `/`) of the version in `folder`, when it is as the packed list says.
pub(super) fn checked(folder: &Path, path: &str) -> Option<PathBuf> {
    checked_by(folder, path, LISTED_AS.get()?)
}

fn checked_by(folder: &Path, path: &str, listed_as: &str) -> Option<PathBuf> {
    let is = |file: &Path, sha256: &str| {
        super::client_runtimes::file_sha256(file)
            .is_ok_and(|found| found.eq_ignore_ascii_case(sha256))
    };
    let list = std::fs::read_to_string(folder.join(LIST)).ok()?;
    let mut lines = list.lines().filter_map(|line| line.split_once("  "));
    let (sha256, _) = lines.find(|(_, name)| *name == path)?;
    let file = at(folder, path);
    (is(&folder.join(LIST), listed_as) && is(&file, sha256)).then_some(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::online::client_runtimes::file_sha256;

    #[test]
    fn only_a_file_as_the_packed_list_says_is_used() {
        let folder = std::env::temp_dir().join(format!("romevi-packed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let program = folder.join("framework").join("pages.exe");
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(&program, "the program").unwrap();
        let list = folder.join(LIST);
        let line = format!("{}  framework/pages.exe\n", file_sha256(&program).unwrap());
        std::fs::write(&list, line).unwrap();
        let sha256 = file_sha256(&list).unwrap();
        let used = |path: &str, sha256: &str| checked_by(&folder, path, sha256);
        assert_eq!(used("framework/pages.exe", &sha256), Some(program.clone()));
        assert_eq!(used("framework/other.exe", &sha256), None);
        assert_eq!(used("framework/pages.exe", "ab"), None, "another list");
        std::fs::write(&program, "another").unwrap();
        assert_eq!(used("framework/pages.exe", &sha256), None);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
