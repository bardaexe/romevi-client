// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The ROME VI account (main.rs account_*) and the answer to a server's profile prompt.

import { backend } from "./backend"
import type { Account } from "./types/online"
import type { ProfileAnswer } from "./types/play"

/** The signed-in ROME VI account, refreshed from the portal (main.rs account_status); null when signed out. */
export async function accountStatus(): Promise<Account | null> {
  return (await backend()).accountStatus()
}

/** Signs in through the browser; resolves once the player approved there (main.rs account_sign_in). */
export async function accountSignIn(): Promise<Account> {
  return (await backend()).accountSignIn()
}

export async function accountSignOut(): Promise<void> {
  return (await backend()).accountSignOut()
}

/** The player's answer to a server's profile prompt (main.rs profile_answer): it goes to the portal, and the game's prompt closes. Errors are sentences. */
export async function profileAnswer(answer: ProfileAnswer): Promise<void> {
  return (await backend()).profileAnswer(answer)
}
