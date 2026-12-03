import { AlertCircle, CheckCircle2, ChevronDown, ChevronUp, Download, Eye, RefreshCw, Star, Trash2, Wrench, X } from "lucide-react"
import { type ReactNode, useMemo } from "react"
import { Button } from "@/components/ui/button"
import { MenuItem, MenuSeparator } from "@/components/ui/menu"
import { Spinner } from "@/components/ui/spinner"
import { Tooltip } from "@/components/ui/tooltip"
import { useT } from "@/i18n"
import { allProjects, run, useAlias, useStore } from "@/lib/store"
import type { BulkKind, Snapshot } from "@/lib/types"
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

/** Why a bulk action cannot run now, if it cannot: tools or game files missing, another queue running. */
function blocked(kind: BulkKind, snap: Snapshot) {
  const bulk = snap.bulk
  if (bulk?.running && !(joinsQueue(kind) && joinsQueue(bulk.kind))) return true
  if (kind === "install") return !!snap.tools && !snap.tools.ready
  if (kind === "warm") return !snap.files.ok
  return false
}

/** "Update all", over the list, when more than one installed project has an update. */
export function UpdateAll() {
  const t = useT()
  const open = useStore((s) => s.open)
  const snap = useStore((s) => s.snap)
  const repos = useMemo(() => (snap ? bulkTargets("update", allProjects(snap)).map((p) => p.repo) : []), [snap?.custom, snap?.list])
  if (repos.length < 2 || (snap?.bulk?.running && !joinsQueue(snap.bulk.kind))) return null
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
  const snap = useStore((s) => s.snap)
  if (!snap || picked.length === 0) return null
  const projects = allProjects(snap).filter((p) => picked.includes(p.repo))
  return (
    <div role="toolbar" aria-label={t("shell.bulk.toolbar")} className="rounded-lg border border-line bg-fill-2 px-3 pt-2.5 pb-1.5">
      <p className="truncate text-secondary font-medium text-fg">{t("shell.bulk.picked", { count: projects.length })}</p>
      <div className="-ms-2 mt-1 flex items-center gap-1">
        {KINDS.map(({ kind, icon }) => {
          const repos = bulkTargets(kind, projects).map((p) => p.repo)
          const label = t(`shell.bulk.action.${kind}`)
          return (
            <Tooltip key={kind} label={label} side="top">
              <Button variant="ghost" size="icon" aria-label={label} disabled={blocked(kind, snap) || repos.length === 0} onClick={() => open({ kind: "bulk", action: kind, repos })}>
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
 * the issue asked ("update selected", "uninstall", ...), and favourites and watched for all.
 */
export function SelectionMenuItems() {
  const t = useT()
  const open = useStore((s) => s.open)
  const picked = useStore((s) => s.picked)
  const clear = useStore((s) => s.clearPicks)
  const snap = useStore((s) => s.snap)!
  const projects = allProjects(snap).filter((p) => picked.includes(p.repo))
  const allFavorite = projects.every((p) => p.favorite)
  const allWatched = projects.every((p) => p.watched)
  const markAll = (type: "set_favorite" | "set_watched", on: boolean) => {
    for (const p of projects) void run({ type, repo: p.repo, on })
  }
  return (
    <>
      {KINDS.map(({ kind, icon }) => {
        const repos = bulkTargets(kind, projects).map((p) => p.repo)
        if (repos.length === 0) return null
        return (
          <MenuItem key={kind} tone={kind === "uninstall" ? "danger" : undefined} disabled={blocked(kind, snap)} onSelect={() => open({ kind: "bulk", action: kind, repos })}>
            {icon} {t(`shell.bulk.selected.${kind}`, { count: repos.length })}
          </MenuItem>
        )
      })}
      <MenuSeparator />
      <MenuItem onSelect={() => markAll("set_favorite", !allFavorite)}>
        <Star className={allFavorite ? "fill-current" : undefined} /> {t(allFavorite ? "shell.bulk.unfavoriteAll" : "shell.bulk.favoriteAll")}
      </MenuItem>
      <MenuItem onSelect={() => markAll("set_watched", !allWatched)}>
        <Eye /> {t(allWatched ? "shell.bulk.unwatchAll" : "shell.bulk.watchAll")}
      </MenuItem>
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
  const snap = useStore((s) => s.snap)
  const bulk = snap?.bulk
  if (!snap || !bulk) return null
  const name = (repo: string) => {
    const p = allProjects(snap).find((p) => p.repo === repo)
    return p ? alias(p).name : repo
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
            <button type="button" aria-label={close} onClick={() => void run({ type: "stop_bulk" })} className="grid size-6 shrink-0 cursor-pointer place-items-center rounded-sm text-fg-3 hover:bg-fill-3 hover:text-fg">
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
          {bulk.failed.map((f) => (
            <li key={f.repo}>{f.reason ? t("shell.bulk.notStarted", { name: name(f.repo), reason: f.reason }) : t("shell.bulk.failed", { name: name(f.repo) })}</li>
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
        <button type="button" aria-label={t("shell.bulk.moveUp")} disabled={first} onClick={() => void run({ type: "move_queued", repo, up: true })} className={button}>
          <ChevronUp className="size-3.5" />
        </button>
      </Tooltip>
      <Tooltip label={t("shell.bulk.moveDown")} side="top">
        <button type="button" aria-label={t("shell.bulk.moveDown")} disabled={last} onClick={() => void run({ type: "move_queued", repo, up: false })} className={button}>
          <ChevronDown className="size-3.5" />
        </button>
      </Tooltip>
      <Tooltip label={t("shell.bulk.remove")} side="top">
        <button type="button" aria-label={t("shell.bulk.remove")} onClick={() => void run({ type: "unqueue", repo })} className={button}>
          <X className="size-3.5" />
        </button>
      </Tooltip>
    </li>
  )
}
