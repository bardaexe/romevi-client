import { useCallback, useEffect, useRef, useState } from "react"
import type * as React from "react"
import { ArrowUpRight, Check, CloudOff, RefreshCw } from "lucide-react"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { Tooltip } from "@/components/ui/tooltip"
import { formatBytes, formatList, intlLocale, useLocale, useT } from "@/i18n"
import { act, openUrl } from "@/lib/api"
import { allProjects, useStore } from "@/lib/store"
import type { CatalogMod, CatalogRuntime, CatalogView } from "@/lib/types"
import { cn } from "@/lib/utils"

/** How often the page asks again while the catalog downloads, and for how long. */
const POLL_MS = 1200
const POLL_TRIES = 25

/** The page's column: centred, as wide as three cards. */
const COLUMN = "mx-auto w-full max-w-[1120px] px-12"
const GRID = "grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-4"

/**
 * Mods: the community mod catalog (src-tauri/src/mod_catalog.rs, github.com/dazacode/ViL-mods),
 * with the builds that load each mod, then the mods of the community mod catalog's feed, with
 * their grade. Only descriptions: each mod's files are on its author's
 * page, which the card opens. The local mods folder is in Settings > Mods.
 */
export function ModsView() {
  const t = useT()
  const [view, setView] = useState<CatalogView | null>(null)
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined)
  const live = useRef(true)

  const ask = useCallback((refresh: boolean, tries = 0) => {
    clearTimeout(timer.current)
    act<CatalogView>({ type: "mod_catalog", refresh })
      .then((v) => {
        if (!live.current) return
        setView(v)
        if (v.fetching && tries < POLL_TRIES) timer.current = setTimeout(() => ask(false, tries + 1), POLL_MS)
      })
      .catch(() => live.current && setView((v) => v ?? OFFLINE))
  }, [])

  useEffect(() => {
    live.current = true
    ask(false)
    return () => {
      live.current = false
      clearTimeout(timer.current)
    }
  }, [ask])

  const fetching = view?.fetching ?? true
  const status = view?.status ?? "loading"
  const centred = status === "offline" || status === "newer" || (status === "ready" && view!.mods.length === 0)
  return (
    <div className="flex h-full flex-col overflow-y-auto">
      <div data-tauri-drag-region="deep" className="drag h-6 shrink-0" />
      <header className={cn(COLUMN, "flex items-start justify-between gap-6")}>
        <div className="min-w-0">
          <h2 className="font-display text-section font-semibold text-fg">{t("library.mods.title")}</h2>
          <p className="mt-1 text-secondary text-fg-3">{t("library.mods.description")}</p>
        </div>
        <Tooltip label={t("library.mods.refresh")}>
          <Button size="icon-sm" variant="ghost" className="mt-0.5 shrink-0" aria-label={t("library.mods.refresh")} disabled={fetching} onClick={() => ask(true)}>
            {fetching ? <Spinner className="size-4" /> : <RefreshCw />}
          </Button>
        </Tooltip>
      </header>

      <div className={cn(COLUMN, "flex flex-1 flex-col pt-8 pb-12", centred && "items-center justify-center")}>
        {!view || status === "loading" ? (
          <CatalogSkeleton />
        ) : status === "offline" ? (
          <Centred art={<CloudOff className="mb-4 size-8 text-fg-4" aria-hidden />} title={t("library.mods.offline.title")} body={t("library.mods.offline.body")} alert>
            <Button className="mt-6" size="sm" onClick={() => ask(true)}>
              <RefreshCw /> {t("common.retry")}
            </Button>
          </Centred>
        ) : status === "newer" ? (
          <Centred title={t("library.mods.newer.title")} body={t("library.mods.newer.body")} />
        ) : view.mods.length === 0 ? (
          <Empty view={view} />
        ) : (
          <>
            {view.failed && view.generated && <Stale generated={view.generated} />}
            <ul className={GRID}>
              {view.mods.map((mod) => (
                <ModCard key={mod.id} mod={mod} view={view} />
              ))}
            </ul>
            <div className="mt-8 flex justify-center">
              <ContributeLink url={view.contribute} />
            </div>
          </>
        )}
      </div>
    </div>
  )
}

