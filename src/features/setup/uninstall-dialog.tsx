// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { Trash2 } from "lucide-react"
import { uninstallProject } from "@/api/install"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"
import { run } from "@/state/refresh"
import { useAlias, useProject } from "@/state/snapshot"

export function UninstallDialog({ repo, onClose }: { repo: string; onClose(): void }) {
  const t = useT()
  const alias = useAlias()
  const project = useProject(repo)
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={project ? t("dialogs.uninstall.title", { name: alias(project).name }) : t("dialogs.uninstall.titleUnknown")}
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
