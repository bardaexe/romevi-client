// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect, useMemo, useState } from "react"
import { toast } from "sonner"
import { Check, ChevronLeft, ChevronRight, ExternalLink, FolderOpen } from "lucide-react"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Select } from "@/components/ui/select"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { AgentRunnerPage } from "@/features/settings/agent-runner"
import { sessionWhen } from "@/features/bench/format"
import { ResponsibilityDialog } from "@/features/shared/responsibility"
import { formatList, t as translate, useT } from "@/i18n"
import { copyText } from "@/lib/api"
import { allProjects, run, useStore } from "@/lib/store"
import type { DevToolView, HarnessResult, HarnessScenarios, HarnessSummary, ResponsibilityId, RuntimeReport } from "@/lib/types"
import { cn } from "@/lib/utils"

type Page = "logs" | "agents" | "runner" | "runtime" | "harness" | "tools"

/**
 * Settings › Developer: the Developer mode switch behind its warning, then four rows that each
 * open their own page (logs and builds, AI agents, runtime, tools), so the section stays short.
 */
export function DeveloperGroups() {
  const t = useT()
  const snap = useStore((x) => x.snap)!
  const s = snap.settings
  const dev = s.developer
  const [page, setPage] = useState<Page | null>(null)
  const [asking, setAsking] = useState<ResponsibilityId | null>(null)
  const after: Record<string, () => void> = {
    "dev-mode": () => void run({ type: "set_developer", developer_mode: true }),
    "agent-access": () => void run({ type: "set_agent_access", enabled: true }),
  }
  // Each warning is asked once; the switch only moves after Continue.
  const ask = (id: ResponsibilityId) => (s.acknowledged.includes(id) ? after[id]() : setAsking(id))
  const dialog = asking && (
    <ResponsibilityDialog open onOpenChange={(open) => !open && setAsking(null)} id={asking} onAccept={() => after[asking]()} />
  )

  if (dev.on && page) {
    return (
      <>
        <button type="button" onClick={() => setPage(null)} className="-mt-6 flex cursor-pointer items-center gap-1 text-secondary text-fg-3 hover:text-fg">
          <ChevronLeft className="size-4" /> {t("common.back")}
        </button>
        {page === "logs" && <LogsPage />}
        {page === "agents" && <AgentsPage askAccess={() => ask("agent-access")} />}
        {page === "runtime" && <RuntimePage />}
        {page === "harness" && <HarnessPage />}
        {page === "tools" && <ToolsPage />}
        {page === "runner" && <AgentRunnerPage openTools={() => setPage("tools")} />}
        {dialog}
      </>
    )
  }

  const recommended = dev.tools.filter((x) => x.tier === "recommended")
  const installed = recommended.filter(isInstalled).length
  // Off, the agent that is ready, or the project an agent works on.
  const runner = dev.agent_runner
  const runnerAgent = runner?.agents.find((a) => a.id === runner.agent)
  const runnerProject = runner?.run?.running ? (allProjects(snap).find((p) => p.repo === runner.run?.repo)?.name) ?? runner.run.repo : null
  const runnerHint =
    !runner?.on || !s.agent_access
      ? t("settings.developer.nav.runnerOff")
      : runnerProject
        ? t("settings.developer.nav.runnerRunning", { project: runnerProject })
        : runnerAgent
          ? t("settings.developer.nav.runnerReady", { agent: runnerAgent.name })
          : t("settings.developer.runner.noAgents")
  const logsOn = [
    dev.keep_log_history && t("settings.developer.logs.history"),
    dev.verbose_builds && t("settings.developer.logs.verbose"),
    dev.diagnostics_builds && t("settings.developer.logs.diagnostics"),
  ].filter((x): x is string => !!x)
  return (
    <>
      <Group description={t("settings.developer.intro")}>
        <Row label={t("settings.developer.mode")} hint={dev.allowed || dev.on ? t("settings.developer.modeHint") : t("settings.developer.modeLocked")}>
          <Switch
            checked={dev.on}
            // Locked without the developer role; still turns off if it is somehow on.
            disabled={!dev.allowed && !dev.on}
            onCheckedChange={(v) => (v ? ask("dev-mode") : void run({ type: "set_developer", developer_mode: false }))}
            aria-label={t("settings.developer.mode")}
          />
        </Row>
      </Group>
      {dev.on && (
        <Group>
          <NavRow label={t("settings.developer.logs.title")} hint={logsOn.length ? formatList(logsOn) : t("settings.developer.nav.allOff")} open={() => setPage("logs")} />
          <NavRow label={t("settings.developer.agents.title")} hint={s.agent_access ? t("settings.developer.nav.agentsOn") : t("settings.developer.nav.agentsOff")} open={() => setPage("agents")} />
          <NavRow label={t("settings.developer.runner.title")} hint={runnerHint} open={() => setPage("runner")} />
          <NavRow label={t("settings.developer.runtime.title")} hint={t("settings.developer.nav.runtime")} open={() => setPage("runtime")} />
          <NavRow label={t("settings.developer.harness.title")} hint={harnessStatus(dev.harness_on, dev.harness_last)} open={() => setPage("harness")} />
          <NavRow
            label={t("settings.developer.nav.tools")}
            hint={installed === recommended.length ? t("settings.developer.nav.toolsAll") : t("settings.developer.nav.toolsSome", { installed, total: recommended.length })}
            open={() => setPage("tools")}
          />
        </Group>
      )}
      {dialog}
    </>
  )
}

