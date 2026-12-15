// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

// The Changes tab's list of versions to install (src/features/library/versions-list.tsx).
export default {
  title: "Versions",
  intro: "Install an earlier or newer version of this project, for example to go back to one that worked.",
  introRelease: "Releases of this project with a download for this PC.",
  show: "Show versions",
  loading: "Loading versions…",
  empty: "No versions to show.",
  installed: "Installed",
  install: "Install this version",
  commit: "Commit {commit}",
  prerelease: "Pre-release",
  showAll: "Show all {count}",
  retry: "Try again",
  error: {
    rateLimit: "GitHub is limiting requests from this network. Try again in a few minutes.",
    unavailable: "The versions of this project can't be listed.",
    error: "The versions could not be loaded.",
  },
  confirm: {
    title: "Install {version}?",
    kept: "The build you have now is kept as the previous build, so you can restore it from this tab.",
    replaced: "This replaces the version you have now.",
    action: "Install",
  },
} as const
