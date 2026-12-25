// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The launcher's snapshot, as src-tauri/src/api/view/ sends it, and a job's log.

import type { DeveloperView } from "./developer"
import type { ControllerKeys } from "./game-settings"
import type { BulkKind } from "./install"
import type { SessionRecord } from "./bench"
import type { Graphics, LaunchPreset } from "./launch"
import type { Project } from "./library"
import type { ModsView } from "./mods"
import type { AssetConsent, AssetsPrompt, ProfilePrompt } from "./play"
import type { MacRunner, ResponsibilityId } from "./settings"
import type { SystemInfo } from "./system"

/** An installed language pack, as Settings › Language lists it. */
export interface LanguageInfo {
  tag: string
  name: string
  rtl: boolean
  /** How many of the window's messages it has. */
  window_count: number
  /** How many of the launcher's messages it has, of `launcher_total`. */
  launcher_count: number
  launcher_total: number
}

export interface Snapshot {
  version: string
  /** The language the launcher's messages in this snapshot are in (src/i18n/locales.ts). */
  /** The language the launcher's messages are in: "en" or an installed pack's tag. */
  locale: string
  /** Whether that language reads right to left. */
  locale_rtl: boolean
  /** The installed language packs (src-tauri/src/language_pack.rs); English is built in and not listed. */
  languages: LanguageInfo[]
  notice_accepted: boolean
  brand: { name: string; team: string; site: string; site_label: string; /** Where players can support the launcher's maker (src-tauri/src/brand.rs `SUPPORT`). */ support: string; support_label: string; source: string; platform: "windows" | "macos" | string; /** The ROME VI portal's address (src-tauri/src/brand.rs `portal_url`). */ portal: string; /** The anti-cheat: whether there is one, and how it is while the game plays (src-tauri/src/online/guard.rs). */ anti_cheat?: AntiCheatState; /** How the check of this PC ended; null until there was one (src-tauri/src/online/pc_check.rs). */ pc_check?: PcCheck | null }
  list: { status: "loading" | "error" | "ready"; error: string | null; items: Project[] }
  custom: Project[]
  selected: string | null
  settings: {
    proxy_url: string
    game_dir: string
    workspace: string
    install_dir_custom: boolean
    /** Where the shader and pipeline caches are; each build has its own folder inside. */
    cache_dir: string
    cache_dir_custom: boolean
    /** Where builds play their saves from: the shared folder, or the install folder's data (one per build). */
    saves_dir: string
    saves_shared: boolean
    warm_before_play: boolean
    /** Play the game played last (or the only one installed) when the launcher opens (#313). */
    play_on_open: boolean
    /** Off by default: the in-game bar over the game while it plays (src-tauri/src/ingame_bar.rs, Windows only). */
    ingame_bar: boolean
    /** The keys that close the game from inside it, as Stop does (src-tauri/src/quit_hotkey.rs, Windows only): "Alt+F4" by default, "Ctrl+Shift+Q", or "off". */
    quit_hotkey: string
    /** On by default: strict handle checks in the sandbox that draws server pages (the game's ROMEVI_PAGES_STRICT_HANDLES); off for graphics drivers that crash it. */
    pages_strict_handles: boolean
    /** A server's files: what the player allows, the most their cache keeps in GB, and the kept answers (src-tauri/src/online/asset_consent.rs). */
    server_assets: { choice: ServerAssetsChoice; cache_gb: number; kept: AssetConsent[] }
    /** Settings › Voice: how the player talks and hears on servers with voice (src-tauri/src/settings/voice.rs). */
    voice: VoiceSettings
    /** What opens the overlay in the game (src-tauri/src/settings/overlay.rs). */
    overlay: OverlaySettings
    /** The microphones and speakers Settings › Voice offers; empty off Windows. */
    audio_devices: { inputs: AudioDevice[]; outputs: AudioDevice[] }
    warm_pipelines: boolean
    launch_args: string
    extra_env: string
    graphics: Graphics
    nvidia: { busy: boolean; status: string | null; ready: boolean; got_mb: number; total_mb: number; dir: string }
    fsr_dll: string | null
    fsr_ok: boolean
    /** Windows builds on a Mac: the compatibility runner and MetalFX. Empty off macOS. */
    mac_runner: MacRunner
    gpu_filter: number
    show_nuked: boolean
    /** 0 VIPortLive's order, 1 name, 2 frame rate, 3 stars, 4 recent commits. */
    list_sort: number
    include_exact_60_fps: boolean
    /** Sessions go to the portal's benchmark when they end (Settings › Privacy). */
    share_sessions: boolean
    /** 0 all, 1 tracked, 2 watchlist. */
    list_tier: number
    spec_ram_gb: number | null
    spec_vram_gb: number | null
    backgrounds_dir: string
    skip_update_warning: boolean
    /** Off by default. Turning it on needs the "agent-access" warning first. */
    save_protection: boolean
    agent_access: boolean
    /** Settings › Developer: Developer mode, its logs and builds, the agent kit and the tools. */
    developer: DeveloperView
    /** Warnings the player accepted. */
    acknowledged: ResponsibilityId[]
    /** Projects (repo) the player said they trust, asked before each one's first install. */
    trusted: string[]
    /** The player's language ("en", "zh-TW", "zh-CN"); null follows the system. */
    language: string | null
    /** Off by default: the keyboard drives the game's controller controls while victory.exe is in front. */
    controller_keys: ControllerKeys
    /** VIctory-NVIDIA's mods folder; null where there is none (off Windows). */
    mods: ModsView | null
    /** Off by default: PS4 and PS5 pads play as Xbox pads through the launcher's xinput1_4.dll (src-tauri/src/pad_bridge.rs). */
    ps_pads: { on: boolean; available: boolean }
    /** Off by default: on, no prompt to share a session when one ends (sharing stays a click on its report). */
    never_ask_share?: boolean
    /** On by default: Discord shows that the launcher is open, the listed build being played, or the server played on with its player count, for how long, and what the server's scripts set (src-tauri/src/discord.rs). */
    discord_presence?: boolean
    /** On by default: Discord also shows the listed server played on, and friends may join it. */
    discord_server?: boolean
    /** The player accepted the current notice on what ROME VI records on servers (src/features/shared/telemetry-notice.tsx). */
    telemetry_notice_accepted: boolean
  }
  /** Chosen folders on a drive that is not connected now (an unplugged external SSD). */
  offline: OfflineFolder[]
  files: {
    chosen: boolean
    ok: boolean
    empty: boolean
    unplugged: boolean
    missing: string[]
    searching: boolean
    find_error: string | null
  }
  tools: { ready: boolean; missing: string[] } | null
  job: {
    running: boolean
    generation: number
    repo: string | null
    /** What the job is doing, in the player's language. */
    stage: string
    /** The stage as a fixed word to act on; `stage` is only for showing. */
    stage_kind: StageKind
    failed: boolean
    stoppable: boolean
    /** How far the stage is, while the job runs, when its tools say; null otherwise. */
    progress: JobProgress | null
    log_lines: number
    import_error: string | null
    /** The session of the game that plays: when it started (seconds since 1970), and its frame rate so far. */
    session: { at: number; fps: SessionRecord["fps"] } | null
    /** The join waits for the player to say whether to download a server's files: the dialog shown above everything until answered. */
    assets_prompt: AssetsPrompt | null
  }
  /** The game playing on a server, while one does (src-tauri/src/api/view/job.rs `PlayView`): a Join of another server switches there; null otherwise. */
  play: PlayState | null
  active_builds: number
  /** The same job for several projects, one after another (src-tauri/src/app/bulk.rs). */
  bulk: {
    kind: BulkKind
    running: boolean
    total: number
    done: number
    /** The projects still waiting, in the order they start: Install or Update pressed while another project builds joins them. */
    waiting: string[]
    /** The project at work. */
    current: string | null
    /** `reason`: why it was not started; null: its job failed, see its log. */
    failed: { repo: string; reason: string | null }[]
  } | null
  updater: {
    state: "idle" | "checking" | "current" | "available" | "downloading" | "downloaded" | "failed"
    tag: string | null
    error: string | null
    restart_error: string | null
    releases: string
    /** Update downloads and installs here (Windows, macOS); false on Linux, where it opens the release's page. */
    self_update: boolean
    /** Bytes of the update downloaded so far, and its size (0 before the download starts). */
    got: number
    total: number
    /** While GitHub limits requests from this network ("failed"): until when, in Unix ms. */
    limited_until: number | null
  }
  pending_move: [string, string] | null
  presets: LaunchPreset[]
  backgrounds: string[]
  /** Null while the launcher is still looking. */
  system: SystemInfo | null
  /** Play on open (#313): the game to count down to, once, at the launcher's start; null otherwise. */
  autoplay: string | null
  /** A server asks for some of the player's ROME VI profile (src-tauri/src/online/profiles.rs); null when nothing is asked. */
  profile_prompt: ProfilePrompt | null
  /** The player's answers about servers' pages reaching sites on the web (src-tauri/src/online/sites.rs), for Settings › Privacy. */
  site_consent: ServerSites[]
  /** The player's answers about servers taking screenshots of their game and recording their microphone (src-tauri/src/online/captures.rs), for Settings › Privacy. */
  capture_consent: ServerCaptures[]
  /** The recordings of the player that run now (src-tauri/src/online/running_captures.rs), for Settings › Privacy. */
  captures_running: RunningCapture[]
}

