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
import { formatList, useT } from "@/i18n"
import { allProjects, run, useAlias, useStore } from "@/lib/store"
import type { Project, ViceModsBuild, ViceModsPresetMod, ViceModsView } from "@/lib/types"
import { cn } from "@/lib/utils"
import { startPlay } from "./primary-action"
import { choosable, NewPresetDialog, PresetSelect, ProblemButton, problemLine, sendLink, StepButton, type ViceMods } from "./vicemods"

/**
 * The Mods tab once presets can be chosen: the presets first, as a playset list. On the left the
 * presets of the builds' game folders in Vice Mods VI, and "No mods" for the builds that play
 * clean; on the right the chosen one: the builds that play it, each with Play, and its mods, read
 * only. Mods are found, turned on and ordered in Vice Mods VI (Edit in Vice Mods VI).
 */
export function PresetsPage({ view: v, vice }: { view: ViceModsView; vice: ViceMods }) {
  const t = useT()
  const entries = useEntries(v)
  const [picked, setPicked] = useState<string | null>(null)
  const [naming, setNaming] = useState(false)
  const nameOf = useNameOf()
  const current = entries.find((e) => e.key === picked) ?? entries.find((e) => e.id && e.builds.length) ?? entries[0]
  const ready = v.builds.filter(choosable)
  // New preset: in a game folder of a build set up there, named by its builds.
  const folders = new Map<string, string[]>()
  for (const b of ready) if (b.install && b.supports.includes("profile/new")) folders.set(b.install, [...(folders.get(b.install) ?? []), nameOf(b)])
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
          {presets.map((e) => (
            <EntryButton key={e.key} entry={e} selected={e.key === current?.key} onClick={() => setPicked(e.key)} />
          ))}
        </div>
        {clean && (
          <div className="mt-3 border-t border-line pt-3">
            <EntryButton entry={clean} selected={clean.key === current?.key} onClick={() => setPicked(clean.key)} />
          </div>
        )}
      </nav>
      {current && <EntryPage key={current.key} entry={current} view={v} vice={vice} onChanged={refresh} />}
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

function useEntries(v: ViceModsView): Entry[] {
  const t = useT()
  return useMemo(() => {
    const ready = v.builds.filter(choosable)
    const out = new Map<string, Entry>()
    for (const b of ready)
      for (const p of b.presets) {
        const key = `${b.install}:${p.id}`
        const e = out.get(key) ?? { key, id: p.id, install: b.install, name: p.name, count: p.count, mods: p.mods ?? [], runtime: b.runtime, builds: [] }
        if (b.preset === p.id) {
          e.builds.push(b)
          // Whether a mod loads is said for a build that plays it.
          if (e.builds.length === 1) e.mods = p.mods ?? e.mods
          if (e.builds.length === 1) e.runtime = b.runtime
        }
        out.set(key, e)
      }
    const clean: Entry = { key: "none", id: null, install: null, name: t("library.mods.noMods"), count: 0, mods: [], runtime: "", builds: v.builds.filter((b) => !b.preset) }
    return [...out.values(), clean]
  }, [v, t])
}

function useNameOf() {
  const snap = useStore((s) => s.snap)
  const alias = useAlias()
  return (b: ViceModsBuild) => {
    const p = snap ? allProjects(snap).find((x) => x.repo === b.repo) : undefined
    return p ? alias(p).name : b.name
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
function EntryButton({ entry: e, selected, onClick }: { entry: Entry; selected: boolean; onClick(): void }) {
  const t = useT()
  const warn = e.builds.some((b) => b.problem)
  const line = e.id ? t("library.mods.count", { count: e.count }) : t("library.mods.cleanShort")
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
          <span className={cn("truncate text-body", selected ? "text-fg" : "text-fg-2")}>{e.name}</span>
          {warn && <AlertTriangle aria-hidden className="size-3.5 shrink-0 text-warn" />}
        </div>
        <div className="truncate text-[12px] leading-[16px] text-fg-3">{line}</div>
      </div>
      <Faces builds={e.builds} />
    </button>
  )
}

/** Up to three build avatars, overlapping, then "+n". */
function Faces({ builds }: { builds: ViceModsBuild[] }) {
  const projects = useProjects(builds)
  const alias = useAlias()
  if (builds.length === 0) return null
  const shown = projects.slice(0, 3)
  return (
    <div className="flex shrink-0 items-center">
      {shown.map(({ build, project }, i) => (
        <span key={build.repo} className={cn("rounded-[7px] ring-2 ring-page", i > 0 && "-ms-2")}>
          {project ? <ProjectAvatar project={project} owner={alias(project).owner} size={20} /> : <span className="block size-5 rounded-[6px] bg-fill-3" />}
        </span>
      ))}
      {builds.length > 3 && <span className="ms-1.5 text-[11px] text-fg-3 tabular-nums">+{builds.length - 3}</span>}
    </div>
  )
}

function useProjects(builds: ViceModsBuild[]): { build: ViceModsBuild; project: Project | undefined }[] {
  const snap = useStore((s) => s.snap)
  const all = snap ? allProjects(snap) : []
  return builds.map((build) => ({ build, project: all.find((p) => p.repo === build.repo) }))
}

/** The chosen preset: its name, the builds that play it with Play, and its mods. */
function EntryPage({ entry: e, view: v, vice, onChanged }: { entry: Entry; view: ViceModsView; vice: ViceMods; onChanged(): void }) {
  const t = useT()
  const nameOf = useNameOf()
  const canEdit = !!e.id && e.builds.concat(v.builds.filter((b) => b.install === e.install)).some((b) => b.supports.includes("profile"))
  // Builds of the same game folder that could play it instead of what they play now.
  const others = e.id ? v.builds.filter((b) => choosable(b) && b.install === e.install && b.preset !== e.id) : []
  const on = e.mods.filter((m) => m.on).length
  return (
    <section aria-label={e.name} className="min-w-0 pb-4">
      <header className="flex items-start justify-between gap-6">
        <div className="min-w-0">
          <h3 className="truncate font-display text-[28px] leading-[36px] font-semibold tracking-[-0.01em] text-fg">{e.name}</h3>
          <p className="mt-1 text-secondary text-fg-3">
            {e.id
              ? [t("library.mods.count", { count: e.count }), e.builds.length ? t("library.mods.usedBy", { builds: formatList(e.builds.map(nameOf)) }) : t("library.mods.unused")].join(" · ")
              : t("library.mods.cleanLong")}
          </p>
        </div>
        {e.id && canEdit && (
          <Button size="sm" className="mt-1 shrink-0" onClick={() => void sendLink({ kind: "profile", profile: e.id! })}>
            {t("library.mods.edit")} <ArrowUpRight />
          </Button>
        )}
      </header>

      <div className="mt-8">
        <Label>{t("library.mods.playsOn")}</Label>
        <div className="mt-2 divide-y divide-line border-y border-line">
          {e.builds.length === 0 && <p className="py-4 text-secondary text-fg-3">{t("library.mods.noBuildPlays")}</p>}
          {e.builds.map((b) => (
            <BuildLine key={b.repo} build={b} preset={e.id} vice={vice} onChanged={onChanged} />
          ))}
        </div>
        {e.builds.some((b) => b.folder && b.problem?.kind !== "folder_missing") && <p className="mt-3 text-secondary text-fg-3">{t("library.mods.folderNote")}</p>}
        {others.length > 0 && (
          <Select
            label={t("library.mods.useOn")}
            placeholder={t("library.mods.useOn")}
            value=""
            options={others.map((b) => ({ value: b.repo, label: nameOf(b) }))}
            onChange={(repo) => void run(setViceModsPreset(repo, e.id)).then(onChanged)}
            className="mt-3 w-60 border-dashed bg-transparent text-fg-2"
          />
        )}
      </div>

      {e.id && (
        <div className="mt-10">
          <Label aside={e.mods.length > 0 && t("library.mods.modsOn", { on, total: e.mods.length })}>{t("library.mods.title")}</Label>
          <div className="mt-2 divide-y divide-line border-y border-line">
            {e.mods.length === 0 && <p className="py-4 text-secondary text-fg-3">{t("library.mods.emptyPreset")}</p>}
            {e.mods.map((m) => (
              <div key={m.ref} className="flex min-h-[52px] items-center gap-4 py-2.5">
                <div className="min-w-0 flex-1">
                  <div className={cn("truncate text-body", m.on ? "text-fg" : "text-fg-3")}>{m.name}</div>
                  <div className="truncate text-[12px] leading-[16px] text-fg-4">
                    {[m.version, !m.works && e.runtime && t("library.mods.notFor", { runtime: e.runtime })].filter(Boolean).join(" · ")}
                  </div>
                </div>
                <span className={cn("text-secondary", m.on ? "text-fg-2" : "text-fg-4")}>{m.on ? t("library.mods.on") : t("library.mods.off")}</span>
              </div>
            ))}
          </div>
        </div>
      )}
    </section>
  )
}

/** One build on a preset's page: avatar, name, what's in the way if anything, and Play. */
function BuildLine({ build: b, preset, vice, onChanged }: { build: ViceModsBuild; preset: string | null; vice: ViceMods; onChanged(): void }) {
  const t = useT()
  const [{ project }] = useProjects([b])
  const alias = useAlias()
  const nameOf = useNameOf()
  const name = nameOf(b)
  const problem = b.loader ? b.problem : null
  const blocked = problem && problem.kind !== "preset_gone"
  const line = problem
    ? problemLine(t, problem)
    : !b.loader
      ? t("library.mods.noLoader")
      : b.step === "not_linked"
        ? t("library.mods.stateNotLinked")
        : b.runtime
  return (
    <div className={cn("flex min-h-[68px] items-center gap-4 py-3", !b.loader && "opacity-60")}>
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
        {!preset && choosable(b) && b.presets.length > 0 && <PresetSelect build={b} onChanged={onChanged} className="w-44" />}
        {b.loader && b.step === "not_linked" ? (
          <StepButton step="not_linked" vice={vice} />
        ) : blocked ? (
          <ProblemButton problem={problem} vice={vice} />
        ) : (
          <Button size="sm" variant={preset ? "primary" : "secondary"} className="min-w-20 shadow-none" onClick={() => void startPlay(b.repo)}>
            <Play className="fill-current" /> {t("library.mods.play")}
          </Button>
        )}
        {b.folder && problem?.kind !== "folder_missing" && (
          <Tooltip label={t(b.folder.kind === "game" ? "library.mods.openGameFolder" : "library.mods.openModsFolder")}>
            <Button
              size="icon-sm"
              variant="ghost"
              aria-label={t(b.folder.kind === "game" ? "library.mods.openGameFolder" : "library.mods.openModsFolder")}
              onClick={() => void run(openViceModsFolder(b.repo))}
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
              onClick={() => void run(setViceModsPreset(b.repo, null)).then(onChanged)}
            >
              <X />
            </Button>
          </Tooltip>
        )}
      </div>
    </div>
  )
}
