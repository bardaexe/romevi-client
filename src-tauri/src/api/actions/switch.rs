// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Join while the game plays online: a switch to the other server ([`crate::app::switch`]),
//! instead of a second start. From single player a join starts the game anew, as before.

use serde_json::{json, Value};

use crate::app::App;
use crate::play::online_play::same_server;
use crate::play::OnlineServer;
use crate::projects::installed::channel_package;

impl App {
    /// Whether the game plays on a server now, so a join becomes a switch.
    pub(crate) fn playing_online(&self) -> bool {
        let job = self.jobs.job.lock().unwrap();
        job.state.running && job.play.online.is_some()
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
                online.switching_to.is_some(),
                same_server(&online.server, &server),
            )?;
            locked.state.repo.clone().unwrap_or_default()
        };
        let package = channel_package(&repo).ok_or(msg_str!(
            "This build's files are incomplete: press Fix and verify, or install it again."
        ))?;
        let plan = crate::app::switch::Plan {
            package,
            assets: crate::online::preflight::Assets {
                remembered: None,
                choice: self.settings.saved.asset_choice(),
                cache_gb: self.settings.saved.asset_cache_gb(),
            },
            in_place: self.settings.saved.switch_in_place(),
        };
        let ctx = self.ctx.clone();
        crate::app::switch::begin(&job, &ctx, server, plan);
        Ok(json!({ "next": "switching" }))
    }

    /// A switch by restart: once the game has closed and its Play ended, the next Play starts
    /// into the new server with the same build. On the window's look, after the jobs' results.
    pub(crate) fn join_after_switch(&mut self) {
        let (server, repo) = {
            let mut job = self.jobs.job.lock().unwrap();
            if job.state.running {
                return;
            }
            let Some(server) = job.play.join_after_exit.take() else {
                return;
            };
            (server, job.state.repo.clone())
        };
        match repo.as_deref().map(|repo| self.project(repo)) {
            Some(Ok(project)) => {
                if let Err(error) = self.start_join(project, server) {
                    self.jobs.job.lock().unwrap().state.log.push(error);
                }
            }
            _ => self.jobs.job.lock().unwrap().state.log.push(format!(
                "Could not start the game into {}: its build is not installed now.",
                server.name
            )),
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
