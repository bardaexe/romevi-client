// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The anti-cheat, as far as the launcher and the portal are concerned: a separate program with a
//! license of its own, which is not in this repository (docs/ANTI-CHEAT.md).
//!
//! - Its download from the portal ([`prepare`]): used only when its manifest is signed with one of
//!   the keys built into this launcher, and checked again before each start.
//! - Its messages to the portal ([`carry`]), which the launcher sends with the player's sign-in and
//!   cannot read.
//! - Its session, which a join names to the portal ([`named`]), and how it is, for the window
//!   ([`state`]).
//!
//! Starting it beside the game is `play/guard.rs`.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use super::client::{self, Package};
use super::feed::Channel;
use crate::core::brand::GUARD_KEYS;
use crate::net::release_manifest::{check, open, Checked, Wanted};
use crate::net::transfer::{Miss, Source};

/// Where the portal names the newest one, for a signed-in launcher only.
const NEWEST: &str = "/api/v1/launcher/guard/program";
/// The product and the channel its manifest names.
const PRODUCT: &str = "guard";
/// The program, and its manifest beside it, in the download and on this PC.
pub(crate) const PROGRAM: &str = "romevi-guard.exe";
const MANIFEST: &str = "romevi-guard.manifest";
/// The largest program and manifest taken out of the download, in bytes.
const PROGRAM_MAX: u64 = 128 * 1024 * 1024;
const MANIFEST_MAX: u64 = 64 * 1024;
/// The largest download, in bytes.
const DOWNLOAD_MAX: u64 = PROGRAM_MAX;
/// The largest answer of the portal carried back, in bytes.
const ANSWER_MAX: u64 = 512 * 1024;
/// The status told for a portal that was not reached.
const NOT_REACHED: u16 = 0;

/// How the anti-cheat is, as the window shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum State {
    /// There is none for this launcher.
    None,
    /// Developer mode and a developer's own build run without it.
    Off,
    /// It is here and starts with the game.
    Installed,
    /// It started and has no session yet.
    Opening,
    /// It has a session; the game is starting.
    Ready,
    /// It runs beside the game.
    Watching,
    /// It can't reach the portal now, and tries again.
    Offline,
    /// The portal gives this player no session.
    Refused,
    /// The portal wants a newer one.
    Outdated,
    /// It ended while the game still ran.
    Stopped,
}

impl State {
    /// What the window shows: in Developer mode that it is off, unless one still runs beside a game
    /// started before Developer mode was turned on.
    pub(crate) fn shown(self, developer: bool) -> Self {
        let runs = matches!(
            self,
            State::Opening | State::Ready | State::Watching | State::Offline
        );
        match developer && !runs {
            true => State::Off,
            false => self,
        }
    }
}

/// The state and session of the newest start; an earlier one's late words change nothing.
struct Now {
    start: u64,
    state: Option<State>,
    session: Option<String>,
}

static NOW: Mutex<Now> = Mutex::new(Now {
    start: 0,
    state: None,
    session: None,
});
static STARTS: AtomicU64 = AtomicU64::new(1);

/// One start of the anti-cheat: what it says of itself goes through here.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Start(u64);

impl Start {
    pub(crate) fn new() -> Self {
        let start = STARTS.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut now) = NOW.lock() {
            *now = Now {
                start,
                state: Some(State::Opening),
                session: None,
            };
        }
        Self(start)
    }

    pub(crate) fn says(self, state: State, session: Option<String>) {
        if let Ok(mut now) = NOW.lock() {
            if now.start == self.0 {
                now.state = Some(state);
                now.session = session;
            }
        }
    }
}

fn session() -> Option<String> {
    NOW.lock().ok()?.session.clone()
}

/// The body of a join, which names the session to the portal while there is one.
pub(super) fn named(mut join: serde_json::Value) -> serde_json::Value {
    if let Some(session) = session() {
        join["guard_session"] = session.into();
    }
    join
}

/// How the anti-cheat is now. `folder` is where it is kept.
pub(crate) fn state(folder: &Path) -> State {
    let Ok(mut now) = NOW.lock() else {
        return State::None;
    };
    *now.state.get_or_insert_with(|| {
        let here = !GUARD_KEYS.is_empty() && !kept(folder).is_empty();
        if here {
            State::Installed
        } else {
            State::None
        }
    })
}

