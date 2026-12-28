// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The launcher's own update.

use crate::api::Outcome;
use crate::app::App;
use crate::core::notify::Ctx;
use serde::Deserialize;
use serde_json::Value;

/// The launcher's own update.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum UpdaterAction {
    CheckUpdate,
    DownloadUpdate,
    RestartToUpdate,
    /// Swaps the launcher's window for the update screen, which downloads the update and restarts.
    UpdateNow,
    /// Leaves the update screen for the launcher's window; a download goes on in the background.
    LeaveUpdate,
}

impl App {
    pub(super) fn act_updater(
        &mut self,
        action: UpdaterAction,
        ctx: Ctx,
    ) -> Result<Outcome, String> {
        let value = match action {
            UpdaterAction::CheckUpdate => {
                self.services.updater.check(&ctx);
                Value::Null
            }
            UpdaterAction::DownloadUpdate => {
                if crate::selfupdate::INSTALLS_UPDATES {
                    self.services.updater.download(&ctx);
                }
                Value::Null
            }
            // Linux, and a development build, update from the portal's Downloads page
            // (crate::selfupdate::INSTALLS_UPDATES).
            UpdaterAction::UpdateNow if !crate::selfupdate::INSTALLS_UPDATES => {
                crate::platform::open_url(crate::selfupdate::RELEASES)?;
                Value::Null
            }
            UpdaterAction::UpdateNow => {
                match &self.services.updater.state {
                    crate::selfupdate::State::Available(_)
                    | crate::selfupdate::State::Failed(_)
                    | crate::selfupdate::State::Limited(_)
                        if self.services.updater.release.is_some() =>
                    {
                        self.services.updater.download(&ctx)
                    }
                    crate::selfupdate::State::Downloading
                    | crate::selfupdate::State::Downloaded(_) => {}
                    _ => return Err(msg_str!("No update is ready.").into()),
                }
                return Ok(Outcome::OpenUpdateScreen);
            }
            UpdaterAction::LeaveUpdate => return Ok(Outcome::CloseUpdateScreen),
            UpdaterAction::RestartToUpdate => {
                if self.job_running().0 || crate::online::attached::after::playing() {
                    return Err(msg_str!("Wait for the current job to finish first.").into());
                }
                let crate::selfupdate::State::Downloaded(update) = &self.services.updater.state
                else {
                    return Err(msg_str!("No update is ready.").into());
                };
                match crate::selfupdate::restart_with(update) {
                    Ok(()) => return Ok(Outcome::Exit),
                    Err(error) => {
                        self.services.updater.restart_error = Some(error.clone());
                        return Err(error);
                    }
                }
            }
        };
        ctx.request_repaint();
        Ok(Outcome::Value(value))
    }
}
