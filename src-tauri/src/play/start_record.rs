// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How far each start of a channel build got, so the launcher can tell a game that keeps failing
//! to start (`start.json` in the build's state folder).
//!
//! A start passes marks in order: the process, its window, the framework (its first ping on the
//! launcher's pipe), the join answered, and the world (online: the game says it is in a server's
//! world in its `switch` poll, or, for one that does not say, joined and still up [`STABLE_AFTER`]
//! later; single player: the game up that long). A start that ended before the
//! world is a failed start unless the player pressed Stop, the game gave its reason (a refusal
//! is not a failure) or the launcher closed it itself. A record still "running" when the next
//! start begins counts as failed too: the launcher or the PC went down with it (a start waits
//! until no other game runs, so none runs then).
//!
//! After [`FAILED_STARTS_BEFORE_SAFE`] failed starts in a row the next start is a safe start:
//! the game starts without its in-game layer (`ROMEVI_DRAWING_LAYER=0`: nothing is drawn over the
//! game and the pages' host does not start). A framework that does not know the variable ignores
//! it, and the start is then an ordinary one. A safe start that reaches the world leaves one
//! failure counted (one more makes the next safe again); a normal start that does, none.

use crate::job::JobParts;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How many failed starts in a row make the next one a safe start.
pub(crate) const FAILED_STARTS_BEFORE_SAFE: u32 = 2;
/// How long a game must stay up (online: after its join was answered) to count as in the world.
pub(crate) const STABLE_AFTER: Duration = Duration::from_secs(60);
/// The variable that turns the framework's drawing layer off, and its value for off.
pub(crate) const DRAWING_LAYER_ENV: &str = "ROMEVI_DRAWING_LAYER";
pub(crate) const DRAWING_LAYER_OFF: &str = "0";
/// The record's file in the build's state folder.
const FILE: &str = "start.json";
/// How often a running start is looked at.
const WATCH_TICK: Duration = Duration::from_secs(1);

/// The marks a start passes, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Mark {
    Process,
    Window,
    Framework,
    Joined,
    World,
}

/// How the last start ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Ended {
    Running,
    Clean,
    Failed,
}

/// How a game run ended, as the launcher saw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Exit {
    /// The player pressed Stop.
    Stopped,
    /// The game said why it left the server (a refusal, a disconnect): not a failed start.
    Refused,
    /// The launcher closed the game itself.
    ByLauncher,
    /// The game ended on its own.
    Ended,
}

/// The record of the last start (`start.json`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StartRecord {
    pub reached: Mark,
    pub ended: Ended,
    pub failed_in_a_row: u32,
    pub safe: bool,
}

impl Default for StartRecord {
    fn default() -> Self {
        Self {
            reached: Mark::World,
            ended: Ended::Clean,
            failed_in_a_row: 0,
            safe: false,
        }
    }
}

