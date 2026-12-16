// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { AlertTriangle, Check, CheckCircle2, Download, FileArchive, FolderOpen, Link2, ListOrdered, MoreHorizontal, Plus, Search, Star, Trash2 } from "lucide-react"
import { useEffect, useState } from "react"
import { toast } from "sonner"
import { pickFile, pickFolder, saveFile } from "@/api/dialogs"
import { findGameFiles, installTools, setGameDir } from "@/api/fix"
import { uninstallProject } from "@/api/install"
import { addDownload, addRepoLink, dismissImportError, importBuildZip, probeLink } from "@/api/library"
import { confirmPreset, startWithSave } from "@/api/play"
import { deleteSave, exportSave, getSavesList, importSaveZip, saveCheckpoint } from "@/api/saves"
import { confirmMove } from "@/api/settings"
import { openFolder } from "@/api/system"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "@/components/ui/menu"
import { Segmented } from "@/components/ui/segmented"
import { Spinner } from "@/components/ui/spinner"
import { Tooltip } from "@/components/ui/tooltip"
import { startPlay } from "@/features/library/primary-action"
import { UpdateWarningDialog } from "@/features/library/update-button"
import { SignInDialog } from "@/features/library/vicemods"
import { ResponsibilityDialog } from "@/features/shared/responsibility"
import { formatList, useT } from "@/i18n"
import { hideHome } from "@/lib/format"
import { allProjects, run, useAlias, useStore } from "@/lib/store"
import type { DownloadFile, LinkProbe, PlayChoice, SaveOption, SavesList } from "@/lib/types"
import { cn } from "@/lib/utils"
import { BulkDialog } from "./bulk-dialog"
import { adoptPicked, besideInstall, emptyFound, FoundBuilds, type FoundState, scanFolder, useScanOnOpen } from "./found-builds"
import { LicensesDialog } from "./licenses-dialog"
import { NoticeDialog } from "./notice-dialog"
import { chooseXboxFolder, SaveBackupsDialog, SaveImportDialog } from "./save-import"
import { SaveSlotsDialog, SaveTransferDialog } from "./save-transfer"
import { requestInstall, TrustDialog } from "./trust-dialog"

/** Every dialog, opened from the store or by the launcher itself (a failed import, a move). */
export function Dialogs() {
  const dialog = useStore((s) => s.dialog)
  const open = useStore((s) => s.open)
  const ready = useStore((s) => s.snap !== null)
  const close = () => open(null)
  if (!ready) return null
  return (
    <>
      <ImportDialog open={dialog?.kind === "import"} folder={dialog?.kind === "import" ? dialog.folder : undefined} local={dialog?.kind === "import" && !!dialog.local} onClose={close} />
      {dialog?.kind === "uninstall" && <UninstallDialog repo={dialog.repo} onClose={close} />}
      {dialog?.kind === "update" && <UpdateWarningDialog repo={dialog.repo} onClose={close} />}
      {dialog?.kind === "bulk" && <BulkDialog action={dialog.action} repos={dialog.repos} onClose={close} />}
      {dialog?.kind === "setup" && <SetupDialog repo={dialog.repo} onClose={close} />}
      {dialog?.kind === "trust" && <TrustDialog repo={dialog.repo} onClose={close} />}
      {dialog?.kind === "saves" && <SavesDialog repo={dialog.repo} onClose={close} />}
      {dialog?.kind === "presets" && <PresetsDialog repo={dialog.repo} choice={dialog.choice} onClose={close} />}
      {dialog?.kind === "vicemods_signin" && <SignInDialog repo={dialog.repo} onClose={close} />}
      <MoveDialog />
      <ImportErrorDialog />
      <NoticeDialog />
      {dialog?.kind === "licenses" && <LicensesDialog onClose={close} />}
    </>
  )
}

