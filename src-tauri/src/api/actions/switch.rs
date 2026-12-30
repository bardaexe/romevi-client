// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Join while the game plays online: a switch to the other server ([`crate::app::switch`]),
//! instead of a second start. From single player a join starts the game anew, as before.

use serde_json::{json, Value};

use crate::app::App;
use crate::online::attached::{self, Asks};
use crate::online::preflight::RestartYes;
use crate::play::online_play::{same_server, Next};
use crate::play::OnlineServer;
use crate::projects::installed::channel_package;

impl App {
    /// Whether a game plays that a join takes to the server: on another one now, or in single
    /// player with ROME VI in it.
    pub(crate) fn playing_online(&self) -> bool {
        let job = self.jobs.job.lock().unwrap();
        let online = job.play.online.as_ref().filter(|_| job.state.running);
        online.is_some_and(|online| online.takes_a_switch())
    }

    /// Switches the playing game to `server`: checked first in the background, the game told
    /// only once the checks passed. `{"next": "switching"}`, or why no switch can begin.
    pub(crate) fn switch_to(&mut self, server: OnlineServer) -> Result<Value, String> {
        if self.settings.saved.needs_telemetry_notice() {
            return Err(super::play::NEEDS_TELEMETRY_NOTICE.into());
        }
        let job = self.jobs.job.clone();
        let repo = {
            let locked = job.lock().unwrap();
            let online = locked
                .play
                .online
                .as_ref()
                .ok_or(msg_str!("Wait for the current job to finish."))?;
            switch_allowed(
                online.going.is_some(),
                !online.left && same_server(&online.server, &server),
            )?;
            locked.state.repo.clone().unwrap_or_default()
        };
        let package = channel_package(&repo).ok_or(msg_str!(
            "This build's files are incomplete: press Fix and verify, or install it again."
        ))?;
        let plan = crate::app::switch::Plan {
            package,
            developer: self.settings.saved.developer(),
            assets: self.assets(),
        };
        let ctx = self.ctx.clone();
        crate::app::switch::begin(&job, &ctx, server, plan);
        Ok(json!({ "next": "switching" }))
    }

    /// Takes the game another launcher started to `server`. From single player the story ends, so the
    /// player is asked first: `{"next": "join"}` when the running game can join, `{"next": "restart"}`
    /// when it has to restart (`why`: a sentence, or null), `{"next": "other_mods"}` with other mods in
    /// it (`viper`: VIper is one of them); then [`crate::online::attached::agree`].
    pub(crate) fn join_attached(&mut self, server: OnlineServer) -> Result<Value, String> {
        let going = self.beside.with(|playing| {
            let there = !playing.left && same_server(&playing.server, &server);
            switch_allowed(playing.going.is_some(), there)
        });
        going.ok_or(msg_str!("No game is running"))??;
        let agreed = attached::agreed();
        if let Some((asks, why)) = attached::asks_first()? {
            let why = why.map(crate::core::i18n::localize);
            return Ok(match asks {
                Asks::Join => json!({ "next": "join", "server": server.name }),
                Asks::Restart(mods) if mods.is_empty() => {
                    json!({ "next": "restart", "server": server.name, "why": why })
                }
                Asks::Restart(mods) => {
                    let viper = mods.iter().any(|name| name == attached::VIPER);
                    json!({ "next": "other_mods", "mods": mods, "viper": viper, "server": server.name })
                }
            });
        }
        let plan = crate::app::attached::Plan {
            restart: match agreed {
                Some(Asks::Restart(_)) => RestartYes::Given,
                Some(Asks::Join) => RestartYes::Missing,
                None => RestartYes::Switch,
            },
            assets: self.assets(),
            strict_handles: !self.settings.saved.pages_strict_handles_off,
        };
        self.beside.join(&self.ctx, server, plan);
        Ok(json!({ "next": "switching" }))
    }

    /// What the player allows of a server's streamed assets.
    fn assets(&self) -> crate::online::preflight::Assets {
        crate::online::preflight::Assets {
            remembered: None,
            choice: self.settings.saved.asset_choice(),
            cache_gb: self.settings.saved.asset_cache_gb(),
        }
    }

    /// The game another launcher started goes back to single player.
    fn leave_attached(&mut self) -> Result<Value, String> {
        let may = self.beside.with(|playing| {
            if playing.left {
                return Err(msg_str!("The game is not on a server.").to_owned());
            }
            switch_allowed(playing.going.is_some(), false)
        });
        may.ok_or(msg_str!("No game is running"))??;
        self.beside.leave(&self.ctx);
        Ok(json!({ "next": "leaving" }))
    }

    /// Takes the playing game off its server: ROME VI's own build closes ([`crate::app::leave`]), a game
    /// another launcher started goes back to single player.
    pub(crate) fn leave_server(&mut self) -> Result<Value, String> {
        if crate::online::attached::view().is_some() {
            return self.leave_attached();
        }
        crate::app::leave::begin(&self.jobs.job.clone(), &self.ctx)?;
        Ok(json!({ "next": "leaving" }))
    }

    /// Once a game the launcher closed has ended: the next one starts with the same build, into the
    /// new server, or, when the player left theirs, the launcher comes to the front. On the window's
    /// look, after the jobs' results.
    pub(crate) fn start_after_exit(&mut self) {
        let (next, repo) = {
            let mut job = self.jobs.job.lock().unwrap();
            if job.state.running {
                return;
            }
            let Some(next) = job.play.after_exit.take() else {
                return;
            };
            (next, job.state.repo.clone())
        };
        let started = match (repo.as_deref().map(|repo| self.project(repo)), next) {
            (Some(Ok(project)), Next::Join(server)) => self.start_join(project, server).map(drop),
            (_, Next::Launcher) => {
                crate::play::follow::show_the_launcher();
                Ok(())
            }
            _ => Err("Could not start the game again: its build is not installed now.".into()),
        };
        if let Err(error) = started {
            self.jobs.job.lock().unwrap().state.log.push(error);
        }
    }
}

/// Whether a switch may begin: not while one is under way, nor to the server the game is on.
fn switch_allowed(switching: bool, same: bool) -> Result<(), String> {
    if switching {
        return Err(
            msg_str!("The game is already switching servers. Wait for it to finish.").into(),
        );
    }
    if same {
        return Err(msg_str!("You are already playing on this server.").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_switch_waits_for_the_last_and_never_goes_to_the_same_server() {
        assert!(switch_allowed(false, false).is_ok());
        assert!(switch_allowed(true, false).is_err());
        assert!(switch_allowed(false, true).is_err());
    }

    #[test]
    fn a_join_without_an_online_game_is_no_switch() {
        let app = App::without_background(
            crate::core::notify::Ctx::new(|| {}),
            crate::settings::Saved::default(),
        );
        assert!(!app.playing_online());
    }
}
