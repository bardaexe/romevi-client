import { useState } from "react"
import type * as React from "react"
import { AlertTriangle, ArrowUpRight, Check, ChevronLeft, ChevronRight, Download } from "lucide-react"
import { ProjectAvatar } from "@/components/art/project-avatar"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { FlatGroups, Group, Row } from "@/components/ui/group"
import { Tooltip } from "@/components/ui/tooltip"
import { formatList, useT } from "@/i18n"
import { allProjects, run, useAlias, useStore } from "@/lib/store"
import type { ViceModsBuild, ViceModsView } from "@/lib/types"
import { cn } from "@/lib/utils"
import { choosable, NewPresetDialog, openApp, ownSaves, PresetSelect, ProblemButton, problemLine, sendLink, StepButton, stepLine, useViceMods, type ViceMods } from "./vicemods"

/** The page's column, as wide as the Settings page's. */
const COLUMN = "mx-auto w-full max-w-[860px] px-12"

/**
 * Mods: a preset manager. Vice Mods VI installs, orders and runs the mods
 * (src-tauri/src/vice_mods.rs, vicemods_bridge.rs); here the player chooses which of its presets
 * (the app's profiles) each installed build plays with, None meaning the launcher's own clean
 * Play. Builds, then Presets, flat rows as in Settings. A build's › opens its preset's mods, read
 * only. Until presets can be chosen, the setup panel lists the steps there, the next one with its
 * button; sections with nothing in them are hidden.
 */
export function ModsView() {
  const t = useT()
  // Watched while the tab is open: the player changes presets and signs in over in the app.
  const vice = useViceMods(true)
  const v = vice.view
  const [drill, setDrill] = useState<string | null>(null)
  const steps = useSetupSteps(v)
  const shown = v?.builds.find((b) => b.repo === drill && b.preset)
  // Under the panel, the installed builds once the app is there and signed in (or can't say).
  const list = !!v && v.builds.length > 0 && (!steps || (v.installed && v.state !== "signed_out" && v.state !== "missing"))
  return (
    <div className="flex h-full flex-col overflow-y-auto">
      <div data-tauri-drag-region="deep" className="drag h-6 shrink-0" />
      <header className={cn(COLUMN, "flex items-start justify-between gap-6")}>
        <div className="min-w-0">
          <h2 className="font-display text-section font-semibold text-fg">{t("library.mods.title")}</h2>
          <p className="mt-1 text-secondary text-fg-3">{t("library.mods.description")}</p>
        </div>
        {v?.available && v.installed && (
          <Button size="sm" className="mt-0.5" onClick={() => void openApp()}>
            {t("library.mods.open")}
          </Button>
        )}
      </header>
      {!v ? null : !v.available ? (
        <Elsewhere />
      ) : shown ? (
        <div className={cn(COLUMN, "pt-8 pb-12")}>
          <PresetMods build={shown} back={() => setDrill(null)} />
        </div>
      ) : (
        <div className={cn(COLUMN, "space-y-10 pt-8 pb-12")}>
          {steps && <Setup steps={steps} view={v} vice={vice} />}
          {list && (
            <FlatGroups>
              <Builds view={v} vice={vice} locked={!!steps} onOpen={setDrill} />
              {!steps && <Presets view={v} vice={vice} />}
            </FlatGroups>
          )}
        </div>
      )}
    </div>
  )
}

/** Vice Mods VI isn't made for this system (macOS, Linux): that one calm line. */
function Elsewhere() {
  const t = useT()
  return (
    <div className={cn(COLUMN, "flex flex-1 flex-col items-center justify-center pb-24 text-center")}>
      <p className="max-w-[420px] text-body text-fg-2">{t("library.mods.windowsOnly")}</p>
    </div>
  )
}

/** The app takes preset links: an older one (no status file, or no `profile` in it) does not. */
function presetsKnown(v: ViceModsView): boolean {
  return v.state !== "unknown" && v.builds.some((b) => b.supports.includes("profile"))
}

/** An older Vice Mods VI, without presets: no status file, or one whose builds don't list `profile`. */
function older(v: ViceModsView): boolean {
  return v.installed && (v.state === "unknown" || (v.builds.length > 0 && !presetsKnown(v)))
}

type StepId = "app" | "signin" | "update" | "build" | "setup" | "pick"
interface Step {
  id: StepId
  done: boolean
}

/**
 * The setup panel's steps, from where the player stands: null once presets can be chosen (the app
 * there, signed in and new enough, and a build set up in it). Sign-in is listed only when the
 * status file says, and Update only for an older app.
 */