/** One server's answers about its pages reaching sites on the web: `server` is the key forget_site takes. */
export interface ServerSites {
  server: string
  name: string
  allowed: string[]
  refused: string[]
}

/** One server's answers about screenshots and the microphone, kept as the sites' are; `never_ask` is the part of `refused` the game does not ask about again, `last_screenshot` when the server last took one (Unix seconds). */
export type ServerCaptures = ServerSites & { never_ask: string[]; last_screenshot: number | null }

/** A recording of the player that runs now: `server` and `id` are what end_capture takes, `since` Unix seconds. */
export interface RunningCapture {
  server: string
  id: number
  name: string
  kind: string
  since: number
}

/** The game that was started into a server: which one it is on, and where it goes (src-tauri/src/api/actions/switch.rs). Back in single player it is on none: `address` and `name` are empty (lib/play.ts `onServer`). */
export type PlayState = {
  /** The portal's id, or `local-<world>` for a server on this PC that names none. */
  server_id: string
  /** `host:port`. */
  address: string
  name: string
  /** The server runs on this PC. */
  local: boolean
  /** How the game is connected to that server now; null in single player. */
  connection: ServerConnection | null
  /** The game goes back to single player; how far it got is the job's stage. */
  leaving: boolean
  /** The server a switch goes to, while one is under way. */
  switching_to: string | null
  /** The game has covered its screen for that switch. */
  covered: boolean
  /** A Join of another server switches the game there now. */
  can_switch: boolean
  /** Why the last switch was refused; `id` changes with each, so it is said once. The game stayed where it is. */
  switch_error: { id: number; text: string } | null
  /** The game another launcher started, with ROME VI in it as a mod (src-tauri/src/online/attached.rs `View`); null for one this launcher started. */
  attached: AttachedGame | null
}

