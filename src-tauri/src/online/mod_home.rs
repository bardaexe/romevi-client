// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! ROME VI's home for games another launcher starts: `%LOCALAPPDATA%\ROME VI\mod`, with a folder for
//! each installed version (romevi-server `crates/romevi-mod`, which loads the newest complete one into
//! the game). Its programs are started only when they are as the version's signed manifest says.

use std::path::{Path, PathBuf};

use crate::core::brand::RELEASE_KEYS;
use crate::net::release_manifest;

/// Names another home, for a package tried on this PC. What is in it still needs its signature.
pub(crate) const HOME_VARIABLE: &str = "ROMEVI_MOD_HOME";
/// The home under the user's local application data.
const HOME: [&str; 2] = ["ROME VI", "mod"];
/// The folder of the installed versions, and the signed manifest in each.
const VERSIONS: &str = "versions";
pub(super) const MANIFEST: &str = "manifest.jws";
/// What the manifest is of.
const PRODUCT: &str = "mod";
/// The key of a package made on this PC (`package-local.ps1 -Mod`), for a launcher built to try one.
const LOCAL_KEY: Option<&str> = option_env!("ROMEVI_MOD_KEY");
/// What the game's process loads of a version: without these it takes the next older one.
pub(super) const IN_GAME: [&str; 2] = ["framework/romevi-client.dll", "framework/romevi-lua.dll"];
/// The longest version, in bytes.
const VERSION_MAX: usize = 64;

/// The home: the one named, else the user's.
pub(crate) fn home() -> PathBuf {
    std::env::var_os(HOME_VARIABLE)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| {
            let base = crate::core::brand::local_base();
            HOME.iter().fold(base, |path, part| path.join(part))
        })
}

/// Whether `version` is a version's name, and nothing that leaves the folder of versions.
fn is_version(version: &str) -> bool {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-');
    version.len() <= VERSION_MAX
        && version.starts_with(|first: char| first.is_ascii_digit())
        && version.bytes().all(plain)
        && !version.contains("..")
}

/// The folder of `version`, there or not; none for another name.
pub(super) fn folder_of(home: &Path, version: &str) -> Option<PathBuf> {
    is_version(version).then(|| home.join(VERSIONS).join(version))
}

/// The folder of the version this program was packed with, when it is `version`.
#[cfg(not(feature = "updater"))]
pub(crate) fn version(_: &Path, version: &str) -> Option<PathBuf> {
    let folder = super::mod_packed::folder()?;
    (is_version(version) && folder.file_name()? == version).then_some(folder)
}

/// The folder of an installed version.
#[cfg(feature = "updater")]
pub(crate) fn version(home: &Path, version: &str) -> Option<PathBuf> {
    folder_of(home, version).filter(|folder| folder.join(MANIFEST).is_file())
}

/// A version's place among others, as `crates/romevi-mod` orders them: its numbers, then whether
/// something follows them (`-dev` comes before the release of the same numbers).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Version {
    numbers: Vec<u64>,
    released: bool,
    text: String,
}

impl Version {
    pub(super) fn parse(text: &str) -> Option<Self> {
        let (numbers, rest) = match text.split_once('-') {
            Some((numbers, rest)) => (numbers, Some(rest)),
            None => (text, None),
        };
        let numbers = numbers.split('.').map(|number| number.parse().ok());
        Some(Self {
            numbers: numbers.collect::<Option<_>>()?,
            released: rest.is_none(),
            text: text.to_owned(),
        })
    }
}

/// The versions in `home`, whole or not, the newest first. A folder that is a link to elsewhere is
/// none.
pub(super) fn installed(home: &Path) -> Vec<(Version, PathBuf)> {
    let entries = std::fs::read_dir(home.join(VERSIONS)).into_iter().flatten();
    let folders = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path());
    let mut found: Vec<(Version, PathBuf)> = folders
        .filter_map(|folder| Some((Version::parse(folder.file_name()?.to_str()?)?, folder)))
        .collect();
    found.sort_by(|one, other| other.0.cmp(&one.0));
    found
}

/// The keys a version may be signed with.
pub(super) fn keys() -> Vec<&'static str> {
    RELEASE_KEYS.iter().copied().chain(LOCAL_KEY).collect()
}