function useSetupSteps(v: ViceModsView | null): Step[] | null {
  if (!v || !v.available) return null
  const known = v.state === "signed_out" || v.state === "ready"
  const old = older(v)
  const built = v.builds.some((b) => b.loader)
  const linked = v.builds.some((b) => b.loader && (b.step === "ready" || !!b.install))
  const steps: (Step | false)[] = [
    { id: "app", done: v.installed },
    known && { id: "signin", done: v.state === "ready" },
    old && { id: "update", done: false },
    { id: "build", done: built },
    { id: "setup", done: linked && !old },
    { id: "pick", done: false },
  ]
  const ready = v.installed && v.state === "ready" && !old && built && linked
  return ready ? null : steps.filter((s): s is Step => !!s)
}

/**
 * Until presets can be chosen: one quiet panel with the way there, line art of a build, a preset
 * and Play, then the numbered steps. Done steps are checked and muted, later ones muted; only the
 * next step has its button, the page's one primary button.
 */
function Setup({ steps, view: v, vice }: { steps: Step[]; view: ViceModsView; vice: ViceMods }) {
  const t = useT()
  const next = steps.find((s) => !s.done)?.id
  const tile = next === "build" ? "build" : next === "pick" ? "play" : "preset"
  return (
    <section className="rounded-lg border border-line bg-fill-1 px-10 pt-9 pb-6">
      <SetupArt current={tile} />
      <h3 className="mt-6 font-semibold text-fg text-lead">{t("library.mods.setup.title")}</h3>
      <p className="mt-1 max-w-[520px] text-body text-fg-3">{t("library.mods.setup.body")}</p>
      <ol className="mt-7 divide-y divide-line border-line border-t">
        {steps.map((s, i) => (
          <StepRow key={s.id} n={i + 1} step={s} next={s.id === next} view={v} vice={vice} />
        ))}
      </ol>
    </section>
  )
}

function StepRow({ n, step: s, next, view: v, vice }: { n: number; step: Step; next: boolean; view: ViceModsView; vice: ViceMods }) {
  const t = useT()
  const setView = useStore((st) => st.setView)
  const unplugged = useStore((st) => st.snap?.offline.find((f) => f.what === "install")?.drive)
  let label = ""
  let aside: string | null = null
  let note: string | null = null
  let button: React.ReactNode = null
  switch (s.id) {
    case "app":
      label = s.done ? t("library.mods.setup.installed") : v.install.state === "idle" || v.install.state === "failed" ? t("library.mods.setup.install") : stepLine(t, "missing", v)
      if (s.done) aside = v.version
      button = <StepButton step="missing" vice={vice} variant="primary" />
      break
    case "signin":
      label = t(s.done ? "library.mods.setup.signedIn" : "library.mods.setup.signIn")
      button = <StepButton step="signed_out" vice={vice} variant="primary" />
      break
    case "update": {
      // Version-free: the Vice Mods VI that reads presets isn't out yet (#452).
      label = t("library.mods.newer")
      note = t("library.mods.newerNote")
      const busy = v.install.state === "downloading"
      // Downloading, or its setup open: say so; else the version this PC has.
      aside = busy || v.install.state === "started" ? stepLine(t, "missing", v) : v.version && t("library.mods.setup.have", { version: v.version })
      // A newer setup on Vice Mods' host: install it over the older app, as Get Vice Mods VI does (#458).
      // Otherwise open the app.
      if (v.offer && v.offer.version !== v.version) {
        const update = () => void run({ type: "vice_mods_install" }).then(() => vice.ask(false))
        button = (
          <Button size="sm" variant="primary" disabled={busy} onClick={update}>
            {busy ? <Spinner className="size-3.5" /> : <Download />} {t("library.mods.setup.update")}
          </Button>
        )
      } else button = <StepButton step="unknown" vice={vice} variant="primary" />
      break
    }
    case "build":
      if (!s.done && unplugged) label = t("library.mods.setup.connect", { drive: unplugged })
      else {
        label = t(s.done ? "library.mods.setup.built" : "library.mods.setup.build")
        button = (
          <Button size="sm" variant="primary" onClick={() => setView("library")}>
            {t("library.mods.setup.goBuilds")}
          </Button>
        )
      }
      break
    case "setup":
      label = t(s.done ? "library.mods.setup.linked" : "library.mods.setup.link")
      button = <StepButton step="not_linked" vice={vice} variant="primary" />
      break
    case "pick":
      label = t("library.mods.setup.pick")
      break
  }
  const failed = (s.id === "app" || s.id === "update") && next && v.install.state === "failed" ? v.install.error : null
  return (
    <li className="flex min-h-14 items-center gap-4 py-3">
      <span
        className={cn(
          "grid size-6 shrink-0 place-items-center rounded-full border text-caption tabular-nums",
          s.done ? "border-transparent text-fg-3" : next ? "border-fg-3 text-fg" : "border-line text-fg-4",
        )}
        aria-hidden
      >
        {s.done ? <Check className="size-4" strokeWidth={2.25} /> : n}
      </span>
      <div className="min-w-0 flex-1">
        <div className="flex min-w-0 items-baseline gap-3">
          <span className={cn("text-body", !note && "truncate", s.done ? "text-fg-3" : next ? "text-fg" : "text-fg-4")}>
            <span className="sr-only">{s.done ? t("library.mods.setup.done") : ""}</span>
            {label}
          </span>
          {aside && <span className={cn("shrink-0 text-secondary tabular-nums", next ? "text-fg-3" : "text-fg-4")}>{aside}</span>}
        </div>
        {note && <p className={cn("mt-0.5 text-secondary", next ? "text-fg-3" : "text-fg-4")}>{note}</p>}
        {failed && (
          <p role="alert" className="mt-1 text-secondary text-bad">
            {failed}
          </p>
        )}
      </div>
      {next && button && <div className="shrink-0">{button}</div>}
    </li>
  )
}

