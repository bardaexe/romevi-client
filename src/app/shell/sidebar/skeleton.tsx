// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { cn } from "@/lib/utils"
import { Bone } from "@/components/ui/bone"

const WIDTHS: [string, string][] = [
  ["w-[56%]", "w-[38%]"],
  ["w-[44%]", "w-[52%]"],
  ["w-[62%]", "w-[30%]"],
  ["w-[48%]", "w-[44%]"],
]

/** The project list while it loads: the shape of the rows it will become. */
export function SidebarSkeleton({ rows = 7 }: { rows?: number }) {
  return (
    <div aria-hidden className="pt-4">
      <Bone className="mx-2 mb-2 h-3 w-16" />
      {Array.from({ length: rows }, (_, i) => {
        const [nameWidth, lineWidth] = WIDTHS[i % WIDTHS.length]
        return (
          <div key={i} className="flex h-[52px] items-center gap-3 px-2">
            <Bone className="size-8 shrink-0 rounded-[8px]" />
            <span className="flex-1 space-y-2">
              <Bone className={cn("h-3", nameWidth)} />
              <Bone className={cn("h-2.5", lineWidth)} />
            </span>
          </div>
        )
      })}
    </div>
  )
}