/** A row that opens one of the section's pages. */
function NavRow({ label, hint, open }: { label: string; hint: string; open(): void }) {
  return (
    <button type="button" onClick={open} className="group block w-full cursor-pointer text-start">
      <Row label={label} hint={hint}>
        <ChevronRight className="size-4 text-fg-4 group-hover:text-fg" aria-hidden />
      </Row>
    </button>
  )
}

const isInstalled = (tool: DevToolView) => tool.found || tool.install?.state === "done"

function LogsPage() {
  const t = useT()
  const dev = useStore((x) => x.snap)!.settings.developer
  return (
    <Group title={t("settings.developer.logs.title")}>
      <SwitchRow label={t("settings.developer.logs.history")} hint={t("settings.developer.logs.historyHint")} checked={dev.keep_log_history} set={(v) => void run({ type: "set_developer", keep_log_history: v })} />
      <SwitchRow label={t("settings.developer.logs.verbose")} hint={t("settings.developer.logs.verboseHint")} checked={dev.verbose_builds} set={(v) => void run({ type: "set_developer", verbose_builds: v })} />
      <SwitchRow label={t("settings.developer.logs.diagnostics")} hint={t("settings.developer.logs.diagnosticsHint")} checked={dev.diagnostics_builds} set={(v) => void run({ type: "set_developer", diagnostics_builds: v })} />
      <Row label={t("settings.developer.logs.folder")}>
        <Button size="sm" variant="ghost" onClick={() => void run({ type: "open", what: "logs" })} aria-label={t("common.openFolder")}><FolderOpen /></Button>
      </Row>
    </Group>
  )
}

function AgentsPage({ askAccess }: { askAccess(): void }) {
  const t = useT()
  const s = useStore((x) => x.snap)!.settings
  const kit = s.developer.kit_dir
  return (
    <Group title={t("settings.developer.agents.title")}>
      <SwitchRow
        label={t("settings.developer.agents.access")}
        hint={t("settings.developer.agents.accessHint")}
        checked={s.agent_access}
        set={(v) => (v ? askAccess() : void run({ type: "set_agent_access", enabled: false }))}
      />
      {kit && (
        <>
          <Row label={t("settings.developer.agents.connect")} hint={t("settings.developer.agents.connectHint")}>
            <CopyButton label={t("settings.developer.agents.copyClaude")} text={claudeCommand(kit)} />
            <CopyButton label={t("settings.developer.agents.copyCodex")} text={codexCommand(kit)} />
            <CopyButton label={t("settings.developer.agents.copyJson")} text={mcpJson(kit)} />
          </Row>
          <SkillRow />
          <Row label={t("settings.developer.agents.kit")} hint={t("settings.developer.agents.kitHint")}>
            <Button size="sm" variant="ghost" onClick={() => void run({ type: "open", what: "agent_kit" })} aria-label={t("common.openFolder")}><FolderOpen /></Button>
          </Row>
        </>
      )}
    </Group>
  )
}

