// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useState } from "react"
import { ChevronLeft, ChevronRight } from "lucide-react"
import { setAgentAccess, setDeveloper } from "@/api/developer"
import { Group, Row } from "@/components/ui/group"
import { Switch } from "@/components/ui/switch"
import { AgentRunnerPage } from "./agent-runner"
import { ResponsibilityDialog } from "@/features/shared/responsibility"
import { formatList, useT } from "@/i18n"
import type { ResponsibilityId } from "@/lib/types"
import { run } from "@/state/refresh"
import { useProjects, useSettings } from "@/state/snapshot"
import { AgentsPage, LogsPage, RuntimePage } from "./dev-pages"
import { HarnessPage, harnessStatus } from "./harness-page"
import { isInstalled, ToolsPage } from "./tools-page"
import { leaveDeveloperMode } from "./leave-developer-mode"

type Page = "logs" | "agents" | "runner" | "runtime" | "harness" | "tools"

/**
 * Settings › Developer: the Developer mode switch behind its warning, then four rows that each
 * open their own page (logs and builds, AI agents, runtime, tools), so the section stays short.
 */
export function DeveloperGroups() {
  const t = useT()
  const settings = useSettings()
  const projects = useProjects()
  const dev = settings.developer
  const [page, setPage] = useState<Page | null>(null)
  const [asking, setAsking] = useState<ResponsibilityId | null>(null)
  const after: Record<string, () => void> = {
    "dev-mode": () => void run(setDeveloper({ developer_mode: true })),
    "agent-access": () => void run(setAgentAccess(true)),
  }
  // Each warning is asked once; the switch only moves after Continue.
  const ask = (id: ResponsibilityId) => (settings.acknowledged.includes(id) ? after[id]() : setAsking(id))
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
  const runnerProject = runner?.run?.running ? (projects.find((p) => p.repo === runner.run?.repo)?.name) ?? runner.run.repo : null
  const runnerHint =
    !runner?.on || !settings.agent_access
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
    dev.switch_in_place && t("settings.developer.logs.switchInPlace"),
  ].filter((x): x is string => !!x)
  return (
    <>
      <Group description={t("settings.developer.intro")}>
        <Row label={t("settings.developer.mode")} hint={dev.allowed || dev.on ? t("settings.developer.modeHint") : t("settings.developer.modeLocked")}>
          <Switch
            checked={dev.on}
            // Locked without the developer role; still turns off if it is somehow on.
            disabled={!dev.allowed && !dev.on}
            onCheckedChange={(v) => (v ? ask("dev-mode") : void leaveDeveloperMode())}
            aria-label={t("settings.developer.mode")}
          />
        </Row>
      </Group>
      {dev.on && (
        <Group>
          <NavRow label={t("settings.developer.logs.title")} hint={logsOn.length ? formatList(logsOn) : t("settings.developer.nav.allOff")} open={() => setPage("logs")} />
          <NavRow label={t("settings.developer.agents.title")} hint={settings.agent_access ? t("settings.developer.nav.agentsOn") : t("settings.developer.nav.agentsOff")} open={() => setPage("agents")} />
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
