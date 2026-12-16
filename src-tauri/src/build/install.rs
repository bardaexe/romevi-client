// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Install and Update: from git, a channel, a download, a release or a build found on this PC,
//! one at a time per folder.

use crate::app::job::Job;
use crate::app::run::run;
use crate::app::run::stage;
use crate::build::cargo::build_project;
use crate::build::download::run_download;
use crate::build::failures::cargo_folder_refused;
use crate::build::failures::drive_dropped;
use crate::build::failures::failed_build;
use crate::build::failures::FailedBuild;
use crate::build::failures::UPDATE_CODE_BROKEN;
use crate::build::git::clear_stale_git_locks;
use crate::build::git::init_submodules;
use crate::build::git::sparse_checkout;
use crate::build::output::cargo_workspace;
use crate::build::output::pick_flavour;
use crate::build::output::place_build_outputs;
use crate::build::rust::use_own_cargo_home;
use crate::build::source::channel::install_channel;
use crate::build::source::found::update_found;
use crate::build::source::from_release::install_from_release;
use crate::build::source::from_release::release_for;
use crate::build::source::link::install_from_download;
use crate::build::source::link::is_download;
use crate::build::source::repo_program::install_repo_program;
use crate::build::source::repo_program::repo_program;
use crate::core::dirs::project_data;
use crate::core::dirs::repo_dir;
use crate::core::dirs::shared_saves;
use crate::core::dirs::target_dir;
use crate::core::dirs::workspace;
use crate::core::notify::Ctx;
use crate::core::text::slug;
use crate::fix::diagnose;
use crate::fix::findings::apply_finding;
use crate::fix::fixers::cache::run_cache;
use crate::gamefiles::check::game_files_ok;
use crate::gamefiles::search::drive_connected;
use crate::platform::hide_window;
use crate::play::env::check_switches;
use crate::play::native_nvidia::starts_native;
use crate::play::plan::project_exe;
use crate::play::plan::Launch;
use crate::play::warm::ensure_replacements;
use crate::projects::installed::built_file;
use crate::projects::installed::installed_exe;
use crate::projects::installed::previous_dir;
use crate::projects::Project;
use crate::saves;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
/// Protect the active managed save before an update or rollback.
pub(crate) fn backup_before_port_change(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    operation: &str,
) -> Result<(), String> {
    if project.runs_standalone() {
        job.lock()
            .unwrap()
            .state
            .log
            .push("Standalone program: save location unknown; back up its saves manually.".into());
        return Ok(());
    }
    let data = project_data(&project.repo);
    if shared_saves().is_some() && !data.is_dir() {
        return Err(msg!(
            "Save backup failed: the shared saves folder is unavailable."
        ));
    }
    job.lock()
        .unwrap()
        .state
        .log
        .push("Checking active save before changing the build.".into());
    ctx.request_repaint();
    let line = match saves::before_change(&workspace(), &data, operation) {
        Ok(Some(path)) => format!("Verified save checkpoint: {}", path.display()),
        Ok(None) => "No active save files to back up.".into(),
        Err(error) => {
            return Err(msg!(
                "Stopped before changing build: save backup failed: {error}"
            ))
        }
    };
    job.lock().unwrap().state.log.push(line);
    ctx.request_repaint();
    Ok(())
}

