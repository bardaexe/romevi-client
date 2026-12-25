// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, beforeAll, expect, it, vi } from "vitest"
import { setLocale } from "@/i18n"
import { TooltipProvider } from "@/components/ui/tooltip"
import type { LocalServer, ServerJoinable, ServerListing } from "@/lib/types"
import { LOCAL_POLL_MS, useLocalServer, watchLocalServer } from "./local-server"
import { ServerPage } from "./server-page"
import { ServerList } from "./servers-view"

const localServer = vi.hoisted(() => vi.fn<() => Promise<unknown>>())
// The launcher's store reads the browser's storage; the list needs none of it here.
vi.mock("@/state/store", () => ({ useStore: Object.assign(() => null, { getState: () => ({ setView: () => undefined }) }) }))
vi.mock("@/state/refresh", () => ({ run: vi.fn() }))
vi.mock("@/api/servers", async (original) => ({ ...(await original<typeof import("@/api/servers")>()), localServer }))

const mine: LocalServer = {
  id: "local-0f3c9a1e5b7d42c8086e1f2a3b4c5d6e",
  address: "127.0.0.1:46060",
  port: 46060,
  name: "My test server",
  mode: "free-roam",
  players: 1,
  capacity: 8,
  page: null,
}

const ID = "0193b3f2-7c1a-7d2e-9f00-1234567890ab"

/** The portal's page for the server on this PC, merged with its own numbers (romevi/local.rs `with_page`). */
const page: ServerJoinable = {
  id: ID,
  name: "Vice Roleplay",
  owner: "vicerp",
  players: 1,
  max_players: 8,
  address: "127.0.0.1",
  port: 46060,
  icon_url: "https://portal.example/api/v1/public/servers/icon.png",
  banner_url: "https://portal.example/api/v1/public/servers/banner.png",
  description: "Serious roleplay, whitelisted jobs.",
  tags: ["roleplay", "english"],
  region: "US",
  details: [],
  upvotes: 12,
  online: true,
  online_since: null,
  peak_24h: 6,
}
const listed: LocalServer = { ...mine, id: ID, name: "Vice Roleplay", page }

/** The same server in the portal's list, at its public address. */
const row: ServerListing = {
  id: ID,
  name: "Vice Roleplay",
  description: "Serious roleplay, whitelisted jobs.",
  tags: ["roleplay", "english"],
  owner: "vicerp",
  region: "US",
  address: "203.0.113.10",
  port: 46060,
  players: 7,
  max_players: 8,
  game_mode: "free-roam",
  upvotes: 12,
  online_since: null,
  icon_url: null,
}
const other: ServerListing = { ...row, id: "0193b3f2-7c1a-7d2e-9f00-0000000000aa", name: "Leonida Freeroam", address: "203.0.113.24" }

beforeAll(() => setLocale("en"))
afterEach(() => {
  useLocalServer.setState({ server: null })
  localServer.mockReset()
  vi.useRealTimers()
})

const list = (servers: ServerListing[] = [], network: LocalServer[] = []) =>
  renderToStaticMarkup(
    <TooltipProvider>
      <ServerList servers={servers} at={Date.now()} error={null} busy={false} load={async () => undefined} local={useLocalServer.getState().server} network={network} />
    </TooltipProvider>,
  )

it("shows the server on this PC above the list while it answers, and hides it when it stops", async () => {
  localServer.mockResolvedValueOnce(mine)
  await useLocalServer.getState().probe()
  let html = list()
  expect(html).toContain("On this PC")
  expect(html).toContain("My test server")
  expect(html).toContain("Running on this PC")
  expect(html).toContain("free-roam")
  expect(html).toContain("127.0.0.1:46060")
  expect(html).toContain(">Join<")
  // Above the list's own empty state.
  expect(html.indexOf("My test server")).toBeLessThan(html.indexOf("No servers online"))

  localServer.mockResolvedValueOnce(null)
  await useLocalServer.getState().probe()
  html = list()
  expect(html).not.toContain("On this PC")
  expect(html).not.toContain("My test server")
  expect(html).toContain("No servers online")
})

it("hides the entry when the look fails", async () => {
  useLocalServer.setState({ server: mine })
  localServer.mockRejectedValueOnce("ipc failed")
  await useLocalServer.getState().probe()
  expect(useLocalServer.getState().server).toBeNull()
})

