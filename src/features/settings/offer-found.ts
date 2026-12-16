// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { findBuilds } from "@/api/library"
import { useStore } from "@/state/store"

/**
 * After the player chooses an install folder: builds already in that folder (their checkouts and
 * releases beside the launcher's own) are offered at once in Add a build › On this PC.
 */
export async function offerFound(folder: string) {
  try {
    const found = await findBuilds(folder)
    if (found.some((f) => !f.skip)) useStore.getState().open({ kind: "import", folder })
  } catch {
    // Nothing to offer: the folder can't be read, or holds no build.
  }
}
