import { ChevronDown, ExternalLink, GitCommitHorizontal } from "lucide-react"
import { useEffect, useState } from "react"
import { Button } from "@/components/ui/button"
import { useT } from "@/i18n"
import { inTauri, openUrl } from "@/lib/api"
import { useStore } from "@/lib/store"
import type { Project, UpdateNotes } from "@/lib/types"

/** Keep API order; the title is deliberately not used to identify merges. */
export function visibleCommits(commits: UpdateNotes["commits"], showMerges: boolean) {
  return showMerges ? commits : commits.filter((c) => !(c.parent_count > 1))
}

export function ProjectUpdateNotes({ project: p }: { project: Project }) {
  const t = useT()
  const screenshot = useStore((s) => s.screenshot)
  const [open, setOpen] = useState(false)
  const [notes, setNotes] = useState<UpdateNotes | null>(null)
  const [error, setError] = useState<string | null>(null)
  useEffect(() => {
    if (!open || screenshot) return
    let active = true
    setNotes(null)
    setError(null)
    const load = async () => {
      if (!inTauri) return (await import("@/dev/mock")).mockBackend.projectUpdateNotes(p.repo)
      const { invoke } = await import("@tauri-apps/api/core")
      return invoke<UpdateNotes>("project_update_notes", { repo: p.repo })
    }
    void load().then((n) => {
      if (active && n.base === p.built && n.head === p.update) setNotes(n)
      else if (active) setError("unavailable")
    }).catch((e: unknown) => { if (active) setError(String(e)) })
    return () => { active = false }
  }, [open, screenshot, p.repo, p.branch, p.built, p.update])
  if (screenshot) return null
  return (
    <details className="group/changes mt-3 min-w-0 border-t border-warn/15 pt-1 text-caption text-fg-3" open={open} onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary className="flex cursor-pointer list-none items-center gap-2 rounded-sm py-2 text-secondary font-medium text-fg-2 transition-colors hover:text-fg focus-visible:outline-2 focus-visible:outline-accent [&::-webkit-details-marker]:hidden">
        <GitCommitHorizontal className="size-3.5 shrink-0 text-fg-3" aria-hidden />
        <span>{notes ? t("library.overview.changes.count", { count: notes.total }) : t("library.overview.changes.title")}</span>
        <ChevronDown className="ml-auto size-4 shrink-0 text-fg-3 transition-transform group-open/changes:rotate-180 motion-reduce:transition-none" aria-hidden />
      </summary>
      {open && <UpdateNotesContent notes={notes} error={error} />}
    </details>
  )
}

/** Separate from fetching so display and filter states can be tested independently. */
export function UpdateNotesContent({ notes, error }: { notes: UpdateNotes | null; error: string | null }) {
  const t = useT()
  const [showMerges, setShowMerges] = useState(false)
  const issue = error === "rateLimit" ? "rateLimit" : error === "missingBase" ? "missingBase" : error === "diverged" ? "diverged" : error === "unavailable" ? "unavailable" : "error"
  if (error || !notes) return (
    <div className="py-2" role="status" aria-busy={!error}>
      <p>{error ? t(`library.overview.changes.${issue}`) : t("library.overview.changes.loading")}</p>
    </div>
  )
  const hasMerges = notes.commits.some((c) => c.parent_count > 1)
  const commits = visibleCommits(notes.commits, showMerges)
  return (
    <div className="min-w-0 space-y-3 pt-1">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
        <span className="rounded-sm bg-fill-2 px-2 py-0.5 text-caption text-fg-2">{t(notes.category === "maintenance" ? "library.overview.changes.maintenance" : "library.overview.changes.mixed")}</span>
        <span>{t("library.overview.changes.files", { count: notes.files })}</span>
      </div>
      {notes.category === "maintenance" && <p>{t("library.overview.changes.noRuntime")}</p>}
      {notes.partial && <p>{t("library.overview.changes.partial")}</p>}
      {commits.length > 0 ? (
        <ul className="max-h-60 space-y-4 overflow-y-auto overscroll-contain pr-2" aria-label={t("library.overview.changes.commitList")} tabIndex={0} data-selectable>
          {commits.map((c) => (
            <li key={c.sha} className="flex items-start gap-3">
              <GitCommitHorizontal className="mt-0.5 size-4 shrink-0 text-fg-4" aria-hidden />
              <div className="min-w-0 flex-1">
                <p className="text-body leading-relaxed break-words text-fg [overflow-wrap:anywhere]">{c.title}</p>
                <p className="mt-1 font-mono text-caption text-fg-4">{c.sha.slice(0, 7)}</p>
              </div>
            </li>
          ))}
        </ul>
      ) : <p role="status">{t(hasMerges ? "library.overview.changes.onlyMerges" : "library.overview.changes.noCommits")}</p>}
      {hasMerges && (
        <label className="flex w-fit cursor-pointer items-center gap-2 text-caption text-fg-3">
          <input type="checkbox" className="size-4" checked={showMerges} onChange={(e) => setShowMerges(e.target.checked)} />
          {t("library.overview.changes.showMerges")}
        </label>
      )}
      <div className="flex flex-wrap items-start justify-between gap-x-4 gap-y-2 border-t border-warn/15 pt-3">
        <p className="min-w-0 flex-1 basis-56">{t("library.overview.changes.caution")}</p>
        <Button size="sm" variant="ghost" className="-mr-2 ml-auto h-auto max-w-full py-1 text-caption whitespace-normal text-right" onClick={() => void openUrl(notes.url)}>
          {t("library.overview.changes.compare")}<ExternalLink aria-hidden />
        </Button>
      </div>
    </div>
  )
}
