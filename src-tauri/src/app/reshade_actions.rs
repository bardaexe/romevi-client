// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! The window's ReShade actions (reshade.rs) on a build's Graphics tab. Downloads run on their
//! own thread, one at a time; the snapshot shows what they say. Nothing changes while the game
//! runs from the build's folder or a job runs for the build.

use crate::app::App;
use crate::core::dirs::workspace;
use crate::mods::reshade::Package;
use crate::play::reshade::reshade_dir;
use crate::play::reshade::reshade_store;
use crate::projects::Project;
use std::path::PathBuf;

/// Bytes in a megabyte (MiB), as the download's progress shows it.
const BYTES_PER_MB: f64 = 1_048_576.0;

impl App {
    /// The program folder ReShade goes in, once nothing stands in the way.
    fn reshade_ready(&self, repo: &str) -> Result<(Project, PathBuf), String> {
        let project = self.project(repo)?;
        let dir = reshade_dir(&project).ok_or_else(|| {
            msg_str!("ReShade is offered for installed builds started through larp, on Windows.")
                .to_owned()
        })?;
        if self
            .project_job_state(repo)
            .is_some_and(|(running, _, _)| running)
        {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        if crate::platform::programs_running_under(&dir) {
            return Err(msg_str!(
                "Close the game first: ReShade reads its files when the game starts."
            )
            .into());
        }
        if crate::mods::reshade::lock(&self.services.reshade)
            .busy
            .is_some()
        {
            return Err(msg_str!("Wait for the ReShade download to finish.").into());
        }
        crate::mods::reshade::lock(&self.services.reshade).said = None;
        Ok((project, dir))
    }

    /// Looks up reshade.me's newest version and ReShade's package list in the background (once
    /// a start, or again when `again`). The list kept from before shows meanwhile.
    pub(crate) fn reshade_check(&mut self, again: bool) {
        let cache = workspace().join("reshade").join("EffectPackages.ini");
        {
            let mut work = crate::mods::reshade::lock(&self.services.reshade);
            if work.checking || (work.checked && !again) {
                return;
            }
            work.checking = true;
            if work.packages.is_empty() {
                work.packages = crate::mods::reshade::cached_packages(&cache);
            }
        }
        let (work, ctx) = (self.services.reshade.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let latest = crate::mods::reshade::latest();
            let packages = crate::mods::reshade::packages(&cache);
            {
                let mut work = crate::mods::reshade::lock(&work);
                if let Ok(latest) = latest {
                    work.latest = Some(latest);
                }
                if let Ok(packages) = packages {
                    work.packages = packages;
                }
                work.checking = false;
                work.checked = true;
            }
            ctx.request_repaint();
        });
    }

    /// Runs a download for `repo` on its own thread; its error shows on the Graphics tab.
    fn reshade_background(
        &self,
        repo: &str,
        start: String,
        task: impl FnOnce(&dyn Fn(String)) -> Result<(), String> + Send + 'static,
    ) {
        crate::mods::reshade::lock(&self.services.reshade).busy = Some((repo.to_owned(), start));
        let (work, ctx, repo) = (
            self.services.reshade.clone(),
            self.ctx.clone(),
            repo.to_owned(),
        );
        std::thread::spawn(move || {
            let say = |text: String| {
                if let Some(busy) = crate::mods::reshade::lock(&work).busy.as_mut() {
                    busy.1 = text;
                }
                ctx.request_repaint();
            };
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| task(&say)))
                .unwrap_or_else(|_| {
                    Err(
                        msg_str!("The ReShade download stopped unexpectedly: nothing was kept.")
                            .into(),
                    )
                });
            {
                let mut work = crate::mods::reshade::lock(&work);
                work.busy = None;
                work.said = outcome.err().map(|error| (repo.clone(), error));
            }
            ctx.request_repaint();
        });
    }

    /// Install, or update to reshade.me's newest version.
    pub(crate) fn reshade_install(&mut self, repo: &str) -> Result<(), String> {
        let (project, dir) = self.reshade_ready(repo)?;
        let store = reshade_store(&project.repo);
        let latest = crate::mods::reshade::lock(&self.services.reshade)
            .latest
            .clone();
        let work = self.services.reshade.clone();
        self.reshade_background(
            repo,
            msg_str!("Asking reshade.me for the newest ReShade…").to_owned(),
            move |say| {
                let latest = match latest {
                    Some(latest) => latest,
                    None => {
                        let found = crate::mods::reshade::latest()?;
                        crate::mods::reshade::lock(&work).latest = Some(found.clone());
                        found
                    }
                };
                let progress = |bytes: u64| say(downloading("ReShade", bytes));
                crate::mods::reshade::download_and_install(&dir, &store, &latest, &progress)
            },
        );
        Ok(())
    }

    pub(crate) fn reshade_set_on(&mut self, repo: &str, on: bool) -> Result<(), String> {
        let (project, dir) = self.reshade_ready(repo)?;
        crate::mods::reshade::set_on(&dir, &reshade_store(&project.repo), on)
    }

    pub(crate) fn reshade_remove(&mut self, repo: &str) -> Result<(), String> {
        let (project, dir) = self.reshade_ready(repo)?;
        crate::mods::reshade::remove(&dir, &reshade_store(&project.repo))
    }

    fn reshade_package(&self, name: &str) -> Result<Package, String> {
        crate::mods::reshade::lock(&self.services.reshade)
            .packages
            .iter()
            .find(|package| package.name == name)
            .cloned()
            .ok_or_else(|| msg_str!("That effect package is not on ReShade's list.").to_owned())
    }

    pub(crate) fn reshade_set_package(
        &mut self,
        repo: &str,
        name: &str,
        on: bool,
    ) -> Result<(), String> {
        let (project, dir) = self.reshade_ready(repo)?;
        let store = reshade_store(&project.repo);
        if !on {
            return crate::mods::reshade::remove_package(&dir, &store, name);
        }
        let package = self.reshade_package(name)?;
        self.reshade_background(repo, downloading(&package.name, 0), move |say| {
            let progress = |bytes: u64| say(downloading(&package.name, bytes));
            crate::mods::reshade::download_package(&dir, &store, &package, &progress)
        });
        Ok(())
    }

    /// Sets a look; one made of SweetFX's effects downloads SweetFX first when it is missing.
    pub(crate) fn reshade_set_look(&mut self, repo: &str, look: &str) -> Result<(), String> {
        let (project, dir) = self.reshade_ready(repo)?;
        let store = reshade_store(&project.repo);
        let have = crate::mods::reshade::state(&dir, &store);
        if !crate::mods::reshade::look_needs_sweetfx(look)
            || have
                .packages
                .iter()
                .any(|n| n == crate::mods::reshade::SWEETFX)
        {
            return crate::mods::reshade::set_look(&dir, &store, look);
        }
        let package = self.reshade_package(crate::mods::reshade::SWEETFX)?;
        let look = look.to_owned();
        self.reshade_background(repo, downloading(&package.name, 0), move |say| {
            let progress = |bytes: u64| say(downloading(&package.name, bytes));
            crate::mods::reshade::download_package(&dir, &store, &package, &progress)?;
            crate::mods::reshade::set_look(&dir, &store, &look)
        });
        Ok(())
    }
}

/// What a download says while it runs.
fn downloading(name: &str, bytes: u64) -> String {
    let megabytes = format!("{:.1}", bytes as f64 / BYTES_PER_MB);
    msg!("Downloading {name}: {megabytes} MB")
}
