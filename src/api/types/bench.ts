// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Play sessions, their numbers and sharing them.

/** Every session of a project kept on this PC, summed up (src-tauri/src/bench.rs, Mine). */
export interface BenchMine {
  sessions: number
  measured: number
  /** Seconds played. */
  played: number
  fps_med: number | null
  fps_best: number | null
  fps_worst: number | null
  fps_low: number | null
  ram_peak: number | null
  vram_peak: number | null
  crashes: number
  shared: number
  first: number | null
  last: number | null
}

/**
 * One Play, measured (src-tauri/src/session_record.rs). The keys are the community benchmark's
 * ("bench-v2"); null means not known.
 */
export interface SessionRecord {
  /** When the Play started, in seconds since 1970 (local only). */
  at: number
  /** "git:<commit>" or "zip:<sha-256 of the imported archive>"; null when not known. */
  b: string | null
  os: string
  osb: string | null
  /** The Mac runner ("crossover", "wine"); null when native. */
  run: string | null
  gpu: string | null
  gvend: "nvidia" | "amd" | "intel" | "apple" | "other"
  drv: string | null
  vram: number | null
  ram: number | null
  cpu: string | null
  cfg: {
    rt: boolean | null
    up: string | null
    fg: boolean | null
    preset: string | null
    scale: number | null
    ss: boolean | null
    msav: string | null
  }
  /** Frame rate after the 2-minute warm-up; null without renderer readings. */
  fps: {
    n: number
    t0: number
    t1: number
    avg: number
    med: number
    p5: number
    p1: number
    /** Percent of readings per band (60+, 30-60, 20-30, 10-20, 5-10, under 5), summing to 100. */
    bands: number[]
    /** Measured median seconds between readings. */
    iv: number | null
  } | null
  /** Seconds played, summed over the F1 menu's restarts. */
  len: number
  exit: "ok" | "crash" | "stopped" | "killed" | "unknown"
  code: number | null
  signal: number | null
  /** Starts in this Play (1 plus the F1 menu's restarts). */
  starts: number
  /** Peak memory of the game's process in GB; vram is sampled (approximate). */
  mem: { ram: number | null; vram: number | null; vlim: boolean | null }
  tel: {
    rv: string | null
    ttff: number | null
    shp: number | null
    pmade: number | null
    ploaded: number | null
    prej: number | null
    prefused: number | null
    mguard: number | null
    devrm: number | null
    dips: number | null
  } | null
  diag: { kp: string[] | null; fix: string[] | null; agi: string | null; sw: number | null } | null
}

/** What the share dialog shows before anything is sent (bench.rs `Preview`). */
export interface BenchPreview {
  /** Exactly what is sent, on one line. */
  payload: string
  /** The same, indented, for reading. */
  pretty: string
}

/** The portal's answer to a shared session (bench.rs `Sent`). */
export interface BenchSent {
  /** The row it counts in, with that row's level. */
  row: { channel: string; build: string; gpu: string; n: number; pcs: number; level: "none" | "early" | "full" } | null
  /** A session shared earlier for the same build and setup was replaced. */
  replaced: boolean
}

export interface BenchBucket {
  build: string
  /** The build's version, when the aggregate knows it. */
  version: string | null
  yours: boolean
  cfg: { rt: boolean | null; up: string | null; fg: boolean | null; run: string | null; os: string | null }
  gpu: string
  n: number
  pcs: number
  level: "none" | "early" | "full"
  fps: { med: number; iqr: [number, number]; p1: number; n: number } | null
  hours: number | null
  crashes_per_hour: number | null
  mem: { ram_med: number | null; ram_p90: number | null; vram_med: number | null; vram_p90: number | null; vram_limit_share: number | null } | null
  tel: { ttff_med: number | null; pcache_hit_med: number | null; prefused_share: number | null; devrm_per_hour: number | null; dips_per_hour_med: number | null } | null
  /** Known problems by share of contributors; null when the bucket has no numbers. */
  kp: Record<string, number> | null
}

/** "Players with a card like yours" for one project (bench.rs `CommunityView`). */
export interface CommunityView {
  status: "missing" | "ready"
  fetching: boolean
  generated: string | null
  threshold: { early: number; accounts: number; pcs: number }
  your_class: string | null
  matched: "model" | "tier" | null
  yours: number | null
  classes: { gpu: string; rows: BenchBucket[] }[]
}

/** What the window can ask the launcher to do about play sessions, their numbers and sharing them (the `act` command). */
export type BenchAction =
  | { type: "set_share_sessions"; value: boolean }
  | { type: "bench_mine"; repo: string }
  | { type: "bench_share"; repo: string; at: number }
  | { type: "bench_community"; repo: string }
  | { type: "set_never_ask_share"; value: boolean }