/// Downloads `project` (or its newest version) and builds it, once; it stays
/// installed until the player updates it.
pub(crate) fn install(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    updating: bool,
    launch: &mut Launch,
) -> Result<(), String> {
    if let Some(channel) = crate::online::channels::of(&project.repo) {
        return install_channel(job, ctx, project, updating, channel);
    }
    if crate::online::channels::is_custom(&project.repo) {
        return Err(msg_str!(
            "Your custom build plays from its own folder: there is nothing to install. If the folder no longer holds a package, choose it again."
        )
        .into());
    }
    // A version picked in the Changes tab is for this install only (versions.rs).
    let _picked = crate::projects::versions::hold(&project.repo);
    // A build found on this PC is updated where it is, from its release.
    if let Some(exe) = launch.found_exe.clone() {
        return update_found(job, ctx, project, &exe, launch);
    }
    if updating && launch.save_protection {
        backup_before_port_change(job, ctx, project, "update")?;
    }
    let workspace_folder = workspace();
    make_repos_folder(&workspace_folder)?;
    // A download link: its file is downloaded and installed; a ZIP of source goes on to the
    // build below, with the link's version as what was built.
    let downloaded = if is_download(project) {
        match install_from_download(job, ctx, project, updating, launch)? {
            None => return Ok(()),
            Some(tag) => Some(tag),
        }
    } else {
        None
    };
    // A project installed from its release is updated from its release: its source, which the
    // launcher cannot build, is not downloaded again.
    if let Some(record) = crate::build::release::read(&target_dir(&project.repo))
        .filter(|r| r.kind != crate::build::release::Kind::Repo && downloaded.is_none())
    {
        let found = release_for(job, project, launch)?.ok_or_else(|| {
            format!(
                "This project was installed from its release {}, and its latest release has no download for this PC now.",
                record.tag
            )
        })?;
        return install_from_release(job, ctx, project, updating, found);
    }
    // Where the build being replaced runs from, read before the download changes anything.
    let replaced = updating.then(|| installed_exe(&project.repo));
    let dir = repo_dir(&project.repo);
    if downloaded.is_some() {
        // The download's source was put in its folder above.
    } else if project.is_source_archive() {
        // The source tree is already in its folder (imported from a ZIP): nothing to download.
        if !dir.is_dir() {
            return Err("the imported source folder is missing; import the ZIP again".into());
        }
    } else if dir.join(".git").is_dir() {
        update_checkout(job, ctx, project, &dir, &workspace_folder)?;
    } else {
        clone(job, ctx, project, &dir)?;
    }
    // A repo with one folder per card maker: keep only the folder for this PC's card. The
    // checkout remembers it, so updates and the build find that one workspace.
    if project.subdir().is_none() && dir.join(".git").is_dir() {
        if let Some(folder) = pick_flavour(&dir, launch.gpu_vendor)? {
            job.lock().unwrap().state.log.push(format!(
                "This repo has a version for each graphics card maker; building {folder} for this PC's card."
            ));
            sparse_checkout(job, ctx, &dir, &folder)?;
        }
    }
    // Source the launcher cannot build (no Rust, or a Tauri app missing what `tauri build`
    // makes): its release is installed instead when it has a download for this PC.
    let unbuildable = if project.is_source_archive() || downloaded.is_some() {
        None
    } else {
        crate::build::release::unbuildable(&dir)
    };
    if let Some(why) = &unbuildable {
        if install_unbuildable(job, ctx, project, updating, launch, &dir, why)? {
            return Ok(());
        }
    }
    if build_or_fall_back(
        job,
        ctx,
        project,
        launch,
        &dir,
        &replaced,
        unbuildable.is_some(),
    )? {
        return Ok(());
    }
    place_build_outputs(job, project);
    after_build(job, ctx, project, updating, launch);
    record_built(job, project, updating, &dir, downloaded.as_deref());
    Ok(())
}

/// Makes the install folder's `repos` folder; a drive that is gone is said as such.
fn make_repos_folder(workspace_folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(workspace_folder.join("repos")).map_err(|error| {
        // The install folder's drive is gone (an external one unplugged or dropping out).
        if !drive_connected(workspace_folder) || drive_dropped(&[error.to_string()]) {
            msg_str!("The drive with the install folder is not connected or not responding. Plug it back in (an external drive works best plugged straight into the PC), or choose an install folder on another drive in Settings › Storage. Then press Install again.").to_owned()
        } else {
            format!("cannot make {}: {error}", workspace_folder.display())
        }
    })
}

