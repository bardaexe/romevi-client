// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Fix and verify, reports, storage and the game files in the mock.

import type { Action, StorageView } from "@/lib/types"
import { CHANGED, changed, params, SKIP, state } from "./state"

/** The fix actions, as the launcher answers them; SKIP for another area's action. */
export async function actFix(a: Action): Promise<unknown> {
  switch (a.type) {
    case "report":
      return {
        title: `${a.repo}: mock report`,
        text: "## What happened\n\n## Log (mock)\n",
        ticket: "## Launcher\n- ROME VI (mock)\n- System: Windows\n\n## Project\n- " + a.repo + "\n- Last stage: Install failed\n\n## Log (last 2 lines)\n```text\n== Installing\nERROR: mock failure\n```\n",
        build_url: a.repo.split("/").length === 2 ? `https://github.com/${a.repo}/issues/new` : null,
      }
    case "send_report":
      if (params.get("signed-out") === "1") throw new Error("Sign in to your ROME VI account to send a report.")
      return { number: 42, url: "https://portal.romevi.net/support/mock" }
    case "diagnostic_summary":
      return "ROME VI diagnostic summary\nLauncher: ROME VI (mock)\nProject: "
        + `${a.repo}\nProject folder: ${a.repo.replace("/", "_")}\nCommit: not recorded\n`
        + "Switches:\n  none set\nGraphics:\n  not found\nMemory: not found\n"
        + "OS build: not recorded\nLog: no log yet\n"
    case "install_tools":
      state.toolsReady = true
      break
    case "find_game_files":
    case "set_game_dir":
      state.gameDir = "D:\\Games\\Scarlett"
      break
    case "fix":
      state.job = { repo: a.repo, stage: "Fix and verify" }
      state.log = [
        "== Checking every known problem",
        "Fix and verify: **Known problem: about 30-40 s after the builder starts...**",
        "repo README.md:61 documents this problem and recommends VICTORY_BVH_BUILDER=0.",
        "Set VICTORY_BVH_BUILDER=0 from the project's own notes and read it back; saved for the next Play.",
        "Fix and verify: Some required game files are missing from the chosen folder.",
        "Searching for the game files from D:\\Games\\Scarlett onwards.",
        "Every required file is in D:\\Games\\Scarlett.",
        "Fix and verify: The D3D12 Agility SDK files are missing or not the expected version.",
        "Trying Microsoft's 1.620.2 package.",
        "checked D3D12\\D3D12Core.dll (70a6d47d…)",
        "Verified: 3 problem(s) fixed or checked; every check passed.",
      ]
      setTimeout(() => {
        state.job = null
        changed()
      }, 1600)
      break
    case "set_shader_heap":
      state.job = { repo: a.repo, stage: "Setting the NVIDIA shader heap" }
      state.log = [
        "== Setting the NVIDIA shader heap",
        "Setting the NVIDIA driver's shader heap for C:\\Users\\player\\AppData\\Local\\romevi\\target\\larp\\release\\larp.exe to 2048 MB (larp.exe nv-profile --mb 2048), through Windows' administrator prompt.",
        "nv-profile: shader heap for larp.exe is 2048 MiB (profile \"Larp (shader heap)\")",
        "The NVIDIA shader heap for C:\\Users\\player\\AppData\\Local\\romevi\\target\\larp\\release\\larp.exe is set to 2048 MB.",
      ]
      setTimeout(() => {
        state.job = { repo: a.repo, stage: "NVIDIA shader heap set" }
        changed()
      }, 1200)
      break
    case "clear_shader_cache":
      state.job = { repo: a.repo, stage: "Clearing the shader cache" }
      state.log = [
        "== Clearing the shader cache",
        "Fix and verify: The player asked to clear the shader cache. Deletes what is inside the project's cache folder and checks that it is empty; the next Play fills it again.",
        "Cleared 182.4 MB from C:\\Users\\player\\AppData\\Local\\romevi\\cache\\victory and checked it is empty; the next Play fills it again.",
        "Fixed and checked: Cleared 182.4 MB from the cache folder and checked it is empty.",
      ]
      setTimeout(() => {
        state.job = null
        changed()
      }, 1200)
      break
    case "storage_scan": {
      const MB = 1024 * 1024
      const view: StorageView = {
        total_bytes: 9.4 * 1024 * MB,
        other_bytes: 0.2 * 1024 * MB,
        free_bytes: 212 * 1024 * MB,
        projects: [
          { slug: "Kelvaroq", repo: "stellarr-studio/kelvaroq", label: "Kelvaroq", sources: 0.6 * 1024 * MB, builds: 2.1 * 1024 * MB, previous: 1.9 * 1024 * MB, cache: 3.2 * 1024 * MB, saves: 14 * MB },
          { slug: "Belobug", repo: "Belobug/VIctory-Belobug-AMD", label: "Belobug", sources: 0.4 * 1024 * MB, builds: 0.9 * 1024 * MB, previous: 0, cache: 0, saves: 3 * MB },
        ],
      }
      return view
    }
    case "clear_cache":
      break
    default:
      return SKIP
  }
  return CHANGED
}
