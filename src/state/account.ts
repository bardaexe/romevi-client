// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { create } from "zustand"
import { accountSignIn, accountSignOut, accountStatus } from "@/api/account"
import type { Account } from "@/lib/types"
import { keepUnchanged } from "./keep-unchanged"
import { rememberedStart } from "./remembered"
import { useStore } from "./store"

/**
 * The ROME VI account the launcher is signed in with (romevi/account.rs). The saved one shows at
 * once and is read again behind it, then kept here; signing in or out also refreshes the snapshot, since the account's roles decide what
 * Developer mode may show.
 */
interface AccountState {
  account: Account | null
  loaded: boolean
  /** Waiting for the player to approve the sign-in in their browser. */
  signingIn: boolean
  error: string | null
  load(): Promise<void>
  signIn(): Promise<Account | null>
  signOut(): Promise<void>
}

let loading: Promise<void> | null = null

export const useAccount = create<AccountState>((set, get) => ({
  account: null,
  loaded: false,
  signingIn: false,
  error: null,
  load: () => {
    loading ??= (async () => {
      try {
        const current = accountStatus()
        // Its failure is heard below, however long the start takes.
        current.catch(() => undefined)
        const start = get().loaded ? null : await rememberedStart()
        if (start?.account && !get().loaded) set({ account: start.account, loaded: true })
        set({ account: keepUnchanged(get().account, await current), loaded: true })
      } catch {
        set({ loaded: true })
      } finally {
        loading = null
      }
    })()
    return loading
  },
  signIn: async () => {
    if (get().signingIn) return null
    set({ signingIn: true, error: null })
    try {
      const account = await accountSignIn()
      set({ account, signingIn: false })
      void useStore.getState().refresh()
      return account
    } catch (error) {
      set({ signingIn: false, error: String(error) })
      return null
    }
  },
  signOut: async () => {
    await accountSignOut().catch(() => undefined)
    set({ account: null, error: null })
    void useStore.getState().refresh()
  },
}))
