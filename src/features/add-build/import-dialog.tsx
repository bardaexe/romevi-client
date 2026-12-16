// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { AlertTriangle, Download, FileArchive, FolderOpen, Link2, Plus } from "lucide-react"
import { useState } from "react"
import { toast } from "sonner"
import { pickFile } from "@/api/dialogs"
import { addDownload, addRepoLink, importBuildZip, probeLink } from "@/api/library"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Segmented } from "@/components/ui/segmented"
import { Spinner } from "@/components/ui/spinner"
import { ResponsibilityDialog } from "@/features/shared/responsibility"
import { useT } from "@/i18n"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"
import { FoundBuilds } from "./found-builds"
import { DownloadOffer } from "./download-offer"
import { useFoundImport, useLinkForm } from "./use-import-state"

export function ImportDialog({ open, folder, local: onlyHere, onClose }: { open: boolean; folder?: string; local?: boolean; onClose(): void }) {
  const t = useT()
  // Your own build (a link or a ZIP) needs Developer mode; otherwise only builds already on this PC.
  const developer = useStore((s) => !!s.snap?.settings.developer.on)
  const local = onlyHere || !developer
  const busy = useStore((s) => s.snap!.job.running)
  const [mode, setMode] = useState<"link" | "zip" | "found">("link")
  const { found, setFound, adopting, chooseFolder, adopt } = useFoundImport(open, folder, local, mode, setMode, onClose)
  const [askAdopt, setAskAdopt] = useState(false)
  // These builds run code on this PC too: the same one-time question as a repo or a ZIP.
  const confirmAdopt = () => (acknowledged.includes("import-repo") ? void adopt() : (setAskAdopt(true), setAskImport(true)))
  const { link, setLink, error, setError, offer, setOffer, picked, setPicked, checking, setChecking } = useLinkForm(open)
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
    } catch (error) {
      setError(String(error))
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
    } catch (error) {
      setError(String(error))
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
              onChange={(event) => {
                setLink(event.target.value)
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
