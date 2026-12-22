// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The ROME VI portal: the account, the server list, friends.

/** The ROME VI account the launcher is signed in with (romevi/account.rs `Account`). */
export interface Account {
  /** The portal account's id; empty until the launcher refreshed an older sign-in. */
  id: string
  username: string
  nickname: string
  roles: string[]
  /** A confirmed email or a linked Google, Discord or Steam account: needed to share sessions. */
  trusted: boolean
}

/** One server in the portal's public list (romevi/servers.rs), busiest first. */
export interface ServerListing {
  id: string
  name: string
  description: string
  tags: string[]
  owner: string
  /** The owner's user id on the portal (not shown). */
  owner_id?: string | null
  /** The server's country, ISO 3166-1 two letters, or empty. */
  region: string
  address: string
  port: number
  players: number
  max_players: number
  game_mode: string
  upvotes: number
  online_since: string | null
  /** An absolute address on the portal. */
  icon_url: string | null
}

/** One line of a server page's details, as its owner wrote it: text only. */
export interface ServerDetail {
  label: string
  value: string
}

/** One server as Join, romevi://connect links and its page see it (romevi/servers.rs `Joinable`). */
export interface ServerJoinable {
  id: string
  name: string
  owner: string
  players: number
  max_players: number
  /** Null while the server is not running. */
  address: string | null
  port: number | null
  /** Absolute addresses on the portal. */
  icon_url: string | null
  banner_url: string | null
  description: string
  tags: string[]
  region: string
  details: ServerDetail[]
  upvotes: number
  online: boolean
  online_since: string | null
  /** The most players at once in the last 24 hours. */
  peak_24h: number
}

/** A ROME VI server running on this PC, or on the home network (romevi/lan.rs), found without the
 * portal (romevi/local.rs `LocalServer`). */
export interface LocalServer {
  /** Its portal id when it names one (romevi/local.rs `with_page`); else `local-<world>`, never a portal id. */
  id: string
  /** `127.0.0.1:<port>`, or the home network address it answered from. */
  address: string
  port: number
  /** The portal's name for it when it has a page there; else its own. */
  name: string
  mode: string
  players: number
  capacity: number
  /** Its page on the portal when the portal lists it: what the owner set there, with this
   * server's own players, slots and address (`127.0.0.1`), and online. */
  page: ServerJoinable | null
}

/** A player on the portal (romevi/friends.rs `Person`). */
export interface FriendPerson {
  id: string
  username: string
  nickname: string
  /** An absolute address on the portal; null: no picture of their own. */
  avatar_url: string | null
}

/** A friend, and the listed server they play on (romevi/friends.rs `Friend`). */
export interface Friend extends FriendPerson {
  /** Has the portal or the launcher open, or plays. */
  online: boolean
  playing: boolean
  server: { id: string; name: string; icon_url: string | null } | null
}

/** The friends list (romevi/friends.rs `Friends`). */
export interface Friends {
  friends: Friend[]
  incoming: FriendPerson[]
  outgoing: FriendPerson[]
}

export interface ServerPage {
  total: number
  servers: ServerListing[]
}

/** A server the player was sent to from outside the launcher (online/links.rs `Link`). */
export type ServerLink = {
  id: string
  /** The player pressed Join in Discord: joined at once. False: a web link, which only shows the server. */
  join: boolean
}
