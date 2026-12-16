// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A Windows build on Linux, through Proton or Wine: the project's Wine settings, the discrete
//! card, and Microsoft's shader compiler beside the program.

use crate::app::Job;
use crate::core::dirs::project_state;
use crate::core::dirs::repo_dir;
use crate::play::plan::Launch;
use crate::play::run::FIRST_RUNNER_START;
use crate::projects::Project;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::Mutex;
/// Plays a Windows build on Linux through Proton or Wine (#401): the project's Wine settings
/// (its env preset for this card, else the launcher's defaults; env_preset.rs) under what the
/// launcher and the player already set, the discrete card on a laptop with two, and
/// Microsoft's d3dcompiler_47.dll beside the program when the settings load only that copy.
/// Nothing for any other program or system.
pub(crate) fn prepare_linux_runner(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &Launch,
    exe: &Path,
    root: &Path,
    c: &mut Command,
) -> Result<(), String> {
    let Some(runner) = crate::play::runner::for_program(exe).filter(|runner| runner.is_linux())
    else {
        return Ok(());
    };
    let repo = repo_dir(&p.repo);
    let roots: Vec<&Path> = if repo == root {
        vec![root]
    } else {
        vec![root, &repo]
    };
    let (mut vars, preset) = crate::play::env_preset::for_build(&roots, l.vram_gb);
    let vendors: Vec<Option<&str>> = l.hardware.gpus.iter().map(|(vendor, _)| *vendor).collect();
    vars.extend(
        crate::play::env_preset::offload(&vendors)
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string())),
    );
    let mut lines = vec![match &preset {
        Some(preset) => format!("Wine settings from the project's {}.", preset.display()),
        None => "The project has no Linux env preset: using the launcher's Wine defaults.".into(),
    }];
    crate::play::env_preset::fill(c, &vars, |key| std::env::var_os(key).is_some());
    // The overrides the launcher set (the preset's or its defaults), else the player's own.
    let ours = c
        .get_envs()
        .find(|(key, _)| *key == "WINEDLLOVERRIDES")
        .and_then(|(_, value)| value)
        .map(|value| value.to_string_lossy().into_owned());
    let overrides = ours
        .clone()
        .or_else(|| std::env::var("WINEDLLOVERRIDES").ok())
        .unwrap_or_default();
    if crate::play::proton::needs_own_d3dcompiler(&overrides) {
        let others = std::env::var_os("HOME")
            .map(|home| crate::play::proton::other_system32s(Path::new(&home)))
            .unwrap_or_default();
        match crate::play::proton::place_d3dcompiler(
            exe,
            runner.prefix().as_deref(),
            &l.game_dir,
            &others,
        ) {
            Ok(Some(line)) => lines.push(line),
            Ok(None) => {}
            // No copy of Microsoft's on this PC (#407): with the launcher's own settings, play
            // with Wine's compiler rather than not at all, and say where Microsoft's goes.
            Err(folder) if ours.is_some() => {
                c.env(
                    "WINEDLLOVERRIDES",
                    crate::play::proton::allow_wines_d3dcompiler(&overrides),
                );
                lines.push(format!(
                    "Microsoft's d3dcompiler_47.dll was not found on this PC, so Wine's own is used. With it the world can draw black while menus show. To get Microsoft's, run `winetricks -q d3dcompiler_47` (it goes into ~/.wine, where the launcher finds it), or put your own copy in {}, then press Play again.",
                    folder.display()
                ));
            }
            Err(folder) => {
                job.lock().unwrap().state.log.extend(lines);
                let folder = folder.display();
                return Err(msg!(
                    "This build needs Microsoft's d3dcompiler_47.dll to run through Proton, and it was not found. Put your own copy of d3dcompiler_47.dll in {folder}, then press Play again."
                ));
            }
        }
    }
    // The first start through the runner: Proton makes its prefix, and the shaders are
    // translated while the game loads.
    let started = project_state(&p.repo).join("runner-started");
    if !started.exists() {
        lines.push(FIRST_RUNNER_START.to_owned());
        let _ = std::fs::create_dir_all(project_state(&p.repo))
            .and_then(|_| std::fs::write(&started, b""));
    }
    job.lock().unwrap().state.log.extend(lines);
    Ok(())
}
