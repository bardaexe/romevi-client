// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Installing the build tools a project needs: Visual Studio's C++ parts, winget, or by hand.

use crate::app::job::Job;
use crate::app::run::run;
use crate::app::run::stage;
use crate::build::install::install;
use crate::build::rust::repair_rust_toolchain;
use crate::core::dirs::target_dir;
use crate::core::notify::Ctx;
use crate::platform::hide_window;
use crate::play::plan::project_exe;
use crate::play::plan::Launch;
use crate::projects::installed::installed_exe;
use crate::projects::installed::project_installed;
use crate::projects::Project;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::Mutex;

/// Seconds to wait for an installer that refused to start to show its window anyway.
const INSTALLER_START_SECS: u64 = 5;
/// Seconds to wait for the player to finish Apple's Command Line Tools installer.
const APPLE_INSTALLER_SECS: u64 = 900;
/// Seconds to wait for the Visual Studio Installer's own window to finish adding the tools.
const VS_INSTALLER_SECS: u64 = 600;

// The Visual Studio Installer's exit codes, from Microsoft's table
// (learn.microsoft.com/visualstudio/install/use-command-line-parameters-to-install-visual-studio,
// "Error codes").
/// Done; a restart of Windows is needed to finish.
const VS_DONE_RESTART_NEEDED: i32 = 3010;
/// Operation was blocked: the computer does not meet the requirements.
const VS_BLOCKED: i32 = 5007;
/// The Visual Studio Installer is already running.
const VS_INSTALLER_OPEN: i32 = 1001;
/// Visual Studio processes are running.
const VS_RUNNING: i32 = 1003;
/// Visual Studio processes are running (another code for it).
const VS_RUNNING_TOO: i32 = 8006;
/// Another installation is running.
const ANOTHER_INSTALL_RUNNING: i32 = 1618;
/// Windows' elevation was required and not given.
const ELEVATION_REQUIRED: i32 = 740;
/// The player cancelled.
const USER_CANCELLED: i32 = 1602;
/// The operation was cancelled.
const OPERATION_CANCELLED: i32 = 5004;
/// The process was ended by Ctrl+C (`0xC000013A`).
const ENDED_BY_CTRL_C: i32 = -1073741510;
/// This version of Windows is not supported.
const WINDOWS_NOT_SUPPORTED: i32 = 8010;
/// Microsoft's servers could not be reached (`0xC0005291`).
const NO_NETWORK: i32 = -1073720687;

