// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { ContextMenu, DropdownMenu } from "radix-ui"
import { createContext, useContext } from "react"
import type * as React from "react"
import { cn } from "@/lib/utils"

export const Menu = DropdownMenu.Root
export const MenuTrigger = DropdownMenu.Trigger

/** Whether the items are in a dropdown (a "..." button) or a right-click menu: the same items go in both. */
const InContextMenu = createContext(false)

export function MenuContent({ className, ...props }: React.ComponentProps<typeof DropdownMenu.Content>) {
  return (
    <DropdownMenu.Portal>
      <DropdownMenu.Content
        sideOffset={8}
        align="start"
        className={cn("glass z-50 min-w-56 rounded-lg p-1", className)}
        {...props}
      />
    </DropdownMenu.Portal>
  )
}

/**
 * The menu a right click (or the keyboard's menu key) opens on `children`.
 * `items` are `MenuItem`s and `MenuSeparator`s, rendered only while it is open.
 */
export function ContextMenuOn({ children, items }: { children: React.ReactNode; items: React.ReactNode }) {
  return (
    <ContextMenu.Root>
      <ContextMenu.Trigger asChild>{children}</ContextMenu.Trigger>
      <ContextMenu.Portal>
        <ContextMenu.Content className="glass z-50 min-w-56 rounded-lg p-1">
          <InContextMenu.Provider value={true}>{items}</InContextMenu.Provider>
        </ContextMenu.Content>
      </ContextMenu.Portal>
    </ContextMenu.Root>
  )
}

export function MenuItem({
  className,
  tone,
  ...props
}: React.ComponentProps<typeof DropdownMenu.Item> & { tone?: "danger" }) {
  const Item = useContext(InContextMenu) ? ContextMenu.Item : DropdownMenu.Item
  return (
    <Item
      className={cn(
        "flex h-8 cursor-pointer select-none items-center gap-2.5 rounded-md px-2.5 text-secondary text-fg-2 outline-none data-[disabled]:pointer-events-none data-[highlighted]:bg-fill-3 data-[highlighted]:text-fg data-[disabled]:opacity-40 [&_svg]:size-4 [&_svg]:text-fg-3",
        tone === "danger" && "text-bad data-[highlighted]:bg-bad/14 data-[highlighted]:text-bad [&_svg]:text-bad",
        className,
      )}
      {...props}
    />
  )
}

export function MenuSeparator() {
  const Separator = useContext(InContextMenu) ? ContextMenu.Separator : DropdownMenu.Separator
  return <Separator className="mx-1 my-1 h-px bg-line" />
}
