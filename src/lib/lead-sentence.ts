// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

/** The longest lead sentence shown, in characters (about two lines under the title). */
const LONGEST_LEAD = 170

/**
 * The summary's first sentence, whole, or nothing: never cut mid-word. Too
 * long for two lines under the title, or no full sentence at all (the
 * tracker's text can be clipped), and it is left to Overview > About.
 */
export function leadSentence(summary: string): string | null {
  const match = summary.trim().match(/^[\s\S]+?[.!?](?=["”’)]?(\s+["“(]?[A-Z0-9]|\s*$))/)
  const sentence = match?.[0].trim()
  return sentence && sentence.length <= LONGEST_LEAD ? sentence : null
}
