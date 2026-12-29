// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The game's own settings: graphics, bindings and launch options in the game's files.

use crate::api::Outcome;
use crate::app::App;
use crate::core::dirs::project_data;
use crate::core::dirs::project_state;
use crate::core::notify::Ctx;
use crate::core::text::slug;
use crate::fix::fixers::disk::game_running_from;
use crate::projects::installed::channel_package;
use crate::projects::installed::pc_settings_marker;
use crate::projects::Project;
use crate::saves;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use std::path::PathBuf;

/// The game's own settings: graphics, bindings and launch options in the game's files.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum GameSettingsAction {
    /// Turns the keyboard-as-controller keys on or off (controller_keys.rs).
    SetControllerKeys { on: bool },
    /// Turns the PS4/PS5 controller bridge on or off (pad_bridge.rs). On applies at the next
    /// Play; off takes the bridge away from every project at once.
    SetPsPads { on: bool },
    /// Gives a controller control another key; `key` None goes back to the layer's own.
    SetControllerKey { control: String, key: Option<u16> },
    /// larp's own game settings for a project (runtime/options_file.rs): every option and its value.
    RuntimeSettings { repo: String },
    /// Sets one of larp's game settings for a project; refused while its game runs.
    SetRuntimeSetting {
        repo: String,
        key: String,
        value: String,
    },
    /// "Configure for my PC": the game settings that suit this PC (pc_settings.rs), against
    /// the project's settings file and console. Nothing is changed.
    RuntimeRecommendation { repo: String },
    /// Makes every change of the recommendation, and sets the console it names.
    ApplyRuntimeRecommendation { repo: String },
    /// A channel build's launch options (launch_options.rs): the ones its package lists.
    LaunchOptions { repo: String },
    /// Sets one launch option of a channel build; it applies at the game's next start.
    SetLaunchOption {
        repo: String,
        key: String,
        value: String,
    },
    /// A channel build's mouse and keyboard controls (mnk_bindings.rs).
    Bindings { repo: String },
    /// Sets the keys of one control (none: unbound).
    SetBinding {
        repo: String,
        key: String,
        keys: Vec<String>,
    },
    /// Sets one mouse or keyboard option (a sensitivity, a switch, a mode).
    SetBindingOption {
        repo: String,
        key: String,
        value: String,
    },
    /// Writes the runtime's default controls over the build's own.
    ResetBindings { repo: String },
}

impl App {
    pub(super) fn act_game_settings(
        &mut self,
        action: GameSettingsAction,
        ctx: Ctx,
    ) -> Result<Outcome, String> {
        let value = match action {
            GameSettingsAction::SetControllerKeys { on } => {
                self.settings.saved.controller_keys_on = on;
                crate::game_settings::controller_keys::configure(
                    on,
                    &self.settings.saved.controller_key_bindings,
                );
                Value::Null
            }
            GameSettingsAction::SetPsPads { on } => {
                self.settings.saved.ps_pads_on = on;
                crate::play::pad_bridge::configure(on);
                if !on {
                    crate::play::pad_bridge::remove_placed(&crate::core::dirs::workspace(), &[]);
                }
                Value::Null
            }
            GameSettingsAction::SetControllerKey { control, key } => {
                if crate::game_settings::controller_keys::control(&control).is_none() {
                    return Err(format!("There is no controller control {control}."));
                }
                match key {
                    Some(key) => {
                        crate::game_settings::controller_keys::check_key(
                            &self.settings.saved.controller_key_bindings,
                            &control,
                            key,
                        )?;
                        self.settings
                            .saved
                            .controller_key_bindings
                            .insert(control, key);
                    }
                    None => {
                        self.settings.saved.controller_key_bindings.remove(&control);
                    }
                }
                crate::game_settings::controller_keys::configure(
                    self.settings.saved.controller_keys_on,
                    &self.settings.saved.controller_key_bindings,
                );
                Value::Null
            }
            GameSettingsAction::RuntimeSettings { repo } => json!(self.runtime_settings(&repo)?),
            GameSettingsAction::SetRuntimeSetting { repo, key, value } => {
                json!(self.set_runtime_setting(&repo, &key, &value)?)
            }
            GameSettingsAction::RuntimeRecommendation { repo } => {
                json!(self.runtime_recommendation(&repo)?)
            }
            GameSettingsAction::ApplyRuntimeRecommendation { repo } => {
                json!(self.apply_runtime_recommendation(&repo)?)
            }
            GameSettingsAction::LaunchOptions { repo } => json!(self.launch_options(&repo)?),
            GameSettingsAction::Bindings { repo } => json!(self.bindings(&repo)?),
            GameSettingsAction::SetBinding { repo, key, keys } => json!(self
                .change_bindings(&repo, |text| crate::game_settings::bindings::set_keys(
                    text, &key, &keys
                ))?),
            GameSettingsAction::SetBindingOption { repo, key, value } => json!(self
                .change_bindings(&repo, |text| crate::game_settings::bindings::set_option(
                    text, &key, &value
                ))?),
            GameSettingsAction::ResetBindings { repo } => {
                let newer = self.has_newer_bindings(&repo);
                json!(self.change_bindings(&repo, |_| Ok(
                    crate::game_settings::bindings_newer::default_text(newer)
                ))?)
            }
            GameSettingsAction::SetLaunchOption { repo, key, value } => {
                json!(self.set_launch_option(&repo, &key, &value)?)
            }
        };
        ctx.request_repaint();
        Ok(Outcome::Value(value))
    }

