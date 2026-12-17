// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Join for a listed server, a server an invite code leads to, and a server on the home network:
//! each makes the [`OnlineServer`] the build starts into.

use serde_json::Value;

use crate::app::App;
use crate::play::server::OnlineServer;

impl App {
    /// Join for a listed server: its address and key as the portal lists them now.
    pub(crate) fn join_listed(&mut self, id: &str, repo: Option<&str>) -> Result<Value, String> {
        self.no_job_running()?;
        let server = crate::online::servers::by_id(id)?;
        let (Some(address), Some(port)) = (server.address.as_deref(), server.port) else {
            return Err(msg_str!("This server is not running right now.").into());
        };
        let project = self.join_build(repo)?;
        Ok(self.start_join(
            project,
            OnlineServer {
                address: format!("{address}:{port}"),
                id: server.id.clone(),
                world: crate::online::servers::world_of(&server.id),
                name: server.name.clone(),
                players: server.players,
                max_players: server.max_players,
                key: server.key.clone(),
                punch: None,
            },
        ))
    }

    /// Join for the server an invite code leads to, punching through its router when the
    /// portal says so.
    pub(crate) fn join_invite(&mut self, code: &str, repo: Option<&str>) -> Result<Value, String> {
        self.no_job_running()?;
        let invited = crate::online::invites::resolve(code)?;
        let project = self.join_build(repo)?;
        let punch = invited.punch.then(|| invited.stun.clone());
        Ok(self.start_join(
            project,
            OnlineServer {
                address: invited.host_port(),
                world: crate::online::servers::world_of(&invited.server_id),
                id: invited.server_id,
                name: invited.name,
                players: 0,
                max_players: 0,
                key: Some(invited.key),
                punch,
            },
        ))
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
        Ok(self.start_join(project, super::play::local_online(server)))
    }

    fn no_job_running(&self) -> Result<(), String> {
        if self.job_running().0 {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        Ok(())
    }
}
