import { AlertTriangle, BadgeCheck, CheckCircle2, PanelLeftClose, PanelLeftOpen, Plus } from "lucide-react"
import { memo, useCallback, useEffect, useId, useMemo, useRef, useState } from "react"
import { ProjectAvatar } from "@/components/art/project-avatar"
import { Button } from "@/components/ui/button"
import { ContextMenuOn, MenuItem, MenuSeparator } from "@/components/ui/menu"
import { Spinner } from "@/components/ui/spinner"
import { Tooltip } from "@/components/ui/tooltip"
import { LauncherUpdate } from "@/features/shared/launcher-update"
import { useT } from "@/i18n"
import { assess, withSpec } from "@/lib/compat"
import { openLink, platformName } from "@/lib/api"
import { fps, gpuText, shortStage } from "@/lib/format"
import { type JobState, run, useAlias, useJob, useStore } from "@/lib/store"
import { useShallow } from "zustand/react/shallow"
import type { Project, SystemInfo } from "@/lib/types"
import { cn } from "@/lib/utils"
import { ProjectMenuItems } from "@/features/library/project-menu"
import { CUSTOM_BUILD, chooseCustomBuild } from "@/features/library/custom-build"
import { SettingsNav } from "@/features/settings/sections"
import { Brand } from "./brand"
import { BulkCard, PickBar, SelectionMenuItems, UpdateAll } from "./bulk"
import { pickable } from "./bulk-targets"
import { JobCard } from "./job-card"
import { sidebarGroups } from "./sidebar-groups"
import { SidebarSkeleton } from "./skeleton"
import { problemLine } from "@/features/library/vicemods"

const ROW = "[data-row]"

