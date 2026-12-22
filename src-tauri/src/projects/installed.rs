// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What is installed of a project: its state, install records, the program it built, the release
//! or channel build it came from, and the folders an install keeps.

use crate::build::git::remote_head;
use crate::build::output::built_exe;
use crate::build::source::from_release::same_version_as;
use crate::build::source::link::is_download;
use crate::core::dirs::project_state;
use crate::core::dirs::target_dir;
use crate::core::dirs::workspace;
use crate::core::text::project_key;
use crate::core::text::slug;
use crate::play::own::own_launcher_of;
use crate::play::own::OwnLauncher;
#[cfg(test)]
use crate::projects::model::test_project;
use crate::projects::Project;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::path::PathBuf;
/// A project's install on this PC and the newest version online.
#[derive(Clone, Default)]
pub(crate) struct RepoState {
    pub(crate) checking: bool,
    /// Built and ready to play.
    pub(crate) installed: bool,
    /// The commit the installed build was made from.
    pub(crate) built: Option<String>,
    /// The newest commit online (`None` while unknown or unreachable).
    pub(crate) remote: Option<String>,
    pub(crate) activity: Option<crate::projects::build_activity::BuildActivity>,
    /// The project's own launcher (own_launcher.rs), when it has one.
    pub(crate) own_launcher: Option<OwnLauncher>,
}

/// Adds `repo` to a list of projects (the favourites) or takes it off; adding twice keeps one.
pub(crate) fn mark(list: &mut Vec<String>, repo: &str, on: bool) {
    let key = project_key(repo);
    list.retain(|marked| *marked != key);
    if on {
        list.push(key);
    }
}

/// A build's id for Vice Mods VI (vicemods.json and its links): the project's folder name in
/// lowercase, `[a-z0-9_.-]{1,64}`, the same across updates. A longer or odder one is hashed.
/// The longest build id Vice Mods VI takes, in bytes.
const MAX_VICEMODS_ID_LEN: usize = 64;

/// How many bytes of the project's SHA-256 make a hashed build id.
const VICEMODS_HASH_BYTES: usize = 16;

pub(crate) fn vicemods_build_id(repo: &str) -> String {
    let id = slug(repo).to_ascii_lowercase();
    let plain = (1..=MAX_VICEMODS_ID_LEN).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b));
    if plain {
        return id;
    }
    let hash = ring::digest::digest(&ring::digest::SHA256, project_key(repo).as_bytes());
    let hex: String = hash.as_ref()[..VICEMODS_HASH_BYTES]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("b-{hex}")
}

#[derive(Serialize, Deserialize)]
pub(crate) struct RustInstall {
    pub(crate) executable: Option<PathBuf>,
    /// The program is a VIctory build under its own name (`valhalla`): played as one.
    #[serde(default)]
    pub(crate) victory: bool,
}

pub(crate) fn rust_install_file(repo: &str) -> PathBuf {
    target_dir(repo).join("mandyhub-rust.json")
}

pub(crate) fn record_rust_install(repo: &str, install: &RustInstall) -> Result<(), String> {
    let marker = rust_install_file(repo);
    let temporary = marker.with_extension("tmp");
    let record = serde_json::to_vec(install).map_err(|error| error.to_string())?;
    std::fs::write(&temporary, record)
        .and_then(|_| std::fs::rename(&temporary, &marker))
        .map_err(|error| format!("Could not record the installed Rust project: {error}"))
}

pub(crate) fn rust_install(repo: &str) -> Option<RustInstall> {
    serde_json::from_slice(&std::fs::read(rust_install_file(repo)).ok()?).ok()
}

pub(crate) fn project_installed(repo: &str) -> bool {
    if crate::online::channels::is_custom(repo) {
        return crate::online::channels::custom_package().is_some();
    }
    match rust_install(repo) {
        Some(install) => install
            .executable
            .is_none_or(|exe| target_dir(repo).join(exe).is_file()),
        None => built_exe(repo).is_file(),
    }
}

/// The commit an installed build was made from, written after a build.
pub(crate) fn built_file(repo: &str) -> PathBuf {
    target_dir(repo).join("built-from.txt")
}

/// The build an update replaced, kept for one restore (previous.rs). Not the saves.
pub(crate) fn previous_dir(repo: &str) -> PathBuf {
    workspace().join("previous").join(slug(repo))
}

