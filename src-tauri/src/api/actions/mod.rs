// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything the window can ask the launcher to do. Each action answers
//! with a value (often nothing) or a message for the player when it can't.
//!
//! - [`library`]: the list of builds: choosing, adding, favourites, notes, links and reports.
//! - [`install`]: installing, updating and removing builds, and the queue.
//! - [`play`]: starting a build: play, join a server, single player, presets on start.
//! - [`saves`]: saves: lists, imports, exports, slots, backups and checkpoints.
//! - [`launch`]: a build's launch settings: switches, arguments, presets and advice.
//! - [`game_settings`]: the game's own settings: graphics, bindings and launch options in the game's files.
//! - [`mods`]: mods, ReShade and Vice Mods.
//! - [`fix`]: fixing a build: checks, runtimes, caches and storage.
//! - [`settings`]: the launcher's own settings: folders, language, privacy and the rest.
//! - [`developer`]: developer mode: its own build, the harness and the agent runner.
//! - [`bench`]: benchmarks: the player's own, sharing them, and the community's.
//! - [`updater`]: the launcher's own update.
//! - `beside`: all there is of these beside a game, in the build without the `updater` feature.
//! - [`system`]: the system around the launcher: links, folders and the window.

use crate::app::App;
use crate::build::uninstall::remove_tree_forcibly;
use crate::core::dirs::cache_root;
use crate::core::dirs::workspace;
use crate::core::text::project_key;
use crate::core::text::slug;
use crate::projects::Project;
use crate::settings::ProjectLaunch;
use serde::Deserialize;
use serde_json::Value;

pub(crate) mod bench;
#[cfg(not(feature = "updater"))]
mod beside;
pub(crate) mod developer;
pub(crate) mod fix;
pub(crate) mod game_settings;
pub(crate) mod install;
mod joins;
pub(crate) mod launch;
pub(crate) mod library;
pub(crate) mod mods;
pub(crate) mod play;
pub(crate) mod saves;
pub(crate) mod settings;
mod switch;
pub(crate) mod system;
#[cfg(feature = "updater")]
pub(crate) mod updater;

pub(crate) use bench::*;
pub(crate) use developer::*;
pub(crate) use fix::*;
pub(crate) use game_settings::*;
pub(crate) use install::*;
pub(crate) use launch::*;
pub(crate) use library::*;
pub(crate) use mods::*;
pub(crate) use play::*;
pub(crate) use saves::*;
pub(crate) use settings::*;
pub(crate) use system::*;
#[cfg(feature = "updater")]
pub(crate) use updater::*;

/// Everything the window can ask, by area: `{"area": "install", "type": "install", ...}`.
#[derive(Deserialize)]
#[serde(tag = "area", rename_all = "snake_case")]
pub(crate) enum Action {
    Library(LibraryAction),
    Install(InstallAction),
    Play(PlayAction),
    Saves(SavesAction),
    Launch(LaunchAction),
    GameSettings(GameSettingsAction),
    Mods(ModsAction),
    Fix(FixAction),
    Settings(SettingsAction),
    Developer(DeveloperAction),
    Bench(BenchAction),
    #[cfg(feature = "updater")]
    Updater(UpdaterAction),
    System(SystemAction),
}

impl Action {
    /// Whether it asks to join a server.
    pub(crate) fn joins(&self) -> bool {
        matches!(
            self,
            Self::Play(
                PlayAction::JoinServer { .. }
                    | PlayAction::JoinLocal { .. }
                    | PlayAction::JoinLan { .. }
            )
        )
    }
}

/// What an action may ask of the window itself.
pub(crate) enum Outcome {
    Value(Value),
    /// The update is in place: close so the new version runs.
    Exit,
    /// Swap the launcher's window for the update screen.
    OpenUpdateScreen,
    /// Swap the update screen back for the launcher's window.
    CloseUpdateScreen,
}

impl App {
    /// Beside a game, in a package: what the overlay may ask, and nothing else is there.
    #[cfg(not(feature = "updater"))]
    pub(crate) fn act(&mut self, action: Action) -> Result<Outcome, String> {
        self.act_beside(action)
    }

    #[cfg(feature = "updater")]
    pub(crate) fn act(&mut self, action: Action) -> Result<Outcome, String> {
        let ctx = self.ctx.clone();
        // A job writes to the install, cache and saves folders: none starts while one of their
        // drives is unplugged (an external SSD), whatever else the job checks.
        let starts_job = matches!(
            action,
            Action::Install(
                InstallAction::Install { .. }
                    | InstallAction::StartBulk { .. }
                    | InstallAction::Rollback { .. }
                    | InstallAction::InstallVersion { .. }
            ) | Action::Play(
                PlayAction::Play { .. }
                    | PlayAction::JoinServer { .. }
                    | PlayAction::JoinLocal { .. }
                    | PlayAction::JoinAddress { .. }
                    | PlayAction::PlaySinglePlayer { .. }
                    | PlayAction::ConfirmPreset { .. }
                    | PlayAction::StartWithSave { .. }
                    | PlayAction::Warm { .. }
                    | PlayAction::PrepareShaders { .. }
            ) | Action::Fix(FixAction::Fix { .. } | FixAction::ClearShaderCache { .. })
                | Action::Developer(
                    DeveloperAction::DevRun { .. } | DeveloperAction::HarnessRun { .. }
                )
        );
        if starts_job {
            if let Some(why) = self.settings.saved.offline_block() {
                return Err(why);
            }
        }
        match action {
            Action::Library(action) => self.act_library(action, ctx),
            Action::Install(action) => self.act_install(action, ctx),
            Action::Play(action) => self.act_play(action, ctx),
            Action::Saves(action) => self.act_saves(action, ctx),
            Action::Launch(action) => self.act_launch(action, ctx),
            Action::GameSettings(action) => self.act_game_settings(action, ctx),
            Action::Mods(action) => self.act_mods(action, ctx),
            Action::Fix(action) => self.act_fix(action, ctx),
            Action::Settings(action) => self.act_settings(action, ctx),
            Action::Developer(action) => self.act_developer(action, ctx),
            Action::Bench(action) => self.act_bench(action, ctx),
            Action::Updater(action) => self.act_updater(action, ctx),
            Action::System(action) => self.act_system(action, ctx),
        }
    }