/** The black library panel: the VIPortLive mark, search, the project list, and the jobs. */
export function Sidebar() {
  const t = useT()
  // The parts the list shows, each kept as the same object while it does not change: no new drawing per snapshot.
  const snap = useStore(
    useShallow((s) =>
      s.snap
        ? { list: s.snap.list, custom: s.snap.custom, settings: s.snap.settings, system: s.snap.system, selected: s.snap.selected, site: s.snap.brand.site }
        : null,
    ),
  )
  const job = useJob()
  const screenshot = useStore((s) => s.screenshot)
  const collapsed = useStore((s) => s.collapsed)
  // On Settings the same sidebar holds the settings sections instead of the projects, always
  // unfolded: from the rail it unfolds with the fold button's own animation, and folds back after.
  const settingsPage = useStore((s) => s.view === "settings")
  const folded = collapsed && !settingsPage
  // macOS draws its traffic lights over the sidebar's top left (about 20 to 73 px): folded, the
  // sidebar stays wide enough to hold them with the same room on either side.
  const mac = (useStore((s) => s.snap?.brand.platform) ?? platformName()) === "macos"
  const setCollapsed = useStore((s) => s.setCollapsed)
  const listRef = useRef<HTMLDivElement>(null)
  // The list's edges fade only where there is more to scroll to, and the fade grows with it: the
  // first row is sharp at the top, and the last one fades under the fold button until it is reached.
  const updateFade = useCallback(() => {
    const el = listRef.current
    if (!el) return
    const below = el.scrollHeight - el.clientHeight - el.scrollTop
    el.style.setProperty("--fade-top", `${Math.min(Math.max(el.scrollTop, 0), 24)}px`)
    el.style.setProperty("--fade-bottom", `${Math.min(Math.max(below, 0), 32)}px`)
  }, [])
  useEffect(updateFade)
  useEffect(() => {
    const el = listRef.current
    if (!el) return
    const ro = new ResizeObserver(updateFade)
    ro.observe(el)
    // Folding animates the group headers' height: measure again once it ends.
    el.addEventListener("transitionend", updateFade)
    return () => {
      ro.disconnect()
      el.removeEventListener("transitionend", updateFade)
    }
  }, [updateFade])
  // The row that takes Tab into the list (roving tabindex): the last one focused, else the selection.
  const [cursor, setCursor] = useState<string | null>(null)

  const loading = !snap || snap.list.status === "loading"
  const sections = useMemo(() => (snap ? sidebarGroups(snap) : []), [snap?.list])
  const order = sections.flatMap((s) => s.rows.map((p) => p.repo))
  const active = cursor && order.includes(cursor) ? cursor : snap?.selected && order.includes(snap.selected) ? snap.selected : order[0]
  // Worked out once for the whole list; unchanged parts of a snapshot keep their objects, so this holds between snapshots.
  const system = useMemo(() => (snap ? withSpec(snap.system, snap.settings) : null), [snap?.system, snap?.settings])
  const onRowFocus = useCallback((repo: string) => setCursor(repo), [])

  const rows = () => [...(listRef.current?.querySelectorAll<HTMLElement>(ROW) ?? [])]
  const onListKey = (e: React.KeyboardEvent) => {
    const all = rows()
    const i = all.indexOf(document.activeElement as HTMLElement)
    if (i < 0) return
    let next: number
    if (e.key === "ArrowDown") next = Math.min(i + 1, all.length - 1)
    else if (e.key === "ArrowUp") next = Math.max(i - 1, 0)
    else if (e.key === "Home") next = 0
    else if (e.key === "End") next = all.length - 1
    else return
    e.preventDefault()
    all[next]?.focus()
  }

  return (
    // Folded or open, the logo, the icons and the fold button stay where they are: everything starts
    // at the same edge, and the inside keeps the open width, so the sidebar slides over it instead of
    // squeezing it. --rail is the folded width, --edge where the icons start.
    <aside
      className={cn(
        "relative h-full shrink-0 overflow-hidden border-e border-line bg-page transition-[width] duration-[250ms] ease-out motion-reduce:transition-none [--edge:calc(var(--rail)/2-16px)]",
        mac ? "[--rail:92px]" : "[--rail:64px]",
        folded ? "w-(--rail)" : "w-[clamp(232px,22vw,272px)]",
      )}
    >
      <div
        dir={folded ? "ltr" : undefined}
        className="absolute inset-y-0 left-0 flex w-[clamp(232px,22vw,272px)] flex-col"
      >
      <div data-tauri-drag-region="deep" dir="ltr" className="drag flex h-[76px] shrink-0 items-end pl-(--edge)">
        {folded ? (
          <img src="/logo.png" alt="ROME VI" className="h-[26px] w-auto animate-[fade-in_200ms_ease-out] select-none" draggable={false} />
        ) : (
          <span className="animate-[fade-in_250ms_ease-out]">
            <Brand size="lg" />
          </span>
        )}
      </div>

      {/* The projects, faded out (and out of reach) while the settings sections show. */}
      <div
        inert={settingsPage}
        className={cn(
          "flex min-h-0 flex-1 flex-col transition-opacity duration-200 ease-out motion-reduce:transition-none",
          settingsPage && "pointer-events-none opacity-0",
        )}
      >
      <div
        ref={listRef}
        id="sidebar-projects"
        aria-label={t("shell.list.label")}
        aria-busy={loading || undefined}
        onKeyDown={onListKey}
        onScroll={updateFade}
        className={cn(
          "min-h-0 flex-1 overflow-x-hidden overflow-y-auto pb-[24px] transition-[padding] duration-[250ms] ease-out motion-reduce:transition-none [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
          "[mask-image:linear-gradient(to_bottom,transparent,#000_var(--fade-top,0px),#000_calc(100%-var(--fade-bottom,0px)),transparent)]",
          collapsed ? "pt-[4px]" : "pt-[8px]",
        )}
      >
        {loading && !collapsed && <div className="px-[20px]"><SidebarSkeleton /></div>}
        {snap?.list.status === "error" && !collapsed && (
          <div className="mx-[20px] mt-4 rounded-lg border border-line bg-fill-1 p-3">
            <p className="text-secondary text-fg-2">{screenshot ? t("shell.list.loadFailed") : snap.list.error}</p>
            <Button size="sm" className="mt-2" onClick={() => void run({ type: "refresh_projects" })}>{t("common.retry")}</Button>
          </div>
        )}
        {snap && !collapsed && <UpdateAll />}
        {snap &&
          sections.map((s, i) => (
            <Section key={s.id} title={t(`shell.list.sections.${s.id}`)} collapsed={collapsed} first={i === 0}>
              {s.rows.map((p) => (
                <li key={p.repo}>
                  <Row
                    project={p}
                    selected={snap.selected === p.repo}
                    job={p.build_job ?? (job?.repo === p.repo ? job : null)}
                    system={system}
                    site={snap.site}
                    collapsed={collapsed}
                    tabbable={p.repo === active}
                    onFocus={onRowFocus}
                  />
                </li>
              ))}
              {/* Developer mode: the developer's own build goes below Dev, added from a package folder. */}
              {s.id === "builds" && snap.settings.developer.on && !s.rows.some((p) => p.repo === CUSTOM_BUILD) && (
                <li>
                  <AddCustomBuild collapsed={collapsed} />
                </li>
              )}
            </Section>
          ))}
      </div>

      <div className="shrink-0 pt-[22px] pe-[14px] pb-[22px] ps-(--edge)">
        {!collapsed && (
          <div className="mb-[14px] space-y-2 empty:hidden">
            <LauncherUpdate />
            <PickBar />
            <BulkCard />
            <JobCard />
          </div>
        )}
        <div dir={collapsed ? "ltr" : undefined} className="flex items-center gap-3">
          <Tooltip label={collapsed ? t("shell.list.unfold") : t("shell.list.fold")} side="right">
            <button
              type="button"
              aria-label={collapsed ? t("shell.list.unfold") : t("shell.list.fold")}
              aria-expanded={!collapsed}
              onClick={() => setCollapsed(!collapsed)}
              // A 44 px tile like the rows', on the same centre line; the margins keep its 32 px place.
              className="-m-[6px] grid size-[44px] shrink-0 cursor-pointer place-items-center rounded-[14px] text-fg-2 transition-colors hover:bg-fill-1 hover:text-fg focus-visible:bg-fill-2 focus-visible:shadow-[inset_0_0_0_2px_var(--color-focus)] focus-visible:outline-none"
            >
              {collapsed ? <PanelLeftOpen className="size-[24px]" strokeWidth={1.5} /> : <PanelLeftClose className="size-[24px]" strokeWidth={1.5} />}
            </button>
          </Tooltip>
        </div>
      </div>
      </div>

      <div
        inert={!settingsPage}
        className={cn(
          "absolute inset-x-0 top-[76px] bottom-0 transition-opacity duration-200 ease-out motion-reduce:transition-none",
          settingsPage ? "opacity-100 delay-75" : "pointer-events-none opacity-0",
        )}
      >
        <SettingsNav />
      </div>
      </div>
    </aside>
  )
}