const OFFLINE: CatalogView = { status: "offline", fetching: false, failed: true, generated: null, repo: "", contribute: "", runtimes: [], mods: [] }

/** The repos of the projects installed here, lowercase: a runtime the player has is marked. */
function useInstalledRepos(): Set<string> {
  const joined = useStore((s) =>
    s.snap
      ? allProjects(s.snap)
          .filter((p) => p.installed)
          .map((p) => p.repo.toLowerCase())
          .sort()
          .join("\n")
      : "",
  )
  return new Set(joined ? joined.split("\n") : [])
}

const hasRuntime = (r: CatalogRuntime, installed: Set<string>) => r.repos.some((repo) => installed.has(repo.toLowerCase()))

/** For mod makers: the catalog's "Adding a mod" page. The page's only link to GitHub. */
function ContributeLink({ url }: { url: string }) {
  const t = useT()
  if (!url) return null
  return (
    <Button size="sm" variant="ghost" className="text-fg-3" onClick={() => void openUrl(url)}>
      {t("library.mods.contribute")} <ArrowUpRight />
    </Button>
  )
}

function CatalogSkeleton() {
  const t = useT()
  return (
    <div aria-busy="true" aria-label={t("library.mods.loading")} className={GRID}>
      {[0, 1, 2].map((i) => (
        <div key={i} className="rounded-lg border border-line bg-fill-1 p-4">
          <div className="flex items-center gap-3">
            <div className="size-10 animate-pulse rounded-md bg-fill-3" />
            <div className="flex-1 space-y-2">
              <div className="h-3.5 w-2/5 animate-pulse rounded-xs bg-fill-3" />
              <div className="h-3 w-1/4 animate-pulse rounded-xs bg-fill-2" />
            </div>
          </div>
          <div className="mt-4 h-3 w-full animate-pulse rounded-xs bg-fill-2" />
          <div className="mt-2 h-3 w-3/4 animate-pulse rounded-xs bg-fill-2" />
          <div className="mt-6 flex gap-2">
            <div className="h-5 w-24 animate-pulse rounded-sm bg-fill-2" />
            <div className="h-5 w-20 animate-pulse rounded-sm bg-fill-2" />
          </div>
        </div>
      ))}
    </div>
  )
}

/** A centred message: the empty catalog, no answer, a catalog too new. */
function Centred({ title, body, alert, art, children }: { title: string; body: string; alert?: boolean; art?: React.ReactNode; children?: React.ReactNode }) {
  return (
    <div className="flex max-w-[440px] flex-col items-center text-center">
      {art}
      <h3 className="font-display text-section font-semibold text-fg">{title}</h3>
      <p role={alert ? "alert" : undefined} className="mt-2 text-body text-fg-3">
        {body}
      </p>
      {children}
    </div>
  )
}

function Stale({ generated }: { generated: string }) {
  const t = useT()
  const when = new Date(generated)
  // useT subscribes to the language, so the date is built again when it changes.
  const date = Number.isNaN(when.getTime()) ? generated : new Intl.DateTimeFormat(intlLocale(), { dateStyle: "medium" }).format(when)
  return <p className="mb-4 text-secondary text-warn">{t("library.mods.stale", { date })}</p>
}

/** Three mod cards fanned out, the front one still blank, with a line of the app's dusk colours. */
function EmptyShelf() {
  const back = { fill: "var(--color-fill-2)", stroke: "var(--color-line-2)" }
  return (
    <svg viewBox="0 0 176 120" width="176" height="120" fill="none" aria-hidden className="mb-6">
      <defs>
        <linearGradient id="mods-dusk" x1="0" y1="0" x2="1" y2="0">
          <stop offset="0" style={{ stopColor: "var(--color-accent)" }} />
          <stop offset="1" style={{ stopColor: "var(--color-warn)" }} />
        </linearGradient>
      </defs>
      <rect x="46" y="28" width="84" height="62" rx="10" transform="translate(-20 2) rotate(-12 88 59)" style={back} />
      <rect x="46" y="28" width="84" height="62" rx="10" transform="translate(20 -2) rotate(10 88 59)" style={back} />
      <rect x="42" y="30" width="92" height="66" rx="12" style={{ fill: "var(--color-raised)", stroke: "var(--color-line-2)" }} />
      <rect x="55" y="43" width="22" height="22" rx="6" strokeDasharray="3 3" style={{ stroke: "var(--color-fg-4)" }} />
      <rect x="85" y="46" width="36" height="6" rx="3" style={{ fill: "var(--color-fill-4)" }} />
      <rect x="85" y="57" width="24" height="5" rx="2.5" style={{ fill: "var(--color-fill-3)" }} />
      <rect x="55" y="79" width="66" height="3" rx="1.5" fill="url(#mods-dusk)" opacity="0.9" />
    </svg>
  )
}

