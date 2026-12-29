// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { ChevronDown, ChevronLeft } from "lucide-react"
import { type ReactNode, useState } from "react"
import { Group, Row } from "@/components/ui/group"
import { useT } from "@/i18n"
import { useStore } from "@/state/store"
import type { Project } from "@/lib/types"
import { cn, isChannel } from "@/lib/utils"
import { ControlsSettings } from "./controls-settings"
import { ConsoleRow, LaunchOptionRow, SkipIntroRow, useLaunchOptions } from "./launch-options"
import { ShadersSettings } from "./shaders-settings"
import { ButtonLayout } from "./button-layout"
import { ConfigureForPc } from "./configure-for-pc"
import { Folded } from "./folded"
import { layoutOf } from "./option-names"
import { lacksNvidia, showsLaunch, showsOption } from "./option-rules"
import { GROUPED, GROUPS, isUntested, lastSection, SECTIONED, type SectionId, SECTIONS } from "./runtime-data"
import { useRuntimeOptionUi } from "./runtime-option-ui"
import { useRuntimeSettings } from "./use-runtime-settings"

/**
 * The game settings of a larp build (its `<data>\7952987A\settings.ini`) or a ROME VI channel
 * build (`<package>\preferences\7952987A\settings.ini`), read when the game starts: "Configure
 * for my PC" first, then the [picture] options as rows, the [untested] ones behind a row. A file
 * that documents its own options (VODKA's) gives their values and the line on each. A build
 * whose runtime applies changes live (its package's features.json) stays open while the game
 * runs, each row saying when its change lands; another build is locked then, as its game saves
 * the file as it read it.
 */
