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
const MANIFEST: &str = "manifest.jws";
/// What the manifest is of.
const PRODUCT: &str = "mod";
/// The key of a package made on this PC (`package-local.ps1 -Mod`), for a launcher built to try one.
const LOCAL_KEY: Option<&str> = option_env!("ROMEVI_MOD_KEY");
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

/// The folder of an installed version.
pub(crate) fn version(home: &Path, version: &str) -> Option<PathBuf> {
    let folder = is_version(version).then(|| home.join(VERSIONS).join(version))?;
    folder.join(MANIFEST).is_file().then_some(folder)
}

/// The file `path` (with `/`) of the version in `folder`, when it is as its signed manifest says.
pub(crate) fn checked(folder: &Path, path: &str) -> Result<PathBuf, String> {
    let keys: Vec<&str> = RELEASE_KEYS.iter().copied().chain(LOCAL_KEY).collect();
    checked_with(folder, path, &keys)
}

fn checked_with(folder: &Path, path: &str, keys: &[&str]) -> Result<PathBuf, String> {
    let not_ours = || {
        msg_str!("ROME VI's files are not complete. Install ROME VI for your launcher again.")
            .to_owned()
    };
    let text = std::fs::read_to_string(folder.join(MANIFEST)).map_err(|_| not_ours())?;
    let manifest = release_manifest::open(&text, keys).map_err(|_| not_ours())?;
    let of_this = manifest.product == PRODUCT
        && folder.file_name().and_then(|name| name.to_str()) == Some(manifest.version.as_str());
    let files = manifest.files.filter(|_| of_this).unwrap_or_default();
    let listed = files.iter().find(|file| file.path == path);
    let at = path
        .split('/')
        .fold(folder.to_path_buf(), |at, part| at.join(part));
    let same = |sha256: &str| {
        super::client_runtimes::file_sha256(&at)
            .is_ok_and(|found| found.eq_ignore_ascii_case(sha256))
    };
    match listed {
        Some(file) if same(&file.sha256) => Ok(at),
        _ => Err(not_ours()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::release_manifest::testing::TestKey;
    use serde_json::json;

    const PROGRAM: &str = "framework/nui/romevi-nui.exe";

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
