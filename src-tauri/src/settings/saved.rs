// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The player's settings as saved in settings.json (Saved): every group of them in one struct,
//! its keys unchanged, and the folders it names that are on a drive that is not connected.

use crate::core::text::project_key;
use crate::core::text::split_args;
use crate::platform::drive_connected;
use crate::projects::Project;
use crate::settings::GraphicsSettings;
use crate::settings::LaunchPreset;
use crate::settings::MemorySaver;
use crate::settings::OutputResolution;
use crate::settings::ProjectLaunch;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// What is kept between runs.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Saved {
    pub(crate) game_dir: String,
    /// Optional HTTP proxy for network access, applied when the launcher starts.
    pub(crate) proxy_url: String,
    /// "8 GB graphics card fix": smaller textures and a grey stand-in for missing ones.
    pub(crate) fix_8gb: bool,
    /// "Brighter shadows": a constant ambient light where ray tracing does not run.
    pub(crate) bright_shadows: bool,
    /// Whether the defaults above were set once.
    pub(crate) defaults_set: bool,
    /// The FSR upscaler DLL the player chose (Settings › Graphics), for the title's FidelityFX path.
    pub(crate) fsr_dll: Option<String>,
    /// Windows builds on a Mac: the compatibility runner and MetalFX (runner.rs).
    pub(crate) mac_runner: crate::play::runner::Choice,
    /// Play in borderless fullscreen (off: a normal window). Off by default.
    pub(crate) fullscreen: bool,
    /// Default output resolution for projects without their own graphics settings.
    pub(crate) output: OutputResolution,
    /// Default memory saver for projects without their own graphics settings.
    pub(crate) memory: MemorySaver,
    /// Default launch-profile options (launch_profile.rs) for projects without their own.
    pub(crate) runtime: crate::play::profile::Options,
    /// Where projects are downloaded and built (empty: the default folder).
    pub(crate) install_dir: String,
    /// Where the shader and pipeline caches go, one folder per build (empty: `<install folder>\cache`).
    pub(crate) cache_dir: String,
    /// One saves folder every build plays from (empty: each build its own, `<install folder>\data\<build>`).
    pub(crate) saves_dir: String,
    /// Updates put off with "Later": (repo, the new version's commit).
    pub(crate) later: Vec<(String, String)>,
    /// The branch a git project is built from when the player chose one (repo, branch).
    /// Without one, the project's own branch from the feed is used.
    pub(crate) branches: Vec<(String, String)>,
    pub(crate) selected: Option<String>,
    /// Favourite projects, by `project_key`: a group at the top of the sidebar.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) favorites: Vec<String>,
    pub(crate) custom: Vec<Project>,
    /// Installed projects as the list last had them, kept after VIPortLive drops or takes them down.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) kept: Vec<Project>,
    pub(crate) series_s: bool,
    pub(crate) render_scale: f32,
    pub(crate) extra_env: String,
    pub(crate) gpu_filter: usize,
    /// Show the projects VIPortLive took down. Off: hidden; on: listed, and they open VIPortLive's page.
    pub(crate) show_nuked: bool,
    /// The list's order: catalog, name, reported FPS, stars, recent commits, personal FPS.
    pub(crate) list_sort: usize,
    /// Which projects to list: 0 all, 1 tracked, 2 watchlist.
    pub(crate) list_tier: usize,
    /// The player's PC, where it differs from what the launcher found (advanced "By PC spec"): GB.
    pub(crate) spec_ram_gb: Option<f64>,
    pub(crate) spec_vram_gb: Option<f64>,
    /// Translate the shaders into the cache (`victory translate --cache`) before each Play.
    pub(crate) warm_before_play: bool,
    /// When the launcher opens, play the game played last (or the only one installed), after
    /// a countdown the player can cancel (#313). Off by default.
    pub(crate) play_on_open: bool,
    /// The in-game bar over the game while it plays (ingame_bar.rs). Off by default.
    pub(crate) ingame_bar: bool,
    /// The keys that close the game from inside it (quit_hotkey.rs): Alt+F4 by default, or off.
    pub(crate) quit_hotkey: crate::play::quit_hotkey::Setting,
    /// With the warm-up, also build the GPU pipelines (`--pipelines`; can take hours).
    pub(crate) warm_pipelines: bool,
    /// Extra arguments for `victory run`; the game's own go after `--`.
    pub(crate) launch_args: String,
    pub(crate) project_launch: std::collections::BTreeMap<String, ProjectLaunch>,
    pub(crate) launch_presets: Vec<LaunchPreset>,
    pub(crate) play_stats: crate::bench::play_stats::History,
    pub(crate) include_exact_60_fps: bool,
    /// Each measured session of a channel build goes to the ROME VI portal's benchmark when it
    /// ends (bench.rs). None: never chosen, which is on unless the player had asked never to be
    /// asked about sharing (`never_ask_share`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) share_sessions: Option<bool>,
    /// The version of the legal notice the player agreed to (0: not yet).
    pub(crate) notice_accepted: u32,
    /// Skip the warning shown before an update replaces a build (off: it is shown).
    pub(crate) skip_update_warning: bool,
    pub(crate) save_protection: bool,
    /// Let AI agents read logs and, when the player confirms each step, apply patches. Off by default.
    pub(crate) agent_access: bool,
    /// Developer mode (Settings › Developer): the tools for people who build, test and debug
    /// projects. Off by default; turning it off turns agent access off too.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) developer_mode: bool,
    /// Developer mode: each job's log is also kept in `logs/history/<slug>/` (the newest
    /// [`crate::job::log::HISTORY_KEEP`]), not only overwritten in `logs/<slug>.log`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) keep_log_history: bool,
    /// Developer mode: Cargo's verbose output in builds, and full Rust backtraces in builds and at Play.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) verbose_builds: bool,
    /// Developer mode: a project with a `diag` profile and a `diagnostics` feature (VIctory-NVIDIA
    /// and its forks) is built with them: `--profile diag --features diagnostics`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) diagnostics_builds: bool,
    /// Developer mode: "Switch servers in place": a switch to another server keeps the game
    /// running when the game says it can, instead of restarting it. Off by default.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) switch_in_place: bool,
    /// Developer mode: the agent runner in Settings › Developer (agent_runner.rs). Off by default.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) agent_runner_on: bool,
    /// The agent the runner starts ("claude", "codex", "gemini"); none: the first one installed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) agent_runner_agent: Option<String>,
    /// The agent runner approves every changing step itself, without asking ("agent-auto-approve"
    /// warning, each time it is turned on). Off by default; off again with agent access or
    /// Developer mode.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) agent_runner_auto_approve: bool,
    /// Developer mode's test harness (harness.rs): runs from the window, the CLI and agents. Off
    /// by default; the CLI and the agent tools refuse while it is off.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) harness_on: bool,
    /// Discord does not show what the player is doing (discord.rs): its setting turned off. On
    /// by default, so the saved value is the "off" (`discord_presence`, off by default, was never
    /// shown before ROME VI had an application, and is no longer read).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) discord_off: bool,
    /// While Discord shows what the player is doing, it leaves out the server played on, and
    /// friends cannot join it (Settings › Privacy). On by default, so the saved value is the "off".
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) discord_server_off: bool,
    /// The version of the notice on what ROME VI records while playing on servers the player
    /// accepted (0: not yet, so no server is joined and the game records nothing). Settings of
    /// launchers that had a switch for it start at 0 too, whatever the switch said.
    #[serde(skip_serializing_if = "never_accepted")]
    pub(crate) telemetry_notice_accepted: u32,
    /// Settings › Voice: how the player talks and hears on servers with voice (voice.rs).
    pub(crate) voice: crate::settings::voice::VoiceSettings,
    /// What opens the overlay in the game (overlay.rs): Home by default.
    pub(crate) overlay: crate::settings::overlay::OverlaySettings,
    /// The player turned strict handle checks off for the sandbox that draws server pages
    /// (Settings › Shaders and launch): the game starts with `ROMEVI_PAGES_STRICT_HANDLES=0`, for
    /// graphics drivers that crash the page host with them. On by default, so the saved value is
    /// the "off".
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) pages_strict_handles_off: bool,
    /// A server's streamed assets before Play (Settings › Online): `always`, `never`, or empty:
    /// up to [`Saved::asset_limit_mb`] a server (online/assets.rs).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) server_assets: String,
    /// The most a server's streamed assets may weigh before Play, in MB; 0: the default.
    #[serde(skip_serializing_if = "is_zero")]
    pub(crate) server_assets_limit_mb: u64,
    /// The most the streamed assets' cache keeps, in GB; 0: the default.
    #[serde(skip_serializing_if = "is_zero")]
    pub(crate) asset_cache_gb: u64,
    /// No question when a session ends whether to share it (sharing stays a click). Off by default.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) never_ask_share: bool,
    /// Keyboard keys drive the game's controller controls (controller_keys.rs). Off by default.
    pub(crate) controller_keys_on: bool,
    /// The key the player chose for a controller control, by control id; absent: the layer's own.
    pub(crate) controller_key_bindings: std::collections::BTreeMap<String, u16>,
    /// PS4 and PS5 pads play as Xbox pads through the launcher's XInput bridge (pad_bridge.rs).
    /// Off by default.
    pub(crate) ps_pads_on: bool,
    /// The Vice Mods VI profile ("preset") each build plays with, by project key; a build not
    /// here plays clean. Only the choice: the presets and their mods are Vice Mods VI's own.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub(crate) vicemods_presets: std::collections::BTreeMap<String, String>,
    /// Programs found on this PC (Add a build › Find builds on this PC) that a listed project
    /// plays where they are, by project key: its `local_exe`. Never deleted by the launcher.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub(crate) found_programs: std::collections::BTreeMap<String, String>,
    /// Developer mode's own build (online::channels::CUSTOM): the game client package folder it
    /// plays from. Listed only in Developer mode; the folder is never changed by the launcher.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) custom_build: Option<String>,
    /// Ids of the responsibility warnings the player accepted ("import-repo", "agent-access", "agent-patch").
    pub(crate) acknowledged: Vec<String>,
    /// Projects (repo) the player said they trust before their first install: the launcher
    /// builds and runs their code, and does not vouch for it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) trusted: Vec<String>,
    /// The window's language as a tag ("en", "fa", "zh-TW", "zh-CN"); none: the system's.
    pub(crate) language: Option<String>,
}

