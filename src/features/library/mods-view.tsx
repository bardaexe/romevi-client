import { useCallback, useEffect, useRef, useState } from "react"
import type * as React from "react"
import { ArrowUpRight, Check, CloudOff, Copy, Download, RefreshCw } from "lucide-react"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Spinner } from "@/components/ui/spinner"
import { Tooltip } from "@/components/ui/tooltip"
import { formatBytes, formatList, intlLocale, useLocale, useT } from "@/i18n"
import { act, copyText, openLink } from "@/lib/api"
import { allProjects, run, useStore } from "@/lib/store"
import type { CatalogMod, CatalogRuntime, CatalogView, ViceModsView } from "@/lib/types"
import { cn } from "@/lib/utils"
import { useVise, ViseRow, ViseSection } from "./vise-section"

/** How often the page asks again while the catalog downloads, and for how long. */
const POLL_MS = 1200
const POLL_TRIES = 25

/** The page's column: centred, as wide as three cards. */
const COLUMN = "mx-auto w-full max-w-[1120px] px-12"
const GRID = "grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-4"

/**
 * Mods: the Vice Mods VI row (src-tauri/src/vice_mods.rs: the app that installs mods and starts
 * larp, Darner and ReVIctory with them), then the community mod catalog
 * (src-tauri/src/mod_catalog.rs, github.com/dazacode/ViL-mods) with the builds that load each
 * mod, Vice Mods VI's catalog, and the mods of the community mod catalog's feed, with their grade.
 * Only descriptions: a Vice Mods mod is installed by that app (its card opens it there), the
 * others' files are on their authors' pages. The local mods folder is in Settings > Mods.
 */
export function ModsView() {
  const t = useT()
  const [view, setView] = useState<CatalogView | null>(null)
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined)
  const live = useRef(true)
  const vice = useViceMods()
  const vise = useVise()
  // The VISE page, behind the tab's last row.
  const [viseOpen, setViseOpen] = useState(false)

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
          <Button
            size="icon-sm"
            variant="ghost"
            className="mt-0.5 shrink-0"
            aria-label={t("library.mods.refresh")}
            disabled={fetching}
            onClick={() => {
              ask(true)
              vice.ask(true)
              vise.ask(true)
            }}
          >
            {fetching ? <Spinner className="size-4" /> : <RefreshCw />}
          </Button>
        </Tooltip>
      </header>

      {viseOpen ? (
        <div className={cn(COLUMN, "pt-6 pb-12")}>
          <ViseSection vise={vise} back={() => setViseOpen(false)} />
        </div>
      ) : (
        <>
      <div className={cn(COLUMN, "pt-6")}>
        <ViceModsRow vice={vice} />
      </div>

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
                <ModCard key={mod.id} mod={mod} view={view} vice={vice.view} />
              ))}
            </ul>
            <div className="mt-8 flex justify-center">
              <ContributeLink url={view.contribute} />
            </div>
          </>
        )}
      </div>

      {/* Last: VISE, the launcher's own script loader, as one drill-in row. */}
      <div className={cn(COLUMN, "pb-12")}>
        <ViseRow vise={vise} onOpen={() => setViseOpen(true)} />
      </div>
        </>
      )}
    </div>
  )
}

/** The Vice Mods VI row's state, asked again while its setup downloads or runs. */
function useViceMods() {
  const [view, setView] = useState<ViceModsView | null>(null)
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined)
  const live = useRef(true)
  const ask = useCallback((refresh: boolean, tries = 0) => {
    clearTimeout(timer.current)
    act<ViceModsView>({ type: "vice_mods", refresh })
      .then((v) => {
        if (!live.current) return
        setView(v)
        // While the setup downloads, and for ten minutes after it opened, until the app is there.
        const waiting = v.install.state === "downloading" || (v.install.state === "started" && !v.installed)
        if (waiting && tries < 600) timer.current = setTimeout(() => ask(false, tries + 1), v.install.state === "downloading" ? 700 : 2000)
      })
      .catch(() => {})
  }, [])
  useEffect(() => {
    live.current = true
    ask(false)
    return () => {
      live.current = false
      clearTimeout(timer.current)
    }
  }, [ask])
  return { view, ask }
}

