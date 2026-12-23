// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Square } from "lucide-react"
import { useState } from "react"
import { stopJob } from "@/api/library"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"
import { run } from "@/state/refresh"

/**
 * Closes the game as the launcher's Stop does, politely first; asked about once more. Leaving a
 * server is the same (`leave`): there is no game without one.
 */
export function QuitGame({ leave = false, className }: { leave?: boolean; className?: string }) {
  const t = useT()
  const [asking, setAsking] = useState(false)
  return (
    <>
      <Button variant="danger" className={className} onClick={() => setAsking(true)}>
        <Square /> {t(leave ? "club.game.leave" : "club.game.quit")}
      </Button>
      <Dialog
        open={asking}
        onOpenChange={setAsking}
        title={t(leave ? "club.game.leaveTitle" : "club.game.quitTitle")}
        description={t("club.game.quitText")}
        footer={
          <>
            <Button variant="danger-solid" onClick={() => void run(stopJob())}>
              {t(leave ? "club.game.leave" : "club.game.quit")}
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
