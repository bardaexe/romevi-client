// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useState } from "react"
import { toast } from "sonner"
import { Check, FolderOpen } from "lucide-react"
import { copyText } from "@/api/clipboard"
import { getRuntimeDeps, installAgentSkill, setAgentAccess, setDeveloper } from "@/api/developer"
import { openFolder } from "@/api/system"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { useT } from "@/i18n"
import type { RuntimeReport } from "@/lib/types"
import { cn } from "@/lib/utils"
import { run } from "@/state/refresh"
import { useDeveloper, useSettings } from "@/state/snapshot"

/** Spaces per level in the MCP settings shown to copy. */
const JSON_INDENT = 2
/** How long a copy button shows it copied, in milliseconds. */
const COPIED_MS = 1500

export function LogsPage() {
  const t = useT()
  const dev = useDeveloper()
  return (
    <Group title={t("settings.developer.logs.title")}>
      <SwitchRow label={t("settings.developer.logs.history")} hint={t("settings.developer.logs.historyHint")} checked={dev.keep_log_history} set={(v) => void run(setDeveloper({ keep_log_history: v }))} />
      <SwitchRow label={t("settings.developer.logs.verbose")} hint={t("settings.developer.logs.verboseHint")} checked={dev.verbose_builds} set={(v) => void run(setDeveloper({ verbose_builds: v }))} />
      <SwitchRow label={t("settings.developer.logs.diagnostics")} hint={t("settings.developer.logs.diagnosticsHint")} checked={dev.diagnostics_builds} set={(v) => void run(setDeveloper({ diagnostics_builds: v }))} />
      <SwitchRow label={t("settings.developer.logs.switchInPlace")} hint={t("settings.developer.logs.switchInPlaceHint")} checked={dev.switch_in_place} set={(v) => void run(setDeveloper({ switch_in_place: v }))} />
      <Row label={t("settings.developer.logs.folder")}>
        <Button size="sm" variant="ghost" onClick={() => void run(openFolder("logs"))} aria-label={t("common.openFolder")}><FolderOpen /></Button>
      </Row>
    </Group>
  )
}

export function AgentsPage({ askAccess }: { askAccess(): void }) {
  const t = useT()
  const settings = useSettings()
  const kit = settings.developer.kit_dir
  return (
    <Group title={t("settings.developer.agents.title")}>
      <SwitchRow
        label={t("settings.developer.agents.access")}
        hint={t("settings.developer.agents.accessHint")}
        checked={settings.agent_access}
        set={(v) => (v ? askAccess() : void run(setAgentAccess(false)))}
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
            <Button size="sm" variant="ghost" onClick={() => void run(openFolder("agent_kit"))} aria-label={t("common.openFolder")}><FolderOpen /></Button>
          </Row>
        </>
      )}
    </Group>
  )
}

/**
 * What builds need around them here (the Mac runner, Linux's Vulkan, Windows' runtimes), looked at
 * when asked, and where Run in console (a project's menu) keeps its output and scripts.
 */
export function RuntimePage() {
  const t = useT()
  const [report, setReport] = useState<RuntimeReport | null>(null)
  const [checking, setChecking] = useState(false)
  const check = async () => {
    setChecking(true)
    const found = await run(getRuntimeDeps())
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
        <Button size="sm" variant="ghost" onClick={() => void run(openFolder("dev_runs"))} aria-label={t("common.openFolder")}><FolderOpen /></Button>
      </Row>
    </Group>
  )
}

/** Copies the agent kit's Claude Code skill to ~/.claude/skills/romevi (dev_kit.rs). */
function SkillRow() {
  const t = useT()
  const [busy, setBusy] = useState(false)
  const install = async () => {
    setBusy(true)
    const path = await run(installAgentSkill())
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

export function SwitchRow({ label, hint, checked, set }: { label: string; hint: string; checked: boolean; set(v: boolean): void }) {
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
  JSON.stringify({ mcpServers: { romevi: { command: "node", args: [JSON.parse(server(kit))] } } }, null, JSON_INDENT)

function CopyButton({ label, text }: { label: string; text: string }) {
  const t = useT()
  const [done, setDone] = useState(false)
  const copy = async () => {
    const ok = await copyText(text).then(() => true, () => false)
    if (!ok) return
    setDone(true)
    toast.success(t("settings.developer.agents.copied"))
    setTimeout(() => setDone(false), COPIED_MS)
  }
  return (
    <Button size="sm" variant="ghost" onClick={() => void copy()}>
      {done && <Check />} {label}
    </Button>
  )
}