/** How the game is connected to its server (src-tauri/src/online/connection.rs `Connection`). */
export interface ServerConnection {
  state: "connecting" | "connected" | "lost"
  /** While it is lost: the seconds the game still tries to get back, when it says. */
  seconds_left: number | null
}

/** A game another launcher started, with ROME VI in it. */
export interface AttachedGame {
  /** The runtime's name and version. */
  runtime: string
  /** Whether that release was checked with ROME VI. */
  known: boolean
  /** The version of ROME VI in the game. */
  version: string
  /** The runtime's program, by its file name. */
  program: string
  /** What else is in the game, by the files' names; null until it told. */
  found: { loaders: string[]; vise: string[] } | null
  /** The next version of ROME VI on its way (src-tauri/src/online/mod_feed.rs `Update`); null when there is none. */
  update: { state: "downloading" } | { state: "ready"; version: string } | { state: "failed"; why: string } | null
  /** The player pressed Join in Discord: the overlay takes the server and joins (src/social/invited.tsx). */
  invited: boolean
}

/** `none`: there is none for this launcher. `off`: Developer mode runs without it. */
export type AntiCheatState = "none" | "off" | "installed" | "opening" | "ready" | "watching" | "offline" | "refused" | "outdated" | "stopped"

/** Why this PC is not ready for the servers that ask for a checked one. */
export type PcCheckReason = "secure_boot_off" | "legacy_boot" | "tpm_missing" | "tpm_old" | "virtual_machine" | "linux" | "other_loader" | "boot_keys" | "restart" | "not_confirmed"

/** How the check of this PC ended (src-tauri/src/online/pc_check.rs). */
export interface PcCheck {
  /** null: the PC is ready. */
  reason: PcCheckReason | null
  /** Windows' memory integrity, which is recommended and never needed. */
  memory_integrity: boolean | null
  /** Until when the portal lets this PC in all the same, in Unix seconds. */
  pass_until: number | null
}

/** How far a job's stage is, read from its tools' output (src-tauri/src/progress.rs). `total` null: unknown. */
export interface JobProgress {
  phase: ProgressPhase
  done: number
  total: number | null
  /** What could not be made (shaders that do not translate, pipelines that failed). */
  failed: number
}

/** What a server's streamed assets may download before Play. */
export type ServerAssetsChoice = "ask" | "always" | "never"

/** A microphone or speakers: Windows' endpoint id, and its name. */
export interface AudioDevice {
  id: string
  name: string
}

/** What opens the overlay in the game. */
export interface OverlaySettings {
  /** The key's Windows virtual-key code, and its name. */
  key: number
  key_name: string
  /** Both of a controller's sticks held pressed open it too. */
  pad: boolean
  /** A panel from the top, with the game clear around it, instead of the whole screen. */
  compact: boolean
}

/** The player's voice settings, as the launcher saves them and the game reads them. */
export interface VoiceSettings {
  enabled: boolean
  /** Off (push to talk) by default. */
  open_microphone: boolean
  /** The talk key's Windows virtual-key code, and its name. */
  key: number
  key_name: string
  /** null: Windows' default. */
  input: AudioDevice | null
  output: AudioDevice | null
  /** Percent: microphone 50 to 150, voice volume 0 to 150. */
  microphone: number
  volume: number
  noise_suppression: boolean
}

export type ProgressPhase = "receiving" | "resolving" | "checking_out" | "compiling" | "translating" | "pipelines" | "storing"

/** What a job's stage is about (src-tauri/src/api/view/job.rs, `stage_kind`). */
export type StageKind =
  | "update_failed"
  | "failed"
  | "none"
  | "playing"
  | "downloading"
  | "building"
  | "warming"
  | "installing_tools"
  | "uninstalling"
  | "moving"
  | "importing"
  | "checking"
  | "queued"
  | "other"

export interface LogView {
  from: number
  lines: string[]
  omitted: number
}

/** A chosen folder whose drive is not connected; `drive` is "D:" or a Mac volume's name. */
export interface OfflineFolder {
  what: "install" | "cache" | "saves" | "game"
  path: string
  drive: string
}
