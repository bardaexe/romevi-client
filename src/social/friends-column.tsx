// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { loadFriendsPanel, useChat, useSocial } from "@romevi/social"
import { lazy, Suspense } from "react"
import { FriendsUpdating } from "@/features/social/friends-age"

/** The portal's friends list and messages, a file of their own that loads beside the first picture. */
const panel = loadFriendsPanel()
// One that fails is said where it is drawn.
panel.catch(() => undefined)
const FriendsPanel = lazy(() => panel.then((loaded) => ({ default: loaded.FriendsPanel })))

/** The rows drawn while the list is not there: how wide each name is and the line under it, in pixels. */
const ROWS = [
  { name: 84, place: 128 },
  { name: 108, place: 92 },
  { name: 68, place: 140 },
  { name: 96, place: 112 },
  { name: 76, place: 98 },
]
/** How much fainter each row is than the one over it. */
const FAINTER = 0.19

/** The friends list down the overlay's edge; until its code is there, its own shape. */
export function FriendsColumn() {
  const { text } = useSocial()
  const { shown: conversation } = useChat()
  return (
    <aside aria-label={text?.("friends.title")} className="relative flex h-full flex-col border-s border-line">
      <Suspense fallback={<Shape />}>
        <FriendsPanel className="h-full" />
        {/* In the free space of the list's heading, so that nothing moves. */}
        {!conversation && <FriendsUpdating className="absolute end-[92px] top-[26px]" />}
      </Suspense>
    </aside>
  )
}

/**
 * The list's shape, where the list draws its title, its search and its first people (@romevi/social
 * friends-panel, list-header, rows); also while it is not known who is signed in. The overlay's opening
 * has the same (social.html, and the game's own).
 */
export function Shape() {
  return (
    <div aria-hidden className="overflow-hidden">
      <div className="ms-[22px] mt-[30px] h-2 w-14 rounded-xs bg-fill-2" />
      <div className="mx-[14px] mt-6 h-8 rounded-md bg-fill-1" />
      <div className="ms-[22px] mt-[29px] h-2 w-16 rounded-xs bg-fill-2" />
      <div className="flex flex-col gap-5 ps-[18px] pt-5">
        {ROWS.map(({ name, place }, row) => (
          <div key={name} className="flex h-8 gap-3" style={{ opacity: 1 - FAINTER * row }}>
            <div className="size-8 rounded-md bg-fill-2" />
            <div className="pt-1">
              <div className="h-2 rounded-xs bg-fill-3" style={{ width: name }} />
              <div className="mt-2.5 h-[7px] rounded-xs bg-fill-1" style={{ width: place }} />
            </div>
          </div>
        ))}
      </div>
    </div>
  )
}
