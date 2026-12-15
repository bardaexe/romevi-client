// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

// How far a long job is (src/components/shell/job-progress.tsx, src-tauri/src/progress.rs).
export default {
  /** What the job is doing, by progress.rs's phase. */
  phase: {
    receiving: "Downloading",
    resolving: "Unpacking",
    checking_out: "Writing files",
    compiling: "Building",
    translating: "Preparing shaders",
    pipelines: "Preparing pipelines",
    storing: "Storing pipelines",
  },
  /** "Building · 120 of 340" */
  count: "{phase} · {done} of {total}",
  /** A count with no total known: "Preparing shaders · 4,000" */
  counted: "{phase} · {done}",
  /** A download, as a share: "Downloading · 42%" ({percent} is written with its sign). */
  percent: "{phase} · {percent}",
  failed: { one: "{count} could not be made", other: "{count} could not be made" },
} as const
