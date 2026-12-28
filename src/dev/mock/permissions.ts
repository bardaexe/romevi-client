// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// What servers may do, in the mock: a join's question of each size, and the answers in Settings.

import type { JoinPrompt, ProfileShares, ServerMod, ServerPermissions, Wish } from "@/api/types/permissions"

const VICE = "0193b7d2-aaaa-7000-8000-000000000001"
const LATE_FILES_LIMIT = 512 * 1024 * 1024
const FILES = { download_bytes: 1_932_735_283, files: 412, total_bytes: 2_469_606_195, free_bytes: 103_079_215_104 }

const wish = (kind: Wish["kind"], resource: string, reason: string, more: Partial<Wish> = {}): Wish => ({ kind, reasons: [{ resource, reason }], more: 0, ...more })
const MICROPHONE = wish("microphone", "voicemail", "Leave a voicemail your friends hear later")
const EVERYTHING: Wish[] = [
  MICROPHONE,
  wish("screen", "referee", "Reviews of races and fights when players disagree about what happened", { more: 2 }),
  wish("screenshots", "reports", "Staff look at your screen when you are reported"),
  wish("profile", "shop", "We send your receipts there", { what: "email" }),
  wish("profile", "phone", "Your profile in the city's phone book", { what: "about" }),
  wish("late_files", "events", "New event maps arrive while you play"),
  ...["cdn.example.com", "radio.example.net", "maps.example.org"].map((site) => wish("site", "hud", "Pictures and the radio stream", { what: `https://${site}` })),
]

const mod = (name: string, change: Partial<ServerMod>): ServerMod => {
  const id = name.toLowerCase().replaceAll(" ", "-")
  return { id, name, version: "1.4.0", creator: "example-maker", license: "MIT", source: "github", page: "https://github.com/example/mod", program: false, size: 18_874_368, news: "new", report: "https://portal.romevi.net/report-mod", ...change }
}
const BENCHES = [mod("Better benches", {}), mod("Neon signs", { source: "own", license: "", page: "", news: null, size: 73_400_320 })]
const MODS = { list: BENCHES, download_bytes: 92_274_688, free_bytes: 103_079_215_104 }
const PROGRAMS = { ...MODS, list: [mod("Trainer menu", { program: true, news: "changed", version: "2.0", size: 4_194_304 }), ...BENCHES] }

/** The question before a join: `1` one wish, `files` only files, `restart` a restart alone, `many` everything at once,
 * `mods` the server's mods, `programs` with a program among them, `crashed` one that ended the game, `token` the token for Vice Mods. */
export function joinPrompt(which: string | null): JoinPrompt | null {
  if (!which) return null
  const alone: JoinPrompt = { id: "join-1", restart: false, name: "Vice Roleplay", files: null, wishes: [], email_verified: true, mods: null, try_again: null, vice_mods: null, late_files_limit: LATE_FILES_LIMIT }
  if (which === "mods") return { ...alone, mods: MODS }
  if (which === "programs") return { ...alone, mods: PROGRAMS, wishes: EVERYTHING.filter((one) => one.kind === "site" || one.kind === "screenshots") }
  if (which === "token") return { ...alone, vice_mods: "missing" }
  if (which === "crashed") return { ...alone, try_again: "Trainer menu" }
  const wishes = which === "many" ? EVERYTHING : which === "files" || which === "restart" ? [] : [MICROPHONE]
  return { ...alone, restart: which === "restart", files: which === "1" || which === "restart" ? null : FILES, wishes, email_verified: which !== "unconfirmed" }
}

export const SAMPLE_PERMISSIONS: ServerPermissions[] = [
  {
    server: VICE,
    name: "Vice Roleplay",
    answers: [
      { kind: "microphone", allowed: true, visit: true },
      { kind: "screenshots", allowed: true, visit: false },
      { kind: "late_files", allowed: true, visit: false },
      { kind: "site", what: "https://cdn.example.com", allowed: true, visit: false },
      { kind: "site", what: "https://tracker.example.net", allowed: false, visit: false },
    ],
    files_bytes: 2_469_606_195,
    mods: { count: 3, programs: 1 },
    last_screenshot: 1_798_200_000,
    late_files_bytes: 41_943_040,
  },
]
export const SAMPLE_SHARES: ProfileShares = { email_verified: true, servers: [{ server_id: VICE, name: "Vice Roleplay", fields: { email: "refused", about: "shared" } }] }
export { LATE_FILES_LIMIT }