function ImportDialog({ open, folder, local: onlyHere, onClose }: { open: boolean; folder?: string; local?: boolean; onClose(): void }) {
  const t = useT()
  // Your own build (a link or a ZIP) needs Developer mode; otherwise only builds already on this PC.
  const developer = useStore((s) => !!s.snap?.settings.developer.on)
  const local = onlyHere || !developer
  const busy = useStore((s) => s.snap!.job.running)
  const [mode, setMode] = useState<"link" | "zip" | "found">("link")
  // On this PC: builds already here, found in a folder and used where they are.
  const [found, setFound] = useState<FoundState>(emptyFound)
  const [adopting, setAdopting] = useState(false)
  const [askAdopt, setAskAdopt] = useState(false)
  useEffect(() => {
    if (open && (folder || local)) setMode("found")
    if (!open) setFound(emptyFound())
  }, [open, folder, local])
  useScanOnOpen(open, folder, setFound)
  // On this PC with no folder yet: look first beside the launcher's own install folder, where the
  // player keeps builds when they chose that folder themselves.
  const home = useStore((s) => besideInstall(s.snap?.settings.workspace, s.snap?.settings.install_dir_custom))
  useEffect(() => {
    if (open && mode === "found" && home && !found.folder && !found.scanning) void scanFolder(home, setFound)
  }, [open, mode, home, found.folder, found.scanning])
  const chooseFolder = async () => {
    const path = await pickFolder(t("dialogs.found.pick"))
    if (path) void scanFolder(path, setFound)
  }
  const adopt = async () => {
    setAdopting(true)
    try {
      if (await adoptPicked(found, setFound, t)) onClose()
    } catch (e) {
      setFound((s) => ({ ...s, error: String(e) }))
    } finally {
      setAdopting(false)
    }
  }
  // These builds run code on this PC too: the same one-time question as a repo or a ZIP.
  const confirmAdopt = () => (acknowledged.includes("import-repo") ? void adopt() : (setAskAdopt(true), setAskImport(true)))
  const [link, setLink] = useState("")
  const [error, setError] = useState<string | null>(null)
  // A download link's files, once the link was looked at; `picked` is the one to add.
  const [offer, setOffer] = useState<Extract<LinkProbe, { kind: "download" }> | null>(null)
  const [picked, setPicked] = useState<number | null>(null)
  const [checking, setChecking] = useState(false)
  useEffect(() => {
    if (open) {
      setLink("")
      setError(null)
      setOffer(null)
      setPicked(null)
    }
  }, [open])
  const acknowledged = useStore((s) => s.snap!.settings.acknowledged)
  const [askImport, setAskImport] = useState(false)
  const add = async () => {
    try {
      if (offer) {
        const file = picked === null ? null : offer.files[picked]
        if (!file) return
        await addDownload(offer.link, file.key ?? file.name, offer.name)
        toast.success(t("dialogs.import.downloading", { name: file.name }))
      } else {
        await addRepoLink(link)
        toast.success(t("dialogs.import.added"))
      }
      onClose()
    } catch (e) {
      setError(String(e))
    }
  }
  // The first repo import asks the player to take responsibility; later ones go straight through.
  const confirm = () => (acknowledged.includes("import-repo") ? void add() : setAskImport(true))
  // The link is looked at first: a download shows its files before anything is added.
  const submit = async () => {
    if (offer) return confirm()
    setChecking(true)
    setError(null)
    try {
      const found = await probeLink(link.trim())
      if (found.kind === "download") {
        setOffer(found)
        setPicked(found.chosen)
      } else confirm()
    } catch (e) {
      setError(String(e))
    } finally {
      setChecking(false)
    }
  }
  const [zipPath, setZipPath] = useState<string | null>(null)
  const importZip = (path: string) => {
    void run(importBuildZip(path))
    onClose()
  }
  return (
    <>
    <Dialog
      open={open}
      onOpenChange={(o) => !o && onClose()}
      title={local ? t("dialogs.found.tab") : t("dialogs.import.title")}
      description={local ? undefined : t("dialogs.import.description")}
      footer={
        mode === "found" ? (
          <>
            {found.found && found.found.length > 0 && !found.scanning ? (
              <Button variant="primary" disabled={found.picked.size === 0 || adopting} onClick={confirmAdopt}>
                {adopting ? <Spinner /> : <Plus />} {t("dialogs.found.add", { count: found.picked.size })}
              </Button>
            ) : (
              <Button variant="primary" disabled={found.scanning} onClick={() => void chooseFolder()}>
                <FolderOpen /> {t("dialogs.found.choose")}
              </Button>
            )}
            {found.found && found.found.length > 0 && !found.scanning && (
              <Button onClick={() => void chooseFolder()}>{t("dialogs.found.another")}</Button>
            )}
            <Button variant="ghost" onClick={onClose}>{t("common.cancel")}</Button>
          </>
        ) : mode === "link" ? (
          <>
            {offer ? (
              <Button variant="primary" disabled={picked === null || busy} onClick={() => void submit()}><Download /> {t("dialogs.import.download")}</Button>
            ) : (
              <Button variant="primary" disabled={!link.trim() || checking} onClick={() => void submit()}>
                {checking ? <Spinner /> : <Plus />} {checking ? t("dialogs.import.checking") : t("dialogs.import.add")}
              </Button>
            )}
            <Button variant="ghost" onClick={onClose}>{t("common.cancel")}</Button>
          </>
        ) : (
          <>
            <Button
              variant="primary"
              disabled={busy}
              onClick={async () => {
                const path = await pickFile(t("dialogs.import.pickZip"), [{ name: t("dialogs.import.zip"), extensions: ["zip"] }])
                if (!path) return
                // A ZIP holds a program that runs on this PC, so it gets the same warning as a repo.
                if (acknowledged.includes("import-repo")) importZip(path)
                else {
                  setZipPath(path)
                  setAskImport(true)
                }
              }}
            >
              <FileArchive /> {t("dialogs.import.chooseZip")}
            </Button>
            <Button variant="ghost" onClick={onClose}>{t("common.cancel")}</Button>
          </>
        )
      }
    >
      {!local && <Segmented
        label={t("dialogs.import.what")}
        className="flex w-full"
        value={mode}
        options={[{ value: "link", label: t("dialogs.import.link") }, { value: "zip", label: t("dialogs.import.zip") }, { value: "found", label: t("dialogs.found.tab") }] as const}
        onChange={(v) => setMode(v)}
      />}
      {mode === "link" ? (
        <div className="mt-5 space-y-2">
          <label className="relative block">
            <Link2 className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-fg-4" />
            <Input
              autoFocus
              dir="ltr"
              value={link}
              onChange={(e) => {
                setLink(e.target.value)
                setError(null)
                setOffer(null)
                setPicked(null)
              }}
              onKeyDown={(e) => e.key === "Enter" && link.trim() && !checking && void submit()}
              // i18n-ignore: an example address
              placeholder="https://github.com/owner/project"
              aria-label={t("dialogs.import.link")}
              className="h-10 pl-9"
            />
          </label>
          {error && <p className="text-secondary text-bad">{error}</p>}
          {offer ? <DownloadOffer offer={offer} picked={picked} onPick={setPicked} /> : <p className="text-caption text-fg-3">{t("dialogs.import.hosts")}</p>}
        </div>
      ) : mode === "zip" ? (
        <p className="mt-5 text-body text-fg-2">{t("dialogs.import.zipHint")}</p>
      ) : (
        <FoundBuilds state={found} set={setFound} />
      )}
      <div className="mt-5 flex items-start gap-3 rounded-lg border border-warn/20 bg-warn/8 px-3.5 py-3">
        <AlertTriangle className="mt-0.5 size-4 shrink-0 text-warn" />
        <p className="text-secondary text-fg-2">{t("dialogs.import.trust")}</p>
      </div>
    </Dialog>
    <ResponsibilityDialog
      open={askImport}
      onOpenChange={(open) => {
        setAskImport(open)
        if (!open) {
          setZipPath(null)
          setAskAdopt(false)
        }
      }}
      id="import-repo"
      onAccept={() => {
        const pending = zipPath
        setZipPath(null)
        if (askAdopt) {
          setAskAdopt(false)
          void adopt()
        } else if (pending) importZip(pending)
        else void add()
      }}
    />
    </>
  )
}

