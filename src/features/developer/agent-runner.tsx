// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect, useRef, useState } from "react"
import { agentEvents, approveAgent, setAgentRunner, startAgent, stopAgent } from "@/api/developer"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Textarea } from "@/components/ui/input"
import { Select } from "@/components/ui/select"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { ResponsibilityDialog } from "@/features/shared/responsibility"
import { useT } from "@/i18n"
import type { AgentEvent, AgentRunnerView } from "@/lib/types"
import { cn } from "@/lib/utils"
import { run } from "@/state/refresh"
import { useProjects, useSettings } from "@/state/snapshot"

/** The most agent events the stream keeps; older ones drop off its top. */
const MAX_EVENTS = 1000

/** The events of the current run, kept in step with the snapshot's count (as the activity log is). */
function useRunEvents(count: number, key: string) {
  const [events, setEvents] = useState<{ start: number; list: AgentEvent[] }>({ start: 0, list: [] })
  const have = useRef({ key: "", count: 0 })
  useEffect(() => {
    // A new run starts again from its first event.
    if (have.current.key !== key || count < have.current.count) {
      have.current = { key, count: 0 }
      setEvents({ start: 0, list: [] })
    }
    if (count === have.current.count) return
    let cancelled = false
    void agentEvents(have.current.count).then((view) => {
      if (cancelled) return
      have.current.count = view.from + view.events.length
      // New events go after the ones shown; a gap (events dropped meanwhile) starts the list again.
      setEvents((old) => {
        if (view.from !== old.start + old.list.length) return { start: view.from, list: view.events }
        const list = [...old.list, ...view.events]
        const extra = Math.max(0, list.length - MAX_EVENTS)
        return { start: old.start + extra, list: list.slice(extra) }
      })
    })
    return () => {
      cancelled = true
    }
  }, [count, key])
  return events
}

/**
 * Settings › Developer › Agent runner: the switch, then (when on) the agent, auto-approve and the
 * project, the description, Start and Stop, and the run's stream with its approval requests.
 */
export function AgentRunnerPage({ openTools }: { openTools(): void }) {
  const t = useT()
  const settings = useSettings()
  const all = useProjects()
  const runner = settings.developer.agent_runner
  const [asking, setAsking] = useState(false)
  if (!runner) return null
  const access = settings.agent_access
  const agents = runner.agents
  const projects = all.filter((p) => p.installed)

  return (
    <>
      <Group title={t("settings.developer.runner.title")}>
        <Row label={t("settings.developer.runner.on")} hint={access ? t("settings.developer.runner.onHint") : t("settings.developer.runner.needsAccess")}>
          <Switch
            checked={runner.on && access}
            disabled={!access}
            onCheckedChange={(v) => void run(setAgentRunner({ on: v }))}
            aria-label={t("settings.developer.runner.on")}
          />
        </Row>
        {runner.on && access && (
          <>
            <Row label={t("settings.developer.runner.agent")} hint={agents.length ? t("settings.developer.runner.agentHint") : t("settings.developer.runner.noAgents")}>
              {agents.length ? (
                <Select
                  value={runner.agent ?? agents[0].id}
                  options={agents.map((a) => ({ value: a.id, label: a.name }))}
                  onChange={(agent) => void run(setAgentRunner({ agent }))}
                  label={t("settings.developer.runner.agent")}
                />
              ) : (
                <Button size="sm" variant="ghost" onClick={openTools}>
                  {t("settings.developer.runner.installAgents")}
                </Button>
              )}
            </Row>
            {agents.length > 0 && (
              <Row label={t("settings.developer.runner.autoApprove")} hint={t("settings.developer.runner.autoApproveHint")}>
                <Switch
                  checked={runner.auto_approve}
                  // Asked every time it goes on, not once.
                  onCheckedChange={(v) => (v ? setAsking(true) : void run(setAgentRunner({ auto_approve: false })))}
                  aria-label={t("settings.developer.runner.autoApprove")}
                />
              </Row>
            )}
          </>
        )}
      </Group>
      {runner.on && access && agents.length > 0 && <RunPanel runner={runner} projects={projects.map((p) => ({ value: p.repo, label: p.name }))} />}
      {asking && (
        <ResponsibilityDialog
          open
          onOpenChange={(open) => !open && setAsking(false)}
          id="agent-auto-approve"
          onAccept={() => void run(setAgentRunner({ auto_approve: true }))}
        />
      )}
    </>
  )
}

