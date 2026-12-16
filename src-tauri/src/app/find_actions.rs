// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! Add a build › Find builds on this PC (find_builds.rs): the scan, and taking the confirmed
//! matches in where they are, without copying.
//!
//! - A git checkout: `<install folder>\repos\<slug>` becomes a folder link to it, and when it has
//!   a build, `<install folder>\target\<slug>` (the launcher's own, real folder) records that
//!   program by its full path, so Play starts it without building again. Update fetches and
//!   builds in the player's folder like any install (uncommitted edits saved as a patch first);
//!   the next build goes to the launcher's target folder. Uninstall removes only the link.
//! - A folder with a program: the program plays where it is (`local_exe`, saved in
//!   `found_programs`). Uninstall forgets it and deletes nothing.

use crate::app::App;
use crate::build::output::cargo_workspace;
use crate::core::dirs::repo_dir;
use crate::core::dirs::target_dir;
use crate::core::text::project_key;
use crate::platform::hide_window;
use crate::projects::find_builds::{Candidate, Found};
use crate::projects::installed::built_file;
use crate::projects::installed::record_rust_install;
use crate::projects::installed::RustInstall;
use crate::projects::Project;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::path::PathBuf;

/// One confirmed match from the window: the folder and the project it is.
#[derive(Debug, Deserialize)]
pub(crate) struct Pick {
    pub folder: String,
    pub repo: String,
}

/// What happened to one pick.
#[derive(Debug, Serialize)]
pub(crate) struct Adopted {
    pub repo: String,
    /// None when it was taken in; else why not, for the window.
    pub error: Option<String>,
}

impl App {
    /// The builds of listed projects under `folder` (find_builds.rs `scan`).
    pub(crate) fn find_builds(&self, folder: &str) -> Result<Vec<Found>, String> {
        let root = PathBuf::from(folder);
        if !root.is_dir() {
            return Err(msg_str!("That folder isn't there.").into());
        }
        let projects = self.all_projects();
        let list = candidates(&projects);
        Ok(crate::projects::find_builds::scan(&root, &list, &|repo| {
            projects
                .iter()
                .find(|p| p.repo == repo)
                .is_some_and(|p| self.installed_on_disk(p) || repo_dir(&p.repo).exists())
        }))
    }

    /// Takes the confirmed `picks` in. Each folder is looked at again here: only what it really
    /// is (the same project, the same kind) is taken.
    pub(crate) fn adopt_builds(&mut self, picks: Vec<Pick>) -> Vec<Adopted> {
        let projects = self.all_projects();
        let list = candidates(&projects);
        let mut out = Vec::new();
        for pick in picks {
            let result = (|| -> Result<(), String> {
                let folder = PathBuf::from(&pick.folder);
                let found = folder
                    .is_dir()
                    .then(|| crate::projects::find_builds::identify(&folder, &list))
                    .flatten()
                    .filter(|f| f.repo == pick.repo)
                    .ok_or(msg_str!(
                        "That folder is no longer a build of this project."
                    ))?;
                let project = projects
                    .iter()
                    .find(|project| project.repo == found.repo)
                    .ok_or(msg_str!("That project is no longer in the list."))?;
                if self.installed_on_disk(project) || repo_dir(&project.repo).exists() {
                    return Err(msg_str!("This project is installed already.").into());
                }
                if found.checkout {
                    adopt_checkout(project, &folder, found.program.as_deref().map(Path::new))
                } else {
                    let program = found
                        .program
                        .ok_or(msg_str!("There is no program in that folder."))?;
                    self.settings
                        .saved
                        .found_programs
                        .insert(project_key(&project.repo), program);
                    Ok(())
                }
            })();
            self.library
                .installed_cache
                .lock()
                .unwrap()
                .remove(&pick.repo);
            out.push(Adopted {
                repo: pick.repo,
                error: result.err(),
            });
        }
        out
    }

    /// A program found on this PC that `repo` plays where it is: forgetting it is its
    /// uninstall. True when that was all there was to remove; false when the launcher installed
    /// the project itself since (its own install is then uninstalled as usual).
    pub(crate) fn forget_found_program(&mut self, repo: &str) -> bool {
        let forgotten = self
            .settings
            .saved
            .found_programs
            .remove(&project_key(repo))
            .is_some();
        self.library.installed_cache.lock().unwrap().remove(repo);
        forgotten && !repo_dir(repo).exists()
    }
}

fn candidates(projects: &[Project]) -> Vec<Candidate<'_>> {
    projects
        .iter()
        .filter(|p| p.is_git() && !p.custom)
        .map(|project| Candidate {
            repo: &project.repo,
            name: &project.name,
            mirror: project.listing.mirror.as_deref(),
        })
        .collect()
}

/// Links the checkout at `folder` in as `p`'s install, and records its built `program` (in the
/// checkout's own target folder) as the one Play starts.
fn adopt_checkout(project: &Project, folder: &Path, program: Option<&Path>) -> Result<(), String> {
    let link = repo_dir(&project.repo);
    let target = target_dir(&project.repo);
    if target.exists() && std::fs::read_dir(&target).is_ok_and(|mut d| d.next().is_some()) {
        return Err(msg_str!("This project is installed already.").into());
    }
    crate::platform::create_dir_link(folder, &link)
        .map_err(|error| msg!("Could not link the folder: {error}", error = error))?;
    let Some(program) = program.filter(|project| project.is_file()) else {
        // Not built yet: Install builds it from the linked folder.
        return Ok(());
    };
    let recorded = (|| -> Result<(), String> {
        std::fs::create_dir_all(&target).map_err(|error| error.to_string())?;
        // A VIctory build under its own name (larp) plays as one: what Cargo says of the
        // workspace, as an install decides it; without Cargo's answer, by the program's name.
        let victory = cargo_workspace(&link)
            .ok()
            .and_then(|workspace| crate::build::rust_project::metadata(&workspace).ok())
            .map(|metadata| crate::build::rust_project::victory_program(&metadata).is_some())
            .unwrap_or_else(|| {
                program
                    .file_stem()
                    .is_some_and(|stem| stem.eq_ignore_ascii_case("victory"))
            });
        record_rust_install(
            &project.repo,
            &RustInstall {
                executable: Some(program.to_path_buf()),
                victory,
            },
        )?;
        let mut command = crate::build::tools::git();
        command.args(["rev-parse", "HEAD"]).current_dir(folder);
        hide_window(&mut command);
        if let Some(commit) = command
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
            .filter(|commit| !commit.is_empty())
        {
            std::fs::write(built_file(&project.repo), commit).map_err(|error| error.to_string())?;
        }
        Ok(())
    })();
    if let Err(error) = recorded {
        // Back to nothing taken in: only the link and the launcher's own record go.
        let _ = crate::platform::remove_dir_link(&link);
        let _ = std::fs::remove_dir_all(&target);
        return Err(error);
    }
    Ok(())
}
