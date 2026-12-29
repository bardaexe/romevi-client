// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Switching servers while the game plays online: the Play job's side.
//!
//! The launcher checks the new server first, as before any start ([`preflight`]: the portal's
//! ticket, the protocol, the server's answer, its streamed assets); a refusal leaves the game
//! where it is and says why. Then the game is told ([`crate::online::switch`]) and the switch
//! goes one of two ways:
//!
//! - **in place**, when the game says it can: the game leaves, cleans up and joins the new server itself, and the job's stage
//!   follows what it tells. On `done` the job plays on the new server; on `failed`, or
//!   when the game is stuck at a stage ([`overdue`]), the switch goes on by restart;
//! - **by restart**, otherwise: the game covers the screen, the launcher closes it the way Stop
//!   does, and once the Play has ended starts it into the new server
//!   ([`crate::play::PlaySession::after_exit`], taken by the launcher's next look).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::app::job::Job;
use crate::app::run::stage;
use crate::core::notify::Ctx;
use crate::online::preflight::{self, Assets};
use crate::online::switch::{GameSays, Stage, SwitchTo, Target, Way};
use crate::play::guard::Guard;
use crate::play::online_play::{Going, Next};
use crate::play::OnlineServer;

/// The longest a game may stay at one stage of a switch in place; then it goes on by restart
/// ([`overdue`]).
pub(crate) const SWITCH_LIMIT: Duration = Duration::from_secs(120);

/// The longest the launcher waits for the game to cover the screen before it closes it for a
/// switch by restart (the game asks about once a second).
const COVER_WAIT: Duration = Duration::from_secs(5);

/// How often a switch's progress is looked at.
pub(crate) const FOLLOW_TICK: Duration = Duration::from_millis(250);

/// What a switch needs of the build that plays: its package (protocol and home) and what the
/// player allows of streamed assets.
pub(crate) struct Plan {
    pub(crate) package: PathBuf,
    /// Developer mode is on: the game plays without the anti-cheat.
    pub(crate) developer: bool,
    pub(crate) assets: Assets,
}

/// Starts a switch of the playing game to `to`: the job reads "Switching to …" at once, and the
/// rest happens on a thread of its own.
pub(crate) fn begin(job: &Arc<Mutex<Job>>, ctx: &Ctx, to: OnlineServer, plan: Plan) {
    if let Some(online) = job.lock().unwrap().play.online.as_mut() {
        online.going = Some(Going::To(to.clone()));
    }
    stage(job, ctx, &msg!("Switching to {name}", name = to.name));
    let (job, ctx) = (job.clone(), ctx.clone());
    let spawned = std::thread::Builder::new()
        .name("romevi-switch".into())
        .spawn({
            let (job, ctx, to) = (job.clone(), ctx.clone(), to.clone());
            move || run(&job, &ctx, &to, &plan)
        });
    if spawned.is_err() {
        refused(
            &job,
            &ctx,
            &to,
            msg_str!("Could not switch servers.").into(),
        );
    }
}

fn run(job: &Arc<Mutex<Job>>, ctx: &Ctx, to: &OnlineServer, plan: &Plan) {
    guard_again(job, plan);
    let starts_anew = match check(job, ctx, to, plan) {
        Ok(starts_anew) => starts_anew,
        Err(error) => return refused(job, ctx, to, error),
    };
    let Some(control) = job
        .lock()
        .unwrap()
        .play
        .online
        .as_ref()
        .map(|online| online.control.clone())
    else {
        // The game closed meanwhile.
        return;
    };
    let (_, game) = control.switch_now();
    let (way, why) = if starts_anew {
        (Way::Restart, "programs load only as it starts".into())
    } else {
        way_of(game.as_ref())
    };
    job.lock().unwrap().state.log.push(match (way, why) {
        (Way::InPlace, _) => format!("Switching to {} in place.", to.name),
        (Way::Restart, why) => format!("Switching to {} by restarting the game ({why}).", to.name),
    });
    let target = SwitchTo {
        target: target_of(to),
        world: to.world.clone(),
        name: to.name.clone(),
    };
    let id = control.queue_switch(target, way);
    match way {
        Way::InPlace => follow(job, ctx, to, id),
        Way::Restart => restart(job, ctx, to),
    }
}

