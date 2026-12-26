// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReactNode } from "react"
import { Segmented } from "@/components/ui/segmented"

interface Props<T extends string> {
  name: string
  means: ReactNode
  /** What the player should know before a yes, in the launcher's own words. */
  warns?: string
  value: T | null
  options: readonly { value: T; label: string }[]
  onChange(value: T): void
  /** Instead of the choice: why there is none. */
  instead?: string
  /** The focus starts here. */
  first?: boolean
  children?: ReactNode
}

/** One thing a server asks for: what it is, what it means, the server's own words, and the choice. The arrow keys move between rows (`moveRows`). */
export function PermissionRow<T extends string>({ name, means, warns, value, options, onChange, instead, first, children }: Props<T>) {
  return (
    <section data-row tabIndex={-1} data-autofocus={first || undefined} aria-label={name} className="py-4 outline-none first:pt-0">
      <h4 className="text-body font-semibold text-fg">{name}</h4>
      <div className="mt-0.5 text-secondary text-fg-2">{means}</div>
      {warns && <p className="mt-1 text-secondary text-warn">{warns}</p>}
      {children}
      {instead ? (
        <p className="mt-3 text-secondary text-fg-3">{instead}</p>
      ) : (
        <Segmented size="sm" label={name} value={value} options={options} onChange={onChange} className="mt-3 flex w-full flex-wrap" />
      )}
    </section>
  )
}

/** Up and down go from row to row, to the choice made there; left and right are the choice's own. */
export function moveRows(event: React.KeyboardEvent<HTMLElement>) {
  if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return
  const rows = [...event.currentTarget.querySelectorAll<HTMLElement>("[data-row]")]
  const active = document.activeElement
  const at = rows.findIndex((row) => row.contains(active))
  // On a row itself, where the focus starts, down goes to its own choice first.
  const step = event.key === "ArrowUp" ? -1 : rows[at] === active ? 0 : 1
  const row = rows[Math.min(Math.max(at + step, 0), rows.length - 1)]
  const choice = row?.querySelector<HTMLElement>("button[data-state=on]") ?? row?.querySelector<HTMLElement>("button")
  if (!row) return
  event.preventDefault()
  ;(choice ?? row).focus()
  row.scrollIntoView({ block: "nearest" })
}
