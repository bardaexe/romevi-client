// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The PC and a ROME VI build's runtimes.

/** A ROME VI build's runtimes (src-tauri/src/online/client_runtimes.rs; src-tauri/src/api/actions/system.rs RuntimesView): its package's bin\\runtimes.json, checked. */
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

/** What the window can ask the launcher to do about the PC and a ROME VI build's runtimes (the `act` command). */
export type SystemAction =
  | { type: "open_link"; url: string }
  | { type: "runtimes"; repo: string }
  | { type: "repair_runtimes"; repo: string; name?: string | null }
  | { type: "open"; what: "project_folder" | "backgrounds" | "workspace" | "update" | "cache" | "saves" | "mods" | "bindings" | "logs" | "agent_kit" | "dev_runs" | "harness" | "build_saves" | "runtimes"; repo?: string }