/// What a version's signed manifest says: its channel, and every file in it.
#[derive(Clone, Debug)]
pub(super) struct Manifest {
    pub version: String,
    pub channel: String,
    pub files: Vec<release_manifest::File>,
}

/// `manifest` as a version's: of the mod, with files that all stay in its folder.
pub(super) fn of_a_version(manifest: release_manifest::Manifest) -> Option<Manifest> {
    let files = manifest.files.filter(|_| manifest.product == PRODUCT)?;
    let inside = |path: &str| {
        path.split('/')
            .all(|part| !matches!(part, "" | "." | "..") && !part.contains(['\\', ':', '\0']))
    };
    files
        .iter()
        .all(|file| inside(&file.path))
        .then_some(Manifest {
            version: manifest.version,
            channel: manifest.channel,
            files,
        })
}

/// The manifest of the version in `folder`, when it is signed with one of `keys` and of it.
pub(super) fn manifest(folder: &Path, keys: &[&str]) -> Result<Manifest, String> {
    let named = folder.file_name().and_then(|name| name.to_str());
    std::fs::read_to_string(folder.join(MANIFEST))
        .ok()
        .and_then(|text| release_manifest::open(&text, keys).ok())
        .and_then(of_a_version)
        .filter(|manifest| named == Some(manifest.version.as_str()))
        .ok_or_else(not_ours)
}

fn not_ours() -> String {
    msg_str!("ROME VI's files are not complete. Install ROME VI for your launcher again.").into()
}

/// The place of `path` (with `/`) in `folder`.
pub(super) fn at(folder: &Path, path: &str) -> PathBuf {
    path.split('/')
        .fold(folder.to_path_buf(), |at, part| at.join(part))
}

impl release_manifest::File {
    /// Whether the file in `folder` is as this says.
    pub(super) fn is_in(&self, folder: &Path) -> bool {
        super::client_runtimes::file_sha256(&at(folder, &self.path))
            .is_ok_and(|found| found.eq_ignore_ascii_case(&self.sha256))
    }
}

/// The version the game loads at its next start: the one this program was packed with.
#[cfg(not(feature = "updater"))]
pub(crate) fn next(_: &Path) -> Option<PathBuf> {
    super::mod_packed::folder()
}

/// The version the game loads at its next start: the newest one whose files it loads are as signed.
/// The same choice as `crates/romevi-mod` makes.
#[cfg(feature = "updater")]
pub(crate) fn next(home: &Path) -> Option<PathBuf> {
    newest(home, &keys())
}

pub(super) fn newest(home: &Path, keys: &[&str]) -> Option<PathBuf> {
    let loads = |folder: &PathBuf| {
        manifest(folder, keys).is_ok_and(|manifest| {
            let named = |path: &str| manifest.files.iter().find(|file| file.path == path);
            (IN_GAME.into_iter()).all(|path| named(path).is_some_and(|file| file.is_in(folder)))
        })
    };
    installed(home)
        .into_iter()
        .map(|(_, folder)| folder)
        .find(loads)
}

/// The first DLL of a version, which lies in the mods folder of the player's runtime, and the list of
/// the SHA-256 of every one ROME VI ever gave out.
const FIRST_DLL: &str = "mods/romevi.dll";
const FIRST_DLLS_KNOWN: &str = "mods/known.sha256";

#[cfg(feature = "updater")]
/// The first DLL of the version in `folder`, when it is as signed.
pub(crate) fn first_dll(folder: &Path) -> Option<PathBuf> {
    checked(folder, FIRST_DLL).ok()
}

/// The first DLL of the version in `folder` and its SHA-256, and those of all earlier ones: how one
/// in a mods folder is known to be ROME VI's. None for a version without them.
pub(super) fn first_dlls(folder: &Path, keys: &[&str]) -> Option<(PathBuf, String, Vec<String>)> {
    let first = checked_with(folder, FIRST_DLL, keys).ok()?;
    let sha256 = super::client_runtimes::file_sha256(&first).ok()?;
    let known = checked_with(folder, FIRST_DLLS_KNOWN, keys).ok()?;
    let known = std::fs::read_to_string(known).ok()?;
    let lines = known.lines().map(|line| line.trim().to_ascii_lowercase());
    Some((
        first,
        sha256,
        lines.filter(|line| !line.is_empty()).collect(),
    ))
}

