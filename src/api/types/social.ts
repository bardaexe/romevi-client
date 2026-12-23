// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The calls of the portal's shared friends, messages and support (`@romevi/social`), as the window
// sends them to the launcher (src-tauri/src/online/social.rs `Call`). The answers are the portal's
// own JSON, typed by the package's `SocialApi`.

export type SocialCall =
  | { name: "friends" | "chatToken" | "tickets" }
  | { name: "requestFriend"; username: string }
  | { name: "acceptFriend" | "removeFriend" | "blockPerson" | "unblockPerson" | "profile" | "startDirect"; user: string }
  | { name: "report"; kind: string; target: string; reason: string; details: string }
  | { name: "conversation" | "deleteGroup" | "ticket" | "closeTicket"; id: string }
  | { name: "sendMessage"; conversation: string; text: string }
  | { name: "markRead"; conversation: string }
  | { name: "createGroup"; group: string; members: string[] }
  | { name: "renameGroup"; id: string; group: string }
  | { name: "addMembers"; id: string; members: string[] }
  | { name: "removeMember"; id: string; user: string }
  | { name: "openTicket"; subject: string; category: string; body: string }
  | { name: "replyToTicket"; id: string; body: string }

/** Why a call did not work (social.rs `Failure`): the portal's status, code and message; status 0 when it did not answer. */
export interface SocialRefusal {
  status: number
  code: string
  message: string
}
