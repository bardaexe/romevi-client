// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Developer mode's view: its folders, tools, harness and agent runner.

use crate::app::App;
use crate::core::dirs::workspace;
use serde::Serialize;

/// Settings › Developer (dev_kit.rs, job/log.rs).
#[derive(Serialize)]
pub(crate) struct DeveloperView {
    /// Developer mode is on (agent access from before it existed counts).
    on: bool,
    /// The account has the developer role, so Developer mode may be turned on.
    allowed: bool,
    keep_log_history: bool,
    verbose_builds: bool,
    diagnostics_builds: bool,
    /// Where the job logs are (`<workspace>/logs`).
    logs_dir: String,
    /// The agent kit's folder once it is written (Developer mode on), else None.
    kit_dir: Option<String>,
    /// The recommended and optional developer tools (dev_tools.rs), with whether each is there.
    tools: Vec<crate::dev::tools::DevToolView>,
    /// The test harness is on (harness.rs).
    harness_on: bool,
    /// The newest harness verdict of any project, while Developer mode and the harness are on.
    harness_last: Option<crate::dev::harness::Summary>,
    /// The agent runner (agent_runner.rs), while Developer mode is on.
    agent_runner: Option<crate::dev::agent_runner::RunnerView>,
}

impl App {
    pub(crate) fn developer_view(&self) -> DeveloperView {
        let on = self.settings.saved.developer();
        let workspace = workspace();
        DeveloperView {
            on,
            allowed: crate::online::channels::developer_role(),
            keep_log_history: self.settings.saved.keep_log_history,
            verbose_builds: self.settings.saved.verbose_builds,
            diagnostics_builds: self.settings.saved.diagnostics_builds,
            logs_dir: workspace.join("logs").display().to_string(),
            // Its guides are for the whole launcher; beside a game in a package they are not there.
            kit_dir: (on && cfg!(feature = "updater"))
                .then(|| crate::dev::kit::ensure(&workspace))
                .flatten()
                .map(|dir| dir.display().to_string()),
            tools: if on {
                crate::dev::tools::view()
            } else {
                Vec::new()
            },
            harness_on: self.settings.saved.harness_on,
            harness_last: (on && self.settings.saved.harness_on)
                .then(|| {
                    crate::dev::harness::results(&workspace, None, 1)
                        .into_iter()
                        .next()
                })
                .flatten()
                .map(|(file, verdict)| crate::dev::harness::Summary::of(file, &verdict)),
            agent_runner: on.then(|| {
                crate::dev::agent_runner::view(
                    self.settings.saved.agent_runner_on,
                    self.settings.saved.agent_runner_agent.as_deref(),
                    crate::dev::agent_runner::auto_approves(
                        self.settings.saved.agent_runner_auto_approve,
                        on,
                        self.settings.saved.agent_access,
                    ),
                )
            }),
        }
    }
}
