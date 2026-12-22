// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The anti-cheat's program beside the game: started before a join, told which process the game is,
//! and ended with it. The launcher speaks to it over its standard input and output, one JSON object
//! a line, and carries its messages to the portal unread (docs/ANTI-CHEAT.md has every line).
//!
//! Without it, or when it fails, the game starts all the same: which servers take such a player is
//! the portal's and the server's to say. Developer mode and a developer's own build run without it.

use crate::core::dirs::workspace;
use crate::online::guard::{self, carry, About, Confirmed, Start, State};
use crate::platform::hide_window;
use crate::play::plan::Launch;
use crate::play::reshade::depth_for_start;
use crate::projects::installed::release_manifest_file;
use crate::projects::Project;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// The version of the lines between the launcher and the anti-cheat.
const INTERFACE: u32 = 1;
/// How often it is started again in one Play when it ended while the game ran.
const RESTARTS_MAX: usize = 2;
/// How long a join waits for its session. Without one the join goes on.
const SESSION_WAIT: Duration = Duration::from_secs(12);
/// The longest line read from it, in bytes.
const LINE_MAX: u64 = 1024 * 1024;

/// What the start's log says where it is not started.
const OFF: &str = "In Developer mode the game runs without the anti-cheat. That's normal, and only protected servers can't be joined.";

/// Where the anti-cheat is kept.
pub(crate) fn folder() -> PathBuf {
    workspace().join("anti-cheat")
}

