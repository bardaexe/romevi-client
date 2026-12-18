// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The library: ROME VI's build channels, one entry each, as `romevi://<channel>`. Nothing
//! else is listed. Dev is listed only in Developer mode, which needs the developer role. Each
//! installs its channel's newest game client from the portal ([`super::client`]).

use super::feed::Channel;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// A channel's id in the library, where other launchers had a repo.
pub(crate) const SCHEME: &str = "romevi://";

/// Whether the signed-in account has the developer role. Developer mode (and with it the Dev
/// channel, Mods, Network and the build tools) can only be turned on while it does. Set from the
/// account ([`super::account`]) when it is read, signed in, refreshed or signed out. Tests start
/// with it, so the developer features stay under test.
static DEVELOPER_ROLE: AtomicBool = AtomicBool::new(cfg!(test));

pub(crate) fn developer_role() -> bool {
    // Reading the saved account sets the role the first time.
    if !cfg!(test) {
        let _ = super::account::current();
    }
    DEVELOPER_ROLE.load(Ordering::Relaxed)
}

pub(crate) fn set_developer_role(on: bool) {
    if !cfg!(test) {
        DEVELOPER_ROLE.store(on, Ordering::Relaxed);
    }
}

/// The message when Developer mode is asked for without the role.
pub(crate) const NEEDS_ROLE: &str =
    msg_str!("Developer mode needs a ROME VI account with the developer role.");

pub(crate) fn repo(channel: Channel) -> String {
    format!("{SCHEME}{}", channel.id())
}

/// Developer mode's own build: a game client package on this PC (as a channel's, `bin\launch.ps1`
/// starting `bin\larp-multiplayer.exe` with `framework\romevi-client.dll`), played from its folder.
/// Nothing is installed, updated or shared for it; it is listed below Dev.
pub(crate) const CUSTOM: &str = "romevi://custom";

/// The custom build's package folder, as the saved settings have it while Developer mode is on.
static CUSTOM_PACKAGE: Mutex<Option<PathBuf>> = Mutex::new(None);

pub(crate) fn is_custom(repo: &str) -> bool {
    repo == CUSTOM
}

pub(crate) fn set_custom_package(dir: Option<PathBuf>) {
    *CUSTOM_PACKAGE.lock().unwrap() = dir;
}

/// The custom build's package folder, while it still holds a package.
pub(crate) fn custom_package() -> Option<PathBuf> {
    CUSTOM_PACKAGE
        .lock()
        .unwrap()
        .clone()
        .filter(|dir| missing_from_package(dir).is_none())
}

/// What a package folder lacks to be played: the first file missing, or None.
fn missing_from_package(dir: &Path) -> Option<&'static str> {
    [
        "bin/launch.ps1",
        "bin/larp-multiplayer.exe",
        "framework/romevi-client.dll",
    ]
    .into_iter()
    .find(|file| !dir.join(file).is_file())
}

/// The package a folder the developer picked is: the folder itself, or the one above it when
/// they picked its `bin`. An error says what is missing.
pub(crate) fn custom_package_at(picked: &Path) -> Result<PathBuf, String> {
    let dir = if picked
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("bin"))
        && missing_from_package(picked).is_some()
    {
        picked.parent().unwrap_or(picked)
    } else {
        picked
    };
    match missing_from_package(dir) {
        None => Ok(dir.to_path_buf()),
        Some(file) => {
            let file = file.replace('/', std::path::MAIN_SEPARATOR_STR);
            Err(msg!(
                "That folder is not a game client package: it has no {file}. Pick the folder that holds bin and framework (romevi-client-artifacts: scripts\\package-local.ps1 makes one)."
            ))
        }
    }
}

/// The channel a library entry is, if it is one.
pub(crate) fn of(repo: &str) -> Option<Channel> {
    repo.strip_prefix(SCHEME).and_then(Channel::parse)
}

/// The channels ROME VI no longer publishes (only Release and Dev are left). A saved setting
/// that names one reads as Release ([`current_repo`]).
const RETIRED: [&str; 2] = ["alpha", "beta"];

