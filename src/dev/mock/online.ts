// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The portal in the mock: the server list, the server on this PC and the account.

import type { ProfileField, ProfileShares } from "@/api/types/permissions"
import type { Account, AddressFound, AddressQuestion, LocalServer, RecentAddress, Remembered, ServerJoinable, ServerLink, ServerListing, ServerPage } from "@/lib/types"
import { socialThen } from "./social"
import { changed, state } from "./state"

/** How long the mock portal takes to sign in, and to take a profile answer, in milliseconds. */
const SIGN_IN_DELAY_MS = 1200
/** The most servers one page of the mock list holds. */
const PAGE_SIZE = 500

let mockAccount: Account | null =
  new URLSearchParams(typeof location === "undefined" ? "" : location.search).get("account") === "signed-out"
    ? null
    : { id: "me", username: "player", nickname: "Player", roles: [], trusted: true }

/** How long the mock portal takes for the account and the server list, in milliseconds (`?wait`, mock/social.ts). */
const waited = () => new Promise((done) => setTimeout(done, Number(new URLSearchParams(location.search).get("wait") ?? 0)))

/** The portal's server list in the mock: `?servers=none` for an empty list, `?servers=down` for an error. */
let mockLinkTaken = false

function mockServers(query: string, offset: number): ServerPage {
  const mode = new URLSearchParams(location.search).get("servers")
  if (mode === "down") throw "Can't reach the server list. Check your connection."
  const since = new Date(Date.now() - 3 * 3600_000).toISOString()
  const all: ServerListing[] = mode === "none" ? [] : [
    { id: "1", name: "Vice Roleplay", description: "Serious roleplay, whitelisted jobs.", tags: ["roleplay", "english"], owner: "vicerp", region: "US", address: "203.0.113.10", port: 46060, players: 7, max_players: 8, game_mode: "free-roam", upvotes: 12, online_since: since, icon_url: null },
    { id: "2", name: "Leonida Freeroam", description: "", tags: ["freeroam"], owner: "leo", region: "DE", address: "203.0.113.24", port: 46060, players: 3, max_players: 8, game_mode: "free-roam", upvotes: 4, online_since: since, icon_url: null },
    { id: "3", name: "Port Gellhorn Racing", description: "Races every hour.", tags: ["racing"], owner: "pg", region: "", address: "198.51.100.7", port: 46061, players: 0, max_players: 6, game_mode: "free-roam", upvotes: 0, online_since: since, icon_url: null },
  ]
  const needle = query.trim().toLowerCase()
  const found = all.filter((s) => !needle || s.name.toLowerCase().includes(needle) || s.tags.some((t) => t.includes(needle)))
  return { total: found.length, servers: found.slice(offset, offset + PAGE_SIZE) }
}

/** A server's page in the mock (romevi/servers.rs `by_id`); `?link-offline=1` shows it offline. */
export function mockServerPage(id: string): ServerJoinable {
  const server = mockServers("", 0).servers.find((x) => x.id === id)
  if (!server) throw "This server is not on the server list: it may be private or gone."
  const offline = new URLSearchParams(location.search).get("link-offline") === "1"
  return {
    id: server.id,
    name: server.name,
    owner: server.owner,
    players: offline ? 0 : server.players,
    max_players: offline ? 0 : server.max_players,
    address: offline ? null : server.address,
    port: offline ? null : server.port,
    icon_url: server.icon_url,
    banner_url: null,
    description: server.description,
    tags: server.tags,
    region: server.region,
    details: server.id === "1" ? [{ label: "Discord", value: "https://discord.gg/example" }, { label: "Rules", value: "No random violence." }] : [],
    upvotes: server.upvotes,
    online: !offline,
    online_since: offline ? null : server.online_since,
    peak_24h: server.max_players,
  }
}

