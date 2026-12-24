// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useCallback, useEffect, useState } from "react"
import { getRuntimeSettings, setRuntimeSetting } from "@/api/game-settings"
import type { RuntimeOption, RuntimeSettingsView } from "@/lib/types"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"
import { waitsForStart } from "./game-settings-rules"

/** How often the settings are read again while the game runs, in milliseconds. */
const POLL_MS = 2000

/**
 * A build's settings.ini as the launcher reads it: read again when its game starts or ends, and
 * every 2 s (and when the window comes back) while a game that applies changes live runs.
 * `locked` while there is no file, or while a game that reads it only at start runs.
 */
export function useRuntimeSettings(repo: string) {
  const [view, setView] = useState<RuntimeSettingsView | null>(null)
  // Start-only options changed while this game runs, where it does not say what it runs with.
  const [later, setLater] = useState<ReadonlySet<string>>(new Set())
  const playing = useStore((s) => !!s.snap && s.snap.job.running && s.snap.job.repo === repo && s.snap.job.stage_kind === "playing")
  const load = useCallback(() => {
    void run(getRuntimeSettings(repo)).then((found) => found && setView(found))
  }, [repo])
  // Read again when the game starts or ends: the game itself may have changed the file.
  useEffect(load, [load, playing])
  useEffect(() => {
    if (!playing) setLater(new Set())
  }, [playing])

  const running = playing || !!view?.running
  const live = !!view?.live
  // While a live game runs, its own changes (F7, the sensitivity keys) show within seconds, and
  // whenever the window comes back.
  useEffect(() => {
    if (!running || !live) return
    const timer = setInterval(load, POLL_MS)
    window.addEventListener("focus", load)
    return () => {
      clearInterval(timer)
      window.removeEventListener("focus", load)
    }
  }, [running, live, load])
  const locked = !view || !view.exists || (running && !live)
  const set = async (key: string, value: string) => {
    const next = await run(setRuntimeSetting(repo, key, value))
    if (next) setView(next)
    else load()
    if (running && live) setLater((s) => new Set(s).add(key))
  }
  const waits = (option: RuntimeOption) => waitsForStart(option, running, live, later)
  return { view, setView, playing, running, live, locked, set, waits }
}
