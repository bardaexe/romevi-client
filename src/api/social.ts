// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The calls the portal's shared friends, messages and support make, answered by the launcher
// (src-tauri/src/online/social.rs), which holds the account's token. A call the package's
// `SocialApi` gains and this file lacks is a type error.

import type { RequestFailure, SocialApi } from "@romevi/social"
import { backend } from "./backend"
import type { Kept, SocialCall, SocialLine, SocialNews, SocialRefusal, SocialSummary } from "./types/social"

/** A refused call as the package reads one: the portal's status, code and message. */
export class SocialError extends Error implements RequestFailure {
  readonly status: number
  readonly code: string

  constructor(refusal: SocialRefusal) {
    super(refusal.message)
    this.status = refusal.status
    this.code = refusal.code
  }
}

function isRefusal(reason: unknown): reason is SocialRefusal {
  return typeof reason === "object" && reason !== null && "status" in reason && "code" in reason
}

async function ask<Answer>(call: SocialCall): Promise<Answer> {
  try {
    return (await (await backend()).social(call)) as Answer
  } catch (reason) {
    throw new SocialError(isRefusal(reason) ? reason : { status: 0, code: "launcher", message: String(reason) })
  }
}

/** The package's calls, but for its live connection's (`liveChat`). */
export const socialApi: Omit<SocialApi, "chatToken"> = {
  friends: () => ask({ name: "friends" }),
  requestFriend: (username) => ask({ name: "requestFriend", username }),
  acceptFriend: (user) => ask({ name: "acceptFriend", user }),
  removeFriend: (user) => ask({ name: "removeFriend", user }),
  blockPerson: (user) => ask({ name: "blockPerson", user }),
  unblockPerson: (user) => ask({ name: "unblockPerson", user }),
  profile: (user) => ask({ name: "profile", user }),
  report: (kind, target, reason, details) => ask({ name: "report", kind, target, reason, details }),

  conversation: (id) => ask({ name: "conversation", id }),
  sendMessage: (conversation, text) => ask({ name: "sendMessage", conversation, text }),
  markRead: (conversation) => ask({ name: "markRead", conversation }),
  startDirect: (user) => ask({ name: "startDirect", user }),
  createGroup: (group, members) => ask({ name: "createGroup", group, members }),
  renameGroup: (id, group) => ask({ name: "renameGroup", id, group }),
  addMembers: (id, members) => ask({ name: "addMembers", id, members }),
  removeMember: (id, user) => ask({ name: "removeMember", id, user }),
  deleteGroup: (id) => ask({ name: "deleteGroup", id }),

  tickets: () => ask({ name: "tickets" }),
  ticket: (id) => ask({ name: "ticket", id }),
  openTicket: (subject, category, body) => ask({ name: "openTicket", subject, category, body }),
  replyToTicket: (id, body) => ask({ name: "replyToTicket", id, body }),
  closeTicket: (id) => ask({ name: "closeTicket", id }),
}

/** What the live connection reads (live-chat.ts). */
export interface ChatCalls {
  conversations(): Promise<{ conversations: SocialSummary[]; unread: number }>
  /** A conversation's latest messages, or those before the message `before`. */
  thread(id: string, before: string | null): Promise<{ messages: SocialLine[] }>
  /** The latest messages as last known, at once; null when they are not. */
  lastThread(id: string): Promise<Kept<{ messages: SocialLine[] }> | null>
  /** What happened since the place `after`: answered when something did, or after a while. */
  news(after: string | null): Promise<SocialNews>
}

export const chatCalls: ChatCalls = {
  conversations: () => ask({ name: "conversations" }),
  thread: (id, before) => ask({ name: "thread", id, before }),
  lastThread: (id) => ask({ name: "lastThread", id }),
  news: (after) => ask({ name: "news", after }),
}