    /// Where larp keeps its game settings for a project: for a channel build, in its package
    /// (`<package>\preferences`, which its launch.ps1 gives the game); else in the data folder
    /// it is given (`LARP_DATA_DIR`, the active save profile), as `profile_command` gives it.
    pub(crate) fn runtime_settings_file(&self, repo: &str) -> Result<PathBuf, String> {
        let project = self.project(repo)?;
        if project.is_channel() {
            return channel_package(&project.repo)
                .map(|package| crate::runtime::options_file::package_file(&package))
                .ok_or_else(|| {
                    msg_str!("Install this build first: its game settings are in its folder.")
                        .to_owned()
                });
        }
        saves::active_data(&project_data(&project.repo))
            .map(|data| data.join(crate::runtime::options_file::FILE))
            .map_err(|error| msg!("Could not find the game's settings: {error}"))
    }

    /// The PC the recommendation goes by: as detected, with the player's own RAM and video
    /// memory where they gave them.
    pub(crate) fn pc_for_settings(&self) -> crate::game_settings::pc::Pc {
        let system = self.services.system.lock().unwrap().clone();
        crate::game_settings::pc::Pc::of(
            system.as_ref(),
            self.settings.saved.spec_ram_gb,
            self.settings.saved.spec_vram_gb,
        )
    }

    /// "Configure for my PC" for a project: what would change, and why.
    pub(crate) fn runtime_recommendation(&self, repo: &str) -> Result<RecommendationView, String> {
        let path = self.runtime_settings_file(repo)?;
        let text = std::fs::read_to_string(&path).ok();
        let rec = crate::game_settings::pc::recommend(
            &self.pc_for_settings(),
            text.as_deref().unwrap_or(""),
        );
        let series_s_now = self.settings.saved.graphics_for(repo).series_s;
        Ok(RecommendationView {
            exists: text.is_some(),
            console_change: rec.series_s.is_some_and(|s| s != series_s_now),
            series_s_now,
            rec,
        })
    }

    /// What a channel build's package says its runtime can do (package_features.rs); None for
    /// another build, one not installed, or a package made before the file.
    pub(crate) fn package_features(
        &self,
        repo: &str,
    ) -> Option<crate::game_settings::package_features::Features> {
        let project = self.project(repo).ok()?;
        if !project.is_channel() {
            return None;
        }
        crate::game_settings::package_features::read(&channel_package(&project.repo)?)
    }

    /// Whether the project's runtime applies a change of its settings file while it runs.
    pub(crate) fn settings_live(&self, repo: &str) -> bool {
        self.package_features(repo)
            .is_some_and(|features| features.settings_live)
    }