/// Installs the missing build tools with the system's own installer and looks again.
pub(crate) fn install_missing_tools(job: &Arc<Mutex<Job>>, ctx: &Ctx) -> Result<(), String> {
    let mut have = crate::build::tools::detect();
    if have.ready() {
        return Ok(());
    }
    // rustup is there but cargo does not answer: no default toolchain (#183, a Linux
    // distribution's rustup, #189) or a damaged one (#163). rustup repairs it; no installer.
    if have.cargo.is_none() && crate::build::tools::rustup().is_some() {
        repair_rust_toolchain(job, ctx, None)?;
        have = crate::build::tools::detect();
        if have.ready() {
            return Ok(());
        }
    }
    // Visual Studio is there without the C++ libraries or the Windows SDK (#268, #87):
    // its own installer adds them; winget would report the Build Tools as installed.
    if !have.clt {
        let missing = crate::platform::build_tools_missing();
        if !missing.is_empty() {
            job.lock().unwrap().state.log.push(format!(
                "The C++ build tools are missing: {}.",
                missing.join(", ")
            ));
        }
        if let Some((installer, arguments)) = crate::platform::build_tools_modify() {
            let failure = add_build_tools_parts(job, ctx, &installer, &arguments);
            have = crate::build::tools::detect();
            if have.ready() {
                return Ok(());
            }
            // #342: only the C++ parts are missing and Visual Studio's own installer refused
            // to add them. winget cannot add parts to an installed Visual Studio either, so
            // its absence is not the reason: say what the installer's code means.
            if let Some(failure) = failure {
                if have.git.is_some() && have.cargo.is_some() {
                    return Err(failure);
                }
            }
        }
    }
    let steps = crate::build::tools::install_steps(&have);
    if steps.is_empty() && cfg!(all(unix, not(target_os = "macos"))) {
        return Err(crate::build::tools::LINUX_PACKAGES_HINT.to_string());
    }
    if !crate::build::tools::has_manager() {
        return Err(install_by_hand());
    }
    for step in steps {
        let what = step.what;
        stage(job, ctx, &msg!("Installing {what} (this can take a while)"));
        if step.program == "winget" {
            install_with_winget(job, ctx, what, &step.args)?;
            if what == crate::build::tools::BUILD_TOOLS {
                add_cpp_tools_to_visual_studio(job, ctx);
            }
            continue;
        }
        let mut command = Command::new(step.program);
        command.args(&step.args);
        if let Err(error) = run(job, ctx, &mut command) {
            // `xcode-select --install` refuses when it thinks the tools are there (a
            // Command Line Tools folder left by an old or moved Xcode): no window opens.
            if !step.opens_installer {
                return Err(format!("{what}: {error}"));
            }
            if !crate::build::tools::wait_until_installed(what, INSTALLER_START_SECS) {
                return Err(format!(
                    "{what}: the installer did not start ({error}). In Terminal run `sudo xcode-select --reset`, then `xcode-select --install`, finish Apple's installer and press Install again."
                ));
            }
            continue;
        }
        if step.opens_installer {
            // Apple's installer returns at once and asks the player in its own window;
            // wait for the tools to answer rather than for the command.
            stage(
                job,
                ctx,
                msg_str!("Waiting for the Command Line Tools installer"),
            );
            if !crate::build::tools::wait_until_installed(what, APPLE_INSTALLER_SECS) {
                return Err(msg!(
                    "the {what} installer was not finished (its window may still be open). Run Install missing tools again when it is."
                ));
            }
        }
    }
    // Rustup can be present while its stable toolchain is not, and then cargo never appears.
    if crate::build::tools::detect().cargo.is_none() && crate::build::tools::rustup().is_some() {
        repair_rust_toolchain(job, ctx, None)?;
    }
    // Every installer ran and Visual Studio still lacks a part (winget says the Build Tools are
    // installed, #303): name the parts, so the player can add them in its installer.
    let missing = crate::platform::build_tools_missing();
    if !missing.is_empty() && !crate::build::tools::detect().clt {
        let parts = missing.join(", ");
        return Err(msg!(
            "The C++ build tools are still missing {parts}. Open the Visual Studio Installer, press Modify on your Visual Studio, add them under Individual components, then press Install missing tools again."
        ));
    }
    // On Linux the launcher installs only Rust (with curl or wget); Git and the C
    // compiler need the system's package manager, so say what to run when a tool is
    // still missing.
    if cfg!(all(unix, not(target_os = "macos"))) {
        let now = crate::build::tools::detect();
        if !now.ready() {
            return Err(crate::build::tools::LINUX_PACKAGES_HINT.to_string());
        }
    }
    Ok(())
}

/// Adds the missing C++ tools to the Visual Studio install on this PC with its own installer
/// (Windows asks for permission). A failure is logged and returned as what to do; the
/// look-again decides.
pub(crate) fn add_build_tools_parts(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    installer: &Path,
    arguments: &str,
) -> Option<String> {
    let what = crate::build::tools::BUILD_TOOLS;
    stage(job, ctx, &msg!("Installing {what} (this can take a while)"));
    job.lock().unwrap().state.log.push(format!(
        "Visual Studio is installed without the C++ libraries or the Windows SDK; adding them: {} {arguments}",
        installer.display()
    ));
    match crate::platform::run_setup(installer, arguments) {
        Ok(0 | VS_DONE_RESTART_NEEDED) => {
            // The installer can hand the work to its own window and return first.
            if !crate::build::tools::wait_until_installed(what, VS_INSTALLER_SECS) {
                job.lock().unwrap().state.log.push(
                    "The Visual Studio Installer finished, but the C++ libraries or the Windows SDK are still missing.".into(),
                );
            }
            None
        }
        Ok(code) => {
            job.lock().unwrap().state.log.push(format!(
                "The Visual Studio Installer ended with code {code}."
            ));
            Some(vs_installer_failure(code))
        }
        Err(error) => {
            job.lock().unwrap().state.log.push(format!(
                "Could not start the Visual Studio Installer: {error}"
            ));
            None
        }
    }
}

