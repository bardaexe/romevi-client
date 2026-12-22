// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The portal in the mock: the server list, the server on this PC, friends and the account.

import type { Account, Friends, LocalServer, ProfileAnswer, ServerJoinable, ServerLink, ServerListing, ServerPage } from "@/lib/types"
import { changed, state } from "./state"

/** How long the mock portal takes to sign in, and to take a profile answer, in milliseconds. */
const SIGN_IN_DELAY_MS = 1200
/** The most servers one page of the mock list holds. */
const PAGE_SIZE = 500
const ANSWER_DELAY_MS = 400

let mockAccount: Account | null =
  new URLSearchParams(typeof location === "undefined" ? "" : location.search).get("account") === "signed-out"
    ? null
    : { id: "me", username: "player", nickname: "Player", roles: [], trusted: true }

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

/** The friends list in the mock (romevi/friends.rs): `?friends=none` for none, `?friends=down` for an error. */
let mockFriendList: Friends = {
  friends: [
    { id: "f1", username: "ana", nickname: "Ana", avatar_url: null, online: true, playing: true, server: { id: "1", name: "Vice Roleplay", icon_url: null } },
    { id: "f2", username: "marco", nickname: "Marco", avatar_url: null, online: true, playing: true, server: null },
    { id: "f3", username: "jules", nickname: "Jules", avatar_url: null, online: true, playing: false, server: null },
  ],
  incoming: [{ id: "f4", username: "kai", nickname: "Kai", avatar_url: null }],
  outgoing: [{ id: "f5", username: "rin", nickname: "Rin", avatar_url: null }],
}

function mockFriends(): Friends | null {
  if (!mockAccount) return null
  const mode = new URLSearchParams(location.search).get("friends")
  if (mode === "down") throw "Could not reach the ROME VI portal."
  if (mode === "none") return { friends: [], incoming: [], outgoing: [] }
  return mockFriendList
}

function mockDropPerson(id: string) {
  mockFriendList = {
    friends: mockFriendList.friends.filter((f) => f.id !== id),
    incoming: mockFriendList.incoming.filter((p) => p.id !== id),
    outgoing: mockFriendList.outgoing.filter((p) => p.id !== id),
  }
}

/** The portal's commands in the mock (main.rs public_servers, local_server, lan_servers, take_link, friends_*, account_*, profile_answer). */
export const online = {
  publicServers: async (query: string, offset: number): Promise<ServerPage> => mockServers(query, offset),
  localServer: async (): Promise<LocalServer | null> => mockLocal(),
  lanServers: async (): Promise<LocalServer[]> => mockLan(),
  // ?link=<id> previews a romevi://connect link that started the launcher; ?join=<id> a Join in Discord.
  takeLink: async (): Promise<ServerLink | null> => {
    const query = new URLSearchParams(location.search)
    const joined = query.get("join")
    const id = joined ?? query.get("link")
    if (!id || mockLinkTaken) return null
    mockLinkTaken = true
    return { id, join: joined !== null }
  },
  friendsList: async (): Promise<Friends | null> => mockFriends(),
  friendsRequest: async (username: string): Promise<"requested" | "friends"> => {
    const name = username.trim().replace(/^@/, "").toLowerCase()
    if (name === "nobody") throw "No player has that username."
    const asked = mockFriendList.incoming.find((p) => p.username === name)
    if (asked) {
      mockDropPerson(asked.id)
      mockFriendList.friends.push({ ...asked, online: false, playing: false, server: null })
      return "friends"
    }
    mockFriendList.outgoing.push({ id: `new-${name}`, username: name, nickname: name, avatar_url: null })
    return "requested"
  },
  friendsAccept: async (id: string): Promise<void> => {
    const person = mockFriendList.incoming.find((p) => p.id === id)
    mockDropPerson(id)
    if (person) mockFriendList.friends.push({ ...person, online: false, playing: false, server: null })
  },
  friendsRemove: async (id: string): Promise<void> => mockDropPerson(id),
  // The account (romevi/account.rs): `?account=signed-out` previews signing in.
  accountStatus: async (): Promise<Account | null> => mockAccount,
  accountSignIn: async (): Promise<Account> => {
    await new Promise((r) => setTimeout(r, SIGN_IN_DELAY_MS))
    mockAccount = { id: "me", username: "player", nickname: "Player", roles: [], trusted: true }
    return mockAccount
  },
  accountSignOut: async (): Promise<void> => {
    mockAccount = null
  },
  profileAnswer: async (answer: ProfileAnswer): Promise<void> => {
    await new Promise((r) => setTimeout(r, ANSWER_DELAY_MS))
    if (state.profilePrompt?.id === answer.id) state.profilePrompt = null
    changed()
  },
}
