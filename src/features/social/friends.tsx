// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { FriendsButton as SharedButton, FriendsRail as SharedRail, useChat } from "@romevi/social"
import { Users } from "lucide-react"
import { Dialog } from "radix-ui"
import { useState } from "react"
import { useOpenServer } from "@/features/servers/open-server"
import { useT } from "@/i18n"
import { cn } from "@/lib/utils"
import { useAccount } from "@/state/account"
import { useStore } from "@/state/store"
import { FriendsUpdating } from "./friends-age"
import { useOpenTicket } from "./open-ticket"
import { SignedOut } from "./signed-out"

/** The width at which the friends list sits down the right edge (Tailwind `xl`), as on the portal. */
const RAIL = "(min-width: 1280px)"
/** The rail's place and width, as the portal's (romevi-portal web/src/shell/friends.tsx), on the window's glass. A
 *  right-to-left window keeps the rail on the right, so its line is on the other edge. */
const RAIL_CLASS = "hidden w-[clamp(248px,20vw,288px)] shrink-0 bg-page/55 backdrop-blur-lg xl:flex rtl:border-s-0 rtl:border-e"

/**
 * Wide windows: the portal's friends list down the right edge, the sidebar's mirror, with a
 * conversation in its place while one is open. Signed out, the way to sign in.
 */
export function FriendsRail() {
  const t = useT()
  const loaded = useAccount((s) => s.loaded)
  const signedIn = useAccount((s) => s.account !== null)
  const { shown: conversation } = useChat()
  if (signedIn)
    return (
      <>
        <SharedRail media={RAIL} className={RAIL_CLASS} />
        {/* In the free space of the list's heading, so that nothing moves. */}
        {!conversation && <FriendsUpdating className="absolute top-[26px] right-[92px] z-10 hidden xl:block" />}
      </>
    )
  return (
    <aside aria-label={t("social.friends.title")} className={cn("flex-col border-s border-line", RAIL_CLASS)}>
      {loaded && <SignedOut what="friends" className="px-[22px] pt-10" />}
    </aside>
  )
}

/**
 * Narrower windows: the portal's button that opens the friends list from the edge, with its dot
 * for requests and unread messages.
 */
export function FriendsButton({ onArt }: { onArt: boolean }) {
  const signedIn = useAccount((s) => s.account !== null)
  const view = useStore((s) => s.view)
  const server = useOpenServer((s) => s.id)
  const ticket = useOpenTicket((s) => s.id)
  // Over the library's art the bar's words are white in every look.
  const look = cn("no-drag -my-1 xl:hidden", onArt && "text-white/70! hover:bg-white/10! hover:text-white!")
  if (!signedIn) return <SignInButton className={look} />
  return <SharedButton className={look} railMedia={RAIL} page={[view, server, ticket].join()} />
}

/** The same button without a sign-in. */
function SignInButton({ className }: { className: string }) {
  const t = useT()
  const [open, setOpen] = useState(false)
  const title = t("social.friends.title")
  return (
    <Dialog.Root open={open} onOpenChange={setOpen}>
      <Dialog.Trigger aria-label={title} className={cn("pressable relative grid size-9 cursor-pointer place-items-center rounded-md text-fg-2 hover:bg-fill-2 hover:text-fg", className)}>
        <Users className="size-5" strokeWidth={1.75} />
      </Dialog.Trigger>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-40 bg-black/45" />
        <Dialog.Content aria-describedby={undefined} className="fixed inset-y-0 end-0 z-50 flex w-[300px] flex-col border-s border-line bg-ground outline-none">
          <Dialog.Title className="sr-only">{title}</Dialog.Title>
          <SignedOut what="friends" className="px-[22px] pt-10" />
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  )
}
