// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Uninstall and rollback: folders moved to the trash and deleted in the background, read-only
//! files too.

use crate::app::job::Job;
use crate::app::run::stage;
use crate::build::install::backup_before_port_change;
use crate::build::source::{channel, player_files};
use crate::core::dirs::project_cache;
use crate::core::dirs::repo_dir;
use crate::core::dirs::target_dir;
use crate::core::dirs::workspace;
use crate::core::notify::Ctx;
use crate::fix::fixers::permissions::stop_programs_under;
use crate::projects::installed::built_file;
use crate::projects::installed::previous_dir;
use crate::projects::Project;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
/// Deletes `project`'s download and build (and its shader cache); its saves stay.
/// Swaps the installed build with the previous one (the one before the last update).
pub(crate) fn rollback(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    project: &Project,
    save_protection: bool,
) -> Result<(), String> {
    if save_protection {
        backup_before_port_change(job, ctx, project, "rollback")?;
    }
    stage(job, ctx, msg_str!("Restoring the previous build"));
    crate::build::previous::swap(&previous_dir(&project.repo), &built_file(&project.repo))
}

/// The folders a project's programs run from, where the controller bridge may have gone.
pub(crate) fn pad_bridge_roots(repo: &str) -> Vec<PathBuf> {
    vec![repo_dir(repo), target_dir(repo)]
}

pub(crate) fn uninstall(job: &Arc<Mutex<Job>>, ctx: &Ctx, project: &Project) -> Result<(), String> {
    if project.local_exe.is_some() {
        return Err("this build was not installed by ROME VI".into());
    }
    stage(job, ctx, msg_str!("Uninstalling"));
    crate::play::pad_bridge::remove_placed(&workspace(), &pad_bridge_roots(&project.repo));
    uninstall_release(job, project);
    keep_the_players(job, project)?;
    let mut moved = false;
    for dir in [
        repo_dir(&project.repo),
        target_dir(&project.repo),
        project_cache(&project.repo),
    ] {
        if dir.exists() {
            job.lock()
                .unwrap()
                .state
                .log
                .push(format!("removing {}", dir.display()));
            ctx.request_repaint();
            // A build's folder holds tens of thousands of files, which Windows deletes slowly:
            // moved aside at once, it is deleted after the job, and the project is uninstalled now.
            // A folder link (a build found on this PC) is only unlinked, at once.
            if crate::platform::is_dir_link(&dir) {
                remove_tree_forcibly(&dir, &|line| job.lock().unwrap().state.log.push(line))?;
            } else if move_to_trash(&dir).is_some() {
                moved = true;
            } else {
                remove_tree_forcibly(&dir, &|line| job.lock().unwrap().state.log.push(line))?;
            }
        }
    }
    if moved {
        empty_trash_in_background();
    }
    Ok(())
}

/// Where uninstalled folders wait to be deleted: in the install folder, so moving one there is
/// a rename on the same drive.
pub(crate) fn trash_dir() -> PathBuf {
    workspace().join("trash")
}

/// Moves `dir` into the trash folder, stopping programs that run from it if the first try is
/// refused. None when it cannot be moved (another drive, a locked file): then it is deleted
/// where it is.
pub(crate) fn move_to_trash(dir: &Path) -> Option<PathBuf> {
    move_to_trash_in(&trash_dir(), dir)
}

pub(crate) fn move_to_trash_in(trash: &Path, dir: &Path) -> Option<PathBuf> {
    std::fs::create_dir_all(trash).ok()?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let name = dir.file_name()?.to_string_lossy();
    let kind = dir
        .parent()
        .and_then(Path::file_name)
        .map(|kind| kind.to_string_lossy().into_owned())
        .unwrap_or_default();
    let to = trash.join(format!("{kind}-{name}-{stamp}"));
    if std::fs::rename(dir, &to).is_ok() {
        return Some(to);
    }
    stop_programs_under(dir);
    std::fs::rename(dir, &to).ok().map(|()| to)
}

/// Deletes what is in the trash folder, on its own thread: what this uninstall moved there, or
/// what an earlier one left when the launcher closed before it was done.
pub(crate) fn empty_trash_in_background() {
    static RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if RUNNING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        // Folders moved in while it runs are taken on the next pass.
        loop {
            let entries: Vec<PathBuf> = std::fs::read_dir(trash_dir())
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path())
                .collect();
            if entries.is_empty() {
                break;
            }
            let mut removed = false;
            for path in entries {
                removed |= remove_tree_forcibly(&path, &|_| {}).is_ok();
            }
            if !removed {
                break;
            }
        }
        let _ = std::fs::remove_dir(trash_dir());
        RUNNING.store(false, std::sync::atomic::Ordering::SeqCst);
    });
}

