// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { Tooltip as T } from "radix-ui"
import type * as React from "react"

export const TooltipProvider = T.Provider

/** disabled keeps the same tree with no tooltip, so what it wraps isn't remounted when it turns on and off. */
export function Tooltip({
  label,
  children,
  side = "bottom",
  disabled,
}: {
  label: React.ReactNode
  children: React.ReactNode
  side?: "top" | "bottom" | "left" | "right"
  disabled?: boolean
}) {
  return (
    <T.Root delayDuration={350} open={disabled ? false : undefined}>
      <T.Trigger asChild>{children}</T.Trigger>
      <T.Portal>
        <T.Content
          side={side}
          sideOffset={8}
          className="z-50 max-w-64 rounded-md border border-line bg-raised/95 px-2.5 py-1.5 text-caption text-fg shadow-[0_8px_24px_rgb(0_0_0/0.4)] backdrop-blur-xl"
        >
          {label}
        </T.Content>
      </T.Portal>
    </T.Root>
  )
}
