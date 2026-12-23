// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useEffect } from "react"
import { overlayShown, previewShown } from "@/api/social-link"

/** In a browser: a picture in the game's place, and Home as the game's key. */
export function Preview() {
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => event.key === "Home" && previewShown(!overlayShown())
    addEventListener("keydown", onKey)
    return () => removeEventListener("keydown", onKey)
  }, [])
  return <img src="/gta6/hero-bg.webp" alt="" className="fixed inset-0 size-full object-cover" />
}