const CLUE_WEIGHT = { dll: 6, program: 5, cargo: 4, name: 3, key: 3, text: 2 } as const

/** Why a file looks made for one card maker: its strongest clue for the maker it leans to. */
function FileReason({ file }: { file: DownloadFile }) {
  const t = useT()
  if (file.extra) return <>{t("dialogs.import.helper")}</>
  const score = { nvidia: 0, amd: 0, intel: 0 }
  for (const clue of file.clues) score[clue.vendor] += CLUE_WEIGHT[clue.kind]
  const ranked = (Object.keys(score) as (keyof typeof score)[]).sort((a, b) => score[b] - score[a])
  const top = ranked[0]
  if (score[top] === 0) return <>{t("dialogs.import.noMaker")}</>
  if (score[top] === score[ranked[1]]) return <>{t("dialogs.import.severalMakers")}</>
  const clue = file.clues.filter((c) => c.vendor === top).sort((a, b) => CLUE_WEIGHT[b.kind] - CLUE_WEIGHT[a.kind])[0]
  return <>{t(`dialogs.import.why.${clue.kind}`, { maker: t(`dialogs.import.makers.${top}`), detail: clue.detail })}</>
}

/** What a download link offers: its name and version, and its files to choose from. */
function DownloadOffer({ offer, picked, onPick }: { offer: Extract<LinkProbe, { kind: "download" }>; picked: number | null; onPick(index: number): void }) {
  const t = useT()
  const note =
    offer.decision === "matched" && offer.vendor
      ? t("dialogs.import.matched", { maker: t(`dialogs.import.makers.${offer.vendor}`) })
      : offer.decision === "neutral"
        ? t("dialogs.import.neutral")
        : offer.decision === "unsure"
          ? t("dialogs.import.unsure")
          : offer.decision === "system"
            ? t("dialogs.import.system")
            : null
  // A file made for another card maker can still be added, with a plain warning.
  const file = picked === null ? null : offer.files[picked]
  const offVendor = file?.leans && offer.vendor && file.leans !== offer.vendor ? { file: file.leans, pc: offer.vendor } : null
  return (
    <div className="pt-1">
      <p className="text-body font-medium text-fg">{offer.name}</p>
      <p className="text-caption text-fg-3">
        {offer.version ? t("dialogs.import.from", { host: offer.host, version: offer.version }) : offer.host}
      </p>
      <div role="radiogroup" aria-label={t("dialogs.import.files")} className="mt-3 divide-y divide-line rounded-lg border border-line bg-fill-1">
        {offer.files.map((file, index) => (
          <button
            key={file.url}
            type="button"
            role="radio"
            aria-checked={picked === index}
            onClick={() => onPick(index)}
            className={cn(
              "flex w-full items-start gap-3 px-3 py-2.5 text-start transition-colors duration-150 first:rounded-t-lg last:rounded-b-lg hover:bg-fill-2 focus-visible:outline-none focus-visible:shadow-[inset_0_0_0_2px_var(--color-focus)]",
              picked === index && "bg-fill-2",
            )}
          >
            <span className={cn("mt-0.5 flex size-4 shrink-0 items-center justify-center rounded-full border", picked === index ? "border-accent bg-accent" : "border-line-2")}>
              {picked === index && <Check className="size-3 text-white" strokeWidth={3} />}
            </span>
            <span className="min-w-0 flex-1">
              <span className="block truncate font-mono text-secondary text-fg">{file.name}</span>
              <span className="block text-caption text-fg-3">
                <FileReason file={file} />
              </span>
            </span>
            <span className="shrink-0 text-caption text-fg-3 tabular-nums">
              {t(`dialogs.import.format.${file.format}`)}
              {file.size !== null && <> · {t("dialogs.import.size", { mb: Math.max(1, Math.round(file.size / 1048576)) })}</>}
            </span>
          </button>
        ))}
      </div>
      {note && <p className="mt-2 text-caption text-fg-3">{note}</p>}
      {offVendor && (
        <p className="mt-2 flex items-center gap-1.5 text-caption text-warn">
          <AlertTriangle className="size-3.5 shrink-0" />
          {t("dialogs.import.offVendor", { maker: t(`dialogs.import.makers.${offVendor.file}`), pc: t(`dialogs.import.makers.${offVendor.pc}`) })}
        </p>
      )}
    </div>
  )
}

