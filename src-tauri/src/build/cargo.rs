// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Building a project with Cargo, for this PC or across to Windows.

use crate::app::job::Job;
use crate::app::run::run;
use crate::app::run::run_with_output;
use crate::app::run::stage;
use crate::build::failures::explain_build_failure;
use crate::build::failures::WINDOWS_ONLY_PROJECT;
use crate::build::install::build_slot;
use crate::build::output::cargo_workspace;
use crate::build::output::detect_build_profile;
use crate::build::output::documented_scarlet_script;
use crate::build::output::has_diagnostics_build;
use crate::build::output::victory_program;
use crate::build::output::DIAGNOSTICS_PROFILE;
use crate::build::rust::prepare_rust;
use crate::core::notify::Ctx;
use crate::platform::hide_window;
use crate::projects::installed::record_rust_install;
use crate::projects::installed::rust_install_file;
use crate::projects::installed::RustInstall;
use crate::projects::Project;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::Mutex;
pub(crate) fn build_project(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    dir: &Path,
    target: &Path,
    verbose: bool,
    diagnostics: bool,
) -> Result<(), String> {
    let workspace = cargo_workspace(dir)?;
    let _slot = build_slot(job, ctx);
    let toolchain = prepare_rust(job, ctx, &workspace)?;
    let metadata = crate::build::rust_project::metadata(&workspace)?;
    // A listed project is built by name only when its workspace has the `victory` program
    // (under any name); otherwise the whole workspace is built and its program found from
    // Cargo's output.
    let victory = crate::build::rust_project::victory_program(&metadata).filter(|_| {
        !project.custom || crate::build::rust_project::is_victory(&workspace, &metadata)
    });
    // VIctory games are Windows-only (their code calls Windows' own libraries), and so is a
    // workspace whose own packages say so (a VIctory layer crate, or a Windows library on every
    // target) whatever its program is called (AnyXboxX, #439). On Linux the program is built
    // for Windows with MinGW and played through Proton (#401); on macOS the build would end in
    // dozens of compile errors (#255, #263), so it is not started.
    let windows_only = victory.is_some() || crate::build::rust_project::windows_only(&metadata);
    let cross = crate::build::rust_project::cross_target(std::env::consts::OS, windows_only);
    if windows_only && !cfg!(windows) && cross.is_none() {
        job.lock()
            .unwrap()
            .state
            .log
            .push(WINDOWS_ONLY_PROJECT.to_owned());
        return Err(WINDOWS_ONLY_PROJECT.to_owned());
    }
    if let Some(triple) = cross {
        prepare_cross_build(job, ctx, &workspace, toolchain.as_deref(), triple)?;
    }
    // Developer mode can ask for the project's diagnostics build, where it has one.
    let diagnostics =
        diagnostics && victory.is_some() && has_diagnostics_build(&workspace, &metadata);
    let profile = if diagnostics {
        DIAGNOSTICS_PROFILE
    } else if victory.is_some() {
        detect_build_profile(&workspace)
    } else {
        "release"
    };
    let has_lockfile = workspace.join("Cargo.lock").is_file();
    let crates = crate::job::progress::crates_in_lock(&workspace);
    job.lock().unwrap().state.progress.expect_crates(crates);
    let cargo_build = |locked: bool| {
        let mut cargo = crate::build::tools::cargo_for(&workspace);
        if let Some(toolchain) = &toolchain {
            cargo.env("RUSTUP_TOOLCHAIN", toolchain);
        }
        cargo.args(["build", "--profile", profile, "--target-dir"]);
        cargo.arg(target);
        if let Some(triple) = cross {
            cargo.args(["--target", triple]);
        }
        if locked {
            cargo.arg("--locked");
        }
        cargo.current_dir(&workspace);
        crate::job::progress::cargo_bar(&mut cargo);
        // Developer mode: every rustc command line, and a full backtrace when a build script
        // panics.
        if verbose {
            cargo.arg("-v");
            cargo.env("RUST_BACKTRACE", "full");
        }
        if diagnostics {
            cargo.args(["--features", "diagnostics"]);
        }
        cargo
    };
    if diagnostics {
        job.lock().unwrap().state.log.push(format!(
            "Developer mode: diagnostics build (--profile {DIAGNOSTICS_PROFILE} --features diagnostics)."
        ));
    }
    if let Some(program) = victory {
        let renamed = program != "victory";
        let by_name = renamed || documented_scarlet_script(&workspace).is_some();
        build_locked(job, has_lockfile, |locked| {
            let mut cargo = cargo_build(locked);
            cargo.args(["-p", "victory"]);
            if by_name {
                cargo.args(["--bin", program]);
            }
            run(job, ctx, &mut cargo)
        })
        .map_err(|error| explain_build_failure(job, error))?;
        let dir = target.join(profile);
        let executable = if let Some(triple) = cross {
            crate::build::rust_project::cross_program(target, triple, profile, program)
        } else if renamed {
            dir.join(crate::platform::exe_name(program))
        } else {
            victory_program(&dir)
        };
        if !executable.is_file() {
            return Err(format!("the build made no {}", executable.display()));
        }
        let marker = rust_install_file(&project.repo);
        // A diagnostics build's program is under target\diag\, and a build for Windows made on
        // Linux under target/x86_64-pc-windows-gnu/: not where Play looks by default.
        if renamed || profile != "release" || cross.is_some() {
            let executable = executable
                .strip_prefix(target)
                .map(Path::to_path_buf)
                .map_err(|error| error.to_string())?;
            record_rust_install(
                &project.repo,
                &RustInstall {
                    executable: Some(executable),
                    victory: true,
                },
            )?;
        } else if marker.exists() {
            std::fs::remove_file(marker).map_err(|error| error.to_string())?;
        }
    } else {
        let artifacts = Arc::new(Mutex::new(Vec::new()));
        build_locked(job, has_lockfile, |locked| {
            artifacts.lock().unwrap().clear();
            let captured = artifacts.clone();
            let mut cargo = cargo_build(locked);
            cargo.args(["--workspace", "--message-format=json-render-diagnostics"]);
            run_with_output(
                job,
                ctx,
                &mut cargo,
                |_| {},
                move |line| {
                    let Ok(message) = serde_json::from_str::<serde_json::Value>(&line) else {
                        return Some(line);
                    };
                    if message["reason"] == "compiler-artifact" && message["executable"].is_string()
                    {
                        captured.lock().unwrap().push(message);
                        return None;
                    }
                    message["message"]["rendered"].as_str().map(str::to_owned)
                },
            )
        })
        .map_err(|error| explain_build_failure(job, error))?;
        // Built for Windows on Linux, the program is the `.exe` under
        // target/x86_64-pc-windows-gnu/release/, which Play starts through Proton as it does
        // any Windows program; it is not a VIctory build, so it is played as its own program.
        let artifacts = artifacts.lock().unwrap();
        let executable = crate::build::rust_project::select_executable(&metadata, &artifacts)
            .map(|exe| Path::new(exe).strip_prefix(target).map(Path::to_owned))
            .transpose()
            .map_err(|_| "Cargo reported an executable outside the install folder")?;
        record_rust_install(
            &project.repo,
            &RustInstall {
                executable,
                victory: false,
            },
        )?;
    }
    Ok(())
}

