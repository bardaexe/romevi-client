// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { create } from "zustand"

/** The player whose profile the overlay shows over its page; none: the page itself. */
interface OpenProfile {
  /** Their id or username. */
  user: string | null
  show(user: string | null): void
}

export const useOpenProfile = create<OpenProfile>((set) => ({
  user: null,
  show: (user) => set({ user }),
}))
