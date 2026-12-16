// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { describe, expect, it } from "vitest"
import { fromKey, fromMouse, fromWheel, withKey, withoutKey } from "./key-capture"

describe("key capture", () => {
  it("names keys as the game's controls file does", () => {
    // The same names src-tauri/src/mnk_bindings.rs reads (every_key_name_the_window_captures_is_read).
    const codes: [string, string][] = [
      ["KeyA", "A"], ["KeyZ", "Z"], ["Digit0", "0"], ["Digit9", "9"], ["Backspace", "Backspace"], ["Tab", "Tab"],
      ["Enter", "Enter"], ["NumpadEnter", "Enter"], ["ShiftLeft", "Shift"], ["ShiftRight", "Shift"], ["ControlLeft", "Ctrl"],
      ["AltRight", "Alt"], ["CapsLock", "CapsLock"], ["Space", "Space"], ["PageUp", "PageUp"], ["PageDown", "PageDown"],
      ["End", "End"], ["Home", "Home"], ["ArrowLeft", "Left"], ["ArrowUp", "Up"], ["ArrowRight", "Right"], ["ArrowDown", "Down"],
      ["Insert", "Insert"], ["Numpad0", "Num0"], ["Numpad9", "Num9"], ["F1", "F1"], ["F9", "F9"], ["F10", "F10"], ["F12", "F12"],
      ["Semicolon", "Semicolon"], ["Equal", "Equals"], ["Comma", "Comma"], ["Minus", "Minus"], ["Period", "Period"],
      ["Slash", "Slash"], ["Backquote", "Grave"], ["BracketLeft", "LBracket"], ["Backslash", "Backslash"],
      ["BracketRight", "RBracket"], ["Quote", "Quote"],
    ]
    for (const [code, name] of codes) expect(fromKey(code)).toEqual({ kind: "key", name })
    expect(fromKey("Escape")).toEqual({ kind: "cancel" })
    expect(fromKey("Delete")).toEqual({ kind: "clear" })
    expect(fromKey("F13")).toEqual({ kind: "ignore" })
    expect(fromKey("MetaLeft")).toEqual({ kind: "ignore" })
    expect([0, 1, 2, 3, 4].map(fromMouse)).toEqual(["Mouse1", "Mouse3", "Mouse2", "Mouse4", "Mouse5"])
    expect(fromMouse(5)).toBeNull()
    expect([fromWheel(-120), fromWheel(120), fromWheel(0)]).toEqual(["WheelUp", "WheelDown", null])
  })

  it("replaces, adds and removes a control's keys", () => {
    expect(withKey(["Q", "Mouse5"], 0, "E", false)).toEqual(["E", "Mouse5"])
    expect(withKey(["Q"], 1, "Mouse5", false)).toEqual(["Q", "Mouse5"])
    expect(withKey(["Q", "Mouse5"], 2, "Q", false)).toEqual(["Q", "Mouse5"])
    expect(withKey(["H"], 1, "J", true)).toEqual(["J"])
    expect(withoutKey(["Shift", "Enter"], 0)).toEqual(["Enter"])
  })
})