/// Gets a Windows-only project ready to build for Windows on Linux (#401): MinGW's linker must
/// be there (the player installs it with the system's packages), and Rust's `triple` target
/// is added to the toolchain the project builds with (its rust-toolchain.toml counts).
pub(crate) fn prepare_cross_build(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    workspace: &Path,
    toolchain: Option<&str>,
    triple: &str,
) -> Result<(), String> {
    let say = |line: String| job.lock().unwrap().state.log.push(line);
    let path = crate::platform::with_tool_dirs(std::env::var_os("PATH"));
    if let Some(problem) = crate::build::rust_project::cross_linker_problem(path.as_deref()) {
        say(problem.to_owned());
        return Err(problem.to_owned());
    }
    say(format!(
        "This project is Windows-only: building it for Windows ({triple}) with MinGW, to play through Proton."
    ));
    let rustup = crate::build::tools::rustup().ok_or_else(|| {
        String::from(msg_str!(
            "Building this project for Windows needs rustup, which was not found. Press Fix and verify to set up Rust, then press Install again."
        ))
    })?;
    stage(job, ctx, msg_str!("Setting up the Rust toolchain"));
    let mut add = Command::new(&rustup);
    add.args(["target", "add", triple]).current_dir(workspace);
    if let Some(toolchain) = toolchain {
        add.env("RUSTUP_TOOLCHAIN", toolchain);
    }
    hide_window(&mut add);
    run(job, ctx, &mut add)
        .map_err(|error| format!("Could not add Rust's {triple} target: {error}"))
}

/// Runs a Cargo build, `build(locked)`, with `--locked` when the project has a Cargo.lock. A
/// Cargo.lock its maker left behind Cargo.toml (#352: it still named the project's previous
/// version) makes `--locked` refuse before anything is built; the build then runs once more
/// without it, as for a project with no Cargo.lock, and Cargo brings the lock up to date.
pub(crate) fn build_locked(
    job: &Arc<Mutex<Job>>,
    has_lockfile: bool,
    mut build: impl FnMut(bool) -> Result<(), String>,
) -> Result<(), String> {
    let total = |j: &Job| j.state.omitted_log_lines + j.state.log.len();
    let before = total(&job.lock().unwrap());
    let result = build(has_lockfile);
    if result.is_err() && has_lockfile {
        let stale = {
            let j = job.lock().unwrap();
            let added = total(&j).saturating_sub(before).min(j.state.log.len());
            stale_lockfile(&j.state.log[j.state.log.len() - added..])
        };
        if stale {
            job.lock().unwrap().state.log.push(
                "The project's Cargo.lock is out of date with its Cargo.toml (its maker did not update it), so the build runs again without --locked.".to_owned(),
            );
            return build(false);
        }
    }
    result
}

/// Whether Cargo refused a build because `--locked` met a Cargo.lock it would have to change.
pub(crate) fn stale_lockfile(lines: &[String]) -> bool {
    lines
        .iter()
        .any(|line| line.contains("because --locked was passed to prevent this"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cargo_lock_left_behind_its_cargo_toml_is_told_from_cargos_refusal() {
        // #352: PercyScarlett's Cargo.lock still named its previous version.
        let log = vec![
            "error: cannot update the lock file C:\\x\\Cargo.lock because --locked was passed to prevent this".to_string(),
            "help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.".to_string(),
        ];
        assert!(stale_lockfile(&log));
        assert!(!stale_lockfile(&[
            "error[E0308]: mismatched types".to_string()
        ]));
    }
}
