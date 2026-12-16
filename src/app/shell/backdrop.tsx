// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Aurora } from "@/components/art/aurora"
import { useBackdrop } from "@/lib/backdrops"
import { useSelected } from "@/state/snapshot"
import { useStore } from "@/state/store"

const NONE: string[] = []

/**
 * The Builds page's art, behind the whole window: the top bar, the sidebar and the friends rail are
 * frosted glass over it, and the page shows it clear (DESIGN.md › Window layout). Other pages have
 * the page colour behind them. The library's scroll sets `--cover` on the shell (0 at rest, 1 a
 * page down), which lifts and dims the art as the details sheet comes up.
 */
export function AppBackdrop() {
  const project = useSelected()
  const pictures = useStore((s) => (s.screenshot ? NONE : (s.snap?.backgrounds ?? NONE)))
  const playing = useStore((s) => !!s.snap?.job.running && s.snap.job.stage_kind === "playing")
  return (
    <div aria-hidden className="pointer-events-none absolute inset-0 overflow-hidden">
      <div className="absolute inset-0 origin-center bg-[#1a1230] [container-type:size] [transform:translateY(calc(var(--cover)*-48px))_scale(calc(1+var(--cover)*0.08))]">
        {pictures.length ? <Aurora seed={project?.repo ?? "library"} still={playing} pictures={pictures} art={null} /> : <GtaArt />}
      </div>
      <div className="absolute inset-0 bg-ground opacity-[calc(var(--cover)*0.6)]" />
    </div>
  )
}

/** The game's key art, framed for the whole window (src/lib/backdrops.ts). */
function GtaArt() {
  const backdrop = useBackdrop()
  const vars = { "--art-aspect": backdrop.aspect, "--art-anchor": backdrop.anchor, "--art-target": backdrop.target, "--art-ty": backdrop.ty } as React.CSSProperties
  return (
    <>
      <img key={backdrop.id} src={backdrop.src} alt="" className="gta-art animate-[fade-in_400ms_ease-out]" style={vars} draggable={false} />
      {/* Darker on the left for the type, and toward the ground. */}
      <div className="pointer-events-none absolute inset-0 bg-[linear-gradient(90deg,rgb(17_10_32/0.66)_0%,rgb(17_10_32/0.42)_38%,transparent_66%)]" />
      <div className="pointer-events-none absolute inset-0 bg-[linear-gradient(0deg,rgb(13_9_24/0.55)_0%,rgb(13_9_24/0.22)_20%,transparent_38%)]" />
      <div className="pointer-events-none absolute inset-x-0 top-0 h-[120px] bg-[linear-gradient(180deg,rgb(13_9_24/0.45),transparent)]" />
    </>
  )
}
