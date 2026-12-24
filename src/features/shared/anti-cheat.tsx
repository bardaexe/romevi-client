// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useT } from "@/i18n"
import type { AntiCheatState } from "@/lib/types"
import { useStore } from "@/state/store"

/** The states in which protected servers can't be joined: said on the server list. */
const SAID: AntiCheatState[] = ["none", "off", "offline", "refused", "outdated", "stopped"]

/** How the anti-cheat is, and the sentence that says so. */
export function useAntiCheat() {
  const t = useT()
  const state = useStore((s) => s.snap?.brand.anti_cheat ?? "none")
  return { state, text: t(`servers.antiCheat.${state}`) }
}

/** The line over the server list while protected servers can't be joined. */
export function AntiCheatNotice() {
  const { state, text } = useAntiCheat()
  const known = useStore((s) => s.snap !== null)
  if (!known || !SAID.includes(state)) return null
  return <p className="mb-6 text-secondary text-fg-3">{text}</p>
}
