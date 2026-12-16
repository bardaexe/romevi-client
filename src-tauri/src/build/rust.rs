// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rust for a build: the toolchain, the launcher's own Cargo home, and repairing a broken
//! toolchain.

use crate::app::job::Job;
use crate::app::run::run;
use crate::app::run::stage;
use crate::build::failures::job_log_shows_full_drive;
use crate::build::failures::rust_drive_full;
use crate::core::dirs::workspace;
use crate::core::notify::Ctx;
use crate::platform::hide_window;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::Mutex;
/// Gets Rust ready to build `workspace`: repairs a toolchain rustup cannot use (#163, #183),
/// keeps Cargo's downloads in the launcher's own folder when Windows refuses the player's
/// (#246), and on Windows builds with the MSVC toolchain when the active one is MinGW's
/// (#166). Returns the toolchain the build runs with (`RUSTUP_TOOLCHAIN`), when not the
/// project's own choice.
pub(crate) fn prepare_rust(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    workspace: &Path,
) -> Result<Option<String>, String> {
    if crate::build::tools::cargo_home_override().is_none() {
        if let Some(home) = crate::build::tools::player_cargo_home() {
            if !crate::build::tools::cargo_home_writable(&home) {
                use_own_cargo_home(job);
            }
        }
    }
    let version = repair_rust_toolchain(job, ctx, Some(workspace))?;
    if !cfg!(windows) {
        return Ok(None);
    }
    let Some(host) = version.as_deref().and_then(crate::build::tools::rustc_host) else {
        return Ok(None);
    };
    if !crate::build::tools::is_windows_gnu(host) || !crate::platform::build_tools_installed() {
        return Ok(None);
    }
    let Some(rustup) = crate::build::tools::rustup() else {
        return Ok(None);
    };
    let mut show = Command::new(&rustup);
    show.args(["show", "active-toolchain"])
        .current_dir(workspace);
    hide_window(&mut show);
    let active = show
        .output()
        .ok()
        .filter(|out| out.status.success())
        .and_then(|out| {
            String::from_utf8_lossy(&out.stdout)
                .split_whitespace()
                .next()
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "stable".into());
    let msvc = crate::build::tools::msvc_toolchain(&active);
    job.lock().unwrap().state.log.push(format!(
        "Rust's active toolchain is {active} (MinGW). The launcher links with Visual C++, so this build uses {msvc}."
    ));
    stage(job, ctx, msg_str!("Setting up the Rust toolchain"));
    let mut install = Command::new(&rustup);
    install.args(["toolchain", "install", &msvc, "--profile", "minimal"]);
    match run(job, ctx, &mut install) {
        Ok(()) => Ok(Some(msvc)),
        Err(error) => {
            job.lock().unwrap().state.log.push(format!(
                "Could not install {msvc} ({error}); building with {active}."
            ));
            Ok(None)
        }
    }
}

/// From now on the launcher's builds keep Cargo's downloads in `<workspace>/cargo-home`.
pub(crate) fn use_own_cargo_home(job: &Arc<Mutex<Job>>) {
    let own = workspace().join("cargo-home");
    job.lock().unwrap().state.log.push(format!(
        "The .cargo folder in your user folder refuses writing, so Cargo keeps this build's downloads in {}.",
        own.display()
    ));
    crate::build::tools::use_cargo_home(own);
}

/// Checks that rustc answers (in `dir`, so a project's rust-toolchain.toml counts) and
/// repairs the toolchain with rustup when it does not: no default toolchain set, or one
/// whose install was interrupted. Returns rustc's `-vV` answer when it answers.
pub(crate) fn repair_rust_toolchain(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    dir: Option<&Path>,
) -> Result<Option<String>, String> {
    let check = || rustc_answers(dir);
    let failure = match check() {
        Ok(version) => return Ok(Some(version)),
        Err(failure) => failure,
    };
    // rustup fetches a project's pinned toolchain when rustc is first asked: on a full drive
    // that fails, and no repair can help (#310).
    if crate::build::tools::disk_full(&failure) {
        job.lock()
            .unwrap()
            .state
            .log
            .push(format!("rustc did not answer: {failure}"));
        return Err(rust_drive_full());
    }
    // rustup fetches that toolchain from the internet: a dropped connection is no damage, and
    // the repair (which uninstalls first) would only make things worse (#416).
    if crate::build::tools::download_failed(&failure) {
        job.lock()
            .unwrap()
            .state
            .log
            .push(format!("rustc did not answer: {failure}"));
        return Err(RUST_DOWNLOAD_FAILED.to_owned());
    }
    let Some(rustup) = crate::build::tools::rustup() else {
        // No rustup to repair with: the build reports Rust's own error.
        return Ok(None);
    };
    let problem = crate::build::tools::toolchain_problem(&failure)
        .unwrap_or(crate::build::tools::ToolchainProblem::NoDefault);
    stage(job, ctx, msg_str!("Repairing the Rust toolchain"));
    job.lock()
        .unwrap()
        .state
        .log
        .push(format!("rustc did not answer: {failure}"));
    run_repair(job, ctx, &rustup, &problem, dir)?;
    match check() {
        Ok(version) => {
            job.lock()
                .unwrap()
                .state.log
                .push("The Rust toolchain answers again.".into());
            Ok(Some(version))
        }
        Err(still) if crate::build::tools::disk_full(&still) => {
            job.lock().unwrap().state.log.push(still);
            Err(rust_drive_full())
        }
        Err(still) if crate::build::tools::download_failed(&still) => {
            job.lock().unwrap().state.log.push(still);
            Err(RUST_DOWNLOAD_FAILED.to_owned())
        }
        Err(still) => Err(match problem {
            crate::build::tools::ToolchainProblem::Broken(toolchain)
            | crate::build::tools::ToolchainProblem::NotInstalled(toolchain) => msg!(
                "Rust's toolchain {toolchain} is damaged and the repair did not work: {still}. Run `rustup toolchain uninstall {toolchain}` and then `rustup toolchain install {toolchain}` in a terminal, or reinstall Rust from rustup.rs, then press Install again."
            ),
            crate::build::tools::ToolchainProblem::NoDefault => msg!(
                "Rust's toolchain is damaged and the repair did not work: {still}. Run `rustup toolchain uninstall stable` and then `rustup default stable` in a terminal, or reinstall Rust from rustup.rs, then press Install again."
            ),
        }),
    }
}

/// rustc's `-vV` answer in `dir` (where a project's rust-toolchain.toml counts), or why it
/// did not answer: its error, or cargo's when cargo of the same toolchain is missing.
fn rustc_answers(dir: Option<&Path>) -> Result<String, String> {
    let mut rustc = crate::build::tools::rustc();
    rustc.arg("-vV");
    if let Some(dir) = dir {
        rustc.current_dir(dir);
    }
    hide_window(&mut rustc);
    let out = rustc
        .output()
        .map_err(|error| format!("could not start rustc: {error}"))?;
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if !out.status.success() {
        return Err(text.trim().to_owned());
    }
    // rustc can answer while cargo of the same toolchain is missing, from an install cut
    // short (#321): "the 'cargo.exe' binary … is not applicable to the '1.98.1-…'
    // toolchain". Only a toolchain problem counts: a cargo not found is the build's to say.
    let mut cargo = match dir {
        Some(dir) => crate::build::tools::cargo_for(dir),
        None => crate::build::tools::cargo(),
    };
    cargo.arg("-V");
    if let Some(dir) = dir {
        cargo.current_dir(dir);
    }
    hide_window(&mut cargo);
    if let Ok(out) = cargo.output() {
        let answer = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        if !out.status.success() && crate::build::tools::toolchain_problem(&answer).is_some() {
            return Err(answer);
        }
    }
    Ok(text)
}

/// Runs rustup's repair of `problem`: an uninstall that fails leaves its folder removed by
/// hand, so the install after it starts clean.
fn run_repair(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    rustup: &Path,
    problem: &crate::build::tools::ToolchainProblem,
    dir: Option<&Path>,
) -> Result<(), String> {
    for args in crate::build::tools::toolchain_repair(problem) {
        let mut rustup_command = Command::new(rustup);
        rustup_command.args(&args);
        if let Some(dir) = dir {
            rustup_command.current_dir(dir);
        }
        let result = run(job, ctx, &mut rustup_command);
        if args.get(1).map(String::as_str) == Some("uninstall") {
            // rustup can refuse to uninstall a toolchain whose manifest is gone: remove
            // its folder, so the install after it starts clean.
            if let (Err(_), Some(name), Some(toolchains)) = (
                &result,
                args.get(2),
                crate::build::tools::rustup_toolchains(),
            ) {
                let folder = toolchains.join(name);
                if folder.is_dir() {
                    job.lock().unwrap().state.log.push(format!(
                        "Removing the damaged toolchain folder {}",
                        folder.display()
                    ));
                    let _ = std::fs::remove_dir_all(&folder);
                }
            }
            continue;
        }
        if result.is_err() && job_log_shows_full_drive(job) {
            return Err(rust_drive_full());
        }
        result.map_err(|error| format!("Rust: {error}"))?;
    }
    Ok(())
}

/// What a Rust toolchain whose download broke off is told as (#416).
pub(crate) const RUST_DOWNLOAD_FAILED: &str = msg_str!("Rust could not download the toolchain this project needs: the connection to static.rust-lang.org broke off. Nothing on this PC is damaged. Check the internet connection (a VPN, proxy, firewall or antivirus can block the download), then press Install again.");