/** Recommended tools that are missing, one line for the installed ones, and the optional ones on request. */
function ToolsPage() {
  const t = useT()
  const tools = useStore((x) => x.snap)!.settings.developer.tools
  const [showOptional, setShowOptional] = useState(false)
  const recommended = tools.filter((x) => x.tier === "recommended")
  const optional = tools.filter((x) => x.tier === "optional")
  const missing = recommended.filter((x) => !isInstalled(x))
  const have = tools.filter(isInstalled)
  return (
    <>
      <Group title={t("settings.developer.tools.recommended")} description={t("settings.developer.tools.recommendedHint")}>
        {missing.map((tool) => (
          <ToolRow key={tool.id} tool={tool} />
        ))}
        {have.length > 0 && <Row label={t("settings.developer.tools.installed")} hint={formatList(have.map((x) => x.name))} />}
      </Group>
      <Group
        title={t("settings.developer.tools.optional")}
        description={t("settings.developer.tools.optionalHint")}
        action={
          <Button size="sm" variant="ghost" onClick={() => setShowOptional((v) => !v)}>
            {showOptional ? t("settings.developer.tools.hide") : t("settings.developer.tools.show", { count: optional.filter((x) => !isInstalled(x)).length })}
          </Button>
        }
      >
        {showOptional && optional.filter((x) => !isInstalled(x)).map((tool) => <ToolRow key={tool.id} tool={tool} />)}
      </Group>
    </>
  )
}

/**
 * What builds need around them here (the Mac runner, Linux's Vulkan, Windows' runtimes), looked at
 * when asked, and where Run in console (a project's menu) keeps its output and scripts.
 */
function RuntimePage() {
  const t = useT()
  const [report, setReport] = useState<RuntimeReport | null>(null)
  const [checking, setChecking] = useState(false)
  const check = async () => {
    setChecking(true)
    const found = await run<RuntimeReport>({ type: "runtime_deps" })
    setChecking(false)
    if (found) setReport(found)
  }
  return (
    <Group title={t("settings.developer.runtime.title")} description={t("settings.developer.runtime.description")}>
      <Row label={t("settings.developer.runtime.check")} hint={t("settings.developer.runtime.checkHint")}>
        <Button size="sm" disabled={checking} onClick={() => void check()}>
          {checking && <Spinner />} {report ? t("settings.developer.runtime.again") : t("settings.developer.runtime.run")}
        </Button>
      </Row>
      {report?.deps.map((dep) => (
        <Row key={dep.id} label={dep.name} hint={dep.detail ?? undefined}>
          <span className={cn("text-secondary", dep.found ? "text-fg-3" : dep.required ? "text-bad" : "text-fg-4")}>
            {dep.found ? t("settings.developer.runtime.found") : dep.required ? t("settings.developer.runtime.missing") : t("settings.developer.runtime.absent")}
          </span>
        </Row>
      ))}
      {report && report.notes.length > 0 && (
        <div className="space-y-1 py-3 text-secondary text-fg-3" data-selectable>
          {report.notes.map((note) => (
            <p key={note}>{note}</p>
          ))}
        </div>
      )}
      <Row label={t("settings.developer.runtime.runs")} hint={t("settings.developer.runtime.runsHint")}>
        <Button size="sm" variant="ghost" onClick={() => void run({ type: "open", what: "dev_runs" })} aria-label={t("common.openFolder")}><FolderOpen /></Button>
      </Row>
    </Group>
  )
}

/** The Test harness row's line: off, on with no runs, or the newest verdict. */
function harnessStatus(on: boolean, last: HarnessSummary | null): string {
  if (!on) return translate("settings.developer.harness.off")
  if (!last) return translate("settings.developer.harness.none")
  return translate("settings.developer.harness.last", { result: resultWord(last.result), scenario: last.scenario, when: sessionWhen(last.finished_at) })
}

const RESULT_WORDS = { pass: "settings.developer.harness.pass", fail: "settings.developer.harness.fail", error: "settings.developer.harness.error" } as const
const resultWord = (result: HarnessResult) => translate(RESULT_WORDS[result])
const RESULT_TONE: Record<HarnessResult, string> = { pass: "text-ok", fail: "text-bad", error: "text-warn" }
const BUILTIN_SCENARIOS = {
  boot: "settings.developer.harness.scenarios.boot",
  smoke: "settings.developer.harness.scenarios.smoke",
  soak: "settings.developer.harness.scenarios.soak",
} as const