function UninstallDialog({ repo, onClose }: { repo: string; onClose(): void }) {
  const t = useT()
  const snap = useStore((s) => s.snap)!
  const alias = useAlias()
  const p = allProjects(snap).find((q) => q.repo === repo)
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={p ? t("dialogs.uninstall.title", { name: alias(p).name }) : t("dialogs.uninstall.titleUnknown")}
      description={t("dialogs.uninstall.description")}
      footer={
        <>
          <Button variant="danger-solid" onClick={() => { void run(uninstallProject(repo)); onClose() }}><Trash2 /> {t("common.uninstall")}</Button>
          <Button variant="ghost" onClick={onClose}>{t("common.cancel")}</Button>
        </>
      }
    />
  )
}

function MoveDialog() {
  const t = useT()
  const pending = useStore((s) => s.snap!.pending_move)
  if (!pending) return null
  const answer = (a: "move" | "keep" | "cancel") => void run(confirmMove(a))
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && answer("cancel")}
      title={t("dialogs.move.title")}
      description={t("dialogs.move.description")}
      footer={
        <>
          <Button variant="primary" onClick={() => answer("move")}>{t("dialogs.move.move")}</Button>
          <Button onClick={() => answer("keep")}>{t("dialogs.move.keep")}</Button>
          <Button variant="ghost" onClick={() => answer("cancel")}>{t("common.cancel")}</Button>
        </>
      }
    >
      <dl className="space-y-2 rounded-lg border border-line bg-fill-1 p-3 font-mono text-caption">
        <div className="flex gap-3"><dt className="w-10 text-fg-3">{t("dialogs.move.from")}</dt><dd className="break-all text-fg-2">{pending[0]}</dd></div>
        <div className="flex gap-3"><dt className="w-10 text-fg-3">{t("dialogs.move.to")}</dt><dd className="break-all text-fg">{pending[1]}</dd></div>
      </dl>
    </Dialog>
  )
}

