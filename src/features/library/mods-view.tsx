import { useCallback, useEffect, useRef, useState } from "react"
import type * as React from "react"
import { ArrowUpRight, Check, CloudOff, RefreshCw } from "lucide-react"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Segmented } from "@/components/ui/segmented"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { Tooltip } from "@/components/ui/tooltip"
import { formatBytes, formatList, intlLocale, useLocale, useT } from "@/i18n"
import { act, openLink } from "@/lib/api"
import { allProjects, useStore } from "@/lib/store"
import type { CatalogMod, CatalogRuntime, CatalogView, ViceModsBuild, ViceModsStep } from "@/lib/types"
import { cn } from "@/lib/utils"
import { PresetSelect, sendLink, StepButton, stepLine, useViceMods, type ViceMods } from "./vicemods"
import { useVise, ViseRow, ViseSection } from "./vise-section"

/** How often the page asks again while the catalog downloads, and for how long. */
const POLL_MS = 1200
const POLL_TRIES = 25

/** The page's column: centred, as wide as three cards. */
const COLUMN = "mx-auto w-full max-w-[1120px] px-12"
const GRID = "grid grid-cols-[repeat(auto-fill,minmax(280px,1fr))] gap-4"

/**
 * Mods, per build. Left: the installed builds, each with its preset (a Vice Mods VI profile) or
 * None. Right: the chosen build's Preset and Edit in Vice Mods VI, then Installed (the preset's
 * mods, on or off) and Browse (the catalogs, filtered to mods that work with the build). Vice
 * Mods VI installs and runs the mods (src-tauri/src/vice_mods.rs, vicemods_bridge.rs); while it
 * isn't ready, one row above names the one next step. Without builds (or off Windows) the page is
 * the catalogs alone. Last: VISE, the launcher's own script loader, as one drill-in row.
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
  const selectedRepo = useStore((s) => s.snap?.selected ?? null)
  const [picked, setPicked] = useState<string | null>(null)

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

  const builds = vice.view?.builds ?? []
  // The build shown: the one picked here, else the library's, else the first a loader starts.
  const build =
    builds.find((b) => b.repo === picked) ?? builds.find((b) => b.repo === selectedRepo && b.loader) ?? builds.find((b) => b.loader) ?? builds[0] ?? null
  const fetching = view?.fetching ?? true
  const step: ViceModsStep = build?.loader ? build.step : (vice.view?.state ?? "missing")
  const showStep = !!vice.view && step !== "ready" && (!build || build.loader)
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
          {showStep && (
            <div className={cn(COLUMN, "pt-6")}>
              <StepRow step={step} build={build} vice={vice} />
            </div>
          )}
          {builds.length > 0 && build ? (
            <div className={cn(COLUMN, "flex flex-1 gap-10 pt-8 pb-12")}>
              <BuildList builds={builds} shown={build.repo} onPick={setPicked} />
              <div className="min-w-0 flex-1">
                <BuildPanel key={build.repo} build={build} vice={vice} view={view} ask={ask} />
              </div>
            </div>
          ) : (
            <div className={cn(COLUMN, "flex flex-1 flex-col pt-8 pb-12")}>
              <Catalog view={view} ask={ask} build={null} vice={vice} />
            </div>
          )}
          <div className={cn(COLUMN, "pb-12")}>
            <ViseRow vise={vise} onOpen={() => setViseOpen(true)} />
          </div>
        </>
      )}
    </div>
  )
}

/** The one next step with Vice Mods VI: one line and one button, a flat row with a rule below. */
function StepRow({ step, build, vice }: { step: ViceModsStep; build: ViceModsBuild | null; vice: ViceMods }) {
  const t = useT()
  const v = vice.view
  return (
    <section aria-label={t("library.mods.vice.name")} className="flex min-h-16 items-center justify-between gap-6 border-b border-line pb-5">
      <div className="min-w-0">
        <p className="text-body text-fg">{stepLine(t, step, build?.name ?? null, v)}</p>
        {v?.install.state === "failed" && !v.installed && (
          <p role="alert" className="mt-1 text-secondary text-bad">
            {v.install.error}
          </p>
        )}
      </div>
      <div className="shrink-0">
        <StepButton step={step} vice={vice} />
      </div>
    </section>
  )
}

