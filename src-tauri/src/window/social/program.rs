// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The overlay's program: started when the game asks for it, answered while it runs, ended with
//! the game. One at a time; one that ends by itself is started again when the player next opens
//! the overlay.

use std::io::BufReader;
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use super::calls;
use super::words::{self, FromProgram, Starting, ToProgram};
use crate::api::commands::Shared;
use crate::online::overlay::{Ask, Host, Program};

/// The overlay's page among the window's files; the program asks for it as [`INDEX`], which there
/// is the window's own.
const PAGE: &str = "social.html";
const INDEX: &str = "index.html";
/// Tells the program that its first picture is of the panel, not of the whole screen.
const COMPACT: &str = "ROMEVI_OVERLAY_COMPACT";
/// How long after a start that failed the next may be tried: the game asks every second.
const TRY_AGAIN: Duration = Duration::from_secs(5);

/// One thing to say to the program, with a file's bytes.
type Said = (ToProgram, Option<Vec<u8>>);
/// A started program: its process, the names of its links, and its output after the first line.
type Running = (Child, (String, String), BufReader<ChildStdout>);

/// How the program is now.
enum State {
    /// It does not run; why the last start failed, and when.
    Off(Option<(String, Instant)>),
    Starting,
    On {
        links: (String, String),
        words: Sender<Said>,
    },
}

pub(super) struct Club {
    handle: AppHandle,
    /// The state, and the number of the start it is of: a start whose game ended meanwhile counts
    /// no more.
    now: Mutex<(State, u64)>,
}

/// What the state says of the program to the game.
fn told(state: &State) -> Host {
    match state {
        State::Off(failed) => Host {
            links: None,
            problem: failed.as_ref().map(|(why, _)| why.clone()),
        },
        State::Starting => Host::default(),
        State::On { links, .. } => Host {
            links: Some(links.clone()),
            problem: None,
        },
    }
}

/// Whether the program is to be started at `now`: one that failed waits [`TRY_AGAIN`].
fn may_start(state: &State, now: Instant) -> bool {
    match state {
        State::Off(None) => true,
        State::Off(Some((_, failed_at))) => now.saturating_duration_since(*failed_at) >= TRY_AGAIN,
        State::Starting | State::On { .. } => false,
    }
}

impl Program for Arc<Club> {
    fn asked(&self, ask: Ask) -> Host {
        let mut now = self.lock();
        if ask.start && may_start(&now.0, Instant::now()) {
            now.0 = State::Starting;
            now.1 += 1;
            let (club, start) = (Arc::clone(self), now.1);
            std::thread::spawn(move || {
                crate::platform::hurry_thread();
                club.run(ask, start);
            });
        }
        told(&now.0)
    }

    fn end(&self) {
        let mut now = self.lock();
        if let State::On { words, .. } = &now.0 {
            let _ = words.send((ToProgram::Quit, None));
        }
        now.0 = State::Off(None);
        now.1 += 1;
    }
}

impl Club {
    pub(super) fn new(handle: AppHandle) -> Self {
        Self {
            handle,
            now: Mutex::new((State::Off(None), 0)),
        }
    }

    fn lock(&self) -> MutexGuard<'_, (State, u64)> {
        self.now
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(super) fn changed(&self) {
        if let State::On { words, .. } = &self.lock().0 {
            let _ = words.send((ToProgram::Changed, None));
        }
    }

    /// Starts the program and answers it until it ends.
    fn run(&self, ask: Ask, start: u64) {
        let failed = match self.started(ask) {
            Ok(running) => {
                self.serve(running, start);
                None
            }
            Err(why) => {
                eprintln!("The overlay did not start: {why}");
                Some((crate::core::i18n::localize(&why), Instant::now()))
            }
        };
        let mut now = self.lock();
        if now.1 == start {
            now.0 = State::Off(failed);
        }
    }

    /// The program, started and having said the names of its links. However long that takes: on a PC
    /// that prepares shaders it may be long, and the game says how it goes meanwhile.
    fn started(&self, ask: Ask) -> Result<Running, String> {
        if !cfg!(windows) {
            return Err(msg_str!("the overlay runs on Windows only for now").into());
        }
        let program = crate::online::overlay::program()?;
        if !program.is_file() {
            return Err(msg_str!("this build has no overlay yet: update it").into());
        }
        let strict_handles = {
            let shared = self.handle.state::<Shared>();
            let app = shared.app.lock().unwrap();
            !app.settings.saved.pages_strict_handles_off
        };
        let not_started = |error: std::io::Error| msg!("its program did not start: {error}");
        let mut child = spawn(&program, ask, strict_handles).map_err(not_started)?;
        let mut output = BufReader::new(child.stdout.take().ok_or("no output")?);
        match words::read(&mut output).map_err(not_started)? {
            Some(Starting::Started {
                picture,
                input,
                isolation,
            }) => {
                eprintln!("The overlay runs ({isolation}).");
                Ok((child, (picture, input), output))
            }
            Some(Starting::Failed { why }) => Err(why),
            // A program from before the overlay ends without a word.
            None => Err(msg_str!("this build has no overlay yet: update it").into()),
        }
    }

