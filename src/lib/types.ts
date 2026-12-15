// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The launcher's snapshot, as src-tauri/src/launcher/view.rs sends it.

export type OutputResolution = "Default" | "P720" | "P936" | "P1080" | "P1440" | "P2160" | "Screen"

/** How hard the game is asked to give memory back (src-tauri/src/launcher.rs MemorySaver). */
export type MemorySaver = "Normal" | "Light" | "VeryLight"

export interface Graphics {
  series_s: boolean
  render_scale: number
  fix_8gb: boolean
  bright_shadows: boolean
  fullscreen: boolean
  output: OutputResolution
  memory: MemorySaver
  /** A launch profile's options (src-tauri/src/launch_profile.rs): larp's. Other builds ignore them. */
  runtime: RuntimeOptions
}

/** How a build with a launch profile (larp) is started. */
export interface RuntimeOptions {
  /** DLSS's model preset (LARP_DLSS_PRESET); null leaves larp's own (M). */
  dlss_model: DlssModel | null
  /** FSR works out the picture's brightness itself; false sets LARP_FSR_AUTO_EXPOSURE=0. */
  fsr_auto_exposure: boolean
  /** Each frame waits a moment for a pipeline still compiling (LARP_PIPELINE_WAIT_MS=8). */
  smooth_shaders: boolean
  /** Frames a second; null for the profile's default (60). */
  frame_rate: number | null
  stream_budget: boolean
  skip_intro: boolean
  /** What the player plays with: the input mode and button prompts larp's own launchers pair. */
  controls: RuntimeControls
}

/** DLSS's model presets offered (src-tauri/src/launch_profile.rs, DlssModel). */
export type DlssModel = "J" | "K" | "L" | "M"

/** larp's own game settings for a project (src-tauri/src/larp_settings.rs, View). */
export interface LarpSettingsView {
  /** larp writes its settings file at the game's first start. */
  exists: boolean
  /** The project's game runs: nothing can be changed then, unless `live`. */
  running: boolean
  /** The options are the ones the file documents (ROME VI's runtime, VODKA), not larp's list. */
  documented: boolean
  /** The build's runtime applies a change while it runs (its package's bin\features.json, package_features.rs). */
  live: boolean
  /** The running game said what it runs with (settings.status.json beside the file). */
  status: boolean
  options: LarpOption[]
}

/** When a change reaches the running game: at once, at once by a short renderer reset, or at the next start. */
export type LarpWhen = "now" | "reset" | "start"

/** One of larp's game settings: its key in the file, its section, the values offered (without "default") and the file's value. */
export interface LarpOption {
  key: string
  section: "picture" | "untested"
  choices: string[]
  value: string
  /** The option's name and what it does, as the file's own comment gives them (English); null where the file does not document its options. */
  name: string | null
  about: string | null
  /** When a change reaches the running game (the game's status, else the file's comment); null where neither says. */
  when: LarpWhen | null
  /** Why it waits for the next start, in the runtime's words (English). */
  reason: string | null
  /** The value the running game uses; null when it does not run or did not say. */
  running: string | null
  /** The runtime's own line on its state (which DLSS, a hook missing), English. */
  status: string | null
  /** The title's own value, which Default leaves. */
  title: string | null
}

/** A ROME VI build's runtimes (src-tauri/src/romevi/client_runtimes.rs; actions.rs RuntimesView): its package's bin\\runtimes.json, checked. */
export interface RuntimesView {
  /** The package lists them; an older one does not. */
  listed: boolean
  /** The build's game runs: its runtimes' files are in use. */
  running: boolean
  components: RuntimeComponent[]
}

/** One runtime (its files share a name: DLSS, Streamline, DLSSRR...). */
export interface RuntimeComponent {
  name: string
  label: string
  version: string | null
  /** Installed with the build; an optional one is offered. */
  required: boolean
  /** For NVIDIA cards only. */
  nvidia: boolean
  state: "verified" | "needs_repair" | "not_installed"
  /** Files (relative to bin) not there, and there but not the pinned ones. */
  missing: string[]
  changed: string[]
}

/** A channel build's launch options (src-tauri/src/launch_options.rs; actions.rs LaunchOptionsView): its package's options.ini, read at each start. */
export interface LaunchOptionsView {
  /** The build's game runs: a change applies at its next start. */
  running: boolean
  /** Its package prepares its shaders ahead (bin\\prepare-shaders.ps1). */
  prepare_shaders: boolean
  /** DLSS Ray Reconstruction, an optional runtime: installed or not; null where the package does not list it. */
  ray_reconstruction: boolean | null
  /** Only the ones the package lists (bin\features.json); none for an older package. */
  options: LaunchOption[]
}

