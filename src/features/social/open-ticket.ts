// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { create } from "zustand"
import { useStore } from "@/state/store"

/** What Support shows: a ticket, or the player's list of them (null). */
interface OpenTicket {
  id: string | null
  /** Goes to Support, on this ticket or on the list. */
  show(id: string | null): void
}

export const useOpenTicket = create<OpenTicket>((set) => ({
  id: null,
  show: (id) => {
    set({ id })
    useStore.getState().setView("support")
  },
}))
