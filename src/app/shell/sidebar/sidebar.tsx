// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { PanelLeftClose, PanelLeftOpen } from "lucide-react"
import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { refreshProjects } from "@/api/library"
import { Button } from "@/components/ui/button"
import { Tooltip } from "@/components/ui/tooltip"
import { LauncherUpdate } from "@/features/shared/launcher-update"
import { useT } from "@/i18n"
import { withSpec } from "@/lib/compat"
import { useShallow } from "zustand/react/shallow"
import { cn } from "@/lib/utils"
import { CUSTOM_BUILD } from "@/features/library/custom-build"
import { SettingsNav } from "@/features/settings/sections"
import { run } from "@/state/refresh"
import { useJob } from "@/state/snapshot"
import { useStore } from "@/state/store"
import { BulkCard, PickBar, UpdateAll } from "@/app/shell/bulk"
import { JobCard } from "@/app/shell/job-card"
import { sidebarGroups } from "./sidebar-groups"
import { SidebarSkeleton } from "./skeleton"
import { AddCustomBuild } from "./add-build"
import { Row } from "./row"
import { Section } from "./section"

const ROW = "[data-row]"

/** The black library panel: the VIPortLive mark, search, the project list, and the jobs. */
export function Sidebar() {
  const t = useT()
  // The parts the list shows, each kept as the same object while it does not change: no new drawing per snapshot.
  const snap = useStore(
    useShallow((state) =>
      state.snap
        ? { list: state.snap.list, custom: state.snap.custom, settings: state.snap.settings, system: state.snap.system, selected: state.snap.selected, site: state.snap.brand.site }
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
  const setCollapsed = useStore((s) => s.setCollapsed)
  const listRef = useRef<HTMLDivElement>(null)
  // The list's edges fade only where there is more to scroll to, and the fade grows with it: the
  // first row is sharp at the top, and the last one fades under the fold button until it is reached.
  const updateFade = useCallback(() => {
    const list = listRef.current
    if (!list) return
    const below = list.scrollHeight - list.clientHeight - list.scrollTop
    list.style.setProperty("--fade-top", `${Math.min(Math.max(list.scrollTop, 0), 24)}px`)
    list.style.setProperty("--fade-bottom", `${Math.min(Math.max(below, 0), 32)}px`)
  }, [])
  useEffect(updateFade)
  useEffect(() => {
    const list = listRef.current
    if (!list) return
    const observer = new ResizeObserver(updateFade)
    observer.observe(list)
    // Folding animates the group headers' height: measure again once it ends.
    list.addEventListener("transitionend", updateFade)
    return () => {
      observer.disconnect()
      list.removeEventListener("transitionend", updateFade)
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
  const onListKey = (event: React.KeyboardEvent) => {
    const all = rows()
    const i = all.indexOf(document.activeElement as HTMLElement)
    if (i < 0) return
    let next: number
    if (event.key === "ArrowDown") next = Math.min(i + 1, all.length - 1)
    else if (event.key === "ArrowUp") next = Math.max(i - 1, 0)
    else if (event.key === "Home") next = 0
    else if (event.key === "End") next = all.length - 1
    else return
    event.preventDefault()
    all[next]?.focus()
  }

  return (
    // Folded or open, the logo, the icons and the fold button stay where they are: everything starts
    // at the same edge, and the inside keeps the open width, so the sidebar slides over it instead of
    // squeezing it. --rail is the folded width, --edge where the icons start.
    <aside
      className={cn(
        // Frosted glass: half see-through, the window's backdrop blurred below (16 px, under the
        // 20 px where blur gets costly). The bar above holds the logo and the macOS traffic lights.
        "relative h-full shrink-0 overflow-hidden border-e border-line bg-page/55 backdrop-blur-lg transition-[width] duration-[250ms] ease-out motion-reduce:transition-none [--edge:calc(var(--rail)/2-16px)] [--rail:64px]",
        folded ? "w-(--rail)" : "w-[clamp(232px,22vw,272px)]",
      )}
    >
      <div
        dir={folded ? "ltr" : undefined}
        className="absolute inset-y-0 left-0 flex w-[clamp(232px,22vw,272px)] flex-col"
      >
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
            <Button size="sm" className="mt-2" onClick={() => void run(refreshProjects())}>{t("common.retry")}</Button>
          </div>
        )}
        {snap && !collapsed && <UpdateAll />}
        {snap &&
          sections.map((section, i) => (
            <Section key={section.id} title={t(`shell.list.sections.${section.id}`)} collapsed={collapsed} first={i === 0}>
              {section.rows.map((project) => (
                <li key={project.repo}>
                  <Row
                    project={project}
                    selected={snap.selected === project.repo}
                    job={project.build_job ?? (job?.repo === project.repo ? job : null)}
                    system={system}
                    site={snap.site}
                    collapsed={collapsed}
                    tabbable={project.repo === active}
                    onFocus={onRowFocus}
                  />
                </li>
              ))}
              {/* Developer mode: the developer's own build goes below Dev, added from a package folder. */}
              {section.id === "builds" && snap.settings.developer.on && !section.rows.some((p) => p.repo === CUSTOM_BUILD) && (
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
          "absolute inset-x-0 top-0 bottom-0 transition-opacity duration-200 ease-out motion-reduce:transition-none",
          settingsPage ? "opacity-100 delay-75" : "pointer-events-none opacity-0",
        )}
      >
        <SettingsNav />
      </div>
      </div>
    </aside>
  )
}