/// Before a channel's package goes: the player's saves and settings in it move to where the next
/// install finds them, and the log says where.
fn keep_the_players(job: &Arc<Mutex<Job>>, project: &Project) -> Result<(), String> {
    let log = |line: String| job.lock().unwrap().state.log.push(line);
    // A build of the player's own (Custom) is not the launcher's to delete.
    if !project.is_channel() || !channel::package_folder(&project.repo).exists() {
        return Ok(());
    }
    channel::finish_interrupted(&project.repo, &log)?;
    let aside = player_files::aside_of(&project.repo);
    let package = channel::package_folder(&project.repo);
    let any = player_files::set_aside(&package, &aside)
        // The build stays, so it gets back what had moved already.
        .inspect_err(|_| player_files::bring_back(&aside, &package, &log))?;
    if any {
        log(format!(
            "Your saves and settings are kept in {}. The next install brings them back.",
            aside.display()
        ));
    }
    Ok(())
}

/// For a project a release's setup installed: its own uninstaller runs first, so the setup's
/// shortcuts and its entry in the system's list of programs go too. A failure is logged; the
/// folder is deleted after it either way.
pub(crate) fn uninstall_release(job: &Arc<Mutex<Job>>, project: &Project) {
    let target = target_dir(&project.repo);
    let Some(record) = crate::build::release::read(&target) else {
        return;
    };
    let app = target.join(crate::build::release::FOLDER).join("app");
    crate::platform::stop_programs_under(&app);
    let command = match record.kind {
        crate::build::release::Kind::Setup => crate::build::release::uninstaller(&app),
        crate::build::release::Kind::Msi => {
            let package = target
                .join(crate::build::release::FOLDER)
                .join("download")
                .join(&record.asset);
            package.is_file().then(|| {
                (
                    PathBuf::from("msiexec"),
                    format!("/x \"{}\" /passive /norestart", package.display()),
                )
            })
        }
        crate::build::release::Kind::Zip
        | crate::build::release::Kind::Program
        | crate::build::release::Kind::Repo
        | crate::build::release::Kind::Source => None,
    };
    if let Some((program, arguments)) = command {
        let line = match crate::platform::run_setup(&program, &arguments) {
            Ok(0) => format!("Ran the uninstaller of {}", record.asset),
            Ok(code) => format!(
                "The uninstaller of {} ended with exit code {code}",
                record.asset
            ),
            Err(error) => format!("Could not run the uninstaller of {}: {error}", record.asset),
        };
        job.lock().unwrap().state.log.push(line);
    }
}

/// Deletes `dir` even when a program still runs from it or its files are read-only (git's objects are, on Windows).
/// Each try stops the programs running from `dir`, clears read-only flags and deletes; it retries before giving up.
pub(crate) fn remove_tree_forcibly(dir: &Path, log: &dyn Fn(String)) -> Result<(), String> {
    // A folder link (a build found on this PC, find_builds.rs) points at the player's own
    // folder: only the link goes, never what is behind it, and nothing running there is stopped.
    if crate::platform::is_dir_link(dir) {
        log(format!(
            "removing the link {} (the folder it points to stays)",
            dir.display()
        ));
        return crate::platform::remove_dir_link(dir).map_err(|error| {
            msg!(
                "could not remove {path}: {error}",
                path = dir.display(),
                error = error
            )
        });
    }
    // Most folders go in one pass. Clearing read-only flags walks every file once more, so it
    // waits for a refusal (git's objects are read-only on Windows).
    if std::fs::remove_dir_all(dir).is_ok() || !dir.exists() {
        return Ok(());
    }
    /// How many times a busy folder is tried again.
    const REMOVE_TRIES: u64 = 10;
    /// The pause after each failed try grows by this much.
    const RETRY_STEP: std::time::Duration = std::time::Duration::from_millis(400);
    let mut last = None;
    for attempt in 1..=REMOVE_TRIES {
        stop_programs_under(dir);
        clear_read_only(dir);
        match std::fs::remove_dir_all(dir) {
            Ok(()) => return Ok(()),
            Err(_) if !dir.exists() => return Ok(()),
            Err(error) => {
                log(format!("still busy ({attempt}/{REMOVE_TRIES}): {error}"));
                last = Some(error);
                std::thread::sleep(RETRY_STEP * attempt as u32);
            }
        }
    }
    // Also the answer to Clear in Settings: Storage, so the window shows it translated.
    Err(msg!(
        "could not remove {path}: {error}",
        path = dir.display(),
        error = last.map(|error| error.to_string()).unwrap_or_default()
    ))
}

