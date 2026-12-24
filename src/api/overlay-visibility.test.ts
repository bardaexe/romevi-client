// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { expect, it } from "vitest"
import { hideWhileClosed } from "./overlay-visibility"

it("a closed overlay is a hidden page, and says when that changes", () => {
  const page = new EventTarget() as Document
  let open = false
  let changed = () => undefined as void
  const seen: string[] = []
  page.addEventListener("visibilitychange", () => seen.push(page.visibilityState))
  hideWhileClosed(
    page,
    () => open,
    (listener) => ((changed = listener), () => undefined),
  )
  expect([page.visibilityState, page.hidden]).toEqual(["hidden", true])
  open = true
  changed()
  // Another shape.
  changed()
  open = false
  changed()
  expect(seen).toEqual(["visible", "hidden"])
})
