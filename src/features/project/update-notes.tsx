// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { ArrowUpRight, ChevronDown, Info } from "lucide-react"
import { type ReactNode, useEffect, useId, useState } from "react"
import { projectUpdateNotes, remindLater } from "@/api/library"
import { openLink } from "@/api/links"
import { Button } from "@/components/ui/button"
import { Tooltip } from "@/components/ui/tooltip"
import { Trans, useT } from "@/i18n"
import { shortCommit } from "@/lib/format"
import type { Project, UpdateNotes } from "@/lib/types"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/** The characters of a commit hash shown in short. */
const SHORT_SHA_LENGTH = 7

/** Commits shown before "Show all". */
export const PREVIEW_COMMITS = 7

/** Keep API order; the title is deliberately not used to identify merges. */
export function visibleCommits(commits: UpdateNotes["commits"], showMerges: boolean) {
  return showMerges ? commits : commits.filter((c) => !(c.parent_count > 1))
}

const hash = (text: ReactNode) => <span className="font-mono">{text}</span>

/**
 * The overview's "What's new" card for an offered update. The hero has the Update button, so
 * this only says what changed. The comparison loads when the player opens the card, never on
 * first render (GitHub's rate limit; nothing about the repo is fetched until asked).
 */
export function ProjectUpdateCard({ project }: { project: Project }) {
  const t = useT()
  const id = useId()
  const screenshot = useStore((s) => s.screenshot)
  const [open, setOpen] = useState(false)
  const [notes, setNotes] = useState<UpdateNotes | null>(null)
  const [error, setError] = useState<string | null>(null)
  useEffect(() => {
    if (!open || screenshot) return
    let active = true
    setNotes(null)
    setError(null)
    void projectUpdateNotes(project.repo).then((loaded) => {
      if (active && loaded.base === project.built && loaded.head === project.update) setNotes(loaded)
      else if (active) setError("unavailable")
    }).catch((e: unknown) => { if (active) setError(String(e)) })
    return () => { active = false }
  }, [open, screenshot, project.repo, project.branch, project.built, project.update])
  // A release install's versions are tags: there are no commits to compare.
  if (!project.update || (project.release && project.release.kind !== "repo")) return null
  const version = shortCommit(project.update)!
  const built = shortCommit(project.built)
  const versions = built
    ? <Trans k="library.overview.changes.versions" values={{ version, current: built }} tags={{ code: hash }} />
    : <Trans k="library.overview.changes.versionsOlder" values={{ version }} tags={{ code: hash }} />
  const heading = (
    <span className="min-w-0 flex-1">
      <span className="block text-lead font-semibold text-fg">{t("library.overview.changes.title")}</span>
      <span className="mt-1 block text-secondary text-fg-3">
        {screenshot ? t("library.overview.versionHidden") : versions}
        {notes && !screenshot && <> · {t("library.overview.changes.commits", { count: notes.total })}</>}
      </span>
    </span>
  )
  return (
    <section aria-labelledby={`${id}-title`} className="min-w-0 rounded-lg border border-line bg-fill-1">
      <div className="flex items-start gap-2 py-4 pe-3 ps-5">
        <h2 id={`${id}-title`} className="flex min-w-0 flex-1">
          {screenshot ? heading : (
            <button
              type="button"
              aria-expanded={open}
              aria-controls={`${id}-body`}
              onClick={() => setOpen((o) => !o)}
              className="group/toggle flex min-w-0 flex-1 items-start gap-3 rounded-md text-start focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-accent"
            >
              {heading}
              <ChevronDown className="mt-1 size-4 shrink-0 text-fg-3 transition-transform group-hover/toggle:text-fg group-aria-expanded/toggle:rotate-180 motion-reduce:transition-none" aria-hidden />
            </button>
          )}
        </h2>
        <Button size="sm" variant="ghost" className="-my-1 text-fg-3" onClick={() => void run(remindLater(project.repo, project.update!))}>
          {t("common.later")}
        </Button>
      </div>
      {open && !screenshot && (
        <div id={`${id}-body`} className="px-5 pb-5">
          <UpdateNotesContent notes={notes} error={error} />
        </div>
      )}
    </section>
  )
}

