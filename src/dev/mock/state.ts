// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The mock launcher's state: the URL's switches, the sample projects, what the player set, and
// the listeners told when it changes.

import { isLocale } from "@/i18n/locales"
import type { AgentEvent, Graphics, JobProgress, MacRunnerChoice, ProfileField, ReshadeLook, ResponsibilityId, RunningCapture, ServerCaptures, ServerConnection, Snapshot } from "@/lib/types"
import { MOCK_HARNESS_VERDICTS } from "./data/developer"
import { MOCK_NO_LOADER } from "./vicemods"

/** How often mock progress moves, in milliseconds. */
const PROGRESS_TICK_MS = 100
/** How much a step without a total counts up per tick. */
const COUNT_PER_TICK = 1000

/** What an area's `act` answers for an action of another area. */
export const SKIP = Symbol("skip")
/** What an area's `act` answers for an action that changed the state and answers nothing. */
export const CHANGED = Symbol("changed")
// ROME VI's channels, as the launcher lists them (src-tauri/src/online/channels.rs). Dev only in
// Developer mode; ?developer=1 gives the mock account the developer role.
export const SAMPLE: { name: string; repo: string; gpu: string[]; fps: number | null; render: number | null; verified: boolean; summary: string }[] = [
  { name: "Release", repo: "romevi://release", gpu: [], fps: null, render: null, verified: false, summary: "The tested build, for everyone. Build 40" },
  { name: "Dev", repo: "romevi://dev", gpu: [], fps: null, render: null, verified: false, summary: "The team's working build. Build 41" },
]
/** The sample the mock shows installed and selected (Release): its launch profile, ReShade and benchmark. */
export const MAIN_SAMPLE = 0
/** The other sample (Dev): the one a build job and an install batch work on. */
export const OTHER_SAMPLE = 1
export const DEVELOPER_ROLE = new URLSearchParams(location.search).get("developer") === "1"

export const params = new URLSearchParams(location.search)
export const mode = params.get("state") ?? "ready"
export const listeners = new Set<() => void>()
export const changed = () => listeners.forEach((l) => l())

export const platform = (params.get("platform") ?? (navigator.userAgent.includes("Mac") ? "macos" : "windows")) as "macos" | "windows" | "linux"
const graphics: Graphics = {
  series_s: true,
  render_scale: 0.5,
  fix_8gb: true,
  bright_shadows: true,
  fullscreen: false,
  output: "Default",
  memory: "Normal",
  runtime: { dlss_model: null, fsr_auto_exposure: true, smooth_shaders: false, frame_rate: null, stream_budget: false, skip_intro: true, controls: "auto" },
}

/** ?attached=1: another launcher started the game, with ROME VI in it; =mods: other mods too. With
 * ?server=1 it is on a server; with ?join=<id> the player pressed Join in Discord. */
const attached = params.get("attached")
  ? { runtime: "VODKA 0.9.2", known: true, version: "0.2.0", program: "vodka.exe", found: { loaders: params.get("attached") === "mods" ? ["fps.dll", "trainer.asi"] : [], vise: [] }, update: params.get("update") ? { state: "ready" as const, version: "0.3.0" } : null, invited: params.has("join") }
  : null

/** The connection of a game on a server; ?server=lost: it lost it and tries to get back. */
const MOCK_CONNECTION: ServerConnection = params.get("server") === "lost" ? { state: "lost", seconds_left: 42 } : { state: "connected", seconds_left: null }

