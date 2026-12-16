// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { useState } from "react"
import { installProject } from "@/api/install"
import { setUpdateWarning } from "@/api/settings"
import { Button, type ButtonProps } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/**
 * The one Update entry point, for every control that replaces an installed build
 * (Update, Reinstall, the sidebar's menu): starts the install, after the warning
 * (`UpdateWarningDialog`, opened from the store) unless the player turned it off.
 */
export function askUpdate(repo: string) {
  const { snap, open } = useStore.getState()
  if (snap?.settings.skip_update_warning) void run(installProject(repo))
  else open({ kind: "update", repo })
}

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

/** An Update button that goes through the warning. */
export function UpdateButton({ repo, children, ...props }: ButtonProps & { repo: string }) {
  return (
    <Button {...props} onClick={() => askUpdate(repo)}>
      {children}
    </Button>
  )
}
