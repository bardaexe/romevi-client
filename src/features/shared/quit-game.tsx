// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Square } from "lucide-react"
import { useState } from "react"
import { stopJob } from "@/api/library"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"
import { onServer } from "@/lib/play"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/** Closes the game as the launcher's Stop does, politely first; asked about once more. */
export function QuitGame() {
  const t = useT()
  const online = useStore((s) => !!onServer(s.snap?.play))
  const [asking, setAsking] = useState(false)
  return (
    <>
      <Button variant="danger" onClick={() => setAsking(true)}>
        <Square /> {t("club.game.quit")}
      </Button>
      <Dialog
        open={asking}
        onOpenChange={setAsking}
        title={t("club.game.quitTitle")}
        description={t(online ? "club.game.quitText" : "club.game.quitSingle")}
        footer={
          <>
            <Button variant="danger-solid" onClick={() => void run(stopJob())}>
              {t("club.game.quit")}
            </Button>
            <Button variant="ghost" onClick={() => setAsking(false)}>
              {t("common.cancel")}
            </Button>
          </>
        }
      />
    </>
  )
}