/**
 * Settings › Developer › Test harness (src-tauri/src/harness.rs): only its switch until it is
 * on; then an installed project, a scenario and Run, and that project's last verdicts, each
 * opening its JSON. Agents run the same with `harness` (CLI, agent tool, MCP).
 */
function HarnessPage() {
  const t = useT()
  const snap = useStore((x) => x.snap)!
  const on = snap.settings.developer.harness_on
  const busy = snap.job.running
  const newest = snap.settings.developer.harness_last?.file
  const installed = useMemo(() => [...snap.custom, ...snap.list.items].filter((p) => p.installed && p.runnable), [snap.custom, snap.list])
  const [chosen, setChosen] = useState("")
  const repo = installed.some((p) => p.repo === chosen) ? chosen : (installed[0]?.repo ?? "")
  const [found, setFound] = useState<HarnessScenarios | null>(null)
  const [picked, setPicked] = useState("boot")
  const [verdicts, setVerdicts] = useState<HarnessSummary[]>([])
  useEffect(() => {
    if (!on || !repo) return
    let live = true
    void run<HarnessScenarios>({ type: "harness_scenarios", repo }).then((x) => live && x && setFound(x))
    return () => {
      live = false
    }
  }, [on, repo])
  // Again after each run: the newest verdict's file changes.
  useEffect(() => {
    if (!on || !repo) return
    let live = true
    void run<HarnessSummary[]>({ type: "harness_results", repo, last: 5 }).then((x) => live && x && setVerdicts(x))
    return () => {
      live = false
    }
  }, [on, repo, newest])
  const scenarios = found?.scenarios ?? []
  const scenario = scenarios.find((x) => x.name === picked) ?? scenarios[0]
  const describe = (name: string, source: string, own: string) =>
    source === "builtin" && name in BUILTIN_SCENARIOS ? t(BUILTIN_SCENARIOS[name as keyof typeof BUILTIN_SCENARIOS]) : own
  return (
    <>
      <Group title={t("settings.developer.harness.title")} description={t("settings.developer.harness.description")}>
        <SwitchRow label={t("settings.developer.harness.on")} hint={t("settings.developer.harness.onHint")} checked={on} set={(v) => void run({ type: "set_harness", on: v })} />
        {on && installed.length === 0 && <Row label={t("settings.developer.harness.noProjects")} />}
        {on && installed.length > 0 && (
          <>
            <Row label={t("settings.developer.harness.project")} hint={t("settings.developer.harness.projectHint")}>
              <Select value={repo} options={installed.map((p) => ({ value: p.repo, label: p.name }))} onChange={setChosen} label={t("settings.developer.harness.project")} />
            </Row>
            <Row
              label={t("settings.developer.harness.scenario")}
              hint={busy ? t("settings.developer.harness.busy") : scenario ? describe(scenario.name, scenario.source, scenario.description) : undefined}
            >
              {scenario && (
                <Select value={scenario.name} options={scenarios.map((x) => ({ value: x.name, label: x.name }))} onChange={setPicked} label={t("settings.developer.harness.scenario")} className="min-w-32" />
              )}
              <Button size="sm" disabled={busy || !scenario} onClick={() => scenario && void run({ type: "harness_run", repo, scenario: scenario.name })}>
                {busy && <Spinner />} {t("settings.developer.harness.run")}
              </Button>
            </Row>
            {found?.problems.map((problem) => <Row key={problem} label={t("settings.developer.harness.skipped", { problem })} />)}
          </>
        )}
      </Group>
      {on && repo && (
        <Group title={t("settings.developer.harness.results")}>
          {verdicts.length === 0 && <Row label={t("settings.developer.harness.noResults")} />}
          {verdicts.map((v) => (
            <button key={v.file} type="button" onClick={() => void run({ type: "harness_open", file: v.file })} className="group block w-full cursor-pointer text-start">
              <Row
                label={<span className={RESULT_TONE[v.result]}>{resultWord(v.result)}</span>}
                hint={[t("settings.developer.harness.row", { scenario: v.scenario, when: sessionWhen(v.finished_at) }), v.reasons[0]].filter(Boolean).join(". ")}
              >
                <ExternalLink className="size-4 text-fg-4 group-hover:text-fg" aria-hidden />
              </Row>
            </button>
          ))}
          <Row label={t("settings.developer.harness.folder")} hint={t("settings.developer.harness.folderHint")}>
            <Button size="sm" variant="ghost" onClick={() => void run({ type: "open", what: "harness" })} aria-label={t("common.openFolder")}>
              <FolderOpen />
            </Button>
          </Row>
        </Group>
      )}
    </>
  )
}