/// Updates `project`'s Git checkout in `dir`: fetches the version to install (from the mirror when
/// there is one), saves uncommitted edits as a patch, then resets to it.
fn update_checkout(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    dir: &Path,
    workspace_folder: &Path,
) -> Result<(), String> {
    stage(job, ctx, msg_str!("Downloading the new version"));
    clear_stale_git_locks(job, dir);
    let refspec = crate::projects::versions::refspec(&project.repo)
        .unwrap_or_else(|| project.branch.clone().unwrap_or_else(|| "HEAD".into()));
    // A mirrored project is fetched from its mirror: `origin` is still the GitHub repo
    // it was cloned from. The remote is left as it is, for when GitHub has it again.
    let from = project
        .listing
        .mirror
        .clone()
        .unwrap_or_else(|| "origin".into());
    run_download(
        job,
        ctx,
        || {
            let mut command = crate::build::tools::git();
            command
                .args(["fetch", "--progress", "--depth", "1", &from, &refspec])
                .current_dir(dir);
            command
        },
        || {},
    )?;
    if let Some(folder) = project.subdir() {
        sparse_checkout(job, ctx, dir, folder)?;
    }
    // Uncommitted edits in the folder are saved as a patch before the reset discards them.
    let patches_dir = workspace_folder.join("patches");
    match crate::build::patches::save(dir, &patches_dir, &slug(&project.repo)) {
        Ok(None) => {}
        Ok(Some(saved)) => {
            let mut j = job.lock().unwrap();
            j.state.log.push(format!(
                "Your uncommitted changes were saved to {} before the update.",
                saved.path.display()
            ));
            for (path, why) in &saved.skipped {
                j.state.log.push(format!(
                    "Could not read {path}, so its changes are not in the patch ({why}). Antivirus or another program may be holding it."
                ));
            }
            drop(j);
            if let Err(error) = crate::build::patches::rotate(
                &patches_dir,
                &slug(&project.repo),
                crate::build::patches::KEEP,
            ) {
                job.lock()
                    .unwrap()
                    .state
                    .log
                    .push(format!("Could not remove old patch files: {error}"));
            }
        }
        Err(error) => {
            return Err(format!(
                "The update stopped before the project folder was changed, because your uncommitted changes could not be saved to {}: {error}",
                patches_dir.display()
            ));
        }
    }
    run(
        job,
        ctx,
        crate::build::tools::git()
            .args(["reset", "--hard", "FETCH_HEAD"])
            .current_dir(dir),
    )?;
    init_submodules(job, ctx, dir)?;
    Ok(())
}

/// Clones `project` into `dir` (sparse when the project is one folder of its repo).
fn clone(job: &Arc<Mutex<Job>>, ctx: &Ctx, project: &Project, dir: &Path) -> Result<(), String> {
    let url = project.clone_url();
    stage(job, ctx, msg_str!("Downloading the project"));
    let existed = dir.exists();
    run_download(
        job,
        ctx,
        || {
            let mut command = crate::build::tools::git();
            command.args(["clone", "--progress", "--depth", "1"]);
            if project.subdir().is_some() {
                command.arg("--sparse");
            }
            if let Some(branch) = &project.branch {
                command.args(["--branch", branch]);
            }
            command.arg("--").arg(&url).arg(dir);
            command
        },
        // A failed clone can leave its half-made folder, which the next clone refuses.
        || {
            if !existed {
                let _ = std::fs::remove_dir_all(dir);
            }
        },
    )?;
    if let Some(folder) = project.subdir() {
        sparse_checkout(job, ctx, dir, folder)?;
    }
    init_submodules(job, ctx, dir)?;
    Ok(())
}

/// Source the launcher cannot build (`why`): its release, or a ready-made program in its
/// files, is installed instead. True when one was; false when the build should still be tried;
/// an error when nothing can be installed.
fn install_unbuildable(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    updating: bool,
    launch: &Launch,
    dir: &Path,
    why: &str,
) -> Result<bool, String> {
    job.lock()
        .unwrap()
        .state
        .log
        .push(format!("The launcher cannot build this project: {why}."));
    let lookup_failed = match release_for(job, project, launch) {
        Ok(Some(found)) => {
            return install_from_release(job, ctx, project, updating, found).map(|()| true)
        }
        Ok(None) => None,
        Err(error) => {
            job.lock()
                .unwrap()
                .state
                .log
                .push(format!("Could not look at its release: {error}"));
            Some(error)
        }
    };
    // GitHub took the project down (#369): that one fact is what the player needs, not
    // why its files cannot be built.
    let taken_down = lookup_failed
        .as_deref()
        .is_some_and(|error| error == crate::build::release::TAKEN_DOWN);
    let taken_down_error = || {
        String::from(if updating {
            crate::build::release::TAKEN_DOWN
        } else {
            crate::build::release::TAKEN_DOWN_INSTALL
        })
    };
    match cargo_workspace(dir) {
        Err(error) => {
            // Last, a ready-made program in the repo's own files (RAZDA4A-XEN ships its exe).
            if let Some(program) = repo_program(project, dir) {
                return install_repo_program(job, ctx, project, updating, dir, &program)
                    .map(|()| true);
            }
            if taken_down {
                return Err(taken_down_error());
            }
            return Err(format!(
                "{error} Its GitHub release has no download for this PC either, and its files have no program for this PC."
            ));
        }
        // A Tauri app missing what only its release has: building it can only fail with
        // Tauri's "resource path doesn't exist" (#262, #286, #291). Say why instead.
        Ok(_) if why.contains("Tauri app") => {
            if taken_down {
                return Err(taken_down_error());
            }
            return Err(match lookup_failed {
                Some(error) => format!(
                    "The launcher cannot build this project ({why}), and its GitHub release could not be read: {error}. Press Install again in a few minutes."
                ),
                None => format!(
                    "The launcher cannot build this project ({why}), and its GitHub release has no download for this PC."
                ),
            });
        }
        Ok(_) => {}
    }
    Ok(false)
}

