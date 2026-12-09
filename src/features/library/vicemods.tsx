import { useCallback, useEffect, useRef, useState } from "react"
import { ArrowUpRight, Download } from "lucide-react"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Group, Row } from "@/components/ui/group"
import { Input } from "@/components/ui/input"
import { Select } from "@/components/ui/select"
import { Spinner } from "@/components/ui/spinner"
import { formatBytes, useT } from "@/i18n"
import { act, openLink } from "@/lib/api"
import { run, useStore } from "@/lib/store"
import type { Project, ViceModsBuild, ViceModsLink, ViceModsStep, ViceModsView } from "@/lib/types"

// Vice Mods VI (src-tauri/src/vice_mods.rs, vicemods_bridge.rs): the app that installs mods and
// starts larp, Darner and ReVIctory builds with them. The launcher reads where the player stands
// from the app's status file and only ever shows the one next step. A preset is one of the app's
// profiles; the launcher keeps which one each build plays with, never a mod list of its own.

type T = ReturnType<typeof useT>

export const sendLink = (link: ViceModsLink) => run({ type: "vice_mods_send", link })

/** Vice Mods VI's view, asked again while its setup downloads or opens, or while `watch` (a step the player is taking in the app). */
export function useViceMods(watch = false) {
  const [view, setView] = useState<ViceModsView | null>(null)
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined)
  const live = useRef(true)
  const watching = useRef(watch)
  watching.current = watch
  const ask = useCallback((refresh: boolean, tries = 0) => {
    clearTimeout(timer.current)
    act<ViceModsView>({ type: "vice_mods", refresh })
      .then((v) => {
        if (!live.current) return
        setView(v)
        const downloading = v.install.state === "downloading"
        const waiting = downloading || (v.install.state === "started" && !v.installed) || watching.current
        if (waiting && tries < 600) timer.current = setTimeout(() => ask(false, tries + 1), downloading ? 700 : 2000)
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

/** The step's one line, for a build (`name`) or none. */
export function stepLine(t: T, step: ViceModsStep, name: string | null, view?: ViceModsView | null): string {
  if (view && !view.available) return t("library.mods.vice.windowsOnly")
  if (step === "missing" && view?.install.state === "downloading")
    return t("library.mods.vice.downloading", { percent: Math.floor((view.install.got / Math.max(view.install.total, 1)) * 100) })
  if (step === "missing" && view?.install.state === "started") return t("library.mods.vice.started")
  switch (step) {
    case "missing":
      return t("library.mods.vice.stateMissing")
    case "signed_out":
      return t("library.mods.vice.stateSignedOut")
    case "not_linked":
      return t("library.mods.vice.stateNotLinked", { build: name ?? "" })
    case "unknown":
      return t("library.mods.vice.stateUnknown")
    case "ready":
      return ""
  }
}

/**
 * The step's one button: Get Vice Mods VI (its setup, after a question), Open Vice Mods VI, or
 * Set up in Vice Mods VI (its Game installs, which list the launcher's builds).
 */
export function StepButton({ step, vice, size = "sm" }: { step: ViceModsStep; vice: ViceMods | null; size?: "sm" | "md" }) {
  const t = useT()
  const [asking, setAsking] = useState(false)
  const v = vice?.view
  if (v && !v.available) return null
  if (step === "ready") return null
  if (step === "missing") {
    const busy = v?.install.state === "downloading"
    return (
      <>
        <Button size={size} disabled={busy} onClick={() => (v?.offer ? setAsking(true) : openLink(v?.download_page ?? "https://vicemods6.com/download"))}>
          {busy ? <Spinner className="size-3.5" /> : <Download />} {t("library.mods.vice.get")}
        </Button>
        {asking && v?.offer && vice && <GetDialog view={v} onClose={() => setAsking(false)} onStart={() => void run({ type: "vice_mods_install" }).then(() => vice.ask(false))} />}
      </>
    )
  }
  if (step === "not_linked")
    return (
      <Button size={size} onClick={() => void sendLink({ kind: "detect" }).then(() => vice?.ask(false))}>
        {t("library.mods.vice.setUp")}
      </Button>
    )
  return (
    <Button size={size} onClick={() => void run({ type: "vice_mods_open" }).then(() => vice?.ask(false))}>
      {t("library.mods.vice.open")}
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
      title={t("library.mods.vice.confirm.title")}
      description={t("library.mods.vice.confirm.body", { version: view.offer.version, size: formatBytes(view.offer.size) })}
      footer={
        <>
          <Button
            variant="primary"
            onClick={() => {
              onClose()
              onStart()
            }}
          >
            <Download /> {t("library.mods.vice.confirm.install")}
          </Button>
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
        </>
      }
    >
      <p className="text-secondary text-fg-3">{t("library.mods.vice.confirm.note")}</p>
      <Button size="sm" variant="ghost" className="-ms-3 mt-2 text-fg-3" onClick={() => openLink(view.download_page)}>
        {t("library.mods.vice.confirm.page")} <ArrowUpRight />
      </Button>
    </Dialog>
  )
}

/** "Driving · 5" for a build with a preset, else null (None). */
export function presetLabel(b: ViceModsBuild | null | undefined): string | null {
  return b?.preset_name ? `${b.preset_name} · ${b.count}` : null
}

const NONE = "__none"
const NEW = "__new"
const IMPORT = "__import"

/** The Preset dropdown: None (no mods), the presets, New preset… and Import a preset code…. */
export function PresetSelect({ build, onChanged, className }: { build: ViceModsBuild; onChanged?(): void; className?: string }) {
  const t = useT()
  const [naming, setNaming] = useState(false)
  const options = [
    { value: NONE, label: t("library.mods.vice.presetNone") },
    ...build.presets.map((p) => ({ value: p.id, label: p.name })),
    ...(build.install && build.supports.includes("profile/new") ? [{ value: NEW, label: t("library.mods.vice.presetNew") }] : []),
    ...(build.install && build.supports.includes("profile/import") ? [{ value: IMPORT, label: t("library.mods.vice.presetImport") }] : []),
  ]
  const choose = (value: string) => {
    if (value === NEW) setNaming(true)
    else if (value === IMPORT && build.install) void sendLink({ kind: "profile_import", install: build.install }).then(onChanged)
    else void run({ type: "vice_mods_preset", repo: build.repo, preset: value === NONE ? null : value }).then(onChanged)
  }
  return (
    <>
      <Select label={t("library.mods.vice.preset")} value={build.preset ?? NONE} options={options} onChange={choose} className={className} />
      {naming && build.install && <NewPresetDialog install={build.install} onClose={() => setNaming(false)} onDone={onChanged} />}
    </>
  )
}

/** Asks for the new preset's name; Vice Mods VI makes it (its names' rules) and shows it. */
function NewPresetDialog({ install, onClose, onDone }: { install: string; onClose(): void; onDone?(): void }) {
  const t = useT()
  const [name, setName] = useState("")
  const clean = name.trim()
  const create = () => {
    if (!clean) return
    onClose()
    void sendLink({ kind: "profile_new", install, name: clean }).then(onDone)
  }
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={t("library.mods.vice.newTitle")}
      description={t("library.mods.vice.newBody")}
      footer={
        <>
          <Button variant="primary" disabled={!clean} onClick={create}>
            {t("library.mods.vice.newCreate")}
          </Button>
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
        </>
      }
    >
      <Input
        aria-label={t("library.mods.vice.newName")}
        placeholder={t("library.mods.vice.newName")}
        value={name}
        maxLength={64}
        onChange={(e) => setName(e.target.value)}
        onKeyDown={(e) => e.key === "Enter" && create()}
      />
    </Dialog>
  )
}

/**
 * The build page's Mods row (Overview): the build's preset, None meaning the launcher's own clean
 * Play. While Vice Mods VI isn't ready, the row holds that one step instead. Nothing for a build
 * no loader starts, or for an older Vice Mods VI that lists no presets.
 */
export function OverviewMods({ project: p }: { project: Project }) {
  const b = p.vicemods
  if (!b || !b.loader || b.step === "unknown" || (b.step === "ready" && !b.presets_known)) return null
  return <OverviewModsRow build={b} />
}

function OverviewModsRow({ build: b }: { build: ViceModsBuild }) {
  const t = useT()
  const ready = b.step === "ready"
  const vice = useViceMods(!ready)
  return (
    <Group title={t("library.mods.vice.row")}>
      <Row label={t("library.mods.vice.preset")} hint={ready ? ownSaves(t, b) : stepLine(t, b.step, b.name, vice.view)}>
        {ready ? <PresetSelect build={b} /> : <StepButton step={b.step} vice={vice} />}
      </Row>
    </Group>
  )
}

/** Said once on the build's Mods row when modded Play can't share the launcher's saves. */
function ownSaves(t: T, b: ViceModsBuild): string | undefined {
  if (b.own_saves === "one_drive") return t("library.mods.vice.ownSavesOneDrive")
  if (b.own_saves === "link") return t("library.mods.vice.ownSavesLink")
  return undefined
}

/** Play with a preset while signed out of Vice Mods VI: the sign-in step instead of a failed start. */
export function SignInDialog({ repo, onClose }: { repo: string; onClose(): void }) {
  const t = useT()
  const p = useStore((s) => s.snap && [...s.snap.list.items, ...s.snap.custom].find((x) => x.repo === repo))
  const b = p?.vicemods
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={t("library.mods.vice.signInTitle")}
      description={t("library.mods.vice.signInBody", { build: b?.name ?? repo, preset: b?.preset_name ?? "" })}
      footer={
        <>
          <Button
            variant="primary"
            onClick={() => {
              onClose()
              void run({ type: "vice_mods_open" })
            }}
          >
            {t("library.mods.vice.open")}
          </Button>
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
        </>
      }
    />
  )
}
