// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A game another launcher started, with ROME VI loaded in it as a mod, asks for a launcher
//! (`docs/ROMEVI-MOD.md`): one line on a pipe that every ROME VI program of this Windows user
//! answers by the same name, whether that is the open launcher or the one that runs beside such a
//! game (`window/companion.rs`). The answer is a link of the game's own, the same as a game this
//! launcher started has ([`super::join::GameLink`]).
//!
//! Which process asks is what Windows says of the pipe, never what the line says.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::attached;

/// The form of the line this launcher reads.
const VERSION: u32 = 1;
/// The longest line read: a game's whole environment is in it.
const LINE_MAX: u64 = 1 << 20;
/// How often the pipe's name is tried again while another ROME VI program has it.
const NAME_TAKEN_WAIT: std::time::Duration = std::time::Duration::from_secs(5);
/// How long after a failed accept the pipe is waited at again.
const ACCEPT_RETRY: std::time::Duration = std::time::Duration::from_millis(200);

/// The runtime the game runs in, as ROME VI in the game knows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct Runtime {
    /// Its name for the player, with its version ("VODKA 0.9.2").
    pub name: String,
    /// This very release was read; else it runs as its family's newest.
    pub known: bool,
}

/// What the runtime is told by, for a start into a server.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub(crate) struct Switches {
    /// The variable naming a folder it loads mods from, before its own.
    #[serde(default)]
    pub mods_folder: Option<String>,
    /// The variable that has it load that folder alone, where it has one.
    #[serde(default)]
    pub only_folder: Option<String>,
    /// The variable naming the folder it keeps saves in.
    #[serde(default)]
    pub data_folder: Option<String>,
    /// What turns the runtime's own Discord presence off, where it has one and can.
    #[serde(default)]
    pub presence_off: Option<Variable>,
}

/// A variable and what it is set to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub(crate) struct Variable {
    pub name: String,
    pub value: String,
}

impl Switches {
    /// Whether a start can leave out the mods of the runtime's own folder.
    pub(crate) fn holds_mods_back(&self) -> bool {
        self.mods_folder.is_some() && self.only_folder.is_some()
    }
}

/// Something of the player's in the data folder their game has, a file or a folder, and its place in
/// another one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub(crate) struct Kept {
    pub file: PathBuf,
    /// With `/`.
    pub place: String,
}

/// How the game was started, before ROME VI changed anything in it: to start it the same way again.
/// Kept in memory alone and never written or logged, as an environment may hold anything.
#[derive(Clone, Default, PartialEq, Eq, Deserialize)]
pub(crate) struct Start {
    /// The whole command line, as Windows gave it to the process.
    pub command_line: String,
    pub folder: PathBuf,
    pub environment: BTreeMap<String, String>,
}

/// The game's line.
#[derive(Deserialize)]
pub(crate) struct Attach {
    op: String,
    v: u32,
    /// The version of ROME VI in the game: its folder in ROME VI's home.
    pub version: String,
    pub runtime: Runtime,
    #[serde(default)]
    pub switches: Switches,
    /// The folders it loads mods from in this run.
    #[serde(default)]
    pub mods_folders: Vec<PathBuf>,
    /// The runtime's settings file.
    #[serde(default)]
    pub settings: Option<Kept>,
    /// What else of the player's a server's run starts with: the game's own settings, and with them the
    /// answers the player gave on its setup and legal pages. Never a story.
    #[serde(default)]
    pub carry: Vec<Kept>,
    pub start: Start,
    /// The secret of the link the game already has: a game that started itself again keeps it.
    #[serde(default)]
    pub link: Option<String>,
}

/// The game's end of its link.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Link {
    pub pipe: String,
    pub secret: String,
}

fn read(line: &str) -> Result<Attach, String> {
    let not_understood = || msg_str!("The launcher did not understand the game.").to_owned();
    let attach: Attach = serde_json::from_str(line).map_err(|_| not_understood())?;
    if attach.op != "attach" {
        return Err(not_understood());
    }
    if attach.v != VERSION {
        return Err(msg_str!("Update ROME VI: the game and the launcher do not fit.").into());
    }
    Ok(attach)
}

