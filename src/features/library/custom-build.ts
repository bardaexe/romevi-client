// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { pickFolder } from "@/api/dialogs"
import { setCustomBuild } from "@/api/library"
import { run } from "@/state/refresh"

/** Developer mode's own build (src-tauri/src/romevi/channels.rs `CUSTOM`): a game client package on this PC, played from its folder. */
export const CUSTOM_BUILD = "romevi://custom"

/** Asks for the package folder and makes it the custom build; the launcher says what a wrong folder lacks. */
export async function chooseCustomBuild(title: string) {
  const path = await pickFolder(title)
  if (path) await run(setCustomBuild(path))
}
