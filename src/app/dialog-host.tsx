// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { ImportDialog } from "@/features/add-build/import-dialog"
import { ImportErrorDialog } from "@/features/add-build/import-error-dialog"
import { TrustDialog } from "@/features/add-build/trust-dialog"
import { SignInDialog } from "@/features/mods/vicemods"
import { SavesDialog } from "@/features/saves/saves-dialog"
import { LicensesDialog } from "@/features/settings/licenses-dialog"
import { NoticeDialog } from "@/features/settings/notice-dialog"
import { BulkDialog } from "@/features/setup/bulk-dialog"
import { MoveDialog } from "@/features/setup/move-dialog"
import { PresetsDialog } from "@/features/setup/presets-dialog"
import { SetupDialog } from "@/features/setup/setup-dialog"
import { UninstallDialog } from "@/features/setup/uninstall-dialog"
import { UpdateWarningDialog } from "@/features/setup/update-dialog"
import { useStore } from "@/state/store"

/** Every dialog, opened from the store or by the launcher itself (a failed import, a move). */
export function DialogHost() {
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
