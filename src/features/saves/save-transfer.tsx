// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { FolderOpen } from "lucide-react"
import { useEffect, useState } from "react"
import { toast } from "sonner"
import { inTauri } from "@/api/backend"
import { pickFolder } from "@/api/dialogs"
import { getSavePicture, getSaveSlots, importTransferSaves, renameSaveSlot, scanTransferSaves } from "@/api/saves"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { formatBytes, intlLocale, useT } from "@/i18n"
import type { SaveSlot, SaveSource } from "@/lib/types"
import { cn } from "@/lib/utils"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"
import { backupName, nameOfId, restoreBackup } from "./save-import"

/** Milliseconds in a second. */
const MS_PER_SECOND = 1000
/** How long the toast after an import stays, in milliseconds (it offers to undo). */
const DONE_TOAST_MS = 10_000

const seconds = () => Math.floor(Date.now() / MS_PER_SECOND)

function when(at: number): string {
  return new Intl.DateTimeFormat(intlLocale(), { dateStyle: "medium", timeStyle: "short" }).format(new Date(at * MS_PER_SECOND))
}

/** The toast after a change that made a backup: which backup holds the earlier save, and Restore. */
function doneToast(title: string, repo: string, backup: string | null, t: ReturnType<typeof useT>) {
  toast.success(title, {
    description: backup ? t("saveImport.kept", { backup: nameOfId(backup) }) : undefined,
    action: backup ? { label: t("saveImport.restore"), onClick: () => void restoreBackup(repo, backup) } : undefined,
    duration: DONE_TOAST_MS,
  })
}

/**
 * The saves other launchers keep (larp on its own, larp forks), or the ones in a folder
 * the player picks (Ignition's), to copy into this build's save. Adapted from Ignition's
 * Transfer saves (SavesPage.cs).
 */
export function SaveTransferDialog({ repo, hasSave, eyebrow, onBack, onClose }: { repo: string; hasSave: boolean; eyebrow?: string; onBack(): void; onClose(): void }) {
  const t = useT()
  const [sources, setSources] = useState<SaveSource[] | null>(null)
  const [picked, setPicked] = useState<string | null>(null)
  // The time the backup is named by, fixed when the confirm step shows it.
  const [confirmAt, setConfirmAt] = useState<number | null>(null)
  const [busy, setBusy] = useState(false)
  useEffect(() => {
    void run(scanTransferSaves(repo)).then((found) => {
      const list = found?.sources ?? []
      setSources(list)
      setPicked(list[0]?.path ?? null)
    })
  }, [repo])
  const source = sources?.find((s) => s.path === picked)

  const chooseFolder = async () => {
    const folder = inTauri ? await pickFolder(t("saveImport.transfer.pickTitle")) : "C:\\Games\\Ignition" // i18n-ignore: the mock's sample folder
    if (!folder) return
    const found = await run(scanTransferSaves(repo, folder))
    const one = found?.sources[0]
    if (!one) return
    setSources((list) => [...(list ?? []).filter((s) => s.path !== one.path), one])
    setPicked(one.path)
  }

  const doImport = async () => {
    if (!source || confirmAt == null) return
    setBusy(true)
    const done = await run(importTransferSaves(repo, source.path, confirmAt))
    setBusy(false)
    if (!done) return
    doneToast(t("saveImport.transfer.imported", { count: done.imported }), repo, done.backup, t)
    onBack()
  }

  const name = (source: SaveSource) => (source.kind === "fork" || source.kind === "folder" ? source.name : t(`saveImport.transfer.kinds.${source.kind}`))

  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      eyebrow={eyebrow}
      title={t("saveImport.transfer.title")}
      description={t("saveImport.transfer.description")}
      className="w-[min(560px,calc(100vw-48px))]"
      footer={
        confirmAt != null ? (
          <>
            <Button variant="primary" disabled={busy} onClick={() => void doImport()}>
              {busy && <Spinner />} {t("saveImport.importNow")}
            </Button>
            <Button variant="ghost" disabled={busy} onClick={() => setConfirmAt(null)}>{t("common.back")}</Button>
          </>
        ) : (
          <>
            <Button variant="primary" disabled={!source} onClick={() => setConfirmAt(seconds())}>
              {t("saveImport.transfer.choose", { count: source?.saves ?? 0 })}
            </Button>
            <Button variant="ghost" onClick={onBack}>{t("common.back")}</Button>
            <div className="me-auto">
              <Button size="sm" variant="ghost" disabled={sources == null} onClick={() => void chooseFolder()}>
                <FolderOpen /> {t("saveImport.transfer.pick")}
              </Button>
            </div>
          </>
        )
      }
    >
      {!sources && <p className="flex items-center gap-2 text-secondary text-fg-3"><Spinner /> {t("dialogs.saves.looking")}</p>}
      {confirmAt != null && source ? (
        <div className="space-y-3 text-body text-fg-2">
          <p>{hasSave ? t("saveImport.confirm", { backup: backupName({ at: confirmAt, reason: "import" }) }) : t("saveImport.confirmNone")}</p>
          {source.replaces > 0 && <p>{t("saveImport.transfer.replacing", { count: source.replaces })}</p>}
          <p>{source.storage ? t("saveImport.transfer.storage") : t("saveImport.transfer.left")}</p>
        </div>
      ) : (
        sources && (
          <>
            {sources.length === 0 ? (
              <p className="py-6 text-center text-secondary text-fg-3">{t("saveImport.transfer.empty")}</p>
            ) : (
              <div role="radiogroup" aria-label={t("saveImport.transfer.sources")} className="divide-y divide-line border-y border-line">
                {sources.map((source) => {
                  const on = source.path === picked
                  const facts = [t("saveImport.transfer.count", { count: source.saves }), source.newest != null ? t("saveImport.transfer.newest", { time: when(source.newest) }) : null, formatBytes(source.bytes)].filter(Boolean)
                  return (
                    <label key={source.path} className="flex cursor-pointer items-center gap-3 py-3 transition-colors duration-150 hover:bg-fill-1">
                      <input type="radio" name="save-source" className="size-4 shrink-0" checked={on} onChange={() => setPicked(source.path)} />
                      <span className="min-w-0 flex-1">
                        <span className={cn("block truncate text-body font-medium", on ? "text-fg" : "text-fg-2")}>{name(source)}</span>
                        <span className="block truncate text-secondary text-fg-3 tabular-nums">{facts.join(" · ")}</span>
                      </span>
                    </label>
                  )
                })}
              </div>
            )}
            <p className="mt-3 text-caption text-fg-3">{t("saveImport.transfer.hint")}</p>
          </>
        )
      )}
    </Dialog>
  )
}