/// Builds `project` in `dir`, keeping the build it replaces (`replaced`, on an update) so a failed
/// build can be put back. A failed build tries Cargo's folder once more, then the release when
/// the cause may be the project's code. True when the release was installed instead.
fn build_or_fall_back(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    launch: &Launch,
    dir: &Path,
    replaced: &Option<PathBuf>,
    unbuildable: bool,
) -> Result<bool, String> {
    let updating = replaced.is_some();
    stage(
        job,
        ctx,
        msg_str!("Building (the first time takes several minutes)"),
    );
    let target = target_dir(&project.repo);
    // An update keeps the build it replaces, so a failed build can be put back (previous.rs).
    let previous = previous_dir(&project.repo);
    let kept = match replaced {
        Some(old) => {
            crate::build::previous::keep_for_update(old, &built_file(&project.repo), &previous)?
        }
        None => false,
    };
    let mut built = build_project(
        job,
        ctx,
        project,
        dir,
        &target,
        launch.verbose,
        launch.diagnostics,
    );
    // Windows refused Cargo's download folder (#246): once more with the launcher's own.
    if built.is_err()
        && crate::build::tools::cargo_home_override().is_none()
        && cargo_folder_refused(&job.lock().unwrap().state.log)
    {
        use_own_cargo_home(job);
        stage(
            job,
            ctx,
            msg_str!("Building again with the launcher's own Cargo folder"),
        );
        built = build_project(
            job,
            ctx,
            project,
            dir,
            &target,
            launch.verbose,
            launch.diagnostics,
        );
    }
    if let Err(error) = built {
        let mut old_back = false;
        if replaced.is_some() {
            match crate::build::previous::restore_failed(&previous) {
                Ok(()) => old_back = kept,
                Err(restore) => job
                    .lock()
                    .unwrap()
                    .state
                    .log
                    .push(format!("Could not put the old version back: {restore}")),
            }
        }
        let next = failed_build(
            &error,
            old_back,
            unbuildable,
            &job.lock().unwrap().state.log,
        );
        match next {
            FailedBuild::KeepOld => return Err(UPDATE_CODE_BROKEN.to_owned()),
            FailedBuild::Stop => return Err(error),
            FailedBuild::TryRelease(why) => {
                // The build's own explanation first, so a cause on this PC is still seen.
                let mut job = job.lock().unwrap();
                job.state.log.push(format!("The build failed: {error}"));
                job.state.log.push(why.to_owned());
            }
        }
        match release_for(job, project, launch) {
            Ok(Some(found)) => {
                return install_from_release(job, ctx, project, updating, found).map(|()| true)
            }
            Ok(None) => {}
            Err(lookup) => job
                .lock()
                .unwrap()
                .state
                .log
                .push(format!("Could not look at its release: {lookup}")),
        }
        return Err(error);
    }
    Ok(false)
}

