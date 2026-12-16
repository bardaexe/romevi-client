// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect, useState } from "react"
import { toast } from "sonner"
import { inTauri } from "@/api/backend"
import { pickFolder } from "@/api/dialogs"
import { getSaveBackups, importWgsSaves, restoreSaveBackup, scanWgsSaves } from "@/api/saves"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Spinner } from "@/components/ui/spinner"
import { formatBytes, intlLocale, t as translate, useT } from "@/i18n"
import type { SaveBackup, WgsScan } from "@/lib/types"
import { cn } from "@/lib/utils"
import { run } from "@/state/refresh"

/** Milliseconds in a second. */
const MS_PER_SECOND = 1000
/** How long the toast after an import stays, in milliseconds (it offers to undo). */
const DONE_TOAST_MS = 10_000

const seconds = () => Math.floor(Date.now() / MS_PER_SECOND)

function when(at: number): string {
  return new Intl.DateTimeFormat(intlLocale(), { dateStyle: "medium", timeStyle: "short" }).format(new Date(at * MS_PER_SECOND))
}

/** A backup's name for the player: what it was made before, and when. */
export function backupName(backup: Pick<SaveBackup, "at" | "reason">): string {
  return translate(`saveImport.backupName.${backup.reason}`, { time: when(backup.at) })
}

/** The system's folder picker; the browser mock has none, so it answers with a sample folder. */
export async function chooseXboxFolder(): Promise<string | null> {
  if (!inTauri) return "C:\\Users\\player\\Saves\\wgs" // i18n-ignore: the mock's sample folder
  return pickFolder(translate("saveImport.pick"))
}

/** Puts a backup back, then says which backup now holds the save it replaced. */
export async function restoreBackup(repo: string, id: string): Promise<boolean> {
  const done = await run(restoreSaveBackup(repo, id, seconds()))
  if (!done) return false
  toast.success(translate("saveImport.backups.restored"), {
    description: done.backup ? translate("saveImport.kept", { backup: nameOfId(done.backup) }) : undefined,
  })
  return true
}

/** `<unix seconds>-<reason>[-n]`, as saves.rs names a backup. */
export function nameOfId(id: string): string {
  const [at, reason] = id.split("-")
  return reason === "import" || reason === "restore" || reason === "rename" || reason === "modded" ? backupName({ at: Number(at), reason }) : id
}

/**
 * The slots of an Xbox save folder the player chose, to copy into this build's save. The
 * confirm step names the backup ROME VI makes first; the toast after offers Restore.
 */
