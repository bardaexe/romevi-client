// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

/**
 * The one page column every page below the bar uses (Settings, Servers, Mods, a build's details):
 * the whole width between the sidebar and the friends list, 48 px sides, as the portal's
 * (romevi-portal web/src/lib/layout.ts). Long text keeps its own width (READABLE).
 */
export const PAGE_COLUMN = "w-full px-12"

/** Long explanations inside the column keep a readable line length. */
export const READABLE = "max-w-[680px]"
