// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Playing on a server with a game another launcher started ([`crate::online::attached`]).
//!
//! The server is checked first, as before any start. When the game says that it can, it joins in place
//! ([`crate::online::switch`]): the player's story ends in the running game and its saves are left as they
//! are. Else, or when that fails, the join is a new start of the game by this launcher: the game covers
//! its screen and is closed; then the same program starts into the server
//! ([`crate::play::attached_start`]). Leaving starts it once more, as the player's launcher did, with the
//! player's own mods. Whatever fails before the game is closed or its story ended leaves it where it is.

use std::process::Child;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::app::library::tell_games;
use crate::app::switch::{overdue, target_of, wait_for_cover, words_of, FOLLOW_TICK};
use crate::app::App;
use crate::core::notify::Ctx;
use crate::online::asset_download::Prepared;
use crate::online::attached::{self, Game, Restarting};
use crate::online::join::{GameLink, LinkControl};
use crate::online::join_prompt::{Answer, Question};
use crate::online::preflight::{self, Assets, RestartYes, Running};
use crate::online::switch::{Pending, Stage, SwitchTo, Way};
use crate::play::online_play::{Going, OnlinePlaying};
use crate::play::{asset_ask, attached_start, install_lock, OnlineServer};
use crate::settings::Saved;

/// How long the game may take to end once it is asked to: well before, it is closed by force.
const ENDS_WITHIN: Duration = Duration::from_secs(30);

/// The game's word for a join the player cancelled there (romevi-server `frame/switch/entering`).
const CANCELLED_IN_THE_GAME: &str = "You cancelled the join.";

/// Where the attached game plays, by the number of its run.
#[derive(Clone, Default)]
pub(crate) struct Beside(Arc<Mutex<Option<(u64, OnlinePlaying)>>>);

/// What a start into a server needs of the player's settings.
pub(crate) struct Plan {
    pub(crate) assets: Assets,
    pub(crate) strict_handles: bool,
    /// What the player said about a restart: one they do not know of is asked about.
    pub(crate) restart: RestartYes,
}

/// How a join in place ended.
#[derive(Debug, PartialEq, Eq)]
enum InPlace {
    /// The game is on the server.
    There,
    /// It is where it was, for this reason.
    Stays(String),
    /// It has to restart, for this reason (the log's). `story_goes_on`: it is still where it was.
    Restart { why: String, story_goes_on: bool },
    /// It closed meanwhile.
    Closed,
}

/// How a join in place ended, from how far the game says it got; none while it is under way.
fn ended(pending: Pending, at_stage: Duration) -> Option<InPlace> {
    match pending.stage {
        Some(Stage::Done) => Some(InPlace::There),
        Some(Stage::Refused) => Some(InPlace::Stays(words_of(pending.reason))),
        Some(Stage::Failed) => Some(InPlace::Restart {
            why: pending.reason.unwrap_or_default(),
            story_goes_on: !pending.let_in,
        }),
        // It answers no more, so nobody could be asked in it, and only a restart helps.
        stage if overdue(stage, at_stage) => Some(InPlace::Restart {
            why: "stuck".into(),
            story_goes_on: false,
        }),
        _ => None,
    }
}

impl Beside {
    /// Looks at the run there is; none without a game. A run nothing is known of yet is a game in
    /// single player.
    pub(crate) fn with<Answer>(
        &self,
        look: impl FnOnce(&mut OnlinePlaying) -> Answer,
    ) -> Option<Answer> {
        let (run, control) = attached::run()?;
        let mut held = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if held.as_ref().is_none_or(|(known, _)| *known != run) {
            *held = Some((run, OnlinePlaying::starting(None, control)));
        }
        held.as_mut().map(|(_, playing)| look(playing))
    }

    /// The game's run `run` plays on `server`, or in single player.
    fn is_on(&self, run: u64, server: Option<&OnlineServer>) {
        let Some((now, control)) = attached::run() else {
            return;
        };
        if now == run {
            let playing = OnlinePlaying::starting(server, control);
            *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some((run, playing));
        }
    }

    fn refused(&self, ctx: &Ctx, why: String) {
        self.with(|playing| playing.refused(why));
        ctx.request_repaint();
    }

    /// Takes the game to `server`, on a thread of its own. The caller looked whether it may go.
    pub(crate) fn join(&self, ctx: &Ctx, server: OnlineServer, plan: Plan) {
        self.go(ctx, Going::To(server.clone()), move |beside, ctx| {
            beside.take_to(ctx, &server, &plan)
        });
    }

    /// Takes the game back to single player, on a thread of its own.
    pub(crate) fn leave(&self, ctx: &Ctx) {
        self.go(ctx, Going::Home, Self::restart_home);
    }