/**
 * The catalog has no mods yet. Below, the builds that already load mods (the catalog's
 * runtimes.json), the ones installed here first and checked, then the link for mod makers.
 */
function Empty({ view }: { view: CatalogView }) {
  const t = useT()
  const installed = useInstalledRepos()
  const runtimes = [...view.runtimes].sort((a, b) => Number(hasRuntime(b, installed)) - Number(hasRuntime(a, installed)))
  return (
    <Centred art={<EmptyShelf />} title={t("library.mods.empty.title")} body={t("library.mods.empty.body")}>
      {runtimes.length > 0 && (
        <div className="mt-8">
          <p className="text-caption text-fg-4">{t("library.mods.empty.worksWith")}</p>
          <ul className="mt-2 flex flex-wrap justify-center gap-2 text-caption">
            {runtimes.map((r) => (
              <RuntimeChip key={r.id} runtime={r} yours={hasRuntime(r, installed)} />
            ))}
          </ul>
        </div>
      )}
      <div className="mt-8">
        <ContributeLink url={view.contribute} />
      </div>
    </Centred>
  )
}

/** A build that loads the mod; one installed here is checked, with a tooltip saying so. Its list sets the size (cn() would drop text-caption beside a colour). */
function RuntimeChip({ runtime, yours }: { runtime: CatalogRuntime; yours: boolean }) {
  const t = useT()
  const chip = (
    <li
      className={cn(
        "flex items-center gap-1 rounded-sm border px-2 py-0.5",
        yours ? "border-accent/40 text-accent-fg" : "border-line text-fg-2",
      )}
    >
      {yours && <Check className="size-3" aria-hidden />}
      {runtime.name}
    </li>
  )
  return yours ? <Tooltip label={t("library.mods.card.yourBuild")}>{chip}</Tooltip> : chip
}

function useKindLabel() {
  const t = useT()
  const labels: Record<string, () => string> = {
    "victory-dll": () => t("library.mods.kinds.victoryDll"),
    "host-dll": () => t("library.mods.kinds.hostDll"),
    "shvi-plugin": () => t("library.mods.kinds.shviPlugin"),
    viper: () => t("library.mods.kinds.viper"),
    leonida: () => t("library.mods.kinds.leonida"),
    "loose-files": () => t("library.mods.kinds.looseFiles"),
    "stream-replace": () => t("library.mods.kinds.streamReplace"),
    // The feed's kinds.
    tool: () => t("library.mods.kinds.tool"),
    framework: () => t("library.mods.kinds.framework"),
    patch: () => t("library.mods.kinds.patch"),
    menu: () => t("library.mods.kinds.menu"),
    utility: () => t("library.mods.kinds.utility"),
    vehicle: () => t("library.mods.kinds.vehicle"),
    map: () => t("library.mods.kinds.map"),
    graphics: () => t("library.mods.kinds.graphics"),
    audio: () => t("library.mods.kinds.audio"),
    weapon: () => t("library.mods.kinds.weapon"),
    character: () => t("library.mods.kinds.character"),
  }
  return (kind: string) => labels[kind]?.() ?? kind
}