    /// Makes the recommendation's changes to the project's settings file and console.
    pub(crate) fn apply_runtime_recommendation(
        &mut self,
        repo: &str,
    ) -> Result<crate::runtime::options_file::View, String> {
        let live = self.settings_live(repo);
        let running = self.runtime_game_running(repo);
        refuse_while_playing(running, live)?;

        let path = self.runtime_settings_file(repo)?;
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(msg_str!(
                    "The game's settings appear after its first start. Play once, then change them here."
                )
                .into())
            }
            Err(error) => return Err(msg!("Could not read the game's settings: {error}")),
        };
        let rec = crate::game_settings::pc::recommend(&self.pc_for_settings(), &text);
        let changed = crate::game_settings::pc::apply(&text, &rec);
        if changed != text {
            crate::runtime::options_file::write(&path, &changed)
                .map_err(|error| msg!("Could not save the game's settings: {error}"))?;
        }
        if let Some(series_s) = rec.series_s {
            let mut graphics = self.settings.saved.graphics_for(repo);
            if graphics.series_s != series_s {
                graphics.series_s = series_s;
                self.launch_mut(repo).graphics = Some(graphics);
                self.tidy_launch(repo);
            }
        }
        let marker = pc_settings_marker(repo);
        if let Some(dir) = marker.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(marker, "");
        Ok(settings_view(&path, Some(&changed), running, live))
    }

    /// Before a channel build's Play: when its game settings file exists with every option still
    /// at `default` and the launcher has not set it up before, sets it up for this PC, as
    /// "Configure for my PC" does. The line for the job's log, when it did something.
    pub(crate) fn auto_configure(&mut self, project: &Project) -> Option<String> {
        if !project.is_channel() {
            return None;
        }
        let path = crate::runtime::options_file::package_file(&channel_package(&project.repo)?);
        if pc_settings_marker(&project.repo).exists() {
            return None;
        }
        let text = std::fs::read_to_string(path).ok()?;
        if !crate::game_settings::pc::untouched(&text) {
            return None;
        }
        Some(match self.apply_runtime_recommendation(&project.repo) {
            Ok(_) => "Set the game's settings up for this PC (Graphics, Game settings shows them)."
                .to_owned(),
            Err(error) => format!("Could not set the game's settings up for this PC: {error}"),
        })
    }

    /// Whether a project's game runs: its job plays, or a program runs from its folders.
    pub(crate) fn runtime_game_running(&self, repo: &str) -> bool {
        self.project_job(repo).is_some_and(|job| {
            let job = job.lock().unwrap();
            job.state.running && job.state.stage == "Playing"
        }) || self.game_process_running(repo)
    }

    /// Whether a program runs from a project's folders: its install and build folders, and the
    /// package of Developer mode's own build, which lives outside them. Seen by program path, so
    /// a game without a window counts too.
    pub(crate) fn game_process_running(&self, repo: &str) -> bool {
        game_running_from(&slug(repo))
            || (crate::online::channels::is_custom(repo)
                && crate::projects::installed::channel_package(repo)
                    .is_some_and(|package| crate::platform::programs_running_under(&package)))
    }

    /// larp's game settings for a project, as the Graphics tab shows them.
    pub(crate) fn runtime_settings(
        &self,
        repo: &str,
    ) -> Result<crate::runtime::options_file::View, String> {
        let path = self.runtime_settings_file(repo)?;
        let live = self.package_features(repo).is_some_and(|f| f.settings_live);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(msg!("Could not read the game's settings: {error}")),
        };
        Ok(settings_view(
            &path,
            text.as_deref(),
            self.runtime_game_running(repo),
            live,
        ))
    }

    /// Sets one of larp's game settings for a project, keeping the rest of its file as it is.
    /// Refused while the game runs, unless its runtime applies changes live: larp's own menu
    /// saves the file as it read it at start.
    pub(crate) fn set_runtime_setting(
        &self,
        repo: &str,
        key: &str,
        value: &str,
    ) -> Result<crate::runtime::options_file::View, String> {
        let live = self.settings_live(repo);
        let running = self.runtime_game_running(repo);
        refuse_while_playing(running, live)?;

        let path = self.runtime_settings_file(repo)?;
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(msg_str!(
                    "The game's settings appear after its first start. Play once, then change them here."
                )
                .into())
            }
            Err(error) => return Err(msg!("Could not read the game's settings: {error}")),
        };
        let changed =
            crate::runtime::options_file::change(&text, key, value, live).map_err(|_| {
                msg_str!("That is not a value larp offers for this setting.").to_owned()
            })?;
        crate::runtime::options_file::write(&path, &changed)
            .map_err(|error| msg!("Could not save the game's settings: {error}"))?;
        Ok(settings_view(&path, Some(&changed), running, live))
    }

    /// A channel build's launch options, as its Game settings show them: none for another build
    /// or a package that lists none (one made before `features.json`).
    pub(crate) fn launch_options(&self, repo: &str) -> Result<LaunchOptionsView, String> {
        let project = self.project(repo)?;
        let running = self.runtime_game_running(repo);
        let Some(package) = project
            .is_channel()
            .then(|| channel_package(&project.repo))
            .flatten()
        else {
            return Ok(LaunchOptionsView {
                running,
                prepare_shaders: false,
                ray_reconstruction: None,
                options: Vec::new(),
            });
        };
        let features = crate::game_settings::package_features::read(&package);
        let text =
            std::fs::read_to_string(crate::play::options::path(&package)).unwrap_or_default();
        let started = running
            .then(|| {
                std::fs::read_to_string(crate::play::options::started_file(&project_state(
                    &project.repo,
                )))
                .ok()
            })
            .flatten();
        // DLSS Ray Reconstruction, an optional runtime laid with the build: whether its files
        // are there, for the Upscaling row's line.
        let ray_reconstruction =
            crate::play::channel::channel_runtimes(&package).and_then(|(bin, manifest)| {
                let files: Vec<_> = manifest
                    .runtimes
                    .iter()
                    .filter(|r| r.name == "DLSSRR")
                    .collect();
                (!files.is_empty()).then(|| files.iter().all(|r| bin.join(&r.path).is_file()))
            });
        Ok(LaunchOptionsView {
            running,
            prepare_shaders: features.as_ref().is_some_and(|f| f.prepare_shaders),
            ray_reconstruction,
            options: crate::play::options::view(&text, features.as_ref(), started.as_deref()),
        })
    }

    /// Sets one launch option of a channel build (its package's `options.ini`), keeping the
    /// rest of the file as it is. Allowed while the game runs: the file is read at each start.
    pub(crate) fn set_launch_option(
        &self,
        repo: &str,
        key: &str,
        value: &str,
    ) -> Result<LaunchOptionsView, String> {
        let project = self.project(repo)?;
        let package = project
            .is_channel()
            .then(|| channel_package(&project.repo))
            .flatten()
            .ok_or_else(|| {
                msg_str!("Install this build first: its launch options are in its folder.")
                    .to_owned()
            })?;
        let features = crate::game_settings::package_features::read(&package);
        let path = crate::play::options::path(&package);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(msg!("Could not read the build's launch options: {error}")),
        };
        let changed = crate::play::options::change(&text, features.as_ref(), key, value).map_err(
            |refused| match refused {
                crate::play::options::Refused::NotOffered => {
                    msg_str!("This build does not take that option.").to_owned()
                }
                crate::play::options::Refused::UnknownValue => {
                    msg_str!("That is not a value this build takes for this option.").to_owned()
                }
            },
        )?;
        if changed != text {
            crate::runtime::options_file::write(&path, &changed)
                .map_err(|error| msg!("Could not save the build's launch options: {error}"))?;
        }
        self.launch_options(repo)
    }

    /// A channel build's package and its controls file, or why it has none.
    pub(crate) fn bindings_file(&self, repo: &str) -> Result<(PathBuf, bool, bool), String> {
        let project = self.project(repo)?;
        let package = project
            .is_channel()
            .then(|| channel_package(&project.repo))
            .flatten()
            .ok_or_else(|| {
                msg_str!("Install this build first: its controls are in its folder.").to_owned()
            })?;
        let live =
            crate::game_settings::package_features::read(&package).is_some_and(|f| f.bindings_live);
        Ok((
            crate::game_settings::bindings::path(&package),
            self.runtime_game_running(repo),
            live,
        ))
    }

    /// Whether the build's runtime reads the newer mouse and keyboard controls too
    /// (bindings_newer.rs), as its settings file tells.
    fn has_newer_bindings(&self, repo: &str) -> bool {
        self.runtime_settings_file(repo)
            .ok()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .is_some_and(|text| crate::game_settings::bindings_newer::is_newer(&text))
    }

    /// A channel build's mouse and keyboard controls, as its Game settings show them.
    pub(crate) fn bindings(
        &self,
        repo: &str,
    ) -> Result<crate::game_settings::bindings_view::View, String> {
        let (path, running, live) = self.bindings_file(repo)?;
        let text = std::fs::read_to_string(&path).ok();
        Ok(crate::game_settings::bindings_view::view(
            text.as_deref(),
            running,
            live,
            self.has_newer_bindings(repo),
        ))
    }

    /// Changes a channel build's controls file (the runtime's defaults when it has none yet),
    /// keeping every line the change does not touch. Refused while a runtime that does not
    /// apply changes runs: it would save its own keys over them.
    pub(crate) fn change_bindings(
        &self,
        repo: &str,
        change: impl FnOnce(&str) -> Result<String, crate::game_settings::bindings::Refused>,
    ) -> Result<crate::game_settings::bindings_view::View, String> {
        let (path, running, live) = self.bindings_file(repo)?;
        if running && !live {
            return Err(msg_str!(
                "Close the game first: it reads its controls when it starts, and may save its own over this change."
            )
            .to_owned());
        }
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(msg!("Could not read the build's controls: {error}")),
        };
        let newer = self.has_newer_bindings(repo);
        let defaults = crate::game_settings::bindings_newer::default_text(newer);
        let changed =
            change(text.as_deref().unwrap_or(&defaults)).map_err(|refused| match refused {
                crate::game_settings::bindings::Refused::UnknownName => {
                    msg_str!("This build's game has no such control.").to_owned()
                }
                crate::game_settings::bindings::Refused::UnknownValue => {
                    msg_str!("The game cannot read that key or value.").to_owned()
                }
            })?;
        if text.as_deref() != Some(changed.as_str()) {
            crate::runtime::options_file::write(&path, &changed)
                .map_err(|error| msg!("Could not save the build's controls: {error}"))?;
        }
        Ok(crate::game_settings::bindings_view::view(
            Some(&changed),
            running,
            live,
            newer,
        ))
    }
}

