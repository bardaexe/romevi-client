// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Join for a listed server (punching through its router when the portal says so) and a server
//! on the home network: each makes the [`OnlineServer`] the build starts into, or switches the
//! game there while it plays online.

use serde_json::Value;

use crate::app::App;
use crate::play::server::OnlineServer;

impl App {
    /// Join for a listed server: its address and key as the portal lists them now, punching
    /// through its router when the portal says to.
    pub(crate) fn join_listed(&mut self, id: &str, repo: Option<&str>) -> Result<Value, String> {
        if !self.playing_online() {
            self.no_job_running()?;
        }
        let server = crate::online::servers::by_id(id)?;
        let (Some(address), Some(port)) = (server.address.as_deref(), server.port) else {
            return Err(msg_str!("This server is not running right now.").into());
        };
        self.join_or_switch(
            repo,
            OnlineServer {
                address: format!("{address}:{port}"),
                id: server.id.clone(),
                world: crate::online::servers::world_of(&server.id),
                name: server.name.clone(),
                players: server.players,
                max_players: server.max_players,
                key: server.key.clone(),
                punch: server.punch.then(crate::online::punch::stun_servers),
                listed: Some(crate::play::server::PublicPage {
                    icon_url: server.icon_url.clone(),
                }),
            },
        )
    }

    /// Join for a server on the home network at `address`: asked again now rather than trusted
    /// from the window, and joined at the key it announces.
    pub(crate) fn join_lan(&mut self, address: &str, repo: Option<&str>) -> Result<Value, String> {
        if !self.playing_online() {
            self.no_job_running()?;
        }
        let server = crate::online::lan::find()
            .into_iter()
            .find(|server| server.address == address)
            .ok_or(msg_str!(
                "That server does not answer on this network right now. Check that it runs, then press Join again."
            ))?;
        self.join_or_switch(repo, super::play::local_online(server))
    }

    /// Starts the game into `server` with the build Join picks; while the game plays online
    /// already, switches it there instead ([`Self::switch_to`]).
    pub(crate) fn join_or_switch(
        &mut self,
        repo: Option<&str>,
        server: OnlineServer,
    ) -> Result<Value, String> {
        if self.playing_online() {
            return self.switch_to(server);
        }
        let project = self.join_build(repo)?;
        self.start_join(project, server)
    }

    /// Whether a start may begin now: not while the launcher's own game plays or another job
    /// runs. A game the launcher no longer follows does not refuse it: the start then waits for
    /// that game to close (`play/second_start.rs`).
    pub(crate) fn may_start_game(&self) -> Result<(), String> {
        let (running, stage) = self.job_running();
        game_start_allowed(running, stage == "Playing")
    }

    fn no_job_running(&self) -> Result<(), String> {
        if self.job_running().0 {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        Ok(())
    }
}

/// What [`App::may_start_game`] decides: whether a job runs, and whether it is the game playing.
pub(crate) fn game_start_allowed(job_running: bool, playing: bool) -> Result<(), String> {
    if playing {
        return Err(
            msg_str!("The game is already running. Close it, then press Play again.").into(),
        );
    }
    if job_running {
        return Err(msg_str!("Wait for the current job to finish.").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_playing_or_another_job_refuses_a_start() {
        assert!(game_start_allowed(false, false).is_ok());
        let error = game_start_allowed(true, true).unwrap_err();
        assert!(error.starts_with("The game is already running"), "{error}");
        let error = game_start_allowed(true, false).unwrap_err();
        assert_eq!(error, "Wait for the current job to finish.");
    }

    #[test]
    fn play_while_the_launchers_game_runs_starts_nothing() {
        use crate::core::notify::Ctx;
        use crate::settings::Saved;
        let mut app = App::without_background(Ctx::new(|| {}), Saved::default());
        {
            let mut job = app.jobs.job.lock().unwrap();
            job.state.running = true;
            job.state.stage = "Playing".into();
        }
        let generation = app.jobs.next_generation;
        let error = app.may_start_game().unwrap_err();
        assert!(error.starts_with("The game is already running"), "{error}");
        assert_eq!(app.jobs.next_generation, generation, "no job claimed");
        let _ = app.join_local(&[], None).unwrap_err();
        assert!(app.jobs.join.is_none());
    }
}