/** The installed builds: name, then the preset and its mods on, or None. Builds no loader starts are dimmed. */
function BuildList({ builds, shown, onPick }: { builds: ViceModsBuild[]; shown: string; onPick(repo: string): void }) {
  const t = useT()
  return (
    <nav aria-label={t("library.mods.vice.builds")} className="w-56 shrink-0">
      <p className="px-3 pb-2 text-caption text-fg-4">{t("library.mods.vice.builds")}</p>
      <ul className="space-y-0.5">
        {builds.map((b) => (
          <li key={b.repo}>
            <button
              type="button"
              aria-current={b.repo === shown ? "true" : undefined}
              onClick={() => onPick(b.repo)}
              className={cn(
                "block w-full cursor-pointer rounded-md px-3 py-2 text-start outline-none focus-visible:ring-2 focus-visible:ring-accent/30",
                b.repo === shown ? "bg-fill-2" : "hover:bg-fill-1",
                !b.loader && "opacity-55",
              )}
            >
              <span className={cn("block truncate text-body", b.repo === shown ? "font-semibold text-fg" : "text-fg-2")}>{b.name}</span>
              <span className="mt-0.5 block truncate text-caption text-fg-3">
                {!b.loader ? t("library.mods.vice.noLoader") : b.preset_name ? `${b.preset_name} · ${b.count}` : t("library.mods.vice.none")}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </nav>
  )
}

/** One build: its Preset and Edit in Vice Mods VI, then Installed and Browse. */
function BuildPanel({ build: b, vice, view, ask }: { build: ViceModsBuild; vice: ViceMods; view: CatalogView | null; ask(refresh: boolean): void }) {
  const t = useT()
  // Until Vice Mods VI is ready the preset has nothing to show: the catalog first.
  const [tab, setTab] = useState<"installed" | "browse">(b.step === "ready" ? "installed" : "browse")
  if (!b.loader)
    return (
      <div>
        <h3 className="font-display text-lead font-semibold text-fg">{b.name}</h3>
        <p className="mt-1 text-secondary text-fg-3">{t("library.mods.vice.noLoaderLong", { runtime: b.runtime })}</p>
      </div>
    )
  const presets = b.step === "ready" && b.presets_known
  return (
    <div>
      <div className={cn("flex flex-wrap items-center justify-between gap-4", presets && "border-b border-line pb-5")}>
        <h3 className="min-w-0 truncate font-display text-lead font-semibold text-fg">{b.name}</h3>
        {presets && (
          <div className="flex items-center gap-3">
            <span className="text-secondary text-fg-3">{t("library.mods.vice.preset")}</span>
            <PresetSelect build={b} onChanged={() => vice.ask(false)} />
            {b.preset && (
              <Button size="sm" variant="ghost" onClick={() => void sendLink({ kind: "profile", profile: b.preset! })}>
                {t("library.mods.vice.edit")} <ArrowUpRight />
              </Button>
            )}
          </div>
        )}
      </div>
      <Segmented
        className="mt-5"
        size="sm"
        label={t("library.mods.title")}
        value={tab}
        onChange={(v) => setTab(v as "installed" | "browse")}
        options={[
          { value: "installed", label: t("library.mods.vice.tabInstalled") },
          { value: "browse", label: t("library.mods.vice.tabBrowse") },
        ]}
      />
      <div className="mt-5">{tab === "installed" ? <Installed build={b} view={view} vice={vice} onBrowse={() => setTab("browse")} /> : <Catalog view={view} ask={ask} build={b} vice={vice} />}</div>
    </div>
  )
}

/** A mod's name from the catalogs, else its slug. */
function modName(view: CatalogView | null, ref: string) {
  return view?.mods.find((m) => m.vicemods === ref)?.name ?? ref.split("/")[1] ?? ref
}

/** The preset's mods, one flat row each, on or off; a mod this build's loader can't load says so. */
function Installed({ build: b, view, vice, onBrowse }: { build: ViceModsBuild; view: CatalogView | null; vice: ViceMods; onBrowse(): void }) {
  const t = useT()
  if (b.step !== "ready" || !b.presets_known)
    return <p className="text-secondary text-fg-3">{b.step === "ready" || b.step === "unknown" ? t("library.mods.vice.installedOld") : t("library.mods.vice.installedWaiting")}</p>
  if (!b.preset) return <p className="text-secondary text-fg-3">{t("library.mods.vice.installedNone")}</p>
  if (b.mods.length === 0)
    return (
      <p className="text-secondary text-fg-3">
        {t("library.mods.vice.installedEmpty")}{" "}
        <button type="button" className="cursor-pointer text-fg-2 underline-offset-2 hover:text-fg hover:underline" onClick={onBrowse}>
          {t("library.mods.vice.tabBrowse")}
        </button>
      </p>
    )
  const on = b.mods.filter((m) => m.on && m.works).length
  return (
    <>
      <ul className="divide-y divide-line border-y border-line">
        {b.mods.map((m) => {
          const name = modName(view, m.ref)
          return (
            <li key={m.ref} className="flex min-h-14 items-center gap-6 py-3">
              <div className="min-w-0 flex-1">
                <p className="flex items-baseline gap-2">
                  <span className="truncate text-body text-fg">{name}</span>
                  <span className="shrink-0 font-mono text-caption text-fg-4">{m.version}</span>
                </p>
                {!m.works && <p className="mt-0.5 text-caption text-fg-3">{t("library.mods.vice.notFor", { runtime: b.runtime })}</p>}
              </div>
              <Switch
                aria-label={t("library.mods.vice.modOn", { name })}
                disabled={!b.supports.includes("profile/mod")}
                checked={m.on}
                onCheckedChange={(checked) => void sendLink({ kind: "profile_mod", profile: b.preset!, mod_ref: m.ref, on: checked }).then(() => vice.ask(false))}
              />
            </li>
          )
        })}
      </ul>
      {on > 1 && <p className="mt-3 text-caption text-fg-4">{t("library.mods.vice.loadOrder")}</p>}
    </>
  )
}

/** Whether a catalog mod works with the build: one of its runtimes lists the build's repo. */
function worksWith(mod: CatalogMod, view: CatalogView, b: ViceModsBuild) {
  const repo = b.repo.toLowerCase()
  return mod.runtimes.some((id) => view.runtimes.find((r) => r.id === id)?.repos.some((x) => x.toLowerCase() === repo))
}

/** The catalogs as cards; for a build, only the mods that work with it, unless Show all. */
function Catalog({ view, ask, build, vice }: { view: CatalogView | null; ask(refresh: boolean): void; build: ViceModsBuild | null; vice: ViceMods }) {
  const t = useT()
  const [all, setAll] = useState(false)
  const status = view?.status ?? "loading"
  if (!view || status === "loading") return <CatalogSkeleton />
  if (status === "offline")
    return (
      <div className="flex flex-1 flex-col items-center justify-center">
        <Centred art={<CloudOff className="mb-4 size-8 text-fg-4" aria-hidden />} title={t("library.mods.offline.title")} body={t("library.mods.offline.body")} alert>
          <Button className="mt-6" size="sm" onClick={() => ask(true)}>
            <RefreshCw /> {t("common.retry")}
          </Button>
        </Centred>
      </div>
    )
  if (status === "newer")
    return (
      <div className="flex flex-1 flex-col items-center justify-center">
        <Centred title={t("library.mods.newer.title")} body={t("library.mods.newer.body")} />
      </div>
    )
  if (view.mods.length === 0)
    return (
      <div className="flex flex-1 flex-col items-center justify-center">
        <Empty view={view} />
      </div>
    )
  const mods = build && !all ? view.mods.filter((m) => worksWith(m, view, build)) : view.mods
  return (
    <>
      {view.failed && view.generated && <Stale generated={view.generated} />}
      {build && (
        <label className="mb-4 flex w-fit cursor-pointer items-center gap-3 text-secondary text-fg-2">
          <Switch checked={all} onCheckedChange={setAll} />
          {t("library.mods.vice.showAll")}
        </label>
      )}
      {mods.length === 0 ? (
        <p className="text-secondary text-fg-3">{t("library.mods.vice.noneFor", { build: build?.name ?? "" })}</p>
      ) : (
        <ul className={GRID}>
          {mods.map((mod) => (
            <ModCard key={mod.id} mod={mod} view={view} build={build} vice={vice} />
          ))}
        </ul>
      )}
      <div className="mt-8 flex justify-center">
        <ContributeLink url={view.contribute} />
      </div>
    </>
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

/**
 * One mod. Every card has the same frame: a 2:1 picture (or the initial), name and version, the
 * authors, two lines of summary, one status line, the builds that load it, and one button. A Vice
 * Mods VI mod: Install (into the build's preset when it has one), or Manage once installed;
 * clicking the card opens its page on vicemods6.com. Other catalogs' mods: Open page.
 */
function ModCard({ mod, view, build, vice }: { mod: CatalogMod; view: CatalogView; build: ViceModsBuild | null; vice: ViceMods }) {
  const t = useT()
  const locale = useLocale()
  const kindLabel = useKindLabel()
  const installedRepos = useInstalledRepos()
  const [iconFailed, setIconFailed] = useState(false)
  const [coverFailed, setCoverFailed] = useState(false)
  const [before, setBefore] = useState(false)
  const own = mod.translations[locale]
  const name = own?.name || mod.name
  const summary = own?.summary || mod.summary
  const runtimes = mod.runtimes.map((id) => view.runtimes.find((r) => r.id === id)).filter((r): r is CatalogRuntime => !!r)
  const needs = mod.requires.map((id) => view.mods.find((m) => m.id === id)?.name ?? id.split("/").pop() ?? id)
  const ref = mod.vicemods
  const installed = ref ? mod.installed || !!build?.library.includes(ref) || !!vice.view?.builds.some((b) => b.library.includes(ref)) : mod.installed
  const step: ViceModsStep = build?.loader ? build.step : (vice.view?.state ?? "missing")
  const page = ref ? mod.source : null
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
  const install = () => {
    if (!ref) return
    // Ready (or an older app that says nothing): the app's own install dialog, which asks first.
    if (step === "ready" || step === "unknown")
      void sendLink({ kind: "install", mod_ref: ref, version: mod.version || null, profile: build?.supports.includes("install?profile") ? build.preset : null })
    else setBefore(true)
  }
  const stop = (e: React.SyntheticEvent) => e.stopPropagation()

  return (
    <li
      onClick={page ? () => openLink(page) : undefined}
      className={cn("flex flex-col overflow-hidden rounded-lg border border-line bg-fill-1 p-4", page && "cursor-pointer transition-colors hover:border-line-2")}
    >
      {/* The picture frame: the catalog's thumbnail filling it, or a plain panel with the initial. */}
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
            <h3 className="min-w-0 truncate text-body font-semibold text-fg">
              {page ? (
                <button type="button" className="cursor-pointer truncate text-start outline-none focus-visible:underline" aria-label={t("library.mods.card.pageLabel", { name })} onClick={(e) => (stop(e), openLink(page))}>
                  {name}
                </button>
              ) : (
                name
              )}
            </h3>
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
        {installed && (
          <span className="flex items-center gap-1 text-ok">
            <Check className="size-3.5" aria-hidden /> {t(ref ? "library.mods.card.installedVice" : "library.mods.card.installed")}
          </span>
        )}
        {installed && needs.length > 0 && <span aria-hidden> · </span>}
        {needs.length > 0 && <span className="truncate">{t("library.mods.card.needs", { mods: formatList(needs) })}</span>}
      </p>

      {/* The feed does not say which builds load a mod. */}
      {mod.catalog !== "feed" && (
        <div className="mt-4">
          <p className="text-caption text-fg-3">{t("library.mods.card.worksWith")}</p>
          <ul className="mt-2 flex flex-wrap gap-2 text-caption">
            {runtimes.length === 0 ? (
              <li className="rounded-sm border border-line px-2 py-0.5 text-fg-4">{t("library.mods.card.noBuild")}</li>
            ) : (
              runtimes.map((r) => <RuntimeChip key={r.id} runtime={r} yours={hasRuntime(r, installedRepos)} />)
            )}
          </ul>
        </div>
      )}

      <div className="mt-auto flex items-center justify-between gap-3 pt-4">
        <p className="min-w-0 text-caption text-fg-3">{meta.map((part, i) => <span key={i}>{i > 0 && " · "}{part}</span>)}</p>
        {ref && vice.view?.available ? (
          installed ? (
            <Button size="sm" variant="ghost" className="-me-2 shrink-0" aria-label={t("library.mods.card.manageLabel", { name })} onClick={(e) => (stop(e), void sendLink({ kind: "mod", mod_ref: ref }))}>
              {t("library.mods.card.manage")}
            </Button>
          ) : (
            <Button size="sm" className="shrink-0" aria-label={t("library.mods.card.installLabel", { name })} onClick={(e) => (stop(e), install())}>
              {t("library.mods.card.install")}
            </Button>
          )
        ) : (
          !ref &&
          mod.source && (
            <Button size="sm" variant="ghost" className="-me-2 shrink-0" aria-label={t("library.mods.card.openLabel", { name })} onClick={() => openLink(mod.source!)}>
              {t("library.mods.card.open")} <ArrowUpRight />
            </Button>
          )
        )}
      </div>
      {before && ref && (
        <div onClick={stop}>
          <BeforeInstall name={name} modRef={ref} version={mod.version || null} build={build} onClose={() => setBefore(false)} />
        </div>
      )}
    </li>
  )
}

/**
 * Install pressed before Vice Mods VI is ready: the one step that is missing, with its button.
 * The panel watches the app; once the build is ready its button becomes Install {mod}.
 */
function BeforeInstall({ name, modRef, version, build, onClose }: { name: string; modRef: string; version: string | null; build: ViceModsBuild | null; onClose(): void }) {
  const t = useT()
  const vice = useViceMods(true)
  const now = vice.view?.builds.find((b) => b.repo === build?.repo) ?? null
  const step: ViceModsStep = now?.loader ? now.step : (vice.view?.state ?? "missing")
  const ready = step === "ready" || step === "unknown"
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={t("library.mods.card.beforeTitle", { name })}
      description={ready ? t("library.mods.card.beforeReady") : stepLine(t, step, now?.name ?? build?.name ?? null, vice.view)}
      footer={
        <>
          {ready ? (
            <Button
              variant="primary"
              onClick={() => {
                onClose()
                void sendLink({ kind: "install", mod_ref: modRef, version, profile: now?.supports.includes("install?profile") ? now.preset : null })
              }}
            >
              {t("library.mods.card.installNamed", { name })}
            </Button>
          ) : (
            <StepButton step={step} vice={vice} size="md" />
          )}
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
        </>
      }
    />
  )
}