function Section({ title, collapsed, first, children }: { title: string; collapsed: boolean; first: boolean; children: React.ReactNode }) {
  const id = useId()
  // The group's head: its title open, a short centred line folded (none above the first group).
  // Its height slides with the fold, so the rows glide to their folded places instead of jumping.
  // Folded, the line has 16 px to the tiles on either side, twice the 8 px between two tiles.
  return (
    <section aria-labelledby={id}>
      <div
        className={cn(
          "relative overflow-hidden transition-[height] duration-[250ms] ease-out motion-reduce:transition-none",
          collapsed ? (first ? "h-0" : "h-[25px]") : first ? "h-[34px]" : "h-[40px]",
        )}
      >
        <h2
          id={id}
          className={cn(
            "absolute bottom-[6px] start-0 ps-(--edge) text-[11px] leading-[16px] font-semibold tracking-[0.12em] whitespace-nowrap text-fg-4 uppercase transition-opacity duration-200",
            collapsed && "opacity-0",
          )}
        >
          {title}
        </h2>
        {!first && (
          <div
            aria-hidden
            className={cn(
              "absolute top-[12px] left-[calc(var(--rail)/2-12px)] h-px w-6 bg-fill-3 transition-opacity duration-200",
              collapsed ? "opacity-100" : "opacity-0",
            )}
          />
        )}
      </div>
      <ul role="list">{children}</ul>
    </section>
  )
}