/// Whether `repo` is the library entry of a channel ROME VI no longer publishes.
pub(crate) fn is_retired(repo: &str) -> bool {
    repo.strip_prefix(SCHEME)
        .is_some_and(|id| RETIRED.contains(&id))
}

/// `repo` as the library has it now: a retired channel's entry is Release's, anything else is
/// unchanged.
pub(crate) fn current_repo(repo: &str) -> String {
    if is_retired(repo) {
        self::repo(Channel::Release)
    } else {
        repo.to_owned()
    }
}

/// The channels the library lists, safest first.
pub(crate) fn listed(developer: bool) -> Vec<Channel> {
    Channel::ALL
        .into_iter()
        .filter(|c| developer || !c.members_only())
        .collect()
}

/// The channel's name in the list.
pub(crate) fn name(channel: Channel) -> &'static str {
    match channel {
        Channel::Release => "Release",
        Channel::Dev => "Dev",
    }
}

/// What the channel is for.
pub(crate) fn purpose(channel: Channel) -> &'static str {
    match channel {
        Channel::Release => msg_str!("The tested build, for everyone."),
        Channel::Dev => msg_str!("The team's working build."),
    }
}

/// One line on what the channel offers now: its version, that nothing is published yet, or why
/// the portal could not be read.
pub(crate) fn status(channel: Channel) -> String {
    match super::client::latest(channel) {
        // The game client's builds are numbered 1, 2, 3, ... (older ones X.Y.Z).
        Ok(Some(release)) => {
            let version = release.version;
            if version.bytes().all(|b| b.is_ascii_digit()) {
                msg!("Build {version}")
            } else {
                msg!("Version {version}")
            }
        }
        Ok(None) => msg_str!("Not published yet").to_owned(),
        Err(error) => error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_custom_build_is_a_whole_package_picked_by_its_folder_or_its_bin() {
        let root = std::env::temp_dir().join(format!("rv-custom-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("bin")).unwrap();
        std::fs::create_dir_all(root.join("framework")).unwrap();
        std::fs::write(root.join("bin/launch.ps1"), "").unwrap();
        std::fs::write(root.join("bin/larp-multiplayer.exe"), b"MZ").unwrap();
        // No framework DLL: not a package, and the error names what is missing.
        let error = custom_package_at(&root).unwrap_err();
        assert!(error.contains("romevi-client.dll"), "{error}");
        std::fs::write(root.join("framework/romevi-client.dll"), b"MZ").unwrap();
        assert_eq!(custom_package_at(&root).unwrap(), root);
        assert_eq!(custom_package_at(&root.join("bin")).unwrap(), root);
        assert!(custom_package_at(&root.join("framework")).is_err());
        set_custom_package(Some(root.clone()));
        assert_eq!(custom_package(), Some(root.clone()));
        std::fs::remove_file(root.join("bin/larp-multiplayer.exe")).unwrap();
        assert_eq!(
            custom_package(),
            None,
            "a package that lost its program is gone"
        );
        set_custom_package(None);
        assert!(is_custom(CUSTOM) && of(CUSTOM).is_none());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn dev_is_listed_only_for_developers() {
        assert_eq!(listed(false), [Channel::Release]);
        assert_eq!(listed(true), Channel::ALL);
    }

    #[test]
    fn a_channel_reads_back_from_its_entry() {
        for channel in Channel::ALL {
            assert_eq!(of(&repo(channel)), Some(channel));
        }
        assert_eq!(repo(Channel::Dev), "romevi://dev");
        assert_eq!(of("romevi://nightly"), None);
        // The retired channels are no channel now, and read as Release.
        for retired in ["romevi://alpha", "romevi://beta"] {
            assert_eq!(of(retired), None);
            assert!(is_retired(retired));
            assert_eq!(current_repo(retired), "romevi://release");
        }
        assert_eq!(current_repo("romevi://dev"), "romevi://dev");
        assert_eq!(current_repo("owner/beta"), "owner/beta");
        assert!(!is_retired("owner/beta"));
        assert_eq!(of("owner/release"), None);
    }
}
