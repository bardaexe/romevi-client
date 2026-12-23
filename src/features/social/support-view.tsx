// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Support, Ticket } from "@romevi/social/support"
import type { ReactNode } from "react"
import { PAGE_COLUMN } from "@/lib/layout"
import { useT } from "@/i18n"
import { cn } from "@/lib/utils"
import { useAccount } from "@/state/account"
import { useOpenTicket } from "./open-ticket"
import { SignedOut } from "./signed-out"

/** Support: the portal's list of the player's tickets, the form for a new one, and each ticket. */
export function SupportView() {
  const t = useT()
  const ticket = useOpenTicket((s) => s.id)
  const loaded = useAccount((s) => s.loaded)
  const signedIn = useAccount((s) => s.account !== null)
  const header = (action?: ReactNode) => (
    <header className="mb-8 flex items-end justify-between gap-6">
      <div className="min-w-0">
        <h2 className="font-display text-section font-semibold text-fg">{t("social.support.title")}</h2>
        <p className="mt-1 max-w-[680px] text-secondary text-fg-3">{t("social.support.text")}</p>
      </div>
      {action && <div className="flex shrink-0 gap-2">{action}</div>}
    </header>
  )
  return (
    <div className="flex h-full flex-col overflow-y-auto">
      <div data-tauri-drag-region="deep" className="drag h-6 shrink-0" />
      <div className={cn(PAGE_COLUMN, "pb-12")}>
        {!signedIn ? (
          <>
            {header()}
            {loaded && <SignedOut what="support" />}
          </>
        ) : ticket ? (
          <Ticket key={ticket} id={ticket} />
        ) : (
          <Support header={header} />
        )}
      </div>
    </div>
  )
}
