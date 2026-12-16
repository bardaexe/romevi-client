// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Developer mode: tools, the test harness, the agent runner.
// Each function sends one of the launcher's actions (launcher/actions.rs) and answers what it answers.

import { act, backend } from "./backend"
import type { AgentEventsView, HarnessScenarios, HarnessSummary, RuntimeReport } from "./types/developer"

export function setAgentAccess(enabled: boolean): Promise<unknown> {
  return act({ type: "set_agent_access", enabled })
}

export function setDeveloper(options: { developer_mode?: boolean; keep_log_history?: boolean; verbose_builds?: boolean; diagnostics_builds?: boolean }): Promise<unknown> {
  return act({ type: "set_developer", ...options })
}

export function installDevTool(id: string): Promise<unknown> {
  return act({ type: "install_dev_tool", id })
}

export function devRun(repo: string): Promise<unknown> {
  return act({ type: "dev_run", repo })
}

export function runHarness(repo: string, scenario: string, minutes?: number): Promise<unknown> {
  return act({ type: "harness_run", repo, scenario, minutes })
}

export function getHarnessScenarios(repo: string): Promise<HarnessScenarios> {
  return act({ type: "harness_scenarios", repo })
}

export function getHarnessResults(repo?: string, last?: number): Promise<HarnessSummary[]> {
  return act({ type: "harness_results", repo, last })
}

export function openHarnessResult(file: string): Promise<unknown> {
  return act({ type: "harness_open", file })
}

export function setHarness(on: boolean): Promise<unknown> {
  return act({ type: "set_harness", on })
}

export function getRuntimeDeps(repo?: string): Promise<RuntimeReport> {
  return act({ type: "runtime_deps", repo })
}

export function openDevToolPage(id: string): Promise<unknown> {
  return act({ type: "open_dev_tool_page", id })
}

export function installAgentSkill(): Promise<string> {
  return act({ type: "install_agent_skill" })
}

export function setAgentRunner(options: { on?: boolean; agent?: string; auto_approve?: boolean }): Promise<unknown> {
  return act({ type: "set_agent_runner", ...options })
}

export function startAgent(repo: string, prompt: string): Promise<unknown> {
  return act({ type: "agent_start", repo, prompt })
}

export function stopAgent(): Promise<unknown> {
  return act({ type: "agent_stop" })
}

export function approveAgent(id: string, approved: boolean): Promise<unknown> {
  return act({ type: "agent_approve", id, approved })
}

/** The agent runner's events from number `from` on (main.rs agent_events), as `jobLog` gives a job's lines. */
export async function agentEvents(from: number): Promise<AgentEventsView> {
  return (await backend()).agentEvents(from)
}