/// From single player the anti-cheat is started again first: a join names its session.
fn guard_again(job: &Arc<Mutex<Job>>, plan: &Plan) {
    let (game, repo, seat) = {
        let locked = job.lock().unwrap();
        let left = locked
            .play
            .online
            .as_ref()
            .is_some_and(|online| online.left);
        let game = locked.process.pid;
        match game.filter(|_| left && locked.play.guard.is_empty()) {
            Some(game) => {
                let repo = locked.state.repo.clone().unwrap_or_default();
                (game, repo, locked.play.guard.clone())
            }
            None => return,
        }
    };
    let say = |line: String| job.lock().unwrap().state.log.push(line);
    let guard = Guard::again(&repo, &plan.package, game, plan.developer, &say);
    // The game may have closed meanwhile: then the guard ends here. Under the job's lock, as the
    // Play's end empties the seat after it took the game off the job.
    let locked = job.lock().unwrap();
    if locked.play.online.is_some() {
        seat.put(guard);
    }
}

/// The new server checked as before a start, its streamed assets downloaded. Whether the game has to start
/// anew for it, as its mods have programs in them.
fn check(job: &Arc<Mutex<Job>>, ctx: &Ctx, to: &OnlineServer, plan: &Plan) -> Result<bool, String> {
    use crate::job::progress::Phase;
    let protocol = crate::online::build_protocol::of_package(&plan.package);
    // Our own build starts into a server.
    let running = || {
        let locked = job.lock().unwrap();
        let online = locked.play.online.as_ref();
        let game = online.and_then(|online| online.control.switch_now().1);
        preflight::Running {
            restarts: way_of(game.as_ref()).0 == Way::Restart,
            started_alone: false,
        }
    };
    let target = preflight::Target {
        address: &to.address,
        name: crate::play::asset_ask::name_of(to),
        server_id: to.portal_id(),
        key: to.key.as_deref(),
        punch: to.punch.as_deref(),
        protocol: protocol.as_deref(),
        running: Some(&running),
        restart: preflight::RestartYes::Switch,
    };
    let home = crate::play::online_play::package_home(&plan.package);
    let mut progress = |done: u64, total: u64| {
        let counted = job
            .lock()
            .unwrap()
            .state
            .progress
            .count(Phase::Receiving, done, total);
        if counted {
            ctx.request_repaint();
        }
    };
    let assets = Assets {
        remembered: crate::play::asset_ask::remembered(to),
        ..plan.assets
    };
    let mut ask = |question: &crate::online::join_prompt::Question| {
        let restarts = || running().restarts;
        crate::play::asset_ask::ask(job, ctx, to, &home, question, false, &restarts)
    };
    let mut player = preflight::Player {
        ask: &mut ask,
        progress: &mut progress,
        stopped: &|| crate::play::asset_ask::stopped(job),
    };
    let prepared = preflight::before_switch(&target, &home, assets, &mut player)?;
    job.lock().unwrap().state.log.extend(prepared.log);
    Ok(prepared.restart)
}

/// The switch was refused, or cancelled by the player, before the game heard of it: the game stays
/// where it is.
fn refused(job: &Arc<Mutex<Job>>, ctx: &Ctx, to: &OnlineServer, error: String) {
    {
        let mut locked = job.lock().unwrap();
        let line = format!("Could not switch to {}: {error}", to.name);
        locked.state.log.push(line);
        let Some(online) = locked.play.online.as_mut() else {
            return;
        };
        if preflight::is_cancelled(&error) {
            online.going = None;
        } else {
            online.refused(error);
        }
        // In single player nothing of ours runs beside the game.
        if online.left {
            locked.play.guard.put(None);
        }
    }
    stage(job, ctx, msg_str!("Playing"));
}

