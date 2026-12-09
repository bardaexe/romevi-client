import { useState } from "react"
import type * as React from "react"
import { ArrowUpRight, ChevronLeft, ChevronRight } from "lucide-react"
import { ProjectAvatar } from "@/components/art/project-avatar"
import { Button } from "@/components/ui/button"
import { FlatGroups, Group, Row } from "@/components/ui/group"
import { Tooltip } from "@/components/ui/tooltip"
import { formatList, useT } from "@/i18n"
import { allProjects, useAlias, useStore } from "@/lib/store"
import type { ViceModsBuild, ViceModsView } from "@/lib/types"
import { cn } from "@/lib/utils"
import { choosable, NewPresetDialog, openApp, ownSaves, PresetSelect, sendLink, StepButton, stepLine, useViceMods, type ViceMods } from "./vicemods"

/** The page's column, as wide as the Settings page's. */
const COLUMN = "mx-auto w-full max-w-[860px] px-12"

/**
 * Mods: a preset manager. Vice Mods VI installs, orders and runs the mods
 * (src-tauri/src/vice_mods.rs, vicemods_bridge.rs); here the player chooses which of its presets
 * (the app's profiles) each installed build plays with, None meaning the launcher's own clean
 * Play. Builds, then Presets, flat rows as in Settings. A build's › opens its preset's mods, read
 * only. While Vice Mods VI is missing or signed out, the whole tab is that one step.
 */
export function ModsView() {
  const t = useT()
  // Watched while the tab is open: the player changes presets and signs in over in the app.
  const vice = useViceMods(true)
  const v = vice.view
  const [drill, setDrill] = useState<string | null>(null)
  const step = !v || !v.available ? "missing" : v.state
  const panel = !!v && (!v.available || step === "missing" || step === "signed_out")
  const shown = v?.builds.find((b) => b.repo === drill && b.preset)
  return (
    <div className="flex h-full flex-col overflow-y-auto">
      <div data-tauri-drag-region="deep" className="drag h-6 shrink-0" />
      <header className={cn(COLUMN, "flex items-start justify-between gap-6")}>
        <div className="min-w-0">
          <h2 className="font-display text-section font-semibold text-fg">{t("library.mods.title")}</h2>
          <p className="mt-1 text-secondary text-fg-3">{t("library.mods.description")}</p>
        </div>
        {v && !panel && (
          <div className="mt-0.5 flex shrink-0 items-center gap-2">
            <Button size="sm" variant="ghost" onClick={() => void openApp()}>
              {t("library.mods.find")}
            </Button>
            <Button size="sm" onClick={() => void openApp()}>
              {t("library.mods.open")}
            </Button>
          </div>
        )}
      </header>
      {!v ? null : panel ? (
        <Panel view={v} vice={vice} />
      ) : shown ? (
        <div className={cn(COLUMN, "pt-8 pb-12")}>
          <PresetMods build={shown} back={() => setDrill(null)} />
        </div>
      ) : (
        <div className={cn(COLUMN, "space-y-10 pt-8 pb-12")}>
          <FlatGroups>
            <Builds view={v} vice={vice} onOpen={setDrill} />
            <Presets view={v} vice={vice} />
          </FlatGroups>
        </div>
      )}
    </div>
  )
}

/** Vice Mods VI missing, signed out, or not on this system: one calm line and its one button. */
function Panel({ view: v, vice }: { view: ViceModsView; vice: ViceMods }) {
  const t = useT()
  const step = v.state === "signed_out" ? "signed_out" : "missing"
  return (
    <div className={cn(COLUMN, "flex flex-1 flex-col items-center justify-center pb-24 text-center")}>
      <p className="max-w-[420px] text-body text-fg-2">{stepLine(t, step, v)}</p>
      {v.install.state === "failed" && !v.installed && (
        <p role="alert" className="mt-2 max-w-[420px] text-secondary text-bad">
          {v.install.error}
        </p>
      )}
      <div className="mt-5">
        <StepButton step={step} vice={vice} variant="primary" />
      </div>
    </div>
  )
}

/** The app takes preset links: an older one (no status file, or no `profile` in it) does not. */
function presetsKnown(v: ViceModsView): boolean {
  return v.state !== "unknown" && v.builds.some((b) => b.supports.includes("profile"))
}

/** The installed builds, each with its preset; dimmed when no Vice Mods VI loader starts it. */
function Builds({ view: v, vice, onOpen }: { view: ViceModsView; vice: ViceMods; onOpen(repo: string): void }) {
  const t = useT()
  const old = !presetsKnown(v)
  return (
    <Group title={t("library.mods.builds")} description={old ? t("library.mods.update") : undefined}>
      {v.builds.length === 0 && <Row label={t("library.mods.noBuilds")} />}
      {v.builds.map((b) => (
        <BuildRow key={b.repo} build={b} old={old} vice={vice} onOpen={() => onOpen(b.repo)} />
      ))}
    </Group>
  )
}