export function RuntimeGameSettings({
  project: project,
  back,
  effects,
  advanced,
}: {
  project: Project
  /** Back to the Graphics tab, for a larp build; a ROME VI build's tab is this page, in sub-sections. */
  back?(): void
  /** More groups under Effects and camera and under Advanced (a ROME VI build's ReShade, its Developer mode rows). */
  effects?: ReactNode
  advanced?: ReactNode
}) {
  const t = useT()
  const [more, setMore] = useState(false)
  const [section, setSection] = useState<SectionId>(() => lastSection.get(project.repo) ?? "display")
  const open = (id: SectionId) => {
    lastSection.set(project.repo, id)
    setSection(id)
  }
  const { view, setView, playing, running, live, locked, set, waits } = useRuntimeSettings(project.repo)
  // Whether this PC has an NVIDIA card; null until the launcher has looked.
  const nvidia = useStore((s) => (s.snap?.system ? s.snap.system.gpus.some((gpu) => gpu.vendor === "NVIDIA") : null))
  const { valueLabel, select, label, hint, fileRow } = useRuntimeOptionUi(view, locked, set, waits, nvidia)

  const byKey = new Map((view?.options ?? []).map((o) => [o.key, o]))
  // larp's list shows the [untested] options it names; a documented file, every one it has.
  const untested = (view?.options ?? []).filter((o) => o.section === "untested" && (view?.documented || isUntested(o.key)))
  const other = (view?.options ?? []).filter((o) => o.section === "picture" && !GROUPED.has(o.key))
  const note = !view ? null : running ? (live ? t("runtime.runningLive") : t("runtime.running")) : !view.exists ? t("runtime.missing") : null
  // A channel build's launch options (its package's options.ini), read at each start.
  const channel = isChannel(project.repo)
  const launch = useLaunchOptions(project.repo, playing)
  /** A row by its key in SECTIONS: the build's own, a launch option, or a settings.ini option; null where the build has none. */
  const rowFor = (key: string): ReactNode => {
    if (key === "console") return <ConsoleRow key={key} project={project} />
    if (key === "skip_intro") return <SkipIntroRow key={key} project={project} />
    const started = launch.view?.options.find((o) => o.key === key)
    if (started && !showsLaunch(started, byKey, nvidia)) return null
    if (started && launch.view) return <LaunchOptionRow key={key} option={started} view={launch.view} note={lacksNvidia(key, nvidia) ? t("runtimeOptions.needsNvidia") : undefined} set={(k, value) => void launch.set(k, value)} />
    const option = view ? byKey.get(key) : undefined
    if (option && !showsOption(option, byKey, nvidia)) return null
    // Ray Reconstruction needs its runtime, which comes with the build: where its files are
    // missing, the row says so (Fix and verify lays them again).
    if (option && key === "ray_reconstruction" && launch.view?.ray_reconstruction === false)
      return (
        <Row
          key={key}
          label={label(option)}
          hint={
            <>
              {hint(option)}
              <span className="mt-1 block">{t("runtime.rayReconstructionMissing")}</span>
            </>
          }
        >
          {select(option, label(option))}
        </Row>
      )
    return option ? fileRow(option) : null
  }
  const untestedGroup = untested.length > 0 && (
    <Group title={more ? t("runtime.untested") : undefined}>
      <button type="button" onClick={() => setMore((v) => !v)} aria-expanded={more} className="group block w-full cursor-pointer text-start">
        <Row label={more ? t("runtime.showLess") : t("runtime.showMore", { count: untested.length })} hint={t("runtime.untestedHint")}>
          <ChevronDown className={cn("size-4 text-fg-4 transition-transform duration-150 group-hover:text-fg motion-reduce:transition-none", more && "rotate-180")} aria-hidden />
        </Row>
      </button>
      {more &&
        untested.map((option) => (
          <Row key={option.key} label={label(option)} hint={hint(option, false)}>
            {select(option, label(option))}
          </Row>
        ))}
    </Group>
  )
  const configure = <ConfigureForPc project={project} locked={running && !live} valueLabel={valueLabel} labelOf={(key) => { const option = byKey.get(key); return option ? label(option) : key }} onApplied={setView} />

  if (channel && !back) {
    // A documented file's options no sub-section names go under Advanced, by the file's own names.
    const unnamed = (view?.options ?? []).filter((o) => o.section !== "untested" && !SECTIONED.has(o.key) && !layoutOf(o.key))
    const groupsOf = (id: SectionId) =>
      (SECTIONS.find((s) => s.id === id)?.groups ?? [])
        .concat(id === "advanced" && unnamed.length ? [{ group: "extra", keys: unnamed.map((o) => o.key) }] : [])
        .map((g) => ({ ...g, title: g.group ? t(`runtime.groups.${g.group}`) : g.controller ? t(`runtimeOptions.groups.${g.controller}`) : undefined, rows: g.keys.map(rowFor).filter(Boolean) }))
        .filter((g) => g.rows.length > 0)
    const shown = SECTIONS.filter((s) => s.id === "display" || s.id === "controls" || (s.id === "shaders" ? !!launch.view?.prepare_shaders : groupsOf(s.id).length > 0 || (s.id === "effects" && !!effects) || (s.id === "advanced" && (!!advanced || !!untestedGroup))))
    const current = shown.some((s) => s.id === section) ? section : "display"
    return (
      <div className="space-y-8">
        <nav aria-label={t("runtime.sections.label")} className="-mt-2 flex flex-wrap gap-x-4 gap-y-1">
          {shown.map((section) => (
            <button
              key={section.id}
              type="button"
              aria-current={section.id === current ? "true" : undefined}
              onClick={() => open(section.id)}
              className={cn("h-8 cursor-pointer text-secondary font-medium transition-colors duration-150", section.id === current ? "text-fg" : "text-fg-3 hover:text-fg-2")}
            >
              {t(`runtime.sections.${section.id}`)}
            </button>
          ))}
        </nav>
        {note && <p className="text-body text-fg-2">{note}</p>}
        {current === "display" && configure}
        {current === "controls" && <ControlsSettings repo={project.repo} playing={playing} />}
        {current === "shaders" && <ShadersSettings project={project} playing={running} />}
        {groupsOf(current).map((group, i) =>
          group.folded ? (
            <Folded key="folded" show={t("runtimeOptions.more.show")} hide={t("runtimeOptions.more.hide")} hint={t("runtimeOptions.more.hint")}>
              {group.rows}
            </Folded>
          ) : (
            <Group key={group.title ?? i} title={group.title}>
              {group.rows}
            </Group>
          ),
        )}
        {current === "controller" && <ButtonLayout options={view?.options ?? []} control={select} />}
        {current === "effects" && effects}
        {current === "advanced" && advanced}
        {current === "advanced" && untestedGroup}
      </div>
    )
  }

  return (
    <div className="space-y-8">
      <div>
        <button type="button" onClick={back} className="flex cursor-pointer items-center gap-1 text-secondary text-fg-3 hover:text-fg">
          <ChevronLeft className="size-4" /> {t("common.back")}
        </button>
        <h3 className="mt-4 text-lead font-semibold text-fg">{t("runtime.title")}</h3>
        <p className="mt-1 text-secondary text-fg-3">{t("runtime.description")}</p>
        {note && <p className="mt-3 text-body text-fg-2">{note}</p>}
      </div>
      {configure}
      {view && (
        <>
          {GROUPS.map((group) => {
            const rows = group.keys.flatMap((key) => byKey.get(key) ?? [])
            if (!rows.length) return null
            return (
              <Group key={group.id} title={t(`runtime.groups.${group.id}`)}>
                {rows.map(fileRow)}
              </Group>
            )
          })}
          {other.length > 0 && <Group title={t("runtime.groups.extra")}>{other.map(fileRow)}</Group>}
          {untestedGroup}
        </>
      )}
    </div>
  )
}
