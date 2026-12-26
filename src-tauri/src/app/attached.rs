// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Playing on a server with a game another launcher started ([`crate::online::attached`]).
//!
//! A join is a new start of that game by this launcher: the server is checked first, as before any
//! start; the game covers its screen and is closed; then the same program starts into the server
//! ([`crate::play::attached_start`]). Leaving starts it once more, as the player's launcher did,
//! with the player's own mods. Whatever fails before the game is closed leaves it where it is.

use std::process::Child;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::app::library::tell_games;
use crate::app::switch::{target_of, wait_for_cover, FOLLOW_TICK};
use crate::app::App;
use crate::core::notify::Ctx;
use crate::online::attached::{self, Game, Restarting};
use crate::online::join::{GameLink, LinkControl};
use crate::online::preflight::{self, Assets};
use crate::online::switch::{SwitchTo, Way};
use crate::play::online_play::{Going, OnlinePlaying};
use crate::play::{asset_ask, attached_start, install_lock, OnlineServer};
use crate::settings::Saved;

/// How long the game may take to end once it is asked to: well before, it is closed by force.
const ENDS_WITHIN: Duration = Duration::from_secs(30);

/// Where the attached game plays, by the number of its run.
#[derive(Clone, Default)]
pub(crate) struct Beside(Arc<Mutex<Option<(u64, OnlinePlaying)>>>);

/// What a start into a server needs of the player's settings.
pub(crate) struct Plan {
    pub(crate) assets: Assets,
    pub(crate) strict_handles: bool,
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
            beside.restart_into(ctx, &server, &plan)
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

    fn restart_into(&self, ctx: &Ctx, server: &OnlineServer, plan: &Plan) -> Result<(), String> {
        attached::next_version();
        let (game, _) = attached::game().ok_or(msg_str!("No game is running"))?;
        let home = crate::online::mod_home::home();
        let protocol = crate::online::build_protocol::of_package(&game.version);
        let target = preflight::Target {
            address: &server.address,
            name: asset_ask::name_of(server),
            server_id: server.portal_id(),
            key: server.key.as_deref(),
            punch: server.punch.as_deref(),
            protocol: protocol.as_deref(),
        };
        let framework = attached_start::framework_home(&home);
        let assets = preflight::Assets {
            remembered: asset_ask::remembered(server),
            ..plan.assets
        };
        // Until the game closes for the restart the player may close it: then nobody goes anywhere.
        let gone = || !attached::game().is_some_and(|(_, pid)| crate::platform::process_alive(pid));
        let mut player = preflight::Player {
            ask: &mut |question| asset_ask::ask_beside(server, &framework, question, &gone),
            progress: &mut |_, _| {},
            stopped: &gone,
        };
        preflight::before_switch(&target, &framework, assets, &mut player)?;
        let link = server.game_link()?;
        let to = SwitchTo {
            target: target_of(server),
            world: server.world.clone(),
            name: server.name.clone(),
        };
        let _restarting = self.close(|control| control.queue_switch(to, Way::Restart))?;
        // Only now: no run of the game has its saves' folder open.
        let started = attached_start::into_server(&game, &home, server, &link, plan.strict_handles)
            .and_then(|mut command| {
                command
                    .spawn()
                    .map_err(|error| msg!("Could not start the game: {error}"))
            });
        match started {
            Ok(child) => {
                self.runs(ctx, child, &game, link, Some(server));
                server.show_on_discord();
                Ok(())
            }
            Err(error) => {
                // The player is not left without a game.
                self.start_as_before(ctx, &game)?;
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
        let child = attached_start::as_before(game, &link)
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