    /// The game is not on its server any more, for `reason`: it goes back to single player, and the
    /// player reads why there once more. A game that is on its way already goes there.
    fn dropped(&self, ctx: &Ctx, reason: String) {
        let free = self.with(|playing| playing.going.is_none() && !playing.left);
        if free == Some(true) {
            self.go(ctx, Going::Home, move |beside, ctx| {
                beside.restart_home(ctx)?;
                Err(reason)
            });
        }
    }

    fn go(
        &self,
        ctx: &Ctx,
        going: Going,
        way: impl FnOnce(&Self, &Ctx) -> Result<(), String> + Send + 'static,
    ) {
        self.with(|playing| playing.going = Some(going));
        ctx.request_repaint();
        let (beside, ctx) = (self.clone(), ctx.clone());
        std::thread::spawn(move || {
            match way(&beside, &ctx) {
                Ok(()) => {}
                // The player's own Cancel: nothing to tell them.
                Err(error) if preflight::is_cancelled(&error) => {
                    beside.with(|playing| playing.going = None);
                    ctx.request_repaint();
                }
                Err(error) => beside.refused(&ctx, error),
            }
        });
    }

    /// To `server`, in the running game when it says it can.
    fn take_to(&self, ctx: &Ctx, server: &OnlineServer, plan: &Plan) -> Result<(), String> {
        let control = self.with(|playing| playing.control.clone());
        let control = control.ok_or(msg_str!("No game is running"))?;
        let running = || {
            let says = control.switch_now().1.unwrap_or_default();
            Running {
                restarts: !says.in_place,
                started_alone: says.started_alone,
            }
        };
        if running().restarts {
            attached::next_version();
        }
        let (game, _) = attached::game().ok_or(msg_str!("No game is running"))?;
        // Everything the player is asked, once: a restart they agreed to there is not asked about again.
        let prepared = check(&game, server, plan, &running)?;
        let agreed = plan.restart != RestartYes::Missing || prepared.restart_agreed;
        // They may have read for a while: what the game can do now counts.
        if !prepared.restart && !running().restarts {
            match self.join_in_place(&control, server)? {
                InPlace::There => {
                    server.show_on_discord();
                    ctx.request_repaint();
                    return Ok(());
                }
                // Their own Cancel in the game, which is told to nobody.
                InPlace::Stays(why) if why == CANCELLED_IN_THE_GAME => {
                    return Err(preflight::cancelled())
                }
                InPlace::Stays(why) => return Err(why),
                InPlace::Closed => return Err(msg_str!("The game closed.").into()),
                InPlace::Restart { why, story_goes_on } => {
                    eprintln!("joining in place failed ({why}); only a restart joins");
                    if story_goes_on && !agreed {
                        control.end_switch();
                        control.on_no_server();
                        // The overlay closed for the join.
                        crate::online::overlay::call_up();
                        ask_to_restart(server)?;
                    }
                }
            }
        } else if !prepared.restart && !agreed {
            ask_to_restart(server)?;
        }
        self.restart_into(ctx, server, plan, &game)
    }

    /// Orders the game to `server` in place and follows it until it is there or is not going to be.
    fn join_in_place(
        &self,
        control: &LinkControl,
        server: &OnlineServer,
    ) -> Result<InPlace, String> {
        let (run, _) = attached::run().ok_or(msg_str!("No game is running"))?;
        let id = control.queue_switch(switch_to(server), Way::InPlace);
        let end = follow(control, run, id);
        match end {
            InPlace::There => {
                attached::went(run, true);
                self.is_on(run, Some(server));
                control.end_switch();
            }
            InPlace::Stays(_) => {
                control.end_switch();
                control.on_no_server();
            }
            InPlace::Restart { .. } | InPlace::Closed => {}
        }
        Ok(end)
    }

    /// The server is checked: `game` is closed and starts into it.
    fn restart_into(
        &self,
        ctx: &Ctx,
        server: &OnlineServer,
        plan: &Plan,
        game: &Game,
    ) -> Result<(), String> {
        let home = crate::online::mod_home::home();
        let link = server.game_link()?;
        let _restarting =
            self.close(|control| control.queue_switch(switch_to(server), Way::Restart))?;
        // Only now: no run of the game has its saves' folder open.
        let started = attached_start::into_server(game, &home, server, &link, plan.strict_handles)
            .and_then(|mut command| {
                command
                    .spawn()
                    .map_err(|error| msg!("Could not start the game: {error}"))
            });
        match started {
            Ok(child) => {
                self.runs(ctx, child, game, link, Some(server));
                server.show_on_discord();
                Ok(())
            }
            Err(error) => {
                // The player is not left without a game.
                self.start_as_before(ctx, game)?;
                Err(error)
            }
        }
    }

