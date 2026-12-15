// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// For tests: installs a language pack from the repo's languages/ folder into the window, the way
// the store does with the launcher's `language_window` answer.
import { registerCatalog } from "./index"
import type { MessageTree } from "./types"

type PackFile = { default: { name: string; rtl: boolean; window: unknown } }
const FILES = import.meta.glob<PackFile>("../../languages/*.json", { eager: true })

/** Installs the repo's pack for `tag`. Throws when there is none. */
export function loadPack(tag: string) {
  const file = FILES[`../../languages/${tag}.json`]
  if (!file) throw new Error(`no pack languages/${tag}.json`)
  const pack = file.default
  registerCatalog(tag, { name: pack.name, rtl: pack.rtl }, pack.window as MessageTree)
}
