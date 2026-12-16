// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect, useState } from "react"
import { pickFolder } from "@/api/dialogs"
import { useT } from "@/i18n"
import type { LinkProbe } from "@/lib/types"
import { useStore } from "@/state/store"
import { adoptPicked, besideInstall, emptyFound, type FoundState, scanFolder, useScanOnOpen } from "./found-builds"

type Mode = "link" | "zip" | "found"

/**
 * Add a build › On this PC: the folder looked through and its builds, opened on the dialog's
 * folder (or beside the launcher's install folder), and adding the picked ones.
 */
export function useFoundImport(open: boolean, folder: string | undefined, local: boolean, mode: Mode, setMode: (mode: Mode) => void, onClose: () => void) {
  const t = useT()
  // On this PC: builds already here, found in a folder and used where they are.
  const [found, setFound] = useState<FoundState>(emptyFound)
  const [adopting, setAdopting] = useState(false)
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
    } catch (error) {
      setFound((s) => ({ ...s, error: String(error) }))
    } finally {
      setAdopting(false)
    }
  }
  return { found, setFound, adopting, chooseFolder, adopt }
}

/** Add a build › Link: the link typed, its error, and a download link's files; cleared each time the dialog opens. */
export function useLinkForm(open: boolean) {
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
  return { link, setLink, error, setError, offer, setOffer, picked, setPicked, checking, setChecking }
}
