// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Vice Mods VI's status file (contract schema 1, §4): what the app says about itself, read and
//! never written here. `%LOCALAPPDATA%\ViceMods\integration\status.json` (the app's data folder,
//! or `VICEMODS_DATA_DIR`, followed to where the app moved it: [`data_dir`]), rewritten by the app on sign-in or out, a deploy, install-list
//! changes, a game start or stop, and at its start.
//!
//! An older app writes no file: [`read`] gives None, and the window shows the plain behaviour
//! ("Unknown"), never a guessed state. A file that does not read strictly (a newer schema, a
//! field of the wrong kind) counts as missing too. Unknown keys are ignored.

use serde::Deserialize;
use std::path::{Path, PathBuf};

/// The schema this launcher reads; a higher one is refused.
const SCHEMA: u64 = 1;
/// The largest status file read, in bytes.
const LIMIT: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum Auth {
    #[serde(rename = "signedIn")]
    SignedIn,
    /// Signed in, offline, within the app's grace period: it still deploys and plays.
    #[serde(rename = "offlineGrace")]
    OfflineGrace,
    /// Signed out, and any state the app names that this launcher does not know (the app
    /// writes those as `signedOut` too).
    #[serde(rename = "signedOut", other)]
    SignedOut,
}

/// A mod in an install's library or a profile.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct ModEntry {
    /// `owner/slug`.
    #[serde(rename = "ref")]
    pub reference: String,
    /// Its name, when the app gives one (the window shows the slug otherwise).
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub on: bool,
    /// The runtimes that load it (`cnf-larp`, `revictory`, …); empty when the app did not say.
    #[serde(default)]
    pub loaders: Vec<String>,
}

/// A profile ("preset" in the launcher's words) of one install.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct Profile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub mods: Vec<ModEntry>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct Method {
    pub id: String,
    #[serde(default)]
    pub version: Option<String>,
}

/// One game install the app manages (a game folder and the program it starts).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Install {
    pub id: String,
    #[serde(default)]
    pub root: Option<String>,
    #[serde(default)]
    pub program: Option<String>,
    /// The launcher's build the install starts now (the last played). Not whether a build is
    /// set up: that is [`Self::romevi_builds`].
    #[serde(default, rename = "leonidampBuild")]
    pub romevi_build: Option<String>,
    /// Every launcher build the player confirmed on this install (vicemods.json, §1, §4);
    /// `play?build=` switches the install to one of them.
    #[serde(default, rename = "leonidampBuilds")]
    pub romevi_builds: Vec<String>,
    #[serde(default)]
    pub method: Option<Method>,
    #[serde(default)]
    pub mods_on: u32,
    #[serde(default)]
    pub mods: Vec<ModEntry>,
    #[serde(default)]
    pub profiles: Vec<Profile>,
    /// The folders the app deploys into, when it says (an app that doesn't: only `root`).
    #[serde(default)]
    pub folders: Folders,
}

/// An install's deploy folders: `game:`, `mods:` and the mod loader's module folder (`launcher:`).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub(crate) struct Folders {
    #[serde(default)]
    pub game: Option<String>,
    #[serde(default)]
    pub mods: Option<String>,
    #[serde(default)]
    pub launcher: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Status {
    pub schema: u64,
    #[serde(default)]
    pub app_version: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
    /// The links this app handles beyond the old ones (`games/detect`, `play`, `profile`, …).
    #[serde(default)]
    pub supports: Vec<String>,
    pub auth: Auth,
    /// The closed-alpha `tester` role. Read, but no longer a condition for anything.
    #[serde(default)]
    pub tester: bool,
    #[serde(default)]
    pub game_running: bool,
    #[serde(default)]
    pub installs: Vec<Install>,
}

impl Status {
    /// The app handles `what` (`play`, `games/detect`, `profile`, …).
    pub(crate) fn supports(&self, what: &str) -> bool {
        self.supports.iter().any(|supported| supported == what)
    }

    /// Signed in (or within the offline grace): mods can be installed and played.
    pub(crate) fn signed_in(&self) -> bool {
        matches!(self.auth, Auth::SignedIn | Auth::OfflineGrace)
    }

    /// The install that holds this build, confirmed from the launcher's list
    /// (`leonidampBuilds`): the build is set up there ("Ready", else "Not linked").
    pub(crate) fn linked(&self, build: &str) -> Option<&Install> {
        self.installs
            .iter()
            .find(|install| install.romevi_builds.iter().any(|linked| linked == build))
    }
}

