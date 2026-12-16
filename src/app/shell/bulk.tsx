// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { AlertCircle, CheckCircle2, ChevronDown, ChevronUp, Download, RefreshCw, Trash2, Wrench, X } from "lucide-react"
import { type ReactNode, useMemo } from "react"
import { moveQueued, stopBulk, unqueue } from "@/api/install"
import { Button } from "@/components/ui/button"
import { MenuItem, MenuSeparator } from "@/components/ui/menu"
import { Spinner } from "@/components/ui/spinner"
import { Tooltip } from "@/components/ui/tooltip"
import { useT } from "@/i18n"
import type { BulkKind, Snapshot } from "@/lib/types"
import { run } from "@/state/refresh"
import { useAlias, useProjects, useSnap } from "@/state/snapshot"
import { useStore } from "@/state/store"
import { bulkTargets } from "./bulk-targets"

const KINDS: { kind: BulkKind; icon: ReactNode }[] = [
  { kind: "install", icon: <Download /> },
  { kind: "update", icon: <RefreshCw /> },
  { kind: "warm", icon: <Wrench /> },
  { kind: "uninstall", icon: <Trash2 /> },
]

/** Installs and updates join a running queue of builds; a warm-up or uninstall waits for it to end. */
function joinsQueue(kind: BulkKind) {
  return kind === "install" || kind === "update"
}

/** The parts of the snapshot that decide whether a bulk action can run. */
type Gate = Pick<Snapshot, "bulk" | "tools" | "files">
const gateOf = (snapshot: Snapshot): Gate => ({ bulk: snapshot.bulk, tools: snapshot.tools, files: snapshot.files })

/** Why a bulk action cannot run now, if it cannot: tools or game files missing, another queue running. */
function blocked(kind: BulkKind, gate: Gate) {
  const bulk = gate.bulk
  if (bulk?.running && !(joinsQueue(kind) && joinsQueue(bulk.kind))) return true
  if (kind === "install") return !!gate.tools && !gate.tools.ready
  if (kind === "warm") return !gate.files.ok
  return false
}

/** "Update all", over the list, when more than one installed project has an update. */
export function UpdateAll() {
  const t = useT()
  const open = useStore((s) => s.open)
  const projects = useProjects()
  const bulk = useStore((s) => s.snap?.bulk)
  const repos = useMemo(() => bulkTargets("update", projects).map((p) => p.repo), [projects])
  if (repos.length < 2 || (bulk?.running && !joinsQueue(bulk.kind))) return null
  return (
    <Button variant="secondary" size="sm" className="mt-3 w-full" onClick={() => open({ kind: "bulk", action: "update", repos })}>
      <RefreshCw /> {t("shell.bulk.updateAll", { count: repos.length })}
    </Button>
  )
}

/** The picked projects and what can be done to them. */
export function PickBar() {
  const t = useT()
  const open = useStore((s) => s.open)
  const picked = useStore((s) => s.picked)
  const clear = useStore((s) => s.clearPicks)
  const gate = useSnap(gateOf)
  const all = useProjects()
  if (!gate || picked.length === 0) return null
  const projects = all.filter((p) => picked.includes(p.repo))
  return (
    <div role="toolbar" aria-label={t("shell.bulk.toolbar")} className="rounded-lg border border-line bg-fill-2 px-3 pt-2.5 pb-1.5">
      <p className="truncate text-secondary font-medium text-fg">{t("shell.bulk.picked", { count: projects.length })}</p>
      <div className="-ms-2 mt-1 flex items-center gap-1">
        {KINDS.map(({ kind, icon }) => {
          const repos = bulkTargets(kind, projects).map((p) => p.repo)
          const label = t(`shell.bulk.action.${kind}`)
          return (
            <Tooltip key={kind} label={label} side="top">
              <Button variant="ghost" size="icon" aria-label={label} disabled={blocked(kind, gate) || repos.length === 0} onClick={() => open({ kind: "bulk", action: kind, repos })}>
                {icon}
              </Button>
            </Tooltip>
          )
        })}
        <Tooltip label={t("shell.bulk.clear")} side="top">
          <Button variant="ghost" size="icon" className="ms-auto" aria-label={t("shell.bulk.clear")} onClick={clear}>
            <X />
          </Button>
        </Tooltip>
      </div>
    </div>
  )
}

/**
 * The right-click menu on a picked row while several are picked: what the bar offers, as
 * the issue asked ("update selected", "uninstall", ...).
 */
