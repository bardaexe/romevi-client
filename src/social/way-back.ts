// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useChat } from "@romevi/social"
import { useEffect, useRef } from "react"
import { closeOverlay } from "@/api/social-link"
import { useOpenProfile } from "@/features/social/open-profile"
import { useOpenTicket } from "@/features/social/open-ticket"
import { useOpenServer } from "@/features/servers/open-server"
import { useStore } from "@/state/store"

/** What Escape closes by itself, and keeps from the page: dialogs, menus and lists. */
const OVER_THE_PAGE = "[role='dialog'], [role='alertdialog'], [role='menu'], [role='listbox']"

/**
 * Escape goes back one step: what is open over the page closes itself, then a profile, a
 * conversation, a ticket or a server's page; with none of them open, the overlay.
 */
export function useWayBack(shown: boolean) {
  const { shown: conversation, show } = useChat()
  const latest = useRef({ conversation, show })
  latest.current = { conversation, show }
  useEffect(() => {
    if (!shown) return
    let taken = false
    // Before anything closes: whether Escape is that thing's.
    const before = (event: KeyboardEvent) => {
      if (event.key === "Escape") taken = document.querySelector(OVER_THE_PAGE) !== null
    }
    const after = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || taken || event.defaultPrevented) return
      if (!stepBack(latest.current)) void closeOverlay()
    }
    addEventListener("keydown", before, true)
    addEventListener("keydown", after)
    return () => {
      removeEventListener("keydown", before, true)
      removeEventListener("keydown", after)
    }
  }, [shown])
}

/** One step back within the overlay; false when there is none. */
export function stepBack({ conversation, show }: { conversation: string | null; show: (id: string | null) => void }): boolean {
  const view = useStore.getState().view
  if (useOpenProfile.getState().user) useOpenProfile.getState().show(null)
  else if (conversation) show(null)
  else if (view === "support" && useOpenTicket.getState().id) useOpenTicket.getState().show(null)
  else if (view === "servers" && useOpenServer.getState().id) useOpenServer.getState().close()
  else return false
  return true
}
