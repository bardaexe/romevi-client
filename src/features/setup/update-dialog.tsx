// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { useState } from "react"
import { installProject } from "@/api/install"
import { setUpdateWarning } from "@/api/settings"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"
import { run } from "@/state/refresh"

/** The warning before an update replaces the installed build, with "Don't show this again". */
export function UpdateWarningDialog({ repo, onClose }: { repo: string; onClose(): void }) {
  const t = useT()
  const [dontShow, setDontShow] = useState(false)

  const update = async () => {
    onClose()
    if (dontShow) await run(setUpdateWarning(false))
    void run(installProject(repo))
  }

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={t("library.updateDialog.title")}
      description={t("library.updateDialog.description")}
      footer={
        <>
          <Button variant="primary" onClick={() => void update()}>
            {t("library.action.update")}
          </Button>
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
        </>
      }
    >
      <label className="flex cursor-pointer items-center gap-2.5 text-body text-fg-2">
        <input type="checkbox" checked={dontShow} onChange={(e) => setDontShow(e.target.checked)} className="size-4" />
        {t("library.updateDialog.dontShow")}
      </label>
    </Dialog>
  )
}