type RowProps = {
  project: Project
  selected: boolean
  job: Pick<JobState, "running" | "stage" | "stage_kind"> | null
  /** The PC, with the player's own RAM and video memory (withSpec). */
  system: SystemInfo | null
  site: string
  collapsed: boolean
  tabbable: boolean
  onFocus(repo: string): void
}

/** Drawn again only when its own project, job or selection changes (memo), not for every snapshot. */
/** A system's name as actiVIty writes it ("windows"), the way it's spelled. */
function systemName(os: string): string {
  return ({ windows: "Windows", macos: "macOS", linux: "Linux" } as Record<string, string>)[os] ?? os
}

const Row = memo(function Row({ project: p, selected, job, system, site, collapsed, tabbable, onFocus }: RowProps) {
  const t = useT()
  const alias = useAlias()(p)
  const setView = useStore((s) => s.setView)
  const picked = useStore((s) => s.picked.includes(p.repo))
  // Right click on one of several picked rows: the menu is the selection's.
  const ofSelection = useStore((s) => picked && s.picked.length > 1)
  const togglePick = useStore((s) => s.togglePick)
  const platform = useStore((s) => s.snap?.brand.platform)
  const working = !!job?.running
  let line: React.ReactNode
  let tone = "text-fg-3"
  let warning: string | null = null
  let badge: { label: string; tone: "warn" | "bad" } | null = null
  // The second line: what it is doing, or what it measured and how it fits this PC.
  if (working) {
    line = <><Spinner className="size-3 text-accent-fg" /> {shortStage(job.stage_kind, job.stage)}</>
    tone = "text-accent-fg"
  } else if (job?.stage_kind === "update_failed" || job?.stage_kind === "failed") {
    line = <><AlertTriangle className="size-3 shrink-0" /> {shortStage(job.stage_kind, job.stage)}</>
    tone = "text-bad"
  } else if (p.listing.nuked) {
    line = t(p.installed ? "shell.row.keptCopy" : "shell.row.takenDown")
    tone = "text-warn"
  } else if (p.repo === CUSTOM_BUILD) {
    line = t("shell.row.customBuild")
  } else if (p.kind === "zip") {
    line = t("shell.row.imported")
  } else if (p.custom) {
    line = p.installed ? t("shell.row.installedByLink") : t("shell.row.byLink")
  } else {
    const f = fps(p)
    // A build that may not suit this PC keeps a quiet line; the warning is an icon by the name.
    const verdict = assess(p, system)
    if (verdict.level === "concern") warning = verdict.warning ?? t("shell.row.mayNotRun")
    const parts = [f != null ? `${f} fps` : null, p.gpu.length ? gpuText(p.gpu) : null].filter(Boolean)
    line = parts.join(" · ") || t("shell.row.notMeasured")
    // Gone from GitHub, installed from a copy elsewhere.
    if (p.listing.mirror) line = [line, t("shell.row.mirror")].join(" · ")
    // Made for another system than this one, as actiVIty says: "For Windows".
    const os = p.listing.activity?.os
    if (os && os !== platform) line = [line, t("shell.row.otherSystem", { system: systemName(os) })].join(" · ")
  }
  // A build that plays with a Vice Mods VI preset says so instead: "Mods: Driving · 5".
  const failedJob = job?.stage_kind === "update_failed" || job?.stage_kind === "failed"
  if (!working && !failedJob && !p.listing.nuked && p.vicemods?.preset_name)
    line = t("library.mods.subtitle", { preset: p.vicemods.preset_name, count: p.vicemods.count })
  // A problem in Vice Mods VI (its game folder gone, its preset deleted): the same mark by the name.
  if (!warning && p.vicemods?.problem) warning = problemLine(t, p.vicemods.problem)
  // The outlined tag on the right, for what needs the player's eye.
  if (!working && p.listing.nuked) badge = { label: t("shell.row.badgeDown"), tone: "bad" }
  else if (!working && p.update) badge = { label: t("shell.row.badgeUpdate"), tone: "warn" }
  const button = (
    <button
      type="button"
      data-row
      dir={collapsed ? "ltr" : undefined}
      tabIndex={tabbable ? 0 : -1}
      onFocus={() => onFocus(p.repo)}
      aria-current={selected ? "true" : undefined}
      aria-label={collapsed ? alias.name : undefined}
      aria-description={picked ? t("shell.bulk.picked", { count: 1 }) : undefined}
      onClick={(e) => {
        // Ctrl (or Cmd) + click picks projects for a bulk action.
        if ((e.ctrlKey || e.metaKey) && pickable(p)) {
          togglePick(p.repo)
          return
        }
        // A taken-down project has nothing to install: its page on VIPortLive explains it. An installed copy still plays.
        if (p.listing.nuked && !p.installed) {
          openLink(p.listing.id ? `${site}/projects/${p.listing.id}` : site)
          return
        }
        setView("library")
        void run({ type: "select", repo: p.repo })
      }}
      className={cn(
        "group relative flex h-[52px] cursor-pointer items-center gap-[12px] pe-[20px] ps-(--edge) text-start outline-none",
        // Folded, the row is only as wide as the rail, so its tooltip opens beside the icon.
        collapsed ? "w-(--rail)" : "w-full",
      )}
    >
      <span
        className={cn(
          // Folded: a 44 px square on the rail's centre line, 6 px around the avatar, its corners
          // following the avatar's (7.7 + 6 px); the 8 px between two rows' tiles is the rail's gap.
          "absolute inset-y-[4px] transition-[width,background-color] duration-[250ms] ease-out motion-reduce:transition-none",
          "group-focus-visible:bg-fill-2 group-focus-visible:shadow-[inset_0_0_0_2px_var(--color-focus)]",
          collapsed ? "left-[calc(var(--edge)-6px)] w-[44px] rounded-[14px]" : "start-[calc(var(--edge)-6px)] w-[calc(100%-var(--edge)-4px)] rounded-lg",
          selected ? "bg-fill-2" : "group-hover:bg-fill-1",
        )}
      />
      <span className="relative flex">
        <ProjectAvatar project={p} owner={alias.owner} size={32} />
        {collapsed && working && <span className="absolute -top-[3px] -right-[3px] size-2.5 rounded-full bg-accent ring-2 ring-page" />}
        {picked && <CheckCircle2 aria-hidden className="absolute -right-1 -bottom-1 size-4 rounded-full bg-accent text-white" />}
      </span>
      {!collapsed && (
        <>
          <span className="relative min-w-0 flex-1 animate-[fade-in_250ms_ease-out]">
            <span className="flex items-center gap-1">
              <Name text={alias.name} className={selected ? "font-semibold text-fg" : "text-fg/85 group-hover:text-fg"} />
              {p.verified && <BadgeCheck aria-label={t("shell.row.verified")} className="size-3.5 shrink-0 text-accent-fg" />}
              {warning && (
                <Tooltip label={warning} side="right">
                  <AlertTriangle aria-label={warning} className="size-3.5 shrink-0 text-warn" />
                </Tooltip>
              )}
              {p.activity?.pending && !working && <span className="ms-1 size-1.5 shrink-0 rounded-full bg-fg-3" aria-label={p.activity.pending} />}
            </span>
            <span className={cn("mt-[3px] flex items-center gap-1 truncate text-[12px] leading-[16px] [unicode-bidi:plaintext]", tone)}>{line}</span>
          </span>
          {p.personal_fps != null && (
            <span className="relative shrink-0 rounded-md bg-fill-2 px-1.5 py-0.5 text-[11px] tabular-nums text-fg-2" title={t("library.hero.personalFps")}>
              {p.personal_fps.toFixed(1)} fps
            </span>
          )}
          {badge && (
            <span
              className={cn(
                "relative grid h-[18px] shrink-0 place-items-center rounded-[4px] border px-[6px] ps-[calc(6px+0.1em)] text-[9px] leading-none font-bold tracking-[0.1em]",
                badge.tone === "warn" && "border-warn/70 text-warn",
                badge.tone === "bad" && "border-bad/70 text-bad",
              )}
            >
              {badge.label}
            </span>
          )}
        </>
      )}
    </button>
  )
  // Right click: the project's menu, as under "..." on its page, plus Update.
  const items = ofSelection ? (
    <SelectionMenuItems />
  ) : (
    <>
      <ProjectMenuItems project={p} withUpdate />
      {pickable(p) && (
        <>
          <MenuSeparator />
          <MenuItem onSelect={() => togglePick(p.repo)}>
            <CheckCircle2 /> {t(picked ? "shell.bulk.unpick" : "shell.bulk.pick")}
          </MenuItem>
        </>
      )}
    </>
  )
  // Always the same tree, folded or not: a remount would load every avatar again. The menu's
  // trigger is a plain box around the tooltip's, so each gets an element of its own.
  return (
    <ContextMenuOn items={items}>
      <div>
        <Tooltip label={alias.name} side="right" disabled={!collapsed}>
          {button}
        </Tooltip>
      </div>
    </ContextMenuOn>
  )
})

