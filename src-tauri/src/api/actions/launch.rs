// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A build's launch settings: switches, arguments, presets and advice.

use crate::api::actions::refuse_while_job;
use crate::api::actions::with_advice_switch;
use crate::api::Outcome;
use crate::app::App;
use crate::core::dirs::repo_dir;
use crate::core::dirs::target_dir;
use crate::core::dirs::workspace;
use crate::core::i18n::localize;
use crate::core::notify::Ctx;
use crate::core::text::project_key;
use crate::play::presets::{self};
use crate::settings::GraphicsSettings;
use crate::settings::LaunchPreset;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

/// A build's launch settings: switches, arguments, presets and advice.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum LaunchAction {
    SetDefaultGraphics {
        graphics: GraphicsSettings,
    },
    SetProjectGraphics {
        repo: String,
        graphics: Option<GraphicsSettings>,
    },
    /// Keeps the game's own F1 settings for resolution, render scale and upscaler (see launcher.rs).
    SetProjectKeepGameSettings {
        repo: String,
        value: bool,
    },
    SetProjectArgs {
        repo: String,
        value: Option<String>,
    },
    SetProjectSwitches {
        repo: String,
        value: Option<String>,
    },
    /// The player pressed Apply on a piece of advice: sets its one switch on the project.
    ApplyAdvice {
        repo: String,
        id: String,
    },
    /// The add-ons the player can turn on for a project, with whether each is on and
    /// whether its patches were made for this project.
    Addons {
        repo: String,
    },
    /// Turns an add-on on or off for a project. Turning on needs `confirmed`.
    AddonSet {
        repo: String,
        id: String,
        on: bool,
        #[serde(default)]
        confirmed: bool,
    },
    SetScriptOption {
        repo: String,
        option: String,
        enabled: bool,
    },
    SavePreset {
        repo: String,
        name: String,
        include_switches: bool,
    },
    ApplyPreset {
        repo: String,
        name: Option<String>,
    },
    DeletePreset {
        repo: String,
        name: String,
    },
    ImportPresetFile {
        repo: String,
        path: String,
    },
    ImportPresetText {
        repo: String,
        text: String,
    },
    ExportPreset {
        name: String,
        path: String,
    },
    PresetText {
        name: String,
    },
    DetectedPreset {
        repo: String,
    },
    /// The build's own list of launch switches and those suggested for this PC
    /// (switch_guide.rs), or null when the build has none.
    SwitchGuide {
        repo: String,
    },
}

