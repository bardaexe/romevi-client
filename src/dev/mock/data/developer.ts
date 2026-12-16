// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import type { DevToolView, HarnessSummary } from "@/lib/types"

/** Settings › Developer › Test harness: two earlier verdicts, newest first. */
export const MOCK_HARNESS_VERDICTS: HarnessSummary[] = [
  { file: "Belobug_VIctory-Belobug-AMD-20261130T201500Z.json", repo: "Belobug/VIctory-Belobug-AMD", scenario: "smoke", result: "fail", finished_at: 1796156100, duration_s: 41.2, reasons: ["Fail marker /0x887A0006/ at 41 s: host GPU device removed (0x887A0006)"] },
  { file: "Belobug_VIctory-Belobug-AMD-20261130T193000Z.json", repo: "Belobug/VIctory-Belobug-AMD", scenario: "boot", result: "pass", finished_at: 1796153400, duration_s: 60, reasons: [] },
]

/** The Developer section's tools, as dev_tools.rs lists them on Windows. */
export const MOCK_DEV_TOOLS: Omit<DevToolView, "install">[] = [
  { id: "node", name: "Node.js", tier: "recommended", found: true, installable: true, page: "https://nodejs.org/en/download" },
  { id: "python", name: "Python", tier: "recommended", found: true, installable: true, page: "https://www.python.org/downloads/" },
  { id: "cmake", name: "CMake", tier: "recommended", found: false, installable: true, page: "https://cmake.org/download/" },
  { id: "ninja", name: "Ninja", tier: "recommended", found: false, installable: true, page: "https://ninja-build.org" },
  { id: "llvm", name: "LLVM (clang, lld)", tier: "recommended", found: false, installable: true, page: "https://releases.llvm.org" },
  { id: "sccache", name: "sccache", tier: "recommended", found: false, installable: true, page: "https://github.com/mozilla/sccache" },
  { id: "gh", name: "GitHub CLI", tier: "recommended", found: true, installable: true, page: "https://cli.github.com" },
  { id: "vscode", name: "Visual Studio Code", tier: "recommended", found: true, installable: true, page: "https://code.visualstudio.com" },
  { id: "claude", name: "Claude Code", tier: "optional", found: false, installable: true, page: "https://docs.claude.com/en/docs/claude-code/overview" },
  { id: "codex", name: "Codex CLI", tier: "optional", found: false, installable: true, page: "https://github.com/openai/codex" },
  { id: "gemini", name: "Gemini CLI", tier: "optional", found: false, installable: true, page: "https://github.com/google-gemini/gemini-cli" },
  { id: "rea", name: "REA", tier: "optional", found: false, installable: true, page: "https://github.com/morluto/rea" },
  { id: "ghidra", name: "Ghidra", tier: "optional", found: false, installable: false, page: "https://ghidra-sre.org" },
  { id: "renderdoc", name: "RenderDoc", tier: "optional", found: false, installable: true, page: "https://renderdoc.org" },
  { id: "windbg", name: "WinDbg", tier: "optional", found: false, installable: true, page: "https://aka.ms/windbg/download" },
  { id: "procdump", name: "ProcDump", tier: "optional", found: false, installable: true, page: "https://learn.microsoft.com/sysinternals/downloads/procdump" },
]
