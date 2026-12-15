// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The System page (src/features/system/system-view.tsx): a ROME VI build's runtimes and this PC.
export default {
  title: "System",
  description: "The runtimes the game uses, checked against what each build pins, and this PC's driver settings.",
  build: "Build",
  noBuilds: "Install a ROME VI build to see its runtimes here.",
  notListed: "This build does not list its runtimes. Fix and verify checks its files.",
  running: "The game is running: close it to repair or install a runtime.",
  runtimes: {
    title: "Runtimes",
    hint: "Downloaded from each publisher and checked against the SHA-256 the build pins.",
    verify: "Verify all",
    repairAll: "Repair all",
    open: "Open folder",
  },
  optional: {
    title: "Optional",
    hint: "Not installed with the build. Install one to use it in the game.",
  },
  state: {
    verified: "Verified",
    needs_repair: "Needs repair",
    not_installed: "Not installed",
  },
  missing: "Missing: {files}",
  changed: "Changed: {files}",
  nvidiaOnly: "For NVIDIA graphics cards.",
  repair: "Repair",
  install: "Install",
  pc: {
    title: "This PC",
    shaderHeap: "NVIDIA shader heap",
    shaderHeapHint: "Gives the game a {mb} MB shader heap in the NVIDIA driver, so it does not stop right after the loading screen. Asks for administrator rights.",
    shaderHeapSet: "Set",
    noNvidia: "This PC has no NVIDIA graphics card: nothing to set.",
  },
} as const