/// Clears the read-only flag on every file under `dir`, so it can be deleted.
/// Windows needs this for git's read-only objects; `set_readonly(false)` is only ever applied to our own folders.
#[allow(clippy::permissions_set_readonly_false)]
pub(crate) fn clear_read_only(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if let Ok(meta) = std::fs::symlink_metadata(&path) {
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                clear_read_only(&path);
            }
            let mut perm = meta.permissions();
            if perm.readonly() {
                perm.set_readonly(false);
                let _ = std::fs::set_permissions(&path, perm);
            }
        }
    }
    if let Ok(meta) = std::fs::metadata(dir) {
        let mut perm = meta.permissions();
        if perm.readonly() {
            perm.set_readonly(false);
            let _ = std::fs::set_permissions(dir, perm);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_uninstalled_folder_is_moved_aside_and_then_deleted() {
        let root = std::env::temp_dir().join(format!("romevi-trash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("target").join("owner_repo");
        std::fs::create_dir_all(dir.join("release")).unwrap();
        std::fs::write(dir.join("release").join("victory.exe"), b"MZ").unwrap();
        let to = move_to_trash_in(&root.join("trash"), &dir).unwrap();
        assert!(!dir.exists());
        assert!(to.starts_with(root.join("trash")));
        assert!(to
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("target-owner_repo-"));
        remove_tree_forcibly(&to, &|_| {}).unwrap();
        assert!(!to.exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn removing_a_found_build_removes_only_its_link() {
        let root = std::env::temp_dir().join(format!("romevi-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // The player's own checkout, with a read-only git object like a real one.
        let theirs = root.join("Downloads").join("CNF-Larp");
        std::fs::create_dir_all(theirs.join(".git").join("objects")).unwrap();
        std::fs::write(theirs.join("Cargo.toml"), b"[workspace]").unwrap();
        let object = theirs.join(".git").join("objects").join("pack.idx");
        std::fs::write(&object, b"object").unwrap();
        let mut perm = std::fs::metadata(&object).unwrap().permissions();
        perm.set_readonly(true);
        std::fs::set_permissions(&object, perm).unwrap();
        let link = root.join("workspace").join("repos").join("cnf");
        crate::platform::create_dir_link(&theirs, &link).unwrap();
        assert!(crate::platform::is_dir_link(&link) && link.join("Cargo.toml").is_file());
        assert!(!crate::platform::is_dir_link(&theirs));

        remove_tree_forcibly(&link, &|_| {}).unwrap();
        assert!(!link.exists() && !crate::platform::is_dir_link(&link));
        assert!(
            theirs.join("Cargo.toml").is_file(),
            "the player's folder must stay"
        );
        assert!(object.is_file(), "its git objects too");

        // Moved to the trash and emptied there (the old uninstall path): still only the link.
        crate::platform::create_dir_link(&theirs, &link).unwrap();
        let trashed = move_to_trash_in(&root.join("trash"), &link).unwrap();
        remove_tree_forcibly(&trashed, &|_| {}).unwrap();
        assert!(theirs.join("Cargo.toml").is_file() && object.is_file());

        clear_read_only(&root);
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn uninstall_removes_read_only_files_too() {
        let root = std::env::temp_dir().join(format!("romevi-uninstall-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let objects = root.join("repo").join(".git").join("objects");
        std::fs::create_dir_all(&objects).unwrap();
        let file = objects.join("pack.idx");
        std::fs::write(&file, b"object").unwrap();
        let mut perm = std::fs::metadata(&file).unwrap().permissions();
        perm.set_readonly(true);
        std::fs::set_permissions(&file, perm).unwrap();

        remove_tree_forcibly(&root.join("repo"), &|_| {}).unwrap();
        assert!(!root.join("repo").exists());
        std::fs::remove_dir_all(root).ok();
    }
}