/// What a new build needs before its first Play: its replacement shaders, then the preflight
/// fixes that are quick (the D3D12 Agility files and the like). A failure here is logged; Play
/// tries again.
fn after_build(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    updating: bool,
    launch: &mut Launch,
) {
    // A build of a runtime without its compiled replacement shaders (a source without them)
    // takes them from its author's ready-made package now; Play tries again if this fails.
    if let Some((profile, exe)) = project_exe(project)
        .ok()
        .and_then(|exe| crate::play::profile::for_program(&exe).map(|profile| (profile, exe)))
    {
        if let Err(error) = ensure_replacements(job, ctx, project, profile, &exe) {
            job.lock()
                .unwrap()
                .state
                .log
                .push(error.reason().to_owned());
        }
    }
    // The runtime loads Microsoft's D3D12 Agility files from D3D12\ next to its exe. Put them
    // there now and check them, so the new build is playable as soon as it finishes.
    // Other Rust programs need none of that.
    let runtime = project_exe(project)
        .ok()
        .filter(|exe| !project.runs_standalone() || diagnose::exe_names_agility(exe));
    if let Some(exe) = runtime {
        let data = project_data(&project.repo);
        let cache = run_cache(&project.repo, &launch.game_dir);
        let check = diagnose::Check {
            exe: &exe,
            game_dir: &launch.game_dir,
            repo_dir: &repo_dir(&project.repo),
            data: &data,
            cache: &cache,
            last_log: &[],
            switches: &check_switches(launch, starts_native(&exe, launch)),
            installed: true,
            game_ok: game_files_ok(&launch.game_dir),
            unplugged: !drive_connected(&launch.game_dir),
            slow: false,
            free_bytes: None,
            gpu: launch.gpu_vendor,
            hardware: Some(&launch.hardware),
            // No game output is read here.
            commit_fix: diagnose::CommitFix::default(),
        };
        for finding in
            diagnose::preflight_with_permissions(&check, !updating || launch.save_protection)
        {
            if finding.heavy {
                continue;
            }
            match apply_finding(job, ctx, project, launch, &exe, &finding) {
                Ok(Some(done)) => job
                    .lock()
                    .unwrap()
                    .state
                    .log
                    .push(format!("Fixed after building: {done}")),
                Ok(None) => {}
                Err(error) => job.lock().unwrap().state.log.push(format!(
                    "Could not fix it after building: {error}. Play tries again before starting."
                )),
            }
            ctx.request_repaint();
        }
    }
}

/// Records what was built: the commit, `source` for a source tree, or the download's version.
fn record_built(
    job: &Arc<Mutex<Job>>,
    project: &Project,
    updating: bool,
    dir: &Path,
    downloaded: Option<&str>,
) {
    let target = target_dir(&project.repo);
    // The commit built; a source tree has none, so it is marked as built from its ZIP.
    let stamp = if project.is_source_archive() {
        Some("source".to_owned())
    } else if let Some(tag) = downloaded {
        Some(tag.to_owned())
    } else {
        let mut command = crate::build::tools::git();
        command.args(["rev-parse", "HEAD"]).current_dir(dir);
        hide_window(&mut command);
        command
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
    };
    if let Some(stamp) = stamp {
        let record = std::fs::write(built_file(&project.repo), stamp).and_then(|_| {
            crate::projects::build_activity::BuildActivity::record_build(&target, updating)
        });
        if let Err(error) = record {
            job.lock()
                .unwrap()
                .state
                .log
                .push(format!("Could not record the update: {error}"));
        }
    }
}

/// Whether installing or updating `project` may compile it. A release's download, or a download
/// link's program, compiles nothing. A download link not installed before is taken as a
/// program; if it turns out to be a ZIP of source, its build still waits for [`BUILD_SLOT`].
pub(crate) fn may_compile(project: &Project) -> bool {
    if project.local_exe.is_some() {
        return false;
    }
    match crate::build::release::read(&target_dir(&project.repo)) {
        Some(record) => matches!(
            record.kind,
            crate::build::release::Kind::Repo | crate::build::release::Kind::Source
        ),
        None => !is_download(project),
    }
}

/// One build at a time (#334). Builds side by side share rustup's toolchains folder, which
/// rustup does not lock: forks pin the same toolchain in rust-toolchain.toml, so when it is
/// new, both builds' rustup install it into the same folder at once, and a build whose
/// `rustc -vV` meets the half-made one "repairs" it (uninstall, install again) under the
/// other build's compiler. Two release builds at once also need twice the memory.
/// Held from getting Rust ready to the end of Cargo's build; downloads do not wait for it.
pub(crate) static BUILD_SLOT: Mutex<()> = Mutex::new(());