export function SelectionMenuItems() {
  const t = useT()
  const open = useStore((s) => s.open)
  const picked = useStore((s) => s.picked)
  const clear = useStore((s) => s.clearPicks)
  const gate = useSnap(gateOf)!
  const projects = useProjects().filter((p) => picked.includes(p.repo))
  return (
    <>
      {KINDS.map(({ kind, icon }) => {
        const repos = bulkTargets(kind, projects).map((p) => p.repo)
        if (repos.length === 0) return null
        return (
          <MenuItem key={kind} tone={kind === "uninstall" ? "danger" : undefined} disabled={blocked(kind, gate)} onSelect={() => open({ kind: "bulk", action: kind, repos })}>
            {icon} {t(`shell.bulk.selected.${kind}`, { count: repos.length })}
          </MenuItem>
        )
      })}
      <MenuSeparator />
      <MenuItem onSelect={clear}>
        <X /> {t("shell.bulk.clear")}
      </MenuItem>
    </>
  )
}

/** The queue: how far it is, what failed, and a way to stop the rest. */
export function BulkCard() {
  const t = useT()
  const alias = useAlias()
  const bulk = useStore((s) => s.snap?.bulk)
  const projects = useProjects()
  if (!bulk) return null
  const name = (repo: string) => {
    const project = projects.find((p) => p.repo === repo)
    return project ? alias(project).name : repo
  }
  const at = Math.min(bulk.done + bulk.failed.length + 1, bulk.total)
  const close = t(bulk.running ? "shell.bulk.stopRest" : "shell.job.dismiss")
  return (
    <div role="status" aria-live="polite" className="rounded-lg border border-line bg-fill-2 p-3">
      <div className="flex items-center gap-2">
        {bulk.running ? <Spinner className="size-4 text-accent-fg" /> : bulk.failed.length ? <AlertCircle className="size-4 shrink-0 text-bad" /> : <CheckCircle2 className="size-4 shrink-0 text-ok" />}
        <p className="min-w-0 flex-1 text-secondary font-medium text-fg">
          {bulk.running ? t(`shell.bulk.running.${bulk.kind}`, { at, total: bulk.total }) : t("shell.bulk.finished", { done: bulk.done, total: bulk.total })}
        </p>
        {(!bulk.running || bulk.waiting.length > 0) && (
          <Tooltip label={close} side="top">
            <button type="button" aria-label={close} onClick={() => void run(stopBulk())} className="grid size-6 shrink-0 cursor-pointer place-items-center rounded-sm text-fg-3 hover:bg-fill-3 hover:text-fg">
              <X className="size-3.5" />
            </button>
          </Tooltip>
        )}
      </div>
      {bulk.running && bulk.current && <p className="mt-0.5 truncate ps-6 text-caption text-fg-3">{name(bulk.current)}</p>}
      {bulk.waiting.length > 0 && (
        <ol aria-label={t("library.action.queued")} className="mt-2 ms-6 max-h-40 divide-y divide-line overflow-y-auto border-t border-line">
          {bulk.waiting.map((repo, index) => (
            <QueuedRow key={repo} name={name(repo)} repo={repo} first={index === 0} last={index === bulk.waiting.length - 1} />
          ))}
        </ol>
      )}
      {bulk.failed.length > 0 && (
        <ul className="mt-1 max-h-24 overflow-y-auto ps-6 text-caption text-bad">
          {bulk.failed.map((failure) => (
            <li key={failure.repo}>{failure.reason ? t("shell.bulk.notStarted", { name: name(failure.repo), reason: failure.reason }) : t("shell.bulk.failed", { name: name(failure.repo) })}</li>
          ))}
        </ul>
      )}
    </div>
  )
}

/** A project waiting in the queue: its name, and moving it up, down or out. */
function QueuedRow({ repo, name, first, last }: { repo: string; name: string; first: boolean; last: boolean }) {
  const t = useT()
  const button = "grid size-6 shrink-0 cursor-pointer place-items-center rounded-sm text-fg-3 hover:bg-fill-3 hover:text-fg disabled:cursor-default disabled:opacity-30 disabled:hover:bg-transparent"
  return (
    <li className="flex items-center gap-1 py-1">
      <span className="min-w-0 flex-1 truncate text-caption text-fg-2">{name}</span>
      <Tooltip label={t("shell.bulk.moveUp")} side="top">
        <button type="button" aria-label={t("shell.bulk.moveUp")} disabled={first} onClick={() => void run(moveQueued(repo, true))} className={button}>
          <ChevronUp className="size-3.5" />
        </button>
      </Tooltip>
      <Tooltip label={t("shell.bulk.moveDown")} side="top">
        <button type="button" aria-label={t("shell.bulk.moveDown")} disabled={last} onClick={() => void run(moveQueued(repo, false))} className={button}>
          <ChevronDown className="size-3.5" />
        </button>
      </Tooltip>
      <Tooltip label={t("shell.bulk.remove")} side="top">
        <button type="button" aria-label={t("shell.bulk.remove")} onClick={() => void run(unqueue(repo))} className={button}>
          <X className="size-3.5" />
        </button>
      </Tooltip>
    </li>
  )
}
