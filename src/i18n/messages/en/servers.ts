// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The server list page (src/features/servers/servers-view.tsx) and a server's page
// (server-page.tsx): listed servers online now, from the portal, as the portal shows them.
export default {
  title: "Server list",
  description: "Every listed server that is online now.",
  stats: {
    servers: "Servers",
    players: "Players",
  },
  /** The anti-cheat, on the list and in Settings › About (src/features/shared/anti-cheat.tsx). */
  antiCheat: {
    title: "Anti-cheat",
    none: "This launcher comes without the anti-cheat. Everything else works as usual, only protected servers can't be joined.",
    off: "Developer mode is on, so the game runs without the anti-cheat. That's normal, and only protected servers can't be joined.",
    installed: "The anti-cheat starts with the game and ends with it.",
    opening: "The anti-cheat is starting.",
    ready: "The anti-cheat is ready. The game is starting.",
    watching: "The anti-cheat is running beside the game. It ends when the game closes.",
    offline: "The anti-cheat can't reach the portal right now. It keeps trying.",
    refused: "Your account can't join protected servers right now. Your account page on the portal says why.",
    outdated: "The anti-cheat is out of date. It updates the next time you join a server.",
    stopped: "The anti-cheat stopped. It starts again the next time you join a server.",
  },
  search: "Search servers",
  by: "by {owner}",
  players: "{players}/{max}",
  copyAddress: "Copy address",
  copyFailed: "Copying failed. Select the text and copy it yourself.",
  empty: {
    title: "No servers online",
    body: "Servers appear here while they run with a license key.",
  },
  noMatch: {
    title: "No match",
    body: "Try another search or tag.",
  },
  failed: "The server list could not load.",
  retry: "Try again",
  join: "Join",
  full: "Full",
  joining: "Starting ROME VI…",
  /** Join of another server while the game plays on one. */
  switch: "Switch",
  /** Join of the server the game plays on now. */
  playing: "Playing",
  /** Join pressed in Discord for the server the game plays on now. */
  alreadyHere: "You are already playing on {name}.",
  /** Join pressed in Discord for a server with no free slot. */
  fullNow: "{name} is full right now. Try again in a moment.",
  switching: "Switching to {name}…",
  switchAsk: {
    title: "Leave {from} and join {to}?",
    body: "You leave this server and join the other one. Some switches restart the game.",
    dontAsk: "Don't ask again",
  },
  local: {
    title: "On this PC",
    line: "Running on this PC",
  },
  lan: {
    title: "On this network",
    line: "On your home network",
  },
  pickServer: "ROME VI plays online: pick a server and press Join.",
  page: {
    back: "Server list",
    online: "Online",
    offline: "Offline",
    about: "About",
    noAbout: "The owner has not written a description.",
    details: "Details",
    players: "Players",
    peak: "24-hour peak",
    upvotes: "Upvotes",
    region: "Region",
    onlineFor: "Online",
    copyLink: "Copy link",
    copied: "Copied",
    openPortal: "Open in browser",
    notFound: {
      title: "Server not found",
      body: "It may be unlisted or deleted.",
    },
  },
  // A server asks for some of the player's ROME VI profile (profile-prompt.tsx); the game shows the same.
  profile: {
    eyebrow: "Also shown in the game",
    title: "Share your ROME VI profile?",
    asks: "<b>{server}</b> asks to see:",
    fields: {
      avatar: "Your picture",
      username: "Your username",
      nickname: "Your nickname",
      email: "Your email address",
      about: "About you",
      screenshots: "Screenshots of your game",
    },
    always: "Always shared",
    screenshotsWarning: "Screenshots let the server take pictures of your game's screen while you play, without asking each time.",
    emailWarning: "Your email address lets the server's owner contact you outside the game. Share it only with a server you trust.",
    neverAsk: "Don't ask again for this server",
    later: "You can change this at any time on the ROME VI portal.",
    timeLeft: "{seconds} s left",
    share: "Share",
    refuse: "Don't share",
    failed: "Your answer did not reach the ROME VI portal: {error}",
  },
  link: {
    eyebrow: "Server link",
    title: "Join {name}?",
    body: "A link from the website asked to open this server. Nothing starts until you press Join.",
    by: "by {owner}",
    offline: "This server is not running right now.",
    loading: "Looking up the server…",
    cancel: "Not now",
  },
} as const
