// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A build that starts on its own, without the game, and its pages' strict handle checks.

use crate::core::dirs::target_dir;
use crate::fix::start_fixes;
use crate::play::plan::Launch;
use crate::play::victory::is_victory_fork;
use crate::play::victory::victory_help;
use crate::projects::installed::rust_install;
use crate::projects::Project;
use std::path::PathBuf;
/// The program of a project that is not started the VIctory way: its archive's program, else
/// the one its Rust build made.
pub(crate) fn standalone_program(project: &Project) -> Result<PathBuf, String> {
    if let Some(exe) = project.archive_program() {
        return Ok(exe);
    }
    let exe = rust_install(&project.repo)
        .and_then(|install| install.executable)
        .ok_or("This Rust workspace has no runnable binary.")?;
    Ok(target_dir(&project.repo).join(exe))
}

/// How a standalone project starts: whether it is a VIctory fork shipped under another name,
/// and the `run` command of another program, when it has one.
pub(crate) fn standalone_start(
    project: &Project,
    launch: &Launch,
) -> (bool, Option<start_fixes::RunCli>) {
    standalone_start_with(project, &launch.program_args)
}

/// Whether Play of `project` asks which save to start from: a game build, and a standalone one
/// that is started the VIctory way, with the launcher's saves (a renamed fork, or a program
/// with VIctory's `run` command, such as larp; #413). `program_args` are the player's own
/// arguments for the program.
pub(crate) fn asks_for_save(project: &Project, program_args: &[String]) -> bool {
    if !project.runs_standalone() {
        return true;
    }
    let (fork, cli) = standalone_start_with(project, program_args);
    fork || cli == Some(start_fixes::RunCli::Victory)
}

pub(crate) fn standalone_start_with(
    project: &Project,
    program_args: &[String],
) -> (bool, Option<start_fixes::RunCli>) {
    // A Victory fork shipped under another name (RAZDA4A_XEN.exe) is played the Victory way,
    // not run bare: it exports the Agility symbols and has a `run` command.
    let fork = project
        .archive_program()
        .is_some_and(|exe| is_victory_fork(&exe));
    // Another program the player gave no arguments of their own to: its `run` command, when it
    // has one, says how it starts a game. Run bare, such a program only prints its help and
    // ends with exit code 2 (a renamed fork such as Leonida or vesper; AnyXboxX's wrapper).
    let cli = if project.runs_standalone() && !fork && program_args.is_empty() {
        standalone_program(project)
            .ok()
            .map(|exe| crate::platform::program_for(&exe).0)
            .filter(|exe| {
                std::fs::read(exe).is_ok_and(|bytes| start_fixes::names_console_titles(&bytes))
            })
            .and_then(|exe| victory_help(&exe, "run"))
            .and_then(|help| start_fixes::run_cli(&help))
    } else {
        None
    };
    (fork, cli)
}

/// A standalone program that starts without the game folder: not a fork, and no `run`
/// command that is given the game (#285, #292: vesper was started with a game program that
/// the skipped game-files check would have found missing).
pub(crate) fn runs_without_game(project: &Project, launch: &Launch) -> bool {
    project.runs_standalone() && standalone_start(project, launch) == (false, None)
}

/// The framework's switch for strict handle checks in the sandbox that draws server pages
/// (Settings › Shaders and launch). `1` keeps them, as the sandbox has them; `0` turns them off,
/// for graphics drivers that crash the page host with them (some of NVIDIA's).
pub(crate) const PAGES_STRICT_HANDLES: &str = "ROMEVI_PAGES_STRICT_HANDLES";

/// [`PAGES_STRICT_HANDLES`]'s value for the player's choice.
pub(crate) fn pages_strict_handles_value(on: bool) -> &'static str {
    if on {
        "1"
    } else {
        "0"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Saved;

    #[test]
    fn pages_strict_handles_stay_on_unless_turned_off() {
        assert!(!Saved::default().pages_strict_handles_off);
        assert_eq!(pages_strict_handles_value(true), "1");
        assert_eq!(pages_strict_handles_value(false), "0");
        // Saved only when off: a settings file without it keeps them on.
        let saved: Saved = serde_json::from_str("{}").unwrap();
        assert!(!saved.pages_strict_handles_off);
        let json = serde_json::to_string(&saved).unwrap();
        assert!(!json.contains("pages_strict_handles_off"));
    }
}
