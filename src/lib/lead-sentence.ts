// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

/**
 * The summary's first sentence, whole, or nothing: never cut mid-word. Too
 * long for two lines under the title, or no full sentence at all (the
 * tracker's text can be clipped), and it is left to Overview > About.
 */
export function leadSentence(summary: string): string | null {
  const m = summary.trim().match(/^[\s\S]+?[.!?](?=["”’)]?(\s+["“(]?[A-Z0-9]|\s*$))/)
  const s = m?.[0].trim()
  return s && s.length <= 170 ? s : null
}