/// For settings saved only when not their default (0).
fn is_zero(value: &u64) -> bool {
    *value == 0
}

/// The default most a server's streamed assets may weigh before Play, in MB.
pub(crate) const ASSET_LIMIT_MB: u64 = 1024;
/// The default most the streamed assets' cache keeps, in GB.
pub(crate) const ASSET_CACHE_GB: u64 = 20;

impl Saved {
    /// What the player allows of a server's streamed assets.
    pub(crate) fn asset_choice(&self) -> crate::online::assets::Choice {
        use crate::online::assets::Choice;
        match self.server_assets.as_str() {
            "always" => Choice::Always,
            "never" => Choice::Never,
            _ => Choice::UpTo(self.asset_limit_mb()),
        }
    }

    /// The most a server's streamed assets may weigh before Play, in MB.
    pub(crate) fn asset_limit_mb(&self) -> u64 {
        if self.server_assets_limit_mb == 0 {
            ASSET_LIMIT_MB
        } else {
            self.server_assets_limit_mb
        }
    }

    /// The most the streamed assets' cache keeps, in GB.
    pub(crate) fn asset_cache_gb(&self) -> u64 {
        if self.asset_cache_gb == 0 {
            ASSET_CACHE_GB
        } else {
            self.asset_cache_gb
        }
    }

