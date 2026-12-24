// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useEffect, useRef, useState } from "react"
import { onOverlayShown, overlayCompact, overlayShown, previewShown } from "@/api/social-link"
import { framed } from "@/lib/shell"
import { cn } from "@/lib/utils"
import { clearOpening } from "./opening"

/** The panel's largest size, and the most of the screen it takes: as the overlay's program has them
 * (romevi-server crates/romevi-nui/src/social/frame.rs). */
const PANEL = { width: 880, height: 640, share: 0.78 }
/** What the overlay's frame says to the preview around it. */
interface Said {
  overlay: { open: boolean; compact: boolean }
}

/** The overlay in its preview: tells its shape, and takes Home as the game's key. */
if (framed) {
  const say = () => parent.postMessage({ overlay: { open: overlayShown(), compact: overlayCompact() } } satisfies Said, location.origin)
  onOverlayShown(say)
  say()
  addEventListener("keydown", (event) => event.key === "Home" && previewShown(!overlayShown()))
  addEventListener("message", (event) => event.origin === location.origin && event.data === "Home" && previewShown(!overlayShown()))
}

/**
 * In a browser: a picture in the game's place, and the overlay over it in a frame of its own, as large
 * as the game's program would draw it, so the page lays itself out as there.
 */
export function Preview() {
  const frame = useRef<HTMLIFrameElement>(null)
  const [shape, setShape] = useState<Said["overlay"]>({ open: true, compact: false })
  useEffect(clearOpening, [])
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => event.key === "Home" && frame.current?.contentWindow?.postMessage("Home", location.origin)
    const onSaid = (event: MessageEvent<Said>) => {
      if (event.origin === location.origin && event.data?.overlay) setShape(event.data.overlay)
    }
    addEventListener("keydown", onKey)
    addEventListener("message", onSaid)
    return () => {
      removeEventListener("keydown", onKey)
      removeEventListener("message", onSaid)
    }
  }, [])
  const query = new URLSearchParams(location.search)
  query.set("framed", "1")
  const share = `${PANEL.share * 100}%`
  const panel = shape.open && shape.compact
  return (
    <>
      <img src="/gta6/hero-bg.webp" alt="" className="fixed inset-0 size-full object-cover" />
      <iframe
        ref={frame}
        title="ROME VI"
        src={`${location.pathname}?${query}`}
        className={cn("fixed top-0 left-1/2 -translate-x-1/2 border-0 transition-[width,height] duration-200 ease-out motion-reduce:transition-none")}
        style={panel ? { width: `min(${PANEL.width}px, ${share})`, height: `min(${PANEL.height}px, ${share})` } : { width: "100%", height: "100%" }}
      />
    </>
  )
}
