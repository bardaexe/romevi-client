// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Everything the window can ask the launcher to do (the `act` command, launcher/actions.rs `Action`),
// by area. Each area's actions are in its own file.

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

export type Action =
  | LibraryAction
  | InstallAction
  | PlayAction
  | SavesAction
  | LaunchAction
  | GameSettingsAction
  | ModsAction
  | FixAction
  | SettingsAction
  | DeveloperAction
  | BenchAction
  | UpdaterAction
  | SystemAction
