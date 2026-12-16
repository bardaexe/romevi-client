// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Install and Update: from git, a channel, a download, a release or a build found on this PC,
//! one at a time per folder.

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
use crate::build::uninstall::remove_tree_forcibly;
use crate::build_activity;
use crate::build_zip;
use crate::core::dirs::project_data;
use crate::core::dirs::repo_dir;
use crate::core::dirs::shared_saves;
use crate::core::dirs::target_dir;
use crate::core::dirs::workspace;
use crate::core::notify::Ctx;
use crate::core::text::slug;
use crate::diagnose;
use crate::fix::cache::run_cache;
use crate::fix::findings::apply_finding;
use crate::gamefiles::check::game_files_ok;
use crate::gamefiles::search::drive_connected;
use crate::launcher::run;
use crate::launcher::stage;
use crate::launcher::Job;
use crate::patches;
use crate::platform::hide_window;
use crate::play::env::check_switches;
use crate::play::native_nvidia::starts_native;
use crate::play::plan::project_exe;
use crate::play::plan::Launch;
use crate::play::warm::ensure_replacements;
use crate::play::warm::is_victory_fork;
use crate::previous;
use crate::projects::installed::archive_hash_file;
use crate::projects::installed::build_version_file;
use crate::projects::installed::built_file;
use crate::projects::installed::installed_exe;
use crate::projects::installed::previous_dir;
use crate::projects::installed::record_rust_install;
use crate::projects::installed::rust_install_file;
use crate::projects::installed::RustInstall;
use crate::projects::links::repo_link_parts;
use crate::projects::Project;
use crate::release;
use crate::saves;
use crate::tools;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
/// Protect the active managed save before an update or rollback.
pub(crate) fn backup_before_port_change(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    operation: &str,
) -> Result<(), String> {
    if p.runs_standalone() {
        job.lock()
            .unwrap()
            .state
            .log
            .push("Standalone program: save location unknown; back up its saves manually.".into());
        return Ok(());
    }
    let data = project_data(&p.repo);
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

/// Downloads `p` (or its newest version) and builds it, once; it stays
/// installed until the player updates it.
pub(crate) fn install(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    updating: bool,
    l: &mut Launch,
) -> Result<(), String> {
    if let Some(channel) = crate::romevi::channels::of(&p.repo) {
        return install_channel(job, ctx, p, updating, channel);
    }
    if crate::romevi::channels::is_custom(&p.repo) {
        return Err(msg_str!(
            "Your custom build plays from its own folder: there is nothing to install. If the folder no longer holds a package, choose it again."
        )
        .into());
    }
    // A version picked in the Changes tab is for this install only (versions.rs).
    let _picked = crate::versions::hold(&p.repo);
    // A build found on this PC is updated where it is, from its release.
    if let Some(exe) = l.found_exe.clone() {
        return update_found(job, ctx, p, &exe, l);
    }
    if updating && l.save_protection {
        backup_before_port_change(job, ctx, p, "update")?;
    }
    let ws = workspace();
    std::fs::create_dir_all(ws.join("repos")).map_err(|e| {
        // The install folder's drive is gone (an external one unplugged or dropping out).
        if !drive_connected(&ws) || drive_dropped(&[e.to_string()]) {
            msg_str!("The drive with the install folder is not connected or not responding. Plug it back in (an external drive works best plugged straight into the PC), or choose an install folder on another drive in Settings › Storage. Then press Install again.").to_owned()
        } else {
            format!("cannot make {}: {e}", ws.display())
        }
    })?;
    // A download link: its file is downloaded and installed; a ZIP of source goes on to the
    // build below, with the link's version as what was built.
    let downloaded = if is_download(p) {
        match install_from_download(job, ctx, p, updating, l)? {
            None => return Ok(()),
            Some(tag) => Some(tag),
        }
    } else {
        None
    };
    // A project installed from its release is updated from its release: its source, which the
    // launcher cannot build, is not downloaded again.
    if let Some(record) = release::read(&target_dir(&p.repo))
        .filter(|r| r.kind != release::Kind::Repo && downloaded.is_none())
    {
        let found = release_for(job, p, l)?.ok_or_else(|| {
            format!(
                "This project was installed from its release {}, and its latest release has no download for this PC now.",
                record.tag
            )
        })?;
        return install_from_release(job, ctx, p, updating, found);
    }
    // Where the build being replaced runs from, read before the download changes anything.
    let replaced = updating.then(|| installed_exe(&p.repo));
    let dir = repo_dir(&p.repo);
    let url = p.clone_url();
    if downloaded.is_some() {
        // The download's source was put in its folder above.
    } else if p.is_source_archive() {
        // The source tree is already in its folder (imported from a ZIP): nothing to download.
        if !dir.is_dir() {
            return Err("the imported source folder is missing; import the ZIP again".into());
        }
    } else if dir.join(".git").is_dir() {
        stage(job, ctx, msg_str!("Downloading the new version"));
        clear_stale_git_locks(job, &dir);
        let refspec = crate::versions::refspec(&p.repo)
            .unwrap_or_else(|| p.branch.clone().unwrap_or_else(|| "HEAD".into()));
        // A mirrored project is fetched from its mirror: `origin` is still the GitHub repo
        // it was cloned from. The remote is left as it is, for when GitHub has it again.
        let from = p.listing.mirror.clone().unwrap_or_else(|| "origin".into());
        run_download(
            job,
            ctx,
            || {
                let mut c = tools::git();
                c.args(["fetch", "--progress", "--depth", "1", &from, &refspec])
                    .current_dir(&dir);
                c
            },
            || {},
        )?;
        if let Some(folder) = p.subdir() {
            sparse_checkout(job, ctx, &dir, folder)?;
        }
        // Uncommitted edits in the folder are saved as a patch before the reset discards them.
        let patches_dir = ws.join("patches");
        match patches::save(&dir, &patches_dir, &slug(&p.repo)) {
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
                if let Err(error) = patches::rotate(&patches_dir, &slug(&p.repo), patches::KEEP) {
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
            tools::git()
                .args(["reset", "--hard", "FETCH_HEAD"])
                .current_dir(&dir),
        )?;
        init_submodules(job, ctx, &dir)?;
    } else {
        stage(job, ctx, msg_str!("Downloading the project"));
        let existed = dir.exists();
        run_download(
            job,
            ctx,
            || {
                let mut c = tools::git();
                c.args(["clone", "--progress", "--depth", "1"]);
                if p.subdir().is_some() {
                    c.arg("--sparse");
                }
                if let Some(b) = &p.branch {
                    c.args(["--branch", b]);
                }
                c.arg("--").arg(&url).arg(&dir);
                c
            },
            // A failed clone can leave its half-made folder, which the next clone refuses.
            || {
                if !existed {
                    let _ = std::fs::remove_dir_all(&dir);
                }
            },
        )?;
        if let Some(folder) = p.subdir() {
            sparse_checkout(job, ctx, &dir, folder)?;
        }
        init_submodules(job, ctx, &dir)?;
    }
    // A repo with one folder per card maker: keep only the folder for this PC's card. The
    // checkout remembers it, so updates and the build find that one workspace.
    if p.subdir().is_none() && dir.join(".git").is_dir() {
        if let Some(folder) = pick_flavour(&dir, l.gpu_vendor)? {
            job.lock().unwrap().state.log.push(format!(
                "This repo has a version for each graphics card maker; building {folder} for this PC's card."
            ));
            sparse_checkout(job, ctx, &dir, &folder)?;
        }
    }
    // Source the launcher cannot build (no Rust, or a Tauri app missing what `tauri build`
    // makes): its release is installed instead when it has a download for this PC.
    let unbuildable = if p.is_source_archive() || downloaded.is_some() {
        None
    } else {
        release::unbuildable(&dir)
    };
    if let Some(why) = &unbuildable {
        job.lock()
            .unwrap()
            .state
            .log
            .push(format!("The launcher cannot build this project: {why}."));
        let lookup_failed = match release_for(job, p, l) {
            Ok(Some(found)) => return install_from_release(job, ctx, p, updating, found),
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
            .is_some_and(|error| error == release::TAKEN_DOWN);
        let taken_down_error = || {
            String::from(if updating {
                release::TAKEN_DOWN
            } else {
                release::TAKEN_DOWN_INSTALL
            })
        };
        match cargo_workspace(&dir) {
            Err(error) => {
                // Last, a ready-made program in the repo's own files (RAZDA4A-XEN ships its exe).
                if let Some(program) = repo_program(p, &dir) {
                    return install_repo_program(job, ctx, p, updating, &dir, &program);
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
    }
    stage(
        job,
        ctx,
        msg_str!("Building (the first time takes several minutes)"),
    );
    let target = target_dir(&p.repo);
    // An update keeps the build it replaces, so a failed build can be put back (previous.rs).
    let previous = previous_dir(&p.repo);
    let kept = match &replaced {
        Some(old) => previous::keep_for_update(old, &built_file(&p.repo), &previous)?,
        None => false,
    };
    let mut built = build_project(job, ctx, p, &dir, &target, l.verbose, l.diagnostics);
    // Windows refused Cargo's download folder (#246): once more with the launcher's own.
    if built.is_err()
        && tools::cargo_home_override().is_none()
        && cargo_folder_refused(&job.lock().unwrap().state.log)
    {
        use_own_cargo_home(job);
        stage(
            job,
            ctx,
            msg_str!("Building again with the launcher's own Cargo folder"),
        );
        built = build_project(job, ctx, p, &dir, &target, l.verbose, l.diagnostics);
    }
    if let Err(error) = built {
        let mut old_back = false;
        if replaced.is_some() {
            match previous::restore_failed(&previous) {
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
            unbuildable.is_some(),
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
        match release_for(job, p, l) {
            Ok(Some(found)) => return install_from_release(job, ctx, p, updating, found),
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
    place_build_outputs(job, p);
    // A build of a runtime without its compiled replacement shaders (a source without them)
    // takes them from its author's ready-made package now; Play tries again if this fails.
    if let Some((profile, exe)) = project_exe(p)
        .ok()
        .and_then(|exe| crate::launch_profile::for_program(&exe).map(|profile| (profile, exe)))
    {
        if let Err(error) = ensure_replacements(job, ctx, p, profile, &exe) {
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
    let runtime = project_exe(p)
        .ok()
        .filter(|exe| !p.runs_standalone() || diagnose::exe_names_agility(exe));
    if let Some(exe) = runtime {
        let data = project_data(&p.repo);
        let cache = run_cache(&p.repo, &l.game_dir);
        let check = diagnose::Check {
            exe: &exe,
            game_dir: &l.game_dir,
            repo_dir: &repo_dir(&p.repo),
            data: &data,
            cache: &cache,
            last_log: &[],
            switches: &check_switches(l, starts_native(&exe, l)),
            installed: true,
            game_ok: game_files_ok(&l.game_dir),
            unplugged: !drive_connected(&l.game_dir),
            slow: false,
            free_bytes: None,
            gpu: l.gpu_vendor,
            hardware: Some(&l.hardware),
            // No game output is read here.
            commit_fix: diagnose::CommitFix::default(),
        };
        for finding in diagnose::preflight_with_permissions(&check, !updating || l.save_protection)
        {
            if finding.heavy {
                continue;
            }
            match apply_finding(job, ctx, p, l, &exe, &finding) {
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
    // The commit built; a source tree has none, so it is marked as built from its ZIP.
    let stamp = if p.is_source_archive() {
        Some("source".to_owned())
    } else if let Some(tag) = &downloaded {
        Some(tag.clone())
    } else {
        let mut c = tools::git();
        c.args(["rev-parse", "HEAD"]).current_dir(&dir);
        hide_window(&mut c);
        c.output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
    };
    if let Some(stamp) = stamp {
        let record = std::fs::write(built_file(&p.repo), stamp)
            .and_then(|_| build_activity::BuildActivity::record_build(&target, updating));
        if let Err(error) = record {
            job.lock()
                .unwrap()
                .state
                .log
                .push(format!("Could not record the update: {error}"));
        }
    }
    Ok(())
}

/// A release download for this PC: the release and the file to install. None when the project
/// is not on GitHub, has no release, or its release has nothing for this PC (the log says why).
pub(crate) fn release_for(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &Launch,
) -> Result<Option<(release::Release, release::Asset, release::Kind)>, String> {
    let Some(repo) = release::github_repo(&p.repo) else {
        return Ok(None);
    };
    let say = |line: String| job.lock().unwrap().state.log.push(line);
    let latest = crate::versions::release_wanted(&p.repo, &repo);
    if latest
        .as_ref()
        .is_err_and(|error| error == release::TAKEN_DOWN)
    {
        let mut j = job.lock().unwrap();
        let repo = j.state.repo.clone();
        j.set_taken_down(repo);
    }
    let Some(found) = latest? else {
        say(format!("{repo} has no GitHub release."));
        return Ok(None);
    };
    let pc = release::Pc::this(l.hardware.os_build);
    // A release with nothing for this PC can have a twin of the same version that does
    // (#422: larp's Linux/Proton ZIP is in the pre-release `v1.2.4-linux`).
    let found = match release::choose(&found.assets, &pc) {
        Some(_) => found,
        None => match release::companion(&repo, &found.tag, &pc) {
            Some(companion) => {
                say(format!(
                    "Its release {} has no download for this PC; taking {}, made for it.",
                    found.tag, companion.tag
                ));
                companion
            }
            None => found,
        },
    };
    let Some((asset, kind)) = release::choose(&found.assets, &pc) else {
        let windows = release::Pc {
            os: release::Os::Windows,
            arm: false,
            windows10: false,
        };
        if pc.os != release::Os::Windows && release::choose(&found.assets, &windows).is_some() {
            say(format!(
                "Its release {} has Windows downloads only: install it on a Windows PC.",
                found.tag
            ));
        } else {
            say(format!(
                "Its release {} has no download for this PC.",
                found.tag
            ));
        }
        return Ok(None);
    };
    let asset = asset.clone();
    Ok(Some((found, asset, kind)))
}

/// The last part of `p`'s repo link: `OpenScarlett` for `californiaAlmonds/OpenScarlett`.
pub(crate) fn repo_name(p: &Project) -> String {
    repo_link_parts(&p.repo)
        .0
        .trim_end_matches('/')
        .trim_end_matches(".git")
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// The ready-made program `p`'s checkout ships for this PC (release.rs), relative to `dir`.
pub(crate) fn repo_program(p: &Project, dir: &Path) -> Option<PathBuf> {
    let repo_name = repo_name(p);
    let pc = release::Pc::this(None);
    release::prebuilt_program(dir, &[repo_name.as_str(), p.name.as_str()], pc.os)
}

/// Records `program`, a ready-made program in `p`'s checkout, as the one Play starts. It runs
/// from the checkout; the commit is recorded, so updates come from the repo as for a build.
pub(crate) fn install_repo_program(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    updating: bool,
    dir: &Path,
    program: &Path,
) -> Result<(), String> {
    stage(
        job,
        ctx,
        msg_str!("Installing the program in the project's files"),
    );
    let full = dir.join(program);
    job.lock().unwrap().state.log.push(format!(
        "Installing {} from the program in its repository: {}.",
        p.name,
        program.display()
    ));
    crate::platform::make_executable(&full);
    let target = target_dir(&p.repo);
    std::fs::create_dir_all(&target).map_err(|error| error.to_string())?;
    // Kept relative to the install folder (workspace/target/<slug> to workspace/repos/<slug>),
    // so the record holds when the player moves the install folder.
    let executable = Path::new("..")
        .join("..")
        .join("repos")
        .join(slug(&p.repo))
        .join(program);
    // A VIctory fork under its own name (RAZDA4A_XEN.exe) is played the VIctory way.
    let victory = build_zip::is_victory(program) || is_victory_fork(&full);
    record_rust_install(
        &p.repo,
        &RustInstall {
            executable: Some(executable),
            victory,
        },
    )?;
    let commit = {
        let mut c = tools::git();
        c.args(["rev-parse", "HEAD"]).current_dir(dir);
        hide_window(&mut c);
        c.output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
            .unwrap_or_default()
    };
    release::write(
        &target,
        &release::Record {
            tag: commit.clone(),
            asset: program
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            kind: release::Kind::Repo,
            source: None,
        },
    )?;
    let record = std::fs::write(built_file(&p.repo), &commit)
        .and_then(|_| build_activity::BuildActivity::record_build(&target, updating));
    if let Err(error) = record {
        job.lock()
            .unwrap()
            .state
            .log
            .push(format!("Could not record the install: {error}"));
    }
    Ok(())
}

/// Whether `p` installs from a download link (download.rs) rather than a Git clone: added
/// from Add a build as one, installed from one before, or a list link to a file.
/// Whether installing or updating `p` may compile it. A release's download, or a download
/// link's program, compiles nothing. A download link not installed before is taken as a
/// program; if it turns out to be a ZIP of source, its build still waits for [`BUILD_SLOT`].
pub(crate) fn may_compile(p: &Project) -> bool {
    if p.local_exe.is_some() {
        return false;
    }
    match release::read(&target_dir(&p.repo)) {
        Some(record) => matches!(record.kind, release::Kind::Repo | release::Kind::Source),
        None => !is_download(p),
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

pub(crate) fn is_download(p: &Project) -> bool {
    p.download.is_some()
        || release::read(&target_dir(&p.repo)).is_some_and(|r| r.source.is_some())
        || (p.repo.contains("://") && crate::download::looks_like_download(&p.repo))
}

/// Installs a channel's newest game client from the portal (romevi::client): downloads the
/// package, checks it against the portal's size and SHA-256, and installs it as a release's ZIP,
/// with the version as what is installed (so a newer one on the portal is an update).
pub(crate) fn install_channel(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    updating: bool,
    channel: crate::romevi::feed::Channel,
) -> Result<(), String> {
    use crate::romevi::client;
    stage(job, ctx, msg_str!("Looking for the newest build"));
    let build = client::latest(channel)?.ok_or_else(|| {
        String::from(msg_str!("No game client is published on this channel yet."))
    })?;
    job.lock().unwrap().state.log.push(format!(
        "{} {}: {} ({} bytes).",
        p.name,
        build.version,
        client::FILE,
        build.size
    ));
    let downloads = target_dir(&p.repo).join(release::FOLDER).join("download");
    std::fs::create_dir_all(&downloads).map_err(|error| error.to_string())?;
    let file = downloads.join(client::FILE);
    stage(job, ctx, msg_str!("Downloading the game client"));
    client::download(&build, &file, &|line| {
        job.lock().unwrap().state.log.push(line);
        ctx.request_repaint();
    })?;
    stage(job, ctx, msg_str!("Installing the game client"));
    let installed = install_file(
        job,
        ctx,
        p,
        updating,
        &file,
        (client::FILE, "the portal's Downloads"),
        release::Kind::Zip,
        &build.version,
        None,
    );
    // The package is unpacked: its ZIP is not kept.
    let _ = std::fs::remove_file(&file);
    installed?;
    // The package's SHA-256, checked against the portal's, is the build's identity
    // (session_record.rs), as an imported ZIP's is: its sessions can be shared.
    if let Err(error) = std::fs::write(archive_hash_file(&p.repo), &build.sha256) {
        job.lock()
            .unwrap()
            .state
            .log
            .push(format!("Could not record the package's hash: {error}"));
    }
    if let Err(error) = std::fs::write(build_version_file(&p.repo), &build.version) {
        job.lock()
            .unwrap()
            .state
            .log
            .push(format!("Could not record the version: {error}"));
    }
    Ok(())
}

/// Installs `p` from its download link: asks the link for its files, takes the one chosen in
/// Add a build (or the one for this PC's card), downloads and checks it, and installs it as a
/// release's file. A ZIP of source is moved to the project's folder and its version returned,
/// for the build that follows; a program or setup is installed, and None returned.
pub(crate) fn install_from_download(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    updating: bool,
    l: &Launch,
) -> Result<Option<String>, String> {
    use crate::download;
    stage(job, ctx, msg_str!("Looking at the download link"));
    let saved = p.download.as_deref().filter(|file| !file.is_empty());
    let vendor = download::Vendor::from_word(l.gpu_vendor);
    let offer = match download::probe(&p.repo, vendor, l.hardware.os_build, saved.is_none())? {
        download::Probed::Download(offer) => offer,
        download::Probed::Git => {
            return Err(
                "This link is a Git repository, not a download. Remove it and add it again.".into(),
            )
        }
    };
    let file = match download::pick(&offer, saved) {
        Some(file) if file.leans.is_some() && file.leans != vendor => {
            job.lock().unwrap().state.log.push(format!(
                "{} looks made for {:?} cards, not this PC's card.",
                file.name,
                file.leans.expect("checked")
            ));
            file.clone()
        }
        Some(file) => file.clone(),
        None if saved.is_some() => {
            return Err(msg_str!("That file is not offered at the link any more.").into())
        }
        None => {
            let names: Vec<&str> = offer.files.iter().map(|f| f.name.as_str()).collect();
            job.lock()
                .unwrap()
                .state
                .log
                .push(format!("The link offers: {}", names.join(", ")));
            return Err(msg_str!(
                "The link offers several files, and none clearly fits this PC's graphics card. Add it again from Add a build and choose one."
            )
            .into());
        }
    };
    job.lock().unwrap().state.log.push(format!(
        "Installing {} from {}: {}{}.",
        p.name,
        offer.host,
        file.name,
        file.version
            .as_deref()
            .map(|v| format!(" ({v})"))
            .unwrap_or_default()
    ));
    let target = target_dir(&p.repo);
    let downloads = target.join(release::FOLDER).join("download");
    std::fs::create_dir_all(&downloads).map_err(|error| error.to_string())?;
    if let (Some(size), Some(free)) = (file.size, crate::platform::free_bytes(&downloads)) {
        // A ZIP needs room for itself and what it unpacks to.
        let need = if file.format == download::Format::Zip {
            size * 3
        } else {
            size * 2
        };
        if free < need {
            let (need, free) = (
                format!("{:.1}", need as f64 / 1e9),
                format!("{:.1}", free as f64 / 1e9),
            );
            return Err(msg!(
                "There is not enough free disk space for the download: it needs {need} GB and {free} GB is free."
            ));
        }
    }
    let path = downloads.join(&file.name);
    stage(job, ctx, msg_str!("Downloading the file"));
    let hex = download::fetch(&file, &path, &|line| {
        job.lock().unwrap().state.log.push(line);
        ctx.request_repaint();
    })?;
    job.lock().unwrap().state.log.push(format!(
        "Downloaded {} (SHA-256 {hex}{}).",
        file.name,
        if file.sha256.is_some() {
            ", as the link gives"
        } else {
            ""
        }
    ));
    // The file's hash is the build's identity, as for an imported ZIP.
    if let Err(error) = std::fs::write(archive_hash_file(&p.repo), &hex) {
        job.lock()
            .unwrap()
            .state
            .log
            .push(format!("Could not record the download's hash: {error}"));
    }
    let mut kind = file.format.kind();
    if kind == release::Kind::Program && release::setup_maker_of(&path).is_some() {
        kind = release::Kind::Setup;
    }
    let tag = download::tag_of(&file).unwrap_or_else(|| hex[..12].to_owned());
    let source = download::Source {
        link: p.repo.clone(),
        host: offer.host.clone(),
        file: file.name.clone(),
        key: file.key.clone(),
        sha256: Some(hex),
    };
    if kind == release::Kind::Zip {
        stage(job, ctx, msg_str!("Unpacking the download"));
    }
    let installed = install_file(
        job,
        ctx,
        p,
        updating,
        &path,
        (&file.name, &file.url),
        kind,
        &tag,
        Some(source.clone()),
    )?;
    if kind == release::Kind::Zip {
        // Unpacked: the ZIP itself is not needed again.
        let _ = std::fs::remove_file(&path);
    }
    if installed {
        return Ok(None);
    }
    // Source: it moves to the project's folder and is built there, as a repo is.
    let app = target.join(release::FOLDER).join("app");
    if cargo_workspace(&app).is_err() {
        let _ = std::fs::remove_dir_all(&app);
        return Err(msg_str!(
            "The download holds no program, and no source the launcher can build."
        )
        .into());
    }
    let dir = repo_dir(&p.repo);
    if dir.exists() {
        remove_tree_forcibly(&dir, &|line| job.lock().unwrap().state.log.push(line))?;
    }
    std::fs::rename(&app, &dir).map_err(|error| error.to_string())?;
    // A program recorded before (an earlier version's) is not the one the build makes.
    let _ = std::fs::remove_file(rust_install_file(&p.repo));
    release::write(
        &target,
        &release::Record {
            tag: tag.clone(),
            asset: file.name.clone(),
            kind: release::Kind::Source,
            source: Some(source),
        },
    )?;
    job.lock()
        .unwrap()
        .state
        .log
        .push("The download is source: building it.".to_owned());
    Ok(Some(tag))
}

/// Installs `p` from a release download (release.rs): unpacks a ZIP, keeps a lone program, or
/// runs a setup quietly into the project's install folder; then records the program for Play
/// and the release for Update and Uninstall.
pub(crate) fn install_from_release(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    updating: bool,
    (found, asset, kind): (release::Release, release::Asset, release::Kind),
) -> Result<(), String> {
    stage(job, ctx, msg_str!("Installing from the project's release"));
    job.lock().unwrap().state.log.push(format!(
        "Installing {} from its GitHub release {}: {}.",
        p.name, found.tag, asset.name
    ));
    let target = target_dir(&p.repo);
    let root = target.join(release::FOLDER);
    let downloads = root.join("download");
    std::fs::create_dir_all(&downloads).map_err(|error| error.to_string())?;
    let file = downloads.join(&asset.name);
    stage(job, ctx, msg_str!("Downloading the project's release"));
    release::download(&asset, &file, &|line| {
        job.lock().unwrap().state.log.push(line);
        ctx.request_repaint();
    })?;
    install_file(
        job,
        ctx,
        p,
        updating,
        &file,
        (&asset.name, &asset.url),
        kind,
        &found.tag,
        None,
    )?;
    Ok(())
}

/// Updates a build found on this PC (found_programs) where it is, from its repo's latest
/// release: downloads the release's ZIP into the launcher's own folder, checks it, and unpacks
/// it over the build's folder (found_update.rs), deleting nothing there.
pub(crate) fn update_found(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    exe: &Path,
    l: &Launch,
) -> Result<(), String> {
    let say = |line: String| job.lock().unwrap().state.log.push(line);
    let folder = exe
        .parent()
        .ok_or_else(|| format!("{} is not in a folder", exe.display()))?
        .to_path_buf();
    if crate::platform::programs_running_under(&folder) {
        return Err(msg_str!("Close the game first: the build found on this PC is running, and its files cannot be replaced while it runs.").into());
    }
    stage(job, ctx, msg_str!("Updating the build found on this PC"));
    let installed = crate::found_update::version_of(exe);
    let (found, asset, kind) = release_for(job, p, l)?.ok_or_else(|| {
        String::from(msg_str!("Its latest release has no download for this PC, so the build found on this PC was not updated."))
    })?;
    if kind != release::Kind::Zip {
        return Err(msg_str!("Its latest release is not a ZIP, so it cannot be unpacked over the build found on this PC. Download it from the release page instead.").into());
    }
    say(format!(
        "Updating the build in its own folder from {} to release {}: {}.",
        installed.as_deref().unwrap_or("an unknown version"),
        found.tag,
        asset.name
    ));
    let downloads = target_dir(&p.repo).join(release::FOLDER).join("download");
    std::fs::create_dir_all(&downloads).map_err(|error| error.to_string())?;
    let file = downloads.join(&asset.name);
    stage(job, ctx, msg_str!("Downloading the project's release"));
    release::download(&asset, &file, &|line| {
        job.lock().unwrap().state.log.push(line);
        ctx.request_repaint();
    })?;
    // The release's own checksums, when it lists them, as well as GitHub's.
    let sums = found.assets.iter().find(|a| {
        let name = a.name.to_ascii_lowercase();
        name.starts_with("sha256sums") || name == "checksums.txt"
    });
    if let Some(sums) = sums {
        let list = downloads.join(&sums.name);
        release::download(sums, &list, &|_| {})?;
        let text = std::fs::read_to_string(&list).unwrap_or_default();
        let hex = crate::found_update::sha256_of(&file)?;
        match crate::found_update::sums_agree(&text, &asset.name, &hex) {
            Some(true) => say(format!(
                "{} matches the release's {}.",
                asset.name, sums.name
            )),
            Some(false) => {
                let _ = std::fs::remove_file(&file);
                return Err(format!(
                    "The download does not match the release's {}: nothing was changed.",
                    sums.name
                ));
            }
            None => say(format!("{} does not list {}.", sums.name, asset.name)),
        }
        let _ = std::fs::remove_file(&list);
    }
    // Checked again just before the files change.
    if crate::platform::programs_running_under(&folder) {
        return Err(msg_str!("Close the game first: the build found on this PC is running, and its files cannot be replaced while it runs.").into());
    }
    stage(job, ctx, msg_str!("Updating the build found on this PC"));
    let program = exe
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let backup = crate::found_update::backup_dir(&folder, &crate::found_update::stamp_now());
    let placed = crate::found_update::extract_over(&file, &folder, &program, &backup);
    let _ = std::fs::remove_file(&file);
    let placed = placed?;
    say(format!(
        "Wrote {} files of release {}; kept {} of the player's files as they were.",
        placed.written,
        found.tag,
        placed.kept.len()
    ));
    if !placed.backed_up.is_empty() {
        say(format!(
            "Copied {} before replacing them to {}.",
            placed.backed_up.join(", "),
            backup.display()
        ));
    }
    if let Some(now) = crate::found_update::version_of(exe) {
        say(format!("The build now says it is version {now}."));
    }
    Ok(())
}

/// Installs a downloaded file (a release's or a download link's, `asset` is its name and link):
/// unpacks a ZIP, keeps a lone program, or runs a setup quietly into the project's install
/// folder; then records the program for Play and the version for Update and Uninstall.
/// False when a download link's ZIP holds source: it is left unpacked in `from-release/app`
/// for the caller to build.
#[allow(clippy::too_many_arguments)]
pub(crate) fn install_file(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    updating: bool,
    file: &Path,
    (asset_name, asset_url): (&str, &str),
    kind: release::Kind,
    tag: &str,
    source: Option<crate::download::Source>,
) -> Result<bool, String> {
    let target = target_dir(&p.repo);
    let app = target.join(release::FOLDER).join("app");
    // What runs from the folder now is closed, so its files can be replaced.
    if app.exists() {
        crate::platform::stop_programs_under(&app);
    }
    let program = match kind {
        release::Kind::Zip => {
            if app.exists() {
                remove_tree_forcibly(&app, &|line| job.lock().unwrap().state.log.push(line))?;
            }
            let repo_name = repo_name(p);
            let mut names = vec![repo_name.as_str(), p.name.as_str(), asset_name];
            // A channel's package: its program is the game client's.
            if p.is_channel() {
                names.insert(0, crate::romevi::client::PROGRAM);
            }
            match build_zip::extract(file, &app, &names)? {
                build_zip::Extracted::Program(exe) => exe,
                build_zip::Extracted::Source if source.is_some() => return Ok(false),
                build_zip::Extracted::Source => {
                    return Err(format!(
                        "{asset_name} holds source, not a program, so there is nothing ready to install."
                    ))
                }
            }
        }
        release::Kind::Program => {
            std::fs::create_dir_all(&app).map_err(|error| error.to_string())?;
            let program = app.join(asset_name);
            std::fs::copy(file, &program).map_err(|error| error.to_string())?;
            crate::platform::make_executable(&program);
            PathBuf::from(asset_name)
        }
        release::Kind::Repo | release::Kind::Source => {
            return Err("a release download is never the repo's own files".into())
        }
        release::Kind::Setup | release::Kind::Msi => {
            if !cfg!(windows) {
                return Err(format!(
                    "{asset_name} is a Windows setup: install this project on a Windows PC."
                ));
            }
            stage(job, ctx, msg_str!("Running the project's setup"));
            std::fs::create_dir_all(&app).map_err(|error| error.to_string())?;
            let (program, arguments) = if kind == release::Kind::Msi {
                (
                    PathBuf::from("msiexec"),
                    format!(
                        "/i \"{}\" /passive /norestart INSTALLDIR=\"{}\"",
                        file.display(),
                        app.display()
                    ),
                )
            } else {
                let maker = release::setup_maker_of(file).ok_or_else(|| {
                    format!(
                        "{asset_name} is not a setup the launcher can run quietly (NSIS or Inno Setup). Download and run it yourself from {asset_url}."
                    )
                })?;
                (file.to_path_buf(), release::setup_arguments(maker, &app))
            };
            job.lock().unwrap().state.log.push(format!(
                "Running {asset_name} quietly into {}",
                app.display()
            ));
            ctx.request_repaint();
            let code = crate::platform::run_setup(&program, &arguments)?;
            if code != 0 {
                return Err(format!(
                    "{asset_name} ended with exit code {code}: nothing was installed."
                ));
            }
            release::installed_program(&app, asset_name).ok_or_else(|| {
                format!(
                    "{asset_name} finished, but no program is in {}.",
                    app.display()
                )
            })?
        }
    };
    let program = Path::new(release::FOLDER).join("app").join(program);
    job.lock()
        .unwrap()
        .state
        .log
        .push(format!("Installed {}", target.join(&program).display()));
    record_rust_install(
        &p.repo,
        &RustInstall {
            victory: build_zip::is_victory(&program),
            executable: Some(program),
        },
    )?;
    release::write(
        &target,
        &release::Record {
            tag: tag.to_owned(),
            asset: asset_name.to_owned(),
            kind,
            source,
        },
    )?;
    let record = std::fs::write(built_file(&p.repo), tag)
        .and_then(|_| build_activity::BuildActivity::record_build(&target, updating));
    if let Err(error) = record {
        job.lock()
            .unwrap()
            .state
            .log
            .push(format!("Could not record the install: {error}"));
    }
    Ok(true)
}

/// The latest release's tag as the installed version is compared with: the installed tag when
/// it is a twin of the same version made for this PC (`v1.2.4-linux` for `v1.2.4`, #422), so
/// no update is offered for the release it was taken in place of.
pub(crate) fn same_version_as(built: Option<&str>, latest: String) -> String {
    match built {
        Some(built) if built.starts_with(&format!("{latest}-")) => built.to_owned(),
        _ => latest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::failures::PROJECT_CODE_BROKEN;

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
}
