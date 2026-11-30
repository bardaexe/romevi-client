import { BadgeCheck, CheckCircle2, LayoutGrid, Plus, Search, Settings2, SlidersHorizontal } from "lucide-react"
import { motion } from "motion/react"
import { memo, useCallback, useEffect, useId, useMemo, useRef, useState } from "react"
import { Popover } from "radix-ui"
import { ProjectAvatar } from "@/components/art/project-avatar"
import { Button } from "@/components/ui/button"
import { ContextMenuOn, MenuItem, MenuSeparator } from "@/components/ui/menu"
import { Segmented } from "@/components/ui/segmented"
import { Select } from "@/components/ui/select"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { Tooltip } from "@/components/ui/tooltip"
import { useT } from "@/i18n"
import { assess, mainGpu, SORTS, sortLabel, withSpec } from "@/lib/compat"
import { openUrl, platformName } from "@/lib/api"
import { fps, gpuText, shortStage } from "@/lib/format"
import { type JobState, run, useAlias, useJob, useStore } from "@/lib/store"
import { useShallow } from "zustand/react/shallow"
import type { Project, Snapshot, SystemInfo } from "@/lib/types"
import { cn } from "@/lib/utils"
import { ProjectMenuItems } from "@/features/library/project-menu"
import { Brand } from "./brand"
import { LauncherUpdate } from "@/features/shared/launcher-update"
import { BulkCard, PickBar, SelectionMenuItems, UpdateAll } from "./bulk"
import { pickable } from "./bulk-targets"
import { JobCard } from "./job-card"
import { sidebarGroups } from "./sidebar-groups"
import { Bone, SidebarSkeleton } from "./skeleton"

