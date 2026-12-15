// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { type ClassValue, clsx } from "clsx"
import { twMerge } from "tailwind-merge"

/** One of ROME VI's own channel builds (`romevi://release` and the others): installed from the
 *  portal's signed downloads, so never asked about like a stranger's Git project. */
export function isChannel(repo: string): boolean {
  return repo.startsWith("romevi://")
}

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs))
}