function ImportErrorDialog() {
  const t = useT()
  const error = useStore((s) => s.snap!.job.import_error)
  if (!error) return null
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && void run(dismissImportError())}
      title={t("dialogs.importError")}
      description={error}
      footer={<Button variant="primary" onClick={() => void run(dismissImportError())}>{t("common.ok")}</Button>}
    />
  )
}

/** Everything a project needs before Install or Play, each with its fix, in order. */
function SetupDialog({ repo, onClose }: { repo: string; onClose(): void }) {
  const t = useT()
  const snap = useStore((s) => s.snap)!
  const alias = useAlias()
  const p = allProjects(snap).find((q) => q.repo === repo)
  if (!p) return null
  const tools = snap.tools
  const toolsBusy = snap.job.running && !snap.job.repo
  const needTools = !p.installed && p.kind === "git"
  const needFiles = !p.standalone
  const toolsOk = !needTools || !!tools?.ready
  const filesOk = !needFiles || snap.files.ok
  const ready = toolsOk && filesOk
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      eyebrow={alias(p).name}
      title={p.installed ? t("dialogs.setup.titlePlay") : t("dialogs.setup.titleInstall")}
      description={ready ? t("dialogs.setup.ready") : t("dialogs.setup.needed")}
      footer={
        <>
          <Button
            variant="primary"
            disabled={!ready || snap.job.running}
            onClick={() => {
              onClose()
              if (p.installed) void startPlay(p.repo)
              else requestInstall(p)
            }}
          >
            {p.installed ? t("common.play") : t("common.install")}
          </Button>
          <Button variant="ghost" onClick={onClose}>{ready ? t("dialogs.setup.notNow") : t("common.later")}</Button>
        </>
      }
    >
      <ol className="space-y-2">
        {needTools && (
          <Step
            n={1}
            done={toolsOk}
            title={t("dialogs.setup.tools.title")}
            detail={!tools ? t("dialogs.setup.tools.checking") : tools.ready ? t("dialogs.setup.tools.ready") : toolsBusy ? snap.job.stage : t(snap.brand.platform === "macos" ? "dialogs.setup.tools.missingMac" : snap.brand.platform === "linux" ? "dialogs.setup.tools.missingLinux" : "dialogs.setup.tools.missing", { tools: formatList(tools.missing) })}
          >
            {tools && !tools.ready && (
              <Button size="sm" disabled={snap.job.running} onClick={() => void run(installTools())}>
                {toolsBusy ? <Spinner className="text-white" /> : <Download />} {toolsBusy ? t("dialogs.setup.tools.installing") : t("common.install")}
              </Button>
            )}
          </Step>
        )}
        {needFiles && (
          <Step
            n={needTools ? 2 : 1}
            done={filesOk}
            title={t("dialogs.setup.files.title")}
            detail={snap.files.ok ? t("dialogs.setup.files.found") : snap.files.unplugged ? t("dialogs.setup.files.unplugged") : snap.files.find_error ?? (snap.files.chosen ? t("dialogs.setup.files.missing", { files: formatList(snap.files.missing) }) : t("dialogs.setup.files.hint"))}
          >
            {!filesOk && (
              <>
                <Button size="sm" variant="ghost" disabled={snap.files.searching} onClick={() => void run(findGameFiles())}>
                  {snap.files.searching ? <Spinner /> : <Search />} {t("common.find")}
                </Button>
                <Button size="sm" onClick={async () => { const d = await pickFolder(t("dialogs.setup.files.pick")); if (d) void run(setGameDir(d)) }}>
                  <FolderOpen /> {t("common.choose")}
                </Button>
              </>
            )}
          </Step>
        )}
      </ol>
    </Dialog>
  )
}

function Step({ n, done, title, detail, children }: { n: number; done: boolean; title: string; detail: string; children?: React.ReactNode }) {
  return (
    <li className="flex items-center gap-3.5 rounded-lg border border-line bg-fill-1 p-3.5">
      <span className={cn("grid size-7 shrink-0 place-items-center rounded-full text-secondary font-semibold", done ? "bg-ok/15 text-ok" : "bg-fill-3 text-fg-2")}>
        {done ? <Check className="size-4" /> : n}
      </span>
      <div className="min-w-0 flex-1">
        <p className="text-body font-medium text-fg">{title}</p>
        <p className="text-secondary text-fg-3">{detail}</p>
      </div>
      <div className="flex shrink-0 gap-1.5">{children}</div>
    </li>
  )
}

