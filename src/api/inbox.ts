// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The player's messages on the portal (main.rs messages_*). Errors are sentences.

import { backend } from "./backend"
import type { ChatThread, Inbox, TicketDetail } from "./types/inbox"

/** Conversations and support tickets; null when signed out. */
export async function messagesInbox(): Promise<Inbox | null> {
  return (await backend()).messagesInbox()
}

/** One conversation with its latest messages. */
export async function messagesThread(id: string): Promise<ChatThread> {
  return (await backend()).messagesThread(id)
}

/** Writes in a conversation as the player. */
export async function messagesSend(id: string, text: string): Promise<void> {
  return (await backend()).messagesSend(id, text)
}

/** Marks a conversation read, on the portal too. */
export async function messagesRead(id: string): Promise<void> {
  return (await backend()).messagesRead(id)
}

/** One support ticket with its messages. */
export async function messagesTicket(id: string): Promise<TicketDetail> {
  return (await backend()).messagesTicket(id)
}