impl App {
    pub(super) fn act_launch(&mut self, action: LaunchAction, ctx: Ctx) -> Result<Outcome, String> {
        let value = match action {
            LaunchAction::SetDefaultGraphics { graphics } => {
                self.settings.saved.set_default_graphics(graphics);
                Value::Null
            }
            LaunchAction::SetProjectGraphics { repo, graphics } => {
                self.launch_mut(&repo).graphics = graphics;
                self.tidy_launch(&repo);
                Value::Null
            }
            LaunchAction::SetProjectKeepGameSettings { repo, value } => {
                self.launch_mut(&repo).keep_game_settings = value;
                self.tidy_launch(&repo);
                Value::Null
            }
            LaunchAction::SetProjectArgs { repo, value } => {
                self.launch_mut(&repo).args = value;
                self.tidy_launch(&repo);
                Value::Null
            }
            LaunchAction::ApplyAdvice { repo, id } => {
                self.apply_advice(&repo, &id)?;
                Value::Null
            }
            LaunchAction::SetProjectSwitches { repo, value } => {
                let launch = self.launch_mut(&repo);
                if value.is_none() {
                    launch.script_options = None;
                }
                launch.switches = value;
                self.tidy_launch(&repo);
                Value::Null
            }
            LaunchAction::Addons { repo } => json!(self.addons_for(&repo)?),
            LaunchAction::AddonSet {
                repo,
                id,
                on,
                confirmed,
            } => {
                self.set_addon(&repo, &id, on, confirmed)?;
                Value::Null
            }
            LaunchAction::SetScriptOption {
                repo,
                option,
                enabled,
            } => {
                use crate::play::script_preset::{set_enabled, HOOKS, PROBE_RAYS, RAY_TRACING};
                let global = self.settings.saved.extra_env.clone();
                let launch = self.launch_mut(&repo);
                let options = launch.script_options.unwrap_or_default();
                let mut switches = launch.switches.clone().unwrap_or(global);
                match option.as_str() {
                    "ray_tracing" => {
                        set_enabled(&mut switches, RAY_TRACING, enabled);
                        if enabled && options.probe_rays {
                            set_enabled(&mut switches, PROBE_RAYS, false);
                        }
                    }
                    "probe_rays" => set_enabled(&mut switches, PROBE_RAYS, enabled),
                    "hooks" => set_enabled(&mut switches, HOOKS, enabled),
                    _ => return Err(msg!("Unknown switch {option}.")),
                }
                launch.switches = Some(switches);
                Value::Null
            }
            LaunchAction::SavePreset {
                repo,
                name,
                include_switches,
            } => {
                let project = self.project(&repo)?;
                let standalone = project.runs_standalone();
                let key = project_key(&repo);
                let (global_args, global_switches) = (
                    self.settings.saved.launch_args.clone(),
                    self.settings.saved.extra_env.clone(),
                );
                let launch = self.settings.saved.project_launch.get(&key);
                let inherited_args = if standalone {
                    String::new()
                } else {
                    global_args
                };
                let include_switches = include_switches && !standalone;
                let preset = LaunchPreset {
                    name: name.trim().to_owned(),
                    args: launch
                        .and_then(|l| l.args.clone())
                        .unwrap_or(inherited_args),
                    switches: include_switches.then(|| {
                        launch
                            .and_then(|l| l.switches.clone())
                            .unwrap_or(global_switches)
                    }),
                    script_options: if include_switches {
                        launch.and_then(|l| l.script_options)
                    } else {
                        None
                    },
                    projects: vec![key],
                    repo_script: None,
                };
                let index = presets::store(&mut self.settings.saved.launch_presets, preset)?;
                json!(self.settings.saved.launch_presets[index].name)
            }
            LaunchAction::ApplyPreset { repo, name } => {
                let project = self.project(&repo)?;
                let preset = match name {
                    Some(name) => self
                        .settings
                        .saved
                        .launch_presets
                        .iter()
                        .find(|x| x.name == name)
                        .cloned(),
                    None => presets::detected_preset(&project),
                }
                .ok_or(msg_str!("That preset is gone."))?;
                let key = project_key(&repo);
                let launch = self
                    .settings
                    .saved
                    .project_launch
                    .entry(key.clone())
                    .or_default();
                let applied = presets::apply_to_profile(
                    &mut self.settings.saved.launch_presets,
                    launch,
                    &key,
                    preset,
                )?;
                json!(applied)
            }
            LaunchAction::DeletePreset { repo, name } => {
                self.settings
                    .saved
                    .launch_presets
                    .retain(|preset| preset.name != name);
                if let Some(launch) = self
                    .settings
                    .saved
                    .project_launch
                    .get_mut(&project_key(&repo))
                {
                    if launch.selected_preset.as_deref() == Some(&name) {
                        launch.selected_preset = None;
                    }
                }
                Value::Null
            }
            LaunchAction::ImportPresetFile { repo, path } => {
                let imported = presets::import_file(Path::new(&path));
                json!(self.accept_import(&repo, imported)?)
            }
            LaunchAction::ImportPresetText { repo, text } => {
                let imported = presets::decode(&text);
                json!(self.accept_import(&repo, imported)?)
            }
            LaunchAction::ExportPreset { name, path } => {
                let preset = self
                    .settings
                    .saved
                    .launch_presets
                    .iter()
                    .find(|p| p.name == name)
                    .ok_or(msg_str!("That preset is gone."))?;
                let json = presets::encode(preset)?;
                std::fs::write(&path, json)
                    .map_err(|error| msg!("Could not export the preset: {error}"))?;
                Value::Null
            }
            LaunchAction::PresetText { name } => {
                let preset = self
                    .settings
                    .saved
                    .launch_presets
                    .iter()
                    .find(|p| p.name == name)
                    .ok_or(msg_str!("That preset is gone."))?;
                json!(presets::encode(preset)?)
            }
            LaunchAction::DetectedPreset { repo } => {
                let project = self.project(&repo)?;
                let key = project_key(&repo);
                let detected = (!project.runs_standalone())
                    .then(|| presets::detected_preset(&project))
                    .flatten()
                    .filter(|candidate| {
                        !self.settings.saved.launch_presets.iter().any(|saved| {
                            saved.repo_script == candidate.repo_script
                                && saved.projects.contains(&key)
                        })
                    });
                json!(detected.map(|d| d.name))
            }
            LaunchAction::SwitchGuide { repo } => {
                let project = self.project(&repo)?;
                let vram_gb = self.settings.saved.spec_vram_gb.or_else(|| {
                    self.services
                        .system
                        .lock()
                        .unwrap()
                        .as_ref()
                        .and_then(|system| crate::integrations::system::main_gpu(&system.gpus))
                        .and_then(|gpu| gpu.vram_gb)
                });
                let roots = [repo_dir(&project.repo), target_dir(&project.repo)];
                json!(crate::play::switch_guide::for_build(&roots, vram_gb))
            }
        };
        ctx.request_repaint();
        Ok(Outcome::Value(value))
    }