const ROW = "[data-row]"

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
  // macOS draws its traffic lights over the sidebar's top left (tauri.macos.conf.json): they get the top strip, the brand sits below.
  const mac = (useStore((s) => s.snap?.brand.platform) ?? platformName()) === "macos"
  const view = useStore((s) => s.view)
  const setView = useStore((s) => s.setView)
  const search = useStore((s) => s.search)
  const setSearch = useStore((s) => s.setSearch)
  const open = useStore((s) => s.open)
  const screenshot = useStore((s) => s.screenshot)
  const listRef = useRef<HTMLDivElement>(null)
  const searchRef = useRef<HTMLInputElement>(null)
  // The row that takes Tab into the list (roving tabindex): the last one focused, else the selection.
  const [cursor, setCursor] = useState<string | null>(null)

  const query = screenshot ? "" : search.trim().toLowerCase()
  const filter = snap?.settings.gpu_filter ?? 0
  const loading = !snap || snap.list.status === "loading"
  const sections = useMemo(() => (snap ? sidebarGroups(snap, query, filter) : []), [snap?.list, snap?.custom, snap?.settings, query, filter])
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
    else if (e.key === "ArrowUp") {
      if (i === 0) {
        e.preventDefault()
        searchRef.current?.focus()
        return
      }
      next = i - 1
    } else if (e.key === "Home") next = 0
    else if (e.key === "End") next = all.length - 1
    else return
    e.preventDefault()
    all[next]?.focus()
  }
  const onSearchKey = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "ArrowDown") {
      const target = listRef.current?.querySelector<HTMLElement>(`${ROW}[tabindex="0"]`) ?? rows()[0]
      if (target) {
        e.preventDefault()
        target.focus()
      }
    } else if (e.key === "Escape" && search) {
      e.preventDefault()
      e.stopPropagation()
      setSearch("")
    }
  }

  return (
    <aside className="flex w-[264px] shrink-0 flex-col border-r border-line bg-sidebar">
      <div data-tauri-drag-region="deep" className={cn("drag flex shrink-0 items-center px-4", mac ? "h-[78px] items-end pb-3" : "h-12")}>
        <Brand />
      </div>
      <nav className="space-y-1 px-2 pt-1" aria-label={t("shell.nav.label")}>
        <NavItem icon={<LayoutGrid />} label={t("shell.nav.library")} active={view === "library"} onClick={() => setView("library")} />
        <NavItem icon={<Settings2 />} label={t("shell.nav.settings")} active={view === "settings"} onClick={() => setView("settings")} />
      </nav>
      <div className="flex items-center gap-1.5 px-2 pt-4">
        <label className="relative block min-w-0 flex-1">
          <Search className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-fg-3" />
          <input
            ref={searchRef}
            value={screenshot ? "" : search}
            onChange={(e) => setSearch(e.target.value)}
            onKeyDown={onSearchKey}
            placeholder={t("shell.search")}
            aria-label={t("shell.search")}
            aria-controls="sidebar-projects"
            spellCheck={false}
            className="h-8 w-full rounded-md border border-line bg-fill-1 pr-3 pl-9 text-secondary text-fg placeholder:text-fg-3 transition-colors hover:border-line-2 focus-visible:border-accent/60 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/25"
          />
        </label>
        {snap ? <FilterMenu settings={snap.settings} system={snap.system} /> : <Bone className="size-8 shrink-0 rounded-md" />}
      </div>
      <div
        ref={listRef}
        id="sidebar-projects"
        aria-label={t("shell.list.label")}
        aria-busy={loading || undefined}
        onKeyDown={onListKey}
        className="min-h-0 flex-1 overflow-y-auto px-2 pb-4"
      >
        {loading && <SidebarSkeleton />}
        {snap?.list.status === "error" && (
          <div className="mt-4 rounded-lg border border-line bg-fill-1 p-3">
            <p className="text-secondary text-fg-2">{screenshot ? t("shell.list.loadFailed") : snap.list.error}</p>
            <Button size="sm" className="mt-2" onClick={() => void run({ type: "refresh_projects" })}>{t("common.retry")}</Button>
          </div>
        )}
        {snap && !query && <UpdateAll />}
        {snap &&
          sections.map((s) => (
            <Section key={s.id} title={t(`shell.list.sections.${s.id}`)}>
              {s.rows.map((p) => (
                <li key={p.repo}>
                  <Row
                    project={p}
                    selected={snap.selected === p.repo}
                    job={p.build_job ?? (job?.repo === p.repo ? job : null)}
                    system={system}
                    site={snap.site}
                    tabbable={p.repo === active}
                    onFocus={onRowFocus}
                  />
                </li>
              ))}
            </Section>
          ))}
        {snap?.list.status === "ready" && order.length === 0 && (
          <div className="px-2 pt-6">
            <p className="text-secondary text-fg-2">{query ? t("shell.list.noMatch", { query: search.trim() }) : t("shell.list.noneForCard")}</p>
            {query ? (
              <Button variant="ghost" size="sm" className="mt-2 -ml-3" onClick={() => setSearch("")}>{t("shell.list.clearSearch")}</Button>
            ) : filter !== 0 ? (
              <Button variant="ghost" size="sm" className="mt-2 -ml-3" onClick={() => void run({ type: "set_gpu_filter", value: 0 })}>{t("shell.list.showAllCards")}</Button>
            ) : null}
          </div>
        )}
      </div>
      <div className="space-y-2 border-t border-line px-2 py-3">
        <LauncherUpdate />
        <PickBar />
        <BulkCard />
        <JobCard />
        {!screenshot && (
          <Button variant="ghost" size="sm" className="w-full justify-start gap-3 px-2" onClick={() => open({ kind: "import" })}>
            <Plus className="size-4!" /> {t("shell.list.import")}
          </Button>
        )}
      </div>
    </aside>
  )
}

