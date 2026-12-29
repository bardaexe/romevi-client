// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ChevronDown } from "lucide-react"
import { type ReactNode, useState } from "react"
import { Group, Row } from "@/components/ui/group"
import { cn } from "@/lib/utils"

/** Rare settings behind one row that unfolds them, as Show more does. */
export function Folded({ show, hide, hint, children }: { show: string; hide: string; hint: string; children: ReactNode }) {
  const [open, setOpen] = useState(false)
  return (
    <Group>
      <button type="button" onClick={() => setOpen((was) => !was)} aria-expanded={open} className="group block w-full cursor-pointer text-start">
        <Row label={open ? hide : show} hint={hint}>
          <ChevronDown className={cn("size-4 text-fg-4 transition-transform duration-150 group-hover:text-fg motion-reduce:transition-none", open && "rotate-180")} aria-hidden />
        </Row>
      </button>
      {open && children}
    </Group>
  )
}
