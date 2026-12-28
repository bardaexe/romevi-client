// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { renderToStaticMarkup } from "react-dom/server"
import { expect, it, vi } from "vitest"
import type { RunningCapture, ServerPermissions } from "@/api/types/permissions"
import { t } from "@/i18n"
import { ServerPermissionRows, together } from "./server-permissions"

const LIMIT = 536_870_912
const state = vi.hoisted(() => ({ snap: { server_permissions: [] as ServerPermissions[], captures_running: [] as RunningCapture[], late_files_limit: 0, vice_mods_signed_in: false } }))
vi.mock("@/state/store", () => ({ useStore: (select: (s: typeof state) => unknown) => select(state) }))
vi.mock("@/state/refresh", () => ({ run: vi.fn(), scheduleRefresh: vi.fn() }))

const html = (text: string) => text.replaceAll("'", "&#x27;")
const LEAF: ServerPermissions = {
  server: "srv",
  name: "Leaf City",
  answers: [
    { kind: "microphone", allowed: true, visit: true },
    { kind: "screenshots", allowed: false, visit: false },
    { kind: "late_files", allowed: true, visit: false },
    { kind: "site", what: "https://cdn.example.com", allowed: true, visit: false },
  ],
  files_bytes: 9_000_000,
  mods: null,
  last_screenshot: 1_798_200_000,
  late_files_bytes: 1_048_576,
}

it("says so when no server has an answer and none records", () => {
  const markup = renderToStaticMarkup(<ServerPermissionRows />)
  expect(markup).toContain(t("settings.permissions.none"))
  expect(markup).toContain(t("settings.permissions.runningNone"))
})

it("lists each server's answers with a switch, a visit's with Take back, and what runs with End", () => {
  state.snap = { vice_mods_signed_in: false, server_permissions: [LEAF], late_files_limit: LIMIT, captures_running: [{ server: "srv", id: 4, name: "Leaf City", kind: "screen", since: 1_798_200_000 }] }
  const markup = renderToStaticMarkup(<ServerPermissionRows />)
  expect(markup.match(/role="switch"/g)).toHaveLength(4)
  expect(markup.match(/aria-checked="false"/g)).toHaveLength(1)
  for (const key of ["visit", "takeBack", "forget", "end"] as const) expect(markup).toContain(t(`settings.permissions.${key}`))
  expect(markup).toContain("cdn.example.com")
  expect(markup).toContain(html(t("servers.permissions.microphone")))
  expect(markup).toContain(t("settings.permissions.lateFiles", { used: "1.0 MB", limit: "512 MB" }))
})

it("puts the portal's answers with the server's, and lists servers that have only those", () => {
  const servers = [
    { server_id: "srv", name: "Leaf City", fields: { email: "refused" as const } },
    { server_id: "only", name: "Bay", fields: { about: "shared" as const } },
    { server_id: "none", name: "Nobody", fields: { nickname: "shared" as const } },
  ]
  const all = together([LEAF], { email_verified: true, servers })
  expect(all.map(({ entry }) => entry.name)).toEqual(["Bay", "Leaf City"])
  expect(all[1].fields).toEqual({ email: "refused" })
  expect(together([LEAF], null)).toHaveLength(1)
})

it("has one switch for all of a server's mods, and adds or removes the token for Vice Mods", () => {
  const only = { ...LEAF, answers: [], files_bytes: null, mods: { count: 3, programs: 1 } }
  state.snap = { ...state.snap, server_permissions: [only], captures_running: [] }
  const markup = renderToStaticMarkup(<ServerPermissionRows />)
  expect(markup.match(/role="switch"/g)).toHaveLength(1)
  expect(markup).toContain(html(t("servers.mods.name", { count: 3 })))
  expect(markup).toContain(html(t("settings.permissions.modsPrograms", { count: 1 })))
  expect(markup).toContain(t("settings.permissions.viceModsAdd"))
  state.snap = { ...state.snap, vice_mods_signed_in: true }
  expect(renderToStaticMarkup(<ServerPermissionRows />)).toContain(t("settings.permissions.viceModsRemove"))
})