/** Filter, sort and the list's options, in one menu. Every choice is kept in the launcher's settings. */
const FilterMenu = memo(function FilterMenu({ settings, system }: { settings: Snapshot["settings"]; system: Snapshot["system"] }) {
  const t = useT()
  const s = settings
  const [open, setOpen] = useState(false)
  const [advanced, setAdvanced] = useState(false)
  const changed = [s.gpu_filter !== 0, s.show_nuked, s.list_sort !== 0, s.list_tier !== 0, s.spec_ram_gb != null || s.spec_vram_gb != null].filter(Boolean).length
  const setList = (next: { show_nuked?: boolean; sort?: number; tier?: number }) =>
    void run({
      type: "set_list_options",
      show_nuked: next.show_nuked ?? s.show_nuked,
      sort: next.sort ?? s.list_sort,
      tier: next.tier ?? s.list_tier,
    })
  const tiers = [
    { value: "0", label: t("shell.filter.tiers.all") },
    { value: "1", label: t("shell.filter.tiers.tracked") },
    { value: "2", label: t("shell.filter.tiers.watchlist") },
  ] as const
  const cards = [
    { value: "0", label: t("shell.filter.allCards") },
    { value: "1", label: "NVIDIA" },
    { value: "2", label: "AMD" },
  ] as const
  return (
    <Popover.Root open={open} onOpenChange={setOpen}>
      <Popover.Trigger asChild>
        <button
          type="button"
          aria-label={changed ? t("shell.filter.buttonOn", { count: changed }) : t("shell.filter.button")}
          title={t("shell.filter.button")}
          className={cn(
            "relative grid size-8 shrink-0 cursor-pointer place-items-center rounded-md border border-line bg-fill-1 text-fg-2 transition-colors hover:border-line-2 hover:bg-fill-2 hover:text-fg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/25",
            open && "border-line-2 bg-fill-3 text-fg",
          )}
        >
          <SlidersHorizontal className="size-4" />
          {changed > 0 && (
            <span className="absolute -top-1 -right-1 grid h-4 min-w-4 place-items-center rounded-full bg-accent px-1 text-[10px] leading-none font-semibold text-white">
              {changed}
            </span>
          )}
        </button>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content
          align="start"
          sideOffset={6}
          collisionPadding={12}
          className="z-50 max-h-[min(640px,80vh)] w-[248px] space-y-4 overflow-y-auto rounded-xl border border-line-2 bg-raised p-3.5 text-body text-fg shadow-[0_12px_36px_rgb(0_0_0/0.5)] outline-none"
        >
          <label className="flex items-center justify-between gap-3">
            <span>{t("shell.filter.showTakenDown")}</span>
            <Switch checked={s.show_nuked} onCheckedChange={(v) => setList({ show_nuked: v })} aria-label={t("shell.filter.showTakenDown")} />
          </label>
          <div className="space-y-1.5">
            <span className="text-caption font-semibold text-fg-2">{t("shell.filter.sort")}</span>
            <Select
              label={t("shell.filter.sort")}
              value={String(s.list_sort)}
              options={SORTS.map((id, i) => ({ value: String(i), label: sortLabel(id) }))}
              onChange={(v) => setList({ sort: Number(v) })}
              className="w-full"
            />
          </div>
          <div className="space-y-1.5">
            <span className="text-caption font-semibold text-fg-2">{t("shell.filter.tier")}</span>
            <Segmented
              label={t("shell.filter.tier")}
              size="sm"
              className="flex w-full"
              value={String(s.list_tier) as "0" | "1" | "2"}
              options={tiers}
              onChange={(v) => setList({ tier: Number(v) })}
            />
          </div>
          <div className="space-y-1.5">
            <span className="text-caption font-semibold text-fg-2">{t("shell.filter.cards")}</span>
            <Segmented
              label={t("shell.filter.cards")}
              size="sm"
              className="flex w-full"
              value={String(s.gpu_filter) as "0" | "1" | "2"}
              options={cards}
              onChange={(v) => void run({ type: "set_gpu_filter", value: Number(v) })}
            />
          </div>
          <div className="space-y-2 border-t border-line pt-3">
            <button
              type="button"
              aria-expanded={advanced}
              onClick={() => setAdvanced(!advanced)}
              className="flex w-full items-center justify-between text-caption font-semibold text-fg-2 hover:text-fg"
            >
              {t("shell.filter.advanced")}
              <span aria-hidden>{advanced ? "−" : "+"}</span>
            </button>
            {advanced && <SpecFields settings={settings} system={system} />}
          </div>
          {changed > 0 && (
            <Button
              variant="ghost"
              size="sm"
              className="w-full"
              onClick={() => {
                void run({ type: "set_list_options", show_nuked: false, sort: 0, tier: 0 })
                void run({ type: "set_gpu_filter", value: 0 })
                void run({ type: "set_spec", ram_gb: null, vram_gb: null })
              }}
            >
              {t("shell.filter.reset")}
            </Button>
          )}
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  )
})