    fn restart_home(&self, ctx: &Ctx) -> Result<(), String> {
        attached::next_version();
        let (game, _) = attached::game().ok_or(msg_str!("No game is running"))?;
        let _restarting = self.close(|control| control.queue_leave(Way::Restart))?;
        self.start_as_before(ctx, &game)
    }

    fn start_as_before(&self, ctx: &Ctx, game: &Game) -> Result<(), String> {
        let link = GameLink::idle()?;
        let home = crate::online::mod_home::home();
        let child = attached_start::as_before(game, &home, &link)?
            .spawn()
            .map_err(|error| msg!("Could not start the game: {error}"))?;
        self.runs(ctx, child, game, link, None);
        Ok(())
    }

    /// `child` is the run of `game` this launcher started; its installation is held meanwhile.
    fn runs(
        &self,
        ctx: &Ctx,
        child: Child,
        game: &Game,
        link: GameLink,
        server: Option<&OnlineServer>,
    ) {
        let run = attached::started(child.id(), link, server.is_some());
        install_lock::hold_while_it_runs(child, &game.program);
        if let Some(run) = run {
            self.is_on(run, server);
        }
        ctx.request_repaint();
    }

    /// Tells the game where it goes (`order`), closes it once it covered its screen, and waits until
    /// it has ended.
    fn close(&self, order: impl FnOnce(&LinkControl) -> u64) -> Result<Restarting, String> {
        let control = self.with(|playing| playing.control.clone());
        let control = control.ok_or(msg_str!("No game is running"))?;
        let restarting = Restarting::begin();
        order(&control);
        wait_for_cover(&control);
        attached::close();
        let asked = Instant::now();
        while attached::game().is_some_and(|(_, pid)| crate::platform::process_alive(pid)) {
            if asked.elapsed() > ENDS_WITHIN {
                control.end_switch();
                return Err(msg_str!("The game did not close. Close it, then try again.").into());
            }
            std::thread::sleep(FOLLOW_TICK);
        }
        Ok(restarting)
    }
}

/// Follows order `id` of the game's run `run` until it is carried out or is not going to be.
fn follow(control: &LinkControl, run: u64, id: u64) -> InPlace {
    let (mut at, mut since) = (None, Instant::now());
    loop {
        std::thread::sleep(FOLLOW_TICK);
        if attached::run().is_none_or(|(now, _)| now != run) {
            return InPlace::Closed;
        }
        let Some(pending) = control.switch_now().0.filter(|pending| pending.id == id) else {
            return InPlace::Closed;
        };
        if pending.stage != at {
            (at, since) = (pending.stage, Instant::now());
        }
        if let Some(end) = ended(pending, since.elapsed()) {
            return end;
        }
    }
}

fn switch_to(server: &OnlineServer) -> SwitchTo {
    SwitchTo {
        target: target_of(server),
        world: server.world.clone(),
        name: server.name.clone(),
    }
}

/// `server` checked as before a start, for the version of ROME VI in `game`: the player is asked what the
/// server wants, and its streamed assets come down. `running`: what the game says of a join now.
fn check(
    game: &Game,
    server: &OnlineServer,
    plan: &Plan,
    running: &dyn Fn() -> Running,
) -> Result<Prepared, String> {
    let protocol = crate::online::build_protocol::of_package(&game.version);
    let target = preflight::Target {
        address: &server.address,
        name: asset_ask::name_of(server),
        server_id: server.portal_id(),
        key: server.key.as_deref(),
        punch: server.punch.as_deref(),
        protocol: protocol.as_deref(),
        running: Some(running),
        restart: plan.restart,
    };
    let framework = attached_start::framework_home(&crate::online::mod_home::home());
    let assets = Assets {
        remembered: asset_ask::remembered(server),
        ..plan.assets
    };
    let restarts = || running().restarts;
    let mut player = preflight::Player {
        ask: &mut |question| asset_ask::ask_beside(server, &framework, question, &gone, &restarts),
        progress: &mut |_, _| {},
        stopped: &gone,
    };
    preflight::before_switch(&target, &framework, assets, &mut player)
}

/// Whether the game closed: the player may do that at any question, and then nobody goes anywhere.
fn gone() -> bool {
    !attached::game().is_some_and(|(_, pid)| crate::platform::process_alive(pid))
}

/// The player agreed to join `server` in the running game, which turned out not to work: asks whether it
/// may restart. Their story goes on meanwhile, and after a no.
fn ask_to_restart(server: &OnlineServer) -> Result<(), String> {
    let question = Question {
        needs_start: true,
        asks_restart: true,
        ..Question::default()
    };
    let framework = attached_start::framework_home(&crate::online::mod_home::home());
    match asset_ask::ask_beside(server, &framework, &question, &gone, &|| true) {
        Answer::Join { .. } => Ok(()),
        Answer::Cancel => Err(preflight::cancelled()),
        Answer::Unasked => Err(preflight::has_to_restart()),
    }
}