    /// Settings saved while ROME VI still published the Alpha and Beta channels: what named one
    /// names Release now (the selection, favourites, a build's launch options and Vice Mods VI
    /// profile, when Release has none of its own), and what only made sense for that channel
    /// (an update put off, a branch, trust, a kept install, a program found on this PC) is
    /// dropped. The retired channel's files on disk are left as they are.
    pub(crate) fn retire_old_channels(&mut self) {
        use crate::online::channels::{current_repo, is_retired};
        if let Some(selected) = self.selected.as_mut() {
            *selected = current_repo(selected);
        }
        let mut favorites = Vec::with_capacity(self.favorites.len());
        for favorite in self.favorites.drain(..).map(|key| current_repo(&key)) {
            if !favorites.contains(&favorite) {
                favorites.push(favorite);
            }
        }
        self.favorites = favorites;
        self.later.retain(|(repo, _)| !is_retired(repo));
        self.branches.retain(|(repo, _)| !is_retired(repo));
        self.trusted.retain(|repo| !is_retired(repo));
        self.kept.retain(|project| !is_retired(&project.repo));
        self.found_programs.retain(|key, _| !is_retired(key));
        fn move_to_release<T>(map: &mut std::collections::BTreeMap<String, T>) {
            let retired: Vec<String> = map.keys().filter(|key| is_retired(key)).cloned().collect();
            for key in retired {
                if let Some(value) = map.remove(&key) {
                    map.entry(current_repo(&key)).or_insert(value);
                }
            }
        }
        move_to_release(&mut self.project_launch);
        move_to_release(&mut self.vicemods_presets);
    }

