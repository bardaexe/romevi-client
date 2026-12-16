// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The background job as the app keeps it: what every area shares (job/), what it leaves for
//! the window (`JobResult`), and what a Play and a developer run keep with it.

use crate::dev::DevJob;
use crate::projects::Project;
use crate::settings::GraphicsSettings;
/// The background job (download, build, play): what every area shares (job/), what it leaves
/// for the window, and what a Play and a developer run keep with it.
#[derive(Default)]
pub(crate) struct Job {
    pub(crate) state: crate::job::JobState,
    pub(crate) process: crate::job::JobProcess,
    /// What the job leaves for the window to apply on its next look ([`App::apply_job_results`]).
    pub(crate) results: Vec<JobResult>,
    pub(crate) play: crate::play::PlaySession,
    pub(crate) dev: DevJob,
}

impl crate::job::JobParts for Job {
    fn state(&mut self) -> &mut crate::job::JobState {
        &mut self.state
    }
    fn process(&mut self) -> &mut crate::job::JobProcess {
        &mut self.process
    }
}

/// What a job leaves for the window. At most one of each kind is kept: a newer one replaces it.
pub(crate) enum JobResult {
    /// A build imported from a ZIP.
    ImportedProject(Box<Project>),
    /// Why a ZIP could not be imported; shown until the player dismisses it.
    ImportError(String),
    /// The imported build whose archive was removed.
    RemovedArchive(String),
    /// The project whose download found its repository taken down (#282).
    TakenDown(String),
    /// A game folder the fixer found: the window moves the setting to it.
    FixedGameDir(String),
    /// Settings a fixer lowered (project, settings), applied to the saved project on the next look.
    AdjustedGraphics((String, GraphicsSettings)),
    /// Switches a repo's own docs recommend (project, switches): merged into the saved project
    /// on the next look.
    AdjustedSwitches((String, Vec<(String, String)>)),
}

/// For each kind of [`JobResult`]: read it, take it, and set (or clear) it.
macro_rules! job_results {
    ($($variant:ident($ty:ty): $get:ident, $get_mut:ident, $take:ident, $set:ident;)*) => {
        #[allow(dead_code)]
        impl Job {
            $(
                pub(crate) fn $get(&self) -> Option<&$ty> {
                    self.results.iter().find_map(|result| match result {
                        JobResult::$variant(value) => Some(value),
                        _ => None,
                    })
                }

                pub(crate) fn $get_mut(&mut self) -> Option<&mut $ty> {
                    self.results.iter_mut().find_map(|result| match result {
                        JobResult::$variant(value) => Some(value),
                        _ => None,
                    })
                }

                pub(crate) fn $take(&mut self) -> Option<$ty> {
                    let i = self
                        .results
                        .iter()
                        .position(|r| matches!(r, JobResult::$variant(_)))?;
                    match self.results.remove(i) {
                        JobResult::$variant(value) => Some(value),
                        _ => None,
                    }
                }

                pub(crate) fn $set(&mut self, value: Option<$ty>) {
                    self.$take();
                    if let Some(result) = value {
                        self.results.push(JobResult::$variant(result));
                    }
                }
            )*
        }
    };
}

job_results! {
    ImportedProject(Box<Project>): imported_project, imported_project_mut, take_imported_project, set_imported_project;
    ImportError(String): import_error, import_error_mut, take_import_error, set_import_error;
    RemovedArchive(String): removed_archive, removed_archive_mut, take_removed_archive, set_removed_archive;
    TakenDown(String): taken_down, taken_down_mut, take_taken_down, set_taken_down;
    FixedGameDir(String): fixed_game_dir, fixed_game_dir_mut, take_fixed_game_dir, set_fixed_game_dir;
    AdjustedGraphics((String, GraphicsSettings)): adjusted_graphics, adjusted_graphics_mut, take_adjusted_graphics, set_adjusted_graphics;
    AdjustedSwitches((String, Vec<(String, String)>)): adjusted_switches, adjusted_switches_mut, take_adjusted_switches, set_adjusted_switches;
}