/** Copies the agent kit's Claude Code skill to ~/.claude/skills/romevi (dev_kit.rs). */
function SkillRow() {
  const t = useT()
  const [busy, setBusy] = useState(false)
  const install = async () => {
    setBusy(true)
    const path = await run<string>({ type: "install_agent_skill" })
    setBusy(false)
    if (path) toast.success(t("settings.developer.agents.skillInstalled", { path }))
  }
  return (
    <Row label={t("settings.developer.agents.skill")} hint={t("settings.developer.agents.skillHint")}>
      <Button size="sm" disabled={busy} onClick={() => void install()}>
        {busy && <Spinner />} {t("settings.developer.agents.installSkill")}
      </Button>
    </Row>
  )
}

function SwitchRow({ label, hint, checked, set }: { label: string; hint: string; checked: boolean; set(v: boolean): void }) {
  return (
    <Row label={label} hint={hint}>
      <Switch checked={checked} onCheckedChange={set} aria-label={label} />
    </Row>
  )
}

/** The MCP server in the agent kit, for a command line: the path quoted. */
const server = (kit: string) => JSON.stringify(`${kit}${kit.includes("\\") ? "\\" : "/"}romevi-mcp.mjs`)
const claudeCommand = (kit: string) => `claude mcp add --transport stdio romevi -- node ${server(kit)}`
const codexCommand = (kit: string) => `codex mcp add romevi -- node ${server(kit)}`
const mcpJson = (kit: string) =>
  JSON.stringify({ mcpServers: { romevi: { command: "node", args: [JSON.parse(server(kit))] } } }, null, 2)

function CopyButton({ label, text }: { label: string; text: string }) {
  const t = useT()
  const [done, setDone] = useState(false)
  const copy = async () => {
    const ok = await copyText(text).then(() => true, () => false)
    if (!ok) return
    setDone(true)
    toast.success(t("settings.developer.agents.copied"))
    setTimeout(() => setDone(false), 1500)
  }
  return (
    <Button size="sm" variant="ghost" onClick={() => void copy()}>
      {done && <Check />} {label}
    </Button>
  )
}

function ToolRow({ tool }: { tool: DevToolView }) {
  const t = useT()
  const install = tool.install
  const why = t(`settings.developer.tools.${tool.id}` as "settings.developer.tools.node")
  const hint =
    install?.state === "failed" ? (
      <>
        {why}
        <br />
        <span className="text-bad">{t("settings.developer.tools.failed", { error: install.error })}</span>
      </>
    ) : install?.state === "done" ? (
      <>
        {why}
        <br />
        {t("settings.developer.tools.justInstalled")}
      </>
    ) : (
      why
    )
  const page = (
    <Button size="sm" variant="ghost" onClick={() => void run({ type: "open_dev_tool_page", id: tool.id })} aria-label={t("settings.developer.tools.page")}>
      <ExternalLink />
    </Button>
  )
  return (
    <Row label={tool.name} hint={hint}>
      {page}
      {install?.state === "running" ? (
        <span className="flex items-center gap-2 text-secondary text-fg-3">
          <Spinner /> {t("settings.developer.tools.installing")}
        </span>
      ) : tool.found || install?.state === "done" ? (
        <span className="text-secondary text-fg-3">{t("settings.developer.tools.installed")}</span>
      ) : tool.installable ? (
        <Button size="sm" onClick={() => void run({ type: "install_dev_tool", id: tool.id })}>
          {t("settings.developer.tools.install")}
        </Button>
      ) : null}
    </Row>
  )
}
