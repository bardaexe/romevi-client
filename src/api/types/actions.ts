// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Everything the window can ask the launcher to do (the `act` command, src-tauri/src/api/actions/ `Action`),
// by area. Each area's actions are in its own file; an action names its area and its type.

import type { LibraryAction } from "./library"
import type { InstallAction } from "./install"
import type { PlayAction } from "./play"
import type { SavesAction } from "./saves"
import type { LaunchAction } from "./launch"
import type { GameSettingsAction } from "./game-settings"
import type { ModsAction } from "./mods"
import type { FixAction } from "./fix"
import type { SettingsAction } from "./settings"
import type { DeveloperAction } from "./developer"
import type { BenchAction } from "./bench"
import type { UpdaterAction } from "./updater"
import type { SystemAction } from "./system"

/** The area an action belongs to: the launcher reads `area`, then `type` within it. */
export type ActionArea = Action["area"]

/** One action as sent: `{ area: "install", type: "install", repo }`. */
export type Action =
  | ({ area: "library" } & LibraryAction)
  | ({ area: "install" } & InstallAction)
  | ({ area: "play" } & PlayAction)
  | ({ area: "saves" } & SavesAction)
  | ({ area: "launch" } & LaunchAction)
  | ({ area: "game_settings" } & GameSettingsAction)
  | ({ area: "mods" } & ModsAction)
  | ({ area: "fix" } & FixAction)
  | ({ area: "settings" } & SettingsAction)
  | ({ area: "developer" } & DeveloperAction)
  | ({ area: "bench" } & BenchAction)
  | ({ area: "updater" } & UpdaterAction)
  | ({ area: "system" } & SystemAction)
