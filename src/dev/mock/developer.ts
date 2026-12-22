// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Developer mode in the mock: tools, the test harness and a faked agent run.

import type { Action, AgentEvent, HarnessScenarios } from "@/lib/types"
import { CHANGED, changed, DEVELOPER_ROLE, SKIP, state } from "./state"

/** The mock agent's pace: between its steps, after an answer, and for a developer tool install, in milliseconds. */
const AGENT_STEP_MS = 600
/** How many harness results the mock gives when none is asked for. */
const DEFAULT_RESULTS = 10
/** Milliseconds in a second. */
const MS_PER_SECOND = 1000
/** The characters of a compact ISO time up to its seconds ("20261216T142233"). */
const STAMP_LENGTH = 15
const AGENT_ANSWER_MS = 700
const DEV_INSTALL_MS = 1500

// A short faked agent run: it reads the project, makes a patch and asks to apply it (one approval
// request), then applies it and ends with a summary. Stop ends it at once.
let agentTimers: ReturnType<typeof setTimeout>[] = []
function agentPush(...events: AgentEvent[]) {
  state.agentRunner.events.push(...events)
  changed()
}
function agentDone(stopped: boolean) {
  agentTimers.forEach(clearTimeout)
  agentTimers = []
  for (const id of state.agentRunner.pending) agentPush({ kind: "answer", id, approved: false, note: "ended" })
  state.agentRunner.pending = []
  state.agentRunner.running = false
  agentPush({ kind: "done", code: stopped ? null : 0, stopped })
}
function mockAgentRun(repo: string) {
  const runner = state.agentRunner
  Object.assign(runner, { repo, running: true, events: [], pending: [] })
  const steps: (() => void)[] = [
    () => agentPush({ kind: "text", text: "I'll start with the launcher's status and the last job's log." }),
    () => agentPush({ kind: "tool", name: "romevi.status", args: "{}" }, { kind: "result", text: "Developer mode: on\nAgent access: on\n2 projects installed", error: false }),
    () => agentPush({ kind: "tool", name: "romevi.log", args: JSON.stringify({ repo }) }, { kind: "result", text: "error[E0425]: cannot find value `fps_cap` in this scope\n  --> src/render.rs:212:9", error: false }),
    () => agentPush({ kind: "text", text: "The build fails on a renamed field. A one-line change in src/render.rs fixes it." }),
    () => agentPush({ kind: "tool", name: "Edit", args: JSON.stringify({ file_path: "src/render.rs" }) }, { kind: "tool", name: "romevi.patch_export", args: JSON.stringify({ repo, out: "fix-fps-cap.patch" }) }),
    () => {
      const id = "mock-1"
      agentPush({
        kind: "approval",
        id,
        tool: "patch_apply",
        args: JSON.stringify({ repo, file: "fix-fps-cap.patch" }),
        summary: `Apply the patch fix-fps-cap.patch to ${repo}'s clone (working tree only, not committed).`,
        detail: "diff --git a/src/render.rs b/src/render.rs\n--- a/src/render.rs\n+++ b/src/render.rs\n@@ -209,7 +209,7 @@\n     let frame = clock.next();\n-    fps_cap.wait(frame);\n+    frame_cap.wait(frame);\n     present(frame);",
      })
      if (runner.auto && state.agentAccess) mockAgentAnswer(id, true, "auto")
      else runner.pending.push(id)
    },
  ]
  agentTimers = steps.map((step, i) => setTimeout(step, AGENT_STEP_MS * (i + 1)))
}
function mockAgentAnswer(id: string, approved: boolean, note: string | null) {
  const runner = state.agentRunner
  runner.pending = runner.pending.filter((p) => p !== id)
  agentPush({ kind: "answer", id, approved, note: approved ? note : "the player denied it" })
  agentTimers.push(
    setTimeout(() => {
      if (approved) {
        agentPush({ kind: "result", text: "Applied to the working tree.", error: false })
        agentPush({ kind: "text", text: "Applied the patch. Run Fix and verify, then Play to check the frame cap." })
      } else {
        agentPush({ kind: "result", text: "The player did not approve patch_apply in the launcher.", error: true })
        agentPush({ kind: "text", text: "Stopped without changing anything. The patch is in fix-fps-cap.patch if you want to apply it later." })
      }
      agentDone(false)
    }, AGENT_ANSWER_MS),
  )
}