/** Separate from fetching so display and filter states can be tested independently. */
export function UpdateNotesContent({ notes, error }: { notes: UpdateNotes | null; error: string | null }) {
  const t = useT()
  const listId = useId()
  const [showMerges, setShowMerges] = useState(false)
  const [all, setAll] = useState(false)
  const issue = error === "rateLimit" ? "rateLimit" : error === "missingBase" ? "missingBase" : error === "diverged" ? "diverged" : error === "unavailable" ? "unavailable" : "error"
  if (error || !notes) return (
    <p className="text-secondary text-fg-3" role="status" aria-busy={!error}>
      {error ? t(`library.overview.changes.${issue}`) : t("library.overview.changes.loading")}
    </p>
  )
  const hasMerges = notes.commits.some((c) => c.parent_count > 1)
  const commits = visibleCommits(notes.commits, showMerges)
  const shown = all ? commits : commits.slice(0, PREVIEW_COMMITS)
  const category = t(notes.category === "maintenance" ? "library.overview.changes.maintenance" : "library.overview.changes.mixed")
  return (
    <div className="min-w-0 space-y-5 pt-1">
      <div className="space-y-3">
        <h3 className="text-caption font-medium text-fg-3">{category}</h3>
        {notes.category === "maintenance" && <p className="text-secondary text-fg-3">{t("library.overview.changes.noRuntime")}</p>}
        {notes.partial && <p className="text-secondary text-fg-3">{t("library.overview.changes.partial")}</p>}
        {commits.length > 0 ? (
          <ul id={listId} className="max-w-[72ch] space-y-3" aria-label={t("library.overview.changes.commitList")} data-selectable>
            {shown.map((commit) => (
              <li key={commit.sha} className="flex items-baseline gap-4">
                <p className="line-clamp-2 min-w-0 flex-1 text-body leading-[22px] break-words text-fg [overflow-wrap:anywhere]" title={commit.title}>{commit.title}</p>
                <span className="shrink-0 font-mono text-caption text-fg-4">{commit.sha.slice(0, SHORT_SHA_LENGTH)}</span>
              </li>
            ))}
          </ul>
        ) : <p className="text-secondary text-fg-3" role="status">{t(hasMerges ? "library.overview.changes.onlyMerges" : "library.overview.changes.noCommits")}</p>}
        {commits.length > PREVIEW_COMMITS && (
          <button
            type="button"
            aria-expanded={all}
            aria-controls={listId}
            onClick={() => setAll((a) => !a)}
            className="inline-flex items-center gap-1 rounded-sm text-secondary font-medium text-accent-fg hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent"
          >
            {all ? t("library.overview.changes.showFewer") : t("library.overview.changes.showAll", { count: commits.length })}
            <ChevronDown className={`size-3.5 transition-transform motion-reduce:transition-none ${all ? "rotate-180" : ""}`} aria-hidden />
          </button>
        )}
      </div>
      <div className="flex flex-wrap items-center gap-x-5 gap-y-2 text-secondary text-fg-3">
        {hasMerges && (
          <label className="flex cursor-pointer items-center gap-2 hover:text-fg-2">
            <input type="checkbox" className="size-3.5 accent-accent" checked={showMerges} onChange={(e) => setShowMerges(e.target.checked)} />
            {t("library.overview.changes.showMerges")}
          </label>
        )}
        <span className="inline-flex items-center gap-1.5">
          {t("library.overview.changes.files", { count: notes.files })}
          <Tooltip label={t("library.overview.changes.caution")}>
            <button type="button" aria-label={t("library.overview.changes.caution")} className="grid size-5 place-items-center rounded-full text-fg-4 hover:text-fg-2 focus-visible:outline-2 focus-visible:outline-accent">
              <Info className="size-3.5" aria-hidden />
            </button>
          </Tooltip>
        </span>
        <button
          type="button"
          onClick={() => openLink(notes.url)}
          className="inline-flex items-center gap-1 rounded-sm font-medium text-fg-2 hover:text-fg focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent"
        >
          {t("library.overview.changes.compare")}
          <ArrowUpRight className="size-3.5" aria-hidden />
        </button>
      </div>
    </div>
  )
}
