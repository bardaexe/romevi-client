//! Vice Mods VI's status file (contract schema 1, §4): what the app says about itself, read and
//! never written here. `%LOCALAPPDATA%\ViceMods\integration\status.json` (the app's data folder,
//! or `VICEMODS_DATA_DIR`), rewritten by the app on sign-in or out, a deploy, install-list
//! changes, a game start or stop, and at its start.
//!
//! An older app writes no file: [`read`] gives None, and the window shows the plain behaviour
//! ("Unknown"), never a guessed state. A file that does not read strictly (a newer schema, a
//! field of the wrong kind) counts as missing too. Unknown keys are ignored.

use serde::Deserialize;
use std::path::{Path, PathBuf};

/// The schema this launcher reads; a higher one is refused.
const SCHEMA: u64 = 1;
/// The largest status file read.
const LIMIT: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum Auth {
    #[serde(rename = "signedIn")]
    SignedIn,
    #[serde(rename = "signedOut")]
    SignedOut,
    /// Signed in, offline, within the app's grace period: it still deploys and plays.
    #[serde(rename = "offlineGrace")]
    OfflineGrace,
}

/// A mod in an install's library or a profile.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct ModEntry {
    /// `owner/slug`.
    #[serde(rename = "ref")]
    pub reference: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub on: bool,
    /// The runtimes that load it (`cnf-larp`, `darner`, …); empty when the app did not say.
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
    /// The launcher's build id (vicemods.json, §1) when the install came from its list.
    #[serde(default)]
    pub vilauncher_build: Option<String>,
    #[serde(default)]
    pub method: Option<Method>,
    #[serde(default)]
    pub mods_on: u32,
    #[serde(default)]
    pub mods: Vec<ModEntry>,
    #[serde(default)]
    pub profiles: Vec<Profile>,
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
    #[serde(default)]
    pub tester: bool,
    #[serde(default)]
    pub game_running: bool,
    #[serde(default)]
    pub installs: Vec<Install>,
}

impl Status {
    /// The install that is this build: the one the app took from the launcher's list
    /// (`vilauncherBuild`), else the one whose program is the build's.
    pub(crate) fn install_for(&self, build: &str, program: Option<&Path>) -> Option<&Install> {
        self.installs
            .iter()
            .find(|i| i.vilauncher_build.as_deref() == Some(build))
            .or_else(|| {
                let program = program?;
                self.installs.iter().find(|i| {
                    i.program
                        .as_deref()
                        .is_some_and(|p| same_path(Path::new(p), program))
                })
            })
    }
}

/// Two paths as Windows compares them: case and slash direction aside.
pub(crate) fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        p.to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase()
    };
    norm(a) == norm(b)
}

/// The app's data folder: `VICEMODS_DATA_DIR` when set to an absolute folder, else
/// `%LOCALAPPDATA%\ViceMods`. None off Windows.
pub(crate) fn data_dir() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    if let Some(dir) = std::env::var_os("VICEMODS_DATA_DIR").map(PathBuf::from) {
        if dir.is_absolute() {
            return Some(dir);
        }
    }
    std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("ViceMods"))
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
      "supports": ["games/detect", "play", "profile"],
      "auth": "signedIn",
      "tester": true,
      "gameRunning": false,
      "somethingNew": {"ignored": true},
      "installs": [
        {
          "id": "01M",
          "root": "D:\\GTA VI",
          "program": "D:\\VILauncher\\target\\larpcity_larp\\release\\larp.exe",
          "vilauncherBuild": "larpcity_larp",
          "method": { "id": "cnf-larp", "version": "3.1.4" },
          "modsOn": 3,
          "mods": [{ "ref": "maksim-mods/menyoo", "version": "1.2.0", "on": true, "loaders": ["cnf-larp"] }],
          "profiles": [
            { "id": "p1", "name": "Driving", "active": true,
              "mods": [{ "ref": "maksim-mods/menyoo", "version": "1.2.0", "on": true, "loaders": ["cnf-larp"] }] }
          ]
        },
        { "id": "01N", "program": "C:/Games/Darner/darner.exe" }
      ]
    }"#;

    #[test]
    fn reads_the_contract_sample_and_ignores_unknown_keys() {
        let s = parse(SAMPLE.as_bytes()).expect("reads");
        assert_eq!(s.auth, Auth::SignedIn);
        assert!(s.supports.iter().any(|x| x == "play") && s.tester && !s.game_running);
        let i = s.install_for("larpcity_larp", None).expect("by build id");
        assert_eq!(i.mods_on, 3);
        assert_eq!(i.profiles[0].name, "Driving");
        assert_eq!(i.mods[0].loaders, ["cnf-larp"]);
    }

    #[test]
    fn finds_an_install_by_its_program_case_and_slashes_aside() {
        let s = parse(SAMPLE.as_bytes()).unwrap();
        let i = s
            .install_for(
                "someone_darner",
                Some(Path::new(r"c:\games\darner\DARNER.exe")),
            )
            .expect("by program");
        assert_eq!(i.id, "01N");
        assert!(s.install_for("someone_darner", None).is_none());
    }

    #[test]
    fn refuses_a_newer_schema_and_malformed_files() {
        assert!(parse(br#"{"schema": 2, "auth": "signedIn"}"#).is_none());
        assert!(parse(br#"{"schema": 0, "auth": "signedIn"}"#).is_none());
        assert!(parse(br#"{"schema": "1", "auth": "signedIn"}"#).is_none());
        assert!(parse(br#"{"schema": 1, "auth": "maybe"}"#).is_none());
        assert!(parse(br#"{"schema": 1}"#).is_none());
        assert!(parse(b"not json").is_none());
        let old = parse(br#"{"schema": 1, "auth": "offlineGrace"}"#).unwrap();
        assert!(
            old.auth == Auth::OfflineGrace && old.installs.is_empty() && old.supports.is_empty()
        );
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