/** A logo and a banner for the mock's server on this PC (flat samples, as data addresses). */
const svg = (width: number, height: number, body: string) => `data:image/svg+xml;base64,${btoa(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}">${body}</svg>`)}`
const MOCK_LOCAL_ICON = svg(96, 96, '<rect width="96" height="96" fill="#e0457b"/><circle cx="48" cy="48" r="26" fill="#ffd166"/><rect y="60" width="96" height="36" fill="#3a1d5c"/>')
const MOCK_LOCAL_BANNER = svg(1500, 300, '<rect width="1500" height="300" fill="#3a1d5c"/><rect y="200" width="1500" height="100" fill="#e0457b"/><circle cx="1100" cy="190" r="90" fill="#ffd166"/>')

/** A server on this PC in the mock (romevi/local.rs): `?local=1` one with no portal page (no
 * portal id, not listed, or the portal unreachable); `?local=page` Vice Roleplay running here,
 * with its portal page and this PC's own numbers and address (its row leaves the list). */
export function mockLocal(): LocalServer | null {
  const mode = new URLSearchParams(location.search).get("local")
  if (mode === "1") return { id: "local-0f3c9a1e5b7d42c8086e1f2a3b4c5d6e", address: "127.0.0.1:46060", port: 46060, name: "My test server", mode: "free-roam", players: 1, capacity: 8, page: null }
  if (mode !== "page") return null
  const page: ServerJoinable = { ...mockServerPage("1"), icon_url: MOCK_LOCAL_ICON, banner_url: MOCK_LOCAL_BANNER, players: 1, max_players: 8, address: "127.0.0.1", port: 46060, online: true }
  return { id: page.id, address: "127.0.0.1:46060", port: 46060, name: page.name, mode: "free-roam", players: 1, capacity: 8, page }
}

/** Servers on the home network in the mock (romevi/lan.rs): `?lan=1` one besides this PC's. */
export function mockLan(): LocalServer[] {
  if (new URLSearchParams(location.search).get("lan") !== "1") return []
  return [{ id: "local-7a1c9a1e5b7d42c8086e1f2a3b4c5d6e", address: "192.168.1.20:46060", port: 46060, name: "Living room", mode: "free-roam", players: 2, capacity: 8, page: null }]
}

/** The addresses Direct connect joined before in the mock (online/direct.rs). */
let mockRecent: RecentAddress[] = [
  { address: "26.41.7.112:46060", name: "Friday night" },
  { address: "play.example.com:46061", name: "Vice Roleplay test" },
]

export const mockForgetAddress = (address: string) => {
  mockRecent = mockRecent.filter((known) => known.address !== address)
}

export function mockJoinedAddress(address: string) {
  const name = mockRecent.find((known) => known.address === address)?.name ?? "Friday night"
  mockForgetAddress(address)
  mockRecent = [{ address, name }, ...mockRecent]
}

/** Direct connect in the mock: a link names Vice Roleplay; `off…` gives no answer, `new…` a server
 * nobody vouches for, `other…` one whose key changed; anything else answers. */
async function mockLook(text: string): Promise<AddressFound> {
  await waited()
  const typed = text.replace(/\s|^https?:\/\//g, "")
  if (typed.includes("/")) return { kind: "listed", id: "1" }
  const address = typed.includes(":") ? typed : `${typed}:46060`
  if (typed.startsWith("off")) throw `No answer from ${address} within 5 seconds. If the server runs, the firewall on its PC may block it: Windows has to allow romevi-server there on private and on public networks.`
  const fingerprint = "3fa9 c1d2 e5b6 a798"
  const question: AddressQuestion | null = typed.startsWith("new") ? { why: "unknown", fingerprint } : typed.startsWith("other") ? { why: "changed", fingerprint, before: "8877 6655 4433 2211" } : null
  return { kind: "server", address, name: "Friday night", mode: "free-roam", players: 2, capacity: 8, question }
}

/** The portal's commands in the mock (main.rs public_servers, local_server, lan_servers, take_link, account_*, profile_shares). */
export const online = {
  publicServers: async (query: string, offset: number): Promise<ServerPage> => {
    await waited()
    return mockServers(query, offset)
  },
  // ?remembered=<minutes> (mock/social.ts); the saved account is always known.
  remembered: async (): Promise<Remembered> => ({
    ...socialThen,
    account: mockAccount,
    servers: socialThen.friends && { at: socialThen.friends.at, value: mockServers("", 0) },
  }),
  localServer: async (): Promise<LocalServer | null> => mockLocal(),
  lanServers: async (): Promise<LocalServer[]> => mockLan(),
  lookAtAddress: mockLook,
  recentAddresses: async (): Promise<RecentAddress[]> => mockRecent,
  saveViceModsToken: async (token: string): Promise<null> => {
    if (!token.startsWith("vmpat_")) throw "That is not a token of Vice Mods VI. It begins with vmpat_."
    state.viceModsSignedIn = true
    return null
  },
  // ?link=<id> previews a romevi://connect link that started the launcher; ?join=<id> a Join in Discord.
  takeLink: async (): Promise<ServerLink | null> => {
    const query = new URLSearchParams(location.search)
    const joined = query.get("join")
    const id = joined ?? query.get("link")
    if (!id || mockLinkTaken) return null
    mockLinkTaken = true
    if (state.play?.attached?.invited) {
      state.play = { ...state.play, attached: { ...state.play.attached, invited: false } }
      changed()
    }
    return { id, join: joined !== null }
  },
  // The account (romevi/account.rs): `?account=signed-out` previews signing in.
  accountStatus: async (): Promise<Account | null> => {
    await waited()
    return mockAccount
  },
  accountSignIn: async (): Promise<Account> => {
    await new Promise((r) => setTimeout(r, SIGN_IN_DELAY_MS))
    mockAccount = { id: "me", username: "player", nickname: "Player", roles: [], trusted: true }
    return mockAccount
  },
  accountSignOut: async (): Promise<void> => {
    mockAccount = null
  },
  profileShares: async (): Promise<ProfileShares> => state.profileShares,
  profileShare: async (server: string, field: ProfileField, allow: boolean): Promise<void> => {
    const servers = state.profileShares.servers.map((one) => (one.server_id === server ? { ...one, fields: { ...one.fields, [field]: allow ? ("shared" as const) : ("refused" as const) } } : one))
    state.profileShares = { ...state.profileShares, servers }
  },
}
