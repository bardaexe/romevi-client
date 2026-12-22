// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Developer mode: its own build, the harness and the agent runner.

use crate::api::actions::open_folder;
use crate::api::actions::open_link;
use crate::api::Outcome;
use crate::app::App;
use crate::app::Kind;
use crate::build::output::dev_program;
use crate::core::dirs::repo_dir;
use crate::core::dirs::workspace;
use crate::core::notify::Ctx;
use crate::core::text::slug;
use serde::Deserialize;
use serde_json::Value;

/// How many verdicts the harness's results list when the window does not say.
const DEFAULT_VERDICTS: usize = 10;

/// Developer mode: its own build, the harness and the agent runner.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum DeveloperAction {
    SetAgentAccess {
        enabled: bool,
    },
    /// Developer mode's "Run in console": one start of an installed build the way Play does it,
    /// with its command saved as a script and its output kept live (dev_run.rs).
    DevRun {
        repo: String,
    },
    /// Developer mode's test harness (harness.rs): one run of an installed build under a
    /// scenario, its verdict written to `logs/harness/`. Needs the harness on.
    HarnessRun {
        repo: String,
        scenario: String,
        /// Minutes to run instead of the scenario's timeout (a soak's length).
        #[serde(default)]
        minutes: Option<u32>,
    },
    /// The test harness scenarios a project can run, and the scenario files that were skipped.
    HarnessScenarios {
        repo: String,
    },
    /// The newest test harness verdicts (`last`, 10 by default) of a project, or of all of them.
    HarnessResults {
        #[serde(default)]
        repo: Option<String>,
        #[serde(default)]
        last: Option<usize>,
    },
    /// Opens one verdict file, by its name in `logs/harness/`.
    HarnessOpen {
        file: String,
    },
    /// Settings › Developer › Test harness: on or off.
    SetHarness {
        on: bool,
    },
    /// Developer mode: what builds need around them on this PC, and the libraries a build's
    /// program links (runtime_deps.rs). Returns the report.
    RuntimeDeps {
        #[serde(default)]
        repo: Option<String>,
    },
    /// Settings › Developer › Tools: installs a recommended or optional tool (dev_tools.rs).
    /// Only in Developer mode.
    InstallDevTool {
        id: String,
    },
    /// Settings › Developer › Tools: opens a tool's page from the catalog.
    OpenDevToolPage {
        id: String,
    },
    /// Settings › Developer › AI agents: copies the agent kit's Claude Code skill to
    /// `~/.claude/skills/romevi` (dev_kit.rs). Only in Developer mode. Returns the folder.
    InstallAgentSkill,
    /// Settings › Developer › Agent runner (agent_runner.rs): its switch, and which agent runs.
    SetAgentRunner {
        #[serde(default)]
        on: Option<bool>,
        #[serde(default)]
        agent: Option<String>,
        /// Approve every changing step without asking (the window shows the "agent-auto-approve"
        /// warning before each turn on). Needs agent access.
        #[serde(default)]
        auto_approve: Option<bool>,
    },
    /// Starts the chosen agent on a project's clone with the player's description of the
    /// problem. One run at a time; needs Developer mode, agent access and the runner on.
    AgentStart {
        repo: String,
        prompt: String,
    },
    /// Stops the agent's run: the agent and every program it started.
    AgentStop,
    /// The player's answer to a changing step the agent asked for (its MCP request).
    AgentApprove {
        id: String,
        approved: bool,
    },
    /// Settings › Developer: Developer mode and its options. Turning Developer mode on needs the
    /// "dev-mode" warning first; turning it off turns agent access off too.
    SetDeveloper {
        #[serde(default)]
        developer_mode: Option<bool>,
        #[serde(default)]
        keep_log_history: Option<bool>,
        #[serde(default)]
        verbose_builds: Option<bool>,
        #[serde(default)]
        diagnostics_builds: Option<bool>,
        /// "Switch servers in place" (off by default).
        #[serde(default)]
        switch_in_place: Option<bool>,
    },
}

