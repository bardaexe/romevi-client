// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How a project is started (Launch), read from the settings when its job starts, and the program
//! it runs.

use crate::play::OnlineServer;
use crate::projects::installed::installed_exe;
use crate::projects::Project;
use crate::settings::GraphicsSettings;
#[cfg(test)]
use crate::settings::MemorySaver;
use crate::settings::OutputResolution;
use std::path::PathBuf;
/// How a project is started, read from the settings when its job starts.
/// The warm-up and Play share it, so the warm-up fills the cache Play reads.
#[derive(Clone)]
pub(crate) struct Launch {
    pub(crate) save_protection: bool,
    pub(crate) game_dir: PathBuf,
    /// The player's FSR upscaler DLL, if one is set (see [`set_streamline_switches`]).
    pub(crate) fsr_dll: Option<PathBuf>,
    /// On a Mac through a runner with MetalFX on: the player's Streamline folder, for DLSS through MetalFX.
    pub(crate) metalfx: Option<PathBuf>,
    pub(crate) series_s: bool,
    pub(crate) scale: f32,
    pub(crate) output: OutputResolution,
    /// `VICTORY_*` lines: the player's switches and the graphics fixes.
    pub(crate) extra: String,
    pub(crate) use_script_defaults: bool,
    pub(crate) foxhound_preset: bool,
    /// The switches are the project's own play script's, unchanged ([`Saved::script_switches`]).
    pub(crate) script_switches: bool,
    pub(crate) keep_game_settings: bool,
    /// A ROME VI build: prepare its shaders before Play; build the pipelines when preparing.
    pub(crate) prepare_shaders: bool,
    pub(crate) prepare_pipelines: bool,
    pub(crate) fullscreen: bool,
    pub(crate) warm_first: bool,
    pub(crate) pipelines: bool,
    /// Show the in-game bar over the game (ingame_bar.rs).
    pub(crate) ingame_bar: bool,
    /// The keys that close the game from inside it (quit_hotkey.rs).
    pub(crate) quit_hotkey: crate::play::quit_hotkey::Setting,
    /// A channel build's Play on a server: its pages and streamed assets.
    pub(crate) online: OnlinePlay,
    /// The Vice Mods VI preset Play starts the build with, through the app; None plays clean.
    pub(crate) vicemods_preset: Option<String>,
    pub(crate) args: Vec<String>,
    pub(crate) program_args: Vec<String>,
    /// The project's settings, so a fix can lower them and have them saved.
    pub(crate) graphics: GraphicsSettings,
    /// The first video card's maker, for the driver page.
    pub(crate) gpu_vendor: Option<&'static str>,
    /// What the PC is, for the advice conditions (known_problems.rs).
    pub(crate) hardware: crate::fix::known_problems::Hardware,
    /// The main card's video memory (the player's own figure first), for a project's Linux
    /// env preset (env_preset.rs).
    pub(crate) vram_gb: Option<f64>,
    /// Developer mode: keep this job's log in `logs/history/` too.
    pub(crate) log_history: bool,
    /// Developer mode: verbose Cargo output and full Rust backtraces.
    pub(crate) verbose: bool,
    /// Developer mode: the project's diagnostics build where it has one.
    pub(crate) diagnostics: bool,
    /// The program of a build found on this PC (found_programs), which Install updates where
    /// it is from its release (found_update.rs).
    pub(crate) found_exe: Option<PathBuf>,
    /// A channel build's Play: the server it joins (Join), without which it does not start.
    pub(crate) server: Option<OnlineServer>,
    /// A channel build's Play in Developer mode without a server: the plain game (its package's
    /// `launch.ps1 -SinglePlayer`), no framework and no online mode ("Launch single-player").
    pub(crate) single_player: bool,
}

/// A channel build's Play on a server.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OnlinePlay {
    /// Strict handle checks in the sandbox that draws server pages
    /// (`ROMEVI_PAGES_STRICT_HANDLES`); on unless the player turned them off.
    pub(crate) pages_strict_handles: bool,
    /// What the player allows of the server's streamed assets, and the most their cache keeps in
    /// GB (online/assets.rs).
    pub(crate) server_assets: crate::online::assets::Choice,
    pub(crate) asset_cache_gb: u64,
    /// The developer setting "Switch servers in place": the game may switch without a restart
    /// ([`crate::play::online_play::SWITCH_IN_PLACE_ENV`]).
    pub(crate) switch_in_place: bool,
    /// Developer mode is on: the game starts without the anti-cheat ([`crate::play::guard`]).
    pub(crate) developer: bool,
}

