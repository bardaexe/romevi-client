// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The browser mock's community-benchmark data (src-tauri/src/bench.rs): recent sessions,
// a share payload and an aggregate with full, early and not-enough-data buckets.
// ?bench=missing previews the panel before any aggregate was downloaded.

import type { Action, BenchBucket, BenchMine, BenchPreview, BenchSent, CommunityView, SessionRecord } from "@/lib/types"
import { CHANGED, MAIN_SAMPLE, OTHER_SAMPLE, platform, SAMPLE, SKIP, state } from "./state"
import { system } from "./snapshot"

/** How long the mock portal takes to answer a shared session, in milliseconds. */
const SEND_DELAY_MS = 600

const params = new URLSearchParams(location.search)

/** The installed build in the mock ("a1b2c3d4e5f6", as `built` says), and the one before it. */
export const BUILD_NOW = "git:a1b2c3d4e5f60718293a4b5c6d7e8f9012345678"
export const BUILD_BEFORE = "git:9a8b7c6d5e4f30211a2b3c4d5e6f708192a3b4c5"
const BUILD_OLDER = "git:0f1e2d3c4b5a69788796a5b4c3d2e1f00a1b2c3d"

const day = 86_400
const base = Math.floor(Date.UTC(2026, 10, 29, 20, 14) / 1000)

type Tel = NonNullable<SessionRecord["tel"]>
const tel = (overrides: Partial<Tel> = {}): Tel => ({
  rv: null, ttff: null, shp: null, pmade: null, ploaded: null, prej: null, prefused: null, mguard: null, devrm: null, dips: null, ...overrides,
})

/** Recent sessions for an installed mock project, newest last as the launcher keeps them (index: the project's place in the list). */
export function mockSessions(index: number, platform: string): SessionRecord[] {
  if (index !== 1 && index !== 4) return []
  const mac = platform === "macos"
  const samplePc = {
    os: platform,
    osb: mac ? "15.1" : "10.0.26100",
    run: null,
    gpu: mac ? "Apple M3" : "NVIDIA GeForce RTX 4060",
    gvend: mac ? ("apple" as const) : ("nvidia" as const),
    drv: mac ? null : "32.0.15.6094",
    vram: mac ? 0 : 8,
    ram: 16,
    cpu: mac ? "Apple M3" : "AMD Ryzen 7 5800X 8-Core Processor",
    code: 0,
    signal: null,
    starts: 1,
  }
  const cfg = { rt: false, up: "dlss-q", fg: false, preset: "balanced", scale: 0.75, ss: true, msav: "normal" }
  const sessions: SessionRecord[] = [
    {
      ...samplePc,
      at: base,
      b: BUILD_NOW,
      cfg,
      fps: { n: 1384, t0: 121, t1: 2930, avg: 23.6, med: 24.1, p5: 14.2, p1: 9.8, bands: [0, 18, 49, 27, 5, 1], iv: 2 },
      len: 2930,
      exit: "ok",
      mem: { ram: 27.4, vram: mac ? null : 7.6, vlim: mac ? null : true },
      tel: tel({ rv: "victory 0.9.3", ttff: 38.5, shp: 64, pmade: 212, ploaded: 3870, prej: 0, prefused: 0, mguard: 2, devrm: 0, dips: 6 }),
      diag: { kp: ["vram-near-limit"], fix: [], agi: "1.716.1", sw: 5 },
    },
    {
      ...samplePc,
      at: base - day - 3600,
      b: BUILD_BEFORE,
      cfg,
      fps: { n: 812, t0: 120, t1: 1750, avg: 19.9, med: 20.3, p5: 11.0, p1: 4.6, bands: [0, 9, 44, 36, 8, 3], iv: 2 },
      len: 1750,
      exit: "crash",
      code: -1073741819,
      mem: { ram: 29.1, vram: mac ? null : 7.9, vlim: mac ? null : true },
      tel: tel({ rv: "victory 0.9.2", ttff: 71.2, shp: 0, pmade: 2960, ploaded: 410, prej: 3, prefused: 4, mguard: 5, devrm: 1, dips: 14 }),
      diag: { kp: ["vram-near-limit", "pipeline-refused-oom"], fix: ["lower-memory-saver"], agi: "1.716.1", sw: 4 },
    },
    {
      ...samplePc,
      at: base - 3 * day,
      // An older ZIP import: no build identity, so it can't be shared.
      b: null,
      cfg,
      fps: null,
      len: 95,
      exit: "stopped",
      mem: { ram: 12.0, vram: null, vlim: null },
      tel: null,
      diag: null,
    },
  ]
  return sessions.reverse()
}

/** As bench.rs `preview`: the payload on one line, and indented. */
export function mockShare(repo: string, session: SessionRecord): BenchPreview {
  const channel = repo.startsWith("romevi://") ? repo.slice("romevi://".length) : "release"
  const payload = {
    v: 2, lv: "0.1.0", ch: channel, b: session.b, bv: "0.1.16", os: session.os, osb: session.osb, run: session.run,
    gpu: session.gpu ?? "", gvend: session.gvend, drv: session.drv, vram: session.vram ?? 0, ram: session.ram ?? 1, cpu: session.cpu ?? "",
    cfg: session.cfg, fps: session.fps, len: session.len, exit: session.exit, mem: session.mem,
    tel: session.tel ?? tel(), diag: { kp: session.diag?.kp ?? [], fix: session.diag?.fix ?? [], agi: session.diag?.agi ?? null, sw: session.diag?.sw ?? 0 },
  }
  return { payload: JSON.stringify(payload), pretty: JSON.stringify(payload, null, 2) }
}