/// How the switch goes, and why not in place: in place only with the game's word that it can now.
pub(crate) fn way_of(game: Option<&GameSays>) -> (Way, String) {
    match game {
        None => (
            Way::Restart,
            "this game client does not switch in place".into(),
        ),
        Some(says) if says.in_place => (Way::InPlace, String::new()),
        Some(says) => (
            Way::Restart,
            says.why
                .clone()
                .unwrap_or_else(|| "the game cannot now".into()),
        ),
    }
}

/// Where the game's link joins for `server`.
pub(crate) fn target_of(server: &OnlineServer) -> Target {
    Target {
        server: server.address.clone(),
        server_id: server.portal_id().to_owned(),
        key: server.key.clone(),
        punch: server.punch.clone(),
    }
}

/// The job's stage for how far a switch in place got.
pub(crate) fn stage_of(stage: Option<Stage>, from: &str, to: &str) -> String {
    match stage {
        None => msg!("Switching to {to}"),
        Some(Stage::Covered) => msg!("Leaving {from}"),
        Some(Stage::Left) => msg_str!("Cleaning up").into(),
        Some(_) => {
            msg!("Joining {to}")
        }
    }
}

/// Why the player is back in their story, in the game's words.
pub(crate) fn words_of(reason: Option<String>) -> String {
    let said = reason.filter(|reason| !reason.trim().is_empty());
    said.unwrap_or_else(|| msg_str!("The game could not join the server. Try again.").into())
}

/// Whether a switch in place is stuck: `at_stage` long at `stage`. The game tells each stage as
/// it ends, so after `cleared` it waits for the new server to let the player in, which a server
/// with a queue may hold for as long as it likes: that wait has no limit.
pub(crate) fn overdue(stage: Option<Stage>, at_stage: Duration) -> bool {
    stage != Some(Stage::Cleared) && at_stage > SWITCH_LIMIT
}

/// Follows a switch in place until the game says it is done; a failure, or a stage it is stuck
/// at ([`overdue`]), goes on by restart.
fn follow(job: &Arc<Mutex<Job>>, ctx: &Ctx, to: &OnlineServer, id: u64) {
    let (mut at, mut since) = (None, Instant::now());
    let Some((from, control)) = job.lock().unwrap().play.online.as_ref().map(|online| {
        let from = online.server.name.clone();
        (from, online.control.clone())
    }) else {
        return;
    };
    let mut shown = String::new();
    loop {
        std::thread::sleep(FOLLOW_TICK);
        if job.lock().unwrap().play.online.is_none() {
            // The game closed meanwhile; the Play ended with it.
            return;
        }
        let (pending, _) = control.switch_now();
        let Some(pending) = pending.filter(|pending| pending.id == id) else {
            return;
        };
        if pending.stage != at {
            (at, since) = (pending.stage, Instant::now());
        }
        match pending.stage {
            Some(Stage::Done) => return switched(job, ctx, to),
            Some(Stage::Refused) => {
                control.end_switch();
                control.on_no_server();
                return refused(job, ctx, to, words_of(pending.reason));
            }
            Some(Stage::Failed) => {
                let reason = pending.reason.unwrap_or_default();
                let line = format!("The switch in place failed ({reason}); restarting the game.");
                job.lock().unwrap().state.log.push(line);
                return restart(job, ctx, to);
            }
            stage_now if overdue(stage_now, since.elapsed()) => {
                let line = "The switch in place did not finish in time; restarting the game.";
                job.lock().unwrap().state.log.push(line.into());
                return restart(job, ctx, to);
            }
            stage_now => {
                let text = stage_of(stage_now, &from, &to.name);
                if text != shown {
                    stage(job, ctx, &text);
                    shown = text;
                }
            }
        }
    }
}