function RunPanel({ runner, projects }: { runner: AgentRunnerView; projects: { value: string; label: string }[] }) {
  const t = useT()
  const current = runner.run
  const running = !!current?.running
  const [repo, setRepo] = useState(current?.repo ?? projects[0]?.value ?? "")
  const [prompt, setPrompt] = useState("")
  const [starting, setStarting] = useState(false)
  const project = projects.find((p) => p.value === repo) ? repo : (projects[0]?.value ?? "")
  const agentName = (id: string) => runner.agents.find((a) => a.id === id)?.name ?? id
  const projectName = (projectRepo: string) => projects.find((p) => p.value === projectRepo)?.label ?? projectRepo

  const start = async () => {
    setStarting(true)
    await run(startAgent(project, prompt))
    setStarting(false)
  }

  return (
    <Group>
      <Row label={t("settings.developer.runner.project")} hint={projects.length ? t("settings.developer.runner.projectHint") : t("settings.developer.runner.noProjects")}>
        {projects.length > 0 && <Select value={project} options={projects} onChange={setRepo} label={t("settings.developer.runner.project")} />}
      </Row>
      <Row label={t("settings.developer.runner.prompt")} stacked>
        <Textarea
          value={prompt}
          onChange={(e) => setPrompt(e.target.value)}
          placeholder={t("settings.developer.runner.promptPlaceholder")}
          disabled={running}
          aria-label={t("settings.developer.runner.prompt")}
        />
        <div className="flex w-full items-center gap-2">
          {running ? (
            <Button size="sm" variant="danger" onClick={() => void run(stopAgent())}>
              {t("settings.developer.runner.stop")}
            </Button>
          ) : (
            <Button size="sm" variant="primary" disabled={starting || !project || !prompt.trim()} onClick={() => void start()}>
              {starting && <Spinner />} {t("settings.developer.runner.start")}
            </Button>
          )}
          {runner.auto_approve && <span className="text-secondary text-fg-3">{t("settings.developer.runner.autoStatus")}</span>}
        </div>
      </Row>
      {current && (
        <div className="py-4">
          <p className="flex items-center gap-2 pb-3 text-secondary text-fg-2">
            {running && <Spinner className="text-accent-fg" />}
            {running ? t("settings.developer.runner.running", { agent: agentName(current.agent), project: projectName(current.repo) }) : projectName(current.repo)}
          </p>
          <Stream count={current.events} runKey={`${current.repo}:${current.agent}`} pending={current.pending} />
        </div>
      )}
    </Group>
  )
}

/** The run as plain lines: the agent's words in monospace, one row per tool call, approval rows. */
function Stream({ count, runKey, pending }: { count: number; runKey: string; pending: string[] }) {
  const t = useT()
  const { start, list } = useRunEvents(count, runKey)
  const box = useRef<HTMLDivElement>(null)
  const stick = useRef(true)
  useEffect(() => {
    if (stick.current && box.current) box.current.scrollTop = box.current.scrollHeight
  }, [list])
  const answers = new Map<string, Extract<AgentEvent, { kind: "answer" }>>()
  for (const e of list) if (e.kind === "answer") answers.set(e.id, e)
  return (
    <div
      ref={box}
      onScroll={(event) => {
        const list = event.currentTarget
        stick.current = list.scrollHeight - list.scrollTop - list.clientHeight < 24
      }}
      className="max-h-[520px] space-y-2 overflow-y-auto border-t border-line pt-3"
      data-selectable
    >
      {start > 0 && <p className="text-caption text-fg-4">{t("settings.developer.runner.earlier", { count: start })}</p>}
      {list.map((event, i) => (
        <StreamRow key={start + i} event={event} answer={event.kind === "approval" ? answers.get(event.id) : undefined} waiting={event.kind === "approval" && pending.includes(event.id)} />
      ))}
    </div>
  )
}

