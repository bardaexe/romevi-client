// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The one way to the launcher: its Tauri commands inside the window, the same commands through the
// overlay's program in the game (social-link.ts), the browser mock (src/dev/mock.ts) outside both.
// Which one is chosen once; every function in src/api goes through `backend()` or `act`.

import type { Account, Action, ActivityFeed, AddressFound, AgentEventsView, BenchSent, LinkProbe, LocalServer, LogView, ProjectVersions, RecentAddress, Remembered, ServerLink, ServerPage, Snapshot, SocialCall, UpdateNotes } from "@/lib/types"
import { inGame } from "@/lib/shell"
import { invokeFromOverlay, onOverlayChange } from "./social-link"
import type { BarInfo } from "./types/ingame-bar"
import type { ProfileField, ProfileShares } from "./types/permissions"

/** True inside the Tauri window; false in a plain browser (development, with a mock launcher). */
export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window

/** A plain browser: the mock answers. */
export const isMock = !inTauri && !inGame

/** Everything the window asks the launcher, as main.rs's commands and events offer it. */
export interface Backend {
  snapshot(): Promise<Snapshot>
  act(action: Action): Promise<unknown>
  log(from: number, repo?: string): Promise<LogView>
  /** Calls `listener` when the launcher's state changed; returns the way to stop. */
  onChange(listener: () => void): Promise<() => void>
  /** Calls `listener` when a romevi:// link arrives; returns the way to stop. */
  onLink(listener: () => void): Promise<() => void>
  takeLink(): Promise<ServerLink | null>
  probeLink(link: string): Promise<LinkProbe>
  agentEvents(from: number): Promise<AgentEventsView>
  publicServers(query: string, offset: number): Promise<ServerPage>
  /** The last known of what the pages show; the portal is not asked. */
  remembered(): Promise<Remembered>
  localServer(): Promise<LocalServer | null>
  lanServers(): Promise<LocalServer[]>
  /** What an address or link leads to; errors are sentences. */
  lookAtAddress(text: string): Promise<AddressFound>
  recentAddresses(): Promise<RecentAddress[]>
  /** Checks the token at Vice Mods and keeps it on this PC; the launcher's window only. */
  saveViceModsToken(token: string): Promise<null>
  /** A call of the friends, messages and support views; a refusal is thrown as a `SocialRefusal`. */
  social(call: SocialCall): Promise<unknown>
  accountStatus(): Promise<Account | null>
  accountSignIn(): Promise<Account>
  accountSignOut(): Promise<void>
  profileShares(): Promise<ProfileShares>
  profileShare(server: string, field: ProfileField, allow: boolean): Promise<void>
  benchSend(payload: string): Promise<BenchSent>
  projectUpdateNotes(repo: string): Promise<UpdateNotes>
  projectVersions(repo: string): Promise<ProjectVersions>
  buildActivityFeed(id: string): Promise<ActivityFeed>
  ingameBarInfo(): Promise<BarInfo | null>
  ingameBarDo(what: "launcher" | "stop"): Promise<void>
}

type TauriCore = typeof import("@tauri-apps/api/core")
let core: Promise<TauriCore> | null = null

/** Tauri's own `invoke`, its module imported once. */
export async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  core ??= import("@tauri-apps/api/core")
  return (await core).invoke<T>(command, args)
}

async function listen(event: string, listener: () => void): Promise<() => void> {
  const { listen } = await import("@tauri-apps/api/event")
  return listen(event, () => listener())
}

/** How a shell calls the launcher's commands and hears of its events. */
interface Way {
  invoke<T>(command: string, args?: Record<string, unknown>): Promise<T>
  listen(event: string, listener: () => void): Promise<() => void>
}

/** The overlay's: "changed" is the only event it hears; links come to the window. */
const overlayWay: Way = {
  invoke: invokeFromOverlay,
  listen: async (event, listener) => (event === "launcher://changed" ? onOverlayChange(listener) : () => undefined),
}

const commands = ({ invoke, listen }: Way): Backend => ({
  snapshot: () => invoke("snapshot"),
  act: (action) => invoke("act", { action }),
  log: (from, repo) => invoke("log", { from, repo }),
  onChange: (listener) => listen("launcher://changed", listener),
  onLink: (listener) => listen("launcher://link", listener),
  takeLink: () => invoke("take_link"),
  probeLink: (link) => invoke("probe_link", { link }),
  agentEvents: (from) => invoke("agent_events", { from }),
  publicServers: (query, offset) => invoke("public_servers", { query, offset }),
  remembered: () => invoke("remembered"),
  localServer: () => invoke("local_server"),
  lanServers: () => invoke("lan_servers"),
  lookAtAddress: (text) => invoke("look_at_address", { text }),
  recentAddresses: () => invoke("recent_addresses"),
  saveViceModsToken: (token) => invoke("save_vice_mods_token", { token }),
  social: (call) => invoke("social", { call }),
  accountStatus: () => invoke("account_status"),
  accountSignIn: () => invoke("account_sign_in"),
  accountSignOut: async () => void (await invoke("account_sign_out")),
  profileShares: () => invoke("profile_shares"),
  profileShare: async (server, field, allow) => void (await invoke("profile_share", { server, field, allow })),
  benchSend: (payload) => invoke("bench_send", { payload }),
  projectUpdateNotes: (repo) => invoke("project_update_notes", { repo }),
  projectVersions: (repo) => invoke("project_versions", { repo }),
  buildActivityFeed: (id) => invoke("build_activity_feed", { id }),
  ingameBarInfo: () => invoke("ingame_bar_info"),
  ingameBarDo: async (what) => void (await invoke("ingame_bar_do", { what })),
})

let chosen: Promise<Backend> | null = null

/** The launcher, or in a plain browser the mock (loaded the first time it is asked for). */
export function backend(): Promise<Backend> {
  chosen ??= !isMock ? Promise.resolve(commands(inGame ? overlayWay : { invoke, listen })) : import("@/dev/mock").then((m) => m.mockBackend)
  return chosen
}

/** Sends one of the launcher's actions; the area files give each its answer's type. */
export async function act<T>(action: Action): Promise<T> {
  return (await backend()).act(action) as Promise<T>
}
