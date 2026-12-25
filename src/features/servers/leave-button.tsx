// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { LogOut } from "lucide-react"
import { leaveServer } from "@/api/play"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/**
 * Leaves the server, asking nothing: ROME VI's own build closes and the launcher comes to the front
 * (src-tauri/src/app/leave.rs), a game of another launcher goes back to single player. It reads how far
 * that got; why it did not work is said as for a switch (connect-link.tsx `SwitchNotice`).
 */
export function LeaveButton({ className }: { className?: string }) {
  const t = useT()
  const leaving = useStore((s) => !!s.snap?.play?.leaving)
  const free = useStore((s) => !!s.snap?.play?.can_switch)
  const stage = useStore((s) => s.snap?.job.stage ?? "")
  return (
    <Button className={className} disabled={!free} onClick={() => void run(leaveServer())} aria-live="polite">
      {leaving ? <Spinner className="size-3.5" /> : <LogOut />}
      {leaving ? stage || t("club.game.leaving") : t("club.game.leave")}
    </Button>
  )
}