function StreamRow({ event, answer, waiting }: { event: AgentEvent; answer?: Extract<AgentEvent, { kind: "answer" }>; waiting: boolean }) {
  const t = useT()
  switch (event.kind) {
    case "text":
      return <p className="whitespace-pre-wrap break-words font-mono text-secondary text-fg">{event.text}</p>
    case "tool":
      return (
        <p className="truncate font-mono text-caption text-fg-3" title={event.args}>
          <span className="text-fg-2">{event.name}</span> {event.args}
        </p>
      )
    case "result":
      return <p className={cn("line-clamp-3 whitespace-pre-wrap break-words ps-4 font-mono text-caption", event.error ? "text-bad" : "text-fg-4")}>{event.text}</p>
    case "error":
      return <p className="whitespace-pre-wrap break-words font-mono text-secondary text-bad">{event.text}</p>
    case "answer":
      return null
    case "done":
      return (
        <p className="pt-1 text-secondary text-fg-3">
          {event.stopped ? t("settings.developer.runner.stopped") : event.code === 0 || event.code === null ? t("settings.developer.runner.finished") : t("settings.developer.runner.failed", { code: event.code })}
        </p>
      )
    case "approval":
      return <ApprovalRow event={event} answer={answer} waiting={waiting} />
  }
}

function ApprovalRow({ event, answer, waiting }: { event: Extract<AgentEvent, { kind: "approval" }>; answer?: Extract<AgentEvent, { kind: "answer" }>; waiting: boolean }) {
  const t = useT()
  const [open, setOpen] = useState(waiting)
  const [busy, setBusy] = useState(false)
  const reply = async (approved: boolean) => {
    setBusy(true)
    await run(approveAgent(event.id, approved))
    setBusy(false)
  }
  const state = waiting
    ? t("settings.developer.runner.waiting")
    : answer?.approved
      ? answer.note === "auto"
        ? t("settings.developer.runner.autoApproved")
        : t("settings.developer.runner.approved")
      : answer?.note === "the player denied it"
        ? t("settings.developer.runner.denied")
        : t("settings.developer.runner.lapsed")
  return (
    <div className="border-y border-line py-3">
      <div className="flex items-start gap-4">
        <div className="min-w-0 flex-1">
          <p className="text-body text-fg">{event.summary}</p>
          <p className="mt-0.5 text-secondary text-fg-3">
            {state}
            {event.detail && (
              <>
                {" · "}
                <button type="button" className="cursor-pointer text-fg-2 hover:text-fg" onClick={() => setOpen((v) => !v)}>
                  {open ? t("settings.developer.runner.hideDetail") : t("settings.developer.runner.showDetail")}
                </button>
              </>
            )}
          </p>
        </div>
        {waiting && (
          <div className="flex shrink-0 gap-2">
            <Button size="sm" variant="primary" disabled={busy} onClick={() => void reply(true)}>
              {t("settings.developer.runner.approve")}
            </Button>
            <Button size="sm" variant="ghost" disabled={busy} onClick={() => void reply(false)}>
              {t("settings.developer.runner.deny")}
            </Button>
          </div>
        )}
      </div>
      {open && event.detail && (
        <pre className="mt-3 max-h-80 overflow-auto rounded-md border border-line bg-fill-1 p-3 font-mono text-caption text-fg-2">{event.detail}</pre>
      )}
    </div>
  )
}
