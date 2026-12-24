// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

// Words used all over the window: buttons, states and short labels.
export default {
  cancel: "Cancel",
  continue: "Continue",
  confirm: "Confirm",
  close: "Close",
  save: "Save",
  delete: "Delete",
  remove: "Remove",
  refresh: "Refresh",
  retry: "Try again",
  back: "Back",
  done: "Done",
  read: "Read",
  change: "Change…",
  choose: "Choose…",
  openFolder: "Open folder",
  copy: "Copy",
  copied: "Copied",
  yes: "Yes",
  no: "No",
  later: "Later",
  loading: "Loading…",
  checking: "Checking…",
  /** Beside data from before, while it is asked for again. */
  updating: "Updating",
  /** Beside data from before that could not be asked for again; `time` is a time of day. */
  asOf: "From {time}",
  on: "On",
  off: "Off",
  none: "None",
  unknown: "Unknown",
  ok: "OK",
  install: "Install",
  play: "Play",
  uninstall: "Uninstall",
  update: "Update",
  stop: "Stop",
  import: "Import",
  export: "Export",
  find: "Find",
  /** A project's name in Screenshot mode; `n` is its number ("01"). */
  exampleProject: "Example project {n}",
  errors: {
    copyFailed: "The text could not be copied.",
  },
} as const
