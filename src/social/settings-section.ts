// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { create } from "zustand"

export type SettingsTab = "general" | "voice" | "account"

/** The section of the overlay's settings on show; the bar's account button opens one too. */
export const useSettingsTab = create<{ tab: SettingsTab; show(tab: SettingsTab): void }>((set) => ({
  tab: "general",
  show: (tab) => set({ tab }),
}))
