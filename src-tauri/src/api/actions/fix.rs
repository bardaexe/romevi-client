// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixing a build: checks, runtimes, caches and storage.

use crate::api::Outcome;
use crate::app::App;
use crate::app::Kind;
use crate::core::dirs::cache_root;
use crate::core::dirs::workspace;
use crate::core::notify::Ctx;
use crate::core::text::slug;
use crate::fix::fixers::disk::free_bytes;
use crate::gamefiles::search::search_drives;
use crate::projects::installed::built_file;
use serde::Deserialize;
use serde_json::Value;

/// The most characters of a report's title its issue's subject keeps.
const SUBJECT_MAX_CHARS: usize = 120;
/// How many of the project's last job log lines the diagnostic summary carries.
const SUMMARY_LOG_LINES: usize = 200;

/// Fixing a build: checks, runtimes, caches and storage.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum FixAction {
    Report {
        repo: String,
    },
    /// Sends the report to ROME VI support on the portal, with the player's own words first.
    SendReport {
        repo: String,
        #[serde(default)]
        note: String,
    },
    /// The plain-text diagnostic summary for a bug report (report.rs).
    DiagnosticSummary {
        repo: String,
    },
    /// Check the installed build for known problems, fix what can be fixed and verify it.
    Fix {
        repo: String,
    },
    /// The player's opt-in: delete the project's shader cache and check it is empty.
    ClearShaderCache {
        repo: String,
    },
    /// Set the NVIDIA driver's shader heap for the installed larp build (`nv-profile`).
    SetShaderHeap {
        repo: String,
    },
    /// Disk use per project and in total, for the Storage section of Settings.
    StorageScan,
    /// Deletes a project's shader cache. Its saves and sources stay.
    ClearCache {
        repo: String,
    },
    InstallTools,
    SetGameDir {
        path: String,
    },
    FindGameFiles,
    ExportLog {
        path: String,
        repo: Option<String>,
    },
}

impl App {
    pub(super) fn act_fix(&mut self, action: FixAction, ctx: Ctx) -> Result<Outcome, String> {
        let value = match action {
            FixAction::Report { repo } => {
                // Nothing is sent: the report is text, and a project's link opens GitHub's form.
                serde_json::to_value(self.problem_report(&repo)?)
                    .map_err(|error| error.to_string())?
            }
            FixAction::SendReport { repo, note } => {
                // Only what the player read in the window, after they pressed Send.
                let report = self.problem_report(&repo)?;
                let subject: String = report.title.chars().take(SUBJECT_MAX_CHARS).collect();
                let body = crate::fix::report::with_note(&note, &report.ticket);
                let (number, url) = crate::online::tickets::send_report(&subject, &body)?;
                serde_json::json!({ "number": number, "url": url })
            }
            FixAction::DiagnosticSummary { repo } => {
                // Nothing is probed here: only what the launcher already knows, and the
                // project's last job log (already scrubbed when it was written).
                let project = self.project(&repo)?;
                let system = self
                    .services
                    .system
                    .lock()
                    .unwrap()
                    .clone()
                    .unwrap_or_default();
                let (_, switches) = self.settings.saved.launch_overrides(&project.repo);
                let text =
                    crate::fix::report::diagnostic_summary(&crate::fix::report::SummaryFacts {
                        launcher_version: env!("CARGO_PKG_VERSION"),
                        project: &project.name,
                        slug: &slug(&project.repo),
                        commit: std::fs::read_to_string(built_file(&project.repo))
                            .ok()
                            .map(|commit| commit.trim().to_string())
                            .filter(|commit| !commit.is_empty()),
                        switches: &switches,
                        gpus: system.gpus.clone(),
                        ram_gb: system.ram_gb,
                        log_tail: crate::job::log::read_tail(
                            &workspace(),
                            &slug(&project.repo),
                            SUMMARY_LOG_LINES,
                        ),
                        private: self.private_text(),
                    });
                serde_json::to_value(text).map_err(|error| error.to_string())?
            }
            FixAction::Fix { repo } => {
                let project = self.project(&repo)?;
                self.start(&ctx, project, Kind::Fix);
                Value::Null
            }
            FixAction::ClearShaderCache { repo } => {
                let project = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.start(&ctx, project, Kind::ClearCache);
                Value::Null
            }
            FixAction::SetShaderHeap { repo } => {
                let project = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.start(&ctx, project, Kind::ShaderHeap);
                Value::Null
            }
            FixAction::StorageScan => {
                let workspace_dir = workspace();
                let projects = self.all_projects();
                let slugs: Vec<String> = projects.iter().map(|p| slug(&p.repo)).collect();
                let mut view = crate::fix::storage::scan(&workspace_dir, &cache_root(), &slugs);
                for (row, project) in view.projects.iter_mut().zip(&projects) {
                    row.repo = project.repo.clone();
                    row.label = project.name.clone();
                }
                view.free_bytes = free_bytes(&workspace_dir);
                serde_json::to_value(view).map_err(|error| error.to_string())?
            }
            FixAction::ClearCache { repo } => {
                let project = self.project(&repo)?;
                self.clear_folder(&project, "cache")?;
                Value::Null
            }
            FixAction::InstallTools => {
                self.start_tools(&ctx);
                Value::Null
            }
            FixAction::SetGameDir { path } => {
                self.settings.saved.game_dir = path;
                self.gamefiles.files.clear();
                Value::Null
            }
            FixAction::FindGameFiles => {
                self.gamefiles.find_error = None;
                *self.gamefiles.finding.lock().unwrap() = Some(None);
                let (slot, notify) = (self.gamefiles.finding.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let found = search_drives();
                    *slot.lock().unwrap() = Some(Some(found));
                    notify.request_repaint();
                });
                Value::Null
            }
            FixAction::ExportLog { path, repo } => {
                std::fs::write(&path, self.whole_log(repo.as_deref()))
                    .map_err(|error| msg!("Could not export the log: {error}"))?;
                Value::Null
            }
        };
        ctx.request_repaint();
        Ok(Outcome::Value(value))
    }

    /// The problem report for `repo`'s last job, with names and folders removed.
    pub(crate) fn problem_report(&self, repo: &str) -> Result<crate::fix::report::Report, String> {
        let project = self.project(repo)?;
        let (stage, log) = self
            .project_job(repo)
            .map(|job| {
                let job = job.lock().unwrap();
                (job.state.stage.clone(), job.state.log.clone())
            })
            .unwrap_or_default();
        let system = self
            .services
            .system
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_default();
        Ok(crate::fix::report::make(&crate::fix::report::Facts {
            project: &project.name,
            repo: &project.repo,
            stage: &stage,
            log: &log,
            gpus: system.gpus.iter().map(|g| g.name.clone()).collect(),
            cpu: system.cpu.clone(),
            ram_gb: system.ram_gb,
            private: self.private_text(),
        }))
    }
}
