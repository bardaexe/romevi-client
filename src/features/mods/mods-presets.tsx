// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { useMemo, useState } from "react"
import type * as React from "react"
import { AlertTriangle, ArrowUpRight, FolderOpen, Play, Plus, X } from "lucide-react"
import { openViceModsFolder, setViceModsPreset } from "@/api/mods"
import { ProjectAvatar } from "@/components/art/project-avatar"
import { Button } from "@/components/ui/button"
import { Select } from "@/components/ui/select"
import { Tooltip } from "@/components/ui/tooltip"
import { startPlay } from "@/features/shared/start-play"
import { formatList, useT } from "@/i18n"
import type { Project, ViceModsBuild, ViceModsPresetMod, ViceModsView } from "@/lib/types"
import { cn } from "@/lib/utils"
import { run } from "@/state/refresh"
import { useAlias, useProjects } from "@/state/snapshot"
import { choosable, NewPresetDialog, PresetSelect, ProblemButton, problemLine, sendLink, StepButton, type ViceMods } from "./vicemods"

/** How many builds' pictures a preset shows; the rest are counted. */
const AVATARS_SHOWN = 3

/**
 * The Mods tab once presets can be chosen: the presets first, as a playset list. On the left the
 * presets of the builds' game folders in Vice Mods VI, and "No mods" for the builds that play
 * clean; on the right the chosen one: the builds that play it, each with Play, and its mods, read
 * only. Mods are found, turned on and ordered in Vice Mods VI (Edit in Vice Mods VI).
 */
export function PresetsPage({ view, vice }: { view: ViceModsView; vice: ViceMods }) {
  const t = useT()
  const entries = useEntries(view)
  const [picked, setPicked] = useState<string | null>(null)
  const [naming, setNaming] = useState(false)
  const nameOf = useNameOf()
  const current = entries.find((e) => e.key === picked) ?? entries.find((e) => e.id && e.builds.length) ?? entries[0]
  const ready = view.builds.filter(choosable)
  // New preset: in a game folder of a build set up there, named by its builds.
  const folders = new Map<string, string[]>()
  for (const build of ready) if (build.install && build.supports.includes("profile/new")) folders.set(build.install, [...(folders.get(build.install) ?? []), nameOf(build)])
  const presets = entries.filter((e) => e.id)
  const clean = entries.find((e) => !e.id)
  const refresh = () => vice.ask(false)
  return (
    <div className="grid grid-cols-[248px_minmax(0,1fr)] gap-12">
      <nav aria-label={t("library.mods.presets")} className="sticky top-0 self-start">
        <div className="flex h-8 items-center justify-between">
          <Label>{t("library.mods.presets")}</Label>
          {folders.size > 0 && (
            <Tooltip label={t("library.mods.newPreset")}>
              <Button size="icon-sm" variant="ghost" className="-me-2" aria-label={t("library.mods.newPreset")} onClick={() => setNaming(true)}>
                <Plus />
              </Button>
            </Tooltip>
          )}
        </div>
        <div className="mt-2 space-y-0.5">
          {presets.length === 0 && <p className="px-3 py-2 text-secondary text-fg-3">{t("library.mods.noPresets")}</p>}
          {presets.map((entry) => (
            <EntryButton key={entry.key} entry={entry} selected={entry.key === current?.key} onClick={() => setPicked(entry.key)} />
          ))}
        </div>
        {clean && (
          <div className="mt-3 border-t border-line pt-3">
            <EntryButton entry={clean} selected={clean.key === current?.key} onClick={() => setPicked(clean.key)} />
          </div>
        )}
      </nav>
      {current && <EntryPage key={current.key} entry={current} view={view} vice={vice} onChanged={refresh} />}
      {naming && (
        <NewPresetDialog
          folders={[...folders].map(([install, builds]) => ({ install, label: formatList(builds) }))}
          onClose={() => setNaming(false)}
          onDone={refresh}
        />
      )}
    </div>
  )
}

/** A preset of one game folder (`id`), or "No mods" (`id` null): the builds playing it and its mods. */
interface Entry {
  key: string
  id: string | null
  install: string | null
  name: string
  /** Mods on. */
  count: number
  mods: ViceModsPresetMod[]
  runtime: string
  builds: ViceModsBuild[]
}

function useEntries(view: ViceModsView): Entry[] {
  const t = useT()
  return useMemo(() => {
    const ready = view.builds.filter(choosable)
    const out = new Map<string, Entry>()
    for (const build of ready)
      for (const preset of build.presets) {
        const key = `${build.install}:${preset.id}`
        const entry = out.get(key) ?? { key, id: preset.id, install: build.install, name: preset.name, count: preset.count, mods: preset.mods ?? [], runtime: build.runtime, builds: [] }
        if (build.preset === preset.id) {
          entry.builds.push(build)
          // Whether a mod loads is said for a build that plays it.
          if (entry.builds.length === 1) entry.mods = preset.mods ?? entry.mods
          if (entry.builds.length === 1) entry.runtime = build.runtime
        }
        out.set(key, entry)
      }
    const clean: Entry = { key: "none", id: null, install: null, name: t("library.mods.noMods"), count: 0, mods: [], runtime: "", builds: view.builds.filter((b) => !b.preset) }
    return [...out.values(), clean]
  }, [view, t])
}

