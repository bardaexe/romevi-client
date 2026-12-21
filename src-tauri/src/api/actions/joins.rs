// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Join for a listed server (punching through its router when the portal says so) and a server
//! on the home network: each makes the [`OnlineServer`] the build starts into.

use serde_json::Value;

use crate::app::App;
use crate::play::server::OnlineServer;

impl App {
    /// Join for a listed server: its address and key as the portal lists them now, punching
    /// through its router when the portal says to.
    pub(crate) fn join_listed(&mut self, id: &str, repo: Option<&str>) -> Result<Value, String> {
        self.no_job_running()?;
        let server = crate::online::servers::by_id(id)?;
        let (Some(address), Some(port)) = (server.address.as_deref(), server.port) else {
            return Err(msg_str!("This server is not running right now.").into());
        };
        let project = self.join_build(repo)?;
        self.start_join(
            project,
            OnlineServer {
                address: format!("{address}:{port}"),
                id: server.id.clone(),
                world: crate::online::servers::world_of(&server.id),
                name: server.name.clone(),
                players: server.players,
                max_players: server.max_players,
                key: server.key.clone(),
                punch: server.punch.then(crate::online::punch::stun_servers),
            },
        )
    }

    /// Join for a server on the home network at `address`: asked again now rather than trusted
    /// from the window, and joined at the key it announces.
    pub(crate) fn join_lan(&mut self, address: &str, repo: Option<&str>) -> Result<Value, String> {
        self.no_job_running()?;
        let server = crate::online::lan::find()
            .into_iter()
            .find(|server| server.address == address)
            .ok_or(msg_str!(
                "That server does not answer on this network right now. Check that it runs, then press Join again."
            ))?;
        let project = self.join_build(repo)?;
        self.start_join(project, super::play::local_online(server))
    }

    /// Guard L1: no second start while a game of `repo` runs, the launcher's own or one it no
    /// longer follows (it was restarted, or the game hangs after its window closed, or has not
    /// made one yet). The launcher never ends a game it did not start.
    pub(crate) fn may_start_game(&self, repo: &str) -> Result<(), String> {
        let (running, stage) = self.job_running();
        game_start_allowed(running, stage == "Playing", &|| {
            self.game_process_running(repo)
        })
    }

    fn no_job_running(&self) -> Result<(), String> {
        if self.job_running().0 {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        Ok(())
    }
}

/// What [`App::may_start_game`] decides: the launcher's own game playing, another job, or a game
/// process from the build's folders (`game_process`, asked only when no job runs).
pub(crate) fn game_start_allowed(
    job_running: bool,
    playing: bool,
    game_process: &dyn Fn() -> bool,
) -> Result<(), String> {
    let already = msg_str!("The game is already running or still closing (a game process exists). Wait a moment, or end it in Task Manager, then press Play again.");
    if playing {
        return Err(already.into());
    }
    if job_running {
        return Err(msg_str!("Wait for the current job to finish.").into());
    }
    if game_process() {
        return Err(already.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_still_running_stops_a_second_start() {
        let none = || false;
        let one = || true;
        assert!(game_start_allowed(false, false, &none).is_ok());
        let error = game_start_allowed(false, false, &one).unwrap_err();
        assert!(
            error.starts_with("The game is already running or still closing"),
            "{error}"
        );
        // The launcher's own game, between its process and its window: the same sentence.
        let error = game_start_allowed(true, true, &none).unwrap_err();
        assert!(error.starts_with("The game is already running"), "{error}");
        let error = game_start_allowed(true, false, &|| panic!("not asked while a job runs"));
        assert_eq!(error.unwrap_err(), "Wait for the current job to finish.");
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
        let error = app.may_start_game("romevi://release").unwrap_err();
        assert!(error.starts_with("The game is already running"), "{error}");
        assert_eq!(app.jobs.next_generation, generation, "no job claimed");
        let _ = app.join_local(&[], None).unwrap_err();
        assert!(app.jobs.join.is_none());
    }
}