pub(crate) fn installed_exe(repo: &str) -> PathBuf {
    match rust_install(repo).and_then(|install| install.executable) {
        Some(exe) => target_dir(repo).join(exe),
        None => built_exe(repo),
    }
}

/// A channel build's package: the folder above `bin\larp-multiplayer.exe` that holds
/// `bin\launch.ps1` (online::client). None for another build, or one not installed.
pub(crate) fn channel_package(repo: &str) -> Option<PathBuf> {
    if crate::online::channels::is_custom(repo) {
        return crate::online::channels::custom_package();
    }
    package_of(&installed_exe(repo))
}

/// The package a channel build's program is in: the folder above its `bin`, with `launch.ps1`.
pub(crate) fn package_of(exe: &Path) -> Option<PathBuf> {
    exe.parent()
        .and_then(Path::parent)
        .filter(|dir| dir.join("bin").join("launch.ps1").is_file())
        .map(Path::to_path_buf)
}

/// Written once the launcher set a build's game settings up for this PC (pc_settings.rs), by
/// the player's "Configure for my PC" or at a start: a start does not do it again.
pub(crate) fn pc_settings_marker(repo: &str) -> PathBuf {
    project_state(repo).join("pc-settings-applied.txt")
}

pub(crate) fn repo_state(project: &Project) -> RepoState {
    let mut state = repo_state_of_build(project);
    if state.installed {
        state.own_launcher = own_launcher_of(project);
    }
    state
}

/// What is installed of `project`, and the newest version online.
/// How `project` was installed when it came from a release or a download link, for its update check.
/// Not for a ROME VI channel: its package is a zip too, and so leaves the same record, but its
/// newest version is the portal's, never a GitHub release's (else no update was ever found).
pub(crate) fn installed_release(
    project: &Project,
    target: &Path,
) -> Option<crate::build::release::Record> {
    if project.is_channel() {
        return None;
    }
    crate::build::release::read(target).filter(|r| r.kind != crate::build::release::Kind::Repo)
}

pub(crate) fn repo_state_of_build(project: &Project) -> RepoState {
    if let Some(exe) = project.archive_program() {
        return RepoState {
            installed: crate::platform::is_program(&exe),
            activity: crate::projects::build_activity::BuildActivity::read(&target_dir(
                &project.repo,
            )),
            ..RepoState::default()
        };
    }
    if let Some(exe) = &project.local_exe {
        // A release folder found on this PC tells its version (found_update.rs); the newest is
        // its repo's latest release. With no version told, no update is claimed.
        let installed = Path::new(exe).is_file();
        let version = installed
            .then(|| crate::projects::found_update::version_of(Path::new(exe)))
            .flatten();
        let remote = version
            .as_ref()
            .filter(|_| !project.off_github() && project.listing.nuked.is_none())
            .and_then(|_| crate::build::release::github_repo(&project.repo))
            .and_then(|repo| crate::build::release::latest(&repo).ok().flatten())
            .map(|latest| latest.tag);
        return RepoState {
            installed,
            built: Some(version.unwrap_or_else(|| "local".into())),
            remote,
            ..RepoState::default()
        };
    }
    // Installed from its release: the version is the release's tag, and the newest is the latest
    // release's (an answer GitHub has not changed costs nothing from the hourly limit).
    // From a download link: the newest is what the link offers now (download.rs).
    if let Some(record) = installed_release(project, &target_dir(&project.repo)) {
        let built = std::fs::read_to_string(built_file(&project.repo))
            .ok()
            .map(|s| s.trim().to_string());
        return RepoState {
            checking: false,
            installed: project_installed(&project.repo),
            remote: if project.off_github() {
                None
            } else if let Some(source) = &record.source {
                crate::net::download::current_tag(source)
            } else {
                crate::build::release::github_repo(&project.repo)
                    .and_then(|repo| crate::build::release::latest(&repo).ok().flatten())
                    .map(|latest| same_version_as(built.as_deref(), latest.tag))
            },
            built,
            activity: crate::projects::build_activity::BuildActivity::read(&target_dir(
                &project.repo,
            )),
            own_launcher: None,
        };
    }
    RepoState {
        checking: false,
        installed: project_installed(&project.repo),
        built: std::fs::read_to_string(built_file(&project.repo))
            .ok()
            .map(|s| s.trim().to_string()),
        // A taken-down project is not fetched from its repo again: its copy stays as it is.
        // A channel's newest client version on the portal (online::client).
        remote: if let Some(channel) = crate::online::channels::of(&project.repo) {
            crate::online::client::latest(channel)
                .ok()
                .flatten()
                .inspect(|build| remember_channel_hash(&project.repo, build))
                .map(|build| build.version)
        } else if project.is_source_archive()
            || project.listing.nuked.is_some()
            || is_download(project)
        {
            None
        } else {
            remote_head(project)
        },
        activity: crate::projects::build_activity::BuildActivity::read(&target_dir(&project.repo)),
        own_launcher: None,
    }
}

