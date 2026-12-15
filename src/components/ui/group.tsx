// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { createContext, useContext } from "react"
import type * as React from "react"
import { cn } from "@/lib/utils"

/** Inside FlatGroups (the Settings page) groups lose their card: rows sit on the page between 1px lines. */
const Flat = createContext(false)

export function FlatGroups({ children }: { children: React.ReactNode }) {
  return <Flat.Provider value>{children}</Flat.Provider>
}

/** A titled group of rows on one card, as in System Settings; under FlatGroups, a plain list. */
export function Group({ title, description, children, className, action }: { title?: string; description?: React.ReactNode; children: React.ReactNode; className?: string; action?: React.ReactNode }) {
  const flat = useContext(Flat)
  return (
    <section className={cn(flat ? "space-y-1" : "space-y-2", className)}>
      {(title || action || (flat && description)) && (
        <div className={cn("flex items-end justify-between gap-4", flat ? "pb-2" : "px-1")}>
          <div>
            {title && <h3 className={cn("font-semibold text-fg", flat ? "text-lead" : "text-body")}>{title}</h3>}
            {description && <p className="mt-0.5 max-w-[680px] text-secondary text-fg-3">{description}</p>}
          </div>
          {action}
        </div>
      )}
      <div className={flat ? "divide-y divide-line border-y border-line" : "divide-y divide-line overflow-hidden rounded-lg border border-line bg-fill-1"}>{children}</div>
    </section>
  )
}

/** One row: what it is on the left, its control on the right. */
export function Row({ label, hint, children, className, stacked }: { label: React.ReactNode; hint?: React.ReactNode; children?: React.ReactNode; className?: string; stacked?: boolean }) {
  const flat = useContext(Flat)
  return (
    <div className={cn("flex gap-6", flat ? "min-h-16 py-[18px]" : "min-h-13 px-4 py-3", stacked ? "flex-col gap-3" : "items-center", className)}>
      <div className="min-w-0 flex-1">
        <div className={cn("text-fg", flat ? "text-lead" : "text-body")}>{label}</div>
        {hint && <div className={cn("max-w-[680px] text-secondary text-fg-3", flat ? "mt-1" : "mt-0.5")}>{hint}</div>}
      </div>
      {children && <div className={cn("flex shrink-0 items-center gap-2", stacked && "w-full")}>{children}</div>}
    </div>
  )
}
