// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { dismissImportError } from "@/api/library"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

export function ImportErrorDialog() {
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