    /// The add-ons for a project, as the Launch tab lists them. The shipped add-ons' texts
    /// are translated; a player's own manifest shows as its author wrote it.
    pub(crate) fn addons_for(&self, repo: &str) -> Result<Vec<AddonView>, String> {
        let project = self.project(repo)?;
        let dir = repo_dir(&project.repo);
        let launch = self.settings.saved.project_launch.get(&project_key(repo));
        let (catalog, _) = crate::mods::addons::catalog(&workspace().join("add-ons"));
        Ok(catalog
            .into_iter()
            .map(|addon| AddonView {
                on: launch.is_some_and(|launch| launch.addons.contains_key(&addon.id)),
                fits: crate::mods::addons::fits(&dir, &addon),
                name: localize(&addon.name),
                summary: localize(&addon.summary),
                warning: localize(&addon.warning),
                source: addon.source.repo.clone(),
                source_url: crate::mods::addons::source_page(&addon, None),
                guide_url: addon
                    .guide
                    .as_deref()
                    .and_then(|guide| crate::mods::addons::source_page(&addon, Some(guide))),
                base: addon
                    .patches
                    .as_ref()
                    .and_then(|project| project.base.clone()),
                switches: addon
                    .switches
                    .iter()
                    .map(|(key, value)| format!("{key}={value}"))
                    .collect(),
                id: addon.id,
            })
            .collect())
    }

