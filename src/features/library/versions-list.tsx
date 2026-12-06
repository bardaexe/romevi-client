import { useEffect, useState } from "react"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { intlLocale, useT } from "@/i18n"
import { inTauri } from "@/lib/api"
import { shortCommit } from "@/lib/format"
import { run, useStore } from "@/lib/store"
import type { Project, ProjectVersions } from "@/lib/types"

type Version = ProjectVersions["versions"][number]

/** Rows shown before "Show all". */
const PREVIEW = 8

/** Whether two commits are the same, either written in full or shortened. */
export function sameCommit(a: string | null | undefined, b: string | null | undefined) {
  if (!a || !b || a.length < 7 || b.length < 7) return false
  const [x, y] = [a.toLowerCase(), b.toLowerCase()]
  return x.startsWith(y) || y.startsWith(x)
}

/** Whether `v` is the version `p` has installed now. */
export function isInstalled(p: Project, kind: ProjectVersions["kind"], v: Version) {
  return kind === "releases" ? !!v.tag && v.tag === p.release?.tag : sameCommit(v.commit, p.built)
}

/** Whether a project's versions can be listed: an installed git project the launcher downloads itself. */
export function hasVersions(p: Project) {
  return p.kind === "git" && p.installed && !p.listing.nuked && !p.repo.startsWith("archive://") && !p.release?.source && p.release?.kind !== "source"
}

async function load(repo: string): Promise<ProjectVersions> {
  if (!inTauri) return (await import("@/dev/mock")).mockBackend.projectVersions(repo)
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<ProjectVersions>("project_versions", { repo })
}


/**
 * The Changes tab's versions: recent commits (with their tags) or releases, each with a quiet
 * Install this version. Read only when the player asks (GitHub's rate limit).
 */
export function VersionsList({ project: p }: { project: Project }) {
  const t = useT()
  const screenshot = useStore((s) => s.screenshot)
  const busy = useStore((s) => !!s.snap?.job.running || (s.snap?.active_builds ?? 0) > 0)
  const [asked, setAsked] = useState(false)
  const [attempt, setAttempt] = useState(0)
  const [list, setList] = useState<ProjectVersions | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [all, setAll] = useState(false)
  const [picked, setPicked] = useState<Version | null>(null)
  useEffect(() => {
    if (!asked || screenshot) return
    let active = true
    setList(null)
    setError(null)
    load(p.repo).then((l) => { if (active) setList(l) }).catch((e: unknown) => { if (active) setError(String(e)) })
    return () => { active = false }
  }, [asked, attempt, screenshot, p.repo, p.branch])
  if (!hasVersions(p) || screenshot) return null

  const date = (iso: string | null) => {
    const when = iso ? new Date(iso) : null
    return when && !Number.isNaN(when.getTime()) ? new Intl.DateTimeFormat(intlLocale(), { dateStyle: "medium" }).format(when) : null
  }
  const name = (v: Version) => v.tag ?? shortCommit(v.commit) ?? v.id
  const rows = list ? (all ? list.versions : list.versions.slice(0, PREVIEW)) : []

  return (
    <section className="space-y-3 pt-4">
      <div>
        <h3 className="font-semibold">{t("versions.title")}</h3>
        <p className="mt-1 text-secondary text-fg-3">{list?.kind === "releases" ? t("versions.introRelease") : t("versions.intro")}</p>
      </div>
      {!asked ? (
        <Button onClick={() => setAsked(true)}>{t("versions.show")}</Button>
      ) : error ? (
        <div className="flex flex-wrap items-center gap-3 text-secondary text-fg-3">
          <span>{error === "rateLimit" ? t("versions.error.rateLimit") : error === "unavailable" ? t("versions.error.unavailable") : t("versions.error.error")}</span>
          <Button variant="ghost" size="sm" onClick={() => setAttempt((n) => n + 1)}>{t("versions.retry")}</Button>
        </div>
      ) : !list ? (
        <p className="text-secondary text-fg-3">{t("versions.loading")}</p>
      ) : list.versions.length === 0 ? (
        <p className="text-secondary text-fg-3">{t("versions.empty")}</p>
      ) : (
        <>
          <ul className="divide-y divide-line border-y border-line">
            {rows.map((v) => {
              const installed = isInstalled(p, list.kind, v)
              const title = v.title || v.tag || t("versions.commit", { commit: shortCommit(v.commit) ?? "" })
              const details = [v.title && v.tag, v.commit && shortCommit(v.commit), date(v.date), v.prerelease && t("versions.prerelease")].filter(Boolean)
              return (
                <li key={v.id} className="group flex min-h-[56px] items-center gap-4 py-2.5">
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-body text-fg" title={v.title || undefined}>{title}</p>
                    {details.length > 0 && <p className="mt-0.5 truncate text-caption text-fg-3"><span className="font-mono">{details.join(" · ")}</span></p>}
                  </div>
                  {installed ? (
                    <span className="shrink-0 px-3 text-secondary text-fg-3">{t("versions.installed")}</span>
                  ) : (
                    <Button
                      variant="ghost"
                      size="sm"
                      disabled={busy || p.checking}
                      className="opacity-0 transition-opacity group-hover:opacity-100 focus-visible:opacity-100 group-focus-within:opacity-100 motion-reduce:transition-none"
                      onClick={() => setPicked(v)}
                    >
                      {t("versions.install")}
                    </Button>
                  )}
                </li>
              )
            })}
          </ul>
          {!all && list.versions.length > PREVIEW && (
            <Button variant="ghost" size="sm" onClick={() => setAll(true)}>{t("versions.showAll", { count: list.versions.length })}</Button>
          )}
        </>
      )}
      <Dialog
        open={!!picked}
        onOpenChange={(open) => { if (!open) setPicked(null) }}
        title={picked ? t("versions.confirm.title", { version: name(picked) }) : ""}
        description={list?.kind === "releases" ? t("versions.confirm.replaced") : t("versions.confirm.kept")}
        footer={
          <>
            <Button variant="primary" disabled={busy} onClick={() => { const v = picked; setPicked(null); if (v) void run({ type: "install_version", repo: p.repo, version: v.id }) }}>{t("versions.confirm.action")}</Button>
            <Button variant="ghost" onClick={() => setPicked(null)}>{t("common.cancel")}</Button>
          </>
        }
      />
    </section>
  )
}
