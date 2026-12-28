// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The shell: sidebar, job card, window controls, launcher update notice (src/components, src/features/shared/launcher-update.tsx).
export default {
  /** The hidden look that seven clicks on the logo unlock. */
  unlocked: "A new look is unlocked. Find it in Settings, under Appearance.",
  /** The toasts' region, for screen readers. */
  notifications: "Notifications",
  nav: {
    /** The top nav's label for the Builds page (the page keeps its name). */
    builds: "Play",
    servers: "Servers",
    mods: "Mods",
    label: "Pages",
    library: "Library",
    support: "Support",
    settings: "Settings",
  },
  list: {
    title: "My library",
    fold: "Fold the library",
    unfold: "Show the library",
    label: "Projects",
    loadFailed: "The project list could not load.",
    sections: {
      builds: "Builds",
    },
    /** Developer mode: the button below Dev that adds the developer's own build (a package folder). */
    addCustom: "Add your own build",
    addCustomLine: "A package folder on this PC",
    /** The folder picker's title. */
    pickCustom: "Choose your build's package folder (the one with bin and framework)",
  },
  /** The second line of a project's row in the sidebar. */
  /** The rare notice that the launcher's maker can be supported (features/shared/support-prompt.tsx). */
  support: {
    title: "Enjoying ROME VI?",
    open: "Buy me a coffee",
    never: "Don't show again",
  },
  row: {
    mayNotRun: "May not run well on this PC",
    badgeDown: "DOWN",
    badgeUpdate: "UPDATE",
    takenDown: "Taken down · open on VIPortLive",
    keptCopy: "Taken down · installed copy kept",
    update: "Update available",
    imported: "Imported build",
    /** Developer mode's own build, played from its folder. */
    customBuild: "Your own build · from its folder",
    installedByLink: "Installed · added by link",
    byLink: "Added by link",
    notMeasured: "Not measured yet",
    verified: "Verified",
    /** After the fps: the project is installed from a copy of its repo on another site. */
    mirror: "Mirror",
    /** After the fps: the build is for another system than this one ("For Windows"). */
    otherSystem: "For {system}",
  },
  /** Several projects at once: the selection, its queue and "Update all". */
  bulk: {
    updateAll: "Update all ({count})",
    toolbar: "Selected projects",
    picked: {
      one: "{count} selected",
      other: "{count} selected",
    },
    clear: "Clear selection",
    pick: "Select",
    unpick: "Unselect",
    action: {
      install: "Install",
      update: "Update",
      warm: "Warm up shaders",
      uninstall: "Uninstall",
    },
    selected: {
      install: "Install selected ({count})",
      update: "Update selected ({count})",
      warm: "Warm up shaders ({count})",
      uninstall: "Uninstall selected ({count})",
    },
    running: {
      install: "Installing {at} of {total}",
      update: "Updating {at} of {total}",
      warm: "Warming up {at} of {total}",
      uninstall: "Uninstalling {at} of {total}",
    },
    finished: "Finished: {done} of {total}",
    failed: "{name}: failed, see its log",
    notStarted: "{name}: {reason}",
    stopRest: "Stop the ones still waiting",
    moveUp: "Move up",
    moveDown: "Move down",
    remove: "Remove from the queue",
  },
  job: {
    log: "Build log",
    dismiss: "Dismiss",
  },
  window: {
    minimise: "Minimise",
    maximise: "Maximise",
    restore: "Restore",
  },
  /** A new release of ROME VI itself. */
  update: {
    out: "ROME VI {tag} is out",
    outHint: "Update now, or later from the sidebar.",
    notes: "Notes",
    downloading: "Downloading {tag}",
    ready: "{tag} is ready",
    restart: "Restart now",
    failed: "Could not update to {tag}",
    page: "Download page",
    /** GitHub limits requests from the player's network; {time} is when it stops. */
    limited: "GitHub is limiting requests from your network right now. Try again after {time}, or download the update from the releases page.",
    /** The update screen (src/features/updater): its one line, and the bar's bytes. */
    preparing: "Preparing update…",
    fetching: "Downloading update…",
    installing: "Installing update…",
    restarting: "Restarting…",
    unfinished: "The update didn't finish",
    progress: "{got} of {total}",
    notNow: "Not now",
    /** While the download waits for the connection: back to the launcher, the download goes on there. */
    meanwhile: "Open the launcher meanwhile",
  },
  /** A chosen folder is on a drive that is not connected (src/components/shell/offline-strip.tsx). */
  offline: {
    title: "{drives} is not connected.",
    body: "Your {folders} are on it. Installs, updates, Play and saves that use them stop working until you plug it back in or choose other folders.",
    change: "Change folders",
    folders: {
      install: "install folder",
      cache: "shader cache folder",
      saves: "saves folder",
      game: "game files",
    },
  },
} as const