/// The answer to one line of the process `pid`.
fn answer(line: &str, pid: Option<u32>) -> String {
    let link = read(line).and_then(|attach| {
        let pid = pid.ok_or(msg_str!("The launcher could not tell which game asks."))?;
        attached::attach(attach, pid)
    });
    match link {
        Ok(Link { pipe, secret }) => {
            json!({ "ok": true, "value": { "pipe": pipe, "secret": secret } })
        }
        Err(error) => json!({ "ok": false, "error": crate::core::i18n::localize(&error) }),
    }
    .to_string()
}

fn serve(stream: Box<dyn crate::platform::IpcStream>, pid: Option<u32>) {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    let whole = reader.by_ref().take(LINE_MAX).read_line(&mut line).is_ok();
    if whole && line.ends_with('\n') {
        let answer = answer(line.trim_end(), pid);
        let _ = reader.get_mut().write_all(format!("{answer}\n").as_bytes());
        let _ = reader.get_mut().flush();
    }
}

/// Answers such games from now on, on a thread of its own. While another ROME VI program answers
/// them this one waits for its turn.
pub(crate) fn listen() {
    let spawned = std::thread::Builder::new().name("romevi-attach".into());
    let _ = spawned.spawn(|| {
        crate::platform::hurry_thread();
        let listener = loop {
            match crate::platform::LocalListener::bind_for_user() {
                Ok(listener) => break listener,
                Err(error) if error.kind() == std::io::ErrorKind::Unsupported => return,
                Err(_) => std::thread::sleep(NAME_TAKEN_WAIT),
            }
        };
        loop {
            match listener.accept_from() {
                Ok((stream, pid)) => {
                    std::thread::spawn(move || {
                        crate::platform::hurry_thread();
                        serve(stream, pid);
                    });
                }
                Err(_) => std::thread::sleep(ACCEPT_RETRY),
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(change: impl FnOnce(&mut serde_json::Value)) -> String {
        let mut line = json!({
            "op": "attach", "v": 1, "version": "0.2.0",
            "runtime": { "name": "VODKA 0.9.2", "known": true },
            "switches": { "mods_folder": "X_MODS_DIR" },
            "mods_folders": ["C:\\vodka\\mods"],
            "start": { "command_line": "vodka.exe run game.exe", "folder": "C:\\vodka",
                       "environment": { "PATH": "C:\\" } },
        });
        change(&mut line);
        line.to_string()
    }

    #[test]
    fn a_games_line_is_read_and_another_is_refused() {
        let attach = read(&line(|_| {})).ok().unwrap();
        assert_eq!(attach.version, "0.2.0");
        assert_eq!(attach.start.environment["PATH"], "C:\\");
        assert_eq!(attach.switches.only_folder, None);
        assert_eq!(attach.mods_folders.len(), 1);
        assert_eq!((attach.settings, attach.carry.len()), (None, 0));
        assert_eq!(attach.link, None);
        assert!(read(&line(|line| line["op"] = "join".into())).is_err());
        let newer = read(&line(|line| line["v"] = 2.into())).err().unwrap();
        assert!(newer.starts_with("Update ROME VI"), "{newer}");
        assert!(read("{}").is_err());
    }

    #[test]
    fn a_runtime_is_what_the_game_says_whatever_its_program_is_called() {
        // Several runtimes share a program's name and switches, and one may be new to everybody.
        for name in ["One runtime 0.8.1", "Another runtime", "Never heard of 9"] {
            let attach = read(&line(|line| {
                line["runtime"] = json!({ "name": name, "known": false });
                line["switches"] = json!({ "data_folder": "SHARED_DATA_DIR" });
                line["start"]["command_line"] = "shared.exe run game.exe".into();
            }))
            .ok()
            .unwrap();
            assert_eq!(attach.runtime.name, name);
            assert!(!attach.switches.holds_mods_back());
        }
    }

    #[test]
    fn a_process_windows_does_not_name_gets_no_link() {
        let answer: serde_json::Value = serde_json::from_str(&answer(&line(|_| {}), None)).unwrap();
        assert_eq!(answer["ok"], false);
        assert!(answer.get("value").is_none());
    }
}
