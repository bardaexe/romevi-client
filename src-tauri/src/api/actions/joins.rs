// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Join for a server known by its portal id (punching through its router when the portal says so),
//! one on the home network and one at a typed address: each makes the [`OnlineServer`] the build starts into, or switches the
//! game there while it plays online.

use serde_json::{json, Value};

use crate::app::App;
use crate::online::ways::Way;
use crate::play::server::OnlineServer;

impl App {
    /// The player's answer to the question before a join: the waiting join goes on with it
    /// (online/join_prompt.rs).
    pub(crate) fn answer_join(&self, reply: crate::online::join_prompt::Reply) -> Value {
        crate::online::join_prompt::answer(reply);
        Value::Null
    }

    /// Join for a server by its portal id: on this PC or this network when it runs there
    /// (online/ways.rs), else its address and key as the portal lists them now, punching through
    /// its router when the portal says to.
    pub(crate) fn join_listed(&mut self, id: &str, repo: Option<&str>) -> Result<Value, String> {
        if !self.playing_online() {
            self.no_job_running()?;
        }
        let (address, server) = match crate::online::ways::to(id)? {
            Way::Near(server) => {
                return self.join_or_switch(repo, super::play::local_online(server));
            }
            Way::Listed(address, server) => (address, server),
        };
        self.join_or_switch(
            repo,
            OnlineServer {
                address,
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
        let server = crate::online::lan::find(address)
            .ok_or(msg_str!(
                "That server does not answer on this network right now. Check that it runs, then press Join again."
            ))?;
        self.join_or_switch(repo, super::play::local_online(server))
    }

    /// Join for the server Direct connect found at `address`, at the key it showed then: `agreed`
    /// is what the player said yes to (online/direct.rs). Once it is on its way, the address is
    /// kept on this PC.
    pub(crate) fn join_address(
        &mut self,
        join: &super::play::AddressJoin,
    ) -> Result<Value, String> {
        if !self.playing_online() {
            self.no_job_running()?;
        }
        let server = crate::online::direct::chosen(&join.address, join.agreed.as_deref())?;
        let server = super::play::local_online(server);
        let answer = self.join_or_switch(join.repo.as_deref(), server)?;
        if on_its_way(&answer) {
            crate::online::direct::joined(&join.address);
        }
        Ok(answer)
    }

    /// Starts the game into `server` with the build Join picks; while the game plays online
    /// already, switches it there instead ([`Self::switch_to`]). Every way into a server comes
    /// here, so none goes round the notice on what ROME VI records there
    /// (`{"next": "telemetry_notice"}` until the player accepted it).
    pub(crate) fn join_or_switch(
        &mut self,
        repo: Option<&str>,
        server: OnlineServer,
    ) -> Result<Value, String> {
        // The window shows the notice and asks again once it is accepted.
        if self.settings.saved.needs_telemetry_notice() {
            return Ok(json!({ "next": "telemetry_notice" }));
        }
        if self.playing_online() {
            return self.switch_to(server);
        }
        if crate::online::attached::view().is_some() {
            return self.join_attached(server);
        }
        // Another game than one that runs already is a build's, and the package build has none.
        #[cfg(not(feature = "updater"))]
        return Err(msg_str!("No game is running").into());
        #[cfg(feature = "updater")]
        {
            let project = self.join_build(repo)?;
            self.start_join(project, server)
        }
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

/// Whether a join's answer means that it goes ahead, with nothing left to ask the player.
fn on_its_way(answer: &Value) -> bool {
    matches!(answer["next"].as_str(), Some("started" | "switching"))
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

    fn server() -> OnlineServer {
        OnlineServer {
            address: "127.0.0.1:46060".into(),
            id: String::new(),
            world: String::new(),
            name: "A".into(),
            players: 0,
            max_players: 0,
            key: None,
            punch: None,
            listed: None,
        }
    }

    fn app(saved: crate::settings::Saved) -> App {
        App::without_background(crate::core::notify::Ctx::new(|| {}), saved)
    }

    #[test]
    fn no_way_into_a_server_goes_round_the_telemetry_notice() {
        use crate::settings::saved::TELEMETRY_NOTICE_VERSION;
        // Never asked, or an older text accepted: the window is told to ask.
        for accepted in [
            0,
            TELEMETRY_NOTICE_VERSION - 1,
            TELEMETRY_NOTICE_VERSION + 1,
        ] {
            let mut app = app(crate::settings::Saved {
                telemetry_notice_accepted: accepted,
                ..Default::default()
            });
            let next = app.join_or_switch(None, server()).unwrap();
            assert_eq!(next, json!({ "next": "telemetry_notice" }), "{accepted}");
            // A caller that does not ask first gets nowhere either.
            assert!(app.switch_to(server()).is_err());
            assert!(!app.job_running().0 && app.jobs.join.is_none());
        }
        // Developer mode records nothing, so it does not ask; without it the notice is back.
        let mut developer = app(crate::settings::Saved {
            developer_mode: true,
            ..Default::default()
        });
        let error = developer
            .join_or_switch(Some("romevi://none"), server())
            .unwrap_err();
        assert!(!error.contains("records"), "{error}");
        developer.settings.saved.developer_mode = false;
        let next = developer.join_or_switch(None, server()).unwrap();
        assert_eq!(next, json!({ "next": "telemetry_notice" }));
        // Accepted: the join goes on (to a build that is not there in this test).
        let mut app = app(crate::settings::Saved {
            telemetry_notice_accepted: TELEMETRY_NOTICE_VERSION,
            ..Default::default()
        });
        let error = app
            .join_or_switch(Some("romevi://none"), server())
            .unwrap_err();
        assert!(!error.contains("records"), "{error}");
    }

    #[test]
    fn an_address_is_kept_only_once_the_join_goes_ahead() {
        for (next, goes) in [
            ("started", true),
            ("switching", true),
            ("telemetry_notice", false),
            ("other_mods", false),
            ("restart", false),
        ] {
            assert_eq!(on_its_way(&json!({ "next": next })), goes, "{next}");
        }
    }

    #[test]
    fn settings_with_the_old_switch_see_the_notice_like_everyone_else() {
        for old in [r#"{"gameplay_telemetry_off":true}"#, "{}"] {
            let saved: crate::settings::Saved = serde_json::from_str(old).unwrap();
            assert!(!saved.telemetry_notice_current(), "{old}");
        }
    }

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