it("says Full when the server on this PC is full", () => {
  useLocalServer.setState({ server: { ...mine, players: 8 } })
  expect(list()).toContain(">Full<")
})

it("looks at once, then every few seconds until stopped", () => {
  vi.useFakeTimers()
  const probe = vi.fn(async () => undefined)
  const stop = watchLocalServer(probe)
  expect(probe).toHaveBeenCalledTimes(1)
  vi.advanceTimersByTime(LOCAL_POLL_MS * 2)
  expect(probe).toHaveBeenCalledTimes(3)
  stop()
  vi.advanceTimersByTime(LOCAL_POLL_MS * 5)
  expect(probe).toHaveBeenCalledTimes(3)
})

it("asks once when two looks overlap", async () => {
  let answer: (value: unknown) => void = () => undefined
  localServer.mockReturnValueOnce(new Promise((resolve) => (answer = resolve)))
  const first = useLocalServer.getState().probe()
  const second = useLocalServer.getState().probe()
  answer(mine)
  await Promise.all([first, second])
  expect(localServer).toHaveBeenCalledTimes(1)
  expect(useLocalServer.getState().server).toEqual(mine)
})

it("without a portal page the entry is bare and opens nothing", () => {
  useLocalServer.setState({ server: mine })
  const html = list()
  expect(html).toContain("My test server")
  // Its initial, no logo, and no button over the row to open a page.
  expect(html).not.toContain("<img")
  expect(html).not.toContain('aria-label="My test server"')
})

it("with its portal page the entry shows the logo, the portal name and tags, this PC's numbers, and opens its page", () => {
  useLocalServer.setState({ server: listed })
  const html = list([other])
  const entry = html.slice(0, html.indexOf("Leonida Freeroam"))
  expect(entry).toContain("On this PC")
  expect(entry).toContain('src="https://portal.example/api/v1/public/servers/icon.png"')
  expect(entry).toContain("Vice Roleplay")
  expect(entry).toContain("Running on this PC")
  expect(entry).toContain("roleplay")
  expect(entry).toContain('aria-label="Vice Roleplay"')
  // The address and the live numbers are this PC's server's own.
  expect(entry).toContain("127.0.0.1:46060")
  expect(entry).not.toContain("203.0.113.10")
  expect(entry).toMatch(/1<span class="[^"]*">\/ 8</)
})

it("the same server in the portal's list shows once, under On this PC", () => {
  useLocalServer.setState({ server: listed })
  let html = list([row, other])
  expect(html.match(/Vice Roleplay/g)?.length).toBe(2) // the row's name and its open button's label
  expect(html).not.toContain("203.0.113.10")
  expect(html).toContain("Leonida Freeroam")
  // The header still counts it.
  expect(html).toMatch(/Servers<\/div><div[^>]*>2</)
  // A bare entry hides nothing.
  useLocalServer.setState({ server: { ...mine, id: ID } })
  html = list([row, other])
  expect(html).toContain("203.0.113.10")
})

it("a server on this network with its portal page shows once, there, with its logo and page", () => {
  const near = { ...listed, address: "192.168.1.20:46060" }
  const html = list([row, other], [near])
  const entry = html.slice(html.indexOf("On this network"), html.indexOf("Leonida Freeroam"))
  expect(entry).toContain('src="https://portal.example/api/v1/public/servers/icon.png"')
  expect(entry).toContain('aria-label="Vice Roleplay"')
  expect(entry).toContain("192.168.1.20:46060")
  expect(html).not.toContain("203.0.113.10")
  // One whose page is not known hides nothing: what it names itself is only a claim.
  expect(list([row, other], [{ ...near, page: null }])).toContain("203.0.113.10")
})

it("the page of the server on this PC shows its portal page, this PC's numbers, and Join", () => {
  const html = renderToStaticMarkup(
    <TooltipProvider>
      <ServerPage id={ID} local={page} />
    </TooltipProvider>,
  )
  expect(html).toContain("Vice Roleplay")
  expect(html).toContain("Serious roleplay, whitelisted jobs.")
  expect(html).toContain('src="https://portal.example/api/v1/public/servers/banner.png"')
  expect(html).toContain("Running on this PC")
  expect(html).toContain(">Join<")
  expect(html).not.toContain("aria-busy")
})
