// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

/**
 * `next`, with every part that equals the same part of `prev` replaced by
 * `prev`'s own object; `prev` itself when nothing changed. Snapshots are plain
 * JSON, so arrays, plain objects and primitives are all there is.
 */
export function keepUnchanged<T>(prev: T, next: T): T {
  if (Object.is(prev, next)) return prev
  if (typeof prev !== "object" || typeof next !== "object" || prev === null || next === null) return next
  if (Array.isArray(prev) !== Array.isArray(next)) return next
  if (Array.isArray(prev)) {
    const nextItems = next as unknown[]
    let same = nextItems.length === prev.length
    const out = nextItems.map((item, i) => {
      const kept = i < prev.length ? keepUnchanged(prev[i], item) : item
      if (kept !== prev[i]) same = false
      return kept
    })
    return (same ? prev : out) as T
  }
  const prevFields = prev as Record<string, unknown>
  const nextFields = next as Record<string, unknown>
  const keys = Object.keys(nextFields)
  let same = keys.length === Object.keys(prevFields).length
  const out: Record<string, unknown> = {}
  for (const key of keys) {
    out[key] = key in prevFields ? keepUnchanged(prevFields[key], nextFields[key]) : nextFields[key]
    if (out[key] !== prevFields[key]) same = false
  }
  return (same ? prev : out) as T
}