function ModCard({ mod, view }: { mod: CatalogMod; view: CatalogView }) {
  const t = useT()
  const locale = useLocale()
  const kindLabel = useKindLabel()
  const installed = useInstalledRepos()
  const [iconFailed, setIconFailed] = useState(false)
  const [coverFailed, setCoverFailed] = useState(false)
  const own = mod.translations[locale]
  const name = own?.name || mod.name
  const summary = own?.summary || mod.summary
  const runtimes = mod.runtimes.map((id) => view.runtimes.find((r) => r.id === id)).filter((r): r is CatalogRuntime => !!r)
  const needs = mod.requires.map((id) => view.mods.find((m) => m.id === id)?.name ?? id)
  const meta: React.ReactNode[] = [
    mod.grade ? (
      <Tooltip label={t("library.mods.card.gradeHint")}>
        <span tabIndex={0} className="font-medium text-fg-2">
          {t("library.mods.card.grade", { grade: mod.grade })}
        </span>
      </Tooltip>
    ) : null,
    kindLabel(mod.kind),
    mod.license && mod.license !== "NOASSERTION" ? mod.license : null,
    mod.delivery === "source" ? t("library.mods.card.source") : mod.size > 0 ? <span dir="ltr">{formatBytes(mod.size)}</span> : null,
  ].filter(Boolean)

  return (
    <li className="flex flex-col overflow-hidden rounded-lg border border-line bg-fill-1 p-4">
      {/* The feed's thumbnail: the repo's social preview or a README picture, shown whole. */}
      {mod.thumbnail && !coverFailed && (
        <img
          src={mod.thumbnail}
          alt=""
          loading="lazy"
          className="-mx-4 -mt-4 mb-4 aspect-[2/1] w-[calc(100%+2rem)] max-w-none border-b border-line bg-fill-2 object-contain"
          onError={() => setCoverFailed(true)}
        />
      )}
      <div className="flex items-start gap-3">
        {mod.icon && !iconFailed ? (
          <img src={mod.icon} alt="" className="size-10 shrink-0 rounded-md bg-fill-2 object-cover" onError={() => setIconFailed(true)} />
        ) : (
          <div aria-hidden className="grid size-10 shrink-0 place-items-center rounded-md bg-fill-3 font-display text-lead font-semibold text-fg-2">
            {name.slice(0, 1).toUpperCase()}
          </div>
        )}
        <div className="min-w-0 flex-1">
          <div className="flex items-baseline gap-2">
            <h3 className="min-w-0 truncate text-body font-semibold text-fg">{name}</h3>
            <span className="shrink-0 font-mono text-caption text-fg-4">{mod.version}</span>
          </div>
          {mod.authors.length > 0 && (
            <p className="truncate text-caption text-fg-3">{t("library.mods.card.by", { authors: formatList(mod.authors.map((a) => a.name)) })}</p>
          )}
        </div>
      </div>

      <p className="mt-3 line-clamp-2 text-secondary text-fg-2">{summary}</p>
      {mod.installed && (
        <p className="mt-2 flex items-center gap-1 text-caption text-ok">
          <Check className="size-3.5" aria-hidden /> {t("library.mods.card.installed")}
        </p>
      )}
      {needs.length > 0 && <p className="mt-2 text-caption text-fg-3">{t("library.mods.card.needs", { mods: formatList(needs) })}</p>}

      {/* The feed does not say which builds load a mod. */}
      {mod.catalog === "vil" && <div className="mt-4">
        <p className="text-caption text-fg-3">{t("library.mods.card.worksWith")}</p>
        {runtimes.length === 0 ? (
          <p className="mt-2 text-caption text-fg-4">{t("library.mods.card.noBuild")}</p>
        ) : (
          <ul className="mt-2 flex flex-wrap gap-2 text-caption">
            {runtimes.map((r) => (
              <RuntimeChip key={r.id} runtime={r} yours={hasRuntime(r, installed)} />
            ))}
          </ul>
        )}
      </div>}

      <div className="mt-auto flex items-center justify-between gap-3 pt-4">
        <p className="min-w-0 text-caption text-fg-3">{meta.map((part, i) => <span key={i}>{i > 0 && " · "}{part}</span>)}</p>
        {mod.source && (
          <Button size="sm" variant="ghost" className="-me-2" aria-label={t("library.mods.card.openLabel", { name })} onClick={() => void openUrl(mod.source!)}>
            {t("library.mods.card.open")} <ArrowUpRight />
          </Button>
        )}
      </div>
    </li>
  )
}
