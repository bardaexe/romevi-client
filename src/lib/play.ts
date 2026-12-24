// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { PlayState } from "@/lib/types"

/** The server the game plays on; null without a game, and once it is back in single player. */
export function onServer(play: PlayState | null | undefined): PlayState | null {
  return play?.address ? play : null
}

/** Whether the game lost the server it plays on, and tries to get back. */
export function lostServer(play: PlayState | null | undefined): boolean {
  return onServer(play)?.connection?.state === "lost"
}