/// The app's data folder: `VICEMODS_DATA_DIR` when set to an absolute folder, else
/// `%LOCALAPPDATA%\ViceMods`, then wherever the app moved it ([`follow_moves`]). None off
/// Windows.
pub(crate) fn data_dir() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let start = std::env::var_os("VICEMODS_DATA_DIR")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("ViceMods"))
        })?;
    Some(follow_moves(start))
}

/// Follows the `dataDir` pointer the app's "Move data folder" leaves in `config.json`, the way
/// the app itself does (vicemods6-app `config.rs`, `resolve_data_dir`): at most four hops, only
/// to an absolute folder that exists, never back to the same one. A missing or unreadable
/// `config.json` ends the walk where it is.
fn follow_moves(start: PathBuf) -> PathBuf {
    #[derive(Deserialize)]
    struct Config {
        #[serde(rename = "dataDir")]
        data_dir: Option<String>,
    }
    let pointer = |dir: &Path| -> Option<PathBuf> {
        let text = std::fs::read_to_string(dir.join("config.json")).ok()?;
        let config: Config = serde_json::from_str(&text).ok()?;
        config.data_dir.map(PathBuf::from)
    };
    let mut dir = start;
    for _ in 0..4 {
        match pointer(&dir) {
            Some(next) if next.is_absolute() && next != dir && next.is_dir() => dir = next,
            _ => break,
        }
    }
    dir
}

/// The status file's path.
pub(crate) fn path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("integration").join("status.json"))
}

/// A status file's contents, read strictly: None for a newer schema or a malformed file.
pub(crate) fn parse(bytes: &[u8]) -> Option<Status> {
    let status: Status = serde_json::from_slice(bytes).ok()?;
    (status.schema >= 1 && status.schema <= SCHEMA).then_some(status)
}

/// What the app says now, or None (no file: an older app or none at all). Tests never look.
pub(crate) fn read() -> Option<Status> {
    if cfg!(test) {
        return None;
    }
    read_from(&path()?)
}

/// [`read`], read again only when the file's time or size changed (the window asks often).
pub(crate) fn cached() -> Option<std::sync::Arc<Status>> {
    use std::sync::{Arc, Mutex, OnceLock};
    // Keyed by the path too: after the app moves its data folder, the file is another one.
    type Seen = Option<(
        PathBuf,
        Option<std::time::SystemTime>,
        u64,
        Option<Arc<Status>>,
    )>;
    static LAST: OnceLock<Mutex<Seen>> = OnceLock::new();
    if cfg!(test) {
        return None;
    }
    let path = path()?;
    let meta = std::fs::metadata(&path).ok();
    let key = (
        meta.as_ref().and_then(|found| found.modified().ok()),
        meta.as_ref().map_or(0, |found| found.len()),
    );
    let mut last = LAST.get_or_init(|| Mutex::new(None)).lock().unwrap();
    if let Some((seen, time, len, status)) = last.as_ref() {
        if *seen == path && (*time, *len) == key {
            return status.clone();
        }
    }
    let status = meta.and_then(|_| read_from(&path)).map(Arc::new);
    *last = Some((path, key.0, key.1, status.clone()));
    status
}

