// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState } from "react"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"

/** "Leave {old} and join {new}?", asked before a switch of servers. `always`: this one is asked
 * every time, so it offers no "Don't ask again". */
export function SwitchDialog({ open, from, to, always = false, close, confirm }: { open: boolean; from: string; to: string; always?: boolean; close(): void; confirm(dontAsk: boolean): void }) {
  const t = useT()
  const [dontAsk, setDontAsk] = useState(false)
  return (
    <Dialog
      open={open}
      onOpenChange={(shown) => !shown && close()}
      title={t("servers.switchAsk.title", { from, to })}
      description={t("servers.switchAsk.body")}
      footer={
        <>
          <Button variant="primary" onClick={() => confirm(dontAsk)}>
            {t("servers.switch")}
          </Button>
          <Button variant="ghost" onClick={close}>
            {t("common.cancel")}
          </Button>
        </>
      }
    >
      {!always && (
        <label className="flex cursor-pointer items-center gap-2.5 pb-2 text-body text-fg-2">
          <input type="checkbox" checked={dontAsk} onChange={(e) => setDontAsk(e.target.checked)} className="size-4" />
          {t("servers.switchAsk.dontAsk")}
        </label>
      )}
    </Dialog>
  )
}
