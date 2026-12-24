// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The window's Vice Mods VI actions (vicemods_bridge.rs): each build's preset, the links the
//! Mods tab and the Overview's Mods row send, and the build list Vice Mods VI reads.

use crate::app::App;
use crate::core::dirs::project_data;
use crate::core::text::project_key;
use crate::fix::fixers::cache::run_cache;
use crate::mods::vicemods_bridge::{self as bridge, BuildView, Link, Step};
use crate::mods::vicemods_status::Status;
use crate::play::plan::project_exe;
use crate::projects::installed::vicemods_build_id;
use crate::projects::Project;
use std::path::Path;
use std::path::PathBuf;
use std::time::Instant;

/// The fewest seconds between two syncs of the build list with Vice Mods.
const LIST_SYNC_GAP_SECS: u64 = 3;

impl App {
    /// The build as the Mods tab and its Overview show it: only an installed build with a
    /// program, on Windows (where Vice Mods VI runs).
    pub(crate) fn vicemods_build_view(
        &self,
        project: &Project,
        status: Option<&Status>,
    ) -> Option<BuildView> {
        if !cfg!(windows) || !self.installed_on_disk(project) {
            return None;
        }
        let exe = project_exe(project).ok()?;
        let mut view = bridge::build_view(
            &project.repo,
            &project.name,
            &vicemods_build_id(&project.repo),
            &exe,
            self.settings
                .saved
                .vicemods_presets
                .get(&project_key(&project.repo))
                .map(String::as_str),
            bridge::app_installed(),
            status,
        );
        // Modded Play shares the launcher's saves only when vm6's loader accepts its folders.
        if crate::runtime::mods::plays_with_mods(bridge::runtime_of(&project.repo, &exe)) {
            let game = Path::new(&self.settings.saved.game_dir);
            view.own_saves = [project_data(&project.repo), run_cache(&project.repo, game)]
                .iter()
                .find_map(|f| bridge::redirection_here(f));
        }
        Some(view)
    }

    pub(crate) fn vicemods_build_views(&self, status: Option<&Status>) -> Vec<BuildView> {
        self.all_projects()
            .iter()
            .filter_map(|p| self.vicemods_build_view(p, status))
            .collect()
    }

    /// The preset Play starts `p` with through Vice Mods VI: the player's, when the app lists
    /// it, the player is signed in and the app takes `play` links. Otherwise None: clean Play.
    pub(crate) fn vicemods_play_preset(&self, project: &Project) -> Option<String> {
        let status = crate::mods::vicemods_status::cached()?;
        if !status.supports("play") || !status.supports("play?profile") {
            return None;
        }
        let view = self.vicemods_build_view(project, Some(&status))?;
        (view.loader && view.step == Step::Ready)
            .then_some(view.preset)
            .flatten()
    }

    /// A preset is chosen for `p` but the player is signed out of Vice Mods VI: Play shows the
    /// sign-in step instead of starting.
    pub(crate) fn vicemods_needs_sign_in(&self, project: &Project) -> bool {
        let Some(status) = crate::mods::vicemods_status::cached() else {
            return false;
        };
        self.vicemods_build_view(project, Some(&status))
            .is_some_and(|v| v.loader && v.preset.is_some() && v.step == Step::SignedOut)
    }

    /// Plays `repo` with `preset` (None: clean). Only a preset the app lists for the build.
    /// The folder *Open mods folder* opens for `repo`, from what Vice Mods VI says now (never a
    /// path the window sends).
    pub(crate) fn vicemods_folder(&self, repo: &str) -> Result<PathBuf, String> {
        let project = self.project(repo)?;
        let status = crate::mods::vicemods_status::cached();
        let folder = self
            .vicemods_build_view(&project, status.as_deref())
            .and_then(|v| v.folder)
            .map(|f| PathBuf::from(f.path))
            .filter(|path| path.is_dir());
        folder.ok_or_else(|| msg_str!("Vice Mods VI's folder for this build isn't there.").into())
    }

    pub(crate) fn set_vicemods_preset(
        &mut self,
        repo: &str,
        preset: Option<String>,
    ) -> Result<(), String> {
        let key = project_key(repo);
        match preset {
            None => {
                self.settings.saved.vicemods_presets.remove(&key);
            }
            Some(id) => {
                let project = self.project(repo)?;
                let status = crate::mods::vicemods_status::cached();
                let listed = self
                    .vicemods_build_view(&project, status.as_deref())
                    .is_some_and(|v| v.presets.iter().any(|x| x.id == id));
                if !bridge::is_id(&id) || !listed {
                    return Err(msg_str!("Vice Mods VI does not list this preset.").into());
                }
                self.settings.saved.vicemods_presets.insert(key, id);
            }
        }
        self.sync_vicemods_list();
        Ok(())
    }

    /// Sends a link to Vice Mods VI, when the app takes it (an older one takes none).
    pub(crate) fn send_vicemods_link(&self, link: &Link) -> Result<(), String> {
        let takes =
            crate::mods::vicemods_status::cached().is_some_and(|s| s.supports(bridge::needs(link)));
        if !takes {
            return Err(msg_str!("Update Vice Mods VI to use this from the launcher.").into());
        }
        // The app finds the launcher's builds through its list: write it before it looks.
        if matches!(link, Link::Detect) {
            self.sync_vicemods_list();
        }
        bridge::send(&bridge::link_text(link)?)
    }

    /// [`Self::sync_vicemods_list`] at most every few seconds, for the window's refreshes.
    pub(crate) fn sync_vicemods_list_now_and_then(&self) {
        use std::sync::Mutex;
        static LAST: Mutex<Option<Instant>> = Mutex::new(None);
        {
            let mut last = LAST.lock().unwrap();
            if last.is_some_and(|at| at.elapsed().as_secs() < LIST_SYNC_GAP_SECS) {
                return;
            }
            *last = Some(Instant::now());
        }
        self.sync_vicemods_list();
    }

    /// Rewrites `%APPDATA%\LeonidaMP\vicemods.json` (Vice Mods VI's contract) when the builds, their programs, their
    /// presets or the game folder changed, and only while Vice Mods VI is installed.
    pub(crate) fn sync_vicemods_list(&self) {
        if !cfg!(windows) || cfg!(test) || !bridge::app_installed() {
            return;
        }
        let builds: Vec<bridge::ListBuild> = self
            .all_projects()
            .iter()
            .filter(|p| self.installed_on_disk(p))
            .filter_map(|project| {
                let exe = project_exe(project).ok()?;
                let id = vicemods_build_id(&project.repo);
                Some(bridge::ListBuild {
                    runtime: bridge::runtime_of(&project.repo, &exe),
                    name: project.name.clone(),
                    program: exe.display().to_string(),
                    launcher_profile: bridge::profile_root(&exe)?
                        .join(bridge::PROFILE_FILE)
                        .display()
                        .to_string(),
                    profile: self
                        .settings
                        .saved
                        .vicemods_presets
                        .get(&project_key(&project.repo))
                        .cloned(),
                    id,
                })
            })
            .collect();
        let game = Path::new(&self.settings.saved.game_dir);
        bridge::sync_list(
            &builds,
            (!self.settings.saved.game_dir.is_empty()).then_some(game),
        );
    }
}
