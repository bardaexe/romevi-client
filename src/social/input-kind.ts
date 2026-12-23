// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

/**
 * Whether the last thing pressed was a key or the mouse, on <html data-input>: the overlay's engine
 * shows the focus ring on what a click focused too, and overlay.css takes it away there.
 */
export function followInputKind() {
  const say = (kind: "keys" | "pointer") => () => {
    document.documentElement.dataset.input = kind
  }
  addEventListener("keydown", say("keys"), true)
  addEventListener("pointerdown", say("pointer"), true)
}