/// What the Visual Studio Installer's exit code means for the player, by Microsoft's table
/// (learn.microsoft.com/visualstudio/install/use-command-line-parameters-to-install-visual-studio,
/// "Error codes"). 5007 is "Operation was blocked - the computer does not meet the
/// requirements" (#342).
pub(crate) fn vs_installer_failure(code: i32) -> String {
    let reason = match code {
        VS_BLOCKED => msg_str!(
            "it refused the change because this PC does not meet one of its requirements (a restart Windows is still waiting for can cause this). Restart Windows, then press Fix and verify again. If it refuses again, open the Visual Studio Installer and press Modify on your Visual Studio: it shows what is missing."
        ),
        VS_INSTALLER_OPEN => msg_str!(
            "the Visual Studio Installer is already open. Close it, then press Fix and verify again."
        ),
        VS_RUNNING | VS_RUNNING_TOO => msg_str!(
            "Visual Studio is open. Close it, then press Fix and verify again."
        ),
        ANOTHER_INSTALL_RUNNING => msg_str!(
            "another installation is running. Let it finish (or restart Windows), then press Fix and verify again."
        ),
        ELEVATION_REQUIRED | USER_CANCELLED | OPERATION_CANCELLED | ENDED_BY_CTRL_C => msg_str!(
            "the change was cancelled, or Windows' permission prompt was declined. Press Fix and verify again and choose Yes when Windows asks."
        ),
        WINDOWS_NOT_SUPPORTED => msg_str!(
            "this version of Windows is not supported by that Visual Studio. Update Windows, then press Fix and verify again."
        ),
        NO_NETWORK => msg_str!(
            "it could not reach Microsoft's servers. Check the internet connection, then press Fix and verify again."
        ),
        _ => msg_str!(
            "open the Visual Studio Installer, press Modify on your Visual Studio, add Desktop development with C++, then press Fix and verify again. Its logs (dd_setup files in %TEMP%) say what failed."
        ),
    };
    msg!("The Visual Studio Installer could not add the C++ build tools (code {code}): {reason}")
}

/// One winget install. "Already installed" and "restart to finish" are not failures (the
/// look-again decides); a refused permission prompt or a busy Windows Installer stops with
/// what to do; anything else refreshes winget's package list and tries once more.
pub(crate) fn install_with_winget(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    what: &str,
    args: &[String],
) -> Result<(), String> {
    let log = |line: String| job.lock().unwrap().state.log.push(line);
    let settled = |error: &str| -> Option<Result<(), String>> {
        use crate::build::tools::WingetOutcome::*;
        match crate::build::tools::winget_outcome(error) {
            AlreadyInstalled => {
                log(format!("{what} is already installed; checking it."));
                Some(Ok(()))
            }
            RestartToFinish => {
                log(format!(
                    "{what} is installed; Windows asks for a restart to finish ({error})."
                ));
                Some(Ok(()))
            }
            Cancelled => Some(Err(format!(
                "{what}: the install was cancelled, or Windows' permission prompt was declined ({error}). Press Install again and choose Yes when Windows asks."
            ))),
            Blocked => Some(Err(format!(
                "{what}: another installation is running, or Windows needs a restart first ({error}). Let it finish (or restart Windows), then press Install again."
            ))),
            Failed => None,
        }
    };
    let mut command = Command::new("winget");
    command.args(args);
    let error = match run(job, ctx, &mut command) {
        Ok(()) => return Ok(()),
        Err(error) => error,
    };
    if let Some(result) = settled(&error) {
        return result;
    }
    log(format!("{what}: winget failed ({error}); retrying once."));
    stage(
        job,
        ctx,
        "Resetting winget's package list, then trying again",
    );
    // `source update` needs no administrator; `source reset` does, so it is the fallback.
    let mut update = Command::new("winget");
    update.args(["source", "update"]);
    if run(job, ctx, &mut update).is_err() {
        let mut reset = Command::new("winget");
        reset.args(["source", "reset", "--force"]);
        let _ = run(job, ctx, &mut reset);
    }
    let mut again = Command::new("winget");
    again.args(args);
    let error = match run(job, ctx, &mut again) {
        Ok(()) => return Ok(()),
        Err(error) => error,
    };
    settled(&error).unwrap_or_else(|| {
        Err(format!(
            "{what}: {error}. Install {what} by hand from {} and press Fix again.",
            crate::build::tools::manual_install_page(what)
        ))
    })
}

