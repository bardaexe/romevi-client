// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Mods: the mods folder, Vice Mods VI and ReShade.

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

/** What the window can ask the launcher to do about mods: the mods folder, Vice Mods VI and ReShade (the `act` command). */
export type ModsAction =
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
