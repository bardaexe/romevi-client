// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// Messages (src/features/inbox/): the player's conversations and support tickets on the portal,
// from a button in the top bar.
export default {
  title: "Messages",
  open: "Messages",
  openWithUnread: { one: "Messages, {count} unread", other: "Messages, {count} unread" },
  close: "Close messages",
  back: "Back to messages",
  loading: "Loading messages",
  conversations: "Conversations",
  support: "Support",
  unread: { one: "{count} unread message", other: "{count} unread messages" },
  group: "Group",
  conversation: "Conversation",
  you: "You",
  noMessages: "No messages yet.",
  noChat: "Conversations are not available on the portal right now.",
  none: {
    title: "No messages yet",
    body: "Messages from your friends and answers from support show here. Start a conversation from a friend's profile on the portal.",
  },
  signedOut: {
    title: "Your messages",
    body: "Sign in to your ROME VI account to read your conversations and support answers.",
  },
  email: {
    title: "Confirm your email",
    body: "Confirm your account's email on the portal to create servers and assets and to share benchmark sessions.",
    action: "Open your account",
  },
  write: "Write a message",
  send: "Send",
  sendFailed: "Your message was not sent.",
  cannotSend: {
    not_friends: "You can message your friends only.",
    cannot_message: "You can't message this player now.",
  },
  ticket: {
    number: "Ticket #{number}",
    open: "Waiting for support",
    answered: "Support answered",
    closed: "Closed",
    staff: "ROME VI Support",
    replyOnPortal: "Reply on the portal",
    openOnPortal: "Open on the portal",
  },
  notify: {
    message: "New message from {name}",
    answered: "Support answered: {subject}",
    show: "Open",
  },
} as const