/** The player's RAM and video memory, for judging builds by hand. Empty: what the launcher found. */
function SpecFields({ settings, system }: { settings: Snapshot["settings"]; system: Snapshot["system"] }) {
  const t = useT()
  const s = settings
  const ram = system?.ram_gb ?? null
  const vram = mainGpu(system)?.vram_gb ?? null
  const save = (ram_gb: number | null, vram_gb: number | null) => void run({ type: "set_spec", ram_gb, vram_gb })
  return (
    <div className="space-y-2">
      <p className="text-caption text-fg-3">{t("shell.filter.specHint")}</p>
      <SpecInput label={t("shell.filter.ram")} value={s.spec_ram_gb} detected={ram} onCommit={(v) => save(v, s.spec_vram_gb)} />
      <SpecInput label={t("shell.filter.vram")} value={s.spec_vram_gb} detected={vram} onCommit={(v) => save(s.spec_ram_gb, v)} />
    </div>
  )
}

function SpecInput({
  label,
  value,
  detected,
  onCommit,
}: {
  label: string
  value: number | null
  detected: number | null
  onCommit(value: number | null): void
}) {
  const t = useT()
  const [text, setText] = useState(value == null ? "" : String(value))
  useEffect(() => setText(value == null ? "" : String(value)), [value])
  const commit = () => {
    const n = Number(text.replace(",", "."))
    onCommit(text.trim() !== "" && n > 0 ? n : null)
  }
  return (
    <label className="flex items-center justify-between gap-3">
      <span>{label}</span>
      <input
        inputMode="decimal"
        value={text}
        placeholder={detected != null ? String(detected) : t("common.unknown")}
        onChange={(e) => setText(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => {
          if (e.key === "Enter") commit()
        }}
        aria-label={label}
        className="h-8 w-24 rounded-md border border-line bg-fill-1 px-2 text-right text-secondary text-fg placeholder:text-fg-3 focus-visible:border-accent/60 focus-visible:outline-none"
      />
    </label>
  )
}

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  const id = useId()
  return (
    <section aria-labelledby={id} className="pt-6 first:pt-4">
      <h2 id={id} className="px-2 pb-1 text-caption font-semibold tracking-[0.01em] text-fg-2">
        {title}
      </h2>
      <ul role="list">{children}</ul>
    </section>
  )
}

function NavItem({ icon, label, active, onClick }: { icon: React.ReactNode; label: string; active: boolean; onClick(): void }) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-current={active ? "page" : undefined}
      className={cn(
        "flex h-8 w-full cursor-pointer items-center gap-3 rounded-md px-2 text-body font-medium transition-colors duration-150 [&_svg]:size-4",
        active ? "bg-fill-3 text-fg [&_svg]:text-accent-fg" : "text-fg-2 hover:bg-fill-2 hover:text-fg active:bg-fill-3 [&_svg]:text-fg-3",
      )}
    >
      {icon}
      {label}
    </button>
  )
}

type RowProps = {
  project: Project
  selected: boolean
  job: Pick<JobState, "running" | "stage" | "stage_kind"> | null
  /** The PC, with the player's own RAM and video memory (withSpec). */
  system: SystemInfo | null
  site: string
  tabbable: boolean
  onFocus(repo: string): void
}