const cfg = { rt: false, up: "dlss-q", fg: false, run: null, os: "windows" }

function bucket(build: string, gpu: string, level: BenchBucket["level"], players: number, pcs: number, med = 24, yours = false): BenchBucket {
  const data = level !== "none"
  return {
    build, version: null, yours, cfg, gpu, n: players, pcs, level,
    fps: data ? { med, iqr: [med - 4.5, med + 3.2], p1: Math.round(med * 4) / 10, n: players } : null,
    hours: data ? players * 3.1 : null,
    crashes_per_hour: data ? 0.21 : null,
    mem: data ? { ram_med: 26.8, ram_p90: 29.6, vram_med: 7.4, vram_p90: 7.9, vram_limit_share: 0.43 } : null,
    tel: data ? { ttff_med: 41, pcache_hit_med: 0.93, prefused_share: 0.05, devrm_per_hour: 0.02, dips_per_hour_med: 3.1 } : null,
    kp: data ? { "vram-near-limit": 0.4 } : null,
  }
}

/** "Players with a card like yours" for a mock project: full data, early data, not enough, or none. */
export function mockCommunity(index: number, gpuName: string | null, installed: string | null): CommunityView {
  const model = gpuName?.replace(/^NVIDIA GeForce |^Apple /, "").replace(/ \(.*\)$/, "") ?? null
  const yourClass = model ? `${model} class` : null
  const view: CommunityView = {
    status: "ready", fetching: false, generated: "2026-11-30", threshold: { early: 2, accounts: 5, pcs: 3 },
    your_class: yourClass, matched: null, yours: null, classes: [],
  }
  if (params.get("bench") === "missing") return { ...view, status: "missing", generated: null }
  const mine = yourClass ?? "RTX 4060 class"
  const own = (build: string) => build === installed
  if (index === MAIN_SAMPLE) {
    view.classes = [
      { gpu: mine, rows: [bucket(BUILD_NOW, mine, "full", 7, 5, 24.1, own(BUILD_NOW)), bucket(BUILD_BEFORE, mine, "full", 9, 6, 20.4, own(BUILD_BEFORE)), bucket(BUILD_OLDER, mine, "early", 2, 2, 18.0)] },
      { gpu: "RX 7900 XTX class", rows: [bucket(BUILD_NOW, "RX 7900 XTX class", "full", 12, 8, 31.5)] },
      { gpu: "RTX 4070 / 3080 tier", rows: [bucket(BUILD_NOW, "RTX 4070 / 3080 tier", "early", 3, 2, 29.0)] },
    ]
  } else if (index === 4) {
    view.classes = [
      { gpu: mine, rows: [bucket(BUILD_NOW, mine, "early", 2, 2, 15.2, own(BUILD_NOW))] },
      { gpu: "RX 7900 XTX class", rows: [bucket(BUILD_NOW, "RX 7900 XTX class", "full", 6, 4, 16.8)] },
    ]
  } else if (index === OTHER_SAMPLE) {
    view.classes = [{ gpu: mine, rows: [bucket(BUILD_NOW, mine, "none", 1, 1)] }]
  }
  const at = view.classes.findIndex((c) => c.gpu === mine)
  if (at >= 0) {
    view.yours = at
    view.matched = "model"
  }
  return view
}

/** Every session of a project kept on this PC, summed up (bench.rs `mine`). */
function mockBenchMine(repo: string): BenchMine {
  const sessions = state.installed.has(repo) ? 14 : 0
  if (!sessions) return { sessions: 0, measured: 0, played: 0, fps_med: null, fps_best: null, fps_worst: null, fps_low: null, ram_peak: null, vram_peak: null, crashes: 0, shared: 0, first: null, last: null }
  return { sessions, measured: 12, played: 61_200, fps_med: 27.4, fps_best: 31.2, fps_worst: 21.8, fps_low: 18.9, ram_peak: 14.2, vram_peak: 7.6, crashes: 1, shared: state.shareSessions ? 11 : 0, first: 1_764_000_000, last: 1_765_500_000 }
}

/** The bench actions, as the launcher answers them; SKIP for another area's action. */
export async function actBench(action: Action): Promise<unknown> {
  switch (action.type) {
    case "bench_share": {
      const index = SAMPLE.findIndex((s) => s.repo === action.repo)
      const sessions = mockSessions(index, platform)
      const session = sessions.find((s) => s.at === action.at)
      if (!session) throw new Error("That session is no longer recorded.")
      return mockShare(action.repo, session)
    }
    case "bench_community": {
      const index = SAMPLE.findIndex((s) => s.repo === action.repo)
      return mockCommunity(index, system?.gpus[0]?.name ?? null, state.installed.has(action.repo) ? BUILD_NOW : null)
    }
    case "set_never_ask_share":
      state.neverAskShare = action.value
      break
    case "set_share_sessions":
      state.shareSessions = action.value
      break
    case "bench_mine":
      return mockBenchMine(action.repo)
    default:
      return SKIP
  }
  return CHANGED
}

/** The portal's answer to a shared session (main.rs bench_send). */
export async function benchSend(_payload: string): Promise<BenchSent> {
  await new Promise((r) => setTimeout(r, SEND_DELAY_MS))
  return { row: { channel: "release", build: "zip:0", gpu: "RTX 4070 class", n: 3, pcs: 3, level: "early" }, replaced: false }
}
