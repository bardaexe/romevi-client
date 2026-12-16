// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the window shows of an agent run: the runner, its agents, the run and its events.

use crate::dev::agent_runner::chosen;
use crate::dev::agent_runner::installed;
use crate::dev::agent_runner::set_auto_approve;
use crate::dev::agent_runner::Event;
use crate::dev::agent_runner::RUN;
use serde::Serialize;
/// The runner as Settings shows it.
#[derive(Serialize)]
pub(crate) struct RunnerView {
    on: bool,
    /// The agent a run uses (the choice when installed, else the first installed one).
    agent: Option<&'static str>,
    /// The agents on the PATH.
    agents: Vec<AgentView>,
    run: Option<RunView>,
    /// Every changing step is approved without asking.
    auto_approve: bool,
}

#[derive(Serialize)]
pub(crate) struct AgentView {
    id: &'static str,
    name: &'static str,
}

#[derive(Serialize)]
pub(crate) struct RunView {
    repo: String,
    agent: &'static str,
    running: bool,
    /// Every event so far, counting those dropped from memory: the window asks for the new ones.
    events: usize,
    /// Approval requests waiting for the player, by id.
    pending: Vec<String>,
}

/// The runner for Settings; `auto_approve` (every gate on) also goes to the watcher.
pub(crate) fn view(on: bool, saved_agent: Option<&str>, auto_approve: bool) -> RunnerView {
    set_auto_approve(auto_approve);
    let run = RUN.lock().unwrap();
    RunnerView {
        on,
        agent: chosen(saved_agent).map(|a| a.id),
        agents: installed()
            .into_iter()
            .map(|agent| AgentView {
                id: agent.id,
                name: agent.name,
            })
            .collect(),
        auto_approve,
        run: run.as_ref().map(|run| RunView {
            repo: run.repo.clone(),
            agent: run.agent,
            running: run.running,
            events: run.omitted + run.events.len(),
            pending: run.pending.clone(),
        }),
    }
}

/// The run's events from number `from` on (those dropped from memory are skipped).
#[derive(Serialize)]
pub(crate) struct EventsView {
    from: usize,
    events: Vec<Event>,
    omitted: usize,
}

pub(crate) fn events_from(from: usize) -> EventsView {
    let run = RUN.lock().unwrap();
    let Some(current) = run.as_ref() else {
        return EventsView {
            from: 0,
            events: Vec::new(),
            omitted: 0,
        };
    };
    let start = from.max(current.omitted);
    EventsView {
        from: start,
        events: current
            .events
            .iter()
            .skip(start - current.omitted)
            .cloned()
            .collect(),
        omitted: current.omitted,
    }
}
