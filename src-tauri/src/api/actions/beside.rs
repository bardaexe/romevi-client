// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The actions of the build that runs beside a game only: what the overlay may ask
//! ([`crate::api::social::ACTIONS`]). The window's other actions (builds, tools, updates) are not
//! reached from here, so their code is not in that program.

use serde_json::{json, Value};

use super::{Action, LibraryAction, PlayAction, SettingsAction};
use crate::api::Outcome;
use crate::app::App;

fn not_here() -> String {
    msg_str!("This is not possible in the game.").into()
}

impl App {
    /// Nothing is asked about the player's builds, their newest versions least of all.
    pub(crate) fn check_repo(&self, _: &crate::core::notify::Ctx, _: &crate::projects::Project) {}

    pub(super) fn act_beside(&mut self, action: Action) -> Result<Outcome, String> {
        let value = match action {
            Action::Library(LibraryAction::Stop) => {
                self.stop_job_or_game();
                Value::Null
            }
            Action::Play(action) => self.play_beside(action)?,
            Action::Settings(action) => self.set_beside(action)?,
            _ => return Err(not_here()),
        };
        self.ctx.request_repaint();
        Ok(Outcome::Value(value))
    }

    fn play_beside(&mut self, action: PlayAction) -> Result<Value, String> {
        match action {
            PlayAction::ServerInfo { id } => Ok(json!(crate::online::servers::by_id(&id)?)),
            PlayAction::JoinServer { id, .. } => self.join_listed(&id, None),
            PlayAction::JoinLocal { .. } => self.join_local(crate::online::local::PORTS, None),
            PlayAction::JoinLan { address, .. } => self.join_lan(&address, None),
            PlayAction::JoinAddress(join) => self.join_address(&join),
            PlayAction::ForgetAddress { address } => {
                Ok(json!(crate::online::direct::forget(&address)))
            }
            PlayAction::JoinAnswer(reply) => Ok(self.answer_join(reply)),
            PlayAction::LeaveServer => self.leave_server(),
            PlayAction::HoldModsBack { restart } => {
                Ok(json!(crate::online::attached::agree(restart)))
            }
            _ => Err(not_here()),
        }
    }

    fn set_beside(&mut self, action: SettingsAction) -> Result<Value, String> {
        match action {
            SettingsAction::SetSettings { patch } => {
                patch.play.apply(&mut self.settings.saved)?;
                Ok(Value::Null)
            }
            SettingsAction::AcceptTelemetryNotice
            | SettingsAction::ChangePermission { .. }
            | SettingsAction::EndCapture { .. }
            | SettingsAction::ForgetServer { .. }
            | SettingsAction::SignOutViceMods
            | SettingsAction::TakePermissionBack { .. }
            | SettingsAction::LanguageWindow { .. }
            | SettingsAction::SetDiscordPresence { .. }
            | SettingsAction::SetDiscordServer { .. }
            | SettingsAction::SetLanguage { .. }
            | SettingsAction::SetSystemLanguages { .. } => self.act_by_subject(action),
            _ => Err(not_here()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_the_overlay_may_ask_is_answered_and_nothing_else() {
        use crate::api::social::allowed;
        let samples = include_str!("../../../tests/golden/actions.jsonl");
        let mut answered = 0;
        for sample in samples.lines().filter(|line| !line.trim().is_empty()) {
            let asked: Value = serde_json::from_str(sample).unwrap();
            // What the server list or the game would have to answer is not asked of them here.
            if asked["area"] == "play" && allowed("act", &json!({ "action": asked })) {
                continue;
            }
            let Ok(action) = serde_json::from_value::<Action>(asked.clone()) else {
                assert_eq!(asked["area"], "updater", "{sample}");
                continue;
            };
            let mut app = App::for_tests(crate::settings::Saved::default());
            let refused = app.act(action).err() == Some(not_here());
            let may = allowed("act", &json!({ "action": asked }));
            assert!(!(may && refused), "{sample}");
            if !may && asked["type"] != "set_settings" {
                assert!(refused, "{sample}");
            }
            answered += usize::from(!refused);
        }
        assert!(answered > 0);
    }
}
