// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useCallback, useEffect, useRef, useState } from "react"
import { ArrowUpRight, Download } from "lucide-react"
import { openLink } from "@/api/links"
import { getViceMods, installViceMods, openViceMods, sendViceModsLink, setViceModsPreset } from "@/api/mods"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Group, Row } from "@/components/ui/group"
import { Input } from "@/components/ui/input"
import { Select } from "@/components/ui/select"
import { Spinner } from "@/components/ui/spinner"
import { formatBytes, useT } from "@/i18n"
import type { Project, ViceModsBuild, ViceModsLink, ViceModsProblem, ViceModsStep, ViceModsView } from "@/lib/types"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/** How many times the app's state is asked for again while it installs. */
const MAX_POLLS = 600
/** How often the app's state is asked for while it downloads, in milliseconds. */
const DOWNLOAD_POLL_MS = 700
/** How often the app's state is asked for while it installs or is watched, in milliseconds. */
const INSTALL_POLL_MS = 2500
/** A whole, in %. */
const PERCENT = 100

// Vice Mods VI (src-tauri/src/vice_mods.rs, vicemods_bridge.rs): the app that installs mods and
// starts larp, ReVIctory and VODKA builds with them. The launcher reads where the player stands
// from the app's status file and only ever shows the one next step. A preset is one of the app's
// profiles; the launcher keeps which one each build plays with, never a mod list of its own.

type T = ReturnType<typeof useT>

export const sendLink = (link: ViceModsLink) => run(sendViceModsLink(link))
export const openApp = () => run(openViceMods())

/**
 * Vice Mods VI's view, asked again while its setup downloads or opens, or while `watch` (the
 * Mods tab is open, or the player is taking a step in the app): the status file changes there.
 */
export function useViceMods(watch = false) {
  const [view, setView] = useState<ViceModsView | null>(null)
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined)
  const live = useRef(true)
  const watching = useRef(watch)
  watching.current = watch
  const ask = useCallback((refresh: boolean, tries = 0) => {
    clearTimeout(timer.current)
    getViceMods(refresh)
      .then((loaded) => {
        if (!live.current) return
        setView(loaded)
        const downloading = loaded.install.state === "downloading"
        const waiting = downloading || (loaded.install.state === "started" && !loaded.installed) || watching.current
        if (waiting && tries < MAX_POLLS) timer.current = setTimeout(() => ask(false, tries + 1), downloading ? DOWNLOAD_POLL_MS : INSTALL_POLL_MS)
      })
      .catch(() => {})
  }, [])
  useEffect(() => {
    live.current = true
    ask(false)
    return () => {
      live.current = false
      clearTimeout(timer.current)
    }
  }, [ask])
  useEffect(() => {
    if (watch) ask(false)
  }, [watch, ask])
  return { view, ask }
}

export type ViceMods = ReturnType<typeof useViceMods>

/** What a build's problem in Vice Mods VI means for the player, and the step that fixes it there. */
export function problemLine(t: T, problem: ViceModsProblem): string {
  switch (problem.kind) {
    case "folder_missing":
      return t("library.mods.problemFolder", { folder: problem.folder })
    case "no_loader":
      return t("library.mods.problemLoader")
    case "moved":
      return t("library.mods.problemMoved")
    case "preset_gone":
      return t("library.mods.problemPreset")
  }
}

/** The button for a problem: set the build up again, or open the app. A gone preset has none: its dropdown is the way out. */
export function ProblemButton({ problem, vice }: { problem: ViceModsProblem; vice: ViceMods }) {
  if (problem.kind === "preset_gone") return null
  // "not_linked" is Set up in Vice Mods VI; any other step is Open Vice Mods VI.
  return <StepButton step={problem.kind === "moved" ? "signed_out" : "not_linked"} vice={vice} />
}

/** The one line for a step that isn't Ready: the app missing (or its setup on the way), signed out, or the build not set up. */
export function stepLine(t: T, step: ViceModsStep, view?: ViceModsView | null): string {
  if (view && !view.available) return t("library.mods.windowsOnly")
  if (step === "missing" && view?.install.state === "downloading")
    return t("library.mods.downloading", { percent: Math.floor((view.install.got / Math.max(view.install.total, 1)) * PERCENT) })
  if (step === "missing" && view?.install.state === "started") return t("library.mods.started")
  switch (step) {
    case "missing":
      return t("library.mods.stateMissing")
    case "signed_out":
      return t("library.mods.stateSignedOut")
    case "not_linked":
      return t("library.mods.stateNotLinked")
    case "unknown":
      return t("library.mods.newer")
    case "ready":
      return ""
  }
}

/**
 * The step's one button: Get Vice Mods VI (its setup, after a question), Open Vice Mods VI, or
 * Set up in Vice Mods VI (its Game installs, which list the launcher's builds).
 */
export function StepButton({ step, vice, variant }: { step: ViceModsStep; vice: ViceMods | null; variant?: "primary" | "secondary" }) {
  const t = useT()
  const [asking, setAsking] = useState(false)
  const view = vice?.view
  if (view && !view.available) return null
  if (step === "ready") return null
  if (step === "missing") {
    const busy = view?.install.state === "downloading"
    return (
      <>
        <Button size="sm" variant={variant} disabled={busy} onClick={() => (view?.offer ? setAsking(true) : openLink(view?.download_page ?? "https://vicemods6.com/download"))}>
          {busy ? <Spinner className="size-3.5" /> : <Download />} {t("library.mods.get")}
        </Button>
        {asking && view?.offer && vice && <GetDialog view={view} onClose={() => setAsking(false)} onStart={() => void run(installViceMods()).then(() => vice.ask(false))} />}
      </>
    )
  }
  if (step === "not_linked")
    return (
      <Button size="sm" variant={variant} onClick={() => void sendLink({ kind: "detect" }).then(() => vice?.ask(false))}>
        {t("library.mods.setUp")}
      </Button>
    )
  return (
    <Button size="sm" variant={variant} onClick={() => void openApp().then(() => vice?.ask(false))}>
      {t("library.mods.open")}
    </Button>
  )
}