/// Takes [`BUILD_SLOT`], saying so on the job while another build holds it.
pub(crate) fn build_slot(job: &Arc<Mutex<Job>>, ctx: &Ctx) -> std::sync::MutexGuard<'static, ()> {
    match BUILD_SLOT.try_lock() {
        Ok(slot) => return slot,
        // A build that panicked left nothing half-done that the lock guards.
        Err(std::sync::TryLockError::Poisoned(slot)) => return slot.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => {}
    }
    let stage_before = job.lock().unwrap().state.stage.clone();
    stage(job, ctx, msg_str!("Waiting for the other build to finish"));
    let slot = BUILD_SLOT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    stage(job, ctx, &stage_before);
    slot
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::failures::PROJECT_CODE_BROKEN;
    use crate::build::uninstall::rollback;
    use crate::core::dirs::set_install_dir;
    #[cfg(test)]
    use crate::play::plan::test_launch;
    #[cfg(test)]
    use crate::projects::model::test_project;
    use std::process::Command;

    #[test]
    fn a_build_broken_upstream_falls_back_to_the_release_or_keeps_the_earlier_build() {
        let none: Vec<String> = Vec::new();
        // Install: the project's release is tried.
        assert!(matches!(
            failed_build(PROJECT_CODE_BROKEN, false, false, &none),
            FailedBuild::TryRelease(_)
        ));
        // Update with the earlier build put back: that build stays, the release is not fetched.
        assert_eq!(
            failed_build(PROJECT_CODE_BROKEN, true, false, &none),
            FailedBuild::KeepOld
        );
        // The release was already looked for before the build: not twice.
        assert_eq!(
            failed_build(PROJECT_CODE_BROKEN, false, true, &none),
            FailedBuild::Stop
        );
        // A cause on this PC (the drive filled up, missing tools) tries the release too.
        assert!(matches!(
            failed_build("The drive is full", false, false, &none),
            FailedBuild::TryRelease(_)
        ));
        assert!(matches!(
            failed_build("The drive is full", true, false, &none),
            FailedBuild::TryRelease(_)
        ));
        // ...but not twice when it was looked for before the build.
        assert_eq!(
            failed_build("The drive is full", false, true, &none),
            FailedBuild::Stop
        );
        // Tauri's build missing its bundled files still tries the release, update or not.
        let tauri = vec!["resource path `x` doesn't exist".to_owned()];
        assert!(matches!(
            failed_build("cargo ended with exit code: 101", true, false, &tauri),
            FailedBuild::TryRelease(_)
        ));
    }

    #[test]
    fn build_changes_only_read_the_active_save_when_enabled() {
        // Install and shared save folders are process-wide settings.
        const CHILD: &str = "ROMEVI_TEST_SAVE_PROTECTION";
        if std::env::var_os(CHILD).is_none() {
            let root =
                std::env::temp_dir().join(format!("romevi-save-opt-in-{}", std::process::id()));
            std::fs::create_dir(&root).unwrap();
            let result = Command::new(std::env::current_exe().unwrap())
                .env(CHILD, &root)
                .args([
                    "--exact",
                    "build::install::tests::build_changes_only_read_the_active_save_when_enabled",
                    "--nocapture",
                ])
                .output()
                .unwrap();
            std::fs::remove_dir_all(root).unwrap();
            assert!(
                result.status.success()
                    && String::from_utf8_lossy(&result.stdout).contains("1 passed"),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            return;
        }
        let root = PathBuf::from(std::env::var_os(CHILD).unwrap());
        set_install_dir(root.to_str().unwrap());
        let project = Project {
            repo: "archive://fixture".into(),
            ..test_project()
        };
        let data = project_data(&project.repo);
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("active-save"), b"invalid").unwrap();
        let ctx = Ctx::new(|| {});
        let job = Arc::new(Mutex::new(Job::default()));
        let mut launch = test_launch(root.join("no-game"));
        for enabled in [false, true] {
            launch.save_protection = enabled;
            let update = install(&job, &ctx, &project, true, &mut launch).unwrap_err();
            let revert = rollback(&job, &ctx, &project, enabled).unwrap_err();
            if enabled {
                assert!(update.contains("Invalid active save profile"), "{update}");
                assert_eq!(update, revert);
            } else {
                assert!(
                    update.contains("imported source folder is missing"),
                    "{update}"
                );
                assert_eq!(revert, "No previous build is kept for this project.");
            }
        }
        assert!(!root.join("checkpoints").exists());
    }
}