/** One launch option: one of `choices`, or a number in `min`..`max` (with up to `decimals` places), or both; "default" leaves the package's own. */
export interface LaunchOption {
  key: string
  group: "display" | "advanced" | "controller"
  /** The words offered, in the package's case, without "default". */
  choices: string[]
  min: number | null
  max: number | null
  decimals: number
  /** The number's unit ("MB"), as the package names it. */
  unit: string | null
  /** The listed value "default" behaves as, where the package says. */
  default_is: string | null
  value: string
  /** The value the running game started with; null when it does not run. */
  started: string | null
}

/** A channel build's mouse and keyboard controls (src-tauri/src/mnk_bindings.rs View): its package's bindings.ini. */
export interface BindingsView {
  /** The file exists (the game writes it at its first start; until then the defaults show). */
  exists: boolean
  running: boolean
  /** The build's runtime applies a change while it runs. */
  live: boolean
  options: BindingOption[]
  controls: BindingControl[]
}

/** A mouse or keyboard option: a word of `choices`, one of `steps`, or "on" / "off" when both are empty. */
export interface BindingOption {
  key: string
  choices: string[]
  steps: number[]
  value: string
}

/** One control and its keys, by the names the game writes (`Mouse1`, `Shift`, `F`). */
export interface BindingControl {
  key: string
  keys: string[]
  default: string[]
  /** Takes one key only. */
  single: boolean
}

/** "Configure for my PC" (src-tauri/src/pc_settings.rs, Recommendation; actions.rs RecommendationView). */
export interface LarpRecommendation {
  /** The settings file exists yet (the game writes it at its first start). */
  exists: boolean
  /** The settings to change, each with its reason; empty when the file already matches. */
  changes: { key: string; now: string; value: string; why: string }[]
  /** The console the game should see (true: Series S), and why; null when the card's memory is not known. */
  series_s: boolean | null
  series_s_why: string | null
  series_s_now: boolean
  console_change: boolean
  /** What the launcher does not change but the player should know. */
  advice: string[]
}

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
export type RuntimeControls = "auto" | "keyboard" | "xbox" | "playstation"

/** One control VIctory reads from the keyboard (src-tauri/src/controller_keys.rs). */
export interface ControllerControl {
  id: string
  label: string
  /** The Windows virtual-key code VIctory reads for it. */
  default_key: number
  /** The key the player chose, or the default. */
  key: number
}

export interface ControllerKeys {
  on: boolean
  controls: ControllerControl[]
}

/** One DLL in VIctory-NVIDIA's mods folder (src-tauri/src/mods.rs). */
export interface ModEntry {
  /** The name the game loads it by ("example.dll"), also while it is off. */
  file: string
  /** Its name in the folder now ("example.dll", or "example.dll.off" when off): what the actions take. */
  entry: string
  on: boolean
  bytes: number
}

/** VIctory-NVIDIA's mods folder: every DLL in it is loaded at each start. */
export interface ModsView {
  folder: string
  items: ModEntry[]
  /** The game's own mouse and keyboard keys file (bindings.ini) is there. */
  bindings: boolean
}

// --- Vice Mods VI (src-tauri/src/vice_mods.rs, vicemods_bridge.rs, vicemods_status.rs) ---

/** The Mods tab (src-tauri/src/vice_mods.rs `View`): the app, where the player stands with it, and the installed builds with their presets. */
export interface ViceModsView {
  /** The app runs on this system (Windows only). */
  available: boolean
  installed: boolean
  version: string | null
  /** The setup offered from Vice Mods' own host, when its release list answered. */
  offer: { version: string; size: number } | null
  install: { state: "idle" } | { state: "downloading"; got: number; total: number } | { state: "started" } | { state: "failed"; error: string }
  download_page: string
  /** Where the player stands with the app, from its status file (src-tauri/src/vicemods_bridge.rs `Step`). "not_linked" is per build, in `builds`. */
  state: ViceModsStep
  /** The installed builds, with their presets. */
  builds: ViceModsBuild[]
}

/** Missing: not installed. Signed out: no session. Not linked: the build is not set up there. Ready. Unknown: an older app without a status file. */
export type ViceModsStep = "missing" | "signed_out" | "not_linked" | "ready" | "unknown"

/** A mod of a preset (vicemods_bridge.rs `PresetMod`). */
export interface ViceModsPresetMod {
  /** `owner/slug`. */
  ref: string
  /** The app's name for it, or its slug. */
  name: string
  version: string
  on: boolean
  /** Its loaders include this build's runtime (or the app did not say). */
  works: boolean
}