/** Drawn again only when its own project, job or selection changes (memo), not for every snapshot. */
const Row = memo(function Row({ project: p, selected, job, system, site, tabbable, onFocus }: RowProps) {
  const t = useT()
  const alias = useAlias()(p)
  const setView = useStore((s) => s.setView)
  const picked = useStore((s) => s.picked.includes(p.repo))
  // Right click on one of several picked rows: the menu is the selection's.
  const ofSelection = useStore((s) => picked && s.picked.length > 1)
  const togglePick = useStore((s) => s.togglePick)
  const working = !!job?.running
  let line: React.ReactNode
  let tone = "text-fg-3"
  if (working) {
    line = <><Spinner className="size-3 text-accent-fg" /> {shortStage(job.stage_kind, job.stage)}</>
    tone = "text-accent-fg"
  } else if (p.listing.nuked) {
    line = t(p.installed ? "shell.row.keptCopy" : "shell.row.takenDown")
    tone = "text-warn"
  } else if (p.update) {
    line = t("shell.row.update")
    tone = "text-warn"
  } else if (p.kind === "zip") {
    line = t("shell.row.imported")
  } else if (p.custom) {
    line = p.installed ? t("shell.row.installedByLink") : t("shell.row.byLink")
  } else {
    const f = fps(p)
    // Where a build doesn't fit the PC, its warning takes the place of the cards it runs on.
    const verdict = assess(p, system)
    if (verdict.level === "concern") tone = "text-warn"
    const detail = verdict.warning ?? (p.gpu.length ? gpuText(p.gpu) : null)
    line = [f != null ? `${f} fps` : null, detail].filter(Boolean).join(" · ") || t("shell.row.notMeasured")
  }
  const row = (
    <button
      type="button"
      data-row
      tabIndex={tabbable ? 0 : -1}
      onFocus={() => onFocus(p.repo)}
      aria-current={selected ? "true" : undefined}
      aria-description={picked ? t("shell.bulk.picked", { count: 1 }) : undefined}
      onClick={(e) => {
        // Ctrl (or Cmd) + click picks projects for a bulk action.
        if ((e.ctrlKey || e.metaKey) && pickable(p)) {
          togglePick(p.repo)
          return
        }
        // A taken-down project has nothing to install: its page on VIPortLive explains it. An installed copy still plays.
        if (p.listing.nuked && !p.installed) {
          void openUrl(p.listing.id ? `${site}/projects/${p.listing.id}` : site)
          return
        }
        setView("library")
        void run({ type: "select", repo: p.repo })
      }}
      className="group relative flex h-[52px] w-full cursor-pointer items-center gap-3 rounded-md px-2 text-left focus-visible:outline-offset-0"
    >
      {selected && (
        <motion.span layoutId="sidebar-pick" className="absolute inset-0 rounded-md bg-fill-3" transition={{ type: "spring", duration: 0.28, bounce: 0.1 }} />
      )}
      <span className="absolute inset-0 rounded-md transition-colors duration-150 group-hover:bg-fill-1 group-active:bg-fill-2" />
      <span className="relative shrink-0">
        <ProjectAvatar project={p} owner={alias.owner} size={32} />
        {picked && <CheckCircle2 aria-hidden className="absolute -right-1 -bottom-1 size-4 rounded-full bg-accent text-white" />}
      </span>
      <span className="relative min-w-0 flex-1">
        <span className="flex items-center gap-1">
          <Name text={alias.name} className={selected ? "text-fg" : "text-fg/90"} />
          {p.verified && <BadgeCheck aria-label={t("shell.row.verified")} className="size-3.5 shrink-0 text-fg-3" />}
          {p.activity?.pending && !working && <span className="ml-1 size-1.5 shrink-0 rounded-full bg-fg-2" aria-label={p.activity.pending} />}
        </span>
        <span className={cn("flex items-center gap-1 truncate text-caption", tone)}>{line}</span>
      </span>
      {p.personal_fps != null && (
        <span className="relative shrink-0 rounded-md bg-fill-2 px-1.5 py-0.5 text-caption tabular-nums text-fg-2" title={t("library.hero.personalFps")}>
          {p.personal_fps.toFixed(1)} fps
        </span>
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
  return <ContextMenuOn items={items}>{row}</ContextMenuOn>
})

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