/// The game is on the new server: the job plays there, and Discord shows it.
fn switched(job: &Arc<Mutex<Job>>, ctx: &Ctx, to: &OnlineServer) {
    {
        let mut locked = job.lock().unwrap();
        let Some(online) = locked.play.online.as_mut() else {
            return;
        };
        online.server = to.clone();
        online.going = None;
        online.left = false;
        online.control.end_switch();
        let line = format!("Switched to {} ({}).", to.name, to.address);
        locked.state.log.push(line);
    }
    stage(job, ctx, msg_str!("Playing"));
    to.show_on_discord();
}

/// A switch by restart: the game covers the screen (when it asks the launcher at all), then the
/// launcher closes it, and the Play that follows joins `to`.
fn restart(job: &Arc<Mutex<Job>>, ctx: &Ctx, to: &OnlineServer) {
    let text = msg!("Switching to {name}", name = to.name);
    close_for(job, ctx, Next::Join(to.clone()), &text);
}

/// Waits until the game covered its screen for what was queued on `control`: not at all for one that
/// never asks the launcher.
pub(crate) fn wait_for_cover(control: &crate::online::join::LinkControl) {
    let began = Instant::now();
    while began.elapsed() < COVER_WAIT {
        let (pending, game) = control.switch_now();
        let covered = pending.is_some_and(|pending| pending.stage.is_some());
        if game.is_none() || covered {
            break;
        }
        std::thread::sleep(FOLLOW_TICK);
    }
}

/// Closes the game, once it covered the screen, for the start that follows (`next`); the job reads
/// `text` meanwhile.
pub(crate) fn close_for(job: &Arc<Mutex<Job>>, ctx: &Ctx, next: Next, text: &str) {
    let control = job
        .lock()
        .unwrap()
        .play
        .online
        .as_ref()
        .map(|online| online.control.clone());
    if let Some(control) = control {
        wait_for_cover(&control);
    }
    let pid = {
        let mut locked = job.lock().unwrap();
        locked.play.after_exit = Some(next);
        locked.process.ended_by_launcher = true;
        locked.process.pid
    };
    stage(job, ctx, text);
    if let Some(pid) = pid {
        crate::platform::stop_program(pid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn says(in_place: bool, why: Option<&str>) -> GameSays {
        GameSays {
            protocol: Some("25".into()),
            in_place,
            why: why.map(str::to_owned),
            in_world: true,
            ..GameSays::default()
        }
    }

    #[test]
    fn a_switch_goes_in_place_only_when_the_game_says_it_can() {
        let can = says(true, None);
        assert_eq!(way_of(Some(&can)).0, Way::InPlace);
        assert_eq!(way_of(None).0, Way::Restart, "an older game never asks");
        let streamed = says(false, Some("streamed"));
        assert_eq!(way_of(Some(&streamed)), (Way::Restart, "streamed".into()));
    }

    #[test]
    fn a_stuck_stage_is_given_up_but_a_queue_on_the_new_server_is_waited_for() {
        let long = SWITCH_LIMIT + Duration::from_secs(1);
        let stages = [
            None,
            Some(Stage::Covered),
            Some(Stage::Left),
            Some(Stage::Joining),
        ];
        for stage in stages {
            assert!(!overdue(stage, SWITCH_LIMIT), "{stage:?}");
            assert!(overdue(stage, long), "{stage:?}");
        }
        assert!(!overdue(Some(Stage::Cleared), long * 100));
    }

    #[test]
    fn the_stage_follows_what_the_game_tells() {
        let shown = |stage| stage_of(stage, "A", "B");
        assert_eq!(shown(None), "Switching to B");
        assert_eq!(shown(Some(Stage::Covered)), "Leaving A");
        assert_eq!(shown(Some(Stage::Left)), "Cleaning up");
        assert_eq!(shown(Some(Stage::Cleared)), "Joining B");
        assert_eq!(shown(Some(Stage::Joining)), "Joining B");
    }

    #[test]
    fn a_refused_join_is_told_in_the_games_words_or_in_a_plain_sentence() {
        let full = "The server is full.";
        assert_eq!(words_of(Some(full.into())), full);
        for silent in [None, Some(" ".to_owned())] {
            assert_eq!(
                words_of(silent),
                "The game could not join the server. Try again."
            );
        }
    }
}