/// Discord hears of the game another launcher started: nothing shows in single player; a server shows
/// itself when the game starts into it. Only a change of that is told: what the launcher's own game
/// shows is left alone. `window`: this launcher has one, and shows itself after the game.
pub(crate) fn tell_discord(window: bool) {
    use crate::integrations::discord;
    static TOLD: std::sync::Mutex<attached::Plays> =
        std::sync::Mutex::new(attached::Plays::Nothing);
    // Of a server the game lost nothing shows until it is back on it.
    discord::server_lost(crate::online::connection::is_lost());
    let mut told = TOLD.lock().unwrap_or_else(|e| e.into_inner());
    let plays = attached::plays();
    if plays == *told {
        return;
    }
    *told = plays;
    match plays {
        attached::Plays::SinglePlayer => discord::beside_single_player(),
        attached::Plays::Nothing if window => discord::stopped_playing(),
        attached::Plays::Nothing => discord::beside_single_player(),
        attached::Plays::Online => {}
    }
}

impl App {
    /// The launcher beside a game another launcher started: the player's settings, language and
    /// account, and none of what the window does for its builds.
    pub(crate) fn beside_a_game(ctx: Ctx, saved: Saved) -> App {
        tell_games(&saved);
        let mut app = App::without_background(ctx, saved);
        app.beside_a_game = true;
        crate::core::i18n::pack::load_all();
        app.apply_language();
        app
    }

    /// Beside a game, the settings as an open launcher last wrote them: the two share one file.
    pub(crate) fn follow_settings(&mut self) {
        if self.beside_a_game {
            self.settings.saved = crate::settings::store::load();
            tell_games(&self.settings.saved);
            self.configure_discord();
        }
    }

    /// A game another launcher started that lost its server for good goes back to single player.
    pub(crate) fn take_lost_games_home(&self) {
        let (beside, ctx) = (self.beside.clone(), self.ctx.clone());
        attached::on_lost_server(move |reason| beside.dropped(&ctx, reason));
        self.leave_for_mods();
    }

    /// A game that may not stay on its server with the server's mods leaves it.
    fn leave_for_mods(&self) {
        let (beside, job, ctx) = (self.beside.clone(), self.jobs.job.clone(), self.ctx.clone());
        crate::online::server_mods::on_must_leave(move |key, reason| {
            let there = beside.with(|playing| asset_ask::key_of(&playing.server) == key);
            if there == Some(true) {
                return beside.dropped(&ctx, reason);
            }
            crate::app::leave::for_mods(&job, &ctx, key, reason);
        });
    }

    /// What the player lets Discord show.
    pub(crate) fn configure_discord(&self) {
        let saved = &self.settings.saved;
        crate::integrations::discord::configure(!saved.discord_off, !saved.discord_server_off);
    }

    /// Stops the job, or closes the game another launcher started as its window's button does.
    pub(crate) fn stop_job_or_game(&mut self) {
        if self.job_running().0 || !attached::close() {
            self.stop_job();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::switch::SWITCH_LIMIT;

    #[test]
    fn a_join_in_place_ends_on_the_server_in_the_story_or_with_a_restart() {
        let soon = Duration::ZERO;
        let long = SWITCH_LIMIT * 2;
        let at = |stage: Option<Stage>, reason: Option<&str>, at_stage| {
            let pending = Pending {
                id: 1,
                to: None,
                way: Way::InPlace,
                told: true,
                stage,
                reason: reason.map(str::to_owned),
                let_in: false,
            };
            ended(pending, at_stage)
        };
        for under_way in [None, Some(Stage::Covered), Some(Stage::Joining)] {
            assert_eq!(at(under_way, None, soon), None);
            let stuck = InPlace::Restart {
                why: "stuck".into(),
                story_goes_on: false,
            };
            assert_eq!(at(under_way, None, long), Some(stuck));
        }
        // A queue on the server is waited for.
        assert_eq!(at(Some(Stage::Cleared), None, long), None);
        assert_eq!(at(Some(Stage::Done), None, soon), Some(InPlace::There));
        assert_eq!(
            at(Some(Stage::Refused), Some("The server is full."), soon),
            Some(InPlace::Stays("The server is full.".into()))
        );
        // Before the server let the player in, their story goes on: a restart is asked about.
        assert_eq!(
            at(Some(Stage::Failed), Some("ready: no"), soon),
            Some(InPlace::Restart {
                why: "ready: no".into(),
                story_goes_on: true
            })
        );
    }
}