/** One slot's picture, read when it shows; nothing when the slot keeps none. */
function SlotPicture({ repo, slot }: { repo: string; slot: string }) {
  const t = useT()
  const [url, setUrl] = useState<string | null>(null)
  useEffect(() => {
    let live = true
    void run(getSavePicture(repo, slot)).then((u) => live && setUrl(u ?? null))
    return () => {
      live = false
    }
  }, [repo, slot])
  if (!url) return null
  return <img src={url} alt={t("saveImport.slotList.picture")} className="h-9 w-16 shrink-0 rounded-sm object-cover" />
}

/**
 * The slots of this build's active save, as the game lists them, each one a Rename away. A
 * rename writes a new version of the slot the way larp does, after a backup of the save.
 * Adapted from Ignition's save window (SaveWindow.cs).
 */
export function SaveSlotsDialog({ repo, eyebrow, onBack, onClose }: { repo: string; eyebrow?: string; onBack(): void; onClose(): void }) {
  const t = useT()
  const running = useStore((s) => s.snap!.job.running)
  const [slots, setSlots] = useState<SaveSlot[] | null>(null)
  const [editing, setEditing] = useState<{ id: string; name: string } | null>(null)
  const [busy, setBusy] = useState(false)
  const load = () => void run(getSaveSlots(repo)).then((l) => setSlots(l ?? []))
  useEffect(load, [repo])

  const save = async () => {
    if (!editing) return
    setBusy(true)
    const done = await run(renameSaveSlot(repo, editing.id, editing.name, seconds()))
    setBusy(false)
    if (!done) return
    doneToast(t("saveImport.slotList.renamed"), repo, done.backup, t)
    setEditing(null)
    load()
  }

  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      eyebrow={eyebrow}
      title={t("saveImport.slotList.title")}
      description={t("saveImport.slotList.description")}
      className="w-[min(560px,calc(100vw-48px))]"
      footer={
        editing ? (
          <>
            <Button variant="primary" disabled={busy || running || !editing.name.trim() || editing.name.trim().length > 200} onClick={() => void save()}>
              {busy && <Spinner />} {t("saveImport.slotList.save")}
            </Button>
            <Button variant="ghost" disabled={busy} onClick={() => setEditing(null)}>{t("common.back")}</Button>
          </>
        ) : (
          <Button variant="ghost" onClick={onBack}>{t("common.back")}</Button>
        )
      }
    >
      {!slots && <p className="flex items-center gap-2 text-secondary text-fg-3"><Spinner /> {t("dialogs.saves.looking")}</p>}
      {slots && slots.length === 0 && <p className="py-6 text-center text-secondary text-fg-3">{t("saveImport.slotList.empty")}</p>}
      {editing ? (
        <div className="space-y-1.5">
          <Input
            autoFocus
            value={editing.name}
            maxLength={200}
            onChange={(e) => setEditing({ ...editing, name: e.target.value })}
            onKeyDown={(e) => e.key === "Enter" && !busy && !running && editing.name.trim() && void save()}
            aria-label={t("saveImport.slotList.name")}
          />
          <p className="text-caption text-fg-3">{running ? t("saveImport.slotList.closeGame") : t("saveImport.slotList.rule")}</p>
        </div>
      ) : (
        slots &&
        slots.length > 0 && (
          <div className="max-h-80 divide-y divide-line overflow-y-auto border-y border-line">
            {slots.map((slot) => (
              <div key={slot.id} className="flex items-center gap-3 py-3">
                <SlotPicture repo={repo} slot={slot.id} />
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-body font-medium text-fg">{slot.display}</span>
                  <span className="block truncate text-secondary text-fg-3 tabular-nums">{[slot.modified != null ? when(slot.modified) : null, formatBytes(slot.bytes)].filter(Boolean).join(" · ")}</span>
                </span>
                <Button size="sm" variant="ghost" disabled={running} onClick={() => setEditing({ id: slot.id, name: slot.display })}>{t("saveImport.slotList.rename")}</Button>
              </div>
            ))}
          </div>
        )
      )}
      {!editing && running && slots && slots.length > 0 && <p className="mt-3 text-secondary text-fg-3">{t("saveImport.slotList.closeGame")}</p>}
    </Dialog>
  )
}