export function SaveImportDialog({ repo, folder, hasSave, eyebrow, onBack, onClose }: { repo: string; folder: string; hasSave: boolean; eyebrow?: string; onBack(): void; onClose(): void }) {
  const t = useT()
  const [scan, setScan] = useState<WgsScan | null>(null)
  const [chosen, setChosen] = useState<string[]>([])
  // The time the backup is named by, fixed when the confirm step shows it.
  const [confirmAt, setConfirmAt] = useState<number | null>(null)
  const [busy, setBusy] = useState(false)
  useEffect(() => {
    void run(scanWgsSaves(repo, folder)).then((found) => {
      // `run` has already shown why; go back to the Saves dialog.
      if (!found) return onBack()
      setScan(found)
      setChosen(found.slots.map((s) => s.name))
    })
  }, [repo, folder])
  const slots = scan?.slots ?? []
  const replacing = slots.filter((s) => s.replaces && chosen.includes(s.name)).length

  const doImport = async () => {
    if (!scan || confirmAt == null) return
    setBusy(true)
    const done = await run(importWgsSaves(repo, scan.folder, chosen, confirmAt))
    setBusy(false)
    if (!done) return
    const backup = done.backup
    toast.success(t("saveImport.imported", { count: done.imported }), {
      description: backup ? t("saveImport.kept", { backup: nameOfId(backup) }) : undefined,
      action: backup ? { label: t("saveImport.restore"), onClick: () => void restoreBackup(repo, backup) } : undefined,
      duration: DONE_TOAST_MS,
    })
    onBack()
  }

  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      eyebrow={eyebrow}
      title={t("saveImport.title")}
      description={t("saveImport.description")}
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
            <Button variant="primary" disabled={chosen.length === 0} onClick={() => setConfirmAt(seconds())}>
              {t("saveImport.choose", { count: chosen.length })}
            </Button>
            <Button variant="ghost" onClick={onBack}>{t("common.back")}</Button>
          </>
        )
      }
    >
      {!scan && <p className="flex items-center gap-2 text-secondary text-fg-3"><Spinner /> {t("saveImport.reading")}</p>}
      {scan && slots.length === 0 && <p className="py-6 text-center text-secondary text-fg-3">{t("saveImport.empty")}</p>}
      {confirmAt != null ? (
        <div className="space-y-3 text-body text-fg-2">
          <p>{hasSave ? t("saveImport.confirm", { backup: backupName({ at: confirmAt, reason: "import" }) }) : t("saveImport.confirmNone")}</p>
          {replacing > 0 && <p>{t("saveImport.replacing", { count: replacing })}</p>}
        </div>
      ) : (
        slots.length > 0 && (
          <div role="group" aria-label={t("saveImport.slots")} className="divide-y divide-line border-y border-line">
            {slots.map((slot) => {
              const on = chosen.includes(slot.name)
              const facts = [slot.modified != null ? when(slot.modified) : null, formatBytes(slot.bytes), slot.replaces ? t("saveImport.replaces") : null].filter(Boolean)
              return (
                <label key={slot.name} className="flex cursor-pointer items-center gap-3 py-3 transition-colors duration-150 hover:bg-fill-1">
                  <input
                    type="checkbox"
                    className="size-4 shrink-0"
                    checked={on}
                    onChange={() => setChosen((c) => (on ? c.filter((n) => n !== slot.name) : [...c, slot.name]))}
                  />
                  <span className="min-w-0 flex-1">
                    <span className={cn("block truncate text-body font-medium", on ? "text-fg" : "text-fg-2")}>{slot.display}</span>
                    <span className="block truncate text-secondary text-fg-3 tabular-nums">{facts.join(" · ")}</span>
                  </span>
                </label>
              )
            })}
          </div>
        )
      )}
      {confirmAt == null && scan && scan.skipped.length > 0 && (
        <div className="mt-4">
          <p className="text-secondary text-fg-2">{t("saveImport.skipped", { count: scan.skipped.length })}</p>
          <ul className="mt-1 space-y-1">
            {scan.skipped.map((skipped, i) => (
              <li key={i} className="text-caption text-fg-3">
                <span className="text-fg-2">{skipped.name}</span> {t(`saveImport.reasons.${skipped.reason}`)}
              </li>
            ))}
          </ul>
        </div>
      )}
    </Dialog>
  )
}

/** This build's save backups, newest first, each one a Restore away. */
export function SaveBackupsDialog({ repo, eyebrow, onBack, onClose }: { repo: string; eyebrow?: string; onBack(): void; onClose(): void }) {
  const t = useT()
  const [list, setList] = useState<SaveBackup[] | null>(null)
  const [confirming, setConfirming] = useState<SaveBackup | null>(null)
  const [busy, setBusy] = useState(false)
  const load = () => void run(getSaveBackups(repo)).then((l) => setList(l ?? []))
  useEffect(load, [repo])
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      eyebrow={eyebrow}
      title={t("saveImport.backups.title")}
      description={t("saveImport.backups.description")}
      className="w-[min(560px,calc(100vw-48px))]"
      footer={
        confirming ? (
          <>
            <Button
              variant="primary"
              disabled={busy}
              onClick={async () => {
                setBusy(true)
                const ok = await restoreBackup(repo, confirming.id)
                setBusy(false)
                if (ok) onBack()
              }}
            >
              {busy && <Spinner />} {t("saveImport.restore")}
            </Button>
            <Button variant="ghost" disabled={busy} onClick={() => setConfirming(null)}>{t("common.back")}</Button>
          </>
        ) : (
          <Button variant="ghost" onClick={onBack}>{t("common.back")}</Button>
        )
      }
    >
      {!list && <p className="flex items-center gap-2 text-secondary text-fg-3"><Spinner /> {t("dialogs.saves.looking")}</p>}
      {list && list.length === 0 && <p className="py-6 text-center text-secondary text-fg-3">{t("saveImport.backups.empty")}</p>}
      {confirming ? (
        <p className="text-body text-fg-2">{t("saveImport.backups.confirm", { name: backupName(confirming) })}</p>
      ) : (
        list &&
        list.length > 0 && (
          <div className="divide-y divide-line border-y border-line">
            {list.map((backup) => (
              <div key={backup.id} className="flex items-center gap-3 py-3">
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-body font-medium text-fg">{backupName(backup)}</span>
                  <span className="block text-secondary text-fg-3 tabular-nums">{formatBytes(backup.bytes)}</span>
                </span>
                <Button size="sm" variant="ghost" onClick={() => setConfirming(backup)}>{t("saveImport.restore")}</Button>
              </div>
            ))}
          </div>
        )
      )}
    </Dialog>
  )
}