/// The kept versions' folders, the newest first.
fn kept(folder: &Path) -> Vec<PathBuf> {
    let mut kept: Vec<_> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().join(PROGRAM).is_file())
        .map(|entry| {
            let made = entry.metadata().and_then(|data| data.modified()).ok();
            (made, entry.path())
        })
        .collect();
    kept.sort();
    kept.into_iter().rev().map(|(_, path)| path).collect()
}

/// The program in `folder`, held so that it can't be changed until it runs.
pub(crate) struct Confirmed {
    pub program: PathBuf,
    /// Its version, as its manifest says.
    pub version: String,
    _held: std::fs::File,
}

/// The program in a version's folder, when it is the one its manifest names and a key of `keys`
/// signed that manifest. Anything less is not started.
fn confirmed(folder: &Path, keys: &[&str]) -> Result<Confirmed, String> {
    let program = folder.join(PROGRAM);
    let read = |error: std::io::Error| error.to_string();
    let manifest = std::fs::read_to_string(folder.join(MANIFEST)).map_err(read)?;
    let mut held = crate::platform::open_unchanging(&program).map_err(read)?;
    let size = held.metadata().map_err(read)?.len();
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    std::io::copy(&mut held, &mut Hashing(&mut digest)).map_err(read)?;
    let sha256 = super::join::hex(digest.finish().as_ref());
    let version = open(&manifest, keys)
        .map(|manifest| manifest.version)
        .unwrap_or_default();
    let wanted = Wanted {
        product: PRODUCT,
        channel: Channel::Release.id(),
        platform: "windows",
        version: &version,
        name: PROGRAM,
        size,
        sha256: &sha256,
    };
    match check(Some(manifest), &wanted, keys)? {
        Checked::Official(_) => Ok(Confirmed {
            program,
            version,
            _held: held,
        }),
        Checked::Unconfirmed(why) => Err(why.reason().into()),
    }
}

struct Hashing<'a>(&'a mut ring::digest::Context);