/// A SHA-256 written as hex, in characters.
const SHA256_HEX_LEN: usize = 64;

/// A channel build installed before the launcher kept its package's hash: when the installed
/// version is the portal's newest, the portal's hash of it is the build's identity.
pub(crate) fn remember_channel_hash(repo: &str, newest: &crate::online::client::Build) {
    let file = archive_hash_file(repo);
    if file.exists() || !project_installed(repo) {
        return;
    }
    let installed = std::fs::read_to_string(build_version_file(repo)).unwrap_or_default();
    if installed.trim() == newest.version
        && newest.sha256.len() == SHA256_HEX_LEN
        && newest.sha256.bytes().all(|b| b.is_ascii_hexdigit())
    {
        let _ = std::fs::write(file, newest.sha256.to_ascii_lowercase());
    }
}

/// The note on a kept install the list no longer carries. Settings only; the window shows its own wording.
pub(crate) const REMOVED_NOTE: &str = "Removed from the project list. The installed copy is kept.";

/// The installs to keep, given the list: each installed project the list has, as it has it now;
/// and each earlier kept project the list no longer has, while it is still installed (marked removed).
/// A project that is no longer installed is dropped.
pub(crate) fn keep_installed(
    previous: &[Project],
    list: &[Project],
    installed: impl Fn(&str) -> bool,
) -> Vec<Project> {
    let mut kept: Vec<Project> = list
        .iter()
        .filter(|p| installed(&p.repo))
        .cloned()
        .collect();
    for old in previous {
        let key = project_key(&old.repo);
        let listed = list.iter().any(|p| project_key(&p.repo) == key);
        let already = kept.iter().any(|k| project_key(&k.repo) == key);
        if listed || already || !installed(&old.repo) {
            continue;
        }
        let mut gone = old.clone();
        if gone.listing.nuked.is_none() {
            gone.listing.nuked = Some(REMOVED_NOTE.into());
        }
        kept.push(gone);
    }
    kept
}

#[cfg(test)]
pub(crate) fn listed_project(repo: &str) -> Project {
    Project {
        custom: false,
        repo: repo.into(),
        ..test_project()
    }
}

/// What a project's build says about it (`Project` itself is in projects/model.rs, which may not
/// name the build).
impl Project {
    pub(crate) fn runs_standalone(&self) -> bool {
        self.archive_exe
            .as_deref()
            .is_some_and(|exe| !crate::build::zip::is_victory(exe))
            || rust_install(&self.repo).is_some_and(|install| !install.victory)
    }
}

/// The SHA-256 of an imported ZIP, recorded at import: the build's identity (session_record.rs).
pub(crate) fn archive_hash_file(repo: &str) -> PathBuf {
    target_dir(repo).join("archive-sha256.txt")
}

/// The signed manifest a channel's build was installed with (net/release_manifest.rs), next to the
/// archive's hash. Missing when nothing confirmed the build.
pub(crate) fn release_manifest_file(repo: &str) -> PathBuf {
    target_dir(repo).join("release-manifest.jws")
}

/// The version a channel install recorded for its build (the feed's `version`), next to the
/// archive's hash. Installing from a channel writes it.
pub(crate) fn build_version_file(repo: &str) -> PathBuf {
    target_dir(repo).join("build-version.txt")
}

/// The longest build version read from an install's record, in bytes.
const MAX_BUILD_VERSION_LEN: usize = 64;

