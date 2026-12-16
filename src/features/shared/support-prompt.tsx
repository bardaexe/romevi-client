// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect } from "react"
import { toast } from "sonner"
import { openLink } from "@/api/links"
import { t } from "@/i18n"
import { useStore } from "@/state/store"

const OPENS = "vil.support.opens"
const LAST = "vil.support.last"
const NEVER = "vil.support.never"
/** Not on the first starts: the player is still finding their way. */
const FROM_OPEN = 3
const EVERY_DAYS = 30
/** A while after the window opens, so it never lands on top of startup notices. */
const DELAY_MS = 45_000

/**
 * Now and then, a quiet notice that the launcher's maker can be supported: from the third start,
 * at most once every 30 days, never while the game runs, and never again after "Don't show again".
 * It makes no sound and closes by itself. The same link is always in Settings › About.
 */
export function useSupportPrompt() {
  const ready = useStore((s) => !!s.snap?.notice_accepted)
  useEffect(() => {
    // No link to support (ROME VI has none yet): never asked.
    if (!ready || localStorage.getItem(NEVER) || !useStore.getState().snap?.brand.support) return
    const opens = Number(localStorage.getItem(OPENS) ?? 0) + 1
    localStorage.setItem(OPENS, String(opens))
    const last = Number(localStorage.getItem(LAST) ?? 0)
    if (opens < FROM_OPEN || Date.now() - last < EVERY_DAYS * 86_400_000) return
    const timer = window.setTimeout(() => {
      const s = useStore.getState()
      if (!s.snap || s.screenshot || (s.snap.job.running && s.snap.job.stage_kind === "playing")) return
      localStorage.setItem(LAST, String(Date.now()))
      const link = s.snap.brand.support
      toast(t("shell.support.title"), {
        description: t("settings.about.supportHint"),
        duration: 15_000,
        action: { label: t("shell.support.open"), onClick: () => openLink(link) },
        cancel: { label: t("shell.support.never"), onClick: () => localStorage.setItem(NEVER, "1") },
      })
    }, DELAY_MS)
    return () => window.clearTimeout(timer)
  }, [ready])
}