    /// Deletes `project`'s folder under the workspace's `part` folder (`cache` or `previous`).
    /// Saves (`data`) and sources are never touched.
    pub(crate) fn clear_folder(&self, project: &Project, part: &str) -> Result<(), String> {
        if self.job_running().0 {
            return Err(msg_str!("Wait until the current job finishes.").into());
        }
        // The shader cache can be in a folder of its own (Settings: Shader cache folder).
        let root = if part == "cache" {
            cache_root()
        } else {
            workspace().join(part)
        };
        let dir = root.join(slug(&project.repo));
        let inside = if part == "cache" {
            crate::play::shader_cache::is_inside(&root, &dir)
        } else {
            crate::fix::storage::may_clear(&workspace(), &dir)
        };
        if !inside {
            return Err(msg_str!("That folder is outside the install folder.").into());
        }
        if !dir.exists() {
            return Ok(());
        }
        remove_tree_forcibly(&dir, &|_: String| {})
            .map_err(|error| msg!("Could not clear it: {error}"))
    }

    pub(crate) fn private_text(&self) -> Vec<String> {
        crate::fix::report::private_text(&workspace(), self.settings.saved.chosen_dirs())
    }

    pub(crate) fn project(&self, repo: &str) -> Result<Project, String> {
        self.all_projects()
            .into_iter()
            .find(|p| p.repo == repo)
            .ok_or_else(|| msg_str!("That project is no longer in the list.").to_owned())
    }

    pub(crate) fn launch_mut(&mut self, repo: &str) -> &mut ProjectLaunch {
        self.settings
            .saved
            .project_launch
            .entry(project_key(repo))
            .or_default()
    }

    /// A project's settings that hold nothing are dropped, so it follows the global ones.
    pub(crate) fn tidy_launch(&mut self, repo: &str) {
        let key = project_key(repo);
        if self
            .settings
            .saved
            .project_launch
            .get(&key)
            .is_some_and(|launch| {
                launch.args.is_none()
                    && launch.switches.is_none()
                    && launch.graphics.is_none()
                    && launch.notes.is_empty()
                    && launch.addons.is_empty()
                    && !launch.keep_game_settings
                    && !launch.prepare_shaders
                    && !launch.prepare_pipelines
                    && !launch.has_confirmed_preset()
            })
        {
            self.settings.saved.project_launch.remove(&key);
        }
    }
}

/// VIctory-NVIDIA loads its mods with LoadLibrary: there is a mods folder on Windows only.
pub(crate) const NO_MODS: &str =
    msg_str!("Mods are loaded on Windows only: this PC has no mods folder.");

/// Refuses an Apply while a job runs (the window shows the same rule).
pub(crate) fn refuse_while_job(running: bool) -> Result<(), String> {
    if running {
        Err(msg!("Wait for the current job to finish."))
    } else {
        Ok(())
    }
}

/// The project's switch text with the one advice switch set (its line replaced, or added).
/// Every other line is kept as it is.
pub(crate) fn with_advice_switch(current: &str, switch: &str) -> Result<String, String> {
    let (name, value) = switch
        .split_once('=')
        .ok_or_else(|| msg!("The advice switch is not NAME=value."))?;
    let mut pairs = std::collections::BTreeMap::new();
    pairs.insert(name.to_string(), value.to_string());
    Ok(crate::mods::addons::with_switches(current, &pairs, true))
}

#[cfg(test)]
mod advice_tests {
    use super::{refuse_while_job, with_advice_switch};

    #[test]
    fn apply_writes_only_the_one_switch() {
        let current = "VICTORY_A=0\nVICTORY_B=1";
        assert_eq!(
            with_advice_switch(current, "VICTORY_INPLACE=1").unwrap(),
            "VICTORY_A=0\nVICTORY_B=1\nVICTORY_INPLACE=1"
        );
        // A switch already set is replaced; its line moves to the end (order of switches does not matter).
        assert_eq!(
            with_advice_switch(current, "VICTORY_A=1").unwrap(),
            "VICTORY_B=1\nVICTORY_A=1"
        );
        assert_eq!(
            with_advice_switch("", "VICTORY_X=2").unwrap(),
            "VICTORY_X=2"
        );
        assert!(with_advice_switch(current, "VICTORY_A").is_err());
    }

    #[test]
    fn apply_is_refused_while_a_job_runs() {
        assert!(refuse_while_job(true).is_err());
        assert!(refuse_while_job(false).is_ok());
    }
}
