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
        Ok(self.start_join(project, server))
    }

    fn no_job_running(&self) -> Result<(), String> {
        if self.job_running().0 {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        Ok(())
    }
}
