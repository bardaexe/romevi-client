// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { AlertTriangle, BadgeCheck, CheckCircle2 } from "lucide-react"
import { memo, useEffect, useState } from "react"
import { selectProject } from "@/api/library"
import { openLink } from "@/api/links"
import { ProjectAvatar } from "@/components/art/project-avatar"
import { ContextMenuOn, MenuItem, MenuSeparator } from "@/components/ui/menu"
import { Spinner } from "@/components/ui/spinner"
import { Tooltip } from "@/components/ui/tooltip"
import { useT } from "@/i18n"
import { assess } from "@/lib/compat"
import { fps, gpuText, shortStage } from "@/lib/format"
import type { Project, SystemInfo } from "@/lib/types"
import { cn } from "@/lib/utils"
import { ProjectMenuItems } from "@/features/library/project-menu"
import { CUSTOM_BUILD } from "@/features/library/custom-build"
import { run } from "@/state/refresh"
import { type JobState, useAlias } from "@/state/snapshot"
import { useStore } from "@/state/store"
import { SelectionMenuItems } from "@/app/shell/bulk"
import { pickable } from "@/app/shell/bulk-targets"
import { problemLine } from "@/features/mods/vicemods"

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

export const Row = memo(function Row({ project: p, selected, job, system, site, collapsed, tabbable, onFocus }: RowProps) {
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
        // A taken-down project has nothing to install: the website says why. An installed copy still plays.
        if (p.listing.nuked && !p.installed) {
          openLink(site)
          return
        }
        setView("library")
        void run(selectProject(p.repo))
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
