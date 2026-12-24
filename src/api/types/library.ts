// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The project list: projects, their activity, versions, and adding a build.

import type { SessionRecord } from "./bench"
import type { Graphics, ScriptOptions } from "./launch"
import type { ReshadeView, ViceModsBuild } from "./mods"
import type { Snapshot } from "./snapshot"

/** A possible setting for this PC (src-tauri/src/known_problems.rs). `recommended` only for two-machine A/B evidence. */
export interface AdviceItem {
  id: string
  switch: string
  summary: string
  source: string
  recommended: boolean
}

export interface Project {
  name: string
  repo: string
  owner: string | null
  gpu: string[]
  fps: number | null
  personal_fps: number | null
  playtime: string | null
  /** The last measured sessions, newest last (at most 20; src-tauri/src/session_record.rs). */
  sessions: SessionRecord[]
  build_job: Snapshot["job"] | null
  render: number | null
  verified: boolean
  /** The player marked it as a favourite. */
  favorite: boolean
  summary: string
  /** What works, from the tracker. */
  highlights: string[]
  /** What still stops it, from the tracker. */
  blockers: string[]
  /** The branch a git project is built from: the player's choice, else the feed's. */
  branch: string | null
  /** Whether the player chose `branch`. */
  branch_chosen: boolean
  /** Possible settings for this PC (known_problems.rs); only Apply sets one. */
  advice: AdviceItem[]
  listing: {
    id: string | null
    /** Its page on actiVIty, when actiVIty lists it: link to it wherever its numbers show. */
    url: string | null
    /** What actiVIty says about it (src-tauri/src/activity_api.rs `BuildInfo`); null when actiVIty doesn't list it. */
    activity: ActivityInfo | null
    /** Why VIPortLive took it down, when it did. */
    nuked: string | null
    /** A copy of the repo on another git host: installs and updates come from it while GitHub no longer has the repo. */
    mirror: string | null
    tier: string | null
    stars: number | null
    commits7d: number | null
  }
  /** Memory the author reported it using, read from the summary; null when not said. */
  reported: { ram_gb: number | null; vram_gb: number | null; commit_gb: number | null }
  /** Whether the PC's commit limit is short of the author's peak commit plus the margin; null when either is not known. */
  commit_short: boolean | null
  custom: boolean
  kind: "git" | "zip" | "local"
  /** The program's format, when there is one: a Windows program needs a runner on a Mac. */
  binary: "windows" | "native" | "script" | "unknown" | null
  web_url: string | null
  installed: boolean
  checking: boolean
  built: string | null
  /** Identity of the build currently installed, when local FPS data exists. */
  build_identity?: string | null
  update: string | null
  /** The build before the last update, when it can be restored: its commit ("" if not recorded). */
  previous_build: string | null
  /** Installed from its GitHub release, as the launcher can't build its source (src-tauri/src/release.rs); `built` and `update` are then release tags. Kind "repo": a ready-made program in the repo's own files, versioned by commit as a build is. With `source`, installed from a download link instead (src-tauri/src/download.rs); kind "source" is then a downloaded source tree built here. */
  release: {
    tag: string
    asset: string
    kind: "zip" | "program" | "setup" | "msi" | "repo" | "source"
    source?: DownloadSource | null
  } | null
  /** The project's own launcher (Vesper's VesperLauncher): on this PC (ready), or fetched from its release when opened. */
  own_launcher: { name: string; ready: boolean } | null
  standalone: boolean
  runnable: boolean
  /** Developer mode: the installed channel build starts the plain game, without the framework or a server (its package's features.json `single_player`), from the "..." menu's Launch single-player. */
  single_player: boolean
  /** The installed program's launch profile (src-tauri/src/runtime/profile.rs), e.g. "larp". */
  launch_profile: string | null
  /** ReShade beside the program of a build with a launch profile, on Windows (src-tauri/src/reshade.rs). */
  reshade: ReshadeView | null
  /** Vice Mods VI's view of the installed build: its preset, for the row's subtitle and the Overview's Mods row. null off Windows or when not installed. */
  vicemods: ViceModsBuild | null
  activity: {
    updated_ago: string
    /** Only how long ago ("3 days ago"), for a row already labelled Updated. */
    updated_when: string
    pending: string | null
    new_install: boolean
    last_run: string | null
    /** The build has not run since it was made: its first minutes are slow while shaders compile. */
    warm_up: boolean
  } | null
  launch: {
    args: string | null
    switches: string | null
    script_options: ScriptOptions | null
    script_state: ScriptOptions
    selected_preset: string | null
    graphics: Graphics
    graphics_override: boolean
    keep_game_settings: boolean
    /** A ROME VI build: prepare its shaders before each Play, and build their pipelines when preparing. */
    prepare_shaders: boolean
    prepare_pipelines: boolean
    notes: string
  }
}

/** The warnings a player must accept before a risky step. Mirrors the Rust whitelist. */
/** Where a download project came from (download.rs Source). */
export interface DownloadSource {
  link: string
  host: string
  file: string
  key: string | null
  sha256: string | null
}

export type GpuMaker = "nvidia" | "amd" | "intel"

/** One sign of the card maker a file is made for, strongest kind first (download.rs Clue). */
export interface DownloadClue {
  vendor: GpuMaker
  kind: "dll" | "program" | "cargo" | "name" | "key" | "text"
  /** What was found (a file name, a word), shown as it is. */
  detail: string
}