    /// Answers the program until it ends, or its game does.
    fn serve(&self, (mut child, links, mut output): Running, start: u64) {
        let (say, waiting) = channel();
        if let Some(input) = child.stdin.take() {
            // On a thread of its own: a program that is slow to read holds nobody up.
            std::thread::spawn(move || {
                crate::platform::hurry_thread();
                write_all(input, &waiting);
            });
        }
        {
            let mut now = self.lock();
            if now.1 == start {
                now.0 = State::On {
                    links,
                    words: say.clone(),
                };
            } else {
                let _ = say.send((ToProgram::Quit, None));
            }
        }
        while let Ok(Some(word)) = words::read(&mut output) {
            self.heard(word, &say);
        }
        // One that says what is no word is not answered any more: it ends.
        let _ = say.send((ToProgram::Quit, None));
        let _ = child.wait();
    }

    fn heard(&self, word: FromProgram, say: &Sender<Said>) {
        match word {
            FromProgram::Alive {} => {}
            FromProgram::Read { id, path } => {
                let _ = say.send(self.file(id, &path));
            }
            FromProgram::Call { id, name, args } => {
                let (handle, say) = (self.handle.clone(), say.clone());
                tauri::async_runtime::spawn(async move {
                    let answer = calls::call(handle, &name, args).await;
                    let ok = answer.is_ok();
                    let body = answer.unwrap_or_else(|error| error);
                    let _ = say.send((ToProgram::Reply { id, ok, body }, None));
                });
            }
            FromProgram::Copy { text } => {
                let _ = calls::copy(&self.handle, text);
            }
            FromProgram::Log { text } => eprintln!("Overlay: {text}"),
        }
    }

    /// One of the page's files, from the window's own in this program.
    fn file(&self, id: u64, path: &str) -> Said {
        let path = if path == INDEX { PAGE } else { path };
        let asset = self.handle.asset_resolver().get(path.to_owned());
        let bytes = asset.map(|asset| asset.bytes);
        let size = bytes.as_ref().map(|bytes| bytes.len() as u64);
        (ToProgram::File { id, size }, bytes)
    }
}

fn spawn(program: &Path, ask: Ask, strict_handles: bool) -> std::io::Result<Child> {
    let mut command = Command::new(program);
    crate::platform::hide_window_and_hurry(&mut command);
    command.arg("--social-start");
    if crate::online::overlay::is_compact() {
        command.env(COMPACT, "1");
    }
    for (name, value) in [
        ("--width", ask.width),
        ("--height", ask.height),
        ("--strict-handles", u32::from(strict_handles)),
    ] {
        command.arg(name).arg(value.to_string());
    }
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
}

/// What is said to the program, as it comes. It ends after `Quit`, or when the program does;
/// closing its input ends the program in any case.
fn write_all(mut input: ChildStdin, waiting: &Receiver<Said>) {
    while let Ok((word, bytes)) = waiting.recv() {
        let last = word == ToProgram::Quit;
        if words::write(&mut input, &word, bytes.as_deref()).is_err() || last {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_start_is_told_and_tried_again_after_a_while() {
        let now = Instant::now();
        assert!(may_start(&State::Off(None), now));
        let failed = State::Off(Some(("why".into(), now)));
        assert!(!may_start(&failed, now));
        assert!(may_start(&failed, now + TRY_AGAIN));
        assert_eq!(told(&failed).problem.as_deref(), Some("why"));
        assert!(!may_start(&State::Starting, now));
        assert_eq!(told(&State::Starting), Host::default());
        let on = State::On {
            links: ("picture".into(), "input".into()),
            words: channel().0,
        };
        assert!(!may_start(&on, now));
        assert!(told(&on).links.is_some() && told(&on).problem.is_none());
    }

    #[test]
    fn the_page_the_program_asks_for_is_built_with_the_window() {
        let config = include_str!("../../../../vite.config.ts");
        assert!(config.contains(PAGE), "{PAGE}");
    }
}