/** One installed build as Vice Mods VI sees it (vicemods_bridge.rs `BuildView`): its preset (a Vice Mods VI profile) and that preset's mods. */
export interface ViceModsBuild {
  repo: string
  name: string
  /** Its id in vicemods.json. */
  id: string
  /** Its runtime's name (larp, ReVIctory, VODKA, VIctory). */
  runtime: string
  /** A Vice Mods VI loader starts it; otherwise mods aren't available for it yet. */
  loader: boolean
  step: ViceModsStep
  /** The app lists presets (an older one does not). */
  presets_known: boolean
  /** The links the app takes (its status file's `supports`): "games/detect", "play", "play?profile", "profile", "profile/new". */
  supports: string[]
  /** Modded Play keeps its own saves: the launcher's save or cache folder is in OneDrive or behind a folder link, which vm6's loader refuses. */
  own_saves: "one_drive" | "link" | null
  /** The app's install for this build (a game folder), for New preset. */
  install: string | null
  /** The preset it plays with; null plays clean. */
  preset: string | null
  preset_name: string | null
  /** Mods on in that preset. */
  count: number
  /** The presets of the build's install. */
  presets: { id: string; name: string; count: number; mods: ViceModsPresetMod[] }[]
  /** The mods of its preset. */
  mods: ViceModsPresetMod[]
  /** What in Vice Mods VI is in the way of playing it with its preset (vicemods_bridge.rs `Problem`). */
  problem: ViceModsProblem | null
  /** Where to add mods by hand (vicemods_bridge.rs `ModsFolder`): the mod loader's folder, the mods folder or the game folder. */
  folder: { path: string; kind: "loader" | "mods" | "game" } | null
}

/** A set-up build's problem in Vice Mods VI, shown like a build's own: a mark by the name and one way out. */
export type ViceModsProblem =
  | { kind: "folder_missing"; folder: string }
  | { kind: "no_loader" }
  | { kind: "moved" }
  | { kind: "preset_gone" }

/** A link to Vice Mods VI (vicemods_bridge.rs `Link`). */
export type ViceModsLink =
  | { kind: "detect" }
  | { kind: "profile"; profile: string }
  | { kind: "profile_new"; install: string; name: string }

export interface ScriptOptions {
  ray_tracing: boolean
  probe_rays: boolean
  hooks: boolean
}

export interface LaunchPreset {
  name: string
  args: string
  switches: string | null
  script_options: ScriptOptions | null
  projects?: string[]
  repo_script?: string | null
}

/** The player's PC, as the launcher found it (src-tauri/src/system.rs). */
export interface SystemInfo {
  gpus: { name: string; vendor: "NVIDIA" | "AMD" | "Intel" | "Apple" | "Other"; vram_gb: number | null }[]
  ram_gb: number | null
  cpu: string | null
  cpu_cores: number | null
  /** Running under Rosetta 2 (a translated process on Apple silicon). */
  translated?: boolean
  /** Windows only (null elsewhere): the most memory programs may commit (RAM plus page file), in GB. */
  commit_limit_gb?: number | null
  /** Windows only: the memory committed right now, in GB. */
  commit_used_gb?: number | null
  /** The OS version ("10.0.26100", the macOS version, the Linux kernel's release). */
  os_version?: string | null
  /** What the main card's Direct3D 12 offers (src-tauri/src/platform/d3d12.rs); null fields: not known (always, off Windows). */
  graphics?: { mesh_shaders: boolean | null; upload_heaps: boolean | null; shader_model: string | null; windows_build: number | null } | null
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
  /** The installed program's launch profile (src-tauri/src/launch_profile.rs), e.g. "larp". */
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

/** Which compatibility runner starts Windows builds on a Mac. */
export type RunnerKind = "none" | "crossover" | "wine" | "proton"

/** The player's runner settings, as the launcher saves them (runner.rs). */
export interface MacRunnerChoice {
  kind: RunnerKind
  /** CrossOver: the bottle's name. */
  bottle: string
  /** Wine: its program and prefix folder. */
  wine: string
  prefix: string
  /** Let the game's DLSS run through the runner's MetalFX. */
  metalfx: boolean
  /** NVIDIA's Streamline files for that DLSS path, from the player's own download. */
  streamline_dir: string
  /** Linux: the Proton folder chosen; empty for the newest found. */
  proton: string
}

export interface MacRunner extends MacRunnerChoice {
  /** Why the chosen runner cannot start anything, or null. */
  problem: string | null
  crossover: boolean
  bottles: string[]
  found_wine: string | null
  streamline_ok: boolean
  /** Linux: the Proton installs found, best first (the first is used unless one is chosen). */
  protons: { path: string; name: string }[]
}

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
  brand: { name: string; team: string; site: string; site_label: string; /** Where players can support the launcher's maker (src-tauri/src/brand.rs `SUPPORT`). */ support: string; support_label: string; source: string; platform: "windows" | "macos" | string; /** The ROME VI portal's address (src-tauri/src/brand.rs `portal_url`). */ portal: string }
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
    /** On by default: the game may record gameplay telemetry; it records it only when the server's owner allows it too (src-tauri/src/romevi/online.rs). */
    gameplay_telemetry?: boolean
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
  }
  active_builds: number
  /** The same job for several projects, one after another (src-tauri/src/launcher/bulk.rs). */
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
  /** A server asks for some of the player's ROME VI profile (src-tauri/src/romevi/profiles.rs); null when nothing is asked. */
  profile_prompt: ProfilePrompt | null
}