/// Adds the C++ tools and the Windows SDK to a Visual Studio install that is already there,
/// when winget's install left them missing: winget only answers "no newer version" for an
/// installed Build Tools and never adds the components (#87, #208). Nothing happens without
/// a Visual Studio install (and off Windows).
pub(crate) fn add_cpp_tools_to_visual_studio(job: &Arc<Mutex<Job>>, ctx: &Ctx) {
    if crate::platform::build_tools_installed() {
        return;
    }
    if let Some((installer, arguments)) = crate::platform::build_tools_modify() {
        let _ = add_build_tools_parts(job, ctx, &installer, &arguments);
    }
}

/// What to install by hand, on this system.
pub(crate) fn install_by_hand() -> String {
    #[cfg(windows)]
    {
        "winget (the Windows package manager) is not on this PC. Install them by hand: git-scm.com, rustup.rs and the Visual Studio Build Tools (Desktop development with C++).".into()
    }
    #[cfg(target_os = "macos")]
    {
        "Install them by hand: `xcode-select --install` in Terminal, then GitHub Desktop or Homebrew's git, then rustup from rustup.rs.".into()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        crate::build::tools::LINUX_PACKAGES_HINT.into()
    }
}

pub(crate) fn fix_tools(job: &Arc<Mutex<Job>>, ctx: &Ctx) -> Result<String, String> {
    install_missing_tools(job, ctx)?;
    let have = crate::build::tools::detect();
    if have.ready() {
        Ok(format!(
            "Git, Rust and the {} are installed and answer{}. The installed git is {}.",
            crate::build::tools::BUILD_TOOLS,
            if cfg!(windows) { "" } else { " on this Mac" },
            crate::build::tools::git_version().unwrap_or_else(|| "git".into())
        ))
    } else {
        let missing = have.missing();
        Err(format!(
            "these tools still do not answer: {}. {}",
            missing.join(", "),
            crate::build::tools::by_hand_hint(&missing)
        ))
    }
}

pub(crate) fn fix_build(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    launch: &mut Launch,
) -> Result<String, String> {
    if project_exe(project).is_ok() {
        return Ok("The build and its program are still there.".into());
    }
    stage(job, ctx, msg_str!("Rebuilding the missing program"));
    install(job, ctx, project, project_installed(&project.repo), launch)?;
    // The build just ran, so a missing program is not "not installed": the file is gone
    // (antivirus often removes a new program) or the build left it elsewhere.
    let expected = installed_exe(&project.repo);
    let found = project_exe(project).map_err(|_| {
        format!(
            "The build finished, but its program is not at {}. Check whether antivirus removed it, then press Fix and verify again.",
            expected.display()
        )
    })?;
    // A release's program is a finished app: started with --version, it would open.
    if crate::build::release::read(&target_dir(&project.repo)).is_some() {
        return Ok(format!(
            "Installed again from its release: {}.",
            found.display()
        ));
    }
    let (exe, _) = crate::platform::program_for(&found);
    let mut command = Command::new(&exe);
    command.arg("--version");
    hide_window(&mut command);
    let answers = command.output().is_ok_and(|out| out.status.success());
    if !answers {
        return Err(format!(
            "{} was rebuilt but did not answer --version.",
            exe.display()
        ));
    }
    Ok(format!(
        "Rebuilt and checked that {} answers.",
        exe.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_visual_studio_installers_codes_say_what_to_do() {
        // #342: "The Visual Studio Installer ended with code 5007." was followed by "winget is
        // not on this PC", which was not why the C++ parts stayed missing.
        let blocked = vs_installer_failure(5007);
        assert!(blocked.contains("code 5007"));
        assert!(blocked.contains("Restart Windows"));
        assert!(!blocked.contains("winget"));
        assert!(vs_installer_failure(8006).contains("Visual Studio is open"));
        assert!(vs_installer_failure(1618).contains("another installation"));
        assert!(vs_installer_failure(1).contains("dd_setup"));
    }
}