impl App {
    pub(super) fn act_developer(
        &mut self,
        action: DeveloperAction,
        ctx: Ctx,
    ) -> Result<Outcome, String> {
        let value = match action {
            DeveloperAction::SetAgentAccess { enabled } => {
                self.set_agent_access(enabled)?;
                Value::Null
            }
            DeveloperAction::SetAgentRunner {
                on,
                agent,
                auto_approve,
            } => {
                if !self.settings.saved.developer() {
                    return Err(msg_str!("Turn on Developer mode first.").into());
                }
                if let Some(agent) = agent {
                    if !crate::dev::agent_runner::AGENTS
                        .iter()
                        .any(|a| a.id == agent)
                    {
                        return Err(format!("There is no agent {agent}."));
                    }
                    self.settings.saved.agent_runner_agent = Some(agent);
                }
                if let Some(auto) = auto_approve {
                    if auto && !self.settings.saved.agent_access {
                        return Err(msg_str!(
                            "The agent runner needs Developer mode, agent access and its own switch on."
                        )
                        .into());
                    }
                    self.settings.saved.agent_runner_auto_approve = auto;
                    self.settings.saved.agent_gates_changed();
                }
                if let Some(on) = on {
                    self.settings.saved.agent_runner_on = on;
                    if !on {
                        crate::dev::agent_runner::stop()?;
                    }
                }
                Value::Null
            }
            DeveloperAction::AgentStart { repo, prompt } => {
                self.agent_runner_allowed()?;
                self.settings.saved.agent_gates_changed();
                let project = self.project(&repo)?;
                crate::dev::agent_runner::start(crate::dev::agent_runner::Start {
                    agent: self.settings.saved.agent_runner_agent.as_deref(),
                    repo: &project.repo,
                    prompt: &prompt,
                    workspace: &workspace(),
                    clone: repo_dir(&project.repo),
                    slug: slug(&project.repo),
                    private: self.private_text(),
                    ctx: ctx.clone(),
                })?;
                Value::Null
            }
            DeveloperAction::AgentStop => {
                crate::dev::agent_runner::stop()?;
                Value::Null
            }
            DeveloperAction::AgentApprove { id, approved } => {
                // A no is always allowed; a yes needs everything a start needs.
                if approved {
                    self.agent_runner_allowed()?;
                }
                crate::dev::agent_runner::answer(&id, approved)?;
                Value::Null
            }
            DeveloperAction::DevRun { repo } => {
                if !self.settings.saved.developer() {
                    return Err(msg_str!("Turn on Developer mode first.").into());
                }
                let project = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.start(&ctx, project, Kind::DevRun);
                Value::Null
            }
            DeveloperAction::HarnessRun {
                repo,
                scenario,
                minutes,
            } => {
                if !self.settings.saved.developer() {
                    return Err(msg_str!("Turn on Developer mode first.").into());
                }
                if !self.settings.saved.harness_on {
                    return Err(msg_str!(
                        "Turn on the test harness first (Settings › Developer › Test harness)."
                    )
                    .into());
                }
                let project = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                let found = crate::dev::harness::scenarios(&repo_dir(&project.repo), &workspace());
                let chosen = found
                    .get(&scenario)
                    .cloned()
                    .ok_or_else(|| msg!("No test harness scenario is named {scenario}."))?;
                let chosen = match minutes {
                    Some(minutes) => crate::dev::harness::with_minutes(chosen, minutes),
                    None => chosen,
                };
                self.start(&ctx, project, Kind::Harness(Box::new(chosen)));
                Value::Null
            }
            DeveloperAction::HarnessScenarios { repo } => {
                let project = self.project(&repo)?;
                let found = crate::dev::harness::scenarios(&repo_dir(&project.repo), &workspace());
                serde_json::to_value(found).map_err(|e| e.to_string())?
            }
            DeveloperAction::HarnessResults { repo, last } => {
                let slug = match repo {
                    Some(repo) => Some(slug(&self.project(&repo)?.repo)),
                    None => None,
                };
                let last = last
                    .unwrap_or(DEFAULT_VERDICTS)
                    .clamp(1, crate::dev::harness::KEEP);
                let list = crate::dev::harness::results(&workspace(), slug.as_deref(), last)
                    .into_iter()
                    .map(|(file, verdict)| {
                        let mut value = serde_json::to_value(verdict).unwrap_or(Value::Null);
                        if let Value::Object(map) = &mut value {
                            map.insert("file".into(), Value::String(file));
                        }
                        value
                    })
                    .collect();
                Value::Array(list)
            }
            DeveloperAction::HarnessOpen { file } => {
                if !crate::dev::harness::is_file_name(&file) {
                    return Err(msg_str!("No such verdict.").into());
                }
                let path = crate::dev::harness::dir(&workspace()).join(&file);
                if !path.is_file() {
                    return Err(msg_str!("No such verdict.").into());
                }
                // The system's own app for JSON (Explorer, open, xdg-open take a file too).
                open_folder(&path)?;
                Value::Null
            }
            DeveloperAction::SetHarness { on } => {
                self.settings.saved.harness_on = on;
                Value::Null
            }
            DeveloperAction::RuntimeDeps { repo } => {
                let program = match repo {
                    Some(repo) => dev_program(&self.project(&repo)?),
                    None => None,
                };
                let report = crate::fix::runtime_deps::report(program.as_deref());
                let private = crate::fix::report::private_text(
                    &workspace(),
                    self.settings.saved.chosen_dirs(),
                );
                let text = serde_json::to_string(&report).map_err(|e| e.to_string())?;
                serde_json::from_str(&crate::fix::report::scrub(&text, &private))
                    .map_err(|e: serde_json::Error| e.to_string())?
            }
            DeveloperAction::InstallDevTool { id } => {
                if !self.settings.saved.developer() {
                    return Err(msg_str!("Turn on Developer mode first.").into());
                }
                crate::dev::tools::start_install(&id, &ctx)?;
                Value::Null
            }
            DeveloperAction::OpenDevToolPage { id } => {
                let page =
                    crate::dev::tools::page(&id).ok_or_else(|| msg!("Unknown tool: {id}"))?;
                open_link(page)?;
                Value::Null
            }
            DeveloperAction::InstallAgentSkill => {
                if !self.settings.saved.developer() {
                    return Err(msg_str!("Turn on Developer mode first.").into());
                }
                let to = crate::dev::kit::install_skill(&workspace())?;
                Value::String(to.display().to_string())
            }
            DeveloperAction::SetDeveloper {
                developer_mode,
                keep_log_history,
                verbose_builds,
                diagnostics_builds,
                switch_in_place,
            } => {
                if let Some(on) = developer_mode {
                    self.set_developer_mode(&ctx, on)?;
                }
                if let Some(value) = keep_log_history {
                    self.settings.saved.keep_log_history = value;
                }
                if let Some(value) = verbose_builds {
                    self.settings.saved.verbose_builds = value;
                }
                if let Some(value) = diagnostics_builds {
                    self.settings.saved.diagnostics_builds = value;
                }
                if let Some(value) = switch_in_place {
                    self.settings.saved.switch_in_place = value;
                }
                Value::Null
            }
        };
        ctx.request_repaint();
        Ok(Outcome::Value(value))
    }