    /// Developer mode is on. Agent access from before Developer mode existed counts as on.
    pub(crate) fn developer(&self) -> bool {
        crate::online::channels::developer_role() && self.developer_chosen()
    }

    /// Developer mode is chosen, whether or not the account still has the role for it.
    pub(crate) fn developer_chosen(&self) -> bool {
        self.developer_mode || self.agent_access
    }

    /// Whether the player accepted the current notice on what ROME VI records on servers.
    pub(crate) fn telemetry_notice_current(&self) -> bool {
        self.telemetry_notice_accepted == TELEMETRY_NOTICE_VERSION
    }

    /// Whether that notice comes before a join: until it is accepted, except in Developer mode,
    /// where nothing is recorded.
    pub(crate) fn needs_telemetry_notice(&self) -> bool {
        !self.telemetry_notice_current() && !self.developer()
    }

    /// Whether a switch may keep the game running: the developer setting, in Developer mode.
    pub(crate) fn switch_in_place(&self) -> bool {
        self.developer() && self.switch_in_place
    }

    /// After agent access or Developer mode changed: auto-approve stays on only while both are
    /// on, and the agent runner is told whether it may approve on its own.
    pub(crate) fn agent_gates_changed(&mut self) {
        if !(self.developer() && self.agent_access) {
            self.agent_runner_auto_approve = false;
        }
        crate::dev::agent_runner::set_auto_approve(crate::dev::agent_runner::auto_approves(
            self.agent_runner_auto_approve,
            self.developer(),
            self.agent_access,
        ));
    }

    /// The saved proxy, which `main` sets for the whole process before any thread starts.
    pub(crate) fn proxy_url(&self) -> &str {
        &self.proxy_url
    }

    /// The folders the player chose (install, cache, saves, game), for
    /// [`crate::fix::report::private_text`]: none of them leaves the PC.
    pub(crate) fn chosen_dirs(&self) -> Vec<String> {
        vec![
            self.install_dir.clone(),
            self.cache_dir.clone(),
            self.saves_dir.clone(),
            self.game_dir.clone(),
        ]
    }
}

/// The legal notice's version: raised when its text changes in a way that needs a new yes.
pub(crate) const NOTICE_VERSION: u32 = 6;

/// The version of the notice on what ROME VI records on servers (telemetry-notice.tsx, the
/// `servers.records` messages): raised whenever what is recorded, what for, for how long or who
/// sees it changes, so every player reads and accepts it again before the next join.
pub(crate) const TELEMETRY_NOTICE_VERSION: u32 = 1;

/// A notice never accepted is not written to the settings.
fn never_accepted(version: &u32) -> bool {
    *version == 0
}

impl Saved {
    /// Whether sessions are shared with the portal when they end (Settings › Privacy).
    pub(crate) fn sharing_sessions(&self) -> bool {
        self.share_sessions.unwrap_or(!self.never_ask_share)
    }

    pub(crate) fn default_graphics(&self) -> GraphicsSettings {
        GraphicsSettings {
            series_s: self.series_s,
            render_scale: self.render_scale,
            fix_8gb: self.fix_8gb,
            bright_shadows: self.bright_shadows,
            fullscreen: self.fullscreen,
            output: self.output,
            memory: self.memory,
            runtime: self.runtime,
        }
    }