/**
 * Three small linked tiles, stroke only: a build (the sidebar's build tile), a preset (stacked
 * layers) and Play. The tile of the step at hand is a shade brighter.
 */
function SetupArt({ current }: { current: "build" | "preset" | "play" }) {
  const edge = (on: boolean) => ({ stroke: on ? "var(--color-fg-2)" : "var(--color-fg-4)" })
  const mark = (on: boolean) => ({ stroke: on ? "var(--color-fg-2)" : "var(--color-fg-3)" })
  return (
    <svg viewBox="0 0 196 44" width="196" height="44" fill="none" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
      <rect x="0.75" y="0.75" width="42.5" height="42.5" rx="10" style={edge(current === "build")} />
      <rect x="11" y="11" width="22" height="14" rx="3" style={mark(current === "build")} />
      <path d="M11 31h14M11 35h8" style={mark(current === "build")} />
      <path d="M50 22h26" strokeDasharray="2 4" style={{ stroke: "var(--color-fg-4)" }} />
      <rect x="76.75" y="0.75" width="42.5" height="42.5" rx="10" style={edge(current === "preset")} />
      <path d="M98 11l11 5.5-11 5.5-11-5.5z" style={mark(current === "preset")} />
      <path d="M87 22l11 5.5 11-5.5M87 27.5l11 5.5 11-5.5" style={mark(current === "preset")} />
      <path d="M126 22h26" strokeDasharray="2 4" style={{ stroke: "var(--color-fg-4)" }} />
      <rect x="152.75" y="0.75" width="42.5" height="42.5" rx="10" style={edge(current === "play")} />
      <path d="M169 13.5v17l13-8.5z" style={mark(current === "play")} />
    </svg>
  )
}

/**
 * The installed builds, each with its preset; dimmed when no Vice Mods VI loader starts it. Under
 * the setup panel (`locked`) they are listed without controls: the panel holds the next step.
 */
function Builds({ view: v, vice, locked, onOpen }: { view: ViceModsView; vice: ViceMods; locked: boolean; onOpen(repo: string): void }) {
  const t = useT()
  const old = !presetsKnown(v)
  return (
    <Group title={t("library.mods.builds")}>
      {v.builds.map((b) => (
        <BuildRow key={b.repo} build={b} old={old} locked={locked} vice={vice} onOpen={() => onOpen(b.repo)} />
      ))}
    </Group>
  )
}

function BuildRow({ build: b, old, locked, vice, onOpen }: { build: ViceModsBuild; old: boolean; locked: boolean; vice: ViceMods; onOpen(): void }) {
  const t = useT()
  const name = useBuildName(b)
  const project = useStore((s) => (s.snap ? allProjects(s.snap).find((p) => p.repo === b.repo) : undefined))
  const alias = useAlias()
  // Like a build's own problem: the mark by the name, the line under it, and one way out.
  const problem = b.loader && !old ? b.problem : null
  const hint = !b.loader ? t("library.mods.noLoader") : old ? undefined : problem ? problemLine(t, problem) : b.step === "not_linked" ? t("library.mods.stateNotLinked") : ownSaves(t, b)
  let control: React.ReactNode = null
  if (locked) control = null
  else if (b.loader && !old && b.step === "not_linked") control = <StepButton step="not_linked" vice={vice} />
  else if (problem && problem.kind !== "preset_gone") control = <ProblemButton problem={problem} vice={vice} />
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
        <div className="flex items-center gap-1.5">
          <span className="truncate text-lead text-fg">{name}</span>
          {problem && <AlertTriangle aria-hidden className="size-3.5 shrink-0 text-warn" />}
        </div>
        {hint && <div className={cn("mt-0.5 text-secondary", problem ? "text-fg-2" : "text-fg-3")}>{hint}</div>}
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