    /// Agents let in or not. They live in Developer mode: letting them in turns it on.
    fn set_agent_access(&mut self, enabled: bool) -> Result<(), String> {
        if enabled {
            if !crate::online::channels::developer_role() {
                return Err(crate::online::channels::NEEDS_ROLE.into());
            }
            self.settings.saved.developer_mode = true;
        }
        self.settings.saved.agent_access = enabled;
        self.settings.saved.agent_gates_changed();
        crate::online::join::set_developer_mode(self.settings.saved.developer_chosen());
        if !enabled {
            crate::dev::agent_runner::stop()?;
        }
        Ok(())
    }

    /// Developer mode on or off: on only with the developer role; off turns agent access and
    /// the agent runner off too. A game playing now stops or resumes gameplay telemetry with it.
    /// On a server that starts recording, so the notice on it is accepted first (the window asks).
    fn set_developer_mode(&mut self, ctx: &Ctx, on: bool) -> Result<(), String> {
        if !on && self.playing_online() && !self.settings.saved.telemetry_notice_current() {
            return Err(super::play::NEEDS_TELEMETRY_NOTICE.into());
        }
        if on && !crate::online::channels::developer_role() {
            return Err(crate::online::channels::NEEDS_ROLE.into());
        }
        // The Dev channel comes and goes with it.
        let listed = self.settings.saved.developer();
        self.settings.saved.developer_mode = on;
        if self.settings.saved.developer() != listed {
            self.refresh_projects(ctx);
        }
        if !on {
            self.settings.saved.agent_access = false;
            self.settings.saved.agent_gates_changed();
        }
        crate::online::join::set_developer_mode(self.settings.saved.developer_chosen());
        if !on {
            crate::dev::agent_runner::stop()?;
        }
        Ok(())
    }

    /// The project with this repo, listed or added.
    /// Text that must not leave the PC in a report: the user's name and folders.
    /// The agent runner may start or go on: Developer mode, agent access and its own switch.
    pub(crate) fn agent_runner_allowed(&self) -> Result<(), String> {
        if self.settings.saved.developer()
            && self.settings.saved.agent_access
            && self.settings.saved.agent_runner_on
        {
            Ok(())
        } else {
            Err(msg_str!(
                "The agent runner needs Developer mode, agent access and its own switch on."
            )
            .into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Saved;

    /// `ROMEVI_TELEMETRY` as a game with `link` hears the launcher's word now: the start's
    /// environment and the pipe's two answers read the same one.
    fn telemetry_now(link: &crate::online::join::GameLink) -> String {
        let env = link.env();
        let (_, value) = env
            .iter()
            .find(|(name, _)| *name == "ROMEVI_TELEMETRY")
            .unwrap();
        value.clone()
    }

    #[test]
    fn developer_mode_turns_telemetry_off_and_back_on_while_a_game_runs() {
        let ctx = Ctx::new(|| {});
        let mut app = App::without_background(ctx.clone(), Saved::default());
        // The notice on what ROME VI records is accepted: recorded, except in Developer mode.
        crate::online::join::set_telemetry_notice(true);
        let link = crate::online::join::GameLink::start("127.0.0.1:46060", "", None, None).unwrap();
        assert_eq!(telemetry_now(&link), "1");
        // Agent access turns Developer mode on, and leaves it on when it goes.
        app.set_agent_access(true).unwrap();
        assert_eq!(telemetry_now(&link), "0");
        app.set_agent_access(false).unwrap();
        assert_eq!(telemetry_now(&link), "0");
        // The saved values change first, so the library (the network) is not read again here.
        app.settings.saved.developer_mode = false;
        app.set_developer_mode(&ctx, false).unwrap();
        assert_eq!(telemetry_now(&link), "1");
        app.settings.saved.developer_mode = true;
        app.set_developer_mode(&ctx, true).unwrap();
        assert_eq!(telemetry_now(&link), "0");
        app.settings.saved.developer_mode = false;
        app.set_developer_mode(&ctx, false).unwrap();
        assert_eq!(telemetry_now(&link), "1");
    }
}
