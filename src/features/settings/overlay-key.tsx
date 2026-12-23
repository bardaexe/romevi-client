// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useEffect, useState } from "react"
import { setSettings } from "@/api/settings"
import { Button } from "@/components/ui/button"
import { Row } from "@/components/ui/group"
import { Switch } from "@/components/ui/switch"
import { useT } from "@/i18n"
import type { OverlaySettings } from "@/lib/types"
import { run } from "@/state/refresh"
import { useSettings } from "@/state/snapshot"
import { useStore } from "@/state/store"

/** Home (its Windows virtual-key code): the key unless the player chose another (src-tauri/src/settings/overlay.rs). */
const DEFAULT_KEY = 36
const DEFAULT_KEY_NAME = "Home"
/** The codes of Shift, Ctrl, Alt and the Windows keys: pressed on the way to another key. */
const MODIFIERS = [16, 17, 18, 91, 92]
/** Escape goes back in the overlay, so it never opens it; while a key waits, it cancels. */
const ESCAPE = 27
/** The longest key name the game takes. */
const MAX_KEY_NAME = 32

function keyName(event: KeyboardEvent): string {
  const name = event.key.length === 1 ? event.key.toUpperCase() : event.key
  return name.trim().slice(0, MAX_KEY_NAME) || event.code || String(event.keyCode)
}

/** What opens the overlay in the game: its key, and a controller's two sticks. Windows only. */
export function OverlayKeyRows() {
  const t = useT()
  const overlay = useSettings().overlay
  const windows = useStore((s) => s.snap?.brand.platform === "windows")
  const [capturing, setCapturing] = useState(false)
  const save = (change: Partial<OverlaySettings>) => void run(setSettings({ overlay: { ...overlay, ...change } }))
  useEffect(() => {
    if (!capturing) return
    const onKey = (event: KeyboardEvent) => {
      if (MODIFIERS.includes(event.keyCode)) return
      event.preventDefault()
      event.stopPropagation()
      setCapturing(false)
      if (event.keyCode !== ESCAPE) save({ key: event.keyCode, key_name: keyName(event) })
    }
    window.addEventListener("keydown", onKey, true)
    return () => window.removeEventListener("keydown", onKey, true)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [capturing])
  if (!windows) return null
  const changed = overlay.key !== DEFAULT_KEY
  return (
    <>
      <Row label={t("club.key.label")} hint={changed ? `${t("club.key.hint")} ${t("club.key.defaultHint", { key: DEFAULT_KEY_NAME })}` : t("club.key.hint")}>
        <span className="min-w-14 text-right font-mono text-secondary text-fg-2">{overlay.key_name}</span>
        <Button size="sm" variant={capturing ? "primary" : "ghost"} onClick={() => setCapturing(!capturing)}>
          {capturing ? t("club.key.press") : t("club.key.change")}
        </Button>
        {changed && (
          <Button size="sm" variant="ghost" onClick={() => save({ key: DEFAULT_KEY, key_name: DEFAULT_KEY_NAME })}>
            {t("club.key.reset")}
          </Button>
        )}
      </Row>
      <Row label={t("club.pad.label")} hint={t("club.pad.hint")}>
        <Switch checked={overlay.pad} onCheckedChange={(pad) => save({ pad })} aria-label={t("club.pad.label")} />
      </Row>
    </>
  )
}