/// The file `path` (with `/`) of the version in `folder`, when it is as the list of its files says.
#[cfg(not(feature = "updater"))]
pub(crate) fn checked(folder: &Path, path: &str) -> Result<PathBuf, String> {
    super::mod_packed::checked(folder, path).ok_or_else(not_ours)
}

/// The file `path` (with `/`) of the version in `folder`, when it is as its signed manifest says.
#[cfg(feature = "updater")]
pub(crate) fn checked(folder: &Path, path: &str) -> Result<PathBuf, String> {
    checked_with(folder, path, &keys())
}

fn checked_with(folder: &Path, path: &str, keys: &[&str]) -> Result<PathBuf, String> {
    let files = manifest(folder, keys)?.files;
    files
        .iter()
        .find(|file| file.path == path && file.is_in(folder))
        .map(|file| at(folder, &file.path))
        .ok_or_else(not_ours)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::release_manifest::testing::TestKey;
    use serde_json::json;
    use std::collections::BTreeMap;

    const PROGRAM: &str = "framework/nui/romevi-nui.exe";

    /// The table romevi-server tests its rule with (`crates/romevi-mod/tests/next-version.json`): a
    /// change goes into both repositories.
    #[derive(serde::Deserialize)]
    struct Table {
        release_keys: Vec<String>,
        oldest_first: Vec<String>,
        no_versions: Vec<String>,
        next: Vec<Case>,
    }

    #[derive(serde::Deserialize)]
    struct Case {
        home: BTreeMap<String, String>,
        is: Option<String>,
    }

    fn table() -> Table {
        serde_json::from_str(include_str!("../../tests/next-version.json")).unwrap()
    }

    /// Puts `version` into `home`, in one of the table's states.
    fn put(home: &Path, version: &str, state: &str, key: &TestKey, other: &TestKey) {
        let folder = home.join(VERSIONS).join(version);
        let mut files = Vec::new();
        for path in [IN_GAME[0], IN_GAME[1], PROGRAM] {
            let file = at(&folder, path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, path).unwrap();
            let sha256 = super::super::client_runtimes::file_sha256(&file).unwrap();
            files.push(json!({ "path": path, "sha256": sha256 }));
        }
        let named = if state == "other-version" {
            "9.9.9"
        } else {
            version
        };
        let payload = json!({ "format": 1, "product": "mod", "channel": "local",
            "platform": "windows", "version": named, "files": files });
        let signed = if state == "other-key" { other } else { key }.sign(&payload);
        std::fs::write(folder.join(MANIFEST), signed).unwrap();
        let file = |path: &str| at(&folder, path);
        match state {
            "whole" | "other-key" | "other-version" => {}
            "no-manifest" => std::fs::remove_file(file(MANIFEST)).unwrap(),
            "framework-changed" => std::fs::write(file(IN_GAME[0]), "another").unwrap(),
            "script-missing" => std::fs::remove_file(file(IN_GAME[1])).unwrap(),
            "program-changed" => std::fs::write(file(PROGRAM), "another").unwrap(),
            state => panic!("{state}: the table has a state this test does not know"),
        }
    }

    #[test]
    fn the_release_keys_are_the_ones_the_mod_carries() {
        use base64::Engine;
        const KEY_BYTES: usize = 32;
        assert_eq!(table().release_keys, RELEASE_KEYS);
        for key in RELEASE_KEYS {
            let key = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(key);
            assert_eq!(key.unwrap().len(), KEY_BYTES);
        }
    }

    #[test]
    fn the_next_version_is_the_one_the_mod_takes() {
        let table = table();
        let order: Vec<Version> = (table.oldest_first.iter())
            .map(|text| Version::parse(text).unwrap_or_else(|| panic!("{text}")))
            .collect();
        assert!(order.windows(2).all(|pair| pair[0] < pair[1]));
        for text in &table.no_versions {
            assert_eq!(Version::parse(text), None, "{text}");
        }
        let (key, other) = (TestKey::new(), TestKey::new());
        let public = key.public();
        let home = std::env::temp_dir().join(format!("romevi-next-{}", std::process::id()));
        for case in &table.next {
            let _ = std::fs::remove_dir_all(&home);
            for (version, state) in &case.home {
                put(&home, version, state, &key, &other);
            }
            let next = newest(&home, &[&public]);
            let name = next.and_then(|folder| Some(folder.file_name()?.to_str()?.to_owned()));
            assert_eq!(name, case.is, "{:?}", case.home);
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_folder_that_leads_elsewhere_is_no_version() {
        // Junctions are Windows' own.
        if !cfg!(windows) {
            return;
        }
        let root = std::env::temp_dir().join(format!("romevi-linked-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (key, home) = (TestKey::new(), root.join("home"));
        put(&root.join("elsewhere"), "0.9.0", "whole", &key, &key);
        put(&home, "0.1.0", "whole", &key, &key);
        // A junction needs no rights, unlike a symbolic link.
        let made = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(home.join(VERSIONS).join("0.9.0"))
            .arg(root.join("elsewhere").join(VERSIONS).join("0.9.0"))
            .output()
            .unwrap();
        assert!(made.status.success());
        assert!(home.join(VERSIONS).join("0.9.0").join(MANIFEST).is_file());
        assert_eq!(installed(&home).len(), 1);
        let next = newest(&home, &[&key.public()]).unwrap();
        assert_eq!(next, home.join(VERSIONS).join("0.1.0"));
        std::fs::remove_dir(home.join(VERSIONS).join("0.9.0")).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_version_is_a_plain_name_with_a_manifest() {
        for name in ["0.2.0", "0.0.20261224101500", "1.4.0-dev.3"] {
            assert!(is_version(name), "{name}");
        }
        for name in [
            "",
            "..",
            "0/../..",
            "0..1",
            "C:",
            "dev",
            "0\\a",
            "\u{661}.0",
        ] {
            assert!(!is_version(name), "{name}");
        }
        assert_eq!(version(&std::env::temp_dir(), "0.0.0-none"), None);
    }

    #[cfg(feature = "updater")]
    #[test]
    fn only_a_program_as_signed_for_that_version_is_started() {
        let home = std::env::temp_dir().join(format!("romevi-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let folder = home.join(VERSIONS).join("0.2.0");
        let program = PROGRAM
            .split('/')
            .fold(folder.clone(), |at, part| at.join(part));
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(&program, "the program").unwrap();
        let sha256 = super::super::client_runtimes::file_sha256(&program).unwrap();
        let key = TestKey::new();
        let public = key.public();
        let signed = |product: &str, version: &str| {
            key.sign(
                &json!({ "format": 1, "product": product, "channel": "local",
                "platform": "windows", "version": version,
                "package": { "name": "mod.zip", "size": 1, "sha256": "00" },
                "files": [{ "path": PROGRAM, "sha256": sha256 }] }),
            )
        };
        let put = |manifest: String| std::fs::write(folder.join(MANIFEST), manifest).unwrap();
        put(signed("mod", "0.2.0"));
        assert_eq!(version(&home, "0.2.0"), Some(folder.clone()));
        assert_eq!(
            checked_with(&folder, PROGRAM, &[&public]),
            Ok(program.clone())
        );
        assert!(
            checked_with(&folder, PROGRAM, &[]).is_err(),
            "no key built in"
        );
        assert!(checked_with(&folder, PROGRAM, &[&TestKey::new().public()]).is_err());
        assert!(checked_with(&folder, "framework/other.exe", &[&public]).is_err());
        // Another version's or product's manifest, and a changed program.
        for manifest in [signed("mod", "0.1.0"), signed("client", "0.2.0")] {
            put(manifest);
            assert!(checked_with(&folder, PROGRAM, &[&public]).is_err());
        }
        put(signed("mod", "0.2.0"));
        std::fs::write(&program, "something else").unwrap();
        assert!(checked_with(&folder, PROGRAM, &[&public]).is_err());
        std::fs::remove_dir_all(&home).unwrap();
    }
}