pub(crate) fn build_version(project: &Project) -> Option<String> {
    let text = std::fs::read_to_string(build_version_file(&project.repo)).ok()?;
    let version = text.trim();
    (!version.is_empty() && version.len() <= MAX_BUILD_VERSION_LEN).then(|| version.to_owned())
}

/// The build `project` is: its commit, or its imported archive's hash (`git:…` / `zip:…`).
pub(crate) fn build_identity(project: &Project) -> Option<String> {
    let built = std::fs::read_to_string(built_file(&project.repo)).ok();
    let archive = std::fs::read_to_string(archive_hash_file(&project.repo)).ok();
    crate::bench::session_record::build_id(built.as_deref(), archive.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Saved;

    #[test]
    fn a_mark_is_kept_once_whatever_the_case_of_its_repo() {
        let mut favorites = Vec::new();
        mark(&mut favorites, "Owner/Build", true);
        mark(&mut favorites, "owner/build", true);
        mark(&mut favorites, "https://example.com/A.git", true);
        assert_eq!(favorites, ["owner/build", "https://example.com/A.git"]);
        mark(&mut favorites, "OWNER/build", false);
        mark(&mut favorites, "owner/unknown", false);
        assert_eq!(favorites, ["https://example.com/A.git"]);
        // Settings written before favourites existed still load, and an empty list is not
        // written. Those that list watched projects (no longer a feature) load too.
        let saved: Saved = serde_json::from_str("{}").unwrap();
        assert!(saved.favorites.is_empty());
        let old: Saved = serde_json::from_str(r#"{"watched":["owner/build"]}"#).unwrap();
        assert!(old.favorites.is_empty());
        // Settings written before the quit hotkey existed have it on, as Alt+F4.
        assert_eq!(saved.quit_hotkey.to_string(), "Alt+F4");
        let json = serde_json::to_string(&saved).unwrap();
        assert!(
            !json.contains("favorites") && !json.contains("watched"),
            "{json}"
        );
    }

    #[test]
    fn an_installed_project_stays_when_the_list_drops_or_takes_it_down() {
        let installed = |repo: &str| repo != "owner/uninstalled";
        let list = [
            listed_project("owner/kept"),
            listed_project("owner/uninstalled"),
        ];
        // First look: only the installed one is kept, as the list has it.
        let first = keep_installed(&[], &list, installed);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].repo, "owner/kept");
        assert!(first[0].listing.nuked.is_none());
        // VIPortLive drops it: the copy stays, marked removed, so it can be played but not updated.
        let dropped = keep_installed(&first, &[], installed);
        assert_eq!(dropped.len(), 1);
        assert_eq!(dropped[0].repo, "owner/kept");
        assert_eq!(dropped[0].listing.nuked.as_deref(), Some(REMOVED_NOTE));
        // It is listed again: the list's own entry replaces the copy.
        let back = keep_installed(&dropped, &[listed_project("owner/kept")], installed);
        assert_eq!(back.len(), 1);
        assert!(back[0].listing.nuked.is_none());
        // Uninstalled: nothing is kept any more.
        let gone = keep_installed(&dropped, &[], |_| false);
        assert!(gone.is_empty());
    }

    #[test]
    fn a_channel_build_is_checked_on_the_portal_not_as_a_release() {
        // A channel's package is a zip, so its install leaves the same record a GitHub release's
        // zip does; read as one, its update check never asked the portal and found nothing.
        let target =
            std::env::temp_dir().join(format!("romevi-channel-record-{}", std::process::id()));
        std::fs::create_dir_all(&target).unwrap();
        let record = crate::build::release::Record {
            tag: "0.1.0".into(),
            asset: crate::online::client::FILE.into(),
            kind: crate::build::release::Kind::Zip,
            source: None,
        };
        crate::build::release::write(&target, &record).unwrap();
        let from_github = Project {
            repo: "owner/project".into(),
            ..test_project()
        };
        assert_eq!(installed_release(&from_github, &target), Some(record));
        for channel in ["romevi://dev", "romevi://release"] {
            let project = Project {
                repo: channel.into(),
                ..test_project()
            };
            assert!(project.is_channel());
            assert_eq!(installed_release(&project, &target), None, "{channel}");
        }
        std::fs::remove_dir_all(&target).unwrap();
    }
}
