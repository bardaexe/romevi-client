// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { useState } from "react"
import type * as React from "react"
import { setSettings } from "@/api/settings"
import { Button } from "@/components/ui/button"
import { Row } from "@/components/ui/group"
import { useT } from "@/i18n"
import { cn } from "@/lib/utils"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/** The highest function key a keyboard has: F24. */
const HIGHEST_FUNCTION_KEY = 24

/** The default, as src-tauri/src/quit_hotkey.rs saves it. */
const DEFAULT = "Alt+F4"

const NAMED: Record<string, string> = {
  Space: "Space",
  Enter: "Enter",
  NumpadEnter: "Enter",
  Pause: "Pause",
  PageUp: "PageUp",
  PageDown: "PageDown",
  End: "End",
  Home: "Home",
  ArrowLeft: "Left",
  ArrowUp: "Up",
  ArrowRight: "Right",
  ArrowDown: "Down",
  Insert: "Insert",
  Delete: "Delete",
}

/** The key a press ends with, by its place on the keyboard (`KeyboardEvent.code`), named as quit_hotkey.rs reads it. */
function keyName(code: string): string | null {
  const letter = /^Key([A-Z])$/.exec(code)
  if (letter) return letter[1]
  const digit = /^Digit([0-9])$/.exec(code)
  if (digit) return digit[1]
  const functionKey = /^F([0-9]{1,2})$/.exec(code)
  if (functionKey && Number(functionKey[1]) >= 1 && Number(functionKey[1]) <= HIGHEST_FUNCTION_KEY) return `F${functionKey[1]}`
  return NAMED[code] ?? null
}

type Pressed = { keys: string } | { needsModifier: true } | null

/** A press as the setting's text ("Ctrl+Shift+Q"), with quit_hotkey.rs's rules: typing keys need Ctrl or Alt. */
function combo(event: React.KeyboardEvent): Pressed {
  const key = keyName(event.code)
  if (!key) return null
  const typing = /^[A-Z0-9]$/.test(key) || key === "Space" || key === "Enter"
  if (typing && !event.ctrlKey && !event.altKey) return { needsModifier: true }
  if (event.ctrlKey && event.altKey && key === "Delete") return null
  const mods = [event.ctrlKey && "Ctrl", event.altKey && "Alt", event.shiftKey && "Shift"].filter(Boolean)
  return { keys: [...mods, key].join("+") }
}

/** Settings › Shaders and launch: the keys that close the game from inside it, as Stop does (src-tauri/src/quit_hotkey.rs). Windows only. */
export function QuitHotkeyRow() {
  const t = useT()
  const saved = useStore((s) => s.snap?.settings.quit_hotkey ?? DEFAULT)
  const windows = useStore((s) => s.snap?.brand.platform === "windows")
  const [listening, setListening] = useState<"keys" | "modifier" | null>(null)
  if (!windows) return null

  const save = (keys: string) => void run(setSettings({ quit_hotkey: keys }))
  const shown = (keys: string) =>
    keys.toLowerCase() === "off"
      ? t("overlay.quitKey.off")
      : keys
          .split("+")
          .map((part) => (part === "Ctrl" ? t("overlay.quitKey.ctrl") : part === "Shift" ? t("overlay.quitKey.shift") : part === "Alt" ? t("overlay.quitKey.alt") : part))
          .join("+")

  const onKeyDown = (event: React.KeyboardEvent<HTMLButtonElement>) => {
    if (!listening) return
    // While listening every key is the setting's, not the page's (Tab, Enter, F5 and the rest).
    event.preventDefault()
    event.stopPropagation()
    if (["Control", "Alt", "Shift", "Meta"].includes(event.key)) return
    if (event.code === "Escape") return setListening(null)
    if (event.code === "Backspace") {
      setListening(null)
      return save("off")
    }
    const pressed = combo(event)
    if (!pressed) return
    if ("needsModifier" in pressed) return setListening("modifier")
    setListening(null)
    if (pressed.keys !== saved) save(pressed.keys)
  }

  return (
    <Row label={t("overlay.quitKey.label")} hint={t("overlay.quitKey.hint")}>
      {saved !== DEFAULT && !listening && (
        <Button size="sm" variant="ghost" onClick={() => save(DEFAULT)}>
          {t("overlay.quitKey.reset")}
        </Button>
      )}
      <Button
        size="sm"
        variant="secondary"
        className={cn("min-w-28 tabular-nums", listening && "text-fg-3")}
        aria-label={t("overlay.quitKey.label")}
        onClick={() => setListening("keys")}
        onKeyDown={onKeyDown}
        // Ctrl+Space just taken must not click the button again on its way up.
        onKeyUp={(event) => {
          if (event.code === "Space" && (event.ctrlKey || event.altKey)) event.preventDefault()
        }}
        onBlur={() => setListening(null)}
      >
        {listening === "keys" ? t("overlay.quitKey.press") : listening === "modifier" ? t("overlay.quitKey.addModifier") : shown(saved)}
      </Button>
    </Row>
  )
}