/** A file a download link offers (download.rs Candidate). */
export interface DownloadFile {
  key: string | null
  name: string
  url: string
  size: number | null
  sha256: string | null
  format: "zip" | "program" | "setup" | "msi"
  version: string | null
  /** A helper that comes with the build (a launcher, scripts), not offered by default. */
  extra: boolean
  clues: DownloadClue[]
  /** The card maker its clues point to, when one scores above the others. */
  leans: GpuMaker | null
}

/** What a link in Add a build is (main.rs probe_link). */
export type LinkProbe =
  | { kind: "git" }
  | {
      kind: "download"
      name: string
      version: string | null
      host: string
      link: string
      files: DownloadFile[]
      chosen: number | null
      /** "system": the clues did not tell, and its name fits this PC's Windows and processor. */
      decision: "only" | "matched" | "neutral" | "unsure" | "system"
      vendor: GpuMaker | null
    }

export interface UpdateNotes {
  base: string
  head: string
  url: string
  total: number
  files: number
  partial: boolean
  category: "maintenance" | "other"
  commits: { sha: string; title: string; parent_count: number }[]
}

/** The Changes tab's versions of a project (src-tauri/src/versions.rs), read when the player asks. */
export interface ProjectVersions {
  /** "commits": built from source; "releases": installed from its GitHub release. */
  kind: "commits" | "releases"
  versions: {
    /** What `install_version` takes: `commit:<sha>`, `tag:<name>` or `release:<tag>`. */
    id: string
    commit: string | null
    tag: string | null
    /** The commit's first line or the release's name; empty when not known. */
    title: string
    date: string | null
    prerelease: boolean
  }[]
}

// --- Community benchmark (src-tauri/src/bench.rs, src-tauri/src/session_record.rs) ---

/** What actiVIty says about a build (src-tauri/src/activity_api.rs `BuildInfo`). */
export interface ActivityInfo {
  /** actiVIty's id for the build, for its feed (`buildActivityFeed`). */
  id: string
  author: string | null
  rank: number | null
  /** 0 to 100; null is "not enough measured data yet", never zero. */
  score: number | null
  score_delta: number | null
  confidence: "high" | "medium" | "low" | string | null
  /** How much of the score is measured, 0 to 1. */
  coverage: number | null
  /** actiVIty's own word for how far it is, such as "Playable" (shown as actiVIty writes it). */
  status: string | null
  /** The system it is for, as actiVIty writes it: compare with `snapshot.brand.platform`. */
  os: string | null
  /** The card the frame rate was measured on. */
  bench_gpu: string | null
  /** Measured on actiVIty's reference PC. */
  reference_rig: boolean
  /** Repository events (commits, releases, tags, forks) in the last 7 days. */
  events_7d: number | null
  /** UTC, RFC 3339. */
  last_event_at: string | null
  updated_at: string | null
}

/** One repository event of a build on actiVIty. */
export interface ActivityEvent {
  kind: "commit" | "release" | "tag" | "fork" | string
  title: string
  actor: string | null
  /** UTC, RFC 3339. */
  created_at: string
  time_is_estimate: boolean
  /** The commit or release on GitHub. */
  source_url: string | null
  /** The event's page on actiVIty. */
  url: string | null
}

/** A build's newest events (at most 10) and its activity page on actiVIty. */
export interface ActivityFeed {
  events: ActivityEvent[]
  url: string | null
}

/** A build of a listed project found in a folder on this PC (find_builds.rs `Found`). */
export interface FoundBuild {
  folder: string
  repo: string
  name: string
  /** By the checkout's git remote, or a guess from the folder's name. */
  how: "remote" | "name"
  /** A git checkout, linked in place; else a folder with a program that plays where it is. */
  checkout: boolean
  program: string | null
  skip: "installed" | "duplicate" | null
}

/** What became of one confirmed match (find_actions.rs `Adopted`). */
export interface AdoptedBuild {
  repo: string
  error: string | null
}

/** What the window can ask the launcher to do about the project list: projects, their activity, versions, and adding a build (the `act` command). */
export type LibraryAction =
  | { type: "select"; repo: string | null }
  | { type: "refresh_projects" }
  | { type: "reset_personal_fps"; repo: string }
  | { type: "set_custom_build"; path: string | null }
  | { type: "set_include_exact60_fps"; include: boolean }
  | { type: "set_gpu_filter"; value: number }
  | { type: "set_list_options"; show_nuked: boolean; sort: number; tier: number }
  | { type: "set_spec"; ram_gb: number | null; vram_gb: number | null }
  | { type: "check_repo"; repo: string }
  | { type: "later"; repo: string; remote: string }
  | { type: "set_favorite"; repo: string; on: boolean }
  | { type: "trust_project"; repo: string }
  | { type: "find_builds"; folder: string }
  | { type: "adopt_builds"; builds: { folder: string; repo: string }[] }
  | { type: "stop" }
  | { type: "remove_custom"; repo: string }
  | { type: "add_repo_link"; link: string }
  /** Adds a download link and installs it; `file` is the chosen file's manifest key or name. */
  | { type: "add_download"; link: string; file?: string | null; name?: string | null }
  | { type: "import_build_zip"; path: string }
  | { type: "dismiss_import_error" }
  | { type: "set_project_notes"; repo: string; notes: string }
