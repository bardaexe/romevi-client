// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Leaving a server for single player while the game plays: the Play job's side. The player presses
//! one button and is asked nothing.
//!
//! - **In place**, when the game says it can: it takes the camera up, puts back everything of the
//!   server's, loads the player's last save and comes down there ([`crate::online::switch`]). The job
//!   goes on, on no server; a join from there goes the way of a switch.
//! - **By restart**, otherwise: the player's own mods, held back online, can only load with a new
//!   start of the game. The game covers the screen, the launcher closes it and starts it into single
//!   player.
//!
//! A game that fails before it left the server stays on it, and the player reads why. One that fails
//! later goes on by restart.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::app::job::Job;
use crate::app::run::stage;
use crate::app::switch::{close_for, overdue, FOLLOW_TICK};
use crate::core::notify::Ctx;
use crate::online::switch::{GameSays, Stage, Way};
use crate::play::online_play::{Going, Next};

/// How the game goes back, or why it cannot. `restarts`: this build can start single player.
fn way_of(game: Option<&GameSays>, restarts: bool) -> Result<(Way, String), String> {
    match game {
        Some(says) if says.leave_in_place => Ok((Way::InPlace, String::new())),
        _ if !restarts => Err(msg_str!(
            "This build cannot go back to single player yet. Update it, or quit the game to leave the server."
        )
        .into()),
        Some(says) => {
            let why = says.leave_why.clone();
            Ok((Way::Restart, why.unwrap_or_else(|| "the game cannot now".into())))
        }
        None => Ok((Way::Restart, "this game client cannot".into())),
    }
}

/// Starts leaving: the job reads "Leaving …" at once, and the rest happens on a thread of its own.
/// Refused while the game is on its way somewhere, or in single player already.
pub(crate) fn begin(job: &Arc<Mutex<Job>>, ctx: &Ctx, restarts: bool) -> Result<(), String> {
    let (id, way, from) = {
        let mut locked = job.lock().unwrap();
        let on = locked.play.online.as_mut().filter(|online| !online.left);
        let online = on.ok_or(msg_str!("The game is not on a server."))?;
        if online.going.is_some() {
            return Err(
                msg_str!("The game is already switching servers. Wait for it to finish.").into(),
            );
        }
        let (way, why) = way_of(online.control.switch_now().1.as_ref(), restarts)?;
        online.going = Some(Going::Home);
        let from = online.server.name.clone();
        let id = online.control.queue_leave(way);
        locked.state.log.push(match way {
            Way::InPlace => format!("Leaving {from} for single player."),
            Way::Restart => {
                format!("Leaving {from} for single player by restarting the game ({why}).")
            }
        });
        (id, way, from)
    };
    stage(job, ctx, &msg!("Leaving {from}"));
    let (job, ctx) = (job.clone(), ctx.clone());
    std::thread::spawn(move || match way {
        Way::InPlace => follow(&job, &ctx, id, &from, restarts),
        Way::Restart => close_for(&job, &ctx, Next::SinglePlayer, &msg!("Leaving {from}")),
    });
    Ok(())
}

/// The job's stage for how far leaving got.
fn stage_of(stage: Option<Stage>, from: &str) -> String {
    match stage {
        None | Some(Stage::Covered) => msg!("Leaving {from}"),
        Some(Stage::Left) => msg_str!("Cleaning up").into(),
        Some(_) => msg_str!("Loading your game").into(),
    }
}

/// What comes of a game that is not back in single player.
#[derive(Debug, PartialEq, Eq)]
enum After {
    /// It is on the server still.
    Stays(String),
    Restart,
}

/// `past`: the server was behind it already. `said` is the game's own reason.
fn after_failure(past: bool, restarts: bool, said: Option<String>) -> After {
    if past && restarts {
        return After::Restart;
    }
    let said = said.filter(|said| !said.trim().is_empty());
    After::Stays(said.unwrap_or_else(|| {
        msg_str!("The game could not leave the server. Try again, or quit the game.").into()
    }))
}