export const state = {
  proxyUrl: "",
  selected: (params.get("select") ?? SAMPLE[MAIN_SAMPLE]?.repo ?? null) as string | null,
  gpu: 0,
  showNuked: false,
  listSort: 0,
  includeExact60Fps: false,
  resetPersonalFps: new Set<string>(),
  listTier: 0,
  specRam: null as number | null,
  specVram: null as number | null,
  // With ?vicemods=, also a build no Vice Mods VI loader starts (mock-vicemods.ts); ?builds=none installs none.
  installed: new Set(mode === "fresh" || params.get("builds") === "none" ? [] : [SAMPLE[MAIN_SAMPLE]?.repo, SAMPLE[4]?.repo, ...(params.get("vicemods") ? [MOCK_NO_LOADER] : [])]),
  gameDir: mode === "fresh" ? "" : "D:\\Games\\Scarlett",
  toolsReady: mode !== "fresh",
  // ?state=job: a build part way, as Cargo's bar counts it (progress.rs).
  // ?playing=1: the selected sample's game runs (a channel build's Game settings while playing).
  job: (mode === "job" || params.get("queue")
    ? { repo: SAMPLE[OTHER_SAMPLE]?.repo ?? "", stage: "Building (the first time takes several minutes)", progress: mode === "job" ? { phase: "compiling", done: 120, total: 340, failed: 0 } : null }
    : params.get("playing")
      ? { repo: SAMPLE[MAIN_SAMPLE]?.repo ?? "", stage: "Playing", progress: null }
      : null) as null | { repo: string; stage: string; failed?: boolean; progress?: JobProgress | null },
  /** ?playing=1: when the game started, and its readings so far (play.ts). */
  session: (params.get("playing") ? { at: Date.now() / 1000 - 600, fps: null } : null) as Snapshot["job"]["session"],
  /** ?server=1 with ?playing: the game plays on a server; ?server=lost: it lost it. */
  play: (params.get("playing") && params.get("server")
    ? { server_id: "1", address: "203.0.113.7:46060", name: "Vice Roleplay", local: false, connection: MOCK_CONNECTION, switching_to: null, leaving: false, covered: false, can_switch: true, switch_error: null, attached: null }
    : attached && { ...(params.get("server") ? { server_id: "1", address: "203.0.113.7:46060", name: "Vice Roleplay" } : { server_id: "", address: "", name: "" }), local: false, connection: params.get("server") ? MOCK_CONNECTION : null, switching_to: null, leaving: false, covered: false, can_switch: true, switch_error: null, attached }) as Snapshot["play"],
  /** The player agreed to the restart a join asked about. */
  modsAgreed: false,
  log: mode === "job" ? Array.from({ length: 40 }, (_, i) => `   Compiling crate-${i} v0.${i}.0`) : [] as string[],
  graphics,
  overrides: new Map<string, Graphics>(),
  keepGame: new Set<string>(),
  /** Builds whose shaders are prepared before each Play, and with their pipelines (set_project_shaders). */
  prepareShaders: new Map<string, { before_play: boolean; pipelines: boolean }>(),
  // ReShade per larp build (reshade.rs): ?reshade=1 starts with it installed.
  reshade: new Map<string, { on: boolean; look: ReshadeLook; packages: string[] }>(
    params.get("reshade") && SAMPLE[MAIN_SAMPLE] ? [[SAMPLE[MAIN_SAMPLE].repo, { on: true, look: "sharp", packages: ["Standard effects", "SweetFX by CeeJay.dk"] }]] : [],
  ),
  // Add-ons turned on, per project.
  addons: new Map<string, Set<string>>(),
  /** larp's game settings by project: the values set (others are at default). */
  larpSettings: new Map<string, Map<string, string>>(),
  /** A channel build's launch options by project (options.ini): the values set. */
  launchOptions: new Map<string, Map<string, string>>(),
  /** A channel build's controls by project (bindings.ini): the keys and options set. */
  bindings: new Map<string, Map<string, string[] | string>>(),
  branches: new Map<string, string>(),
  notes: new Map<string, string>(),
  favorites: new Set<string>(params.get("favorites")?.split(",")),
  bulk: (params.get("queue")
    ? { kind: "install", running: true, total: 4, done: 0, waiting: [SAMPLE[2]?.repo, SAMPLE[3]?.repo, SAMPLE[5]?.repo].filter((r): r is string => !!r), current: SAMPLE[OTHER_SAMPLE]?.repo ?? null, failed: [] }
    : null) as Snapshot["bulk"],
  warm: false,
  playOnOpen: !!params.get("autoplay"),
  autoplay: (params.get("autoplay") ? SAMPLE[MAIN_SAMPLE]?.repo ?? null : null) as string | null,
  // A server's profile prompt (romevi/profiles.rs): two minutes from when the mock opened.
  profilePrompt: (params.get("profileask")
    ? { id: "0193b7d2-aaaa-7000-8000-000000000001", server: "Vice Roleplay", fields: ["avatar", "nickname", "email", "screenshots"], email_verified: true, until: Date.now() + 120_000 }
    : null) as null | { id: string; server: string; fields: ProfileField[]; email_verified: boolean; until: number },
  // A join waiting for the player's answer about a server's files (online/asset_prompt.rs).
  assetsPrompt: (params.get("assetsPrompt")
    ? { id: "assets-1", server: "0193b7d2-aaaa-7000-8000-000000000001", name: "Vice Roleplay", download_bytes: 1_932_735_283, files: 412, total_bytes: 2_469_606_195, free_bytes: 103_079_215_104, in_game: params.get("assetsPrompt") === "game" }
    : null) as Snapshot["job"]["assets_prompt"],
  notice: params.get("notice") !== "0",
  skipUpdateWarning: false,
  saveProtection: false,
  agentAccess: false,
  // ?custom=1: Developer mode's own build (a package folder) is chosen.
  customBuild: params.get("custom") === "1" ? "C:\\romevi\\romevi-client-artifacts\\package" : (null as string | null),
  developer: { on: params.get("devmode") === "1", keep_log_history: false, verbose_builds: false, diagnostics_builds: false },
  // The agent runner: its switches, and a faked run (agentStart below).
  agentRunner: { on: false, agent: "claude", auto: false, repo: "", running: false, events: [] as AgentEvent[], pending: [] as string[] },
  devInstalls: {} as Record<string, "running" | "done">,
  harnessOn: false,
  harnessVerdicts: MOCK_HARNESS_VERDICTS,
  neverAskShare: false,
  shareSessions: true,
  discordPresence: true,
  discordServer: true,
  // ?records=0: the notice on what ROME VI records on servers is not accepted yet.
  telemetryNotice: params.get("records") !== "0",
  // The player's answers about servers' pages reaching sites on the web (romevi/sites.rs).
  siteConsent: [
    { server: "0193b7d2-aaaa-7000-8000-000000000001", name: "Vice Roleplay", allowed: ["https://cdn.example.com"], refused: ["https://tracker.example.net"] },
  ] as { server: string; name: string; allowed: string[]; refused: string[] }[],
  // The player's answers about servers taking screenshots (romevi/captures.rs).
  captureConsent: [
    { server: "0193b7d2-aaaa-7000-8000-000000000001", name: "Vice Roleplay", allowed: ["screenshots"], refused: [], never_ask: [], last_screenshot: 1798200000 },
  ] as ServerCaptures[],
  // The recordings that run now (romevi/running_captures.rs).
  capturesRunning: (params.has("recording")
    ? [{ server: "0193b7d2-aaaa-7000-8000-000000000001", id: 4, name: "Vice Roleplay", kind: "microphone", since: Math.floor(Date.now() / 1000) - 75 }]
    : []) as RunningCapture[],
  ingameBar: false,
  quitHotkey: "Alt+F4",
  pagesStrictHandles: true,
  overlay: { key: 36, key_name: "Home", pad: true, compact: params.has("compact") },
  // `kept`: the player's kept answers about servers' files (online/asset_consent.rs).
  serverAssets: {
    choice: "ask" as "ask" | "always" | "never",
    cache_gb: 20,
    kept: [{ server: "0193b7d2-aaaa-7000-8000-000000000001", name: "Vice Roleplay", allow: true, approved_bytes: 2_469_606_195 }],
  },
  voice: {
    enabled: true,
    open_microphone: false,
    key: 0x4e,
    key_name: "N",
    input: null as { id: string; name: string } | null,
    output: null as { id: string; name: string } | null,
    microphone: 100,
    volume: 100,
    noise_suppression: true,
  },
  controllerKeysOn: false,
  psPadsOn: false,
  controllerBindings: {} as Record<string, number>,
  // VIctory-NVIDIA's mods folder, by name there: "x.dll" on, "x.dll.off" off (?mods=0: empty).
  mods: (params.get("mods") === "0"
    ? []
    : [
        { entry: "fps-overlay.dll", bytes: 412_160 },
        { entry: "photo-mode.dll.off", bytes: 1_284_096 },
      ]) as { entry: string; bytes: number }[],
  acknowledged: [] as ResponsibilityId[],
  trusted: [] as string[],
  macRunner: { kind: "none", bottle: "", wine: "", prefix: "", metalfx: false, streamline_dir: "", proton: "" } as MacRunnerChoice,
  // ?lang=zh-TW starts in that language, as if the player had chosen it.
  language: (isLocale(params.get("lang")) ? params.get("lang") : null) as string | null,
  systemLanguages: [] as string[],
  /** Versions installed from the Changes tab: the build now and the one kept before it. */
  picked: new Map<string, { built: string; previous: string }>(),
}

/**
 * A job with progress, as the launcher shows it (src-tauri/src/progress.rs): each step's count
 * climbs over `ticks` of 100 ms, then the next step; `line` adds a log line on each tick.
 */
export function mockProgress(repo: string, steps: { stage: string; phase: JobProgress["phase"]; total: number | null; ticks: number; line?: (n: number) => string }[], done: () => void) {
  let step = 0
  let tick = 0
  const timer = setInterval(() => {
    const current = steps[step]
    if (!current) {
      clearInterval(timer)
      return done()
    }
    tick++
    const count = current.total === null ? tick * COUNT_PER_TICK : Math.round((current.total * tick) / current.ticks)
    state.job = { repo, stage: current.stage, progress: { phase: current.phase, done: count, total: current.total, failed: 0 } }
    if (current.line) state.log.push(current.line(tick))
    if (tick >= current.ticks) {
      step++
      tick = 0
    }
    changed()
  }, PROGRESS_TICK_MS)
}
