// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// A pressed key, mouse button or wheel turn as the game's controls file names it
// (src-tauri/src/mnk_bindings.rs key_name). Left and right Shift, Ctrl and Alt are one key, as
// the game's own defaults have them.

/** KeyboardEvent.code values whose name is not the plain letter, digit or F key. */
const CODES: Record<string, string> = {
  Backspace: "Backspace",
  Tab: "Tab",
  Enter: "Enter",
  NumpadEnter: "Enter",
  ShiftLeft: "Shift",
  ShiftRight: "Shift",
  ControlLeft: "Ctrl",
  ControlRight: "Ctrl",
  AltLeft: "Alt",
  AltRight: "Alt",
  CapsLock: "CapsLock",
  Space: "Space",
  PageUp: "PageUp",
  PageDown: "PageDown",
  End: "End",
  Home: "Home",
  ArrowLeft: "Left",
  ArrowUp: "Up",
  ArrowRight: "Right",
  ArrowDown: "Down",
  Insert: "Insert",
  Semicolon: "Semicolon",
  Equal: "Equals",
  Comma: "Comma",
  Minus: "Minus",
  Period: "Period",
  Slash: "Slash",
  Backquote: "Grave",
  BracketLeft: "LBracket",
  Backslash: "Backslash",
  BracketRight: "RBracket",
  Quote: "Quote",
}

/** What a key press does while a control waits for its key. */
export type Captured = { kind: "key"; name: string } | { kind: "cancel" } | { kind: "clear" } | { kind: "ignore" }

/** A key press while capturing: Esc cancels, Delete clears, other keys the game reads are its new key. */
export function fromKey(code: string): Captured {
  if (code === "Escape") return { kind: "cancel" }
  if (code === "Delete") return { kind: "clear" }
  const letter = /^Key([A-Z])$/.exec(code)
  if (letter) return { kind: "key", name: letter[1] }
  const digit = /^Digit([0-9])$/.exec(code)
  if (digit) return { kind: "key", name: digit[1] }
  const pad = /^Numpad([0-9])$/.exec(code)
  if (pad) return { kind: "key", name: `Num${pad[1]}` }
  const functionKey = /^F([1-9]|1[0-2])$/.exec(code)
  if (functionKey) return { kind: "key", name: `F${functionKey[1]}` }
  const name = CODES[code]
  return name ? { kind: "key", name } : { kind: "ignore" }
}

/** A mouse button (MouseEvent.button) as the game names it. */
export function fromMouse(button: number): string | null {
  return ["Mouse1", "Mouse3", "Mouse2", "Mouse4", "Mouse5"][button] ?? null
}

/** A wheel turn (WheelEvent.deltaY) as the game names it. */
export function fromWheel(deltaY: number): string | null {
  return deltaY < 0 ? "WheelUp" : deltaY > 0 ? "WheelDown" : null
}

/** A control's keys with `name` in place of the one at `at` (past the end: added), each key once. */
export function withKey(keys: string[], at: number, name: string, single: boolean): string[] {
  if (single) return [name]
  const next = [...keys]
  if (at < next.length) next[at] = name
  else next.push(name)
  return next.filter((k, i) => next.indexOf(k) === i)
}

/** A control's keys without the one at `at`. */
export function withoutKey(keys: string[], at: number): string[] {
  return keys.filter((_, i) => i !== at)
}
