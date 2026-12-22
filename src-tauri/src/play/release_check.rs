// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Whether the build about to start is an official one: the programs, libraries and scripts of
//! its package against the signed manifest it was installed with
//! ([`crate::net::release_manifest`]). It only tells: a changed build, a developer's own one and
//! one nothing confirms start all the same, and the start's log says which it is.

use crate::core::brand::RELEASE_KEYS;
use crate::net::release_manifest::{open, File, Unconfirmed};
use crate::online::client_runtimes::file_sha256;
use crate::projects::installed::{built_file, release_manifest_file};
use crate::projects::Project;
use std::path::Path;

/// The files of a package that are run: programs, their libraries and the package's scripts.
const RUN_EXTENSIONS: [&str; 3] = ["exe", "dll", "ps1"];
/// How many changed files are named; the rest are counted.
const NAMED_MAX: usize = 5;

/// What a build turned out to be.
#[derive(Debug, PartialEq, Eq)]
enum Found {
    /// A developer's own build.
    Own,
    Unconfirmed(Unconfirmed),
    /// Every file that is run matches the manifest: how many there are.
    Official {
        version: String,
        files: usize,
    },
    /// Files that are missing or not the manifest's.
    Changed {
        version: String,
        files: Vec<String>,
    },
}

/// What the start's log says of `package`: whether it is an official build.
pub(crate) fn told(project: &Project, package: &Path) -> String {
    let found = if crate::online::channels::is_custom(&project.repo) {
        Found::Own
    } else {
        let manifest = std::fs::read_to_string(release_manifest_file(&project.repo)).ok();
        let built = std::fs::read_to_string(built_file(&project.repo)).unwrap_or_default();
        look(package, manifest.as_deref(), built.trim(), RELEASE_KEYS)
    };
    line(&found)
}

/// Checks `package`, installed as version `built`, against the manifest kept with it.
fn look(package: &Path, manifest: Option<&str>, built: &str, keys: &[&str]) -> Found {
    if keys.is_empty() {
        return Found::Unconfirmed(Unconfirmed::NoKey);
    }
    // Another version's manifest (the build was put back or replaced since) says nothing of this one.
    let Some(manifest) = manifest
        .and_then(|text| open(text, keys).ok())
        .filter(|manifest| manifest.version == built)
    else {
        return Found::Unconfirmed(Unconfirmed::NoManifest);
    };
    let Some(files) = manifest.files else {
        return Found::Unconfirmed(Unconfirmed::NoManifest);
    };
    let run: Vec<&File> = files.iter().filter(|file| is_run(&file.path)).collect();
    let changed: Vec<String> = run
        .iter()
        .filter(|file| {
            !file_sha256(&package.join(&file.path))
                .is_ok_and(|found| found.eq_ignore_ascii_case(&file.sha256))
        })
        .map(|file| file.path.clone())
        .collect();
    let version = manifest.version;
    if changed.is_empty() {
        let files = run.len();
        Found::Official { version, files }
    } else {
        let files = changed;
        Found::Changed { version, files }
    }
}

fn is_run(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            RUN_EXTENSIONS
                .iter()
                .any(|run| extension.eq_ignore_ascii_case(run))
        })
}

fn line(found: &Found) -> String {
    match found {
        Found::Own => "This is your own build, not an official one.".into(),
        Found::Unconfirmed(why) => format!(
            "This build can't be confirmed as an official one: {}.",
            why.reason()
        ),
        Found::Official { version, files } => {
            format!("Official build {version}: its {files} program files are as signed.")
        }
        Found::Changed { version, files } => {
            let named = files[..files.len().min(NAMED_MAX)].join(", ");
            let more = match files.len().saturating_sub(NAMED_MAX) {
                0 => String::new(),
                more => format!(" and {more} more"),
            };
            format!(
                "This is not an official build: {named}{more} changed since version {version} was signed. Fix and verify, or installing the build again, puts the official files back."
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::release_manifest::testing::TestKey;
    use std::path::PathBuf;

    /// A package with a program, a script and a text, and its manifest signed with `key`.
    fn package(name: &str, key: &TestKey) -> (PathBuf, String) {
        let root = std::env::temp_dir().join(format!(
            "romevi-release-check-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("bin")).unwrap();
        let paths = ["bin/game.exe", "bin/launch.PS1", "README.md"];
        let files: Vec<_> = paths
            .iter()
            .map(|path| {
                std::fs::write(root.join(path), path).unwrap();
                let sha256 = file_sha256(&root.join(path)).unwrap();
                serde_json::json!({ "path": path, "sha256": sha256 })
            })
            .collect();
        let manifest = key.sign(&serde_json::json!({
            "format": 1, "product": "client", "channel": "dev", "platform": "windows", "version": "0.1.4",
            "package": { "name": "client.zip", "size": 1, "sha256": "ab".repeat(32) }, "files": files,
        }));
        (root, manifest)
    }

    #[test]
    fn an_untouched_build_is_official_and_a_changed_one_names_its_files() {
        let key = TestKey::new();
        let public = key.public();
        let (root, manifest) = package("files", &key);
        let look = || look(&root, Some(&manifest), "0.1.4", &[&public]);
        assert_eq!(
            look(),
            Found::Official {
                version: "0.1.4".into(),
                files: 2
            }
        );
        // A text is not run: a player's note in it changes nothing.
        std::fs::write(root.join("README.md"), "mine").unwrap();
        assert!(matches!(look(), Found::Official { .. }));
        std::fs::write(root.join("bin/game.exe"), "changed").unwrap();
        std::fs::remove_file(root.join("bin/launch.PS1")).unwrap();
        let found = look();
        assert_eq!(
            found,
            Found::Changed {
                version: "0.1.4".into(),
                files: vec!["bin/game.exe".into(), "bin/launch.PS1".into()]
            }
        );
        let said = line(&found);
        assert!(
            said.starts_with("This is not an official build: bin/game.exe, bin/launch.PS1 changed")
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_build_nothing_confirms_says_so() {
        let key = TestKey::new();
        let public = key.public();
        let (root, manifest) = package("unconfirmed", &key);
        let other = TestKey::new().public();
        let none = Found::Unconfirmed(Unconfirmed::NoManifest);
        assert_eq!(
            look(&root, Some(&manifest), "0.1.4", &[]),
            Found::Unconfirmed(Unconfirmed::NoKey)
        );
        assert_eq!(look(&root, None, "0.1.4", &[&public]), none);
        assert_eq!(look(&root, Some(&manifest), "0.1.3", &[&public]), none);
        assert_eq!(look(&root, Some(&manifest), "0.1.4", &[&other]), none);
        assert!(line(&none).contains("can't be confirmed as an official one"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn many_changed_files_are_counted() {
        let files = (0..8).map(|n| format!("bin/{n}.dll")).collect();
        let version = "0.1.4".into();
        assert!(line(&Found::Changed { version, files }).contains("bin/4.dll and 3 more changed"));
    }
}