impl std::io::Write for Hashing<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Takes the program and its manifest out of the download into a version's folder.
fn unpack(file: &Path, folder: &Path) -> Result<(), String> {
    let file = std::fs::File::open(file).map_err(|error| error.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| error.to_string())?;
    for (name, most) in [(PROGRAM, PROGRAM_MAX), (MANIFEST, MANIFEST_MAX)] {
        let entry = archive.by_name(name).map_err(|error| error.to_string())?;
        let mut bytes = Vec::new();
        entry
            .take(most + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        if bytes.len() as u64 > most {
            return Err(format!("{name} is too large"));
        }
        std::fs::write(folder.join(name), bytes).map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// The portal's newest anti-cheat.
#[derive(Debug, Deserialize)]
struct Newest {
    version: String,
    file_name: String,
    size: u64,
    sha256: String,
    url: String,
}

/// Reads the portal's answer: None while none is published. What the launcher could not keep or
/// check is an error.
fn read_newest(bytes: &[u8]) -> Result<Option<Newest>, String> {
    let newest: Option<Newest> =
        serde_json::from_slice(bytes).map_err(|_| "the portal's answer could not be read")?;
    match newest {
        Some(newest) if !client::valid_version(&newest.version) || newest.size > DOWNLOAD_MAX => {
            Err("the portal's answer could not be used".into())
        }
        newest => Ok(newest),
    }
}

fn newest() -> Result<Option<Newest>, String> {
    read_newest(&client::read_answer(client::portal_get(NEWEST)?)?)
}

/// The anti-cheat's file: at the link that came with the answer, then at one asked for anew, as a
/// link works for minutes.
struct Newer(Mutex<Option<String>>);

impl Source for Newer {
    fn open(&self, from: u64) -> Result<ureq::Response, Miss> {
        let link = self.0.lock().unwrap_or_else(|e| e.into_inner()).take();
        let link = match link {
            Some(link) => link,
            None => newest()
                .map_err(Miss::Away)?
                .map(|newest| newest.url)
                .ok_or_else(|| {
                    Miss::Refused(msg_str!("The portal could not be reached.").into())
                })?,
        };
        client::open_link(&link, from)
    }
}

/// Downloads `newest` into its folder; what is not signed as it should be is not kept.
fn install(folder: &Path, newest: &Newest, say: &dyn Fn(String)) -> Result<(), String> {
    let incoming = folder.join(format!("incoming-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&incoming);
    std::fs::create_dir_all(&incoming).map_err(|error| error.to_string())?;
    let archive = incoming.join("download.zip");
    let package = Package {
        name: &newest.file_name,
        size: newest.size,
        sha256: &newest.sha256.to_ascii_lowercase(),
    };
    let result = client::fetch(
        Arc::new(Newer(Mutex::new(Some(newest.url.clone())))),
        &package,
        &archive,
        say,
    )
    .and_then(|()| unpack(&archive, &incoming))
    .and_then(|()| confirmed(&incoming, GUARD_KEYS).map(drop))
    .and_then(|()| {
        let _ = std::fs::remove_file(&archive);
        let version = folder.join(&newest.version);
        let _ = std::fs::remove_dir_all(&version);
        std::fs::rename(&incoming, version).map_err(|error| error.to_string())
    });
    let _ = std::fs::remove_dir_all(&incoming);
    result
}

/// Whether this launcher can have an anti-cheat at all: one without a key to confirm it with has none,
/// looks for none and says nothing about it.
pub(crate) fn built_in() -> bool {
    !GUARD_KEYS.is_empty()
}

/// The anti-cheat ready to start from `folder`: the portal's newest one, else the newest kept one
/// that is confirmed. None: there is none, and the log of a launcher that could have one says so.
pub(crate) fn prepare(folder: &Path, say: &dyn Fn(String)) -> Option<Confirmed> {
    if !built_in() {
        return None;
    }
    match newest() {
        Ok(Some(newest)) if confirmed(&folder.join(&newest.version), GUARD_KEYS).is_err() => {
            match install(folder, &newest, say) {
                Ok(()) => say(format!("The anti-cheat is now version {}.", newest.version)),
                Err(error) => say(format!("The anti-cheat could not be updated: {error}")),
            }
        }
        Ok(_) => {}
        Err(error) => say(format!("The anti-cheat was not looked up: {error}")),
    }
    let kept = kept(folder);
    let found = kept.iter().find_map(|version| {
        confirmed(version, GUARD_KEYS)
            .map_err(|error| say(format!("A kept anti-cheat is not used: {error}")))
            .ok()
    });
    match &found {
        // One that still runs keeps its folder until the next time.
        Some(found) => kept
            .iter()
            .filter(|version| !found.program.starts_with(version))
            .for_each(|version| drop(std::fs::remove_dir_all(version))),
        None => say(NO_ANTI_CHEAT.into()),
    }
    found
}

/// What the start's log says without an anti-cheat.
const NO_ANTI_CHEAT: &str = "This launcher comes without the anti-cheat. Everything else works as usual, only protected servers can't be joined.";

/// Which of the anti-cheat's two messages it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum About {
    Session,
    Report,
}

/// Sends the anti-cheat's message to the portal as it is, and gives back the answer's status and
/// bytes. Blocks on the network.
pub(crate) fn carry(about: About, body: &[u8]) -> (u16, Vec<u8>) {
    let Some(token) = super::account::token() else {
        return (NOT_REACHED, Vec::new());
    };
    let route = match about {
        About::Session => "session",
        About::Report => "reports",
    };
    let url = format!(
        "{}/api/v1/launcher/guard/{route}",
        crate::core::brand::portal_url()
    );
    let sent = super::account::ACCOUNT_HTTP
        .agent()
        .post(&url)
        .set("Authorization", &format!("Bearer {token}"))
        .send_bytes(body);
    let response = match sent {
        Ok(response) | Err(ureq::Error::Status(_, response)) => response,
        Err(ureq::Error::Transport(_)) => return (NOT_REACHED, Vec::new()),
    };
    let status = response.status();
    let mut bytes = Vec::new();
    match response
        .into_reader()
        .take(ANSWER_MAX)
        .read_to_end(&mut bytes)
    {
        Ok(_) => (status, bytes),
        Err(_) => (NOT_REACHED, Vec::new()),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::net::release_manifest::testing::TestKey;
    use std::io::Write;

    /// Tests that change the one state there is run one after the other.
    pub(crate) static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("romevi-guard-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// A manifest for `program`, signed with `key`.
    fn manifest(key: &TestKey, product: &str, program: &[u8]) -> String {
        let sha256 = ring::digest::digest(&ring::digest::SHA256, program);
        key.sign(&serde_json::json!({
            "format": 1, "product": product, "channel": "release", "platform": "windows", "version": "0.1.0",
            "package": { "name": PROGRAM, "size": program.len(), "sha256": super::super::join::hex(sha256.as_ref()) },
        }))
    }

    fn archive(path: &Path, files: &[(&str, &[u8])]) {
        let mut archive = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (name, bytes) in files {
            archive
                .start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            archive.write_all(bytes).unwrap();
        }
        archive.finish().unwrap();
    }

    #[test]
    fn only_a_program_signed_for_it_is_used() {
        let folder = folder("signed");
        let (key, stranger) = (TestKey::new(), TestKey::new());
        let public = key.public();
        let keys = [public.as_str()];
        let program = b"MZ the program".as_slice();
        let download = folder.join("download.zip");
        let signed = manifest(&key, "guard", program);
        let look = |program: &[u8], manifest: &str| {
            let files = [(PROGRAM, program), (MANIFEST, manifest.as_bytes())];
            archive(&download, &files);
            unpack(&download, &folder)?;
            confirmed(&folder, &keys).map(|found| found.version)
        };
        assert_eq!(look(program, &signed), Ok("0.1.0".into()));
        // Another program, another product, another key, no key at all.
        assert!(look(b"MZ another one", &signed).is_err());
        assert!(look(program, &manifest(&key, "client", program)).is_err());
        assert!(look(program, &manifest(&stranger, "guard", program)).is_err());
        assert!(look(program, "nothing").is_err());
        assert!(look(program, &signed).is_ok());
        assert!(confirmed(&folder, &[]).is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_download_without_the_program_or_its_manifest_is_refused() {
        let folder = folder("incomplete");
        let download = folder.join("download.zip");
        for name in [PROGRAM, MANIFEST] {
            archive(&download, &[(name, b"x")]);
            assert!(unpack(&download, &folder).is_err());
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_portals_answer_names_a_version_that_can_be_a_folder() {
        let answer = |version: &str, size: u64| {
            let newest = serde_json::json!({ "version": version, "file_name": "a.zip", "size": size,
                "sha256": "AB", "url": "https://files.example/a.zip" });
            read_newest(newest.to_string().as_bytes()).map(|newest| newest.map(|n| n.version))
        };
        assert_eq!(answer("0.2.0", 5), Ok(Some("0.2.0".into())));
        assert!(answer("../0.2.0", 5).is_err());
        assert!(answer("0.2.0", DOWNLOAD_MAX + 1).is_err());
        assert_eq!(
            read_newest(b"null").map(|newest| newest.is_none()),
            Ok(true)
        );
        assert!(read_newest(b"<html>").is_err());
    }

    #[test]
    fn a_launcher_without_a_key_takes_none_and_says_nothing() {
        // Nothing signs an anti-cheat for this launcher yet; when a key is built in, this goes.
        assert!(GUARD_KEYS.is_empty());
        let folder = folder("none");
        std::fs::create_dir_all(folder.join("0.1.0")).unwrap();
        std::fs::write(folder.join("0.1.0").join(PROGRAM), "MZ").unwrap();
        let said = std::cell::RefCell::new(Vec::new());
        let found = prepare(&folder, &|line| said.borrow_mut().push(line));
        assert!(found.is_none());
        assert!(said.borrow().is_empty());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn developer_mode_shows_it_off_unless_one_still_runs() {
        for idle in [
            State::None,
            State::Installed,
            State::Refused,
            State::Stopped,
        ] {
            assert_eq!((idle.shown(true), idle.shown(false)), (State::Off, idle));
        }
        for runs in [State::Opening, State::Watching, State::Offline] {
            assert_eq!(runs.shown(true), runs);
        }
    }

    #[test]
    fn an_earlier_starts_late_words_change_nothing() {
        let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let folder = Path::new("nowhere");
        let first = Start::new();
        first.says(State::Watching, Some("one".into()));
        assert_eq!(session().as_deref(), Some("one"));
        let second = Start::new();
        assert_eq!((state(folder), session()), (State::Opening, None));
        first.says(State::Stopped, None);
        second.says(State::Ready, Some("two".into()));
        first.says(State::Stopped, None);
        assert_eq!(state(folder), State::Ready);
        let join = || named(serde_json::json!({ "audience": "a" }));
        assert_eq!(join()["guard_session"], "two");
        second.says(State::Installed, None);
        assert_eq!(join(), serde_json::json!({ "audience": "a" }));
    }
}