/** The developer actions, as the launcher answers them; SKIP for another area's action. */
export async function actDeveloper(action: Action): Promise<unknown> {
  switch (action.type) {
    case "set_agent_access":
      if (action.enabled && !DEVELOPER_ROLE) throw new Error("Developer mode needs a ROME VI account with the developer role.")
      state.agentAccess = action.enabled
      if (action.enabled) state.developer.on = true
      break
    case "set_developer":
      if (action.developer_mode !== undefined) {
        if (action.developer_mode && !DEVELOPER_ROLE) throw new Error("Developer mode needs a ROME VI account with the developer role.")
        state.developer.on = action.developer_mode
        if (!action.developer_mode) state.agentAccess = false
      }
      if (action.keep_log_history !== undefined) state.developer.keep_log_history = action.keep_log_history
      if (action.verbose_builds !== undefined) state.developer.verbose_builds = action.verbose_builds
      if (action.diagnostics_builds !== undefined) state.developer.diagnostics_builds = action.diagnostics_builds
      if (action.switch_in_place !== undefined) state.developer.switch_in_place = action.switch_in_place
      break
    case "install_dev_tool": {
      const id = action.id
      state.devInstalls[id] = "running"
      setTimeout(() => {
        state.devInstalls[id] = "done"
        changed()
      }, DEV_INSTALL_MS)
      break
    }
    case "set_agent_runner":
      if (action.on !== undefined) state.agentRunner.on = action.on
      if (action.agent !== undefined) state.agentRunner.agent = action.agent
      if (action.auto_approve !== undefined) state.agentRunner.auto = action.auto_approve
      break
    case "agent_start":
      mockAgentRun(action.repo)
      break
    case "agent_stop":
      if (state.agentRunner.running) agentDone(true)
      break
    case "agent_approve":
      mockAgentAnswer(action.id, action.approved, null)
      break
    case "install_agent_skill":
      return "~/.claude/skills/romevi"
    case "open_dev_tool_page":
    case "dev_run":
      break
    case "set_harness":
      state.harnessOn = action.on
      break
    case "harness_scenarios":
      return {
        scenarios: [
          { name: "boot", description: "Still running after 60 s, with no crash.", timeout_s: 60, min_alive_s: 60, pass_markers: [], fail_markers: [], env: {}, args: [], source: "builtin" },
          { name: "smoke", description: "The first frame (or a pass marker) within 5 minutes, with no crash.", timeout_s: 300, min_alive_s: 0, pass_markers: ["first frame presented"], fail_markers: [], env: {}, args: [], source: "builtin" },
          { name: "soak", description: "Runs for 10 minutes (--minutes to change): peak memory and frame rate.", timeout_s: 600, min_alive_s: 600, pass_markers: [], fail_markers: [], env: {}, args: [], source: "builtin" },
          { name: "rt-off", description: "Boot with ray tracing off.", timeout_s: 90, min_alive_s: 60, pass_markers: [], fail_markers: [], env: { VICTORY_RT: "0" }, args: [], source: "repo" },
        ],
        problems: [],
      } satisfies HarnessScenarios
    case "harness_results":
      return state.harnessVerdicts.filter((v) => !action.repo || v.repo === action.repo).slice(0, action.last ?? DEFAULT_RESULTS)
    case "harness_run": {
      const finished_at = Math.floor(Date.now() / MS_PER_SECOND)
      const stamp = new Date(finished_at * MS_PER_SECOND).toISOString().replace(/[-:]/g, "").slice(0, STAMP_LENGTH) + "Z"
      state.harnessVerdicts = [
        { file: `${action.repo.replace(/[^A-Za-z0-9_.-]/g, "_")}-${stamp}.json`, repo: action.repo, scenario: action.scenario, result: "pass", finished_at, duration_s: 60, reasons: [] },
        ...state.harnessVerdicts,
      ]
      break
    }
    case "harness_open":
      break
    case "runtime_deps":
      return {
        system: "windows",
        deps: [
          { id: "d3d12", name: "Direct3D 12 (d3d12.dll)", found: true, detail: null, required: true },
          { id: "dxgi", name: "DXGI (dxgi.dll)", found: true, detail: null, required: true },
          { id: "vcruntime", name: "Visual C++ runtime (vcruntime140.dll)", found: true, detail: null, required: true },
          { id: "vulkan", name: "Vulkan loader (vulkan-1.dll)", found: false, detail: null, required: false },
        ],
        program: null,
        program_kind: null,
        libraries: [],
        notes: [],
      }
    default:
      return SKIP
  }
  return CHANGED
}
