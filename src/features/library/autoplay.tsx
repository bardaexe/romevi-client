// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect } from "react"
import { toast } from "sonner"
import { cancelAutoplay } from "@/api/play"
import { startPlay } from "@/features/shared/start-play"
import { t } from "@/i18n"
import { run } from "@/state/refresh"
import { useAlias } from "@/state/snapshot"
import { allProjects, useStore } from "@/state/store"

/** The countdown before autoplay ticks once a second. */
const COUNTDOWN_STEP_MS = 1000

/** How long the countdown gives to cancel, in seconds. */
const COUNTDOWN = 5

/**
 * Play on open (#313): when the launcher chose a game at its start, counts down on a
 * notification with Cancel, then presses Play for it (with its usual questions: preset, save).
 * The launcher forgets the choice either way, so the window never asks twice.
 */
export function useAutoplay() {
  const repo = useStore((s) => s.snap?.autoplay ?? null)
  const alias = useAlias()
  useEffect(() => {
    if (!repo) return
    const snap = useStore.getState().snap
    const project = snap ? allProjects(snap).find((p) => p.repo === repo) : undefined
    const name = project ? alias(project).name : repo
    const id = `autoplay:${repo}`
    let left = COUNTDOWN
    let done = false
    const finish = () => {
      if (done) return
      done = true
      clearInterval(timer)
      toast.dismiss(id)
      void run(cancelAutoplay())
    }
    const show = () =>
      toast(t("library.action.autoplay", { name, seconds: left }), {
        id,
        duration: Infinity,
        cancel: { label: t("common.cancel"), onClick: finish },
        onDismiss: finish,
      })
    const timer = setInterval(() => {
      left -= 1
      if (left > 0) return show()
      finish()
      void startPlay(repo)
    }, COUNTDOWN_STEP_MS)
    show()
    return () => {
      // Gone from the snapshot (or the window drawn again): no Cancel is sent for it.
      done = true
      clearInterval(timer)
      toast.dismiss(id)
    }
    // The name is read once: the countdown does not start again when it changes.
  }, [repo])
}