#[cfg(test)]
pub(crate) fn test_launch(dir: PathBuf) -> Launch {
    Launch {
        save_protection: false,
        game_dir: dir,
        keep_game_settings: false,
        prepare_shaders: false,
        prepare_pipelines: false,
        series_s: true,
        scale: 0.5,
        output: OutputResolution::Default,
        extra: String::new(),
        use_script_defaults: false,
        foxhound_preset: false,
        script_switches: false,
        fullscreen: false,
        warm_first: false,
        pipelines: false,
        ingame_bar: false,
        quit_hotkey: crate::play::quit_hotkey::Setting::default(),
        online: OnlinePlay {
            pages_strict_handles: true,
            server_assets: crate::online::assets::Choice::Never,
            asset_cache_gb: crate::settings::saved::ASSET_CACHE_GB,
            switch_in_place: false,
            developer: false,
        },
        vicemods_preset: None,
        args: Vec::new(),
        program_args: Vec::new(),
        graphics: GraphicsSettings {
            series_s: true,
            render_scale: 0.5,
            fix_8gb: true,
            bright_shadows: true,
            fullscreen: false,
            output: OutputResolution::Default,
            memory: MemorySaver::Normal,
            runtime: Default::default(),
        },
        gpu_vendor: Some("nvidia"),
        hardware: Default::default(),
        vram_gb: None,
        fsr_dll: None,
        metalfx: None,
        log_history: false,
        verbose: false,
        diagnostics: false,
        found_exe: None,
        server: None,
        single_player: false,
    }
}

/// Checks a program can run here: a native or script file, with its execute
/// bit, not under quarantine. Fixes what it can and says what the player can
/// do when it cannot. A macOS `.app` bundle is handed back as it is.
pub(crate) fn runnable(path: PathBuf) -> Result<PathBuf, String> {
    let bundle = path.extension().is_some_and(|ext| ext == "app") && path.is_dir();
    if !bundle && !path.is_file() {
        return Err(format!(
            "{} is missing: install the build again.",
            path.display()
        ));
    }
    if !bundle {
        if crate::platform::binary_kind(&path) == crate::platform::Binary::Windows
            && cfg!(target_os = "macos")
            && crate::play::runner::current().is_none()
        {
            let program = path.display();
            return Err(msg!(
                "{program} is a Windows program. Choose a runner (CrossOver or Wine) in Settings under Windows builds on this Mac, or build the project from source on macOS."
            ));
        }
        if crate::platform::binary_kind(&path) == crate::platform::Binary::Windows
            && cfg!(target_os = "linux")
            && crate::play::runner::current().is_none()
        {
            return Err(crate::play::runner::NO_PROTON.to_owned());
        }
        crate::platform::make_executable(&path);
        if crate::platform::is_quarantined(&path) {
            crate::platform::clear_quarantine(&path);
            if crate::platform::is_quarantined(&path) {
                return Err(format!(
                    "macOS still holds {} in quarantine. Allow it in System Settings > Privacy & Security, or run: xattr -dr com.apple.quarantine \"{}\"",
                    path.display(),
                    path.display()
                ));
            }
        }
    }
    Ok(path)
}

/// The program `project` runs with: its build (under whatever name the project gives it), or a
/// build already on this PC.
pub(crate) fn project_exe(project: &Project) -> Result<PathBuf, String> {
    let exe = project
        .archive_program()
        .or_else(|| project.local_exe.as_ref().map(PathBuf::from))
        .unwrap_or_else(|| installed_exe(&project.repo));
    if crate::platform::is_program(&exe) {
        Ok(exe)
    } else {
        Err("this project is not installed yet: press Install".into())
    }
}

/// The environment victory.exe runs with, the same for the warm-up and for
/// Play: the project's own env vars (from its scripts/play.ps1) first, then
/// the mode, its data and cache folders, and the player's switches.
/// The `VICTORY_OUTPUT` a start sends: the chosen output size, but none on Series S (see
/// [`victory_env`]), where the title keeps its own.
pub(crate) fn output_switch(launch: &Launch) -> Option<String> {
    if launch.series_s {
        return None;
    }
    launch.output.dimensions()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn series_s_starts_keep_the_titles_output_size() {
        let mut launch = test_launch(std::env::temp_dir());
        launch.output = OutputResolution::P1440;
        launch.series_s = true;
        assert_eq!(
            output_switch(&launch),
            None,
            "#237: Series S with 2560x1440 stopped at start"
        );
        launch.series_s = false;
        assert_eq!(output_switch(&launch).as_deref(), Some("2560x1440"));
        launch.output = OutputResolution::Default;
        assert_eq!(output_switch(&launch), None);
    }
}