    /// Turns an add-on on or off for a project (addons.rs). Turning on runs the add-on's
    /// patches on the project's code, so it needs the player's confirmation.
    pub(crate) fn set_addon(
        &mut self,
        repo: &str,
        id: &str,
        on: bool,
        confirmed: bool,
    ) -> Result<(), String> {
        if self.job_running().0 {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        let project = self.project(repo)?;
        let dir = repo_dir(&project.repo);
        let key = project_key(repo);
        let turned_on = self
            .settings
            .saved
            .project_launch
            .get(&key)
            .is_some_and(|launch| launch.addons.contains_key(id));
        if on {
            if turned_on {
                return Ok(());
            }
            let (catalog, _) = crate::mods::addons::catalog(&workspace().join("add-ons"));
            let addon = catalog
                .into_iter()
                .find(|a| a.id == id)
                .ok_or_else(|| msg!("There is no add-on {id}."))?;
            if !confirmed {
                let warning = &addon.warning;
                return Err(msg!("{warning} Confirm to turn it on."));
            }
            if !dir.join(".git").is_dir() {
                return Err(msg_str!("Install the project first.").into());
            }
            let source = crate::mods::addons::fetch_source(
                &addon,
                &workspace().join("add-on-sources").join(id),
            )?;
            let mut applied = crate::mods::addons::apply(&dir, &addon, &source)?;
            // Remember what the player had, so turning the add-on off gives it back.
            let switches = self.effective_switches(repo);
            let args = self.effective_args(repo);
            let words: Vec<&str> = args.split_whitespace().collect();
            applied.added_args = addon
                .args
                .iter()
                .filter(|arg| !words.contains(&arg.as_str()))
                .cloned()
                .collect();
            applied.prior = addon
                .switches
                .keys()
                .map(|key| {
                    (
                        key.clone(),
                        crate::mods::addons::switch_value(&switches, key),
                    )
                })
                .collect();
            let new_switches = crate::mods::addons::with_switches(&switches, &addon.switches, true);
            let new_args = crate::mods::addons::with_args(&args, &applied.added_args, true);
            let launch = self.launch_mut(repo);
            launch.switches = Some(new_switches);
            if !applied.added_args.is_empty() {
                launch.args = Some(new_args);
            }
            launch.addons.insert(id.to_string(), applied);
        } else {
            if !turned_on {
                return Ok(());
            }
            let applied = self
                .launch_mut(repo)
                .addons
                .get(id)
                .cloned()
                .unwrap_or_default();
            crate::mods::addons::remove(&dir, &applied)?;
            let switches = self.effective_switches(repo);
            let args = self.effective_args(repo);
            let new_switches = crate::mods::addons::restore_switches(&switches, &applied.prior);
            let new_args = crate::mods::addons::with_args(&args, &applied.added_args, false);
            let launch = self.launch_mut(repo);
            launch.switches = Some(new_switches);
            if !applied.added_args.is_empty() {
                launch.args = Some(new_args);
            }
            launch.addons.remove(id);
            self.tidy_launch(repo);
        }
        Ok(())
    }

    /// What the launcher knows about this PC, for advice (unknown when it has not looked yet).
    pub(crate) fn hardware(&self) -> crate::fix::known_problems::Hardware {
        self.services
            .system
            .lock()
            .unwrap()
            .as_ref()
            .map(|system| crate::fix::known_problems::Hardware::from_system(system, cfg!(windows)))
            .unwrap_or_default()
    }

    /// Sets one advice switch on the project. Only that switch changes; the advice must still
    /// apply to this PC and the project, and no job may be running.
    pub(crate) fn apply_advice(&mut self, repo: &str, id: &str) -> Result<(), String> {
        refuse_while_job(self.job_running().0)?;
        self.project(repo)?;
        let manifest = crate::fix::known_problems::shipped()?;
        let effective = self.effective_switches(repo);
        let entry =
            crate::fix::known_problems::advice_for(&manifest, repo, &self.hardware(), &effective)
                .into_iter()
                .find(|entry| entry.id == id)
                .ok_or_else(|| msg!("That setting does not apply to this PC any more."))?;
        let Some(advice) = &entry.advice else {
            return Err(msg!("That setting does not apply to this PC any more."));
        };
        let text = with_advice_switch(&effective, &advice.switch)?;
        self.launch_mut(repo).switches = Some(text);
        Ok(())
    }

    /// The switches a project launches with: its own, else the shared ones.
    pub(crate) fn effective_switches(&self, repo: &str) -> String {
        self.settings
            .saved
            .project_launch
            .get(&project_key(repo))
            .and_then(|launch| launch.switches.clone())
            .unwrap_or_else(|| self.settings.saved.extra_env.clone())
    }

    /// The launch arguments a project uses: its own, else the shared ones.
    pub(crate) fn effective_args(&self, repo: &str) -> String {
        self.settings
            .saved
            .project_launch
            .get(&project_key(repo))
            .and_then(|launch| launch.args.clone())
            .unwrap_or_else(|| self.settings.saved.launch_args.clone())
    }

    pub(crate) fn accept_import(
        &mut self,
        repo: &str,
        imported: Result<LaunchPreset, String>,
    ) -> Result<String, String> {
        let mut preset = imported?;
        preset.projects = vec![project_key(repo)];
        preset.repo_script = None;
        let index = presets::store(&mut self.settings.saved.launch_presets, preset)?;
        Ok(self.settings.saved.launch_presets[index].name.clone())
    }
}

/// One add-on for the Launch tab (`addons`).
#[derive(Serialize)]
pub(crate) struct AddonView {
    id: String,
    name: String,
    summary: String,
    /// What turning it on changes, shown before the player confirms.
    warning: String,
    /// The source's clone address, and its page at the pinned commit (GitHub only).
    source: String,
    source_url: Option<String>,
    /// The porting guide at the pinned commit, for a project the patches don't fit.
    guide_url: Option<String>,
    /// The commit the patches were cut against.
    base: Option<String>,
    /// The switches it sets, as `NAME=value` lines.
    switches: Vec<String>,
    on: bool,
    /// Whether the project's history has `base`; null when that can't be told.
    fits: Option<bool>,
}
