// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// A stand-in launcher for working on the UI in a plain browser (pnpm dev).
// Never part of the app: src/api/backend.ts loads it only outside the Tauri window.
// ?state=fresh (nothing set up) · ready (set up, one installed) · job (a build running).
// ?platform=macos (or windows, or linux) previews the other system's labels and chrome.
// ?vicemods=missing · signedout · notlinked · ready · unknown · downloading · failed: Vice Mods VI's state, the Mods tab and the Overview's Mods row (mock/vicemods.ts).
// ?builds=none: no installed builds (with ?offline, their drive unplugged), as the Mods tab's setup panel shows it.
// ?queue=1: a build at work with three projects waiting in the queue (bulk.rs).
// ?autoplay=1: the launcher opened with Play on open on: the countdown to the installed Belobug.
// ?profileask=1: a server asks for the player's picture, nickname and email (romevi/profiles.rs).
// ?assetsPrompt=1: a join waits for the player to say whether to download a server's files (online/asset_prompt.rs); =game: the game on the server asks.
// ?profile=larp: the second project is a larp build (its Graphics tab, with ReShade on Windows); &reshade=1 has ReShade installed.
// ?friends=none · down, ?chat=off: friends, messages and support (mock/social.ts); ?account=signed-out: no sign-in.
// ?devmode=1: Developer mode on (the Overview's Mods row, Source and Installed from show only then).
// ?larp=vodka: its game settings as ROME VI's runtime (VODKA) writes them, each option documented in the file.
//
// Each area of the launcher's actions has its own file in mock/; the data tables are in mock/data/.

import type { Backend } from "@/api/backend"
import type { Action, AgentEventsView, LogView } from "@/lib/types"
import { actBench, benchSend } from "./mock/bench"
import { actDeveloper } from "./mock/developer"
import { actFix } from "./mock/fix"
import { actGameSettings } from "./mock/game-settings"
import { actInstall } from "./mock/install"
import { actLaunch } from "./mock/launch"
import { actLibrary, mockActivityFeed, mockProbe, mockUpdateNotes, mockVersions } from "./mock/library"
import { actMods } from "./mock/mods"
import { online } from "./mock/online"
import { mockBarDo, mockBarInfo } from "./mock/overlay"
import { actPlay } from "./mock/play"
import { actSaves } from "./mock/saves"
import { actSettings } from "./mock/settings"
import { social } from "./mock/social"
import { snapshot } from "./mock/snapshot"
import { CHANGED, changed, listeners, SKIP, state } from "./mock/state"
import { actSystem } from "./mock/system"
import { actUpdater } from "./mock/updater"

/** How long the mock launcher takes to answer an action, in milliseconds. */
const ACTION_DELAY_MS = 120

const AREAS = [actLibrary, actInstall, actPlay, actSaves, actLaunch, actGameSettings, actMods, actFix, actSettings, actDeveloper, actBench, actUpdater, actSystem]

/**
 * One action, as the launcher takes it: a short wait, then the area that knows it. An action that
 * changes the state and answers nothing tells the listeners and answers null.
 */
async function act(action: Action): Promise<unknown> {
  await new Promise((r) => setTimeout(r, ACTION_DELAY_MS))
  for (const area of AREAS) {
    const answer = await area(action)
    if (answer === SKIP) continue
    if (answer !== CHANGED) return answer
    break
  }
  changed()
  return null
}

export const mockBackend = {
  // No installed Git commits in the browser mock; preserve the neutral fallback.
  projectUpdateNotes: async (_repo: string) => mockUpdateNotes(),
  projectVersions: async (repo: string) => mockVersions(repo),
  buildActivityFeed: async (id: string) => mockActivityFeed(id),
  probeLink: (link: string) => mockProbe(link),
  ...online,
  social,
  benchSend,
  snapshot: async () => snapshot(),
  act,
  agentEvents: async (from: number): Promise<AgentEventsView> => ({ from, events: state.agentRunner.events.slice(from), omitted: 0 }),
  log: async (from: number): Promise<LogView> => ({ from, lines: state.log.slice(from), omitted: 0 }),
  onChange: async (listener: () => void) => {
    listeners.add(listener)
    return () => void listeners.delete(listener)
  },
  // No romevi:// links reach a browser.
  onLink: async () => () => undefined,
  ingameBarInfo: async () => mockBarInfo(),
  ingameBarDo: async (what: "launcher" | "stop") => mockBarDo(what),
} satisfies Backend
