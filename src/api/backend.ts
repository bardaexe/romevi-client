// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The one way to the launcher: its Tauri commands inside the window, the browser mock
// (src/dev/mock.ts) outside it. Which one is chosen once; every function in src/api goes through
// `backend()` or `act`.

import type { Account, Action, ActivityFeed, AgentEventsView, BenchSent, ChatThread, Friends, Inbox, LinkProbe, LocalServer, LogView, ProfileAnswer, ProjectVersions, ServerLink, ServerPage, Snapshot, TicketDetail, UpdateNotes } from "@/lib/types"
import type { BarInfo } from "./types/ingame-bar"

/** True inside the Tauri window; false in a plain browser (development, with a mock launcher). */
export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window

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
  localServer(): Promise<LocalServer | null>
  lanServers(): Promise<LocalServer[]>
  friendsList(): Promise<Friends | null>
  friendsRequest(username: string): Promise<"requested" | "friends">
  friendsAccept(id: string): Promise<void>
  friendsRemove(id: string): Promise<void>
  messagesInbox(): Promise<Inbox | null>
  messagesThread(id: string): Promise<ChatThread>
  messagesSend(id: string, text: string): Promise<void>
  messagesRead(id: string): Promise<void>
  messagesTicket(id: string): Promise<TicketDetail>
  accountStatus(): Promise<Account | null>
  accountSignIn(): Promise<Account>
  accountSignOut(): Promise<void>
  profileAnswer(answer: ProfileAnswer): Promise<void>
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

const tauriBackend: Backend = {
  snapshot: () => invoke("snapshot"),
  act: (action) => invoke("act", { action }),
  log: (from, repo) => invoke("log", { from, repo }),
  onChange: (listener) => listen("launcher://changed", listener),
  onLink: (listener) => listen("launcher://link", listener),
  takeLink: () => invoke("take_link"),
  probeLink: (link) => invoke("probe_link", { link }),
  agentEvents: (from) => invoke("agent_events", { from }),
  publicServers: (query, offset) => invoke("public_servers", { query, offset }),
  localServer: () => invoke("local_server"),
  lanServers: () => invoke("lan_servers"),
  friendsList: () => invoke("friends_list"),
  friendsRequest: (username) => invoke("friends_request", { username }),
  friendsAccept: async (id) => void (await invoke("friends_accept", { id })),
  friendsRemove: async (id) => void (await invoke("friends_remove", { id })),
  messagesInbox: () => invoke("messages_inbox"),
  messagesThread: (id) => invoke("messages_thread", { id }),
  messagesSend: async (id, text) => void (await invoke("messages_send", { id, text })),
  messagesRead: async (id) => void (await invoke("messages_read", { id })),
  messagesTicket: (id) => invoke("messages_ticket", { id }),
  accountStatus: () => invoke("account_status"),
  accountSignIn: () => invoke("account_sign_in"),
  accountSignOut: async () => void (await invoke("account_sign_out")),
  profileAnswer: async (answer) => void (await invoke("profile_answer", { answer })),
  benchSend: (payload) => invoke("bench_send", { payload }),
  projectUpdateNotes: (repo) => invoke("project_update_notes", { repo }),
  projectVersions: (repo) => invoke("project_versions", { repo }),
  buildActivityFeed: (id) => invoke("build_activity_feed", { id }),
  ingameBarInfo: () => invoke("ingame_bar_info"),
  ingameBarDo: async (what) => void (await invoke("ingame_bar_do", { what })),
}

let chosen: Promise<Backend> | null = null

/** The launcher, or in a plain browser the mock (loaded the first time it is asked for). */
export function backend(): Promise<Backend> {
  chosen ??= inTauri ? Promise.resolve(tauriBackend) : import("@/dev/mock").then((m) => m.mockBackend)
  return chosen
}

/** Sends one of the launcher's actions; the area files give each its answer's type. */
export async function act<T>(action: Action): Promise<T> {
  return (await backend()).act(action) as Promise<T>
}