/**
 * Vice Mods VI: the app that installs mods and starts the builds with them. Install it (its
 * setup from its own host, checked, after a question) or open it; with larp builds here, which
 * larp.exe to choose in it. A flat row with a rule below, as Settings' rows are.
 */
function ViceModsRow({ vice }: { vice: ReturnType<typeof useViceMods> }) {
  const t = useT()
  const [asking, setAsking] = useState(false)
  const v = vice.view
  if (!v) return <div className="h-[72px] border-b border-line" aria-hidden />
  const busy = v.install.state === "downloading"
  const line = !v.available
    ? t("library.mods.vice.windowsOnly")
    : v.installed
      ? v.version
        ? t("library.mods.vice.installed", { version: v.version })
        : t("library.mods.vice.installedNoVersion")
      : v.install.state === "downloading"
        ? t("library.mods.vice.downloading", { percent: Math.floor((v.install.got / Math.max(v.install.total, 1)) * 100) })
        : v.install.state === "started"
          ? t("library.mods.vice.started")
          : t("library.mods.vice.missing")
  const install = () => {
    if (v.offer) setAsking(true)
    else openLink(v.download_page)
  }
  return (
    <section aria-labelledby="vice-mods-title" className="border-b border-line pb-5">
      <div className="flex items-start justify-between gap-6">
        <div className="min-w-0">
          <h3 id="vice-mods-title" className="text-body font-semibold text-fg">
            {t("library.mods.vice.title")}
          </h3>
          <p className="mt-0.5 text-secondary text-fg-3">{line}</p>
          {v.install.state === "failed" && !v.installed && (
            <p role="alert" className="mt-1 text-secondary text-bad">
              {v.install.error}
            </p>
          )}
        </div>
        {v.available && (
          <div className="flex shrink-0 items-center gap-2">
            {v.installed ? (
              <Button size="sm" onClick={() => void run({ type: "vice_mods_open" }).then(() => vice.ask(false))}>
                {t("library.mods.vice.open")}
              </Button>
            ) : (
              <Button size="sm" disabled={busy} onClick={install}>
                {busy ? <Spinner className="size-3.5" /> : <Download />} {t("library.mods.vice.install")}
              </Button>
            )}
          </div>
        )}
      </div>
      {v.installed && v.larp.length > 0 && (
        <div className="mt-4">
          <p className="text-secondary text-fg-2">{t("library.mods.vice.larp")}</p>
          <ul className="mt-2 space-y-1.5">
            {v.larp.map((b) => (
              <LarpProgram key={b.program} name={b.name} program={b.program} />
            ))}
          </ul>
          <p className="mt-2 text-caption text-fg-4">{t("library.mods.vice.larpSaves")}</p>
        </div>
      )}
      {asking && v.offer && (
        <Dialog
          open
          onOpenChange={(o) => !o && setAsking(false)}
          title={t("library.mods.vice.confirm.title")}
          description={t("library.mods.vice.confirm.body", { version: v.offer.version, size: formatBytes(v.offer.size) })}
          footer={
            <>
              <Button
                variant="primary"
                onClick={() => {
                  setAsking(false)
                  void run({ type: "vice_mods_install" }).then(() => vice.ask(false))
                }}
              >
                <Download /> {t("library.mods.vice.confirm.install")}
              </Button>
              <Button variant="ghost" onClick={() => setAsking(false)}>
                {t("common.cancel")}
              </Button>
            </>
          }
        >
          <p className="text-secondary text-fg-3">{t("library.mods.vice.confirm.note")}</p>
          <Button size="sm" variant="ghost" className="-ms-3 mt-2 text-fg-3" onClick={() => openLink(v.download_page)}>
            {t("library.mods.vice.confirm.page")} <ArrowUpRight />
          </Button>
        </Dialog>
      )}
    </section>
  )
}

