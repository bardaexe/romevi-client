// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The server list, the server on this PC and those on the home network (main.rs public_servers,
// local_server, lan_servers).

import { backend } from "./backend"
import type { AddressFound, LocalServer, RecentAddress, ServerPage } from "./types/online"

/** A page of the portal's public server list (main.rs public_servers); errors are sentences. */
export async function publicServers(query: string, offset = 0): Promise<ServerPage> {
  return (await backend()).publicServers(query, offset)
}

/** The ROME VI server running on this PC (main.rs local_server), or null: a quick look, off the window's thread. */
export async function localServer(): Promise<LocalServer | null> {
  return (await backend()).localServer()
}

/** The ROME VI servers on the home network and this PC (main.rs lan_servers): what answers within about a second and a half. */
export async function lanServers(): Promise<LocalServer[]> {
  return (await backend()).lanServers()
}

/** What an address or link leads to (online/direct.rs): nothing is joined, and nothing of the player's sent. Errors are sentences. */
export async function lookAtAddress(text: string): Promise<AddressFound> {
  return (await backend()).lookAtAddress(text)
}

/** The addresses Direct connect joined last, the newest first. */
export async function recentAddresses(): Promise<RecentAddress[]> {
  return (await backend()).recentAddresses()
}