/// What the anti-cheat says.
#[derive(Debug, Deserialize)]
#[serde(tag = "say", rename_all = "snake_case")]
enum Said {
    /// Its first line.
    Ready { interface: u32 },
    /// Carry this to the portal; the answer names the same id.
    Ask { id: u64, about: About, body: String },
    State {
        state: SaidState,
        #[serde(default)]
        session: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SaidState {
    Opening,
    Ready,
    Watching,
    Offline,
    Refused,
    Outdated,
}

impl SaidState {
    fn shown(self) -> State {
        match self {
            SaidState::Opening => State::Opening,
            SaidState::Ready => State::Ready,
            SaidState::Watching => State::Watching,
            SaidState::Offline => State::Offline,
            SaidState::Refused => State::Refused,
            SaidState::Outdated => State::Outdated,
        }
    }
}

/// A started program's two ends, and how to wait for its end.
struct Running {
    input: Box<dyn Write + Send>,
    output: Box<dyn Read + Send>,
    wait: Box<dyn FnOnce() + Send>,
}

/// Sends a message to the portal: the answer's status and bytes.
type Carry = Box<dyn Fn(About, &[u8]) -> (u16, Vec<u8>) + Send>;

/// What a start needs from outside; tests replace all of it.
struct Outside {
    run: Box<dyn Fn() -> std::io::Result<Running> + Send>,
    carry: Carry,
    alive: Box<dyn Fn(u32) -> bool + Send>,
}

#[derive(Default)]
struct Shared {
    now: Mutex<Now>,
    changed: Condvar,
}

#[derive(Default)]
struct Now {
    /// The running program's input.
    input: Option<Box<dyn Write + Send>>,
    /// The process the launcher started: the game, or its parent.
    game: Option<u32>,
    /// The Play is over.
    over: bool,
    /// Whether there is a session, or none to wait for.
    settled: bool,
    session: Option<String>,
}

impl Now {
    /// Writes one line; a program that is gone hears nothing.
    fn tell(&mut self, line: &Value) {
        if let Some(input) = &mut self.input {
            let sent = input
                .write_all(format!("{line}\n").as_bytes())
                .and_then(|()| input.flush());
            if sent.is_err() {
                self.input = None;
            }
        }
    }
}

impl Shared {
    fn now(&self) -> std::sync::MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn settle(&self) {
        self.now().settled = true;
        self.changed.notify_all();
    }
}

/// The anti-cheat of one Play. Dropped, it is told that the Play is over; it sends its last message
/// and ends by itself.
pub(crate) struct Guard(Arc<Shared>);

impl Guard {
    /// The anti-cheat beside a game of `project`, whose build is in `package`: started, and with its
    /// session when the portal gave one in time. None in single player, in Developer mode, for a
    /// developer's own build, and when there is none. The build's ReShade is made ready for either
    /// way. `say` writes the start's log.
    pub(crate) fn beside(
        project: &Project,
        package: &Path,
        launch: &Launch,
        say: &dyn Fn(String),
    ) -> Option<Self> {
        let own = launch.online.developer || crate::online::channels::is_custom(&project.repo);
        let guard = if launch.single_player {
            None
        } else if own {
            say(OFF.into());
            None
        } else {
            let manifest = std::fs::read_to_string(release_manifest_file(&project.repo)).ok();
            Self::start(package, manifest, say)
        };
        depth_for_start(project, guard.is_some(), say);
        guard.iter().for_each(Self::wait_for_session);
        guard
    }

    /// Starts the anti-cheat for the build in `package`, when there is one.
    fn start(package: &Path, manifest: Option<String>, say: &dyn Fn(String)) -> Option<Self> {
        let found = guard::prepare(&folder(), say)?;
        say(format!("Anti-cheat {}.", found.version));
        let outside = Outside {
            run: Box::new(move || run(&found)),
            carry: Box::new(carry),
            alive: Box::new(crate::platform::process_alive),
        };
        Self::with(outside, package.to_path_buf(), manifest)
    }

    fn with(outside: Outside, package: PathBuf, manifest: Option<String>) -> Option<Self> {
        let shared = Arc::<Shared>::default();
        let start = Start::new();
        let served = shared.clone();
        std::thread::Builder::new()
            .name("romevi-anti-cheat".into())
            .spawn(move || serve(&served, &outside, start, &package, manifest.as_deref()))
            .ok()?;
        Some(Self(shared))
    }

    /// Waits until there is a session for the join, or none to wait for.
    fn wait_for_session(&self) {
        let now = self.0.now();
        let waited = self
            .0
            .changed
            .wait_timeout_while(now, SESSION_WAIT, |now| !now.settled);
        drop(waited);
    }

    /// The game was started as process `pid`.
    pub(crate) fn game_started(&self, pid: u32) {
        let mut now = self.0.now();
        now.game = Some(pid);
        now.tell(&json!({ "say": "game", "root": pid }));
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        let mut now = self.0.now();
        now.over = true;
        now.tell(&json!({ "say": "end" }));
    }
}

fn run(found: &Confirmed) -> std::io::Result<Running> {
    let mut command = Command::new(&found.program);
    hide_window(&mut command);
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command.spawn()?;
    let missing = || std::io::Error::other("no pipe");
    let input = child.stdin.take().ok_or_else(missing)?;
    let output = child.stdout.take().ok_or_else(missing)?;
    Ok(Running {
        input: Box::new(input),
        output: Box::new(output),
        wait: Box::new(move || drop(child.wait())),
    })
}

/// Runs the program and speaks with it until the Play is over; one that ended while the game still
/// runs is started again, a few times.
fn serve(shared: &Shared, outside: &Outside, start: Start, package: &Path, manifest: Option<&str>) {
    for _ in 0..=RESTARTS_MAX {
        let Ok(Running {
            input,
            output,
            wait,
        }) = (outside.run)()
        else {
            break;
        };
        {
            let mut now = shared.now();
            now.input = Some(input);
            let session = now.session.clone();
            now.tell(&json!({
                "say": "start", "interface": INTERFACE, "package": package, "manifest": manifest,
                "continues": session,
            }));
            if let Some(pid) = now.game {
                now.tell(&json!({ "say": "game", "root": pid }));
            }
            if now.over {
                now.tell(&json!({ "say": "end" }));
            }
        }
        let agreed = listen(shared, outside, start, output);
        shared.now().input = None;
        wait();
        let (over, game) = {
            let now = shared.now();
            (now.over, now.game)
        };
        // It ends with the game by itself.
        if over || game.is_some_and(|pid| !(outside.alive)(pid)) {
            start.says(State::Installed, None);
            shared.settle();
            return;
        }
        if !agreed {
            break;
        }
    }
    start.says(State::Stopped, None);
    shared.settle();
}

/// Hears the program until it ends. False when it speaks another version of the lines: it is then
/// left alone.
fn listen(shared: &Shared, outside: &Outside, start: Start, output: Box<dyn Read + Send>) -> bool {
    let mut output = BufReader::new(output);
    loop {
        let mut line = Vec::new();
        let read = output.by_ref().take(LINE_MAX).read_until(b'\n', &mut line);
        if read.is_err() || !line.ends_with(b"\n") {
            return true;
        }
        match serde_json::from_slice(&line) {
            Ok(Said::Ready { interface }) if interface != INTERFACE => return false,
            Ok(Said::Ask { id, about, body }) => {
                let body = STANDARD.decode(body).unwrap_or_default();
                let (status, answer) = (outside.carry)(about, &body);
                shared.now().tell(&json!({
                    "say": "answer", "id": id, "status": status, "body": STANDARD.encode(answer),
                }));
            }
            Ok(Said::State { state, session }) => {
                start.says(state.shown(), session.clone());
                if session.is_some() {
                    shared.now().session = session;
                }
                if !matches!(state, SaidState::Opening) {
                    shared.settle();
                }
            }
            // Its greeting, and lines of a newer one that this launcher does not know.
            Ok(Said::Ready { .. }) | Err(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::online::guard::tests::ONE_AT_A_TIME;
    use std::sync::mpsc::{channel, Receiver, Sender};

    /// One end of a pipe in memory.
    struct In(Sender<Vec<u8>>);
    struct Out(Receiver<Vec<u8>>, Vec<u8>);

    fn pipe() -> (In, Out) {
        let (sender, receiver) = channel();
        (In(sender), Out(receiver, Vec::new()))
    }

    impl Write for In {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            let sent = self.0.send(bytes.to_vec());
            sent.map_err(|_| std::io::ErrorKind::BrokenPipe)?;
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl Read for Out {
        fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
            if self.1.is_empty() {
                // Nobody writes any more: the end.
                self.1 = self.0.recv().unwrap_or_default();
            }
            let count = into.len().min(self.1.len());
            into[..count].copy_from_slice(&self.1[..count]);
            self.1.drain(..count);
            Ok(count)
        }
    }

    /// A program played by the test.
    struct Fake {
        hears: BufReader<Out>,
        says: In,
    }

    impl Fake {
        fn hear(&mut self) -> Value {
            let mut line = String::new();
            self.hears.read_line(&mut line).unwrap();
            serde_json::from_str(&line).unwrap_or(Value::Null)
        }

        fn say(&mut self, line: Value) {
            self.says.write_all(format!("{line}\n").as_bytes()).unwrap();
        }
    }

    /// The anti-cheat of a Play whose programs the test plays, each as it is started. The portal
    /// answers every message with the message turned round.
    fn play(alive: bool) -> (Guard, Receiver<Fake>) {
        let (started, starts) = channel();
        let outside = Outside {
            run: Box::new(move || {
                let (input, hears) = pipe();
                let (says, output) = pipe();
                let hears = BufReader::new(hears);
                let gone = || std::io::Error::other("no more starts");
                started.send(Fake { hears, says }).map_err(|_| gone())?;
                Ok(Running {
                    input: Box::new(input),
                    output: Box::new(output),
                    wait: Box::new(|| {}),
                })
            }),
            carry: Box::new(|about, body| {
                assert_eq!(about, About::Session);
                (200, body.iter().rev().copied().collect())
            }),
            alive: Box::new(move |_| alive),
        };
        let guard = Guard::with(outside, "C:/build".into(), Some("signed".into())).unwrap();
        (guard, starts)
    }

    fn shown() -> State {
        guard::state(Path::new("nowhere"))
    }

    #[test]
    fn it_is_started_told_of_the_game_and_ended() {
        let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let (guard, starts) = play(true);
        let mut fake = starts.recv().unwrap();
        let start = fake.hear();
        assert_eq!(
            start,
            json!({ "say": "start", "interface": 1, "package": "C:/build", "manifest": "signed", "continues": null })
        );
        fake.say(json!({ "say": "ready", "interface": 1, "version": "0.1.0" }));
        fake.say(json!({ "say": "something new" }));
        let body = STANDARD.encode("abc");
        fake.say(json!({ "say": "ask", "id": 7, "about": "session", "body": body }));
        let answer = STANDARD.encode("cba");
        assert_eq!(
            fake.hear(),
            json!({ "say": "answer", "id": 7, "status": 200, "body": answer })
        );
        fake.say(json!({ "say": "state", "state": "ready", "session": "s1" }));
        guard.wait_for_session();
        assert_eq!(shown(), State::Ready);
        guard.game_started(42);
        assert_eq!(fake.hear(), json!({ "say": "game", "root": 42 }));
        drop(guard);
        assert_eq!(fake.hear(), json!({ "say": "end" }));
        drop(fake);
        assert!(starts.recv().is_err(), "not started again");
        assert_eq!(shown(), State::Installed);
    }

    #[test]
    fn one_that_ends_too_early_is_started_again_a_few_times() {
        let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let (guard, starts) = play(true);
        guard.game_started(42);
        for number in 0..=RESTARTS_MAX {
            let mut fake = starts.recv().unwrap();
            let start = fake.hear();
            let goes_on = if number == 0 {
                Value::Null
            } else {
                json!("s1")
            };
            assert_eq!(start["continues"], goes_on);
            assert_eq!(fake.hear()["root"], 42);
            fake.say(json!({ "say": "state", "state": "watching", "session": "s1" }));
        }
        assert!(starts.recv().is_err());
        assert_eq!(shown(), State::Stopped);
        drop(guard);
    }

    #[test]
    fn one_that_ends_with_the_game_is_not_started_again() {
        let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let (guard, starts) = play(false);
        guard.game_started(42);
        drop(starts.recv().unwrap());
        assert!(starts.recv().is_err());
        assert_eq!(shown(), State::Installed);
        drop(guard);
    }

    #[test]
    fn one_of_another_version_is_left_alone_and_the_join_goes_on() {
        let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let (guard, starts) = play(true);
        let mut fake = starts.recv().unwrap();
        fake.say(json!({ "say": "ready", "interface": 2, "version": "9.0.0" }));
        guard.wait_for_session();
        assert!(starts.recv().is_err());
        assert_eq!(shown(), State::Stopped);
    }
}