/** One larp build's program, to choose in Vice Mods, with a copy button. */
function LarpProgram({ name, program }: { name: string; program: string }) {
  const t = useT()
  const [copied, setCopied] = useState(false)
  return (
    <li className="flex items-center gap-3 text-caption">
      <span className="w-28 shrink-0 truncate text-fg-3">{name}</span>
      <span dir="ltr" className="min-w-0 flex-1 truncate font-mono text-fg-2" title={program}>
        {program}
      </span>
      <Tooltip label={copied ? t("library.mods.vice.copied") : t("library.mods.vice.copy")}>
        <Button
          size="icon-sm"
          variant="ghost"
          className="shrink-0"
          aria-label={t("library.mods.vice.copy")}
          onClick={() => void copyText(program).then(() => setCopied(true), () => {})}
        >
          {copied ? <Check /> : <Copy />}
        </Button>
      </Tooltip>
    </li>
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
    <Button size="sm" variant="ghost" className="text-fg-3" onClick={() => openLink(url)}>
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

function ModCard({ mod, view, vice }: { mod: CatalogMod; view: CatalogView; vice: ViceModsView | null }) {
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
      {/* Every card has the same picture frame: the feed's thumbnail (the repo's social preview
          or a README picture) filling it, or a plain panel with the mod's initial. */}
      <div className="-mx-4 -mt-4 mb-4 aspect-[2/1] w-[calc(100%+2rem)] max-w-none overflow-hidden border-b border-line bg-fill-2">
        {mod.thumbnail && !coverFailed ? (
          <img src={mod.thumbnail} alt="" loading="lazy" className="size-full object-cover" onError={() => setCoverFailed(true)} />
        ) : (
          <div aria-hidden className="grid size-full place-items-center font-display text-[56px] font-semibold text-fg-4/60">
            {name.slice(0, 1).toUpperCase()}
          </div>
        )}
      </div>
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

      {/* Two lines of summary and one status line on every card, so cards side by side line up. */}
      <p className="mt-3 line-clamp-2 min-h-[2lh] text-secondary text-fg-2">{summary}</p>
      <p className="mt-2 flex min-h-[1lh] items-center gap-1 truncate text-caption text-fg-3">
        {mod.installed && (
          <span className="flex items-center gap-1 text-ok">
            <Check className="size-3.5" aria-hidden /> {t("library.mods.card.installed")}
          </span>
        )}
        {mod.installed && needs.length > 0 && <span aria-hidden> · </span>}
        {needs.length > 0 && <span className="truncate">{t("library.mods.card.needs", { mods: formatList(needs) })}</span>}
      </p>

      {/* The feed does not say which builds load a mod. */}
      {mod.catalog !== "feed" && <div className="mt-4">
        <p className="text-caption text-fg-3">{t("library.mods.card.worksWith")}</p>
        <ul className="mt-2 flex flex-wrap gap-2 text-caption">
          {runtimes.length === 0 ? (
            <li className="rounded-sm border border-line px-2 py-0.5 text-fg-4">{t("library.mods.card.noBuild")}</li>
          ) : (
            runtimes.map((r) => <RuntimeChip key={r.id} runtime={r} yours={hasRuntime(r, installed)} />)
          )}
        </ul>
      </div>}

      <div className="mt-auto flex items-center justify-between gap-3 pt-4">
        <p className="min-w-0 text-caption text-fg-3">{meta.map((part, i) => <span key={i}>{i > 0 && " · "}{part}</span>)}</p>
        {mod.vicemods && vice?.installed ? (
          // Vice Mods VI is here: the mod opens in it, which asks before it installs anything.
          <div className="-me-2 flex shrink-0 items-center gap-1">
            <Button
              size="sm"
              variant="ghost"
              aria-label={t("library.mods.card.installInViceLabel", { name })}
              onClick={() => void run({ type: "vice_mods_link", kind: "install", mod_ref: mod.vicemods!, version: mod.version || null })}
            >
              {t("library.mods.card.installInVice")}
            </Button>
            <Button
              size="sm"
              variant="ghost"
              aria-label={t("library.mods.card.openInViceLabel", { name })}
              onClick={() => void run({ type: "vice_mods_link", kind: "mod", mod_ref: mod.vicemods! })}
            >
              {t("library.mods.card.openInVice")} <ArrowUpRight />
            </Button>
          </div>
        ) : (
          mod.source && (
            <Button size="sm" variant="ghost" className="-me-2" aria-label={t("library.mods.card.openLabel", { name })} onClick={() => openLink(mod.source!)}>
              {t("library.mods.card.open")} <ArrowUpRight />
            </Button>
          )
        )}
      </div>
    </li>
  )
}
