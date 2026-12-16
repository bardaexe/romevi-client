// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect, useRef, useState } from "react"

/** How long after the last key a draft is sent, in milliseconds. */
const DRAFT_DELAY_MS = 400

/**
 * Text the player edits, kept locally while they type and sent `delay` ms
 * after the last key. A new value from the launcher replaces it only while
 * nobody is typing.
 */
export function useDraft(value: string, commit: (v: string) => void, delay = DRAFT_DELAY_MS) {
  const [draft, setDraft] = useState(value)
  const typing = useRef(false)
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const latest = useRef(commit)
  latest.current = commit
  useEffect(() => {
    if (!typing.current) setDraft(value)
  }, [value])
  useEffect(() => () => clearTimeout(timer.current), [])
  const change = (next: string) => {
    typing.current = true
    setDraft(next)
    clearTimeout(timer.current)
    timer.current = setTimeout(() => {
      typing.current = false
      latest.current(next)
    }, delay)
  }
  return [draft, change] as const
}