/** The question before the launcher downloads and starts Vice Mods VI's setup. */
function GetDialog({ view, onClose, onStart }: { view: ViceModsView; onClose(): void; onStart(): void }) {
  const t = useT()
  if (!view.offer) return null
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={t("library.mods.confirm.title")}
      description={t("library.mods.confirm.body", { version: view.offer.version, size: formatBytes(view.offer.size) })}
      footer={
        <>
          <Button
            variant="primary"
            onClick={() => {
              onClose()
              onStart()
            }}
          >
            <Download /> {t("library.mods.confirm.install")}
          </Button>
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
        </>
      }
    >
      <p className="text-secondary text-fg-3">{t("library.mods.confirm.note")}</p>
      <Button size="sm" variant="ghost" className="-ms-3 mt-2 text-fg-3" onClick={() => openLink(view.download_page)}>
        {t("library.mods.confirm.page")} <ArrowUpRight />
      </Button>
    </Dialog>
  )
}

/** The build can choose a preset here: a loader starts it, it is set up in the app, and the app lists presets. */
export function choosable(build: ViceModsBuild): boolean {
  return build.loader && build.step === "ready" && build.presets_known
}

const NONE = "__none"

/** The preset dropdown: None (clean Play) and the presets of the build's game folder in Vice Mods VI. */
export function PresetSelect({ build, onChanged, className }: { build: ViceModsBuild; onChanged?(): void; className?: string }) {
  const t = useT()
  const options = [{ value: NONE, label: t("library.mods.presetNone") }, ...build.presets.map((p) => ({ value: p.id, label: p.name }))]
  return (
    <Select
      label={t("library.mods.presetFor", { build: build.name })}
      value={build.preset ?? NONE}
      options={options}
      onChange={(value) => void run(setViceModsPreset(build.repo, value === NONE ? null : value)).then(onChanged)}
      className={className}
    />
  )
}

/**
 * Asks for the new preset's name, and its game folder when the builds are in several; Vice Mods
 * VI makes it (its names' rules) and shows it.
 */
export function NewPresetDialog({ folders, onClose, onDone }: { folders: { install: string; label: string }[]; onClose(): void; onDone?(): void }) {
  const t = useT()
  const [name, setName] = useState("")
  const [install, setInstall] = useState(folders[0]?.install ?? "")
  const clean = name.trim()
  const create = () => {
    if (!clean || !install) return
    onClose()
    void sendLink({ kind: "profile_new", install, name: clean }).then(onDone)
  }
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={t("library.mods.newTitle")}
      description={t("library.mods.newBody")}
      footer={
        <>
          <Button variant="primary" disabled={!clean} onClick={create}>
            {t("library.mods.newCreate")}
          </Button>
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
        </>
      }
    >
      <div className="space-y-3">
        <Input
          autoFocus
          aria-label={t("library.mods.newName")}
          placeholder={t("library.mods.newName")}
          value={name}
          maxLength={64}
          onChange={(e) => setName(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && create()}
        />
        {folders.length > 1 && (
          <Select label={t("library.mods.newFolder")} value={install} options={folders.map((f) => ({ value: f.install, label: f.label }))} onChange={setInstall} className="w-full" />
        )}
      </div>
    </Dialog>
  )
}

/**
 * The build page's Mods row (Overview): the build's preset, None meaning the launcher's own clean
 * Play. While Vice Mods VI isn't ready, the row holds that one step instead. Nothing for a build
 * no loader starts, or for an older Vice Mods VI that lists no presets.
 */
export function OverviewMods({ project }: { project: Project }) {
  const build = project.vicemods
  if (!build || !build.loader || build.step === "unknown" || (build.step === "ready" && !build.presets_known)) return null
  return <OverviewModsRow build={build} />
}

function OverviewModsRow({ build }: { build: ViceModsBuild }) {
  const t = useT()
  const ready = build.step === "ready"
  const vice = useViceMods(!ready)
  return (
    <Group title={t("library.mods.title")}>
      <Row label={t("library.mods.preset")} hint={ready ? ownSaves(t, build) : stepLine(t, build.step, vice.view)}>
        {ready ? <PresetSelect build={build} /> : <StepButton step={build.step} vice={vice} />}
      </Row>
    </Group>
  )
}

/** Said on the build's Mods row when modded Play can't share the launcher's saves. */
export function ownSaves(t: T, build: ViceModsBuild): string | undefined {
  if (build.own_saves === "one_drive") return t("library.mods.ownSavesOneDrive")
  if (build.own_saves === "link") return t("library.mods.ownSavesLink")
  return undefined
}

/** Play with a preset while signed out of Vice Mods VI: the sign-in step instead of a failed start. */
export function SignInDialog({ repo, onClose }: { repo: string; onClose(): void }) {
  const t = useT()
  const project = useStore((s) => s.snap && [...s.snap.list.items, ...s.snap.custom].find((x) => x.repo === repo))
  const build = project?.vicemods
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={t("library.mods.signInTitle")}
      description={t("library.mods.signInBody", { build: build?.name ?? repo, preset: build?.preset_name ?? "" })}
      footer={
        <>
          <Button
            variant="primary"
            onClick={() => {
              onClose()
              void openApp()
            }}
          >
            {t("library.mods.open")}
          </Button>
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
        </>
      }
    />
  )
}