impl StartRecord {
    /// The record in the build's state folder `dir`; a missing or broken one is a clean slate.
    pub(crate) fn read(dir: &Path) -> Self {
        std::fs::read(dir.join(FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn write(&self, dir: &Path) {
        let _ = std::fs::create_dir_all(dir);
        if let Ok(text) = serde_json::to_vec_pretty(self) {
            let _ = std::fs::write(dir.join(FILE), text);
        }
    }

    /// A new start begins: the last one still "running" failed. The record of this start (safe
    /// after enough failures), and how far the last one got.
    pub(crate) fn begin(&self) -> (Self, Mark) {
        let mut failed = self.failed_in_a_row;
        if self.ended == Ended::Running && self.reached < Mark::World {
            failed += 1;
        }
        let next = Self {
            reached: Mark::Process,
            ended: Ended::Running,
            failed_in_a_row: failed,
            safe: failed >= FAILED_STARTS_BEFORE_SAFE,
        };
        (next, self.reached)
    }

    /// The start passed `mark`: whether that is further than it was.
    pub(crate) fn passed(&mut self, mark: Mark) -> bool {
        let further = mark > self.reached;
        self.reached = self.reached.max(mark);
        further
    }

    /// The start ended as `exit` says.
    pub(crate) fn end(&mut self, exit: Exit) {
        if self.reached == Mark::World {
            self.ended = Ended::Clean;
            self.failed_in_a_row = if self.safe {
                FAILED_STARTS_BEFORE_SAFE - 1
            } else {
                0
            };
        } else if exit == Exit::Ended {
            self.ended = Ended::Failed;
            self.failed_in_a_row += 1;
        } else {
            self.ended = Ended::Clean;
        }
    }
}

/// The player's words for how far a start got.
fn mark_words(mark: Mark) -> &'static str {
    match mark {
        Mark::Process => msg_str!("the game's process started"),
        Mark::Window => msg_str!("its window showed"),
        Mark::Framework => msg_str!("the framework ran"),
        Mark::Joined => msg_str!("the server was joined"),
        Mark::World => msg_str!("the world"),
    }
}

/// What the player is told before a safe start.
pub(crate) fn safe_start_notice(failed: u32, reached: Mark) -> String {
    msg!(
        "The game did not start the last {failed} times (it got as far as: {mark}). This start asks the game to run without its in-game layer: on builds that can, pages and notices of servers will not show. If it starts now, press Fix and verify.",
        mark = mark_words(reached)
    )
}

/// A channel build's start begins: its record in `dir`, and on a safe start the drawing layer
/// turned off in `command` and the player told why (`say`).
pub(crate) fn begin(
    dir: &Path,
    command: &mut std::process::Command,
    say: &mut dyn FnMut(String),
) -> StartRecord {
    let (record, last) = StartRecord::read(dir).begin();
    if record.safe {
        command.env(DRAWING_LAYER_ENV, DRAWING_LAYER_OFF);
        say(safe_start_notice(record.failed_in_a_row, last));
    }
    record
}

/// The start record's last word on `job`'s run: how it ended (the player's Stop, the launcher's
/// own close, or the game's reason `gave_reason`). A run without a watch never started.
pub(crate) fn finish<J: JobParts>(watch: Option<Watch>, job: &Arc<Mutex<J>>, gave_reason: bool) {
    let Some(watch) = watch else {
        return;
    };
    let (stopped, by_launcher) = {
        let mut locked = job.lock().unwrap();
        let process = locked.process();
        (process.stopped, process.ended_by_launcher)
    };
    watch.finish(exit_of(stopped, by_launcher, gave_reason));
}

/// How a run ended: the player's Stop, the launcher's own close, the game's reason, or none.
pub(crate) fn exit_of(stopped: bool, by_launcher: bool, gave_reason: bool) -> Exit {
    if stopped {
        Exit::Stopped
    } else if by_launcher {
        Exit::ByLauncher
    } else if gave_reason {
        Exit::Refused
    } else {
        Exit::Ended
    }
}

/// The facts a running start is judged by.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Facts {
    pub window: bool,
    pub pinged: bool,
    /// The game said it is in a server's world (its `switch` poll; older games never say).
    pub in_world: bool,
    /// How long ago the game's join was answered, if it was.
    pub joined_for: Option<Duration>,
    /// How long the game has been up.
    pub up_for: Duration,
    pub single_player: bool,
}

/// The furthest mark `facts` show.
pub(crate) fn mark_of(facts: Facts) -> Mark {
    let stable = match facts.joined_for {
        Some(joined_for) => joined_for >= STABLE_AFTER,
        None => facts.single_player && facts.up_for >= STABLE_AFTER,
    };
    if facts.in_world || stable {
        Mark::World
    } else if facts.joined_for.is_some() {
        Mark::Joined
    } else if facts.pinged {
        Mark::Framework
    } else if facts.window {
        Mark::Window
    } else {
        Mark::Process
    }
}

/// A running start, looked at every [`WATCH_TICK`] until it is finished: each mark it passes
/// is written to the record at once.
pub(crate) struct Watch {
    record: Arc<Mutex<StartRecord>>,
    dir: std::path::PathBuf,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Watch {
    /// Starts watching: `look` tells the window, the framework's ping, the join
    /// answered and the game in the world.
    pub(crate) fn start(
        record: StartRecord,
        dir: &Path,
        single_player: bool,
        look: impl Fn() -> (bool, bool, bool, bool) + Send + 'static,
    ) -> Self {
        record.write(dir);
        let record = Arc::new(Mutex::new(record));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let (record, stop, dir) = (record.clone(), stop.clone(), dir.to_path_buf());
            std::thread::Builder::new()
                .name("romevi-start-watch".into())
                .spawn(move || {
                    let began = Instant::now();
                    let mut joined_at: Option<Instant> = None;
                    while !stop.load(Ordering::Acquire) {
                        let (window, pinged, joined, in_world) = look();
                        if joined {
                            joined_at.get_or_insert_with(Instant::now);
                        }
                        let facts = Facts {
                            window,
                            pinged,
                            in_world,
                            joined_for: joined_at.map(|at| at.elapsed()),
                            up_for: began.elapsed(),
                            single_player,
                        };
                        let mut locked = record.lock().unwrap_or_else(|e| e.into_inner());
                        if locked.passed(mark_of(facts)) {
                            locked.write(&dir);
                        }
                        drop(locked);
                        std::thread::sleep(WATCH_TICK);
                    }
                })
                .ok()
        };
        Self {
            record,
            dir: dir.to_path_buf(),
            stop,
            thread,
        }
    }

