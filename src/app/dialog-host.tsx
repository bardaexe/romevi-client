// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { ImportDialog } from "@/features/add-build/import-dialog"
import { ImportErrorDialog } from "@/features/add-build/import-error-dialog"
import { SignInDialog } from "@/features/mods/vicemods"
import { NoticeDialog } from "@/features/settings/notice-dialog"
import { MoveDialog } from "@/features/setup/move-dialog"
import { lazy, Suspense, useEffect } from "react"
import { useStore } from "@/state/store"

// The dialogs that open only when asked come in chunks of their own, so the window's first
// chunk is smaller; they are fetched once the window is idle, so opening one does not wait.
const loadUninstallDialog = () => import("@/features/setup/uninstall-dialog")
const loadUpdateWarningDialog = () => import("@/features/setup/update-dialog")
const loadBulkDialog = () => import("@/features/setup/bulk-dialog")
const loadSetupDialog = () => import("@/features/setup/setup-dialog")
const loadTrustDialog = () => import("@/features/add-build/trust-dialog")
const loadSavesDialog = () => import("@/features/saves/saves-dialog")
const loadPresetsDialog = () => import("@/features/setup/presets-dialog")
const loadLicensesDialog = () => import("@/features/settings/licenses-dialog")
const UninstallDialog = lazy(() => loadUninstallDialog().then((module) => ({ default: module.UninstallDialog })))
const UpdateWarningDialog = lazy(() => loadUpdateWarningDialog().then((module) => ({ default: module.UpdateWarningDialog })))
const BulkDialog = lazy(() => loadBulkDialog().then((module) => ({ default: module.BulkDialog })))
const SetupDialog = lazy(() => loadSetupDialog().then((module) => ({ default: module.SetupDialog })))
const TrustDialog = lazy(() => loadTrustDialog().then((module) => ({ default: module.TrustDialog })))
const SavesDialog = lazy(() => loadSavesDialog().then((module) => ({ default: module.SavesDialog })))
const PresetsDialog = lazy(() => loadPresetsDialog().then((module) => ({ default: module.PresetsDialog })))
const LicensesDialog = lazy(() => loadLicensesDialog().then((module) => ({ default: module.LicensesDialog })))
const LOADERS = [loadUninstallDialog, loadUpdateWarningDialog, loadBulkDialog, loadSetupDialog, loadTrustDialog, loadSavesDialog, loadPresetsDialog, loadLicensesDialog]

/** Every dialog, opened from the store or by the launcher itself (a failed import, a move). */
export function DialogHost() {
  const dialog = useStore((s) => s.dialog)
  const open = useStore((s) => s.open)
  const ready = useStore((s) => s.snap !== null)
  const close = () => open(null)
  useEffect(() => {
    if (!ready) return
    const preload = () => LOADERS.forEach((load) => void load())
    if ("requestIdleCallback" in window) {
      const handle = window.requestIdleCallback(preload)
      return () => window.cancelIdleCallback(handle)
    }
    const timer = setTimeout(preload)
    return () => clearTimeout(timer)
  }, [ready])
  if (!ready) return null
  return (
    <Suspense fallback={null}>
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
    </Suspense>
  )
}