/// A channel build's launch options as the window shows them (launch_options.rs).
#[derive(Serialize)]
pub(crate) struct LaunchOptionsView {
    /// Whether the build's game runs: a change waits for its next start.
    running: bool,
    /// Whether its package prepares its shaders ahead (the Shaders sub-section).
    prepare_shaders: bool,
    /// Whether DLSS Ray Reconstruction, an optional runtime, is installed; None where the
    /// package does not list it.
    ray_reconstruction: Option<bool>,
    options: Vec<crate::play::options::OptionView>,
}

/// "Configure for my PC" as the window shows it.
#[derive(Serialize)]
pub(crate) struct RecommendationView {
    /// Whether the settings file exists yet (the game writes it at its first start).
    exists: bool,
    /// The console the project starts as now, and whether the recommendation changes it.
    series_s_now: bool,
    console_change: bool,
    #[serde(flatten)]
    rec: crate::game_settings::pc::Recommendation,
}

/// The settings view of a project's file, with what its running game says it runs with when
/// the runtime applies changes live and wrote its status (runtime/options_file.rs `Status`).
pub(crate) fn settings_view(
    path: &Path,
    text: Option<&str>,
    running: bool,
    live: bool,
) -> crate::runtime::options_file::View {
    let view = crate::runtime::options_file::view(text, running, live);
    match (running && live)
        .then(|| crate::runtime::options_file::read_status(path))
        .flatten()
    {
        Some(status) => view.with_status(&status),
        None => view,
    }
}