function PresetsDialog({ repo, choice, onClose }: { repo: string; choice: PlayChoice; onClose(): void }) {
  const open = useStore((s) => s.open)
  const t = useT()
  const [picked, setPicked] = useState<number | null>(choice.recommended)
  const rows = [{ title: t("dialogs.presets.current"), detail: t("dialogs.presets.currentDetail") }, ...choice.options]
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={t("dialogs.presets.title")}
      description={t("dialogs.presets.description")}
      footer={
        <>
          <Button
            variant="primary"
            onClick={async () => {
              const next = await run(confirmPreset(repo, picked))
              if (!next) return
              if (next.next === "saves") open({ kind: "saves", repo })
              else onClose()
            }}
          >
            {t("common.continue")}
          </Button>
          <Button variant="ghost" onClick={onClose}>{t("common.cancel")}</Button>
        </>
      }
    >
      <div role="radiogroup" className="space-y-1.5">
        {rows.map((r, i) => {
          const index = i === 0 ? null : i - 1
          return <Choice key={i} selected={picked === index} onSelect={() => setPicked(index)} title={r.title} detail={r.detail} />
        })}
      </div>
    </Dialog>
  )
}

function Choice({ selected, onSelect, title, detail, icon }: { selected: boolean; onSelect(): void; title: string; detail?: string; icon?: React.ReactNode }) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={selected}
      onClick={onSelect}
      className={cn(
        "flex w-full cursor-pointer items-center gap-3 rounded-lg border px-3.5 py-3 text-start transition-colors duration-150",
        selected ? "border-accent/50 bg-accent-soft" : "border-line bg-fill-1 hover:bg-fill-2",
      )}
    >
      <span className={cn("grid size-4 shrink-0 place-items-center rounded-full border", selected ? "border-accent bg-accent" : "border-fg-4")}>
        {selected && <span className="size-1.5 rounded-full bg-white" />}
      </span>
      {icon}
      <span className="min-w-0 flex-1">
        <span className="block truncate text-body font-medium text-fg">{title}</span>
        {detail && <span className="block break-words whitespace-normal text-secondary text-fg-3">{detail}</span>}
      </span>
    </button>
  )
}

/** The selected save's own actions: its folder, and the rest in one menu. */
function SaveRowActions({ option, folder, slots, onFolder, onFavorite, onSlots, onDelete }: {
  option: SaveOption
  folder: boolean
  slots: boolean
  onFolder(): void
  onFavorite(): void
  onSlots(): void
  onDelete(): void
}) {
  const t = useT()
  const exportable = option.path ?? option.source ?? null
  const menu = !!option.source || slots || !!exportable
  return (
    <>
      {folder && (
        <Tooltip label={t("common.openFolder")}>
          <Button size="icon-sm" variant="ghost" aria-label={t("common.openFolder")} onClick={onFolder}><FolderOpen /></Button>
        </Tooltip>
      )}
      {menu && (
        <Menu>
          <Tooltip label={t("library.hero.more")}>
            <MenuTrigger asChild>
              <Button size="icon-sm" variant="ghost" aria-label={t("library.hero.more")}><MoreHorizontal /></Button>
            </MenuTrigger>
          </Tooltip>
          <MenuContent align="end">
            {option.source && <MenuItem onSelect={onFavorite}><Star /> {t("dialogs.saves.favorite")}</MenuItem>}
            {slots && <MenuItem onSelect={onSlots}><ListOrdered /> {t("saveImport.slotList.open")}</MenuItem>}
            {exportable && (
              <MenuItem
                onSelect={async () => {
                  // i18n-ignore: the suggested file name stays as it is
                  const path = await saveFile(t("dialogs.saves.exportTitle"), "ROME VI Save.zip", [{ name: t("dialogs.saves.exportType"), extensions: ["zip"] }])
                  if (path) void run(exportSave(exportable, path), t("dialogs.saves.exported"))
                }}
              >
                <Download /> {t("common.export")}
              </MenuItem>
            )}
            {exportable && (
              <>
                <MenuSeparator />
                <MenuItem className="text-bad" onSelect={onDelete}><Trash2 /> {t("common.delete")}</MenuItem>
              </>
            )}
          </MenuContent>
        </Menu>
      )}
    </>
  )
}

type SaveTab = "this_build" | "other_builds" | "favorites"