/** A profile field a server may ask for, in the order they are shown. */
export type ProfileField = "avatar" | "username" | "nickname" | "email" | "about"

/** A server's profile prompt: the game shows the same one, and an answer in either settles both. */
export interface ProfilePrompt {
  /** The portal's request id. */
  id: string
  /** The server's name as the portal lists it. */
  server: string
  fields: ProfileField[]
  email_verified: boolean
  /** Seconds left to answer when the snapshot was taken. */
  expires_in: number
}

/** The player's answer (main.rs profile_answer): the fields shared, "Don't ask again", or closed (`dismiss`). */
export interface ProfileAnswer {
  id: string
  share: ProfileField[]
  never_ask: boolean
  dismiss: boolean
}

export type BulkKind = "install" | "update" | "warm" | "uninstall"

/** How far a job's stage is, read from its tools' output (src-tauri/src/progress.rs). `total` null: unknown. */
export interface JobProgress {
  phase: ProgressPhase
  done: number
  total: number | null
  /** What could not be made (shaders that do not translate, pipelines that failed). */
  failed: number
}

export type ProgressPhase = "receiving" | "resolving" | "checking_out" | "compiling" | "translating" | "pipelines" | "storing"

/** What a job's stage is about (src-tauri/src/launcher/view.rs, `stage_kind`). */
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

export interface SaveOption {
  title: string
  detail: string
  kind: "continue" | "fresh" | "copy"
  path: string | null
  source: string | null
  /** Where this choice's save is: the active save's folder, where new profiles go, or the copy's. */
  folder?: string | null
}

export interface SavesList {
  has_current: boolean
  this_build: SaveOption[]
  other_builds: SaveOption[]
  favorites: SaveOption[]
}

/** A slot of an Xbox save folder (save_wgs.rs); `modified` in Unix seconds. */
export interface WgsSlot {
  name: string
  display: string
  modified: number | null
  bytes: number
  /** This build's save has a slot of that name, which importing replaces. */
  replaces: boolean
}

export interface WgsScan {
  folder: string
  slots: WgsSlot[]
  skipped: { name: string; reason: "missing" | "damaged" | "unsupported" }[]
}

/** A copy of a build's save, made before an import, a restore or a rename changed it; `at` in Unix seconds. */
export interface SaveBackup {
  id: string
  at: number
  /** modded: the saves Vice Mods VI's larp loader kept in the build's folder, copied before an update or removal. */
  reason: "import" | "restore" | "rename" | "modded"
  bytes: number
}

/** A folder another launcher keeps the game's saves in (save_transfer.rs); `newest` in Unix seconds. */
export interface SaveSource {
  /** Its title folder (`…952987A`), sent back to import from it. */
  path: string
  kind: "larp" | "larp_env" | "ignition" | "fork" | "folder"
  /** The folder's own name, for a larp fork or a picked folder. */
  name: string
  saves: number
  newest: number | null
  bytes: number
  /** How many of its slots replace one of this build's. */
  replaces: number
  /** It has a `storage` folder, copied with the saves. */
  storage: boolean
}

/** A slot of a build's active save; `modified` in Unix seconds. */
export interface SaveSlot {
  /** Its folder below `saves`, sent back to rename it or read its picture. */
  id: string
  /** The name the game shows. */
  display: string
  modified: number | null
  bytes: number
}

/** A switch as the build's own list describes it (switch_guide.rs; KLBF Lab's launch-options.json). */
export interface GuideSwitch {
  name: string
  values: string
  default: string
  category: string
  summary: string
  expect: string
  /** "safe", "experimental" or "debug only" in KLBF Lab's list. */
  risk: string
}

export interface SwitchGuide {
  switches: GuideSwitch[]
  /** Switches suggested for this PC (8 GB cards), with the value to add. */
  suggested: { name: string; value: string }[]
}

export interface PlayChoice {
  options: { title: string; detail: string }[]
  recommended: number | null
}

export type PlayNext = { next: "presets"; choice: PlayChoice } | { next: "saves" } | { next: "started" } | { next: "vicemods_signin" }

export type SaveChoice = { kind: "continue" } | { kind: "fresh" } | { kind: "copy"; path: string }

/** Everything the window can ask the launcher to do (src-tauri/src/launcher/actions.rs). */
/** A problem report: the full text, what a ticket to ROME VI support carries, and the project's
 *  GitHub issue link (src-tauri/src/report.rs). */
export interface ReportView {
  title: string
  text: string
  ticket: string
  build_url: string | null
}

/** A report sent to ROME VI support: the ticket's number and its page on the portal. */
export interface ReportSent {
  number: number
  url: string
}

/** Disk use of the workspace (src-tauri/src/storage.rs). Sizes are in bytes. */
export interface StorageView {
  total_bytes: number
  other_bytes: number
  free_bytes: number | null
  projects: {
    slug: string
    /** The repo to pass back to clear_cache / clear_previous. */
    repo: string
    label: string
    sources: number
    builds: number
    previous: number
    cache: number
    /** Saves and profiles: kept, never cleared. */
    saves: number
  }[]
}