    /// Watches the game of process `pid`: its window, and how far it got on its pipe
    /// (`reached`).
    pub(crate) fn of_game(
        record: StartRecord,
        dir: &Path,
        single_player: bool,
        reached: &Arc<crate::online::link_progress::Reached>,
        pid: u32,
    ) -> Self {
        let reached = reached.clone();
        Self::start(record, dir, single_player, move || {
            let (pinged, joined, in_world) = reached.now();
            let window = crate::play::fullscreen::game_window(pid).is_some();
            (window, pinged, joined, in_world)
        })
    }

    /// The game ended as `exit` says: the record's last word.
    pub(crate) fn finish(mut self, exit: Exit) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        let mut record = self.record.lock().unwrap_or_else(|e| e.into_inner());
        record.end(exit);
        record.write(&self.dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(reached: Mark, ended: Ended, failed: u32, safe: bool) -> StartRecord {
        StartRecord {
            reached,
            ended,
            failed_in_a_row: failed,
            safe,
        }
    }

    #[test]
    fn starts_that_end_before_the_world_count_and_two_make_a_safe_start() {
        let (mut first, _) = StartRecord::default().begin();
        assert!(!first.safe);
        first.passed(Mark::Window);
        first.end(Exit::Ended);
        assert_eq!(first, record(Mark::Window, Ended::Failed, 1, false));
        let (mut second, last) = first.begin();
        assert_eq!(last, Mark::Window);
        assert!(!second.safe);
        second.end(Exit::Ended);
        let (third, last) = second.begin();
        assert!(third.safe, "two failures in a row");
        assert_eq!((third.failed_in_a_row, last), (2, Mark::Process));
    }

    #[test]
    fn what_ends_a_start_decides_the_count() {
        // (how far, how it ended, the count before, safe) -> the count after, ended.
        let table = [
            (Mark::Joined, Exit::Stopped, 1, false, 1, Ended::Clean),
            (Mark::Joined, Exit::Refused, 1, false, 1, Ended::Clean),
            (Mark::Framework, Exit::ByLauncher, 1, false, 1, Ended::Clean),
            (Mark::Framework, Exit::Ended, 1, false, 2, Ended::Failed),
            (Mark::World, Exit::Ended, 3, false, 0, Ended::Clean),
            (Mark::World, Exit::Stopped, 3, true, 1, Ended::Clean),
        ];
        for (reached, exit, before, safe, after, ended) in table {
            let mut start = record(reached, Ended::Running, before, safe);
            start.end(exit);
            assert_eq!(
                (start.failed_in_a_row, start.ended),
                (after, ended),
                "{reached:?} {exit:?}"
            );
        }
    }

    #[test]
    fn a_record_left_running_is_a_failure_and_one_in_the_world_is_not() {
        let (next, _) = record(Mark::Framework, Ended::Running, 1, false).begin();
        assert_eq!(next.failed_in_a_row, 2);
        assert!(next.safe);
        let (next, _) = record(Mark::World, Ended::Running, 0, false).begin();
        assert_eq!(next.failed_in_a_row, 0);
    }

    #[test]
    fn marks_come_from_what_the_game_did() {
        let mut facts = Facts::default();
        assert_eq!(mark_of(facts), Mark::Process);
        facts.window = true;
        assert_eq!(mark_of(facts), Mark::Window);
        facts.pinged = true;
        assert_eq!(mark_of(facts), Mark::Framework);
        facts.joined_for = Some(Duration::ZERO);
        assert_eq!(mark_of(facts), Mark::Joined);
        // The game says it is in the world: no waiting.
        let told = Facts {
            in_world: true,
            ..facts
        };
        assert_eq!(mark_of(told), Mark::World);
        facts.joined_for = Some(STABLE_AFTER);
        assert_eq!(mark_of(facts), Mark::World);
        // Single player: up long enough is the world.
        let single = Facts {
            up_for: STABLE_AFTER,
            single_player: true,
            ..Facts::default()
        };
        assert_eq!(mark_of(single), Mark::World);
        assert_eq!(
            mark_of(Facts {
                single_player: false,
                ..single
            }),
            Mark::Process
        );
    }

    #[test]
    fn the_record_is_kept_in_the_state_folder() {
        let dir = std::env::temp_dir().join(format!("romevi-start-record-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(StartRecord::read(&dir), StartRecord::default());
        let start = record(Mark::Joined, Ended::Running, 1, false);
        start.write(&dir);
        let text = std::fs::read_to_string(dir.join(FILE)).unwrap();
        assert!(text.contains("\"reached\": \"joined\""), "{text}");
        assert!(text.contains("\"ended\": \"running\""), "{text}");
        assert_eq!(StartRecord::read(&dir), start);
        assert!(safe_start_notice(2, Mark::Window).contains("the last 2 times"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
