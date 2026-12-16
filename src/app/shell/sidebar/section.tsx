// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useId } from "react"
import { cn } from "@/lib/utils"

export function Section({ title, collapsed, first, children }: { title: string; collapsed: boolean; first: boolean; children: React.ReactNode }) {
  const id = useId()
  // The group's head: its title open, a short centred line folded (none above the first group).
  // Its height slides with the fold, so the rows glide to their folded places instead of jumping.
  // Folded, the line has 16 px to the tiles on either side, twice the 8 px between two tiles.
  return (
    <section aria-labelledby={id}>
      <div
        className={cn(
          "relative overflow-hidden transition-[height] duration-[250ms] ease-out motion-reduce:transition-none",
          collapsed ? (first ? "h-0" : "h-[25px]") : first ? "h-[34px]" : "h-[40px]",
        )}
      >
        <h2
          id={id}
          className={cn(
            "absolute bottom-[6px] start-0 ps-(--edge) text-[11px] leading-[16px] font-semibold tracking-[0.12em] whitespace-nowrap text-fg-4 uppercase transition-opacity duration-200",
            collapsed && "opacity-0",
          )}
        >
          {title}
        </h2>
        {!first && (
          <div
            aria-hidden
            className={cn(
              "absolute top-[12px] left-[calc(var(--rail)/2-12px)] h-px w-6 bg-fill-3 transition-opacity duration-200",
              collapsed ? "opacity-100" : "opacity-0",
            )}
          />
        )}
      </div>
      <ul role="list">{children}</ul>
    </section>
  )
}
