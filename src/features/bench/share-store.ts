// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { create } from "zustand"

/** The session the share dialog is open for: a project and the session's start time. */
export interface ShareTarget {
  repo: string
  at: number
}

export const useShare = create<{ target: ShareTarget | null; open(target: ShareTarget): void; close(): void }>((set) => ({
  target: null,
  open: (target) => set({ target }),
  close: () => set({ target: null }),
}))
