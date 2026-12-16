// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Launch presets (arguments and switches saved under a name) and each project's own launch
//! settings (ProjectLaunch).

use crate::script_preset;
use crate::settings::GraphicsSettings;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct LaunchPreset {
    pub(crate) name: String,
    pub(crate) args: String,
    pub(crate) switches: Option<String>,
    #[serde(default)]
    pub(crate) script_options: Option<script_preset::Options>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) projects: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) repo_script: Option<String>,
}

impl LaunchPreset {
    pub(crate) fn apply(&self, launch: &mut ProjectLaunch) {
        launch.args = Some(self.args.clone());
        if let Some(switches) = &self.switches {
            launch.switches = Some(switches.clone());
            launch.script_options = self.script_options;
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ProjectLaunch {
    pub(crate) args: Option<String>,
    pub(crate) switches: Option<String>,
    pub(crate) script_options: Option<script_preset::Options>,
    pub(crate) selected_preset: Option<String>,
    pub(crate) preset_choice_confirmed: bool,
    /// Records a custom script accepted by an earlier build.
    pub(crate) confirmed_repo_script: Option<String>,
    pub(crate) graphics: Option<GraphicsSettings>,
    pub(crate) notes: String,
    /// Keep the game's own F1 settings for resolution, render scale and upscaler: the
    /// launcher then does not send those settings on each start (they would overwrite F1).
    #[serde(default)]
    pub(crate) keep_game_settings: bool,
    /// A ROME VI build: prepare its shaders (its package's `prepare-shaders.ps1`) before each
    /// Play, and build their pipelines too when preparing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) prepare_shaders: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) prepare_pipelines: bool,
    /// Add-ons turned on for this project, with what turning them off puts back (addons.rs).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub(crate) addons: std::collections::BTreeMap<String, crate::mods::addons::Applied>,
}

impl ProjectLaunch {
    pub(crate) fn has_confirmed_preset(&self) -> bool {
        self.preset_choice_confirmed
            || self.selected_preset.is_some()
            || self.confirmed_repo_script.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Saved;

    #[test]
    fn project_launch_overrides_are_independent_and_can_be_empty() {
        let mut saved = Saved {
            launch_args: "--strict".into(),
            extra_env: "VICTORY_GLOBAL=1".into(),
            ..Saved::default()
        };
        saved.project_launch.insert(
            "owner/test".into(),
            ProjectLaunch {
                args: Some(String::new()),
                switches: None,
                ..ProjectLaunch::default()
            },
        );
        assert_eq!(
            saved.launch_overrides("Owner/Test"),
            (Vec::new(), "VICTORY_GLOBAL=1".into())
        );
        saved.project_launch.get_mut("owner/test").unwrap().switches =
            Some("VICTORY_LOCAL=1".into());
        assert_eq!(
            saved.launch_overrides("owner/test"),
            (Vec::new(), "\nVICTORY_LOCAL=1".into())
        );
        assert_eq!(
            saved.launch_overrides("owner/other"),
            (vec!["--strict".into()], "VICTORY_GLOBAL=1".into())
        );
        let mut graphics = saved.default_graphics();
        graphics.series_s = true;
        graphics.render_scale = 0.5;
        graphics.fix_8gb = true;
        graphics.fullscreen = true;
        saved.project_launch.get_mut("owner/test").unwrap().graphics = Some(graphics);
        assert!(saved.graphics_for("Owner/Test").fullscreen);
        assert!(!saved.graphics_for("owner/other").fullscreen);
        assert!(saved
            .launch_overrides("owner/test")
            .1
            .contains("VICTORY_TEXTURE_DROP_MIPS=2"));
        assert!(!saved
            .launch_overrides("owner/other")
            .1
            .contains("VICTORY_TEXTURE_DROP_MIPS"));
    }
}