    pub(crate) fn set_default_graphics(&mut self, graphics: GraphicsSettings) {
        self.series_s = graphics.series_s;
        self.render_scale = graphics.render_scale;
        self.fix_8gb = graphics.fix_8gb;
        self.bright_shadows = graphics.bright_shadows;
        self.fullscreen = graphics.fullscreen;
        self.output = graphics.output;
        self.memory = graphics.memory;
        self.runtime = graphics.runtime;
    }

    pub(crate) fn graphics_for(&self, repo: &str) -> GraphicsSettings {
        self.project_launch
            .get(&project_key(repo))
            .and_then(|project| project.graphics)
            .unwrap_or_else(|| self.default_graphics())
    }

    pub(crate) fn launch_overrides(&self, repo: &str) -> (Vec<String>, String) {
        let graphics = self.graphics_for(repo);
        let project = self.project_launch.get(&project_key(repo));
        let args = project
            .and_then(|p| p.args.as_deref())
            .unwrap_or(&self.launch_args);
        let switches = project.and_then(|p| p.switches.as_deref());
        let mut extra = switches.map_or_else(|| self.extra_env.clone(), |_| String::new());
        if graphics.fix_8gb {
            extra.push_str("\nVICTORY_TEXTURE_DROP_MIPS=2\nVICTORY_NULL_COLOR=grey");
        }
        if graphics.bright_shadows {
            extra.push_str("\nVICTORY_AMBIENT=0.6");
        }
        extra.push_str(&graphics.memory.lines());
        if let Some(switches) = switches {
            extra.push('\n');
            extra.push_str(switches);
        }
        (split_args(args), extra)
    }

    /// Whether the project starts with the switches its own play script sets: its selected
    /// preset is one read from the project's scripts, and the player has not changed them.
    pub(crate) fn script_switches(&self, repo: &str) -> bool {
        let key = project_key(repo);
        let Some(launch) = self.project_launch.get(&key) else {
            return false;
        };
        let Some(name) = launch.selected_preset.as_deref() else {
            return false;
        };
        launch.switches.is_some()
            && self.launch_presets.iter().any(|preset| {
                preset.name == name
                    && preset.repo_script.is_some()
                    && preset.projects.contains(&key)
                    && preset.switches == launch.switches
            })
    }
}

/// Where every build's shader and pipeline cache lives: the chosen folder, else
/// `<workspace>\cache`. Each build has its own folder inside ([`project_cache`]).
/// A folder the player chose that is on a drive that is not connected now (an unplugged
/// external SSD): what it is ("install", "cache", "saves", "game"), the folder, and the drive.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub(crate) struct OfflineFolder {
    pub what: &'static str,
    pub path: String,
    pub drive: String,
}

/// The drive part of a folder, for people: `D:` on Windows, the volume's name under
/// `/Volumes` on macOS, else the folder itself.
pub(crate) fn drive_label(dir: &Path) -> String {
    let mut parts = dir.components();
    match parts.next() {
        Some(std::path::Component::Prefix(prefix)) => {
            prefix.as_os_str().to_string_lossy().into_owned()
        }
        Some(std::path::Component::RootDir) => match (parts.next(), parts.next()) {
            (Some(volumes), Some(volume)) if volumes.as_os_str() == "Volumes" => {
                volume.as_os_str().to_string_lossy().into_owned()
            }
            _ => dir.display().to_string(),
        },
        _ => dir.display().to_string(),
    }
}

impl Saved {
    /// The chosen folders whose drive is not connected. Default folders are on the system
    /// drive and are never listed.
    pub(crate) fn offline_folders(&self) -> Vec<OfflineFolder> {
        [
            ("install", &self.install_dir),
            ("cache", &self.cache_dir),
            ("saves", &self.saves_dir),
            ("game", &self.game_dir),
        ]
        .into_iter()
        .filter(|(_, dir)| !dir.trim().is_empty())
        .map(|(what, dir)| (what, PathBuf::from(dir.trim())))
        .filter(|(_, dir)| !drive_connected(dir))
        .map(|(what, dir)| OfflineFolder {
            what,
            drive: drive_label(&dir),
            path: dir.display().to_string(),
        })
        .collect()
    }