/// A change of a project's game settings while its game runs: refused unless its runtime
/// applies changes live, since another runtime keeps the settings it started with and saves
/// them over the change.
pub(crate) fn refuse_while_playing(running: bool, live: bool) -> Result<(), String> {
    if running && !live {
        return Err(msg_str!(
            "Close the game first: its own menu saves the settings it started with, which would undo this change."
        )
        .into());
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn an_old_package_refuses_changes_while_playing_and_a_live_one_shows_its_status() {
    assert!(refuse_while_playing(true, false).is_err());
    assert!(refuse_while_playing(true, true).is_ok());
    assert!(refuse_while_playing(false, false).is_ok());
    let dir = std::env::temp_dir().join(format!("vil-settings-view-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("settings.ini");
    let text = "[picture]\r\n; HDR10. Output.\r\n; Values: default, off, on. Takes effect at the next start (once).\r\nhdr = on\r\n";
    std::fs::write(&path, text).unwrap();
    std::fs::write(
        crate::runtime::options_file::status_file(&path),
        r#"{"pid": 1, "options": {"hdr": {"running": "off", "when": "start"}}}"#,
    )
    .unwrap();
    let live = settings_view(&path, Some(text), true, true);
    assert!(live.status);
    assert_eq!(live.options[0].running.as_deref(), Some("off"));
    // Not live, or not running: the status file is not the game's now.
    assert!(!settings_view(&path, Some(text), true, false).status);
    assert!(!settings_view(&path, Some(text), false, true).status);
    std::fs::remove_dir_all(&dir).unwrap();
}
