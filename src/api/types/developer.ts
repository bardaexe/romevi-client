// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Developer mode: tools, the test harness, the agent runner.

/** Where a developer tool's install is (src-tauri/src/dev_tools.rs). */
export type DevToolInstall = { state: "running" } | { state: "done" } | { state: "failed"; error: string }

/** A recommended or optional developer tool. `name` is the product's own name. */
export interface DevToolView {
  id: string
  name: string
  tier: "recommended" | "optional"
  found: boolean
  /** The launcher can install it here; otherwise only its page opens. */
  installable: boolean
  page: string
  install: DevToolInstall | null
}

/** What builds need around them on this PC (src-tauri/src/runtime_deps.rs). Names are the parts' own. */
export interface RuntimeReport {
  system: "windows" | "macos" | "linux"
  deps: { id: string; name: string; found: boolean; detail: string | null; required: boolean }[]
  program: string | null
  program_kind: "windows" | "native" | null
  libraries: { name: string; path: string | null }[]
  notes: string[]
}

/** One thing an agent run did (src-tauri/src/agent_runner.rs Event). */
export type AgentEvent =
  | { kind: "text"; text: string }
  | { kind: "tool"; name: string; args: string }
  | { kind: "result"; text: string; error: boolean }
  | { kind: "approval"; id: string; tool: string; args: string; summary: string; detail: string | null }
  /** The answer to an approval: the player's, "auto" when approved automatically, or a lapse. */
  | { kind: "answer"; id: string; approved: boolean; note: string | null }
  | { kind: "error"; text: string }
  | { kind: "done"; code: number | null; stopped: boolean }

/** Settings › Developer › Agent runner. `agents` are the ones on the PATH; `agent` the one a run uses. */
export interface AgentRunnerView {
  on: boolean
  agent: string | null
  agents: { id: string; name: string }[]
  auto_approve: boolean
  run: {
    repo: string
    agent: string
    running: boolean
    /** Every event so far; the window asks for the new ones (agentEvents). */
    events: number
    /** Approval requests waiting for the player, by id. */
    pending: string[]
  } | null
}

/** The run's events from number `from` on, as LogView gives a job's lines. */
export interface AgentEventsView {
  from: number
  events: AgentEvent[]
  omitted: number
}

/** Settings › Developer (src-tauri/src/api/view/developer.rs DeveloperView). */
export interface DeveloperView {
  on: boolean
  /** The account has the developer role: Developer mode may be turned on. */
  allowed: boolean
  keep_log_history: boolean
  verbose_builds: boolean
  diagnostics_builds: boolean
  /** "Switch servers in place": a switch keeps the game running when the game says it can (off: every switch restarts it). */
  switch_in_place: boolean
  logs_dir: string
  /** The agent kit's folder (agent tool, MCP server, guide), written while Developer mode is on. */
  kit_dir: string | null
  tools: DevToolView[]
  /** The agent runner (src-tauri/src/agent_runner.rs), while Developer mode is on. */
  agent_runner?: AgentRunnerView | null
  /** Settings › Developer › Test harness is on (src-tauri/src/harness.rs). */
  harness_on: boolean
  /** The newest harness verdict of any project, while Developer mode and the harness are on. */
  harness_last: HarnessSummary | null
}

export type HarnessResult = "pass" | "fail" | "error"

/** A test harness verdict as the window lists it (harness.rs Summary). */
export interface HarnessSummary {
  /** Its file's name in logs/harness/. */
  file: string
  repo: string
  scenario: string
  result: HarnessResult
  /** Unix seconds. */
  finished_at: number
  duration_s: number
  reasons: string[]
}

/** A test harness scenario (harness.rs Scenario). */
export interface HarnessScenario {
  name: string
  description: string
  timeout_s: number
  min_alive_s: number
  pass_markers: string[]
  fail_markers: string[]
  env: Record<string, string>
  args: string[]
  source: "builtin" | "repo" | "workspace"
}

/** What `harness_scenarios` answers: the scenarios, and the scenario files that were skipped. */
export interface HarnessScenarios {
  scenarios: HarnessScenario[]
  problems: string[]
}

/** What the window can ask the launcher to do about developer mode: tools, the test harness, the agent runner (the `act` command). */
export type DeveloperAction =
  | { type: "set_agent_access"; enabled: boolean }
  | { type: "set_developer"; developer_mode?: boolean; keep_log_history?: boolean; verbose_builds?: boolean; diagnostics_builds?: boolean; switch_in_place?: boolean }
  | { type: "install_dev_tool"; id: string }
  | { type: "dev_run"; repo: string }
  | { type: "harness_run"; repo: string; scenario: string; minutes?: number }
  | { type: "harness_scenarios"; repo: string }
  | { type: "harness_results"; repo?: string; last?: number }
  | { type: "harness_open"; file: string }
  | { type: "set_harness"; on: boolean }
  | { type: "runtime_deps"; repo?: string }
  | { type: "open_dev_tool_page"; id: string }
  | { type: "install_agent_skill" }
  | { type: "set_agent_runner"; on?: boolean; agent?: string; auto_approve?: boolean }
  | { type: "agent_start"; repo: string; prompt: string }
  | { type: "agent_stop" }
  | { type: "agent_approve"; id: string; approved: boolean }
