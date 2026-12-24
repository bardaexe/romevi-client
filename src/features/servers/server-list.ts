// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { create } from "zustand"
import { publicServers } from "@/api/servers"
import type { ServerListing } from "@/lib/types"
import { rememberedStart } from "@/state/remembered"

/**
 * `next`, with the servers that are on screen (`shown`) in their places: a list that is read again
 * does not jump under the cursor. A new one comes after the one the portal has it after.
 */
export function inPlace(shown: ServerListing[], next: ServerListing[]): ServerListing[] {
  const fresh = new Map(next.map((server) => [server.id, server]))
  const list = shown.flatMap((server) => fresh.get(server.id) ?? [])
  const there = new Set(list.map((server) => server.id))
  next.forEach((server, place) => {
    if (there.has(server.id)) return
    const before = next[place - 1]
    list.splice(before ? list.findIndex((other) => other.id === before.id) + 1 : 0, 0, server)
    there.add(server.id)
  })
  return list
}

/** The portal's server list, kept while Servers is not open: the last known shows at once. */
interface ServerListState {
  servers: ServerListing[] | null
  /** When it was so, in milliseconds since 1970. */
  at: number | null
  error: string | null
  busy: boolean
  /** Servers opens: the last known in the portal's order, then the list read again. */
  open(): Promise<void>
  /** Reads the list again; one read at a time. */
  load(): Promise<void>
}

let loading: Promise<void> | null = null
/** The list as the portal ordered it last: busiest first. */
let ordered: ServerListing[] | null = null

export const useServerList = create<ServerListState>((set, get) => ({
  servers: null,
  at: null,
  error: null,
  busy: false,
  open: async () => {
    if (ordered) set({ servers: ordered })
    const read = get().load()
    const last = get().servers ? null : (await rememberedStart())?.servers
    if (last && !get().servers) {
      ordered = last.value.servers
      set({ servers: ordered, at: last.at })
    }
    await read
  },
  load: () => {
    loading ??= (async () => {
      set({ busy: true })
      try {
        const { servers } = await publicServers("", 0)
        ordered = servers
        set({ servers: inPlace(get().servers ?? [], servers), at: Date.now(), error: null })
      } catch (reason) {
        set({ error: String(reason) })
      } finally {
        loading = null
        set({ busy: false })
      }
    })()
    return loading
  },
}))
