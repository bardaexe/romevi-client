// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The ROME VI account (main.rs account_*), and which servers get its email address and about text.

import type { ProfileField, ProfileShares } from "./types/permissions"
import { backend } from "./backend"
import type { Account } from "./types/online"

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

/** Which servers get the player's email address and about text, as the portal keeps it. Errors are sentences. */
export async function profileShares(): Promise<ProfileShares> {
  return (await backend()).profileShares()
}

/** Whether a server gets one of those fields from now on. */
export async function profileShare(server: string, field: ProfileField, allow: boolean): Promise<void> {
  return (await backend()).profileShare(server, field, allow)
}