function useNameOf() {
  const projects = useProjects()
  const alias = useAlias()
  return (build: ViceModsBuild) => {
    const project = projects.find((x) => x.repo === build.repo)
    return project ? alias(project).name : build.name
  }
}

/** The small all-caps label the sidebar's groups use. */
function Label({ children, aside }: { children: React.ReactNode; aside?: React.ReactNode }) {
  return (
    <div className="flex items-baseline justify-between gap-4">
      <h4 className="text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase">{children}</h4>
      {aside && <span className="text-secondary text-fg-3 tabular-nums">{aside}</span>}
    </div>
  )
}

/** A preset in the list: its name, what it holds, and the faces of the builds playing it. */
function EntryButton({ entry, selected, onClick }: { entry: Entry; selected: boolean; onClick(): void }) {
  const t = useT()
  const warn = entry.builds.some((b) => b.problem)
  const line = entry.id ? t("library.mods.count", { count: entry.count }) : t("library.mods.cleanShort")
  return (
    <button
      type="button"
      aria-current={selected || undefined}
      onClick={onClick}
      className={cn(
        "flex h-[52px] w-full cursor-pointer items-center gap-3 rounded-lg px-3 text-start transition-colors focus-visible:shadow-[inset_0_0_0_2px_var(--color-focus)] focus-visible:outline-none",
        selected ? "bg-fill-2" : "hover:bg-fill-1",
      )}
    >
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-1.5">
          <span className={cn("truncate text-body", selected ? "text-fg" : "text-fg-2")}>{entry.name}</span>
          {warn && <AlertTriangle aria-hidden className="size-3.5 shrink-0 text-warn" />}
        </div>
        <div className="truncate text-[12px] leading-[16px] text-fg-3">{line}</div>
      </div>
      <Faces builds={entry.builds} />
    </button>
  )
}

/** Up to three build avatars, overlapping, then "+n". */
function Faces({ builds }: { builds: ViceModsBuild[] }) {
  const projects = useBuildProjects(builds)
  const alias = useAlias()
  if (builds.length === 0) return null
  const shown = projects.slice(0, AVATARS_SHOWN)
  return (
    <div className="flex shrink-0 items-center">
      {shown.map(({ build, project }, i) => (
        <span key={build.repo} className={cn("rounded-[7px] ring-2 ring-page", i > 0 && "-ms-2")}>
          {project ? <ProjectAvatar project={project} owner={alias(project).owner} size={20} /> : <span className="block size-5 rounded-[6px] bg-fill-3" />}
        </span>
      ))}
      {builds.length > AVATARS_SHOWN && <span className="ms-1.5 text-[11px] text-fg-3 tabular-nums">+{builds.length - AVATARS_SHOWN}</span>}
    </div>
  )
}

function useBuildProjects(builds: ViceModsBuild[]): { build: ViceModsBuild; project: Project | undefined }[] {
  const all = useProjects()
  return builds.map((build) => ({ build, project: all.find((p) => p.repo === build.repo) }))
}

