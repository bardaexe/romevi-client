// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The overlay in the game (src/social/), and its row in the launcher's Settings. Players know it as
// ROME VI. Its old working title is another company's mark (src/i18n/marks.test.ts).
export default {
  tabs: {
    label: "ROME VI",
    servers: "Servers",
    game: "Game",
    settings: "Settings",
  },
  /** The button beside the close button: the overlay as a panel with the game around it, or over the whole screen. */
  compact: "Compact",
  fullScreen: "Full screen",
  close: "Close and go back to the game",
  account: "Your account",
  /** Under the sign-in: a page of a server could imitate the overlay, this one never asks. */
  neverAsks: "ROME VI never asks for a password, a code or a payment in the game. You sign in on the portal, in your browser.",
  gone: "The launcher does not answer. Close the game and start it from the launcher again.",
  /** A web link in the game: nothing opens a browser over it. */
  linkCopied: "Link copied. Open it in your browser when you leave the game.",
  message: "New message from {name}",
  game: {
    none: "No game is running",
    noneHint: "Start one from the launcher.",
    tabs: { overview: "Overview", log: "Log", changes: "Changes", notes: "Notes" },
    server: "Server",
    servers: "{name}, {address}",
    /** Under the server's name while the game is not on it. */
    connecting: "Connecting to the server",
    lost: "The connection to the server is lost",
    lostFor: "The connection to the server is lost. The game tries to get back on it for {seconds} s more.",
    version: "Version",
    /** A game another launcher started, with ROME VI in it. */
    single: "Single player",
    runtime: "Game runtime",
    runtimeNew: "{runtime}, a version ROME VI has not been tried with",
    romevi: "ROME VI in the game",
    updating: "{version}. A newer version is downloading.",
    updateReady: "{version}. {next} is ready: the game uses it the next time it starts.",
    updateFailed: "{version}. A newer version could not be installed: {why}",
    others: "Other mods",
    othersUnknown: "Being looked for",
    othersNone: "None",
    othersOut: "Left out while you are on a server",
    othersFound: "{names}. They stay as they are in single player; online ROME VI plays alone.",
    theirs: "Another launcher started this game. Its files, graphics and mods are set there, and ROME VI changes nothing in single player.",
    now: "This session",
    nowEmpty: "The frame rate shows here a few seconds after you start to play.",
    session: "Last session",
    average: "Your average",
    noNotes: "You have written no notes about this build.",
    quit: "Quit game",
    quitTitle: "Quit the game?",
    quitSingle: "The game closes. What it has not saved is lost.",
    /** Back to single player, without a question. */
    leave: "Leave the server",
    /** A game another launcher started: it starts again. */
    leaving: "Leaving the server",
    quitText: "You leave the server, and the game closes.",
  },
  settings: {
    general: "General",
    generalHint: "Language, the key that opens ROME VI in the game, and privacy.",
    voice: "Voice",
    account: "Account",
  },
  key: {
    label: "Key for ROME VI in the game",
    hint: "Opens your friends, messages, servers and settings over the game. It is only ever yours: no server can use it.",
    defaultHint: "Normally {key}.",
    press: "Press a key…",
    change: "Change",
    reset: "Reset",
    refused: "That key cannot open ROME VI in the game.",
  },
  pad: {
    label: "Open it with a controller",
    hint: "Hold both sticks pressed for a moment. The left stick then moves the cursor.",
  },
} as const