/// Follows the game back until it says it is there.
fn follow(job: &Arc<Mutex<Job>>, ctx: &Ctx, id: u64, from: &str, restarts: bool) {
    let (mut at, mut since, mut past) = (None, Instant::now(), false);
    let mut shown = msg!("Leaving {from}");
    loop {
        std::thread::sleep(FOLLOW_TICK);
        let online = |job: &Arc<Mutex<Job>>| {
            let locked = job.lock().unwrap();
            (locked.play.online.as_ref()).map(|online| online.control.clone())
        };
        // The game closed meanwhile; the Play ended with it.
        let Some(control) = online(job) else { return };
        let Some(pending) = control.switch_now().0.filter(|pending| pending.id == id) else {
            return;
        };
        if pending.stage != at {
            (at, since) = (pending.stage, Instant::now());
            past |= at.is_some_and(Stage::is_past_the_server);
        }
        let failed = pending.stage == Some(Stage::Failed);
        if pending.stage == Some(Stage::Done) {
            return home(job, ctx, from);
        }
        if failed || overdue(pending.stage, since.elapsed()) {
            return match after_failure(past, restarts, pending.reason) {
                After::Restart => {
                    let line = "The game did not get back to single player; restarting it.";
                    job.lock().unwrap().state.log.push(line.into());
                    close_for(job, ctx, Next::SinglePlayer, &msg!("Leaving {from}"));
                }
                After::Stays(why) => stays(job, ctx, why),
            };
        }
        let text = stage_of(pending.stage, from);
        if text != shown {
            stage(job, ctx, &text);
            shown = text;
        }
    }
}

/// The game did not leave: it plays on where it is.
fn stays(job: &Arc<Mutex<Job>>, ctx: &Ctx, why: String) {
    {
        let mut locked = job.lock().unwrap();
        let line = format!("The game stays on the server: {why}");
        locked.state.log.push(line);
        let Some(online) = locked.play.online.as_mut() else {
            return;
        };
        online.control.end_switch();
        online.refused(why);
    }
    stage(job, ctx, msg_str!("Playing"));
}

/// The player is in single player: the launcher holds nothing of the server's any more.
fn home(job: &Arc<Mutex<Job>>, ctx: &Ctx, from: &str) {
    let (control, guard) = {
        let mut locked = job.lock().unwrap();
        let line = format!("Left {from}: back in single player.");
        locked.state.log.push(line);
        let guard = locked.play.guard.clone();
        let Some(online) = locked.play.online.as_mut() else {
            return;
        };
        online.left = true;
        online.going = None;
        online.control.end_switch();
        (online.control.clone(), guard)
    };
    // The server's lease and the anti-cheat's session end without the job waiting for them.
    control.on_no_server();
    guard.put(None);
    stage(job, ctx, msg_str!("Playing"));
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    crate::integrations::discord::playing(None, now.map_or(0, |now| now.as_secs()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_back_in_place_when_the_game_can_and_by_a_restart_otherwise() {
        let says = |leave_in_place, why: Option<&str>| GameSays {
            leave_in_place,
            leave_why: why.map(str::to_owned),
            ..GameSays::default()
        };
        assert_eq!(
            way_of(Some(&says(true, None)), false).unwrap().0,
            Way::InPlace
        );
        // The player's own mods load with a new start alone.
        assert_eq!(
            way_of(Some(&says(false, Some("mods"))), true),
            Ok((Way::Restart, "mods".into()))
        );
        assert_eq!(way_of(None, true).unwrap().0, Way::Restart, "an older game");
        assert!(way_of(None, false).is_err());
        assert!(way_of(Some(&says(false, None)), false).is_err());
    }

    #[test]
    fn a_game_that_failed_stays_unless_the_server_was_behind_it() {
        let said = || Some("The camera did not rise.".to_owned());
        assert_eq!(
            after_failure(false, true, said()),
            After::Stays("The camera did not rise.".into())
        );
        assert_eq!(after_failure(true, true, said()), After::Restart);
        assert!(matches!(after_failure(true, false, None), After::Stays(why) if !why.is_empty()));
    }

    #[test]
    fn the_button_reads_how_far_it_got() {
        let shown = |stage| stage_of(stage, "A");
        assert_eq!(shown(None), "Leaving A");
        assert_eq!(shown(Some(Stage::Covered)), "Leaving A");
        assert_eq!(shown(Some(Stage::Left)), "Cleaning up");
        assert_eq!(shown(Some(Stage::Loading)), "Loading your game");
    }

    #[test]
    fn a_game_on_no_server_has_none_to_leave() {
        let job = Arc::<Mutex<Job>>::default();
        assert!(begin(&job, &Ctx::new(|| {}), true).is_err());
    }
}