function SavesDialog({ repo, onClose }: { repo: string; onClose(): void }) {
  const t = useT()
  const snap = useStore((s) => s.snap)!
  const screenshot = useStore((s) => s.screenshot)
  const alias = useAlias()
  const p = allProjects(snap).find((q) => q.repo === repo)
  const [list, setList] = useState<SavesList | null>(null)
  const [tab, setTab] = useState<SaveTab>("this_build")
  const [index, setIndex] = useState(0)
  const [naming, setNaming] = useState<string | null>(null)
  const [deleting, setDeleting] = useState(false)
  // A drill-in: the slots of an Xbox save folder, another launcher's saves, this build's slots,
  // or its save backups.
  const [sub, setSub] = useState<{ folder: string } | "backups" | "transfer" | "slots" | null>(null)
  const load = async (keep?: { tab: SaveTab; title?: string }) => {
    const l = await run(getSavesList(repo))
    if (!l) return
    setList(l)
    if (keep) {
      setTab(keep.tab)
      setIndex(Math.max(0, keep.title ? l[keep.tab].findIndex((o) => o.title === keep.title) : 0))
    } else {
      setIndex(l.has_current ? 0 : 1)
    }
  }
  useEffect(() => {
    void load()
  }, [repo])
  const options: SaveOption[] = list?.[tab] ?? []
  const option = options[index]
  const exportable = option?.path ?? option?.source ?? null
  const label = option?.kind === "continue" ? t("common.continue") : option?.kind === "fresh" ? t("dialogs.saves.fresh") : t("dialogs.saves.copy")
  const empty = tab === "other_builds" ? t("dialogs.saves.emptyOther") : t("dialogs.saves.emptyFavorites")
  const back = () => {
    setSub(null)
    void load({ tab: "this_build" })
  }
  if (sub === "backups") return <SaveBackupsDialog repo={repo} eyebrow={p ? alias(p).name : undefined} onBack={back} onClose={onClose} />
  if (sub === "transfer") return <SaveTransferDialog repo={repo} hasSave={list?.has_current ?? false} eyebrow={p ? alias(p).name : undefined} onBack={back} onClose={onClose} />
  if (sub === "slots") return <SaveSlotsDialog repo={repo} eyebrow={p ? alias(p).name : undefined} onBack={back} onClose={onClose} />
  if (sub) return <SaveImportDialog repo={repo} folder={sub.folder} hasSave={list?.has_current ?? false} eyebrow={p ? alias(p).name : undefined} onBack={back} onClose={onClose} />
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      eyebrow={p ? alias(p).name : undefined}
      title={t("dialogs.saves.title")}
      className="w-[min(560px,calc(100vw-48px))]"
      footer={
        deleting ? (
          <>
            <Button
              variant="danger-solid"
              onClick={async () => {
                if (exportable) await run(deleteSave(exportable), t("dialogs.saves.deleted"))
                setDeleting(false)
                void load({ tab })
              }}
            >
              <Trash2 /> {t("dialogs.saves.deleteSave")}
            </Button>
            <Button variant="ghost" onClick={() => setDeleting(false)}>{t("dialogs.saves.keep")}</Button>
          </>
        ) : naming != null ? (
          <>
            <Button
              variant="primary"
              disabled={!naming.trim() || !option?.source}
              onClick={async () => {
                const ok = await run(saveCheckpoint(naming, option!.source!))
                if (ok !== undefined) {
                  toast.success(t("dialogs.saves.favorited"))
                  setNaming(null)
                  void load({ tab: "favorites", title: naming.trim() })
                }
              }}
            >
              <Star /> {t("dialogs.saves.saveCheckpoint")}
            </Button>
            <Button variant="ghost" onClick={() => setNaming(null)}>{t("common.back")}</Button>
          </>
        ) : (
          <>
            <Button
              variant="primary"
              disabled={!option || !snap.files.ok || snap.job.running}
              onClick={() => {
                if (!option) return
                const choice = option.kind === "copy" ? { kind: "copy" as const, path: option.path! } : { kind: option.kind }
                void run(startWithSave(repo, choice))
                onClose()
              }}
            >
              {label}
            </Button>
            <Button variant="ghost" onClick={onClose}>{t("common.cancel")}</Button>
            <div className="me-auto flex gap-1">
              {!screenshot && (
                <Menu>
                  <MenuTrigger asChild>
                    <Button size="sm" variant="ghost">
                      <Download /> {t("common.import")}
                    </Button>
                  </MenuTrigger>
                  <MenuContent side="top">
                    <MenuItem
                      onSelect={async () => {
                        const path = await pickFile(t("dialogs.saves.importZip"), [{ name: t("dialogs.saves.importType"), extensions: ["zip"] }])
                        if (path) {
                          const name = await run(importSaveZip(path))
                          if (name) {
                            toast.success(t("dialogs.saves.imported", { name }))
                            void load({ tab: "favorites", title: name })
                          }
                        }
                      }}
                    >
                      {t("saveImport.menu.zip")}
                    </MenuItem>
                    <MenuItem
                      onSelect={async () => {
                        const folder = await chooseXboxFolder()
                        if (folder) setSub({ folder })
                      }}
                    >
                      {t("saveImport.menu.folder")}
                    </MenuItem>
                    <MenuItem onSelect={() => setSub("transfer")}>{t("saveImport.menu.transfer")}</MenuItem>
                    <MenuSeparator />
                    <MenuItem onSelect={() => setSub("backups")}>{t("saveImport.menu.backups")}</MenuItem>
                  </MenuContent>
                </Menu>
              )}
            </div>
          </>
        )
      }
    >
      <Segmented
        label={t("dialogs.saves.tabs.label")}
        className="flex w-full"
        value={tab}
        options={[{ value: "this_build", label: t("dialogs.saves.tabs.thisBuild") }, { value: "other_builds", label: t("dialogs.saves.tabs.otherBuilds") }, { value: "favorites", label: t("dialogs.saves.tabs.favorites") }] as const}
        onChange={(next) => {
          setTab(next)
          setIndex(0)
          setNaming(null)
          setDeleting(false)
        }}
      />
      <div role="radiogroup" className="mt-4 max-h-72 overflow-y-auto rounded-lg border border-line">
        {!list && <p className="flex items-center gap-2 px-3.5 py-3 text-secondary text-fg-3"><Spinner /> {t("dialogs.saves.looking")}</p>}
        {list && options.length === 0 && <p className="px-3.5 py-6 text-center text-secondary text-fg-3">{empty}</p>}
        {options.map((o, i) => {
          const selected = i === index
          const title = screenshot && tab !== "this_build" ? t("dialogs.saves.example", { n: String(i + 1).padStart(2, "0") }) : o.title
          // Where the save is says more than a sentence about it: the folder, else the detail.
          const where = o.folder && !screenshot ? (o.kind === "fresh" ? `${t("dialogs.saves.where.fresh")} ${hideHome(o.folder)}` : hideHome(o.folder)) : o.detail
          return (
            <div
              key={`${tab}-${i}`}
              className={cn("group flex items-center gap-1 border-line pe-2 not-first:border-t", selected ? "bg-accent-soft" : "hover:bg-fill-1")}
            >
              <button
                type="button"
                role="radio"
                aria-checked={selected}
                onClick={() => {
                  setIndex(i)
                  setNaming(null)
                  setDeleting(false)
                }}
                className="flex min-w-0 flex-1 cursor-pointer items-center gap-3 py-2.5 ps-3.5 text-start outline-none focus-visible:shadow-[inset_0_0_0_2px_var(--color-focus)]"
              >
                <span className={cn("grid size-4 shrink-0 place-items-center rounded-full border", selected ? "border-accent bg-accent" : "border-fg-4")}>
                  {selected && <span className="size-1.5 rounded-full bg-white" />}
                </span>
                {tab === "favorites" && <Star className="size-4 shrink-0 text-fg-3" />}
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-body font-medium text-fg">{title}</span>
                  <span className="block truncate text-caption text-fg-3" title={o.folder ?? undefined} dir={o.folder ? "ltr" : "auto"}>{where}</span>
                </span>
              </button>
              {selected && !screenshot && <SaveRowActions
                option={o}
                folder={o.kind === "continue" && tab === "this_build"}
                slots={tab === "this_build" && o.kind === "continue" && !!o.source}
                onFolder={() => void run(openFolder("build_saves", repo))}
                onFavorite={() => setNaming("")}
                onSlots={() => setSub("slots")}
                onDelete={() => setDeleting(true)}
              />}
            </div>
          )
        })}
      </div>
      {naming != null && (
        <div className="mt-4 space-y-1.5">
          <Input autoFocus value={naming} onChange={(e) => setNaming(e.target.value)} placeholder={t("dialogs.saves.checkpointExample")} aria-label={t("dialogs.saves.checkpointName")} />
          <p className="text-caption text-fg-3">{t("dialogs.saves.checkpointRule")}</p>
        </div>
      )}
      {deleting && <p className="mt-4 text-secondary text-fg-2">{t("dialogs.saves.confirmDelete", { name: option?.title ?? "" })}</p>}
      {!snap.files.ok && (
        <p className="mt-3 flex items-center gap-2 text-secondary text-warn"><CheckCircle2 className="size-3.5" /> {t("dialogs.saves.needFiles")}</p>
      )}
    </Dialog>
  )
}