/** An add-on for a project, as the `addons` action lists it (src-tauri/src/launcher/actions.rs, AddonView). */
export interface AddonView {
  id: string
  name: string
  summary: string
  /** What turning it on changes, shown before the player confirms. */
  warning: string
  source: string
  source_url: string | null
  /** The porting guide, for a project the patches don't fit. */
  guide_url: string | null
  /** The commit the patches were cut against. */
  base: string | null
  /** `NAME=value` lines. */
  switches: string[]
  on: boolean
  /** Whether the project's history has `base`; null when that can't be told (not installed). */
  fits: boolean | null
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

export type ResponsibilityId = "import-repo" | "agent-access" | "agent-patch" | "dev-mode" | "agent-auto-approve"

/** Where a developer tool's install is (src-tauri/src/dev_tools.rs). */
export type DevToolInstall = { state: "running" } | { state: "done" } | { state: "failed"; error: string }

/** A recommended or optional developer tool. `name` is the product's own name. */
export interface DevToolView {
  id: string
  name: string
  tier: "recommended" | "optional"
  found: boolean
  /** The launcher can install it here; otherwise only its page opens. */
  installable: boolean
  page: string
  install: DevToolInstall | null
}

/** A chosen folder whose drive is not connected; `drive` is "D:" or a Mac volume's name. */
export interface OfflineFolder {
  what: "install" | "cache" | "saves" | "game"
  path: string
  drive: string
}

/** What builds need around them on this PC (src-tauri/src/runtime_deps.rs). Names are the parts' own. */
export interface RuntimeReport {
  system: "windows" | "macos" | "linux"
  deps: { id: string; name: string; found: boolean; detail: string | null; required: boolean }[]
  program: string | null
  program_kind: "windows" | "native" | null
  libraries: { name: string; path: string | null }[]
  notes: string[]
}

/** One thing an agent run did (src-tauri/src/agent_runner.rs Event). */
export type AgentEvent =
  | { kind: "text"; text: string }
  | { kind: "tool"; name: string; args: string }
  | { kind: "result"; text: string; error: boolean }
  | { kind: "approval"; id: string; tool: string; args: string; summary: string; detail: string | null }
  /** The answer to an approval: the player's, "auto" when approved automatically, or a lapse. */
  | { kind: "answer"; id: string; approved: boolean; note: string | null }
  | { kind: "error"; text: string }
  | { kind: "done"; code: number | null; stopped: boolean }

/** Settings › Developer › Agent runner. `agents` are the ones on the PATH; `agent` the one a run uses. */
export interface AgentRunnerView {
  on: boolean
  agent: string | null
  agents: { id: string; name: string }[]
  auto_approve: boolean
  run: {
    repo: string
    agent: string
    running: boolean
    /** Every event so far; the window asks for the new ones (agentEvents). */
    events: number
    /** Approval requests waiting for the player, by id. */
    pending: string[]
  } | null
}

/** The run's events from number `from` on, as LogView gives a job's lines. */
export interface AgentEventsView {
  from: number
  events: AgentEvent[]
  omitted: number
}

/** Settings › Developer (src-tauri/src/launcher/view.rs DeveloperView). */
export interface DeveloperView {
  on: boolean
  /** The account has the developer role: Developer mode may be turned on. */
  allowed: boolean
  keep_log_history: boolean
  verbose_builds: boolean
  diagnostics_builds: boolean
  logs_dir: string
  /** The agent kit's folder (agent tool, MCP server, guide), written while Developer mode is on. */
  kit_dir: string | null
  tools: DevToolView[]
  /** The agent runner (src-tauri/src/agent_runner.rs), while Developer mode is on. */
  agent_runner?: AgentRunnerView | null
  /** Settings › Developer › Test harness is on (src-tauri/src/harness.rs). */
  harness_on: boolean
  /** The newest harness verdict of any project, while Developer mode and the harness are on. */
  harness_last: HarnessSummary | null
}

export type HarnessResult = "pass" | "fail" | "error"

/** A test harness verdict as the window lists it (harness.rs Summary). */
export interface HarnessSummary {
  /** Its file's name in logs/harness/. */
  file: string
  repo: string
  scenario: string
  result: HarnessResult
  /** Unix seconds. */
  finished_at: number
  duration_s: number
  reasons: string[]
}

/** A test harness scenario (harness.rs Scenario). */
export interface HarnessScenario {
  name: string
  description: string
  timeout_s: number
  min_alive_s: number
  pass_markers: string[]
  fail_markers: string[]
  env: Record<string, string>
  args: string[]
  source: "builtin" | "repo" | "workspace"
}

/** What `harness_scenarios` answers: the scenarios, and the scenario files that were skipped. */
export interface HarnessScenarios {
  scenarios: HarnessScenario[]
  problems: string[]
}

export type Action =
  | { type: "select"; repo: string | null }
  | { type: "refresh_projects" }
  | { type: "reset_personal_fps"; repo: string }
  | { type: "set_custom_build"; path: string | null }
  | { type: "set_include_exact60_fps"; include: boolean }
  | { type: "set_share_sessions"; value: boolean }
  | { type: "bench_mine"; repo: string }
  | { type: "set_gpu_filter"; value: number }
  | { type: "set_list_options"; show_nuked: boolean; sort: number; tier: number }
  | { type: "report"; repo: string }
  | { type: "send_report"; repo: string; note: string }
  | { type: "diagnostic_summary"; repo: string }
  | { type: "open_link"; url: string }
  | { type: "set_spec"; ram_gb: number | null; vram_gb: number | null }
  | { type: "check_repo"; repo: string }
  | { type: "install"; repo: string }
  | { type: "later"; repo: string; remote: string }
  | { type: "set_favorite"; repo: string; on: boolean }
  | { type: "start_bulk"; kind: BulkKind; repos: string[] }
  | { type: "stop_bulk" }
  | { type: "move_queued"; repo: string; up: boolean }
  | { type: "unqueue"; repo: string }
  | { type: "cancel_autoplay" }
  | { type: "play"; repo: string }
  | { type: "confirm_preset"; repo: string; index: number | null }
  | { type: "start_with_save"; repo: string; choice: SaveChoice }
  | { type: "warm"; repo: string }
  | { type: "prepare_shaders"; repo: string }
  | { type: "runtimes"; repo: string }
  | { type: "repair_runtimes"; repo: string; name?: string | null }
  | { type: "set_project_shaders"; repo: string; before_play: boolean; pipelines: boolean }
  | { type: "open_own_launcher"; repo: string }
  | { type: "fix"; repo: string }
  | { type: "clear_shader_cache"; repo: string }
  | { type: "set_shader_heap"; repo: string }
  | { type: "rollback"; repo: string }
  | { type: "install_version"; repo: string; version: string }
  | { type: "set_update_warning"; show: boolean }
  | { type: "set_save_protection"; enabled: boolean }
  | { type: "set_agent_access"; enabled: boolean }
  | { type: "set_developer"; developer_mode?: boolean; keep_log_history?: boolean; verbose_builds?: boolean; diagnostics_builds?: boolean }
  | { type: "install_dev_tool"; id: string }
  | { type: "dev_run"; repo: string }
  | { type: "harness_run"; repo: string; scenario: string; minutes?: number }
  | { type: "harness_scenarios"; repo: string }
  | { type: "harness_results"; repo?: string; last?: number }
  | { type: "harness_open"; file: string }
  | { type: "set_harness"; on: boolean }
  | { type: "runtime_deps"; repo?: string }
  | { type: "open_dev_tool_page"; id: string }
  | { type: "install_agent_skill" }
  | { type: "set_agent_runner"; on?: boolean; agent?: string; auto_approve?: boolean }
  | { type: "agent_start"; repo: string; prompt: string }
  | { type: "agent_stop" }
  | { type: "agent_approve"; id: string; approved: boolean }
  | { type: "set_controller_keys"; on: boolean }
  | { type: "set_ps_pads"; on: boolean }
  | { type: "set_controller_key"; control: string; key: number | null }
  | { type: "acknowledge"; id: ResponsibilityId }
  | { type: "trust_project"; repo: string }
  | { type: "uninstall"; repo: string }
  | { type: "find_builds"; folder: string }
  | { type: "adopt_builds"; builds: { folder: string; repo: string }[] }
  | { type: "stop" }
  | { type: "remove_custom"; repo: string }
  | { type: "add_repo_link"; link: string }
  /** Adds a download link and installs it; `file` is the chosen file's manifest key or name. */
  | { type: "add_download"; link: string; file?: string | null; name?: string | null }
  | { type: "import_build_zip"; path: string }
  | { type: "dismiss_import_error" }
  | { type: "install_tools" }
  | { type: "set_game_dir"; path: string }
  | { type: "find_game_files" }
  | {
      type: "set_settings"
      patch: Partial<{ warm_before_play: boolean; play_on_open: boolean; ingame_bar: boolean; quit_hotkey: string; pages_strict_handles: boolean; warm_pipelines: boolean; launch_args: string; extra_env: string; proxy_url: string }>
    }
  | { type: "set_default_graphics"; graphics: Graphics }
  | { type: "set_project_graphics"; repo: string; graphics: Graphics | null }
  | { type: "set_project_keep_game_settings"; repo: string; value: boolean }
  | { type: "set_project_args"; repo: string; value: string | null }
  | { type: "set_project_branch"; repo: string; value: string | null }
  | { type: "set_project_switches"; repo: string; value: string | null }
  | { type: "apply_advice"; repo: string; id: string }
  | { type: "set_script_option"; repo: string; option: keyof ScriptOptions; enabled: boolean }
  | { type: "larp_settings"; repo: string }
  | { type: "set_larp_setting"; repo: string; key: string; value: string }
  | { type: "larp_recommendation"; repo: string }
  | { type: "apply_larp_recommendation"; repo: string }
  | { type: "launch_options"; repo: string }
  | { type: "set_launch_option"; repo: string; key: string; value: string }
  | { type: "bindings"; repo: string }
  | { type: "set_binding"; repo: string; key: string; keys: string[] }
  | { type: "set_binding_option"; repo: string; key: string; value: string }
  | { type: "reset_bindings"; repo: string }
  | { type: "addons"; repo: string }
  | { type: "addon_set"; repo: string; id: string; on: boolean; confirmed?: boolean }
  | { type: "set_project_notes"; repo: string; notes: string }
  | { type: "save_preset"; repo: string; name: string; include_switches: boolean }
  | { type: "apply_preset"; repo: string; name: string | null }
  | { type: "delete_preset"; repo: string; name: string }
  | { type: "import_preset_file"; repo: string; path: string }
  | { type: "import_preset_text"; repo: string; text: string }
  | { type: "export_preset"; name: string; path: string }
  | { type: "preset_text"; name: string }
  | { type: "detected_preset"; repo: string }
  | { type: "choose_install_dir"; path: string }
  | { type: "use_default_install_dir" }
  | { type: "choose_cache_dir"; path: string }
  | { type: "use_default_cache_dir" }
  | { type: "choose_saves_dir"; path: string }
  | { type: "use_default_saves_dir" }
  | { type: "confirm_move"; answer: "move" | "keep" | "cancel" }
  | { type: "open"; what: "project_folder" | "backgrounds" | "workspace" | "update" | "cache" | "saves" | "mods" | "bindings" | "logs" | "agent_kit" | "dev_runs" | "harness" | "build_saves" | "runtimes"; repo?: string }
  | { type: "export_log"; path: string; repo?: string }
  | { type: "check_update" }
  /** One server by its portal id (Join, a romevi://connect link): its page, for the player to confirm. */
  | { type: "server_info"; id: string }
  /** Starts the installed channel build (`repo`, else the safest one installed) into a server. */
  | { type: "join_server"; id: string; repo?: string | null }
  /** Starts the installed channel build into the server running on this PC; refused when none answers. */
  | { type: "join_local"; repo?: string | null }
  /** Developer mode: starts the installed channel build as the plain game, without the framework or a server. */
  | { type: "play_single_player"; repo: string }
  | { type: "download_update" }
  | { type: "restart_to_update" }
  /** Swaps the launcher's window for the update screen, which downloads the update and restarts. */
  | { type: "update_now" }
  /** Leaves the update screen for the launcher's window; a download goes on. */
  | { type: "leave_update" }
  | { type: "saves_list"; repo: string }
  | { type: "checkpoint"; name: string; source: string }
  | { type: "import_save_zip"; path: string }
  | { type: "save_wgs_scan"; repo: string; folder: string }
  | { type: "save_wgs_import"; repo: string; folder: string; names: string[]; at?: number }
  | { type: "save_transfer_scan"; repo: string; folder?: string }
  | { type: "save_transfer_import"; repo: string; path: string; at?: number }
  | { type: "save_slots"; repo: string }
  | { type: "save_rename"; repo: string; slot: string; name: string; at?: number }
  | { type: "save_picture"; repo: string; slot: string }
  | { type: "save_backups"; repo: string }
  | { type: "switch_guide"; repo: string }
  | { type: "save_restore"; repo: string; id: string; at?: number }
  | { type: "export_save"; source: string; path: string }
  | { type: "delete_save"; path: string }
  | { type: "accept_notice" }
  | { type: "storage_scan" }
  | { type: "clear_cache"; repo: string }
  | { type: "mod_add"; path: string }
  | { type: "mod_set_on"; entry: string; on: boolean }
  | { type: "mod_remove"; entry: string }
  | { type: "vice_mods"; refresh?: boolean }
  | { type: "vice_mods_install" }
  | { type: "vice_mods_open" }
  | { type: "vice_mods_send"; link: ViceModsLink }
  | { type: "vice_mods_preset"; repo: string; preset: string | null }
  | { type: "vice_mods_folder"; repo: string }
  | { type: "reshade_check"; again?: boolean }
  | { type: "reshade_install"; repo: string }
  | { type: "reshade_set_on"; repo: string; on: boolean }
  | { type: "reshade_remove"; repo: string }
  | { type: "reshade_package"; repo: string; name: string; on: boolean }
  | { type: "reshade_look"; repo: string; look: ReshadeLook }
  | { type: "get_nvidia_files" }
  | { type: "set_fsr_dll"; path: string | null }
  | { type: "set_mac_runner"; runner: MacRunnerChoice }
  | { type: "clear_previous"; repo: string }
  | { type: "set_language"; language: string | null }
  | { type: "import_language"; path: string }
  | { type: "remove_language"; tag: string }
  | { type: "export_language_template"; path: string; window: unknown }
  | { type: "language_window"; tag: string }
  | { type: "set_system_languages"; languages: string[] }
  | { type: "bench_share"; repo: string; at: number }
  | { type: "bench_community"; repo: string }
  | { type: "set_never_ask_share"; value: boolean }
  | { type: "set_discord_presence"; value: boolean }
  | { type: "set_gameplay_telemetry"; value: boolean }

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

/** The ROME VI account the launcher is signed in with (romevi/account.rs `Account`). */
export interface Account {
  username: string
  nickname: string
  roles: string[]
  /** A confirmed email or a linked Google, Discord or Steam account: needed to share sessions. */
  trusted: boolean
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

/** A look: a ReShade preset the launcher writes (Ignition's values), or ReShade's own preset file. */
export type ReshadeLook = "none" | "sharp" | "vivid" | "cinematic" | "own"

/** One effect package from ReShade's own list (EffectPackages.ini). */
export interface ReshadePackage {
  name: string
  description: string
  /** Its GitHub page. */
  repository: string | null
  /** ReShade's setup always installs it. */
  required: boolean
  /** ReShade's setup ticks it to start with. */
  recommended: boolean
  installed: boolean
}

/** ReShade beside a build's program (src-tauri/src/reshade.rs). */
export interface ReshadeView {
  installed: boolean
  on: boolean
  version: string | null
  /** A dxgi.dll the launcher did not put there: left alone, so ReShade can't go in. */
  foreign: boolean
  /** Installed, but gone from the build's folder (an update replaced it): put back at the next Play. */
  missing: boolean
  look: ReshadeLook
  /** The effect packages installed, by name. */
  packages: string[]
  /** reshade.me's newest version, once looked up. */
  latest: string | null
  /** `latest` is newer than the version installed. */
  update: boolean
  checked: boolean
  /** A download runs for this build: what it says. */
  busy: string | null
  /** A download runs for another build. */
  waiting: boolean
  /** Why the last change failed. */
  error: string | null
  /** ReShade's list of effect packages (with which are installed here). */
  package_list: ReshadePackage[]
}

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

/** One server in the portal's public list (romevi/servers.rs), busiest first. */
export interface ServerListing {
  id: string
  name: string
  description: string
  tags: string[]
  owner: string
  /** The owner's user id on the portal (not shown). */
  owner_id?: string | null
  /** The server's country, ISO 3166-1 two letters, or empty. */
  region: string
  address: string
  port: number
  players: number
  max_players: number
  game_mode: string
  upvotes: number
  online_since: string | null
  /** An absolute address on the portal. */
  icon_url: string | null
}

/** One line of a server page's details, as its owner wrote it: text only. */
export interface ServerDetail {
  label: string
  value: string
}

/** One server as Join, romevi://connect links and its page see it (romevi/servers.rs `Joinable`). */
export interface ServerJoinable {
  id: string
  name: string
  owner: string
  players: number
  max_players: number
  /** Null while the server is not running. */
  address: string | null
  port: number | null
  /** Absolute addresses on the portal. */
  icon_url: string | null
  banner_url: string | null
  description: string
  tags: string[]
  region: string
  details: ServerDetail[]
  upvotes: number
  online: boolean
  online_since: string | null
  /** The most players at once in the last 24 hours. */
  peak_24h: number
}

/** A ROME VI server running on this PC, found without the portal (romevi/local.rs `LocalServer`). */
export interface LocalServer {
  /** Its portal id when it names one (romevi/local.rs `with_page`); else `local-<world>`, never a portal id. */
  id: string
  /** `127.0.0.1:<port>`. */
  address: string
  port: number
  /** The portal's name for it when it has a page there; else its own. */
  name: string
  mode: string
  players: number
  capacity: number
  /** Its page on the portal when the portal lists it: what the owner set there, with this
   * server's own players, slots and address (`127.0.0.1`), and online. */
  page: ServerJoinable | null
}

/** A player on the portal (romevi/friends.rs `Person`). */
export interface FriendPerson {
  id: string
  username: string
  nickname: string
  /** An absolute address on the portal; null: no picture of their own. */
  avatar_url: string | null
}

/** A friend, and the listed server they play on (romevi/friends.rs `Friend`). */
export interface Friend extends FriendPerson {
  /** Has the portal or the launcher open, or plays. */
  online: boolean
  playing: boolean
  server: { id: string; name: string; icon_url: string | null } | null
}

/** The friends list (romevi/friends.rs `Friends`). */
export interface Friends {
  friends: Friend[]
  incoming: FriendPerson[]
  outgoing: FriendPerson[]
}

export interface ServerPage {
  total: number
  servers: ServerListing[]
}