function BuildRow({ build: b, old, vice, onOpen }: { build: ViceModsBuild; old: boolean; vice: ViceMods; onOpen(): void }) {
  const t = useT()
  const name = useBuildName(b)
  const project = useStore((s) => (s.snap ? allProjects(s.snap).find((p) => p.repo === b.repo) : undefined))
  const alias = useAlias()
  const hint = !b.loader ? t("library.mods.noLoader") : old ? undefined : b.step === "not_linked" ? t("library.mods.stateNotLinked") : ownSaves(t, b)
  let control: React.ReactNode = null
  if (b.loader && !old && b.step === "not_linked") control = <StepButton step="not_linked" vice={vice} />
  else if (b.loader && !old && choosable(b))
    control = (
      <>
        <PresetSelect build={b} onChanged={() => vice.ask(false)} className="w-48" />
        <span className="w-16 text-secondary text-fg-3 tabular-nums">{b.preset ? t("library.mods.count", { count: b.count }) : ""}</span>
        {b.preset ? (
          <Tooltip label={t("library.mods.showMods", { preset: b.preset_name ?? "" })}>
            <Button size="icon-sm" variant="ghost" aria-label={t("library.mods.showMods", { preset: b.preset_name ?? "" })} onClick={onOpen}>
              <ChevronRight className="rtl:rotate-180" />
            </Button>
          </Tooltip>
        ) : (
          <span className="size-8" aria-hidden />
        )}
      </>
    )
  return (
    <div className={cn("flex min-h-16 items-center gap-4 py-3", !b.loader && "opacity-50")}>
      {project ? <ProjectAvatar project={project} owner={alias(project).owner} size={32} /> : <span className="size-8 shrink-0 rounded-lg bg-fill-2" aria-hidden />}
      <div className="min-w-0 flex-1">
        <div className="truncate text-lead text-fg">{name}</div>
        {hint && <div className="mt-0.5 text-secondary text-fg-3">{hint}</div>}
      </div>
      {control && <div className="flex shrink-0 items-center gap-3">{control}</div>}
    </div>
  )
}

/** A build's name as the sidebar shows it (Screenshot mode's example names included). */
function useBuildName(b: ViceModsBuild): string {
  const project = useStore((s) => (s.snap ? allProjects(s.snap).find((p) => p.repo === b.repo) : undefined))
  const alias = useAlias()
  return project ? alias(project).name : b.name
}

/** The presets of the builds' game folders in Vice Mods VI, with the builds that play each. */
function Presets({ view: v, vice }: { view: ViceModsView; vice: ViceMods }) {
  const t = useT()
  const [naming, setNaming] = useState(false)
  const names = useStore((s) => s.snap)
  const alias = useAlias()
  const ready = v.builds.filter(choosable)
  // Presets belong to a game folder set up in Vice Mods VI: none yet, nothing to list.
  if (!presetsKnown(v) || ready.length === 0) return null
  const nameOf = (b: ViceModsBuild) => {
    const p = names ? allProjects(names).find((x) => x.repo === b.repo) : undefined
    return p ? alias(p).name : b.name
  }
  // One row per preset, however many builds share its game folder.
  const presets = new Map<string, { id: string; name: string; count: number; users: string[] }>()
  for (const b of ready)
    for (const p of b.presets) {
      const row = presets.get(p.id) ?? { ...p, users: [] }
      if (b.preset === p.id) row.users.push(nameOf(b))
      presets.set(p.id, row)
    }
  // New preset: in a game folder of a build set up there, named by its builds.
  const folders = new Map<string, string[]>()
  for (const b of ready) if (b.install && b.supports.includes("profile/new")) folders.set(b.install, [...(folders.get(b.install) ?? []), nameOf(b)])
  const canEdit = ready.some((b) => b.supports.includes("profile"))
  return (
    <Group
      title={t("library.mods.presets")}
      action={
        folders.size > 0 && (
          <Button size="sm" variant="ghost" className="-me-3" onClick={() => setNaming(true)}>
            {t("library.mods.newPreset")}
          </Button>
        )
      }
    >
      {presets.size === 0 && <Row label={t("library.mods.noPresets")} />}
      {[...presets.values()].map((p) => (
        <Row
          key={p.id}
          label={p.name}
          hint={[t("library.mods.count", { count: p.count }), p.users.length ? t("library.mods.usedBy", { builds: formatList(p.users) }) : t("library.mods.unused")].join(" · ")}
        >
          {canEdit && <EditButton profile={p.id} />}
        </Row>
      ))}
      {naming && (
        <NewPresetDialog
          folders={[...folders].map(([install, builds]) => ({ install, label: formatList(builds) }))}
          onClose={() => setNaming(false)}
          onDone={() => vice.ask(false)}
        />
      )}
    </Group>
  )
}

function EditButton({ profile, className }: { profile: string; className?: string }) {
  const t = useT()
  return (
    <Button size="sm" variant="ghost" className={cn("-me-3", className)} onClick={() => void sendLink({ kind: "profile", profile })}>
      {t("library.mods.edit")} <ArrowUpRight />
    </Button>
  )
}

/** A build's preset, read only: its mods, on or off, and which don't load on this build. Changes are made in Vice Mods VI. */
function PresetMods({ build: b, back }: { build: ViceModsBuild; back(): void }) {
  const t = useT()
  const name = useBuildName(b)
  return (
    <div className="space-y-4">
      <button type="button" onClick={back} className="flex cursor-pointer items-center gap-1 text-secondary text-fg-3 hover:text-fg">
        <ChevronLeft className="size-4 rtl:rotate-180" /> {t("common.back")}
      </button>
      <FlatGroups>
        <Group title={b.preset_name ?? ""} description={t("library.mods.plays", { build: name })} action={b.preset && <EditButton profile={b.preset} />}>
          {b.mods.length === 0 && <Row label={t("library.mods.emptyPreset")} />}
          {b.mods.map((m) => (
            <Row key={m.ref} label={m.name} hint={[m.version, !m.works && t("library.mods.notFor", { runtime: b.runtime })].filter(Boolean).join(" · ")}>
              <span className={cn("text-secondary", m.on ? "text-fg-2" : "text-fg-4")}>{m.on ? t("library.mods.on") : t("library.mods.off")}</span>
            </Row>
          ))}
        </Group>
      </FlatGroups>
    </div>
  )
}
