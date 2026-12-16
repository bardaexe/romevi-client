// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Vice Mods VI for the mock launcher (src-tauri/src/vice_mods.rs `vice_mods`, vicemods_bridge.rs).
// ?vicemods=missing (the default: not installed) · signedout · notlinked (signed in, no build set
// up there) · ready (signed in, the builds set up, two presets) · problems (ready, but Vice Mods VI
// lost Belobug's game folder and AvatarManz's preset; &problem=no_loader or moved for Belobug's) · unknown (an older app without a
// status file) · downloading · failed (its setup). With ?vicemods= the mock also installs DexNom,
// a build no Vice Mods VI loader starts. Belobug and AvatarManz run on larp and share one game
// folder, so they share its presets.

import type { ViceModsBuild, ViceModsProblem, ViceModsStep, ViceModsView } from "@/lib/types"

/** The mock Vice Mods VI setup's size, in bytes. */
const INSTALLER_BYTES = 14_059_896
/** How long the mock setup takes to download, in milliseconds. */
const DOWNLOAD_MS = 6000
/** How far into the download a ?vicemods=downloading preview starts, in milliseconds. */
const HEAD_START_MS = 3000

let downloadStarted = 0

/** ?vicemods= as the status file would say it. */
function mockStep(param: string | null): ViceModsStep {
  switch (param) {
    case "signedout":
      return "signed_out"
    case "notlinked":
      return "not_linked"
    case "ready":
    case "problems":
      return "ready"
    case "unknown":
      return "unknown"
    default:
      return "missing"
  }
}

/** The builds a Vice Mods VI loader starts in the mock: on larp. */
const LARP = new Set(["Belobug/VIctory-Belobug-AMD", "avatarmanz/VIctory-7900XTX"])

/** The presets (Vice Mods VI profiles) of the larp builds' game folder. */
const PRESET_MODS: Record<string, ViceModsBuild["mods"]> = {
  p1: [
    { ref: "vicemods/speedometer", name: "Speedometer", version: "0.1.0", on: true, works: true },
    { ref: "maksim-mods/menyoo", name: "Menyoo", version: "1.2.0", on: true, works: true },
    { ref: "garage-vi/expanded-vehicle-pack", name: "Expanded Vehicle Pack", version: "1.8.0", on: true, works: true },
    { ref: "vicemods/better-traffic", name: "Better Traffic", version: "0.4.1", on: true, works: true },
    { ref: "vicemods/handling-tweaks", name: "Handling Tweaks", version: "2.0.0", on: true, works: true },
    { ref: "community-mods/radio-plus", name: "Radio Plus", version: "0.3.0", on: false, works: false },
  ],
  p2: [
    { ref: "vicemods/speedometer", name: "Speedometer", version: "0.1.0", on: true, works: true },
    { ref: "vicemods/cinematic-camera", name: "Cinematic Camera", version: "1.0.2", on: true, works: true },
  ],
}
const PRESETS = [
  { id: "p1", name: "Driving", count: PRESET_MODS.p1.filter((m) => m.on).length, mods: PRESET_MODS.p1 },
  { id: "p2", name: "Story", count: PRESET_MODS.p2.filter((m) => m.on).length, mods: PRESET_MODS.p2 },
]
const SUPPORTS = ["games/detect", "play", "play?profile", "profile", "profile/new"]

/** Each build's preset, as the player chose it here (`vice_mods_preset`). */
const chosen = new Map<string, string | null>([["Belobug/VIctory-Belobug-AMD", "p1"]])

export function mockChoosePreset(repo: string, preset: string | null) {
  chosen.set(repo, preset)
}

/** With ?vicemods=, the mock installs this build too: one no Vice Mods VI loader starts. */
export const MOCK_NO_LOADER = "DexNom/VIctory"

/** ?vicemods=problems: what Vice Mods VI has in the way for each larp build. */
function mockProblem(repo: string, param: string | null): ViceModsProblem | null {
  if (param !== "problems") return null
  if (repo === "avatarmanz/VIctory-7900XTX") return { kind: "preset_gone" }
  if (repo !== "Belobug/VIctory-Belobug-AMD") return null
  const which = typeof location === "undefined" ? null : new URLSearchParams(location.search).get("problem")
  if (which === "no_loader") return { kind: "no_loader" }
  if (which === "moved") return { kind: "moved" }
  return { kind: "folder_missing", folder: "D:\\Games\\GTA VI" }
}

/** A build as vicemods_bridge.rs `build_view` gives it. */
export function mockViceModsBuild(repo: string, name: string, param: string | null, platform: string): ViceModsBuild | null {
  if (platform !== "windows") return null
  const loader = LARP.has(repo)
  const step = mockStep(param)
  const app: ViceModsStep = step === "ready" && !loader ? "not_linked" : step
  const linked = loader && (step === "ready" || step === "signed_out")
  const known = linked
  const problem = loader && step === "ready" ? mockProblem(repo, param) : null
  // A preset deleted in the app reads as none chosen (clean Play), as in build_view.
  const preset = known && problem?.kind !== "preset_gone" ? (chosen.get(repo) ?? null) : null
  const found = PRESETS.find((p) => p.id === preset)
  return {
    repo,
    name,
    id: repo.replace("/", "_").toLowerCase(),
    runtime: loader ? "larp" : "VIctory",
    loader,
    step: app,
    presets_known: known,
    own_saves: null,
    supports: step === "unknown" || step === "missing" ? [] : SUPPORTS,
    install: linked ? "01MOCKINSTALL" : null,
    preset: found ? found.id : null,
    preset_name: found?.name ?? null,
    count: found?.count ?? 0,
    presets: known ? PRESETS : [],
    mods: found ? PRESET_MODS[found.id] : [],
    problem,
    folder: linked && step === "ready" ? { path: "D:\\Games\\larp\\plugins", kind: "loader" } : null,
  }
}

/** The Mods tab's view: `param` is ?vicemods= (see the top of this file); `builds` the installed ones. */
export function mockViceMods(param: string | null, platform: string, install: boolean, builds: { repo: string; name: string }[] = []): ViceModsView {
  const which = install ? "downloading" : (param ?? "missing")
  if (install && !downloadStarted) downloadStarted = Date.now()
  const step = mockStep(param)
  const installed = step !== "missing"
  const view: ViceModsView = {
    available: platform === "windows",
    installed,
    // An older app: no status file, so no `profile` in `supports`. The tab knows it by that, never by its number.
    version: !installed ? null : step === "unknown" ? "0.2.13" : "0.2.14",
    offer: { version: "0.2.14", size: 14_059_896 },
    install: { state: "idle" },
    download_page: "https://vicemods6.com/download",
    state: step === "not_linked" ? "ready" : step,
    builds: builds.map((b) => mockViceModsBuild(b.repo, b.name, param, platform)).filter((b): b is ViceModsBuild => !!b),
  }
  if (!view.available) return { ...view, installed: false, version: null, offer: null, state: "missing", builds: [] }
  if (which === "failed") return { ...view, install: { state: "failed", error: "The downloaded Vice Mods VI setup does not match its published SHA-256 checksum, so it was not started." } }
  if (which === "downloading" || downloadStarted) {
    const got = Math.min(INSTALLER_BYTES, ((Date.now() - (downloadStarted || Date.now() - HEAD_START_MS)) / DOWNLOAD_MS) * INSTALLER_BYTES)
    return { ...view, install: got >= INSTALLER_BYTES ? { state: "started" } : { state: "downloading", got, total: INSTALLER_BYTES } }
  }
  return view
}
