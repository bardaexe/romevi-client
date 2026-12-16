// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { installViceMods } from "@/api/mods"
import type * as React from "react"
import { AlertTriangle, Check, ChevronRight, Download } from "lucide-react"
import { ProjectAvatar } from "@/components/art/project-avatar"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { FlatGroups, Group } from "@/components/ui/group"
import { Tooltip } from "@/components/ui/tooltip"
import { useT } from "@/i18n"
import { PAGE_COLUMN } from "@/lib/layout"
import type { ViceModsBuild, ViceModsView } from "@/lib/types"
import { cn } from "@/lib/utils"
import { run } from "@/state/refresh"
import { useAlias } from "@/state/snapshot"
import { allProjects, useStore } from "@/state/store"
import { PresetsPage } from "./mods-presets"
import { choosable, openApp, ownSaves, PresetSelect, ProblemButton, problemLine, StepButton, stepLine, useViceMods, type ViceMods } from "./vicemods"

/** Every page's column (lib/layout.ts); the presets page's two panes use the same. */
const COLUMN = PAGE_COLUMN
const WIDE = PAGE_COLUMN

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
  const view = vice.view
  const steps = useSetupSteps(view)
  // Under the panel, the installed builds once the app is there and signed in (or can't say).
  const list = !!view && view.builds.length > 0 && (!steps || (view.installed && view.state !== "signed_out" && view.state !== "missing"))
  const wide = list && !steps && !!view?.available
  return (
    <div className="flex h-full flex-col overflow-y-auto">
      <div data-tauri-drag-region="deep" className="drag h-6 shrink-0" />
      <header className={cn(wide ? WIDE : COLUMN, "flex items-start justify-between gap-6")}>
        <div className="min-w-0">
          <h2 className="font-display text-section font-semibold text-fg">{t("library.mods.title")}</h2>
          <p className="mt-1 text-secondary text-fg-3">{t("library.mods.description")}</p>
        </div>
        {view?.available && view.installed && (
          <Button size="sm" className="mt-0.5" onClick={() => void openApp()}>
            {t("library.mods.open")}
          </Button>
        )}
      </header>
      {!view ? null : !view.available ? (
        <Elsewhere />
      ) : (
        <div className={cn(wide ? WIDE : COLUMN, "space-y-10 pt-8 pb-12")}>
          {steps && <Setup steps={steps} view={view} vice={vice} />}
          {list && steps && (
            <FlatGroups>
              <Builds view={view} vice={vice} locked onOpen={() => {}} />
            </FlatGroups>
          )}
          {list && !steps && <PresetsPage view={view} vice={vice} />}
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
function presetsKnown(view: ViceModsView): boolean {
  return view.state !== "unknown" && view.builds.some((b) => b.supports.includes("profile"))
}

/** An older Vice Mods VI, without presets: no status file, or one whose builds don't list `profile`. */
function older(view: ViceModsView): boolean {
  return view.installed && (view.state === "unknown" || (view.builds.length > 0 && !presetsKnown(view)))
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
function useSetupSteps(view: ViceModsView | null): Step[] | null {
  if (!view || !view.available) return null
  const known = view.state === "signed_out" || view.state === "ready"
  const old = older(view)
  const built = view.builds.some((b) => b.loader)
  const linked = view.builds.some((b) => b.loader && (b.step === "ready" || !!b.install))
  const steps: (Step | false)[] = [
    { id: "app", done: view.installed },
    known && { id: "signin", done: view.state === "ready" },
    old && { id: "update", done: false },
    { id: "build", done: built },
    { id: "setup", done: linked && !old },
    { id: "pick", done: false },
  ]
  const ready = view.installed && view.state === "ready" && !old && built && linked
  return ready ? null : steps.filter((s): s is Step => !!s)
}

/**
 * Until presets can be chosen: one quiet panel with the way there, line art of a build, a preset
 * and Play, then the numbered steps. Done steps are checked and muted, later ones muted; only the
 * next step has its button, the page's one primary button.
 */
function Setup({ steps, view, vice }: { steps: Step[]; view: ViceModsView; vice: ViceMods }) {
  const t = useT()
  const next = steps.find((s) => !s.done)?.id
  const tile = next === "build" ? "build" : next === "pick" ? "play" : "preset"
  return (
    <section className="rounded-lg border border-line bg-fill-1 px-10 pt-9 pb-6">
      <SetupArt current={tile} />
      <h3 className="mt-6 font-semibold text-fg text-lead">{t("library.mods.setup.title")}</h3>
      <p className="mt-1 max-w-[520px] text-body text-fg-3">{t("library.mods.setup.body")}</p>
      <ol className="mt-7 divide-y divide-line border-line border-t">
        {steps.map((step, i) => (
          <StepRow key={step.id} stepNumber={i + 1} step={step} next={step.id === next} view={view} vice={vice} />
        ))}
      </ol>
    </section>
  )
}

function StepRow({ stepNumber, step, next, view, vice }: { stepNumber: number; step: Step; next: boolean; view: ViceModsView; vice: ViceMods }) {
  const t = useT()
  const setView = useStore((state) => state.setView)
  const unplugged = useStore((state) => state.snap?.offline.find((f) => f.what === "install")?.drive)
  let label = ""
  let aside: string | null = null
  let note: string | null = null
  let button: React.ReactNode = null
  switch (step.id) {
    case "app":
      label = step.done ? t("library.mods.setup.installed") : view.install.state === "idle" || view.install.state === "failed" ? t("library.mods.setup.install") : stepLine(t, "missing", view)
      if (step.done) aside = view.version
      button = <StepButton step="missing" vice={vice} variant="primary" />
      break
    case "signin":
      label = t(step.done ? "library.mods.setup.signedIn" : "library.mods.setup.signIn")
      button = <StepButton step="signed_out" vice={vice} variant="primary" />
      break
    case "update": {
      // Version-free: the Vice Mods VI that reads presets isn't out yet (#452).
      label = t("library.mods.newer")
      note = t("library.mods.newerNote")
      const busy = view.install.state === "downloading"
      // Downloading, or its setup open: say so; else the version this PC has.
      aside = busy || view.install.state === "started" ? stepLine(t, "missing", view) : view.version && t("library.mods.setup.have", { version: view.version })
      // A newer setup on Vice Mods' host: install it over the older app, as Get Vice Mods VI does (#458).
      // Otherwise open the app.
      if (view.offer && view.offer.version !== view.version) {
        const update = () => void run(installViceMods()).then(() => vice.ask(false))
        button = (
          <Button size="sm" variant="primary" disabled={busy} onClick={update}>
            {busy ? <Spinner className="size-3.5" /> : <Download />} {t("library.mods.setup.update")}
          </Button>
        )
      } else button = <StepButton step="unknown" vice={vice} variant="primary" />
      break
    }
    case "build":
      if (!step.done && unplugged) label = t("library.mods.setup.connect", { drive: unplugged })
      else {
        label = t(step.done ? "library.mods.setup.built" : "library.mods.setup.build")
        button = (
          <Button size="sm" variant="primary" onClick={() => setView("library")}>
            {t("library.mods.setup.goBuilds")}
          </Button>
        )
      }
      break
    case "setup":
      label = t(step.done ? "library.mods.setup.linked" : "library.mods.setup.link")
      button = <StepButton step="not_linked" vice={vice} variant="primary" />
      break
    case "pick":
      label = t("library.mods.setup.pick")
      break
  }
  const failed = (step.id === "app" || step.id === "update") && next && view.install.state === "failed" ? view.install.error : null
  return (
    <li className="flex min-h-14 items-center gap-4 py-3">
      <span
        className={cn(
          "grid size-6 shrink-0 place-items-center rounded-full border text-caption tabular-nums",
          step.done ? "border-transparent text-fg-3" : next ? "border-fg-3 text-fg" : "border-line text-fg-4",
        )}
        aria-hidden
      >
        {step.done ? <Check className="size-4" strokeWidth={2.25} /> : stepNumber}
      </span>
      <div className="min-w-0 flex-1">
        <div className="flex min-w-0 items-baseline gap-3">
          <span className={cn("text-body", !note && "truncate", step.done ? "text-fg-3" : next ? "text-fg" : "text-fg-4")}>
            <span className="sr-only">{step.done ? t("library.mods.setup.done") : ""}</span>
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
function Builds({ view, vice, locked, onOpen }: { view: ViceModsView; vice: ViceMods; locked: boolean; onOpen(repo: string): void }) {
  const t = useT()
  const old = !presetsKnown(view)
  return (
    <Group title={t("library.mods.builds")}>
      {view.builds.map((build) => (
        <BuildRow key={build.repo} build={build} old={old} locked={locked} vice={vice} onOpen={() => onOpen(build.repo)} />
      ))}
    </Group>
  )
}

function BuildRow({ build, old, locked, vice, onOpen }: { build: ViceModsBuild; old: boolean; locked: boolean; vice: ViceMods; onOpen(): void }) {
  const t = useT()
  const name = useBuildName(build)
  const project = useStore((s) => (s.snap ? allProjects(s.snap).find((p) => p.repo === build.repo) : undefined))
  const alias = useAlias()
  // Like a build's own problem: the mark by the name, the line under it, and one way out.
  const problem = build.loader && !old ? build.problem : null
  const hint = !build.loader ? t("library.mods.noLoader") : old ? undefined : problem ? problemLine(t, problem) : build.step === "not_linked" ? t("library.mods.stateNotLinked") : ownSaves(t, build)
  let control: React.ReactNode = null
  if (locked) control = null
  else if (build.loader && !old && build.step === "not_linked") control = <StepButton step="not_linked" vice={vice} />
  else if (problem && problem.kind !== "preset_gone") control = <ProblemButton problem={problem} vice={vice} />
  else if (build.loader && !old && choosable(build))
    control = (
      <>
        <PresetSelect build={build} onChanged={() => vice.ask(false)} className="w-48" />
        <span className="w-16 text-secondary text-fg-3 tabular-nums">{build.preset ? t("library.mods.count", { count: build.count }) : ""}</span>
        {build.preset ? (
          <Tooltip label={t("library.mods.showMods", { preset: build.preset_name ?? "" })}>
            <Button size="icon-sm" variant="ghost" aria-label={t("library.mods.showMods", { preset: build.preset_name ?? "" })} onClick={onOpen}>
              <ChevronRight className="rtl:rotate-180" />
            </Button>
          </Tooltip>
        ) : (
          <span className="size-8" aria-hidden />
        )}
      </>
    )
  return (
    <div className={cn("flex min-h-16 items-center gap-4 py-3", !build.loader && "opacity-50")}>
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
function useBuildName(build: ViceModsBuild): string {
  const project = useStore((s) => (s.snap ? allProjects(s.snap).find((p) => p.repo === build.repo) : undefined))
  const alias = useAlias()
  return project ? alias(project).name : build.name
}