/** Developer mode's placeholder below Dev: a row-shaped button that picks a package folder as the custom build. */
function AddCustomBuild({ collapsed }: { collapsed: boolean }) {
  const t = useT()
  const label = t("shell.list.addCustom")
  return (
    <Tooltip label={label} side="right" disabled={!collapsed}>
      <button
        type="button"
        data-row
        tabIndex={-1}
        dir={collapsed ? "ltr" : undefined}
        aria-label={collapsed ? label : undefined}
        onClick={() => void chooseCustomBuild(t("shell.list.pickCustom"))}
        className={cn(
          "group relative flex h-[52px] cursor-pointer items-center gap-[12px] pe-[20px] ps-(--edge) text-start outline-none",
          collapsed ? "w-(--rail)" : "w-full",
        )}
      >
        <span
          className={cn(
            "absolute inset-y-[4px] transition-[width,background-color] duration-[250ms] ease-out group-hover:bg-fill-1 motion-reduce:transition-none",
            "group-focus-visible:bg-fill-2 group-focus-visible:shadow-[inset_0_0_0_2px_var(--color-focus)]",
            collapsed ? "left-[calc(var(--edge)-6px)] w-[44px] rounded-[14px]" : "start-[calc(var(--edge)-6px)] w-[calc(100%-var(--edge)-4px)] rounded-lg",
          )}
        />
        {/* Dashed, where a build's avatar would be: a place to fill rather than a build. */}
        <span className="relative grid size-[32px] shrink-0 place-items-center rounded-[7.7px] border border-dashed border-line-2 text-fg-3 transition-colors group-hover:border-fg-3 group-hover:text-fg-2">
          <Plus className="size-4" />
        </span>
        {!collapsed && (
          <span className="relative min-w-0 flex-1 animate-[fade-in_250ms_ease-out]">
            <span className="block truncate text-body font-medium text-fg-2 group-hover:text-fg">{label}</span>
            <span className="mt-[3px] block truncate text-[12px] leading-[16px] text-fg-4">{t("shell.list.addCustomLine")}</span>
          </span>
        )}
      </button>
    </Tooltip>
  )
}

/** A project name that shows itself whole in a tooltip when the row cuts it short. */
function Name({ text, className }: { text: string; className?: string }) {
  const [el, setEl] = useState<HTMLSpanElement | null>(null)
  const [cut, setCut] = useState(false)
  useEffect(() => {
    if (!el) return
    const check = () => setCut(el.scrollWidth > el.clientWidth + 1)
    check()
    const ro = new ResizeObserver(check)
    ro.observe(el)
    return () => ro.disconnect()
  }, [el, text])
  const name = (
    <span ref={setEl} className={cn("truncate text-body font-medium", className)}>
      {text}
    </span>
  )
  return cut ? <Tooltip label={text} side="right">{name}</Tooltip> : name
}