    /// Why a job cannot start now: the install, cache or saves folder is on a drive that is not
    /// connected. (The game folder has its own message where Play checks it.)
    pub(crate) fn offline_block(&self) -> Option<String> {
        let offline = self.offline_folders();
        let first = offline.iter().find(|f| f.what != "game")?;
        Some(match first.what {
            "install" => msg!("The drive with your install folder ({drive}) is not connected. Plug it in, or choose another install folder in Settings › Storage.", drive = first.drive),
            "cache" => msg!("The drive with your shader cache folder ({drive}) is not connected. Plug it in, or choose another cache folder in Settings › Storage.", drive = first.drive),
            _ => msg!("The drive with your saves folder ({drive}) is not connected. Plug it in, or choose another saves folder in Settings › Storage.", drive = first.drive),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drive_labels_name_the_drive() {
        if cfg!(windows) {
            assert_eq!(drive_label(Path::new(r"D:\romevi")), "D:");
        }
        assert_eq!(drive_label(Path::new("/Volumes/SSD/VIL")), "SSD");
        assert_eq!(drive_label(Path::new("/home/me/VIL")), "/home/me/VIL");
    }

    #[test]
    fn settings_naming_a_retired_channel_load_as_release() {
        let mut saved: Saved = serde_json::from_str(
            r#"{"selected":"romevi://beta","favorites":["romevi://alpha","romevi://release","romevi://dev"],
                "later":[["romevi://beta","abc"],["owner/game","def"]],
                "branches":[["romevi://alpha","main"]],"trusted":["romevi://beta","owner/game"],
                "kept":[{"name":"Beta","repo":"romevi://beta","gpu":[],"verified":false,"summary":"","custom":false}],
                "vicemods_presets":{"romevi://alpha":"fast","romevi://beta":"pretty"}}"#,
        )
        .unwrap();
        saved.retire_old_channels();
        assert_eq!(saved.selected.as_deref(), Some("romevi://release"));
        assert_eq!(saved.favorites, ["romevi://release", "romevi://dev"]);
        assert_eq!(saved.later, [("owner/game".to_owned(), "def".to_owned())]);
        assert!(saved.branches.is_empty() && saved.kept.is_empty());
        assert_eq!(saved.trusted, ["owner/game"]);
        // The first retired channel's profile is Release's; Release's own would have stayed.
        assert_eq!(
            saved.vicemods_presets.into_iter().collect::<Vec<_>>(),
            [("romevi://release".to_owned(), "fast".to_owned())]
        );
        // Anything else is left as it was.
        let mut current: Saved =
            serde_json::from_str(r#"{"selected":"romevi://dev","favorites":["owner/beta"]}"#)
                .unwrap();
        current.retire_old_channels();
        assert_eq!(current.selected.as_deref(), Some("romevi://dev"));
        assert_eq!(current.favorites, ["owner/beta"]);
    }

    #[test]
    fn auto_approve_goes_off_with_agent_access_or_developer_mode() {
        let mut saved: Saved = serde_json::from_str(
            r#"{"developer_mode":true,"agent_access":true,"agent_runner_auto_approve":true}"#,
        )
        .unwrap();
        saved.agent_gates_changed();
        assert!(saved.agent_runner_auto_approve);
        saved.agent_access = false;
        saved.agent_gates_changed();
        assert!(!saved.agent_runner_auto_approve);
        saved.agent_access = true;
        saved.agent_runner_auto_approve = true;
        saved.developer_mode = false;
        // Agent access alone still counts as Developer mode (settings from before it existed).
        saved.agent_gates_changed();
        assert!(saved.agent_runner_auto_approve);
        saved.agent_access = false;
        saved.agent_gates_changed();
        assert!(!saved.agent_runner_auto_approve);
        assert!(!Saved::default().agent_runner_auto_approve);
        crate::dev::agent_runner::set_auto_approve(false);
    }

    #[test]
    fn existing_settings_default_to_unprotected_saves() {
        let settings: Saved = serde_json::from_str(r#"{"agent_access":true}"#).unwrap();
        assert!(!settings.save_protection);
        assert!(!Saved::default().save_protection);
    }
}