/** The chosen preset: its name, the builds that play it with Play, and its mods. */
function EntryPage({ entry, view, vice, onChanged }: { entry: Entry; view: ViceModsView; vice: ViceMods; onChanged(): void }) {
  const t = useT()
  const nameOf = useNameOf()
  const canEdit = !!entry.id && entry.builds.concat(view.builds.filter((b) => b.install === entry.install)).some((b) => b.supports.includes("profile"))
  // Builds of the same game folder that could play it instead of what they play now.
  const others = entry.id ? view.builds.filter((b) => choosable(b) && b.install === entry.install && b.preset !== entry.id) : []
  const on = entry.mods.filter((m) => m.on).length
  return (
    <section aria-label={entry.name} className="min-w-0 pb-4">
      <header className="flex items-start justify-between gap-6">
        <div className="min-w-0">
          <h3 className="truncate font-display text-[28px] leading-[36px] font-semibold tracking-[-0.01em] text-fg">{entry.name}</h3>
          <p className="mt-1 text-secondary text-fg-3">
            {entry.id
              ? [t("library.mods.count", { count: entry.count }), entry.builds.length ? t("library.mods.usedBy", { builds: formatList(entry.builds.map(nameOf)) }) : t("library.mods.unused")].join(" · ")
              : t("library.mods.cleanLong")}
          </p>
        </div>
        {entry.id && canEdit && (
          <Button size="sm" className="mt-1 shrink-0" onClick={() => void sendLink({ kind: "profile", profile: entry.id! })}>
            {t("library.mods.edit")} <ArrowUpRight />
          </Button>
        )}
      </header>

      <div className="mt-8">
        <Label>{t("library.mods.playsOn")}</Label>
        <div className="mt-2 divide-y divide-line border-y border-line">
          {entry.builds.length === 0 && <p className="py-4 text-secondary text-fg-3">{t("library.mods.noBuildPlays")}</p>}
          {entry.builds.map((build) => (
            <BuildLine key={build.repo} build={build} preset={entry.id} vice={vice} onChanged={onChanged} />
          ))}
        </div>
        {entry.builds.some((b) => b.folder && b.problem?.kind !== "folder_missing") && <p className="mt-3 text-secondary text-fg-3">{t("library.mods.folderNote")}</p>}
        {others.length > 0 && (
          <Select
            label={t("library.mods.useOn")}
            placeholder={t("library.mods.useOn")}
            value=""
            options={others.map((b) => ({ value: b.repo, label: nameOf(b) }))}
            onChange={(repo) => void run(setViceModsPreset(repo, entry.id)).then(onChanged)}
            className="mt-3 w-60 border-dashed bg-transparent text-fg-2"
          />
        )}
      </div>

      {entry.id && (
        <div className="mt-10">
          <Label aside={entry.mods.length > 0 && t("library.mods.modsOn", { on, total: entry.mods.length })}>{t("library.mods.title")}</Label>
          <div className="mt-2 divide-y divide-line border-y border-line">
            {entry.mods.length === 0 && <p className="py-4 text-secondary text-fg-3">{t("library.mods.emptyPreset")}</p>}
            {entry.mods.map((mod) => (
              <div key={mod.ref} className="flex min-h-[52px] items-center gap-4 py-2.5">
                <div className="min-w-0 flex-1">
                  <div className={cn("truncate text-body", mod.on ? "text-fg" : "text-fg-3")}>{mod.name}</div>
                  <div className="truncate text-[12px] leading-[16px] text-fg-4">
                    {[mod.version, !mod.works && entry.runtime && t("library.mods.notFor", { runtime: entry.runtime })].filter(Boolean).join(" · ")}
                  </div>
                </div>
                <span className={cn("text-secondary", mod.on ? "text-fg-2" : "text-fg-4")}>{mod.on ? t("library.mods.on") : t("library.mods.off")}</span>
              </div>
            ))}
          </div>
        </div>
      )}
    </section>
  )
}

/** One build on a preset's page: avatar, name, what's in the way if anything, and Play. */
function BuildLine({ build, preset, vice, onChanged }: { build: ViceModsBuild; preset: string | null; vice: ViceMods; onChanged(): void }) {
  const t = useT()
  const [{ project }] = useBuildProjects([build])
  const alias = useAlias()
  const nameOf = useNameOf()
  const name = nameOf(build)
  const problem = build.loader ? build.problem : null
  const blocked = problem && problem.kind !== "preset_gone"
  const line = problem
    ? problemLine(t, problem)
    : !build.loader
      ? t("library.mods.noLoader")
      : build.step === "not_linked"
        ? t("library.mods.stateNotLinked")
        : build.runtime
  return (
    <div className={cn("flex min-h-[68px] items-center gap-4 py-3", !build.loader && "opacity-60")}>
      {project ? <ProjectAvatar project={project} owner={alias(project).owner} size={40} /> : <span className="size-10 shrink-0 rounded-lg bg-fill-2" aria-hidden />}
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-1.5">
          <span className="truncate text-lead text-fg">{name}</span>
          {problem && <AlertTriangle aria-hidden className="size-3.5 shrink-0 text-warn" />}
        </div>
        <div className={cn("mt-0.5 text-secondary", problem ? "text-fg-2" : "text-fg-3")}>{line}</div>
      </div>
      <div className="flex shrink-0 items-center gap-2">
        {/* No mods: a build that could play a preset chooses one here. */}
        {!preset && choosable(build) && build.presets.length > 0 && <PresetSelect build={build} onChanged={onChanged} className="w-44" />}
        {build.loader && build.step === "not_linked" ? (
          <StepButton step="not_linked" vice={vice} />
        ) : blocked ? (
          <ProblemButton problem={problem} vice={vice} />
        ) : (
          <Button size="sm" variant={preset ? "primary" : "secondary"} className="min-w-20 shadow-none" onClick={() => void startPlay(build.repo)}>
            <Play className="fill-current" /> {t("library.mods.play")}
          </Button>
        )}
        {build.folder && problem?.kind !== "folder_missing" && (
          <Tooltip label={t(build.folder.kind === "game" ? "library.mods.openGameFolder" : "library.mods.openModsFolder")}>
            <Button
              size="icon-sm"
              variant="ghost"
              aria-label={t(build.folder.kind === "game" ? "library.mods.openGameFolder" : "library.mods.openModsFolder")}
              onClick={() => void run(openViceModsFolder(build.repo))}
            >
              <FolderOpen />
            </Button>
          </Tooltip>
        )}
        {preset && (
          <Tooltip label={t("library.mods.playClean", { build: name })}>
            <Button
              size="icon-sm"
              variant="ghost"
              aria-label={t("library.mods.playClean", { build: name })}
              onClick={() => void run(setViceModsPreset(build.repo, null)).then(onChanged)}
            >
              <X />
            </Button>
          </Tooltip>
        )}
      </div>
    </div>
  )
}