pub(crate) fn read_from(path: &Path) -> Option<Status> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > LIMIT {
        return None;
    }
    parse(&bytes)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const SAMPLE: &str = r#"{
      "schema": 1,
      "appVersion": "0.2.14",
      "updatedAt": "2026-12-08T20:00:00Z",
      "supports": ["games/detect", "play", "play?profile", "profile", "profile/new", "profile/import", "profile/mod", "install?profile"],
      "auth": "signedIn",
      "tester": true,
      "gameRunning": false,
      "somethingNew": {"ignored": true},
      "installs": [
        {
          "id": "01M",
          "root": "D:\\GTA VI",
          "program": "D:\\romevi\\target\\larpcity_larp\\release\\larp.exe",
          "leonidampBuild": "larpcity_larp",
          "leonidampBuilds": ["larpcity_larp"],
          "method": { "id": "cnf-larp", "version": "3.1.4" },
          "modsOn": 3,
          "mods": [{ "ref": "maksim-mods/menyoo", "version": "1.2.0", "on": true, "loaders": ["cnf-larp"] }],
          "profiles": [
            { "id": "p1", "name": "Driving", "active": true,
              "mods": [{ "ref": "maksim-mods/menyoo", "version": "1.2.0", "on": true, "loaders": ["cnf-larp"] }] }
          ]
        },
        { "id": "01N", "program": "C:/Games/Other/victory.exe" }
      ]
    }"#;

    #[test]
    fn reads_the_contract_sample_and_ignores_unknown_keys() {
        let status = parse(SAMPLE.as_bytes()).expect("reads");
        assert_eq!(status.auth, Auth::SignedIn);
        assert!(
            status.supports.iter().any(|supported| supported == "play")
                && status.tester
                && !status.game_running
        );
        let install = status.linked("larpcity_larp").expect("by build id");
        assert_eq!(install.mods_on, 3);
        assert_eq!(install.profiles[0].name, "Driving");
        assert_eq!(install.mods[0].loaders, ["cnf-larp"]);
    }

    #[test]
    fn refuses_a_newer_schema_and_malformed_files() {
        assert!(parse(br#"{"schema": 2, "auth": "signedIn"}"#).is_none());
        assert!(parse(br#"{"schema": 0, "auth": "signedIn"}"#).is_none());
        assert!(parse(br#"{"schema": "1", "auth": "signedIn"}"#).is_none());
        // A state the launcher does not know reads as signed out, as the app writes it.
        let odd = parse(br#"{"schema": 1, "auth": "maybe"}"#).unwrap();
        assert_eq!(odd.auth, Auth::SignedOut);
        // Several of the launcher's builds on one install: every confirmed one is linked;
        // the one it starts now is not the test.
        let shared = parse(
            br#"{"schema": 1, "auth": "signedIn", "installs": [{"id": "01M", "leonidampBuild": "c_other", "leonidampBuilds": ["a_larp", "b_cnf"]}]}"#,
        )
        .unwrap();
        assert_eq!(
            shared.linked("b_cnf").map(|install| install.id.as_str()),
            Some("01M")
        );
        assert_eq!(
            shared.linked("a_larp").map(|install| install.id.as_str()),
            Some("01M")
        );
        assert!(shared.linked("c_other").is_none());
        assert!(parse(br#"{"schema": 1}"#).is_none());
        assert!(parse(b"not json").is_none());
        let old = parse(br#"{"schema": 1, "auth": "offlineGrace"}"#).unwrap();
        assert!(
            old.auth == Auth::OfflineGrace && old.installs.is_empty() && old.supports.is_empty()
        );
    }

    #[test]
    fn follows_a_moved_data_folder() {
        let root = std::env::temp_dir().join(format!("vl-vm-moved-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (first, moved, again) = (
            root.join("ViceMods"),
            root.join("Moved"),
            root.join("Again"),
        );
        for dir in [&first, &moved, &again] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let point = |from: &Path, to: serde_json::Value| {
            let config = serde_json::json!({ "dataDir": to, "apiUrl": "http://localhost:8787" });
            std::fs::write(from.join("config.json"), config.to_string()).unwrap();
        };
        // No config.json, or one without `dataDir`: the folder itself.
        assert_eq!(follow_moves(first.clone()), first);
        std::fs::write(first.join("config.json"), "{}").unwrap();
        assert_eq!(follow_moves(first.clone()), first);
        // Moved, then moved again: followed to the last one.
        point(&first, moved.to_string_lossy().into());
        assert_eq!(follow_moves(first.clone()), moved);
        point(&moved, again.to_string_lossy().into());
        assert_eq!(follow_moves(first.clone()), again);
        // A pointer to a folder that is gone, a relative one, or a loop: the walk stops.
        point(&again, root.join("gone").to_string_lossy().into());
        assert_eq!(follow_moves(first.clone()), again);
        point(&again, "relative".into());
        assert_eq!(follow_moves(first.clone()), again);
        point(&again, first.to_string_lossy().into());
        let looped = follow_moves(first.clone());
        assert!([&first, &moved, &again].contains(&&looped));
        // A config.json that is not JSON ends the walk there.
        std::fs::write(moved.join("config.json"), "not json").unwrap();
        assert_eq!(follow_moves(first.clone()), moved);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_missing_or_huge_file_reads_as_none() {
        let dir = std::env::temp_dir().join(format!("vl-vm-status-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(read_from(&dir.join("status.json")).is_none());
        let big = dir.join("big.json");
        std::fs::write(&big, vec![b' '; (LIMIT + 10) as usize]).unwrap();
        assert!(read_from(&big).is_none());
        let ok = dir.join("ok.json");
        std::fs::write(&ok, SAMPLE).unwrap();
        assert!(read_from(&ok).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
